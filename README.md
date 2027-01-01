# ikigai-shacl

SHACL validation as an [ikigai](https://github.com/ikigai-rs) resource.

`urn:shacl:validate` validates a piped RDF **`data`** graph against a SHACL **`shapes`** graph
(given by-reference — a resolvable resource IRI — or inline Turtle). The validation **report is
itself an RDF graph**:

- `as=text/turtle` (default) → the SHACL `ValidationReport` graph (`report.to_rdf`), **skolemized** — see below.
- `as=application/json` → a structured `Report { conforms, violations: [{ focus_node, path, component, message, value }] }` — `message` is the `sh:resultMessage` with its `{?value}` template resolved (language-tagged when the shape's is), `value` the offending `sh:value`; both are terms in the SPARQL-results JSON encoding (`{type, value, datatype?, "xml:lang"?}`). The Turtle face carries the same triples.

Both faces are declared outputs, and `as` lists exactly those two values, so an agent
reading `urn:kernel:actions` can reach either one.

`ikigai_shacl::space()` is configuration-free, so it names itself `urn:iki:space:shacl`
(exported as `ikigai_shacl::SPACE_ID`); that is the name `urn:kernel:topology`, the space
diagrams and `answered_by` show for it.

The separate [JSON profile](docs/json-profile.md) defines the schema conversion contract.
Its Rust helpers parse bounded JSON and encode instances as skolemized RDF.

## The report graph has no blank nodes

rudof's `to_rdf` mints a blank node for the report, one per result, and passes through
whatever the shapes graph gave it (a blank-node `sh:sourceShape`, the RDF-list structure
of a complex `sh:path`). A blank node has no name outside the document it arrived in, so
a report full of them cannot be unioned, diffed or SPARQL-ed against anything. Every one
is therefore given a stable IRI:

```text
urn:ikigai:shacl:report:<content id of the whole report graph>:<blank-node label>
```

Every part is a function of the inputs, never of the run (ledger #1565; until then the same
data and shapes gave a different report on every fresh kernel, which a `.cacheable()` resource
must not):

- **The content id** (`b3:…`, BLAKE3 over the graph's sorted N-Triples lines) covers the whole
  report, so two *different* reports can never collide, which is exactly what a bare
  `_:1`-style counter cannot promise.
- **A node from an input graph** is labeled by where it first appears in its document:
  `data.b0`, `data.b1`, … and `shapes.b0`, … The Turtle parser gives every `[ … ]` a random
  label, so that label is never used, and since a parser-minted label cannot be told from an
  author's, an explicit `_:alice` is renamed the same way.
- **A node the validator mints** (the report, each result, the structure of a complex
  `sh:resultPath`) is `report`, or, from rudof, a name derived from its content and its
  parent's name, so the order rudof happens to return its results in does not matter. (The
  subset validator's results come in a fixed order, and are `result.0`, `result.1`, ….)
- **The triples are serialized sorted.**

The JSON face and a `sh:message` template's `{$this}`/`{?value}` use the same labels
(`_:data.b0`). The cost is the other direction, and it is deliberate: a report that differs
anywhere is a different content id, so every node in it is renamed; and the labels follow the
input *text*, so the same graph written in another order may label its blank nodes otherwise.
Results are aligned across reports by their content (`sh:focusNode`, `sh:resultPath`,
`sh:sourceConstraintComponent`, `sh:value`), not by their IRI; the `application/json` face's
sorted `violations` is that aligned view. (RDF canonicalization, RDFC-1.0, would name nodes by
the graph alone, but it is exponential on ordinary reports: 500 blank focus nodes failing two
blank property shapes did not finish in a minute.)

## Conformance

`tests/conformance.rs` runs
[`ikigai-conformance`](https://crates.io/crates/ikigai-conformance) over the module:
ArgSpecs, capability enforcement, the RDF faces (literal datatypes included), cacheability,
pipeline citizenship, naming and failure classes, every finding at once. It walks **twice**,
because `shapes` is a union and the two forms are two different truths about caching from
one body of code: inline shapes make the result a *pure* function of two by-value documents
(an empty golden-thread set is correct); shapes by reference make the report exactly as
cacheable as the shapes resource, inheriting its thread, so cutting that thread recomputes
the report. Both walks are clean.

By default built on rudof's [`shacl`](https://crates.io/crates/shacl) crate (a build without
rudof serves the same resource from a subset validator: see *Two validators* below). It links natively (CLI +
servers), and with the `module` feature it also builds as a lazy-loadable WASM module:

```text
cargo build --release --lib --features module --target wasm32-unknown-unknown
```

That build is possible since rudof 0.3.22, which removed the gate that kept
`shacl::validator` off wasm. CI type-checks it on wasm32 on every change (clippy, which
does not link); nothing here yet *loads* it in a browser or other wasm runtime. The JavaScript
[`shacl-engine`](https://www.npmjs.com/package/shacl-engine) remains a second implementation
of the same `urn:shacl:validate` resource, held to the same corpus (see Parity below).

## Caller SPARQL is bounded before rudof parses it

A shapes graph is caller text, and its `sh:select` constraints are SPARQL that rudof hands
to oxigraph's parser and evaluator once per focus node. Both recurse, and a stack overflow
aborts the whole process rather than failing one request: 300 nested parentheses in a
`sh:select`, or a 300-term `||` chain, killed a 2 MiB thread through `urn:shacl:validate`
(ledger #963). So, with the bounds and wording of `ikigai-store`'s `limits` module:

- every `sh:select` and `sh:ask` literal is checked before rudof compiles the shapes graph,
  and refused with a typed `InvalidArgument` on `shapes` past 1 MiB or 64 levels of nesting;
- the query rudof will actually build from each constraint is reconstructed and checked too,
  because two of its pieces are in no literal: the shape's `sh:path`, written into `$PATH`,
  and the `sh:declare` prefix names, written into a `PREFIX` header unescaped;
- validation runs on a thread sized for the longest of those queries (16 MiB plus 512 bytes
  per byte of query), so a long flat chain the nesting bound does not refuse still fits. rudof
  hands a level of two or more shapes to rayon, whose global pool has 2 MiB threads, so its
  validator runs inside a one-thread pool of that same size: shapes are validated in sequence,
  never on a 2 MiB worker (ledger #1102). On wasm there is no thread, and only the bound applies;
- a `sh:select` whose text before `WHERE` changes byte length when uppercased (`ı` becomes
  `I`, one byte shorter) is refused: rudof finds `WHERE` in the uppercased query and cuts the
  original at that offset, so it would panic mid-character or bind `?this` in the wrong place.

The reconstruction mirrors rudof's private query assembly, which is one more reason the rudof
upper bound below is deliberate: raising it means re-reading that code. `tests/rudof_traps.rs`
runs rudof without these guards as a control for each of the last two points.

The recursion that is not SPARQL is bounded too, since 0.3.1 (ledger #992): nested shapes
(`sh:not [ sh:not [ … ] ]`), deep or cyclic `sh:path`s and `owl:imports` chains are refused
past 64 levels (`MAX_SHAPE_DEPTH`), nested RDF 1.2 triple terms in either graph past 64
(`MAX_TURTLE_NESTING`), and a long RDF list compiles on a stack sized from the shapes text.

Depth that is the DATA's is bounded too, since ledger #1326. A shape that follows itself along
a path (`sh:property [ sh:path ex:next ; sh:node ex:S ]` on `ex:S`) is walked by rudof's
validator one call per link of the data, and a chain of 2,500 links (a ring too: rudof cuts it
where it closes) aborted the host. Nothing in the shapes graph is deep there, so the bound
reads both graphs: the shapes graph's recursive groups that move along a path, and the data's
longest chain of links through those paths' predicates (a cycle counting all of its nodes).
Past 16,384 nested shape validations (`MAX_DATA_RECURSION`, about 8,000 people under a
self-recursive `foaf:knows` shape) the data is refused; under it, validation runs on a stack
grown for what the data can reach. Turtle nesting the parser carries (blank nodes and
collections 200,000 deep, in either graph) is not refused: oxttl parses it iteratively.
`cargo test --test sparql_stack -- --ignored --nocapture survey` prints every case.

## Caller SPARQL never reaches the network

Wherever oxigraph's `http-client` feature is on, oxigraph's evaluator has an HTTP `SERVICE`
handler installed. rudof_rdf turned that feature on for every native target through 0.3.39, so
it was on in this crate's own build; from 0.3.40 it is not, but any crate in a host's graph
that turns it on (oxigraph's default features do) turns it on for rudof too. rudof runs
each `sh:select` through an evaluator it builds privately, which no refusing handler can be put
on, so a `SERVICE <http://…>` in a shapes graph was an outbound request that no `urn:cap:net:*`
gated (ledger #1099). The guard is therefore entirely before rudof sees the text:

- every query rudof will build (the reconstruction above) is parsed with oxigraph's own parser
  and refused with a typed `InvalidArgument` on `shapes` when it holds a `SERVICE` anywhere,
  `SILENT`, nested or in a sub-select included, or when it does not parse at all, so a
  reconstruction that has drifted from rudof's fails closed. That covers a `SERVICE` written
  into an `sh:declare` prefix NAME, which rudof copies into its `PREFIX` header unescaped;
- every IRI in both graphs, a literal's datatype and the parts of an RDF 1.2 triple term
  included, is refused (on `shapes` or `data`) when it holds a character no IRI may hold.
  rudof writes the focus node into the query unescaped, where a `>` ends the IRI and the rest
  becomes query text. rudof_rdf's reader kept such an IRI there through 0.3.39; 0.3.40 refuses
  it as a parse error, and the check stays so the guard does not rest on the reader.

The `SERVICE` refusal opens with this endpoint's own sentence (which constraint, assembled
how), then carries `ikigai_store::service::SERVICE_REFUSAL`, the text every crate refusing a
`SERVICE` through the store's walk shares, so one match finds them all (ledger #1108).
No grant opens either refusal: the endpoint never federates. Fetch remote data through the
kernel, where the net capability applies, and validate it as `data`. rudof 0.3.42 (as 0.3.24 before it) does not
evaluate SPARQL-based targets, SPARQL-based constraint components (`sh:ask`) or `owl:imports`
at all; `tests/service_egress.rs` runs every case against a loopback stub, including a
control that shows rudof's own evaluator does reach it in the test build (which turns
`http-client` on through a dev-dependency, as such a host would).

## Dependency pins

The rudof crates are pinned with a **real upper bound** (`>=0.3.42, <0.3.43`), not a
caret. That is deliberate and it is not tidiness: rudof's 0.3 line makes breaking API
changes inside *patch* releases — 0.3.17 added a third argument to
`ShaclProcessor::validate` — and under Cargo's 0.x rules `^0.3.8` already means
`>=0.3.8, <0.4.0`, so a caret cannot exclude one. `ikigai-shacl` 0.1.0 shipped
`shacl = "0.3"` and stopped compiling for every consumer the day 0.3.17 landed. Nothing
flagged it: this repo does not commit `Cargo.lock`, so CI *would* have caught it — but CI
had not run in 67 days.

The floor, 0.3.42, is the first `shacl` release that counts `sh:minLength` and
`sh:maxLength` in characters (https://github.com/rudof-project/rudof/issues/963, fixed in
0.3.40; `shacl` published neither 0.3.40 nor 0.3.41), and the ceiling admits only it: it was
resolved from scratch, built, and tested. Before it the bounds were `>=0.3.22, <0.3.25`:
0.3.22 is the first release whose validator builds for wasm.

Raising the bound is a deliberate act. The daily build against the newest published
rudof — and the shacl-engine half of the parity contract against the newest npm — runs
from `upstream-watch.yml` in the private `ikigai-devtools` repo, not here: a per-repo
cron is disabled by GitHub after 60 days of repo inactivity, which silences it on
exactly the quiet repos that need it. devtools is the one repo that is never inactive.

## Two validators: rudof, or a subset with no network stack

`urn:shacl:validate` has two implementations in this crate, chosen by features
(ledger #1176, #2107). Each build is a superset of the one above it:

| build | validator | what it gives you |
| --- | --- | --- |
| `default-features = false` | `core_shacl`, the subset validator, CORE constraints only | the subset below without SHACL-SPARQL, on oxrdf and oxttl alone: no SPARQL engine, no store, no rudof, no network stack, bounded by work instead of time. `sh:sparql` and `sh:select` are refused, naming the `sparql` feature |
| `default-features = false, features = ["sparql"]` | `core_shacl`, the subset validator | the whole subset below, its `sh:select` constraints evaluated over oxigraph's in-memory store under ikigai-store's guards and time budget. This is what `default-features = false` gave through 0.3.x |
| default (`rudof` on, which implies `sparql`) | rudof's `shacl` crate | all of SHACL Core and SHACL-SPARQL's `sh:select`, behind the bounds below |
| `module` | rudof | the lazy-loadable WASM module, unchanged (`module` implies `rudof`) |

⚠ **Moving from 0.3.x with `default-features = false`**: add `features = ["sparql"]` to keep what
you had, or keep the core-only build if no shapes graph you validate uses `sh:sparql`. A shapes
graph that does is refused by name in the core-only build, never validated as if the constraint
were not there.

With both compiled (the default build), the endpoint uses rudof, so no consumer's behavior
changes. `ikigai_shacl::validate_report`, `validate_outcome` and `validate_turtle` use the same
engine the endpoint does; `ikigai_shacl::core_shacl::validate_report` and `validate_turtle`
are the subset validator in every build.

**Why it exists.** rudof cannot be built without a network stack on native: `rudof_iri` depends
on reqwest unconditionally, and `rudof_rdf`'s native target turns on tokio
(and, through 0.3.39, oxigraph's `http-client`), so a feature flag on rudof itself could not remove them. And rudof's validator
recurses along both graphs, so a deep enough input aborts the process that runs it (the bounds
below refuse those inputs). A host that only validates shapes it ships, such as a plan door
checking compatible shapes, can link the subset instead: the reduced build is
87 packages against the default's 246, nothing beyond what `ikigai-store` alone links with
default features off, with no reqwest, no tokio, no rudof and no `http-client` anywhere.

**Why the core-only build exists** (ledger #2107). Most of the subset's weight was its SPARQL:
oxigraph's store, spareval, spargebra and ikigai-store. A page that runs the kernel in the
browser and only checks closed shapes paid for all of it. Measured 2026-10-22 as a minimal
wasm32 cdylib over `space()` and `validate_turtle` (release, LTO, one codegen unit, no
wasm-opt), the size it adds to a kernel that links ikigai-core alone:

| build | raw | gzip -9 |
| --- | --- | --- |
| `default-features = false` at 0.3.7 (the subset with SPARQL) | 4.96 MB | 1.36 MB |
| `default-features = false` now (core only) | 1.41 MB | 0.44 MB |

About half of what is left is the `regex` crate behind `sh:pattern`, taken with its `perf-*`
features off (they were another 0.45 MB; matching stays linear time).

**The subset** covers the constructs below, which include everything `ikigai_vocab::SHAPES`
(vocab 0.5.7) uses; its `sh:select` constraints need the `sparql` feature:

- targets: `sh:targetClass` (instances through `rdfs:subClassOf*`), an implicit class target
  (a shape that is also an `rdfs:Class`), `sh:targetNode`, `sh:targetSubjectsOf`,
  `sh:targetObjectsOf`;
- node shapes, and property shapes whose `sh:path` is one predicate IRI or a sequence of two
  or more predicate IRIs (`( ik:practiceCheck ik:checkResult )`, reported as rudof reports it);
  `sh:property`, `sh:node`, `sh:message` (its `{?this}`, `{?value}` and `{?path}` templates
  resolved);
- the logical constraints `sh:not`, `sh:and`, `sh:or` and `sh:xone` (SHACL 1.0 §4.6): each
  value node's conformance to the operand shapes, combined, with one result per value node that
  fails (`sh:OrConstraintComponent` and its siblings), never the operands' own results. A
  result carries the shape's `sh:message`, as SHACL says; rudof writes its own wording there
  instead (it does the same for `sh:node`);
- `sh:closed` with `sh:ignoredProperties`: a value node of a closed shape may have only the
  predicates of the shape's own `sh:property` shapes and those it ignores, and every other
  triple is one `sh:ClosedConstraintComponent` result, its predicate the result path and its
  object the value, as rudof reports it. (ikigai-layers requires `sh:closed true` on every node
  shape, so this is what lets a host without rudof validate a layer's shapes;
  `tests/closed_shapes.rs` runs the subset over the gateway layers' shapes, copied verbatim);
- `sh:class`, `sh:datatype` (a literal must also be well formed for the XSD numeric, boolean,
  date, time and duration types), `sh:nodeKind`, `sh:minCount`, `sh:maxCount`, `sh:in`,
  `sh:hasValue`, `sh:pattern` with `sh:flags`, `sh:minLength`, `sh:maxLength`,
  `sh:minInclusive`, `sh:maxInclusive`, `sh:minExclusive`, `sh:maxExclusive`;
- SHACL-SPARQL, with the `sparql` feature: `sh:sparql` with `sh:select`, `sh:message`, and
  `sh:prefixes` (through `sh:declare`, `sh:prefix`, `sh:namespace` and `owl:imports`); `$this`
  is pre-bound by substitution, never written into the query text, and `$PATH` is the shape's
  predicate. Without the feature, `sh:sparql`, `sh:select` and the class `sh:SPARQLConstraint`
  are refused, naming the feature, and prefix declarations alone, which change no verdict, are
  accepted;
- the non-validating annotations `sh:name`, `sh:description`, `sh:order` and `sh:group`.

Both validators count `sh:minLength` and `sh:maxLength` in characters (code points), as SHACL
defines them. rudof, which serves the endpoint in the default build, counted UTF-8 bytes through
`shacl` 0.3.39 (https://github.com/rudof-project/rudof/issues/963), so a CJK string got about a
third of the room; this crate requires 0.3.42, which counts characters.
`tests/string_length.rs` holds both validators to the character count.

**It refuses everything else, by name.** Any other term of the SHACL namespace, as a predicate
or as the class of an `rdf:type` (`sh:equals`, `sh:qualifiedValueShape`, `sh:severity`,
`sh:deactivated`, `sh:ask`, `sh:target`, `sh:SPARQLTarget`, …), a complex property path other
than a sequence of predicates, a recursive shape (a cycle of `sh:node`, `sh:property`, `sh:not`,
`sh:and`, `sh:or` or `sh:xone` references), an RDF 1.2 triple term, and a
malformed parameter are each a typed `InvalidArgument` on `shapes` (or `data`) naming what was
refused, before anything is validated. A bound must refuse, never truncate: a constraint the
subset skipped would make data look conforming when it is not.

**No recursion.** The shapes graph is compiled iteratively; a cycle of references is found with
an explicit work list; conformance to a `sh:node` shape or to a logical operand is computed
bottom-up from an explicit stack; subclass closures and RDF lists are walked with a visited set.
`tests/core_subset.rs` validates a 20,000-shape `sh:node` chain over a 20,000-link chain of
data, 20,000 nested property shapes, a 20,000-shape chain of `sh:or` and `sh:xone` operands and
20,000 nested `sh:not`s, each from a 2 MiB thread in a child process, and refuses
ledger #1326's recursive shape over a 30,000-link chain as a value.

**Its SPARQL has the rudof path's guards**: each `sh:select` is checked against
`ikigai_store::limits` (size and nesting) and `budget::check_query` (the algebra) before it is
parsed, refused when it holds a `SERVICE` anywhere, parsed on a stack sized for it, and
evaluated through `ikigai_store::service::evaluator()`, which refuses every service. The whole
validation runs inside an `ikigai_store::budget::EvaluationBudget`: the store's 5 s base for an
ordinary caller (more by a `urn:cap:store:budget:<ms>` grant, the 120 s ceiling for root), past
which the caller is answered with a typed `OverBudget` error and the evaluation is told to stop.

**Without `sparql` the bound is work, not time.** The core-only build has no ikigai-store, so it
counts work instead: one unit per triple parsed, shape compiled, value node, focus node or class
visited, value checked against a constraint, `sh:in` member compared, triple a closed shape
scanned, and byte of text `sh:pattern`, `sh:minLength` or `sh:maxLength` reads. Past
`core_shacl::MAX_VALIDATION_WORK` (10,000,000) the validation is a typed `InvalidArgument` on
`data` and no report. The case in `tests/core_only.rs` that reaches it is refused in under half
a second in a native release build. A compiled `sh:pattern` is capped at
`core_shacl::MAX_PATTERN_SIZE` (1 MiB) in that build, so a byte read stands for a bounded cost.
The count depends only on the two graphs, so the same inputs are refused alike everywhere. The
Turtle nesting bound applies in every build.

**Held to rudof's verdicts.** `tests/differential.rs` runs both validators over `tests/plans/`
(valid plans copied from ikigai-vocab's fixtures and ikigai-cli's plan tests, and a plan that
breaks each shape and each SPARQL constraint of the current `ikigai_vocab::SHAPES`, 81 in all,
every file naming its source), over the parity corpus and over cases for each logical constraint
(conforming and not, under `sh:property` and `sh:node`, with a cycle through an operand refused), and requires the same `sh:conforms` and the same
results as (focus node, path, component, severity, value, source shape), read back from each
engine's report graph, plus the same JSON face. Only two things differ, and both are stated
there: a node minted under the report's skolem scheme compares as "a blank node" (the content
id covers the whole report, messages included), and a default message (a constraint with no
`sh:message`) is each engine's own wording. One divergence is recorded rather than hidden: a
plan whose `ik:Process`, `ik:Step` or `ik:Fork` is a blank node makes rudof fail outright (it
writes the focus node into `VALUES ?this { _:b0 }`, which SPARQL does not allow), while the
subset reports it as not conforming; neither lets the plan run.

## Parity

Both implementations are held to a single shared corpus:

- `tests/corpus/<case>/` — `data.ttl`, `shapes.ttl`, and `expected.json` (the
  implementation-independent `ValidationOutcome`: `conforms` + the spec-defined
  `(focus_node, path, sourceConstraintComponent)` violation signatures — no blank-node ids or
  messages, which legitimately differ between validators).
- `tests/parity.rs` asserts **rudof** (native) matches every `expected.json`.
- `js-parity/parity.test.mjs` asserts **shacl-engine** (browser) matches the *same*
  `expected.json`.
- A signature's `path` is an IRI only for a predicate path. Any other path is a rendered
  expression with unbracketed IRIs, `(a | b)`, `(a / b)`, `^(a)`, `(a)*`, `(a)+`, `(a)?`, which
  is not an IRI (`ReportResult::path` states it, with a doctest). `tests/corpus/complex-paths`
  holds both implementations to it; the subset validator refuses that case, as it refuses
  every path that is not a predicate.

Same corpus, same expected ⇒ the two validators agree by construction. CI runs both.

## Test

```sh
cargo test                      # rudof and the subset: parity corpus, conformance walks, differential
cargo test --no-default-features   # the subset build alone, as a host without rudof links it
cd js-parity && npm ci && npm test   # shacl-engine parity
```

## Accessibility

What this crate emits that people read (the validation report, its messages, and error messages),
the rules that output follows, how it is tested and how to report a barrier are in
[ACCESSIBILITY.md](ACCESSIBILITY.md).
