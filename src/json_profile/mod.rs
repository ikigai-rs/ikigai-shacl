//! JSON profile v1. See `docs/json-profile.md` for the wire contract.
//! These helpers parse JSON and encode instances. They do not compile or validate schemas.

mod encode;
mod parse;

pub use encode::{encode, Instance};
pub use parse::{parse, Json};

pub const MAX_INPUT_BYTES: usize = 1 << 20;
pub const MAX_DEPTH: usize = 64;
pub const MAX_NODES: usize = 10_000;
pub const MAX_WORK: usize = 100_000;
pub const MAX_TRIPLES: usize = 15_000;
pub const MAX_OUTPUT_BYTES: usize = 4 << 20;
pub const MAX_IRI_BYTES: usize = 4096;
pub const MAX_EXPONENT: i64 = 1_000_000;

/// The offending document, decoded JSON Pointer and reason. The root pointer is empty.
/// More fields and reasons come with the schema adapters, so neither is exhaustive.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Refusal {
    pub input: &'static str,
    pub pointer: String,
    pub reason: Reason,
}

/// Why an input was refused. `docs/json-profile.md` lists the reasons still to come.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reason {
    Limit(&'static str, usize),
    Syntax(u64),
    Duplicate,
    Mapping,
    InvalidIri,
    Reserved,
    Conflict,
    Collision,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Refused {} at JSON Pointer {:?}. ",
            self.input, self.pointer
        )?;
        match self.reason {
            Reason::Limit(name, bound) => {
                let quantity = match name {
                    "MAX_INPUT_BYTES" => "the combined byte size of the documents and base",
                    "MAX_DEPTH" => "the nesting of arrays and objects",
                    "MAX_NODES" => "the total number of JSON values",
                    "MAX_EXPONENT" => "the absolute exponent before and after removing trailing zeros",
                    "MAX_IRI_BYTES" => "the length of the base, member name or mapped IRI",
                    "MAX_OUTPUT_BYTES" => "the length of the IRIs or values in the graph",
                    _ => "the number of members or array items",
                };
                write!(f, "Exceeded {name} ({bound}). Reduce {quantity} and retry.")
            }
            Reason::Syntax(offset) => write!(
                f, "Invalid JSON at byte {offset}. Supply one UTF-8 JSON value with valid Unicode escapes."
            ),
            Reason::Duplicate => f.write_str(
                "Duplicate object member. Use each decoded name only once.",
            ),
            Reason::Mapping => f.write_str(
                "Unsupported mapping. Supply a flat JSON object of member names and absolute IRI strings. \
                 Use nonempty context terms without JSON-LD directives.",
            ),
            Reason::InvalidIri => f.write_str(
                "Invalid IRI. Use an absolute IRI and end the base with / or #.",
            ),
            Reason::Reserved => f.write_str(
                "Reserved IRI. Choose an IRI outside the encoding, RDF and SHACL namespaces.",
            ),
            Reason::Conflict => f.write_str(
                "The context and annotation disagree. Use the same IRI for this name in both maps.",
            ),
            Reason::Collision => f.write_str(
                "Two member names map to one predicate. Assign a distinct IRI to each name.",
            ),
        }
    }
}

impl std::error::Error for Refusal {}

type Result<T> = std::result::Result<T, Refusal>;

/// Shared across the inputs and output of one call. Keep just the current path,
/// so a long parent name is never copied into every descendant.
#[derive(Default)]
struct Budget {
    input: &'static str,
    pointer: String,
    nodes: usize,
    work: usize,
}

impl Budget {
    fn error(&self, reason: Reason) -> Refusal {
        Refusal {
            input: self.input,
            pointer: self.pointer.clone(),
            reason,
        }
    }

    fn check(&self, value: usize, name: &'static str, bound: usize) -> Result<()> {
        if value > bound {
            return Err(self.error(Reason::Limit(name, bound)));
        }
        Ok(())
    }

    fn charge(&mut self, units: usize) -> Result<()> {
        self.work += units;
        self.check(self.work, "MAX_WORK", MAX_WORK)
    }

    fn push(&mut self, key: &str) -> usize {
        let start = self.pointer.len();
        self.pointer.push('/');
        self.pointer
            .push_str(&key.replace('~', "~0").replace('/', "~1"));
        start
    }
}
