// Copyright (c) 2026 Felix Geelhaar. SPDX-License-Identifier: MIT
//
// Independently designed by mote-rs for issue #6. Not derived from rmcp: written
// from the MCP 2026-07-28 base-protocol text and JSON-RPC 2.0 section 4. See
// docs/independent/0001-request-id-codec.md for provenance and the equivalence
// criteria that must hold before this codec replaces the inherited
// `Serialize`/`Deserialize` impls of `NumberOrString` in `model.rs`.
//
// Wire contract:
// - encode: `Number(n)` as a JSON integer, `String(s)` as a JSON string;
// - decode: a JSON integer in the signed 64-bit range, or any JSON string;
//   a string of digits stays a string (the ids "42" and 42 are distinct);
// - reject: null, any number with a fractional or exponent form, integers
//   outside the signed 64-bit range, booleans, arrays and objects.
//
// Until the swap, nothing outside the tests calls this module.
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "staged until equivalence is proven")
)]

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

struct RequestIdVisitor;

impl<'de> Visitor<'de> for RequestIdVisitor {
    type Value = NumberOrString;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON-RPC request id: a string or a signed 64-bit integer")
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

    use super::NumberOrString;

    const FIXTURES: &str = include_str!("../../tests/fixtures/request_id.json");

    /// Routes a value through this codec via `#[serde(with)]`, the way the
    /// inherited type will use it after the swap.
    #[derive(Serialize, Deserialize)]
    #[serde(transparent)]
    struct Independent(#[serde(with = "super")] NumberOrString);

    fn fixtures(section: &str) -> Vec<(String, Value, Option<String>)> {
        let all: Value = serde_json::from_str(FIXTURES).unwrap();
        all[section]
            .as_array()
            .unwrap()
            .iter()
            .map(|case| {
                (
                    case["name"].as_str().unwrap().to_owned(),
                    case["id"].clone(),
                    case["kind"].as_str().map(str::to_owned),
                )
            })
            .collect()
    }

    fn fixture_text(id: &Value) -> String {
        serde_json::to_string(id).unwrap()
    }

    #[test]
    fn valid_ids_decode_and_roundtrip_byte_identically() {
        for (name, id, kind) in fixtures("valid") {
            let text = fixture_text(&id);
            let decoded: Independent = serde_json::from_str(&text).unwrap();
            let expected_kind = match &decoded.0 {
                NumberOrString::Number(_) => "number",
                NumberOrString::String(_) => "string",
            };
            assert_eq!(kind.as_deref(), Some(expected_kind), "{name}: variant");
            assert_eq!(
                serde_json::to_string(&decoded).unwrap(),
                text,
                "{name}: re-encode"
            );
        }
    }

    #[test]
    fn non_conforming_ids_are_rejected() {
        for (name, id, _) in fixtures("rejected") {
            let text = fixture_text(&id);
            assert!(
                serde_json::from_str::<Independent>(&text).is_err(),
                "{name}: {text} must be rejected"
            );
        }
    }

    /// Equivalence criterion E1-E3 (see docs/independent/0001-request-id-codec.md):
    /// the independent codec and the inherited impls agree on every fixture,
    /// for decode outcome, decoded value and encoded bytes.
    #[test]
    fn independent_codec_matches_inherited_impls() {
        for (name, id, _) in fixtures("valid").into_iter().chain(fixtures("rejected")) {
            let text = fixture_text(&id);
            let inherited = serde_json::from_str::<NumberOrString>(&text).ok();
            let independent = serde_json::from_str::<Independent>(&text)
                .ok()
                .map(|id| id.0);
            assert_eq!(independent, inherited, "{name}: decode outcome");
            if let Some(value) = inherited {
                assert_eq!(
                    serde_json::to_string(&Independent(value.clone())).unwrap(),
                    serde_json::to_string(&value).unwrap(),
                    "{name}: encoded bytes"
                );
            }
        }
    }

    /// The codec also has to work when serde buffers input, as it does for
    /// untagged and internally tagged enums around JSON-RPC messages.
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
        for (name, id, _) in fixtures("valid") {
            let message = serde_json::json!({ "id": id });
            let Wrapper::Id { id: decoded } = serde_json::from_value(message).unwrap();
            let inherited: NumberOrString = serde_json::from_value(id).unwrap();
            assert_eq!(decoded, inherited, "{name}");
        }
    }
}
