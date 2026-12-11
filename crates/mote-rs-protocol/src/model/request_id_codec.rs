// Copyright (c) 2026 Felix Geelhaar. SPDX-License-Identifier: MIT
//
// Independently designed by mote-rs for issue #6. Not derived from rmcp: written
// from the MCP 2026-07-28 base-protocol text and JSON-RPC 2.0 section 4. See
// docs/independent/0001-request-id-codec.md for provenance and the equivalence
// criteria. Since slice 1 step 2 the `Serialize`/`Deserialize` impls of
// `NumberOrString` in `model.rs` delegate here.
//
// Wire contract:
// - encode: `Number(n)` as a JSON integer, `String(s)` as a JSON string;
// - decode: a JSON integer in the signed 64-bit range, or any JSON string;
//   a string of digits stays a string (the ids "42" and 42 are distinct);
// - reject: null, any number with a fractional or exponent form, integers
//   outside the signed 64-bit range, booleans, arrays and objects, with the
//   serde "invalid type"/"invalid value" error naming `EXPECTING`.

use std::fmt;

use serde::{
    Deserializer, Serializer,
    de::{self, Visitor},
};

use super::NumberOrString;

/// Encodes a request id in its JSON-RPC wire form.
pub(crate) fn serialize<S: Serializer>(
    id: &NumberOrString,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match id {
        NumberOrString::Number(number) => serializer.serialize_i64(*number),
        NumberOrString::String(text) => serializer.serialize_str(text),
    }
}

/// Decodes a request id from its JSON-RPC wire form.
pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<NumberOrString, D::Error> {
    deserializer.deserialize_any(RequestIdVisitor)
}

/// What a request id must be, as named in every decode error.
pub(crate) const EXPECTING: &str = "a JSON-RPC request id: a string or a signed 64-bit integer";

struct RequestIdVisitor;

impl<'de> Visitor<'de> for RequestIdVisitor {
    type Value = NumberOrString;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(EXPECTING)
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
        Ok(NumberOrString::Number(value))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
        i64::try_from(value)
            .map(NumberOrString::Number)
            .map_err(|_| E::invalid_value(de::Unexpected::Unsigned(value), &self))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
        Ok(NumberOrString::String(value.into()))
    }

    fn visit_string<E: de::Error>(self, value: String) -> Result<Self::Value, E> {
        Ok(NumberOrString::String(value.into()))
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "test assertions")]
mod tests {
    use serde::{Deserialize, Serialize};
    use serde_json::Value;

    use super::{EXPECTING, NumberOrString};
    use crate::model::inherited_request_id::Inherited;

    const FIXTURES: &str = include_str!("../../tests/fixtures/request_id.json");

