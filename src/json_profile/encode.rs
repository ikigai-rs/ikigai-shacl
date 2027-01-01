use super::*;
use ikigai_core::ContentId;
use oxrdf::{Literal, NamedNodeRef};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

const NS: &str = "urn:iki:json:v1:";

/// One complete, skolemized graph and its interpretation.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Instance {
    /// Absolute focus IRI, without angle brackets.
    pub focus: String,
    /// N-Triples, also readable as Turtle.
    pub graph: String,
    /// Includes configured names even if absent from the instance.
    pub predicates: BTreeMap<String, String>,
}

/// Encode one JSON value with an absolute base and two offline JSON maps.
/// Supply `{}` for each unused map. Annotations are keyed by original member name.
pub fn encode(data: &[u8], base: &str, context: &[u8], annotations: &[u8]) -> Result<Instance> {
    let mut budget = Budget {
        input: "request",
        ..Budget::default()
    };
    let inputs = [data, base.as_bytes(), context, annotations];
    let size = inputs.iter().fold(0usize, |n, b| n.saturating_add(b.len()));
    budget.check(size, "MAX_INPUT_BYTES", MAX_INPUT_BYTES)?;
    budget.input = "base";
    check_iri(base, &budget)?;
    if !base.ends_with(['/', '#']) {
        return Err(budget.error(Reason::InvalidIri));
    }

    let mut names = Names::default();
    for (role, bytes) in [("context", context), ("annotations", annotations)] {
        let Json::Object(map) = budget.document(role, bytes)? else {
            return Err(budget.error(Reason::Mapping));
        };
        for (name, value) in map {
            let start = budget.push(&name);
            let Json::String(iri) = value else {
                return Err(budget.error(Reason::Mapping));
            };
            if role == "context" && (name.is_empty() || name.starts_with('@')) {
                return Err(budget.error(Reason::Mapping));
            }
            names.register(&name, iri, &budget)?;
            budget.pointer.truncate(start);
        }
    }
    let value = budget.document("data", data)?;
    let ids = inputs.map(|b| ContentId::of(b).to_string()).join("\n");
    let prefix = format!("{NS}{}:", ContentId::of(ids.as_bytes()));
    let mut encoder = Encoder {
        budget,
        base,
        names,
        prefix,
        serial: 0,
        graph: String::new(),
        triples: 0,
    };
    let focus = encoder.node();
    if matches!(value, Json::Object(_) | Json::Array(_)) {
        encoder.container(&focus, &value)?;
    } else {
        let term = encoder.term(&value)?;
        encoder.emit(&focus, &format!("{NS}value"), &term)?;
    }
    Ok(Instance {
        focus,
        graph: encoder.graph,
        predicates: encoder.names.forward,
    })
}

fn check_iri(iri: &str, budget: &Budget) -> Result<()> {
    budget.check(iri.len(), "MAX_IRI_BYTES", MAX_IRI_BYTES)?;
    NamedNodeRef::new(iri).map_err(|_| budget.error(Reason::InvalidIri))?;
    if [
        NS,
        "http://www.w3.org/1999/02/22-rdf-syntax-ns#",
        "http://www.w3.org/ns/shacl#",
    ]
    .iter()
    .any(|prefix| iri.starts_with(prefix))
    {
        return Err(budget.error(Reason::Reserved));
    }
    Ok(())
}

#[derive(Default)]
struct Names {
    forward: BTreeMap<String, String>,
    used: BTreeSet<String>,
}

impl Names {
    fn register(&mut self, name: &str, iri: String, budget: &Budget) -> Result<()> {
        check_iri(&iri, budget)?;
        if let Some(existing) = self.forward.get(name) {
            if existing != &iri {
                return Err(budget.error(Reason::Conflict));
            }
            return Ok(());
        }
        if !self.used.insert(iri.clone()) {
            return Err(budget.error(Reason::Collision));
        }
        self.forward.insert(name.into(), iri);
        Ok(())
    }

    fn predicate(&mut self, base: &str, name: &str, budget: &Budget) -> Result<String> {
        if let Some(iri) = self.forward.get(name) {
            return Ok(iri.clone());
        }
        let mut iri = base.to_owned();
        for byte in name.bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'~' => {
                    iri.push(byte as char)
                }
                b'.' if name != "." && name != ".." => iri.push('.'),
                _ => write!(iri, "%{byte:02X}").unwrap(),
            }
            budget.check(iri.len(), "MAX_IRI_BYTES", MAX_IRI_BYTES)?;
        }
        self.register(name, iri.clone(), budget)?;
        Ok(iri)
    }
}

struct Encoder<'a> {
    budget: Budget,
    base: &'a str,
    names: Names,
    prefix: String,
    serial: usize,
    graph: String,
    triples: usize,
}

impl Encoder<'_> {
    fn node(&mut self) -> String {
        let iri = format!("{}{}", self.prefix, self.serial);
        self.serial += 1;
        iri
    }

    // Only validated IRIs, internal constants and serialized RDF terms reach here.
    fn emit(&mut self, subject: &str, predicate: &str, object: &str) -> Result<()> {
        self.triples += 1;
        self.budget
            .check(self.triples, "MAX_TRIPLES", MAX_TRIPLES)?;
        let line = format!("<{subject}> <{predicate}> {object} .\n");
        self.budget.check(
            self.graph.len() + line.len(),
            "MAX_OUTPUT_BYTES",
            MAX_OUTPUT_BYTES,
        )?;
        self.budget.charge(2 + line.len().div_ceil(64))?;
        self.graph.push_str(&line);
        Ok(())
    }

    // Only called on the depth-checked tree created inside encode.
    fn term(&mut self, value: &Json) -> Result<String> {
        Ok(match value {
            Json::Null => format!("<{NS}null>"),
            Json::Boolean(b) => Literal::from(*b).to_string(),
            Json::String(s) => Literal::new_simple_literal(s.as_str()).to_string(),
            Json::Number(n) => format!("\"{n}\"^^<{NS}number>"),
            Json::Object(_) | Json::Array(_) => {
                let node = self.node();
                self.container(&node, value)?;
                format!("<{node}>")
            }
        })
    }

    fn container(&mut self, node: &str, value: &Json) -> Result<()> {
        match value {
            Json::Object(fields) => {
                self.emit(node, &format!("{NS}kind"), &format!("<{NS}object>"))?;
                for (key, child) in fields {
                    let start = self.budget.push(key);
                    let predicate = self.names.predicate(self.base, key, &self.budget)?;
                    let term = self.term(child)?;
                    self.emit(node, &predicate, &term)?;
                    self.budget.pointer.truncate(start);
                }
            }
            Json::Array(items) => {
                self.emit(node, &format!("{NS}kind"), &format!("<{NS}array>"))?;
                for (index, child) in items.iter().enumerate() {
                    let start = self.budget.push(&index.to_string());
                    let item = self.node();
                    self.emit(node, &format!("{NS}item"), &format!("<{item}>"))?;
                    self.emit(
                        &item,
                        &format!("{NS}index"),
                        &Literal::from(index as i64).to_string(),
                    )?;
                    let term = self.term(child)?;
                    self.emit(&item, &format!("{NS}value"), &term)?;
                    self.budget.pointer.truncate(start);
                }
            }
            _ => unreachable!("only containers have child nodes"),
        }
        Ok(())
    }
}
