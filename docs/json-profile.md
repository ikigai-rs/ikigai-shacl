# JSON Schema and SHACL profile v1

This specifies build item 1 of the [conversion design](design/json-schema-shacl-transreption.md).
The Rust module `ikigai_shacl::json_profile` implements the JSON reader and instance encoder.
The schema and manifest rules below are contracts for future adapters. No endpoint, schema
compiler, reference resolver, OpenAPI selector or conformance claim ships here.

Use `parse(bytes)` for one JSON document. Use `encode(data, base, context, annotations)` for
one instance. The base is a string and the other three arguments are UTF-8 JSON bytes.
For example, `encode(br#"{"name":null}"#, "https://example.org/contact/", b"{}", b"{}")`
returns a focus IRI, a graph with an object marker and a name edge to the null sentinel,
and a name-to-predicate map. A successful parse says nothing about schema validity.

## Scope and schema admission

Profile IRI `urn:iki:json:v1:profile` fixes encoding `urn:iki:json:v1:encoding`.
Below, `j:` means `urn:iki:json:v1:`. Bind the profile, absolute base, pinned offline
context and canonical document IRI in configuration. A changed configuration requires
a distinct binding. Both directions are explicitly **lossy**. Each takes only `content`
and `as`. Forward maps `application/schema+json` to a single `text/turtle` shapes and
manifest graph. Reverse takes the complete graph and returns one schema. Equivalence
means equal validation outcomes on admitted instances within bounds. Source spelling,
shape layout and diagnostics can differ.

Validate the dialect and schema before translation, including unused definitions.
Use JSON Schema 2020-12 with `https://json-schema.org/draft/2020-12/schema` specified
by root `$schema` or fixed by the binding. Only the following forms are admitted.

| Form | Required interpretation |
|---|---|
| Schema | A JSON object with a single explicit string `type` of `object`, `string` or `boolean` at every schema location. The root must declare `object`. Match objects by requiring `j:kind` with value `j:object` even for an empty schema of that type. Use an explicit focus target and nested `sh:node`. |
| Object | Optional `properties` map of schemas and `required` array of distinct names. For each name in their union use a simple predicate path and `sh:maxCount 1`, adding `sh:minCount 1` if required. A required-only name has no value constraint. Other names stay open. |
| String or boolean | Require `sh:datatype` of `xsd:string` or `xsd:boolean`. Allow nonempty `enum` of distinct values of that type, or one `const` of that type, as `sh:in` on the value. Refuse both together. Absence still passes for an optional member. |
| String only | `minLength` and `maxLength` are nonnegative integral values up to 2,147,483,647. Apply the corresponding SHACL lengths in Unicode scalar values. |
| Identity and links | Optional absolute fragment-free root `$id` sets the canonical resource IRI. Allow `$defs` maps and local `$ref` to schema locations only. Apply every sibling constraint as well as the referenced shape. |
| Metadata | Preserve string `title`, `description`, `$comment`, `format`, arbitrary JSON `default`, and the IRI annotations below. Never insert a default or assert a format. |

Refuse every other keyword, wrong-type keyword or malformed value at its pointer.
This includes boolean schemas, unions, array, null and numeric types or assertions,
patterns, combinators, conditionals, dependencies, explicit `additionalProperties`,
unevaluated or content keywords, unknown vocabularies and format assertions.
An instance can contain any encodable value, including in an open object. A mismatch
with a supported type is a validation failure. Unsupported schema semantics are a
conversion refusal. No OpenAPI dialect extensions are admitted here. Operation metadata
cannot authorize transport or execution. A host binding must separately do that.

Decode a local fragment once as percent-encoded UTF-8 after the leading `#`, then as an
RFC 6901 pointer. The root pointer is empty. Escape `~` as `~0` and `/` as `~1` in each
token, then join with leading slashes. Reject malformed escapes, nested identifiers,
anchors, dynamic scope, missing targets, external references and cycles. Traverse
iteratively by (canonical resource IRI, pointer), tracking the active path separately
from completed nodes. Reuse completed shapes without inlining. Check the hop bound
on every path, including the remaining depth through cached targets.