    /// Routes a value through this codec explicitly via `#[serde(with)]`.
    #[derive(Serialize, Deserialize)]
    #[serde(transparent)]
    struct Independent(#[serde(with = "super")] NumberOrString);

    struct Case {
        name: String,
        id: Value,
        kind: Option<String>,
        error: Option<String>,
    }

    fn fixtures(section: &str) -> Vec<Case> {
        let all: Value = serde_json::from_str(FIXTURES).unwrap();
        all[section]
            .as_array()
            .unwrap()
            .iter()
            .map(|case| Case {
                name: case["name"].as_str().unwrap().to_owned(),
                id: case["id"].clone(),
                kind: case["kind"].as_str().map(str::to_owned),
                error: case["error"].as_str().map(str::to_owned),
            })
            .collect()
    }

    fn all_fixtures() -> Vec<Case> {
        fixtures("valid")
            .into_iter()
            .chain(fixtures("rejected"))
            .collect()
    }

    fn text(id: &Value) -> String {
        serde_json::to_string(id).unwrap()
    }

    #[test]
    fn valid_ids_decode_and_roundtrip_byte_identically() {
        for case in fixtures("valid") {
            let text = text(&case.id);
            let decoded: Independent = serde_json::from_str(&text).unwrap();
            let kind = match &decoded.0 {
                NumberOrString::Number(_) => "number",
                NumberOrString::String(_) => "string",
            };
            assert_eq!(case.kind.as_deref(), Some(kind), "{}: variant", case.name);
            let reencoded = serde_json::to_string(&decoded).unwrap();
            assert_eq!(reencoded, text, "{}: re-encode", case.name);
        }
    }

    /// Every rejected fixture yields exactly its pinned error.
    #[test]
    fn non_conforming_ids_report_the_pinned_error() {
        for case in fixtures("rejected") {
            let expected = case.error.as_deref().unwrap();
            assert!(
                expected.ends_with(&format!(", expected {EXPECTING}")),
                "{}",
                case.name
            );
            let error = serde_json::from_value::<Independent>(case.id).err();
            assert_eq!(
                error.map(|error| error.to_string()).as_deref(),
                Some(expected),
                "{}",
                case.name
            );
        }
    }

    /// The public impls now delegate to this codec: same values, same errors.
    #[test]
    fn public_impls_delegate_to_the_codec() {
        for case in all_fixtures() {
            let public = serde_json::from_value::<NumberOrString>(case.id.clone())
                .map_err(|error| error.to_string());
            let codec = serde_json::from_value::<Independent>(case.id)
                .map(|id| id.0)
                .map_err(|error| error.to_string());
            assert_eq!(public, codec, "{}", case.name);
            if let Ok(id) = public {
                assert_eq!(
                    serde_json::to_string(&id).unwrap(),
                    serde_json::to_string(&Independent(id.clone())).unwrap(),
                    "{}: encoded bytes",
                    case.name
                );
            }
        }
    }

    /// Equivalence criteria E1 to E3 (docs/independent/0001-request-id-codec.md):
    /// the codec agrees with the inherited rmcp-derived oracle on every
    /// fixture, for decode outcome, decoded value and encoded bytes. Error
    /// text is excluded from E1 to E3; the codec's own errors are pinned above.
    #[test]
    fn independent_codec_matches_inherited_oracle() {
        for case in all_fixtures() {
            let text = text(&case.id);
            let inherited = serde_json::from_str::<Inherited>(&text).ok().map(|id| id.0);
            let independent = serde_json::from_str::<Independent>(&text)
                .ok()
                .map(|id| id.0);
            assert_eq!(independent, inherited, "{}: decode outcome", case.name);
            if let Some(value) = inherited {
                assert_eq!(
                    serde_json::to_string(&Independent(value.clone())).unwrap(),
                    serde_json::to_string(&Inherited(value)).unwrap(),
                    "{}: encoded bytes",
                    case.name
                );
            }
        }
    }

    /// E4: the codec works when serde buffers input, as it does for untagged
    /// and flattened JSON-RPC message types, and keeps its pinned errors there.
    #[test]
    fn decodes_through_buffered_content() {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Wrapper {
            Id {
                #[serde(with = "super")]
                id: NumberOrString,
            },
        }
        #[derive(Deserialize)]
        struct Flattened {
            #[serde(with = "super")]
            id: NumberOrString,
            #[serde(flatten)]
            _rest: serde_json::Map<String, Value>,
        }
        for case in fixtures("valid") {
            let message = serde_json::json!({ "id": case.id, "method": "ping" });
            let Wrapper::Id { id: untagged } = serde_json::from_value(message.clone()).unwrap();
            let flattened: Flattened = serde_json::from_value(message).unwrap();
            let expected: NumberOrString = serde_json::from_value(case.id).unwrap();
            assert_eq!(untagged, expected, "{}: untagged", case.name);
            assert_eq!(flattened.id, expected, "{}: flattened", case.name);
        }
        for case in fixtures("rejected") {
            let message = serde_json::json!({ "id": case.id, "method": "ping" });
            let error = serde_json::from_value::<Flattened>(message).err();
            assert_eq!(
                error.map(|error| error.to_string()).as_deref(),
                case.error.as_deref(),
                "{}: flattened",
                case.name
            );
        }
    }
}
