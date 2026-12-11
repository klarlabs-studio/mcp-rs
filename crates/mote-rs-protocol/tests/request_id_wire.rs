// Copyright (c) 2026 Felix Geelhaar. SPDX-License-Identifier: MIT
//! Framework-owned wire contract for JSON-RPC request ids (issue #6, slice 1).
//!
//! Pins the public behaviour of `RequestId` inside ordinary MCP 2026-07-28
//! messages, using `tests/fixtures/request_id.json`. It checks the existing
//! public API only. It passed against the inherited impls (commit c7a6dbe) and
//! must keep passing now that they delegate to `src/model/request_id_codec.rs`.
#![cfg(all(feature = "server", feature = "client"))]
#![allow(clippy::unwrap_used)]

use mote_rs_protocol::model::{
    ClientJsonRpcMessage, ClientNotification, ClientRequest, JsonRpcMessage, JsonRpcRequest,
    NumberOrString, RequestId, ServerJsonRpcMessage,
};
use serde_json::{Value, json};

const FIXTURES: &str = include_str!("fixtures/request_id.json");

fn cases(section: &str) -> Vec<(String, Value)> {
    let all: Value = serde_json::from_str(FIXTURES).unwrap();
    all[section]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            (
                case["name"].as_str().unwrap().to_owned(),
                case["id"].clone(),
            )
        })
        .collect()
}

fn decode_request_id(message: Value) -> RequestId {
    match serde_json::from_value::<ClientJsonRpcMessage>(message.clone()).unwrap() {
        JsonRpcMessage::Request(request) => request.id,
        other => panic!("{message} did not decode as a request: {other:?}"),
    }
}

#[test]
fn ping_request_carries_every_valid_id_unchanged() {
    for (name, id) in cases("valid") {
        let message = json!({"jsonrpc":"2.0","id":id,"method":"ping"});
        let decoded: ClientJsonRpcMessage = serde_json::from_value(message.clone()).unwrap();
        let JsonRpcMessage::Request(request) = &decoded else {
            panic!("{name}: not a request: {decoded:?}");
        };
        assert_eq!(serde_json::to_value(&request.id).unwrap(), id, "{name}: id");
        let reencoded = serde_json::to_value(&decoded).unwrap();
        assert_eq!(reencoded["id"], id, "{name}: re-encoded id");
        assert_eq!(reencoded["method"], "ping", "{name}: method");
        assert_eq!(reencoded["jsonrpc"], "2.0", "{name}: version");
    }
}

#[test]
fn string_and_number_ids_are_distinct() {
    let number = decode_request_id(json!({"jsonrpc":"2.0","id":42,"method":"ping"}));
    let string = decode_request_id(json!({"jsonrpc":"2.0","id":"42","method":"ping"}));
    assert_eq!(number, NumberOrString::Number(42));
    assert_eq!(string, NumberOrString::String("42".into()));
    assert_ne!(number, string);
}

#[test]
fn result_response_echoes_the_request_id() {
    for (name, id) in cases("valid") {
        let response = json!({"jsonrpc":"2.0","id":id,"result":{"resultType":"complete"}});
        let decoded: ServerJsonRpcMessage = serde_json::from_value(response).unwrap();
        let JsonRpcMessage::Response(response) = &decoded else {
            panic!("{name}: not a response: {decoded:?}");
        };
        assert_eq!(serde_json::to_value(&response.id).unwrap(), id, "{name}");
        assert_eq!(
            serde_json::to_value(&decoded).unwrap()["id"],
            id,
            "{name}: re-encoded"
        );
    }
}

fn rejected_cases() -> Vec<(String, Value, String)> {
    let all: Value = serde_json::from_str(FIXTURES).unwrap();
    all["rejected"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            (
                case["name"].as_str().unwrap().to_owned(),
                case["id"].clone(),
                case["error"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// Decoding a request directly surfaces the codec's pinned id error.
#[test]
fn non_conforming_request_ids_report_the_pinned_error() {
    for (name, id, expected) in rejected_cases() {
        let message = json!({"jsonrpc":"2.0","id":id,"method":"ping"});
        let error = serde_json::from_value::<JsonRpcRequest<ClientRequest>>(message)
            .err()
            .map(|error| error.to_string());
        assert_eq!(error.as_deref(), Some(expected.as_str()), "{name}");
    }
}

/// Pins the current, inherited envelope behaviour (identical at c7a6dbe,
/// before the codec swap): `JsonRpcMessage` is `#[serde(untagged)]`, so when
/// the id is rejected the message falls through to the notification variant
/// and decodes as a custom notification. The id is dropped. JSON-RPC 2.0
/// expects an id-bearing message with an invalid id to be answered with
/// Invalid Request (-32600, id null). That is an envelope question, left to a
/// later slice (see docs/independent/0001-request-id-codec.md); this test makes
/// any change to it deliberate.
#[test]
fn envelope_drops_a_non_conforming_id_into_a_custom_notification() {
    for (name, id, _) in rejected_cases() {
        let message = json!({"jsonrpc":"2.0","id":id,"method":"ping"});
        let decoded = serde_json::from_value::<ClientJsonRpcMessage>(message).unwrap();
        let JsonRpcMessage::Notification(notification) = &decoded else {
            panic!("{name}: expected the notification fallback, got {decoded:?}");
        };
        let ClientNotification::CustomNotification(custom) = &notification.notification else {
            panic!("{name}: expected a custom notification, got {decoded:?}");
        };
        assert_eq!(custom.method, "ping", "{name}");
        assert_eq!(custom.params, None, "{name}");
        let reencoded = serde_json::to_value(&decoded).unwrap();
        assert_eq!(reencoded.get("id"), None, "{name}: id is dropped");
    }
}
