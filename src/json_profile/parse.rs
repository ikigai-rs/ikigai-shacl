use super::*;
use json_event_parser::{JsonEvent, SliceJsonParser};
use std::collections::BTreeMap;

/// Decoded values. Numbers use exact coefficient/exponent notation, never floating point.
#[derive(Debug, PartialEq, Eq)]
pub enum Json {
    Object(BTreeMap<String, Json>),
    Array(Vec<Json>),
    String(String),
    Boolean(bool),
    Number(String),
    Null,
}

/// Parse a single bounded JSON document without interpreting schema keywords.
pub fn parse(bytes: &[u8]) -> Result<Json> {
    Budget::default().document("document", bytes)
}

impl Budget {
    pub(super) fn document(&mut self, input: &'static str, bytes: &[u8]) -> Result<Json> {
        self.input = input;
        self.check(bytes.len(), "MAX_INPUT_BYTES", MAX_INPUT_BYTES)?;
        // Bound recursion *before* decoding anything. The event parser checks
        // grammar, including mismatched delimiters, before we descend.
        let (mut quoted, mut escaped, mut depth) = (false, false, 0usize);
        for &byte in bytes {
            match byte {
                _ if escaped => escaped = false,
                b'\\' if quoted => escaped = true,
                b'"' => quoted = !quoted,
                b'[' | b'{' if !quoted => {
                    depth += 1;
                    self.check(depth, "MAX_DEPTH", MAX_DEPTH)?;
                }
                b']' | b'}' if !quoted => depth = depth.saturating_sub(1),
                _ => (),
            }
        }
        let mut parser = SliceJsonParser::new(bytes);
        let first = self.next(&mut parser)?;
        let value = self.value(first, &mut parser)?;
        if self.next(&mut parser)? != JsonEvent::Eof {
            return Err(self.error(Reason::Syntax(bytes.len() as u64)));
        }
        Ok(value)
    }

    fn next<'a>(&mut self, parser: &mut SliceJsonParser<'a>) -> Result<JsonEvent<'a>> {
        self.charge(1)?;
        parser
            .parse_next()
            .map_err(|e| self.error(Reason::Syntax(e.location().start.offset)))
    }

    fn value(&mut self, event: JsonEvent<'_>, parser: &mut SliceJsonParser<'_>) -> Result<Json> {
        self.nodes += 1;
        self.check(self.nodes, "MAX_NODES", MAX_NODES)?;
        Ok(match event {
            JsonEvent::Null => Json::Null,
            JsonEvent::Boolean(b) => Json::Boolean(b),
            JsonEvent::String(s) => Json::String(s.into_owned()),
            JsonEvent::Number(n) => {
                Json::Number(number(&n).ok_or_else(|| {
                    self.error(Reason::Limit("MAX_EXPONENT", MAX_EXPONENT as usize))
                })?)
            }
            JsonEvent::StartArray => {
                let mut items = Vec::new();
                loop {
                    let event = self.next(parser)?;
                    if event == JsonEvent::EndArray {
                        break;
                    }
                    let start = self.push(&items.len().to_string());
                    items.push(self.value(event, parser)?);
                    self.pointer.truncate(start);
                }
                Json::Array(items)
            }
            JsonEvent::StartObject => {
                let mut fields = BTreeMap::new();
                while let JsonEvent::ObjectKey(key) = self.next(parser)? {
                    let start = self.push(&key);
                    if fields.contains_key(key.as_ref()) {
                        return Err(self.error(Reason::Duplicate));
                    }
                    let event = self.next(parser)?;
                    fields.insert(key.into_owned(), self.value(event, parser)?);
                    self.pointer.truncate(start);
                }
                Json::Object(fields)
            }
            _ => return Err(self.error(Reason::Syntax(0))),
        })
    }
}

// The lexer already checked the JSON grammar. Never expand a power of ten.
fn number(token: &str) -> Option<String> {
    let (mantissa, power) = token.split_once(['e', 'E']).unwrap_or((token, "0"));
    let power = power.parse::<i64>().ok()?;
    if !(-MAX_EXPONENT..=MAX_EXPONENT).contains(&power) {
        return None;
    }
    let fraction = mantissa.split_once('.').map_or(0, |(_, f)| f.len());
    let digits = mantissa.trim_start_matches('-').replace('.', "");
    let significant = digits.trim_start_matches('0');
    if significant.is_empty() {
        return Some("0e0".into());
    }
    let coefficient = significant.trim_end_matches('0');
    let exponent = power - fraction as i64 + (significant.len() - coefficient.len()) as i64;
    if !(-MAX_EXPONENT..=MAX_EXPONENT).contains(&exponent) {
        return None;
    }
    let sign = if token.starts_with('-') { "-" } else { "" };
    Some(format!("{sign}{coefficient}e{exponent}"))
}
