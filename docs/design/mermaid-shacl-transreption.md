# Mermaid class diagrams as SHACL resources

Status: design spike, 2026-12-16. This is a proposal, not an implementation or a claim of Mermaid, SHACL, or accessibility conformance.

## Evidence and scope

The [merweb README](https://github.com/KNowledgeOnWebScale/merweb) describes generating shapes and vocabularies, mapping cardinalities to counts, and annotating types, labels and comments. This summarizes the documented premise; no runtime reproduction was performed. Use its ideas only: no implementation or examples are copied, and the license statement in its package is not a license review of its files.

[Mermaid class syntax](https://mermaid.js.org/syntax/classDiagram.html) documents classes, attributes, relationships, cardinalities, notes, namespace blocks and class annotations. [Mermaid directives](https://mermaid.js.org/config/directives) use a `%%{` opener, even though directives are deprecated. [IANA](https://www.iana.org/assignments/media-types/media-types.xhtml) registers `application/vnd.mermaid`. [SHACL](https://www.w3.org/TR/shacl/) and [RDF Schema](https://www.w3.org/TR/rdf-schema/) define the target semantics. The existing integration points are [layer configuration and shape checks](https://github.com/ikigai-rs/ikigai-layers/blob/main/src/config.rs), [layer admission](https://github.com/ikigai-rs/ikigai-layers/blob/main/src/endpoints.rs), [layer shape fixtures](https://github.com/ikigai-rs/ikigai-layers/blob/main/tests/common/mod.rs), [UI resources](https://github.com/ikigai-rs/ikigai-ui/blob/main/README.md), [core transreptor descriptions](https://github.com/ikigai-rs/ikigai-core/blob/main/crates/ikigai-core/src/describe.rs), and the [log transreptor](https://github.com/ikigai-rs/ikigai-log/blob/main/src/lib.rs). Sources were read 2026-12-16; links to main can change.

## Profile and mapping

Version 1 accepts a strict subset of `classDiagram`. Unknown semantic syntax, ambiguous identifiers, conflicting declarations and invalid annotations refuse the entire input. A header declares the version, absolute base IRI, and a prefix map. Class and property identifiers are unique ASCII identifiers; each may be assigned an absolute IRI or a prefixed IRI resolved against that map. Otherwise mint an IRI from the base and identifier with a specified escaping algorithm. Reject unresolved prefixes, collisions, conflicting definitions and nonabsolute resolved IRIs. Shape IRIs use a separate deterministic namespace; its escaping and collision rules need test vectors before stabilization.

| Input | Shapes | Vocabulary and interpretation |
|---|---|---|
| `class C` | Named `sh:NodeShape`, `sh:targetClass C` | `C a rdfs:Class`; open by default, closed required in layer use |
| `+String name` in C | Named property shape, `sh:path name`, `sh:datatype xsd:string`, `sh:order` from field position, `sh:name` from its label | `name a rdf:Property` with `rdfs:label`; fixed types `String`, `Integer`, `Decimal`, `Boolean`, `Date`, `DateTime` map to XSD datatypes. An `IRI` field emits `sh:nodeKind sh:IRI`, no datatype. Visibility is presentation only; methods are refused. |
| Field count annotation | `sh:minCount` and/or `sh:maxCount` | Omitted bounds mean zero and unbounded; nonnegative integers, min <= max. RDF counts distinct value nodes, not UML list positions. |
| `C --> "0..1" D : p` | Property shape on C, `sh:path p`, `sh:class D`, counts 0 and 1 | `p a rdf:Property`; the label is a required property identifier. Only directed `-->` is accepted; the cardinality at D constrains C's values. Absent cardinality is 0..*; accept `1`, `0..1`, `*`, `1..*`, and numeric `n..m`. A cardinality at C requires an inverse property and is refused in v1. |
| `Parent <|-- Child` | No copied properties or extra shape constraint | `Child rdfs:subClassOf Parent`. SHACL target and class semantics use subclass paths in the data graph; supply or materialize the vocabulary there. This is not shape inheritance. |
| `note for C "..."` | None | `C rdfs:comment` plain literal; unattached notes are presentation only. |

RDFS `domain` and `range` infer types rather than validate values, so v1 does not generate them implicitly. Refuse namespace blocks, `<<annotation>>` class annotations, aggregation, composition, bidirectional links, arbitrary labels, class-typed fields, generics, operations, directives and executable links. Ignore styling and direction only when explicitly listed as presentation-only in the profile.

Mermaid has no native closed-shape, numeric value-range, `sh:maxLength`, node-kind, or `sh:in` constraint semantics. Use whole-line comments with a reserved prefix and a strict JSON object per line. Keep `{` away from the `%%` opener: `%%{` starts a directive, not our comment. A fixture must render and parse the `%% ikigai-shacl: {...}` form and refuse `%%{...}%%` as a directive. The comments are invisible in the rendered diagram, so an editor must also expose them as readable text.

```mermaid
classDiagram
%% ikigai-shacl: {"version":1,"base":"https://example.org/contact#","prefixes":{"ik":"https://ikigai-rs.dev/ns#","prov":"http://www.w3.org/ns/prov#","dcterms":"http://purl.org/dc/terms/"}}
%% ikigai-shacl: {"class":"Message","iri":"ik:Message","closed":true}
%% ikigai-shacl: {"class":"Message","field":"body","iri":"ik:body","minCount":1,"maxCount":1,"maxLength":4000}
%% ikigai-shacl: {"class":"Message","field":"author","iri":"prov:wasAttributedTo","minCount":1,"maxCount":1}
%% ikigai-shacl: {"class":"Message","field":"created","iri":"dcterms:created","minCount":1,"maxCount":1}
%% ikigai-shacl: {"class":"Message","field":"seq","iri":"ik:seq","minCount":1,"maxCount":1}
class Message {
  +String body
  +IRI author
  +DateTime created
  +Integer seq
}
```

The header occurs exactly once. Targets use declared identifiers, are independent of source order, and each key occurs at most once per target. Unknown or duplicate keys, wrong JSON types, invalid IRIs and incompatible constraints refuse the input with a location. `minInclusive` and `maxInclusive` apply to compatible numeric fields, and `in` is an array of strings encoded as `xsd:string` RDF literals; other terms need a future typed encoding. `maxLength` is a nonnegative integer. Closed emits `sh:closed true` and an explicitly named `sh:ignoredProperties` list containing `rdf:type`; allowed paths are the shape's property paths.

A closed parent shape also targets subclass instances when the subclass triples are available. Therefore a property declared only on a subclass would violate the parent's closed check. V1 refuses a closed class with any transitive subclass that adds a path absent from that class; it does not silently widen the parent. Layer use requires every generated class shape to be closed, so such a hierarchy must be remodeled. No network fetch, imports, external contexts or execution is needed.

## Example: a layer and a form

The diagram above compiles to a combined Turtle graph, including these shape and vocabulary triples (the full graph also declares and labels the properties). All property shapes and list cells have deterministic IRIs, not blank nodes:

```turtle
@prefix shape: <https://example.org/contact-shape#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix ik: <https://ikigai-rs.dev/ns#> .
@prefix prov: <http://www.w3.org/ns/prov#> .
@prefix dcterms: <http://purl.org/dc/terms/> .
ik:Message a rdfs:Class ; rdfs:label "Message" .
shape:Message a sh:NodeShape ; sh:targetClass ik:Message ; sh:closed true ;
  sh:ignoredProperties shape:Message-ignored-1 ;
  sh:property shape:Message-body, shape:Message-author, shape:Message-created, shape:Message-seq .
shape:Message-ignored-1 rdf:first rdf:type ; rdf:rest rdf:nil .
shape:Message-body sh:path ik:body ; sh:name "body" ; sh:order 1 ; sh:datatype xsd:string ; sh:minCount 1 ; sh:maxCount 1 ; sh:maxLength 4000 .
shape:Message-author sh:path prov:wasAttributedTo ; sh:name "author" ; sh:order 2 ; sh:nodeKind sh:IRI ; sh:minCount 1 ; sh:maxCount 1 .
shape:Message-created sh:path dcterms:created ; sh:name "created" ; sh:order 3 ; sh:datatype xsd:dateTime ; sh:minCount 1 ; sh:maxCount 1 .
shape:Message-seq sh:path ik:seq ; sh:name "seq" ; sh:order 4 ; sh:datatype xsd:integer ; sh:minCount 1 ; sh:maxCount 1 .
```

For this example the proposed shape namespace maps a base ending in `#` to the base with `-shape` before `#`; other base forms and unambiguous IRI escaping must be specified. List cells, including `sh:in` cells, are named deterministically by owner, constraint and position; collisions are refused.

An operator explicitly sources the diagram as `text/turtle` with consent to the lossy conversion, writes the result to the `.ttl` file named in the layer TOML, and opens the host. This is a proposed workflow, not an existing command. The host reads and checks that file at open, requires closed node shapes, and skolemizes it. It calls `ikigai_shacl::validate_report` directly on the stamped entry; it does not bind or call `urn:shacl:validate`. The writer supplies a Message and body; the host adds `prov:wasAttributedTo`, `dcterms:created` and `ik:seq`, all admitted by the shape. An extra predicate or a body longer than 4000 characters fails. A host accepting a diagram directly is a separate future item. Persisted Turtle must be regenerated after source or compiler changes and the host reopened to load it.

Bind the compiled shapes at the existing `urn:iki:ui:shape:type:{class}` for UI view labels, order and layout. UI forms today derive from action contracts, not those shapes: an end-to-end Message form therefore needs a future shape-to-contract adapter that exposes the body input and excludes host-stamped fields, then uses `urn:iki:ui:form:resource:{iri}` for the layer action. The same diagram can drive the adapter, but that adapter and its mapping are not implemented. The host displays validation errors; keyboard operation, error association and nonvisual access need evaluation in that host.

## Reverse face and round trips

A Turtle shapes-and-vocabulary resource can have a Mermaid view. Recognize only named profile node and property shapes, direct IRI paths, supported datatypes and node kinds, counts, names, order, targets, closed/ignored-properties, ranges, maximum length and string `sh:in`; use vocabulary for class IRIs, subclass edges, labels and notes. Emit deterministic ordering, IRIs and reserved comments. Forward then strict reverse then forward preserves the supported generated RDF triples, including named list cells and field order, irrespective of triple serialization order; it does not preserve original text, layout, ordinary comments or visibility. Reverse then forward has this guarantee only for graphs proven to be in the profile, including vocabulary and the deterministic naming scheme. SHACL alone cannot recover omitted vocabulary or original identifiers.

A read-only view of other shapes must list unsupported triples and be marked lossy; never accept it as a replacement source. A strict editable view refuses unsupported or ambiguous shapes, including complex paths, SPARQL, arbitrary ignored properties and extra triples. The reverse projection is lossy as a general media-type conversion even though the restricted graph subset has a semantic round trip.

## Resource map and cache

These names are proposals; sets are partitioned by the keyed suffix shown, and `{iri}` is the whole input resource IRI, not a profile-version path segment. Profile version is in the diagram document or an explicit argument. The UI name is an existing external integration point.

| Kind | Resource or partition | Meaning |
|---|---|---|
| Set | `urn:shacl:diagram:iri:` | Mermaid diagram atoms keyed by diagram IRI |
| Atom | `urn:shacl:diagram:iri:{iri}` | Authored diagram, `application/vnd.mermaid` face |
| Set | `urn:shacl:shape:diagram:` | Compiled graph compositions keyed by diagram IRI |
| Composition | `urn:shacl:shape:diagram:{iri}` | Resolve the diagram and project to combined `text/turtle` shapes and vocabulary |
| Set | `urn:shacl:diagram:shape:` | Reverse views keyed by shapes resource IRI |
| View | `urn:shacl:diagram:shape:{iri}` | Mermaid projection of a shapes-and-vocabulary graph |
| View | `urn:iki:ui:shape:type:{class}` | Existing UI lookup, bound by the host to the compiled class shape |

Add `urn:shacl:mermaid:transrept` in ikigai-shacl, described with `Description::transreptor(["application/vnd.mermaid"], ["text/turtle"]).lossy()`. The default declaration is lossless, but this projection drops visibility and ordinary comments. The planner selects lossy edges only with caller consent under `TransreptionPolicy` and reports the lossy step. The reverse view is likewise a projection; any separately registered reverse transreptor must declare itself lossy too. A strict semantic round trip within the profile does not turn the general edge into a lossless one.

Compilation is deterministic for its source and profile. The diagram IRI is a recorded dependency of the composition, cut by a Sink or file watcher when the diagram changes; the kernel cache handles dependency invalidation without hand-built cache keys. Inline bytes have no external dependency. Never return a partial graph as success. For persisted output such as a layer's `.ttl`, record source revision, profile and compiler version and regenerate on change; the kernel cache itself needs no compiler-version key designed here.

## Parser choice and build items

Candidate metadata below is from the respective crates.io API on 2026-12-16; age is since first publication, not evidence of maturity. License fields do not replace dependency license review.

| Candidate | Version; license | Age and assessment |
|---|---|---|
| [ferrigura-syntax](https://crates.io/crates/ferrigura-syntax) | 0.13.0; MIT | First published 2026-10-21, about eight weeks old; 18 releases. Rust class parser, but direct parser limits, AST coverage and wasm need measurement. |
| [merman](https://crates.io/crates/merman) | 0.12.5; MIT OR Apache-2.0 | First published 2026-02-23, about ten months old; headless Mermaid implementation. Evaluate its parser API, dependencies and ability to retain and reject unsupported constructs. |
| [tree-sitter-mermaid](https://crates.io/crates/tree-sitter-mermaid) | 0.3.6; MIT | First published 2026-08-18, about four months old; evaluate class grammar coverage, error recovery, native and wasm footprint and bounded traversal. |

Each item can ship and be reviewed independently; none is implemented here.

1. Specify the v1 grammar, prefixes, identifier escaping, annotations, deterministic names, errors and serialization. Add positive and negative fixtures, collision tests, closed hierarchy cases, the Message example and renderer compatibility fixtures including the directive opener.
2. Evaluate all three candidates against the fixtures, license and transitive dependencies, native/wasm, panic and stack behavior and bounded parsing. Pin an assessed version. Use a small iterative private parser only if no crate meets the requirements; its source must comment why no crate can serve. Never silently drop unsupported syntax.
3. Implement the pure compiler with byte, line length, class, field, relation, annotation, identifier, literal, output triple and output byte limits. Parse annotation JSON with `serde_json`'s enabled default recursion limit; do not enable `unbounded_depth`. Line length alone does not bound nesting. Use iterative traversal, checked arithmetic and bounded allocation. Measure numeric limits; test at and one over each limit and refuse before emitting a graph.
4. Declare the lossy endpoint and wire referenced and inline input, recorded dependency and invalidation. Test consent and selection, determinism, cache hit, Sink or watcher change, persisted-output regeneration and refusal propagation.
5. Implement strict reverse and lossy read-only views with graph-size, list-length and traversal limits; reuse `src/depth.rs` `check_shapes_structure` before recursive shape processing. Test supported graph round trips, unsupported SHACL, cycles and depth limits.
6. Exercise the Message layer workflow and future form adapter: valid stamped entry, missing body, long body, extra predicate, and changed diagram followed by regeneration and host reopen. Evaluate the actual form with keyboard and assistive technology before claiming accessibility.

## Deferrals

| Deferred | Trigger | Check by |
|---|---|---|
| Broad Mermaid syntax and ordered collections | A concrete authoring case defines RDF meaning and bounded fixtures | 2027-03-31 |
| Arbitrary SHACL reverse editing and unknown-triple preservation | A real shape set requires it and a safe preservation design is proposed | 2027-03-31 |
| Typed `sh:in`, language tags, complex paths, imports and SPARQL | A consumer supplies fixtures and bounded semantics | 2027-06-30 |
| Layer host accepting diagrams directly | File-based compilation proves useful and the host has a bounded reload design | 2027-06-30 |
| Shape-to-contract adapter, visual editor and accessible form | Compiler and host APIs exist and a host commits to usability testing | 2027-06-30 |
| Parser and numeric limits | Fixture corpus and native/wasm measurements are available | 2027-03-31 |

## Decisions for Brian

1. Approve the strict comment-annotated profile, registered media type and explicit refusal of unsupported syntax.
2. Approve one combined Turtle graph, closed-layer restrictions and the rule refusing subclass-only fields under closed parents; decide how consumers supply vocabulary triples in the data graph.
3. Approve lossy transreptor declarations and caller consent, plus strict semantic round trips for the supported profile and visibly lossy read-only views otherwise.
4. Assign ownership and schedule for parser evaluation, bounded resource wiring, persisted layer output and the UI contract adapter. Parser choice, numeric limits and accessibility results remain open.