## Names and mapping

Use one injective mapping across the document and instance. Compare decoded strings
exactly, without Unicode normalization, case folding or IRI rewriting.

1. The context argument is the pinned **contents** of an offline JSON-LD context, a
   flat object of nonempty terms to absolute IRI strings, for example
   `{"name":"https://schema.org/name"}`. Reject keys beginning with `@`, aliases of
   keywords, coercion objects, arrays and remote contexts. Perform no expansion or fetch.
2. A schema under `properties` can carry `x-iki-iri`, an absolute predicate IRI string.
   Collect these into the annotations argument, a flat JSON object keyed by original
   member name. Repeated declarations must agree, including with the context.
3. Otherwise append the encoded name to the required absolute base ending in `/` or
   `#`. Keep ASCII letters, digits, `-`, `_`, `.` and `~`. Encode all other UTF-8
   bytes as uppercase `%HH`, including `%` and `/`. Encode every dot in the names
   `.` and `..`. The empty name yields the base itself.

Check all configured names even when absent. Refuse two distinct names sharing a
predicate, including collisions with generated names. Before preflight, seed the
encoder's annotations map with **all** schema mappings, including required-only and
generated ones, so an extra member cannot impersonate an absent property. Reserve
the entire `j:`, RDF syntax (`http://www.w3.org/1999/02/22-rdf-syntax-ns#`) and SHACL
(`http://www.w3.org/ns/shacl#`) namespaces for internal use. Never infer vocabulary
membership from a generated name.

An object schema may supply an absolute descriptive class IRI as `x-iki-class`.
Otherwise use the base plus `class/`, the encoded canonical resource IRI, `/` and
the encoded schema pointer. No class entails an instance `rdf:type`. Use the same
segment encoding for shape IRIs, base plus `shape/` plus encoded source pointer.
Append `/property` for a property shape, using the property's schema pointer or its
`required` array entry pointer for a required-only member. Append `/list/N` to the
owning shape for zero-based enumeration cells. All generated graph nodes are skolem
IRIs. No blank nodes are allowed.

## Instance graph

Emit N-Triples (also Turtle). The returned focus is node 0. A container root uses
that node directly. A scalar root has one `j:value` edge from it to the scalar term.

| Value | Representation |
|---|---|
| Object | A distinct node with `j:kind j:object` and one outgoing mapped edge per present name. Absence emits no edge. |
| Array | A distinct node with `j:kind j:array` and a `j:item` edge to a fresh node for every position. Each item has one zero-based `j:index` as `xsd:integer` and one `j:value`. Indices are contiguous and unique. Empty containers retain their kind. |
| Null | The IRI `j:null`. |
| Boolean | Canonical `true` or `false` as `xsd:boolean`. |
| String | Untagged `xsd:string` with exactly the decoded Unicode scalar sequence. |
| Number | A literal of datatype `j:number`. Write an optional minus, integer coefficient without leading or trailing zeros, lowercase `e` and signed decimal exponent without plus or redundant zeros. Zero is always `0e0`. |

Move the decimal point out of the coefficient, subtracting the fractional digit count
from the exponent, then add back each removed trailing zero. Thus `1`, `1.0` and
`10e-1` all give `1e0`. Never round through floating point or expand an exponent.

Let `H` be BLAKE3 rendered as `b3:` and 64 lowercase hexadecimal digits. Hash each of
the original data, base, context and annotations byte sequences, in that order.
Join the four rendered hashes with LF separators and hash the result. Append that
rendered hash, a colon and the decimal node number to `j:`. Allocate in preorder,
visiting object keys in ascending UTF-8 byte order and arrays in index order, item
before child. Identical inputs give identical names. Different JSON spellings may
change node names while preserving value equality. To recover a value, invert the
predicate map, follow the kind or scalar edge, and order items by index. Refuse
missing, shared or extra structure, ambiguous mappings and noncanonical terms.

## In-graph manifest schema

One manifest subject `j:manifest` in the shapes graph carries the following closed
set of predicates. Each row lists required single values unless marked repeated.
All strings are untagged `xsd:string`. All links are IRIs. Record subjects are
`j:source/N` and `j:mapping/N`, numbered from zero in ascending pointer and decoded
name order respectively. No record may be shared or orphaned.

