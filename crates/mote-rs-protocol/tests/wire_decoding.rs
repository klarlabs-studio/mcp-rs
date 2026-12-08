//! Ordinary-input decoding of 2026-07-28 wire shapes: cache hints, capability
//! extension maps and optional request parameters.
#![cfg(all(feature = "server", feature = "client"))]
#![allow(clippy::unwrap_used)]

use mote_rs_protocol::model::{
    CacheScope, ClientJsonRpcMessage, ClientRequest, JsonRpcMessage, ServerCapabilities,
    ServerResult,
};
use serde_json::{Value, json};

fn list_tools_ttl(ttl: Value) -> Option<u64> {
    let result: ServerResult = serde_json::from_value(
        json!({"resultType":"complete","tools":[],"ttlMs":ttl,"cacheScope":"public"}),
    )
    .unwrap();
    let ServerResult::ListToolsResult(result) = result else {
        panic!("ttlMs {ttl} did not decode as a typed list result: {result:?}");
    };
    assert_eq!(result.cache_scope, Some(CacheScope::Public));
    result.ttl_ms
}

fn read_resource_ttl(ttl: Value) -> Option<u64> {
    let result: ServerResult = serde_json::from_value(json!({"contents":[],"ttlMs":ttl})).unwrap();
    let ServerResult::ReadResourceResult(result) = result else {
        panic!("ttlMs {ttl} did not decode as a typed read result: {result:?}");
    };
    result.ttl_ms
}

fn discover_ttl(ttl: Value) -> u64 {
    let result: ServerResult = serde_json::from_value(json!({
        "resultType":"complete",
        "supportedVersions":["2026-07-28"],
        "capabilities":{},
        "ttlMs":ttl,
        "cacheScope":"private"
    }))
    .unwrap();
    let ServerResult::DiscoverResult(result) = result else {
        panic!("ttlMs {ttl} did not decode as a typed discover result: {result:?}");
    };
    result.ttl_ms
}

#[test]
fn ttl_ms_accepts_every_json_number_form_without_extending_freshness() {
    let cases = [
        (json!(60000), 60_000),
        (json!(60000.0), 60_000),
        (json!(6e4), 60_000),
        (json!(1500.9), 1_500),
        (json!(0), 0),
        (json!(0.0), 0),
        (json!(-5), 0),
        (json!(-0.5), 0),
        (json!(u64::MAX), u64::MAX),
        (json!(1e300), u64::MAX),
    ];
    for (ttl, expected) in cases {
        assert_eq!(list_tools_ttl(ttl.clone()), Some(expected), "list {ttl}");
        assert_eq!(read_resource_ttl(ttl.clone()), Some(expected), "read {ttl}");
        assert_eq!(discover_ttl(ttl.clone()), expected, "discover {ttl}");
    }
    assert_eq!(list_tools_ttl(Value::Null), None);
    let absent: ServerResult = serde_json::from_value(json!({"contents":[]})).unwrap();
    assert!(matches!(absent, ServerResult::ReadResourceResult(r) if r.ttl_ms.is_none()));
}

#[test]
fn capability_extension_and_experimental_maps_round_trip_unchanged() {
    let wire = json!({
        "experimental":{"com.example/beta":{"level":2,"flags":["a"]}},
        "extensions":{
            "io.modelcontextprotocol/tasks":{},
            "com.example/x":{"nested":{"k":[1,{"n":null}]},"version":"1.2"}
        },
        "tools":{"listChanged":true}
    });
    let capabilities: ServerCapabilities = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(&capabilities).unwrap(), wire);

    let result: ServerResult = serde_json::from_value(json!({
        "resultType":"complete",
        "supportedVersions":["2026-07-28"],
        "capabilities":wire,
        "ttlMs":0,
        "cacheScope":"private"
    }))
    .unwrap();
    let ServerResult::DiscoverResult(result) = result else {
        panic!("discover result was not typed: {result:?}");
    };
    assert_eq!(result.capabilities, capabilities);
}

fn client_request(message: Value) -> ClientRequest {
    match serde_json::from_value::<ClientJsonRpcMessage>(message.clone()).unwrap() {
        JsonRpcMessage::Request(request) => request.request,
        other => panic!("{message} did not decode as a request: {other:?}"),
    }
}

#[test]
fn optional_params_decode_when_absent_empty_or_meta_only() {
    for params in [None, Some(json!({})), Some(json!({"_meta":{"k":"v"}}))] {
        let mut message = json!({"jsonrpc":"2.0","id":1,"method":"tools/list"});
        let mut resources = json!({"jsonrpc":"2.0","id":2,"method":"resources/list"});
        if let Some(params) = params.clone() {
            message["params"] = params.clone();
            resources["params"] = params;
        }
        assert!(
            matches!(client_request(message), ClientRequest::ListToolsRequest(_)),
            "tools/list params {params:?}"
        );
        assert!(
            matches!(
                client_request(resources),
                ClientRequest::ListResourcesRequest(_)
            ),
            "resources/list params {params:?}"
        );
    }
    assert!(matches!(
        client_request(json!({"jsonrpc":"2.0","id":3,"method":"ping"})),
        ClientRequest::PingRequest(_)
    ));
}

#[test]
fn call_tool_result_without_content_decodes_as_empty_content() {
    let result: ServerResult =
        serde_json::from_value(json!({"structuredContent":{"value":1}})).unwrap();
    let ServerResult::CallToolResult(result) = result else {
        panic!("call result was not typed: {result:?}");
    };
    assert!(result.content.is_empty());
    assert_eq!(result.structured_content, Some(json!({"value":1})));
}
