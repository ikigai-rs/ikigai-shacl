# JSON Schema, OpenAPI, and SHACL transreption

Status: design proposal, 2026-12-16. No implementation or conformance claim. Ledger #5035 follows the KNoWS evaluation in ledger #5025. This spike uses ideas, not code, from json-schema-ld. It proposes an explicitly limited, fail-closed profile rather than claiming that either language is a general representation of the other. “Exact” below means the same validation result for instances admitted by the representation profile and limits, not identical diagnostics or schema text.

## Evidence and starting point

Source inspection reproduces the review finding: [MCP](https://github.com/ikigai-rs/ikigai-cli/blob/88c7bc21cbdf3cd243e3ecd4691982172a213e18/crates/ikigai-mcp/src/lib.rs#L610) and [web](https://github.com/ikigai-rs/ikigai-cli/blob/88c7bc21cbdf3cd243e3ecd4691982172a213e18/crates/ikigai-web/src/lib.rs#L3813) already write JSON Schema independently. MCP maps integer, decimal and double; web also maps int, long and float. MCP types defaults and enum values; web emits strings. MCP emits closed argument sets and dependencies. [Core's constraint component mapping](https://github.com/ikigai-rs/ikigai-core/blob/main/crates/ikigai-core/src/check.rs#L177) already associates contract violations with SHACL components; it is a useful semantic cross-check, not a shapes generator. [TypeScript's zod adapter](https://github.com/ikigai-rs/ikigai-ts/blob/main/src/zod.ts) derives ArgSpecs through JSON Schema but rejects nested objects, arrays and unions. [The UI form reader](https://github.com/ikigai-rs/ikigai-ui/blob/9b9cebcc242985c70efb11fdbfd9e91ab38e856a/src/form.rs#L29) builds core contract types from a limited OpenAPI request body and then its form model; SHACL support is prospective. Its source evaluates `openapiv3` and `oas3` and explains why neither was adopted. The validator bounds shape and data recursion ([depth.rs](../../src/depth.rs)); those bounds do not bound incoming JSON or reference resolution.

## Contract and identity

Core's [`Description::transreptor(from, to)`](https://github.com/ikigai-rs/ikigai-core/blob/main/crates/ikigai-core/src/describe.rs#L2338) defaults to lossless, and its invocation carries `content` and `as` only. Propose two separately declared, **lossy** transreptors: `application/schema+json` to `text/turtle`, and `text/turtle` to `application/schema+json`. Lossy is honest because the inverse promises validation equivalence, not preservation of every input byte or schema structure. Each binding fixes a versioned profile, absolute base IRI and offline pinned context in its configuration, identified in its endpoint description; callers do not pass extra arguments. The forward output is one Turtle graph containing both shapes and manifest triples. The reverse consumes that complete graph as its one `content` and emits one JSON Schema document. The manifest records profile/version, input digest, dialect, mapping, root shape, canonical source pointers and annotations; validate it as untrusted input against the graph. Refuse unknown profiles, a mismatched manifest or an unsupported graph atomically. Arbitrary SHACL has no such provenance; do not silently weaken it. The configuration and output's manifest must agree; changed configuration requires a distinct binding. A separate endpoint is needed for per-request configuration or multiple inputs, not an extra transreptor argument.

Use a documented JSON-to-RDF instance encoding that is bijective up to JSON Schema value equality shared by conversion, preflight and reverse conversion. Objects are distinct nodes with one predicate per JSON member; arrays are distinct nodes with an ordered, indexed sequence of item nodes, preserving duplicates and empty arrays; null has its own sentinel node, distinct from absence. Booleans, strings and arbitrary-precision JSON numbers have canonical typed literals, retaining numeric value equality (including `1` and `1.0`). Root scalars also have an explicit focus node/value. Restrict the first exact profile to object roots, string and boolean scalar properties, and nested objects with explicit `type`; reject arrays, null and numeric assertions until their encoding and validator semantics are proven. This conservative release boundary matters: RDF sets otherwise collapse duplicate array entries, and an omitted JSON property is not JSON null. Do not infer `rdf:type` from an object schema; use an explicit focus node and `sh:node`, and emit a class annotation only when deliberately supplied. The manifest must specify JSON-to-RDF encoding; ordinary JSON-LD expansion alone is not this encoding.

Resolve property IRIs in order: a caller-supplied, offline pinned JSON-LD context mapping, then an explicit supported IRI annotation, then a required absolute base IRI with a deterministic percent-encoded member-name segment. Class IRIs come only from explicit context/annotation or a stable base plus the schema's canonical resource URI and JSON Pointer; they are descriptive, not automatically type assertions. Resolve conflicts by refusal, including two names mapped to the same predicate, reserved encoding terms, invalid/nonabsolute IRIs, context aliases or coercions that cannot preserve the encoding. Record original member names and pointer escaping; do not equate a generated IRI with a known vocabulary term. No remote context fetching. The named profile must define the exact supported context and annotation syntax before implementation.

## Forward mapping

JSON Schema keywords apply only to their instance types; an absent `type` does not assert one. Require explicit non-union types in the first profile, including in branches, and reject keywords whose type-conditional behavior would otherwise be lost. Preserve schema annotations as metadata, not assertions. `default` is never inserted during validation. Boolean schemas `true` and `false` need explicit always-pass/always-fail shapes and tests before support; refuse them initially.

| JSON Schema 2020-12 | Proposed SHACL mapping and boundary |
|---|---|
| `type: object`, `properties`, `required` | Node shape with one `sh:property` per known predicate, `sh:maxCount 1`, and `sh:minCount 1` for required names. Add an unconstrained property shape for a required name absent from `properties`; absence of `required` means optional. Preserve open object behavior: extra members remain permitted unless an exactly representable closure is specified. Each object property points via `sh:node` to its nested shape. Refuse object constraints that need a closed-world or name-dependent mapping until proven. |
| `type: string`, `boolean` | `sh:datatype xsd:string` / `xsd:boolean`, using the profile's canonical encoding. JSON strings have no language tag. Refuse other RDF literal forms on the inverse. |
| `integer`, `number`, `null`, type arrays | Deferred: numerical comparison, integer value semantics and union/null preservation require a proved encoding and comparison behavior; refuse, rather than treating integer as an XSD lexical type or null as missing. |
| Scalar `enum`, `const` | On a typed value shape, `sh:in` with canonical RDF terms; `const` uses a singleton `sh:in` on the property shape, so absence stays valid unless required. Refuse object/array values and numeric equality until supported; verify enum equality against JSON semantics. |
| `minLength`, `maxLength` | `sh:minLength` / `sh:maxLength` on strings; verify Unicode character counting on both validators. |
| `pattern` | Candidate `sh:pattern` only for a documented, tested intersection of ECMA-262 and SHACL/SPARQL regex semantics, including unanchored matching; reject patterns outside it, never rewrite silently. Initially refuse all patterns until that checker exists. |
| `minimum`, `maximum`, exclusive bounds, `multipleOf` | Numeric bounds may use corresponding SHACL inclusive/exclusive comparisons once numeric value spaces are proven; `multipleOf` has no portable SHACL Core equivalent. Initially refuse all numeric assertions. |
| `items`, `prefixItems`, `minItems`, `maxItems`, `uniqueItems`, `contains` | RDF repeated predicates cannot preserve JSON order, empty arrays or duplicates. The indexed array encoding needs constraints over item positions and equality, potentially SHACL-SPARQL or a dedicated validator. Refuse arrays and all array assertions in the first profile. |
| `$ref`, `$defs`, `$id`, `$anchor` | Resolve against the schema resource base according to 2020-12, including sibling keywords, then link shapes via `sh:node` without inlining. The first profile accepts local JSON Pointer references only, using RFC 6901 escaping; refuse nested `$id`, anchors, dynamic references, unresolved references, external resources and cycles. `$defs` alone is not an assertion. |
| `allOf`, `anyOf`, `oneOf` | Candidate `sh:and`, `sh:or`, `sh:xone`, respectively, over shapes applied to the same encoded value. Exact-one requires counting all matching branches, including overlaps. Initially refuse combinators until branch interaction and validator parity are tested. |

Other assertions or applicators, including `not`, conditionals, `dependentSchemas`, `dependentRequired`, `patternProperties`, `additionalProperties` other than its implicit open behavior, `propertyNames`, `unevaluatedProperties`, content assertions and nontrivial vocabularies, are refused by name and source pointer. This includes unknown keywords unless an explicitly supported vocabulary declares them annotation-only. `format` is annotation-only in the selected 2020-12 profile; reject a required format-assertion vocabulary rather than silently ignoring it. Validate the schema and its dialect first. The OpenAPI dialect's annotations need an explicit allowlist. Unknown required vocabularies and unsupported `$schema` are refusals. This profile deliberately covers less than all of 2020-12; each proposed extension needs independent equivalence evidence.

## Reverse and shared projection

Read only the profile's recognized node/property shapes, simple IRI paths and exact datatype, cardinality, `sh:node`, `sh:in` and length patterns; use the manifest to distinguish a property constraint from a value constraint and to restore JSON names and root semantics. Reject unrelated targets, arbitrary paths, class inference, language tags, SPARQL, unrecognized constraints, ambiguous multiplicity, or graph/manifest mismatch. Targets are graph selection, not JSON assertions. Preserve JSON annotations and source structure where recorded, but promise validation equivalence, not byte-for-byte schema round trips. Reverse export of arbitrary hand-authored shapes is deferred.

Use a versioned schema IR richer than `ActionSpec`/`ArgSpec`: contracts describe named wire inputs, whereas arbitrary schema supports nested objects, value constraints and reference structure that ArgSpec cannot preserve. Adapt contracts and recognized SHACL plus manifest into that IR, and use one JSON Schema emitter. Migrate **both** Rust writers with before/after fixtures, explicitly resolving the datatype and typed-value drift. Keep MCP's [`COMBINATORS`](https://github.com/ikigai-rs/ikigai-cli/blob/88c7bc21cbdf3cd243e3ecd4691982172a213e18/crates/ikigai-mcp/src/lib.rs#L744) compatibility placement in the MCP adapter: root combinator rules go in descriptions while server validation remains authoritative. Preserve open arguments, lists, groups, dependencies, defaults and typed enum behavior or explicitly refuse an unrepresentable export; do not make core depend on transports.

The IR is a **superset** of the first SHACL profile. That profile covers scalar string/boolean fields, requiredness, scalar enums and defaults as annotations, nested objects and lengths. It does not cover integer/number, lists, groups, `dependentRequired`, or either closed `additionalProperties: false` or MCP's open string-valued `additionalProperties`. Thus ordinary MCP contracts using those features cannot take the SHACL path initially, even though the shared emitter must retain them. This boundary is a release constraint, not a claim that all ArgSpecs round-trip through shapes. First-profile shapes must use constraints implemented by the no-default-features core-only wasm validator; validate this before accepting a keyword.

## OpenAPI and actions

Read only OpenAPI 3.1, respecting `jsonSchemaDialect` and a schema resource's `$schema`; support the OAS base dialect only where its extra keywords are known annotations. Select a request or response media type and schema explicitly by document identity, operation identity and status/media type; do not merge responses or treat the whole OpenAPI document as a schema. Resolve OpenAPI Reference Objects under their own rules, separately from JSON Schema `$ref`. Refuse unsupported dialects, non-JSON media types and unresolved/ambiguous references. The first UI integration selects an `application/json` request body. Schema conversion alone does not grant network access or perform an invocation.

An operation may produce a non-executable `ActionSpec` description: map path parameters to binding-source `ArgSpec`s and query and header parameters to `InputSource::Argument`, with their HTTP location and serialization retained in binding metadata; preserve name, requiredness, scalar type and serialization. Refuse cookie parameters, unsupported location/serialization or collisions unless the contract and binding can represent them exactly. For a JSON object request body, create the body carrier and `Arguments::Envelope(carrier)` with body fields as by-value inputs, following [MCP's envelope carrier](https://github.com/ikigai-rs/ikigai-cli/blob/88c7bc21cbdf3cd243e3ecd4691982172a213e18/crates/ikigai-mcp/src/lib.rs#L707); Because the envelope treats non-carrier by-value inputs as body fields, refuse operations combining a body with query or header parameters until a binding can distinguish them; also refuse nested/array or non-object bodies and body/parameter name collisions when not representable. Preserve method, server, path, responses, security and operation identity as operation metadata; do not pretend the contract alone expresses all HTTP semantics. UI's existing reader constructs the same core contract types, but only for its documented subset. A host binding must separately authorize and implement transport and invocation; conversion grants no network access and issues no tokens.

## Bounded resolution

Accept JSON only in the first profile; refuse YAML, including anchors and aliases. The walkthrough uses JSON, matching UI `from_openapi`, which parses JSON only. A later YAML decoder must bound the nodes it produces after alias expansion, not just source tokens. Treat schema, OpenAPI, context, manifest and data as untrusted request input. Proposed defaults, subject to measurement: 1 MiB combined input bytes, 64 syntax nesting levels, 10,000 schema nodes, 1,024 reference edges, 64 reference hops and 100,000 translation work units; cap generated triples and output bytes too. Enforce byte limits before parse, parser nesting while parsing, and node/edge/work limits during an iterative traversal. Cache by canonical resource URI and pointer; keep both an active path and visited set so a repeated acyclic reference is not mistaken for a cycle. Detect cycles deterministically and refuse with pointer and bound; do not expand recursively or fetch network resources. All dependencies must be supplied in a bounded, caller-authorized local bundle in a future external-reference profile. Output must also pass this repository's existing shape and data recursion guards; a lower limit wins. Exhaustion is a typed refusal, with no partial success. Bound graph validation separately; a successful translation is not permission for unbounded validation.

## Walkthrough: proposed preflight to a form

Given this selected OpenAPI request body:

```json
{"openapi":"3.1.0","info":{"title":"Contact","version":"1"},
 "paths":{"/contact":{"post":{"operationId":"contact",
   "requestBody":{"required":true,"content":{"application/json":{"schema":{
     "type":"object","properties":{"name":{"type":"string","minLength":1},
       "topic":{"type":"string","enum":["question","feedback"]}},"required":["name"]}}}},
   "responses":{"204":{"description":"Accepted"}}}}}}
```

With base `https://example.org/contact/`, shape IRIs use the base plus `shape/` and the percent-encoded canonical JSON Pointer (including its leading slash); property shapes append `/property` to the encoded pointer. The root here is the selected schema pointer `/paths/~1contact/post/requestBody/content/application~1json/schema`. RDF list cells are also deterministic skolem IRIs, never blank nodes. The converter produces one graph containing manifest triples and, schematically, these shapes (manifest triples are omitted here; the instance encoder supplies the focus node):

```turtle
@prefix ex: <https://example.org/contact/> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
<https://example.org/contact/shape/%2Fpaths%2F~1contact%2Fpost%2FrequestBody%2Fcontent%2Fapplication~1json%2Fschema> a sh:NodeShape ;
  sh:property <https://example.org/contact/shape/%2Fpaths%2F~1contact%2Fpost%2FrequestBody%2Fcontent%2Fapplication~1json%2Fschema%2Fproperties%2Fname/property>,
    <https://example.org/contact/shape/%2Fpaths%2F~1contact%2Fpost%2FrequestBody%2Fcontent%2Fapplication~1json%2Fschema%2Fproperties%2Ftopic/property> .
<https://example.org/contact/shape/%2Fpaths%2F~1contact%2Fpost%2FrequestBody%2Fcontent%2Fapplication~1json%2Fschema%2Fproperties%2Fname/property>
  sh:path ex:name ; sh:minCount 1 ; sh:maxCount 1 ; sh:datatype xsd:string ; sh:minLength 1 .
<https://example.org/contact/shape/%2Fpaths%2F~1contact%2Fpost%2FrequestBody%2Fcontent%2Fapplication~1json%2Fschema%2Fproperties%2Ftopic/property>
  sh:path ex:topic ; sh:maxCount 1 ; sh:datatype xsd:string ; sh:in ex:topic-enum-list .
ex:topic-enum-list rdf:first "question" ; rdf:rest ex:topic-enum-list-2 .
ex:topic-enum-list-2 rdf:first "feedback" ; rdf:rest rdf:nil .
```

A host encodes `{"name":"Ada","topic":"question"}` as a fresh focus node with those two predicates and validates that node against the root shape above, using an explicitly targeted wrapper shape for `urn:shacl:validate`. Missing `name` or an empty name fails; omitting `topic` succeeds. The proposed SHACL/manifest adapter would turn these properties into the UI's existing `Input` model: required Name text field and optional Topic choice. The existing OpenAPI form endpoint can already produce a form directly for its supported subset; consuming the converted shape and preflighting the submitted JSON require the new adapter and instance encoder. A host binds the resulting form to an authorized action and retains server-side validation; a preflight is not an atomic write or a substitute for server validation. This example is a design walkthrough, not an executed test.

## Resource map

Names below are proposed singular, type-first URNs; braces are encoded opaque keys, not raw concatenation. These names are owned by the proposed conversion crate in ikigai-shacl, subject to the ownership decision below. Keys include immutable content digests or versions; the kernel keys its cache on the caller capability fingerprint, and dependencies participate in invalidation. No shared cache may cross authorization boundaries. Sets enumerate only authorized members; atoms resolve one key; compositions derive from named inputs; views select a representation without creating a new authority.

| Kind | Proposed resource | Key / contents |
|---|---|---|
| Set | `urn:iki:schema:document` | Authorized schema document atoms in one scope. |
| Atom | `urn:iki:schema:document:digest:{digest}` | Immutable schema bytes, declared dialect and origin metadata. |
| Atom | `urn:iki:schema:context:digest:{digest}` | Pinned offline IRI mapping and encoding profile. |
| Atom | `urn:iki:openapi:document:digest:{digest}` | Immutable OpenAPI document. |
| Composition | `urn:iki:schema:shape:document:{digest}:context:{digest}:profile:{version}` | Shapes and manifest derived from exactly those inputs; selected root pointer is part of the key. |
| Composition | `urn:iki:openapi:schema:document:{digest}:operation:{key}:media:{key}` | Selected schema and dialect; direction and response status also in key where relevant. |
| Composition | `urn:iki:schema:projection:shape:{digest}:manifest:{digest}:profile:{version}` | Reverse projection from the complete graph and manifest. |
| Composition | `urn:iki:openapi:action:document:{digest}:operation:{key}` | Non-executable action description; host binding is separate. |
| View | `urn:iki:ui:form:shape:{digest}:manifest:{digest}` | Proposed form model from a profile shape; not an executable action. |

The `as=` face selects the representation of the shape composition; it needs no separate view resource. These are design names, not existing endpoints. Selection keys use an unambiguous encoding of every component, including root pointer, direction and status when relevant; their full grammar and cache keys are build work.

## Build items

Each item can land and be tested independently behind the declared profile; no published endpoint is implied by this note. For schema meta-validation, evaluate [`jsonschema`](https://docs.rs/jsonschema/latest/jsonschema/) (MIT, active repository, updated 2026-12-16); for independent 2020-12 instance checks evaluate [`boon`](https://github.com/santhosh-tekuri/boon) (Apache-2.0, unarchived, last pushed 2026-11-01). Pin and vet versions and verify their offline and wasm behavior before adoption; these are candidates, not conformance evidence.

1. Specify the profile, instance encoding, IRI precedence, manifest schema and refusal taxonomy; bound parser and encoder. Test absent/null, duplicate array values, collisions, Unicode and numeric edge cases even where refusal is expected.
2. Implement forward and inverse adapters for the initial object/string/boolean subset, local references and lengths. Differentially validate a finite fixture corpus against an independent 2020-12 validator and all three SHACL feature sets (core-only, SPARQL subset and default rudof), including invalid schemas, absent properties, required-only names and refusal cases. Test round-trip validation equivalence, not textual equality.
3. Extract the shared JSON Schema intermediate representation and emitter; migrate MCP and web with before/after fixtures for all existing ArgSpec features and call validation, including open arguments and lists. Reject unrepresentable inputs.
4. Add bounded OpenAPI selection and an action description; test dialect selection, pointers, media/status selection, operation identity, authorization boundaries and every unsupported reference form. Do not invoke a remote operation.
5. Add the UI shape/manifest adapter and instance preflight for the walkthrough; test accessible labels, required indication, choice, error association and keyboard behavior on supported hosts, and record assistive technology checks honestly. Verify the submitted JSON is the value preflighted; server remains authoritative.
6. Run depth tests in a child process on a 2 MiB thread; benchmark and adversarially test each bound, repeated refs, cycles, deep inputs, output growth, cancellation and concurrent calls; measure before choosing production defaults. Keep all refusals atomic and identify the failing pointer and limit.

## Deferrals and decisions

| Deferral | Trigger | Check by |
|---|---|---|
| Arrays, null, numbers and numeric constraints | A bound document is refused for an array, null or numeric keyword; then prove encoding and equality with differential fixtures. | 2027-03-31 |
| Combinators, regex intersection, richer object keywords and boolean schemas | A bound document is refused for a combinator, pattern, object keyword or boolean schema; then demonstrate exact semantics on all three feature sets. | 2027-03-31 |
| Cyclic and external references, dynamic scope | A bound document is refused for a cyclic, external or dynamic reference; then agree bounded offline bundle and cycle semantics and measure recursion. | 2027-06-30 |
| Arbitrary SHACL export and lossy form hints | A bound hand-authored shape is refused for missing manifest or an unsupported constraint; then agree a diagnostic contract. | 2027-06-30 |
| Automatic executable OpenAPI action binding | A bound operation is refused because its parameter, body or security semantics cannot be represented; then specify host capability, credential, transport, serialization and lifecycle policies. | 2027-06-30 |

## Decisions for Brian

1. Approve the fail-closed subset, its explicitly lossy transreptors, and manifest-in-graph contract?
2. Approve the JSON instance encoding, skolem naming and IRI precedence?
3. Approve the shared IR and migration of both Rust writers, keeping MCP compatibility in its adapter?
4. Approve the non-executable operation description and separately authorized host binding?
5. Approve provisional bounds pending measurement, including JSON-only input?
6. Should ikigai-shacl own the conversion crate and resource names, or should a different ikigai-rs repository own them?
7. Keep RDFS output out of scope, or fund a separately specified projection?

## Sources

Read 2026-12-16: [json-schema-ld](https://github.com/KNowledgeOnWebScale/json-schema-ld): its README says MIT, but the repository has no LICENSE file. The idea used here is annotating schema properties with IRIs; its RDFS output is not adopted. Also read [JSON Schema 2020-12 Core](https://json-schema.org/draft/2020-12/json-schema-core), [Validation](https://json-schema.org/draft/2020-12/json-schema-validation) (Internet-Drafts, work in progress); [SHACL](https://www.w3.org/TR/shacl/); [JSON-LD 1.1](https://www.w3.org/TR/json-ld11/); [OpenAPI 3.1.2](https://spec.openapis.org/oas/v3.1.2.html); and the pinned MCP and UI sources linked above. The existing implementation observations are source inspection, not test results.
