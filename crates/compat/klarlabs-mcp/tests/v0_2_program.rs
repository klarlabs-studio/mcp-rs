//! The first test is a program written exactly as a `klarlabs-mcp` 0.2 user
//! wrote it: it names only `mcp_rs::`, never `mote_rs::`, and must keep
//! compiling and behaving the same through the 0.3 shim. The second checks
//! that code mixing both names shares one set of types.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use mcp_rs::protocol::ClientServiceExt as _;
use mcp_rs::protocol::{RoleClient, ServiceExt, service::RunningService};
use mcp_rs::schemars::JsonSchema;
use mcp_rs::{Middleware, Server, ToolError, model::*};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Hello {
    name: String,
}

fn app(calls: Arc<AtomicUsize>) -> Result<Server, mcp_rs::RegistrationError> {
    let counting: Middleware = Arc::new(move |ctx, args, next| {
        calls.fetch_add(1, Ordering::SeqCst);
        next(ctx, args)
    });
    let mut server = Server::new("v0-2-app", "0.2.0").with_middleware(counting);
    server
        .tool("hello")
        .description("Say hello")
        .handler(|_ctx, input: Hello| async move {
            Ok::<_, ToolError>(format!("Hello {}", input.name))
        })?;
    Ok(server)
}

async fn connect(server: Server) -> (RunningService<RoleClient, ()>, tokio::task::JoinHandle<()>) {
    let (client_io, server_io) = tokio::io::duplex(65536);
    let task = tokio::spawn(async move {
        let running = server.serve(server_io).await.unwrap();
        let _ = running.waiting().await;
    });
    let client = ()
        .serve_with_lifecycle(
            client_io,
            mcp_rs::protocol::ClientLifecycleMode::Discover {
                preferred_versions: vec![ProtocolVersion::V_2026_07_28],
            },
        )
        .await
        .unwrap();
    (client, task)
}

#[tokio::test]
async fn a_v0_2_program_builds_and_serves_through_the_shim() {
    let calls = Arc::new(AtomicUsize::new(0));
    let (client, task) = connect(app(calls.clone()).unwrap()).await;

    let peer = client.peer_info().unwrap();
    assert_eq!(peer.server_info.as_ref().unwrap().name, "v0-2-app");
    let tools = client.list_tools(None).await.unwrap().tools;
    assert_eq!(tools[0].name, "hello");

    let arguments = json!({"name": "Mote"}).as_object().unwrap().clone();
    let result = client
        .call_tool(CallToolRequestParams::new("hello".to_owned()).with_arguments(arguments))
        .await
        .unwrap();
    let result: Value = serde_json::to_value(result).unwrap();
    assert_eq!(result["content"][0]["text"], "Hello Mote");
    assert_eq!(result["isError"], false);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    client.cancel().await.unwrap();
    task.await.unwrap();
}

/// Code half-migrated to `mote_rs` passes values to code still on `mcp_rs`:
/// the shim re-exports the same types, so no conversion is needed.
#[test]
fn shim_types_are_mote_types() {
    fn migrated(server: mote_rs::Server) -> mcp_rs::Server {
        server
    }
    let error: mote_rs::ToolError = mcp_rs::ToolError::new("same type");
    assert_eq!(error.to_string(), "same type");
    let _server: mcp_rs::Server = migrated(mcp_rs::Server::new("mixed", "1"));
    assert_eq!(
        std::any::TypeId::of::<mcp_rs::model::Tool>(),
        std::any::TypeId::of::<mote_rs::model::Tool>()
    );
}
