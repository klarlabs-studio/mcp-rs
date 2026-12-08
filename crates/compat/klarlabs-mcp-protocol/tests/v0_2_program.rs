//! The first test is a program written exactly as a `klarlabs-mcp-protocol`
//! 0.2 user wrote it: it names only `mcp_protocol::` and must keep compiling and
//! behaving the same through the 0.3 shim. The second checks that code mixing
//! both names shares one set of types.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use mcp_protocol::{
    ServerHandler, ServiceExt,
    model::{ClientConfig, JsonObject, ProtocolVersion},
};

struct Handler;
impl ServerHandler for Handler {}

#[tokio::test]
async fn a_v0_2_program_serves_and_discovers_through_the_shim() {
    let (client_io, server_io) = tokio::io::duplex(65536);
    let server = tokio::spawn(async move {
        Handler
            .serve(server_io)
            .await
            .unwrap()
            .waiting()
            .await
            .unwrap();
    });
    let client = ClientConfig::default().serve(client_io).await.unwrap();
    assert_eq!(
        client.peer_info().unwrap().protocol_version,
        ProtocolVersion::V_2026_07_28
    );
    assert!(client.list_tools(None).await.unwrap().tools.is_empty());
    client.cancel().await.unwrap();
    server.await.unwrap();
}

#[test]
fn exported_macros_and_types_are_the_engine_ones() {
    let object: JsonObject = mcp_protocol::object!({ "name": "mote" });
    assert_eq!(object["name"], "mote");
    let version: mote_rs_protocol::model::ProtocolVersion = ProtocolVersion::V_2026_07_28;
    assert_eq!(
        version,
        mote_rs_protocol::model::ProtocolVersion::V_2026_07_28
    );
}
