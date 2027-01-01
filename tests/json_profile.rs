use ikigai_shacl::json_profile::*;
use oxrdf::{Literal, Term, Triple};
use oxttl::NTriplesParser;

const BASE: &str = "https://example.org/contact/";
const NS: &str = "urn:iki:json:v1:";

fn instance(data: &str) -> Instance {
    encode(data.as_bytes(), BASE, b"{}", b"{}").unwrap()
}

fn triples(instance: &Instance) -> Vec<Triple> {
    let graph = NTriplesParser::new()
        .for_slice(instance.graph.as_bytes())
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    for triple in &graph {
        assert!(!triple.subject.is_blank_node());
        assert!(!triple.object.is_blank_node());
    }
    graph
}

fn values(graph: &[Triple], subject: &str, predicate: &str) -> Vec<Term> {
    graph
        .iter()
        .filter(|t| {
            t.subject.to_string() == format!("<{subject}>") && t.predicate.as_str() == predicate
        })
        .map(|t| t.object.clone())
        .collect()
}

#[test]
fn absence_and_null_differ() {
    let absent = instance("{}");
    let present = instance(r#"{"name":null}"#);
    let name = format!("{BASE}name");
    assert!(values(&triples(&absent), &absent.focus, &name).is_empty());
    let objects = values(&triples(&present), &present.focus, &name);
    assert_eq!(objects.len(), 1);
    assert_eq!(objects[0].to_string(), "<urn:iki:json:v1:null>");
    assert_eq!(triples(&absent).len(), 1);
}

#[test]
fn positions_preserve_order_duplicates_and_empty_containers() {
    let data = r#"["a","b","a",[],{},{}]"#;
    let encoded = instance(data);
    assert_eq!(encoded, instance(data));
    let graph = triples(&encoded);
    let items = values(&graph, &encoded.focus, &format!("{NS}item"));
    assert_eq!(items.len(), 6);
    let mut ordered = vec![None; 6];
    for item in items {
        let Term::NamedNode(iri) = item else { panic!() };
        let indices = values(&graph, iri.as_str(), &format!("{NS}index"));
        let [Term::Literal(index)] = indices.as_slice() else {
            panic!()
        };
        let index = index.value().parse::<usize>().unwrap();
        let terms = values(&graph, iri.as_str(), &format!("{NS}value"));
        assert_eq!(terms.len(), 1);
        assert!(ordered[index].replace(terms[0].clone()).is_none());
    }
    for (i, s) in ["a", "b", "a"].iter().enumerate() {
        assert_eq!(ordered[i], Some(Literal::from(*s).into()));
    }
    assert_ne!(ordered[4], ordered[5]);
    for (i, kind) in [(3, "array"), (4, "object"), (5, "object")] {
        let Some(Term::NamedNode(iri)) = &ordered[i] else {
            panic!()
        };
        assert_eq!(
            values(&graph, iri.as_str(), &format!("{NS}kind"))[0].to_string(),
            format!("<{NS}{kind}>")
        );
    }
}

#[test]
fn unicode_names_and_literals_are_lossless() {
    let data = r#"{"a/~%😀":"\ud83d\ude00\n\"\\\u0000","é":true,"e\u0301":false,"":{},"..":null}"#;
    let encoded = instance(data);
    let iri = &encoded.predicates["a/~%😀"];
    assert_eq!(iri, &format!("{BASE}a%2F~%25%F0%9F%98%80"));
    assert_eq!(encoded.predicates[""], BASE);
    assert_eq!(encoded.predicates[".."], format!("{BASE}%2E%2E"));
    assert_ne!(encoded.predicates["é"], encoded.predicates["e\u{301}"]);
    let graph = triples(&encoded);
    assert_eq!(
        values(&graph, &encoded.focus, iri),
        vec![Term::from(Literal::from("😀\n\"\\\0"))]
    );
    assert_eq!(
        values(&graph, &encoded.focus, &encoded.predicates["é"]),
        vec![Term::from(Literal::from(true))]
    );
    let duplicate = parse(br#"{"a/~":[{"a":1,"\u0061":2}]}"#).unwrap_err();
    assert_eq!(duplicate.reason, Reason::Duplicate);
    assert!(duplicate
        .to_string()
        .contains("Use each decoded name only once"));
    assert_eq!(duplicate.pointer, "/a~1~0/0/a");
}

#[test]
fn scalar_focus_and_exact_numbers() {
    for (raw, canonical) in [
        ("1", "1e0"),
        ("1.00", "1e0"),
        ("10E-1", "1e0"),
        ("-0.0e+27", "0e0"),
        ("-0.0001200", "-12e-5"),
        ("9007199254740993", "9007199254740993e0"),
        ("1e1000000", "1e1000000"),
        ("1e-1000000", "1e-1000000"),
    ] {
        let encoded = instance(raw);
        let graph = triples(&encoded);
        let terms = values(&graph, &encoded.focus, &format!("{NS}value"));
        assert_eq!(terms.len(), 1);
        assert_eq!(
            terms[0].to_string(),
            format!("\"{canonical}\"^^<{NS}number>")
        );
    }
    let big = "9".repeat(5000);
    assert_eq!(
        parse(big.as_bytes()).unwrap(),
        Json::Number(format!("{big}e0"))
    );
    for raw in [
        "1e1000001",
        "10e1000000",
        "0.1e-1000000",
        "1e9999999999999999999999",
    ] {
        let error = parse(raw.as_bytes()).unwrap_err();
        assert_eq!(
            error.reason,
            Reason::Limit("MAX_EXPONENT", MAX_EXPONENT as usize)
        );
    }
}

#[test]
fn json_only() {
    for bad in [
        "",
        "a: &x 1\nb: *x",
        "true false",
        "[1,]",
        "{\"a\":1,}",
        "00",
        "1.",
        "1e",
        "+1",
        "NaN",
        "Infinity",
        "//comment\n1",
        r#""\uD800""#,
        r#""\udfff""#,
        "\"\n\"",
    ] {
        assert!(
            matches!(
                parse(bad.as_bytes()),
                Err(Refusal {
                    reason: Reason::Syntax(_),
                    ..
                })
            ),
            "{bad:?}"
        );
    }
    let error = parse(b"\"\xff\"").unwrap_err();
    assert!(error.to_string().contains("Supply one UTF-8 JSON value"));
}

#[test]
fn context_annotation_and_fallback() {
    let context = br#"{"a":"urn:foo:a"}"#;
    let annotations = br#"{"a":"urn:foo:a","b":"urn:foo:b"}"#;
    let encoded = encode(br#"{"a":1,"b":2,"c":3}"#, BASE, context, annotations).unwrap();
    assert_eq!(encoded.predicates["a"], "urn:foo:a");
    assert_eq!(encoded.predicates["b"], "urn:foo:b");
    assert_eq!(encoded.predicates["c"], format!("{BASE}c"));
    for iri in encoded.predicates.values() {
        assert_eq!(values(&triples(&encoded), &encoded.focus, iri).len(), 1);
    }
}

#[test]
fn mapping_is_global_and_part_of_node_identity() {
    let data = br#"{"first":{"a":1},"second":{"b":2}}"#;
    let remapped = encode(data, BASE, br#"{"a":"urn:a"}"#, b"{}").unwrap();
    let plain = encode(data, BASE, b"{}", b"{}").unwrap();
    assert_ne!(remapped.focus, plain.focus);
    let error = encode(
        data,
        BASE,
        br#"{"a":"https://example.org/contact/b"}"#,
        b"{}",
    )
    .unwrap_err();
    assert_eq!(error.reason, Reason::Collision);
    assert_eq!(error.pointer, "/second/b");
    let duplicate = encode(data, BASE, b"{}", br#"{"a":"urn:a","a":"urn:b"}"#).unwrap_err();
    assert_eq!(duplicate.input, "annotations");
    assert_eq!(duplicate.reason, Reason::Duplicate);
}

#[test]
fn mapping_refusals_name_the_source_and_recovery() {
    for (context, annotations, input, reason, advice) in [
        (
            r#"{"a":"urn:x"}"#,
            r#"{"a":"urn:y"}"#,
            "annotations",
            Reason::Conflict,
            "same IRI",
        ),
        (
            r#"{"a":"urn:x"}"#,
            r#"{"b":"urn:x"}"#,
            "annotations",
            Reason::Collision,
            "distinct IRI",
        ),
        (
            r#"{"a":"https://example.org/contact/b"}"#,
            "{}",
            "data",
            Reason::Collision,
            "distinct IRI",
        ),
        (
            r#"{"a":"urn:iki:json:v1:item"}"#,
            "{}",
            "context",
            Reason::Reserved,
            "Choose",
        ),
        (
            r#"{"a":"http://www.w3.org/1999/02/22-rdf-syntax-ns#type"}"#,
            "{}",
            "context",
            Reason::Reserved,
            "Choose",
        ),
        (
            r#"{"a":"relative"}"#,
            "{}",
            "context",
            Reason::InvalidIri,
            "absolute",
        ),
        (
            r#"{"@vocab":"urn:x"}"#,
            "{}",
            "context",
            Reason::Mapping,
            "flat JSON",
        ),
        (
            r#"{"a":{"@type":"@id"}}"#,
            "{}",
            "context",
            Reason::Mapping,
            "flat JSON",
        ),
        (
            r#""https://example.org/remote""#,
            "{}",
            "context",
            Reason::Mapping,
            "flat JSON",
        ),
    ] {
        let error = encode(
            br#"{"nested":{"b":true}}"#,
            BASE,
            context.as_bytes(),
            annotations.as_bytes(),
        )
        .unwrap_err();
        assert_eq!(error.input, input);
        assert_eq!(error.reason, reason);
        assert!(error.to_string().contains(advice));
        if input == "data" {
            assert_eq!(error.pointer, "/nested/b");
        }
    }
    for base in ["relative/", "https://example.org", "urn:bad iri/"] {
        assert_eq!(
            encode(b"{}", base, b"{}", b"{}").unwrap_err().reason,
            Reason::InvalidIri
        );
    }
}

fn limit(error: Refusal, name: &'static str, maximum: usize) {
    assert_eq!(error.reason, Reason::Limit(name, maximum));
    let message = error.to_string();
    assert!(
        message.contains(name)
            && message.contains(&maximum.to_string())
            && message.contains("Reduce")
    );
}

#[test]
fn combined_input_and_node_limits() {
    let data = " ".repeat(MAX_INPUT_BYTES - 1) + "0";
    parse(data.as_bytes()).unwrap();
    limit(
        encode(data.as_bytes(), BASE, b"{}", b"{}").unwrap_err(),
        "MAX_INPUT_BYTES",
        MAX_INPUT_BYTES,
    );
    let array = format!("[{}0]", "0,".repeat(MAX_NODES - 2));
    parse(array.as_bytes()).unwrap();
    limit(
        encode(array.as_bytes(), BASE, b"{}", b"{}").unwrap_err(),
        "MAX_NODES",
        MAX_NODES,
    );
    let base = format!("urn:{}/", "x".repeat(MAX_IRI_BYTES - 5));
    limit(
        encode(br#"{"a":0}"#, &base, b"{}", b"{}").unwrap_err(),
        "MAX_IRI_BYTES",
        MAX_IRI_BYTES,
    );
}

#[test]
fn output_limits() {
    let array = format!("[{}0]", "0,".repeat(4999));
    limit(
        encode(array.as_bytes(), BASE, b"{}", b"{}").unwrap_err(),
        "MAX_TRIPLES",
        MAX_TRIPLES,
    );
    let repeated = r#"{"key":true}"#;
    let objects = format!("[{}]", vec![repeated; 2900].join(","));
    let long_base = format!("urn:{}/", "b".repeat(480));
    limit(
        encode(objects.as_bytes(), &long_base, b"{}", b"{}").unwrap_err(),
        "MAX_WORK",
        MAX_WORK,
    );
    let fields = (0..2000)
        .map(|i| format!("\"{i}\":0"))
        .collect::<Vec<_>>()
        .join(",");
    let base = format!("urn:{}/", "a".repeat(4000));
    limit(
        encode(format!("{{{fields}}}").as_bytes(), &base, b"{}", b"{}").unwrap_err(),
        "MAX_OUTPUT_BYTES",
        MAX_OUTPUT_BYTES,
    );
}

#[test]
fn depth_in_child_on_two_mib() {
    const CHILD: &str = "IKIGAI_JSON_DEPTH_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "depth_in_child_on_two_mib"])
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            // An early syntax error would win if decoding ran before the depth guard.
            let invalid = format!("?{}", "[".repeat(MAX_DEPTH + 1));
            limit(
                parse(invalid.as_bytes()).unwrap_err(),
                "MAX_DEPTH",
                MAX_DEPTH,
            );
            for (open, close) in [("[", "]"), ("{\"name\":", "}")] {
                let value = format!(
                    "{}\"\\\"{}\\\\\"{}",
                    open.repeat(MAX_DEPTH),
                    "[".repeat(500),
                    close.repeat(MAX_DEPTH)
                );
                instance(&value);
                for n in [MAX_DEPTH + 1, 100_000] {
                    let deep = format!("{}0{}", open.repeat(n), close.repeat(n));
                    limit(
                        encode(deep.as_bytes(), BASE, b"{}", b"{}").unwrap_err(),
                        "MAX_DEPTH",
                        MAX_DEPTH,
                    );
                }
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
