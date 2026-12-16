# Mermaid class diagrams as SHACL resources

Status: design spike, 2026-12-16. This proposes a deliberately small, versioned profile;
it is not an implementation or a claim of Mermaid, SHACL, or accessibility conformance.

## Evidence and scope

The [merweb README](https://github.com/KNowledgeOnWebScale/merweb) describes generating both
shapes and vocabularies, mapping attribute and relationship cardinalities to counts, and
using annotations for types, labels and comments. This reproduces the *documented premise*,
not a runtime execution or a test of its output. It is sufficient to evaluate the proposed
approach; no merweb code or examples are copied. Treat its ideas as inspiration only, as
requested; do not import its implementation. Its README states a license, but that is not a
license review of its files.

The [Mermaid class diagram syntax](https://mermaid.js.org/syntax/classDiagram.html) documents
classes, members, relationships, cardinality labels, notes and whole-line `%%` comments. These
are presentation constructs, not a SHACL semantics. The [IANA registry](https://www.iana.org/assignments/media-types/media-types.xhtml)
lists `application/vnd.mermaid`, so use that registered type, not `text/vnd.mermaid`.
[SHACL](https://www.w3.org/TR/shacl/) specifies the constraints below; [RDF Schema](https://www.w3.org/TR/rdf-schema/)
specifies vocabulary terms and their entailment semantics. The [ferrigura-syntax documentation](https://docs.rs/ferrigura-syntax/latest/ferrigura_syntax/)
claims a Rust class parser, a candidate to evaluate, not proof of bounded behavior or suitability.
All sources were read on 2026-12-16.

## Profile and mapping

Version 1 accepts a strict subset of `classDiagram`; unknown semantic syntax, ambiguous
identifiers, duplicate declarations with conflicting meanings, and invalid annotations are
errors, never silently discarded. A diagram must declare an absolute base IRI and profile
version in comments. Local identifiers are unique ASCII identifiers; mint class and property
IRIs from the base and identifiers with a specified escaping algorithm. A property identifier
is globally unique within a diagram, or explicitly assigned an absolute IRI; reuse with
conflicting types is an error. Shape IRIs live in a separate deterministic namespace derived
from the base, not in the vocabulary namespace. Reject collisions. These rules are proposed
for implementation and need test vectors before stabilization.

| Input | Shapes | Vocabulary and interpretation |
|---|---|---|
| `class C` | Named `sh:NodeShape`, `sh:targetClass C` | `C a rdfs:Class`; no default closed shape |
| `+String name` in C | Property shape on C, `sh:path name`, `sh:datatype xsd:string` | `name a rdf:Property`; primitive types use a fixed table (`String`, `Integer`, `Decimal`, `Boolean`, `Date` to their XSD datatypes). Unknown types are errors. Visibility is presentation only; methods are refused. |
| Field count annotation | `sh:minCount` and/or `sh:maxCount` | Omitted bounds mean zero and unbounded. Counts are nonnegative integers, min <= max. RDF counts distinct value nodes, not UML list positions. |
| `C --> "0..1" D : p` | Property shape on C, `sh:path p`, `sh:class D`, min 0, max 1 | `p a rdf:Property`; the label is a required property identifier. Only directed `-->` is accepted for properties; the cardinality at D constrains C's values. Absent cardinality is 0..*; accept `1`, `0..1`, `*`, `1..*`, and `n..m` with numeric bounds. A cardinality at C requires an explicit inverse property and is refused in v1. |
| `Parent <|-- Child` | No copied properties or extra shape constraint | `Child rdfs:subClassOf Parent`. SHACL's class/target semantics consider subclass paths available in the data graph; the application must supply the vocabulary in that graph or materialize the subclass triples. This is not shape inheritance. |
| `note for C "..."` | None | `C rdfs:comment` plain literal; unattached notes are presentation only. Multiple notes give multiple comments. |

RDFS `domain` and `range` infer types rather than validate values, so v1 does not generate
them implicitly. Association aggregation, composition, bidirectional links, arbitrary labels,
class-typed fields, generics, operations, directives and executable links are refused until
their semantics are specified. Styling and direction can be ignored only when explicitly
listed as presentation-only in the profile; do not mistake them for constraints.

Mermaid has no native closed-shape, numeric value-range, or `sh:in` constraint semantics.
Use whole-line comments, ignored by Mermaid renderers, with a reserved prefix and a strict
JSON object per line, for example:

```mermaid
classDiagram
%% ikigai-shacl: {"version":1,"base":"https://example.org/contact#"}
%% ikigai-shacl: {"class":"Contact","closed":true}
%% ikigai-shacl: {"class":"Contact","field":"name","minCount":1,"maxCount":1}
%% ikigai-shacl: {"class":"Contact","field":"age","minInclusive":0,"maxInclusive":130}
%% ikigai-shacl: {"class":"Contact","field":"status","in":["active","inactive"]}
class Contact {
  +String name
  +Integer age
  +String status
}
```

The header occurs exactly once; annotation targets use declared identifiers, are independent
of source order, and each key occurs at most once per target. Unknown keys, duplicate keys,
wrong JSON types, invalid IRI, unsupported datatype and incompatible constraints refuse the
whole input with a location. `in` strings here are `xsd:string` literals; numeric bounds are
integer literals for integer fields. Other RDF terms require a future typed encoding. Closed
emits `sh:closed true` and `sh:ignoredProperties ( rdf:type )`; its allowed paths are precisely
the explicitly declared property shapes. In particular, a subclass does not inherit the
parent's allowed properties in a closed shape; declare them on the subclass or refuse that
model. No network fetch, imports, external contexts, or execution is needed. The comments
are invisible in the rendered diagram, so the editor must also expose them as readable text.

## Example: a layer and a form

Compile the Contact diagram above to a combined Turtle graph containing, in addition to the
class and property declarations, the following equivalent shape fragment:

```turtle
@prefix ex: <https://example.org/contact#> .
@prefix shape: <https://example.org/contact-shape#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
shape:Contact a sh:NodeShape ; sh:targetClass ex:Contact ; sh:closed true ;
  sh:ignoredProperties ( rdf:type ) ;
  sh:property [ sh:path ex:name ; sh:datatype xsd:string ; sh:minCount 1 ; sh:maxCount 1 ],
    [ sh:path ex:age ; sh:datatype xsd:integer ; sh:minInclusive 0 ; sh:maxInclusive 130 ],
    [ sh:path ex:status ; sh:datatype xsd:string ; sh:in ( "active" "inactive" ) ] .
```

Here the proposed shape namespace rule maps a base ending in `#` to the same base with
`-shape#` appended before the fragment marker; other base forms must be specified before
implementation. A layer resolves the diagram resource, compiles it, and supplies its Turtle as
`shapes` to `urn:shacl:validate` along with the instance data. For example, a Contact with a
name and `ex:age 131` fails the inclusive maximum; an unlisted predicate fails closed.
An ikigai-ui form reads the *same compiled shapes*: a required name field, an integer input
with range hints, and an optional status choice. It submits RDF with `rdf:type ex:Contact`
and displays the actual validation report. The form is a proposed consumer, not a currently
implemented integration; constraints remain authoritative at validation, even if a control
cannot express them. Labels, keyboard operation, error association, and nonvisual access
need evaluation in that host, not inference from this example.

## Reverse face and round trips

A Turtle shapes resource can have a Mermaid face. Recognize only the profile's named node
shapes, direct IRI paths, supported datatypes, counts, class targets, closed/ignored-properties,
ranges and string `sh:in`; use accompanying vocabulary for class names, subclass edges and
comments. Emit deterministic ordering and the reserved comments. The forward-then-reverse
contract is semantic equivalence of the supported generated triples (modulo blank-node identity
and triple order), not original text, layout, comments, visibility, or ordering. Reverse then
forward has that guarantee only for graphs proven to be in the profile, including vocabulary;
SHACL alone cannot recover omitted vocabulary or the original field names. A read-only view
of other shapes must clearly list unsupported triples and be marked lossy; it must not be
accepted as a replacement source. An editable lossless face must refuse unsupported or
ambiguous shapes, including complex paths, SPARQL, arbitrary ignored properties and extra
triples, rather than silently delete them. Avoid promising arbitrary SHACL round trips.

## Resource map and cache

Names are proposed, singular and type first; keyed partitions are logical resource keys, not
claims that these resources exist today.

| Kind | Proposed resource or partition | Inputs and dependency |
|---|---|---|
| Set | `diagram:mermaid` | Diagram collection, partitioned by stable diagram IRI; each atom has an `application/vnd.mermaid` face. |
| Atom | `diagram:mermaid/{diagram-id}` | Authored text and its revision/thread. |
| Composition | `shape:compile/{diagram-id}/{profile-version}` | Resolve the diagram atom; compile shapes and vocabulary together as `text/turtle`. This is transreption, not a second authored copy. |
| View | `shape:diagram/{shape-id}/{profile-version}` | Resolve a shapes-and-vocabulary graph; present the supported profile as `application/vnd.mermaid` with explicit loss status. |
| Composition | `report:validation/{data-id}/{shape-id}` | Existing `urn:shacl:validate` consumes data and compiled shape graph; this row describes its role, not a new endpoint. |
| View | `form:shape/{shape-id}` | UI consumes compiled shape, keyed by shape identity and revision; form state belongs to the host. |

The precise ikigai identifiers and API need alignment with the host before implementation.
Compilation is pure for source bytes, profile, base and compiler version. Cache keys include
all of them and any resolved input identity; no ambient clock, network or locale. A referenced
diagram contributes its dependency thread to the compiled result; changing it cuts that thread
and recomputes downstream shapes, form metadata and validation. Inline source has no external
thread. Never cache partial output or an error as a successful graph. Pin the compiler/profile
version so upgrades invalidate output; canonical ordering makes repeated output stable.

## Build items

Each item can ship and be reviewed independently; none is implemented by this spike.

1. Specify the v1 grammar, identifier and annotation encoding, shape namespace, errors and
   deterministic serialization; add positive, negative, collision and Mermaid-renderer
   compatibility fixtures. Include closed shapes and the Contact example.
2. Evaluate `ferrigura-syntax` against those fixtures, license, dependency footprint, native
   and wasm builds, panic/stack behavior and bounded parsing. Prefer a small iterative parser
   for the strict subset if those guarantees cannot be established; never accept a parser's
   unsupported constructs by dropping them. Pin an assessed version.
3. Add a pure compiler and Turtle face with byte, line length, class, field, relation,
   annotation, identifier, literal, output triple and output byte limits. Check input bytes
   before parsing; use iterative traversal, checked arithmetic and bounded allocations. Pick
   numeric limits from measurement before shipping. At each limit test exactly-at and one-over;
   refuse with a typed, located error before emitting any graph, never truncate.
4. Wire referenced and inline source into the resource and dependency thread; test same input
   determinism, cache hit, diagram edit invalidation, profile upgrade and refusal propagation.
5. Add a strict reverse face with graph-size, list-length and traversal bounds, round-trip graph
   comparisons and explicit loss diagnostics. Test unsupported SHACL and malicious cyclic lists.
6. Integrate the example with the validator and a host form; test valid data, missing required
   name, age 131, extra predicate and a changed diagram invalidating compiled output. Evaluate
   the actual form with keyboard and assistive technology before claiming accessibility.

## Deferrals

| Deferred | Trigger | Check by |
|---|---|---|
| Broad Mermaid syntax, associations in both directions and collection ordering | A concrete authoring case requires one and defines its RDF meaning | 2027-03-31 |
| Arbitrary SHACL reverse editing and preservation of unknown triples | A real shape set cannot use the strict profile and a safe preservation design is proposed | 2027-03-31 |
| Typed `sh:in`, language tags, complex paths, imports and SPARQL | A consumer supplies fixtures and bounded semantics | 2027-06-30 |
| Visual diagram editor and accessible form integration | The compiler and host APIs exist and a host commits to usability testing | 2027-06-30 |
| Parser choice and numeric resource limits | Fixture corpus and native/wasm measurements are available | 2027-03-31 |

## Decisions for Brian

1. Approve the strict comment-annotated profile and registered media type, or choose a
   different authoring syntax before the grammar is fixed.
2. Approve one combined Turtle graph and the explicit subclass/closed-shape behavior; decide
   whether consumers can reliably supply vocabulary triples to validation's data graph.
3. Approve strict lossless editing plus a visibly lossy read-only reverse view, rather than
   claiming general SHACL round trips.
4. Choose ownership and schedule for the bounded parser evaluation, resource wiring, and UI
   integration; no parser, resource name, numeric limit or accessibility result is final yet.
