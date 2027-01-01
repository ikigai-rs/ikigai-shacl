# Changelog

## Unreleased

- Specify the [JSON Schema profile](docs/json-profile.md) and add bounded JSON parsing
  and skolemized instance encoding.
- Builds for wasm32 again on a fresh resolve.

## 0.8.1

- The subset validator (`rudof` off) implements `sh:not`, `sh:and`, `sh:or` and `sh:xone`
  (SHACL 1.0 §4.6), and sequence paths of predicate IRIs, so it validates vocab 0.5.7's
  `ikigai_vocab::SHAPES` (with the `sparql` feature for their `sh:select` constraints) instead of
  refusing them. Operands are answered bottom-up with no recursion; a cycle through an operand
  is refused by name, and the refusal of a recursive shape now names these references too.
- `tests/differential.rs` holds both validators to the current `ikigai_vocab::SHAPES` again; the
  vocab 0.4.2 shapes fixture is gone.

## 0.8.0

- Moved to ikigai-core 0.5.7.
- Evaluation time budget exhaustion now returns `OverBudget`, following ikigai-store 0.7.1.
- Vocab 0.5.7 shapes use `sh:or` and require the default rudof validator.