| Subject | Predicates and objects |
|---|---|
| Manifest | `j:profileId` → `j:profile`, `j:encodingId` → `j:encoding`, `j:dialect` → dialect IRI, `j:base` → base IRI, `j:resource` → canonical resource IRI, `j:root` → root shape IRI, `j:rootPointer` → pointer string |
| Manifest | `j:inputDigest` and `j:contextDigest` → rendered H strings over the original schema and context bytes respectively. `j:document` → original UTF-8 schema as a string, so the input digest and all source records can be checked offline. |
| Manifest | `j:source` → one record per schema location, including the root and definitions. `j:mapping` → one record per mapped name, possibly none. |
| Source record | `j:pointer` → canonical pointer string, `j:shape` → shape IRI, `j:annotations` → JSON object string containing exactly the metadata at that location, including `{}` if empty. Object schemas also require `j:class` → descriptive IRI. |
| Mapping record | `j:name` → decoded member string, `j:predicate` → predicate IRI, `j:origin` → one of `j:context`, `j:annotation`, `j:generated` according to precedence. |

Treat the manifest as untrusted. Check cardinalities, datatypes, configuration and
digests, then rederive the complete mapping, records and shapes from the bounded
source. Compare JSON metadata by value and triples as a set. Reject any discrepancy,
unknown profile, missing manifest, unrelated target, complex path, extra constraint,
SPARQL or arbitrary graph. A digest alone confers no trust. The reverse adapter
must check the shapes even when the original document is present.

## Provisional limits and refusals

All maxima are inclusive and subject to measurement. One operation shares a budget
across inputs. Refusal returns no partial graph, manifest or report.

| Limit | Maximum and accounting |
|---|---|
| `MAX_INPUT_BYTES` | 1,048,576 combined bytes before parsing, including base and both maps for encoding |
| `MAX_DEPTH` | 64 open arrays and objects, counted before parsing outside quoted strings with escapes recognized |
| `MAX_NODES` | 10,000 JSON values, including every container and scalar, excluding keys. This conservatively bounds schema nodes too. |
| `MAX_EXPONENT` | 1,000,000 absolute magnitude for both written and normalized exponents |
| `MAX_IRI_BYTES` | 4,096 UTF-8 bytes per base or predicate, including generated ones |
| `MAX_WORK` | 100,000 units. Charge one per JSON event including keys, closing delimiters and EOF, plus two per triple and one per started 64 bytes of each serialized line including LF. |
| `MAX_TRIPLES` | 15,000 emitted triples |
| `MAX_OUTPUT_BYTES` | 4,194,304 serialized graph bytes |

Future adapter limits also include 1,024 reference edges and 64 reference hops.
Charge each schema visit and edge traversal against translation work. Bound embedded
documents and metadata under the same operation budget. Apply the validator's
independent shape, data recursion and work guards before validation. The lower
applicable bound wins.

The Rust `Refusal` identifies the input, nearest known JSON Pointer (empty for the
document or request) and a typed reason. Syntax offsets count bytes from zero.
Display text escapes the pointer and gives a recovery step.

| Reason | Recovery |
|---|---|
| `Syntax`, `Duplicate` | Send one UTF-8 JSON value, with valid surrogate pairs and unique decoded names. YAML syntax, comments and nonfinite numbers are refused. |
| `Mapping`, `InvalidIri`, `Reserved` | Use flat offline maps, absolute IRIs outside reserved namespaces and a delimited base. |
| `Conflict`, `Collision` | Agree on one IRI per name and distinct IRIs across names. |
| `Limit` | Reduce the named quantity to the reported maximum, or split independent inputs. |
| Schema or dialect (future adapter) | Name the invalid or unsupported keyword, type or dialect and pointer. Correct the schema or use a validator supporting that feature. |
| Reference (future adapter) | Identify the offending link and cause. Supply a resolvable acyclic local pointer within both limits. |
| Manifest or graph (future adapter) | Identify the inconsistent field or graph term. Regenerate the complete graph with the matching configuration. |
