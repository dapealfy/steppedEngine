//! For clients that can only start a program and talk to it through pipes. The
//! bridge passes every call on to the app. It explains the tools by itself, so
//! a client can start before the app does.

use std::error::Error;
use std::io;
use std::path::{Path, PathBuf};

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, JsonObject, ListToolsResult,
    PaginatedRequestParams, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::transport::stdio;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use serde_json::{Value, json};

use crate::connection::{Connection, support_folder};
use crate::http;
use crate::server::Reply;
use crate::tools::{info, tools};

/// Serves the client that started this program until it hangs up.
pub fn run() -> Result<(), Box<dyn Error>> {
    let folder = support_folder().ok_or("there is no home folder")?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let bridge = Bridge { folder }.serve(stdio()).await?;
        bridge.waiting().await?;
        Ok(())
    })
}

struct Bridge {
    folder: PathBuf,
}

impl ServerHandler for Bridge {
    fn get_info(&self) -> ServerConfig {
        info()
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(tools()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let result = forward(&self.folder, &request.name, request.arguments).await;
        Ok(result.into())
    }
}

/// Passes one call on to the app. `folder` is where the app leaves its note.
pub async fn forward(folder: &Path, tool: &str, arguments: Option<JsonObject>) -> CallToolResult {
    match try_forward(folder, tool, arguments).await {
        Ok(result) => result,
        Err(error) => {
            let gone = [io::ErrorKind::NotFound, io::ErrorKind::ConnectionRefused];
            Reply::failure(if gone.contains(&error.kind()) {
                "Terrain Studio is not running. Ask the user to open the app, then try again."
                    .into()
            } else {
                format!("Terrain Studio did not answer: {error}")
            })
            .into()
        }
    }
}

async fn try_forward(
    folder: &Path,
    tool: &str,
    arguments: Option<JsonObject>,
) -> io::Result<CallToolResult> {
    let Connection { port, token } = Connection::read(folder)?;
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": tool, "arguments": arguments.unwrap_or_default() },
    });
    let (host, bearer) = (format!("127.0.0.1:{port}"), format!("Bearer {token}"));
    let headers = [("Host", host.as_str()), ("Authorization", bearer.as_str())];
    let (status, body) = http::post(port, &headers, &body.to_string()).await?;
    if status != 200 {
        return Err(io::Error::other(format!(
            "status {status}, {}",
            body.trim()
        )));
    }
    let mut answer: Value = serde_json::from_str(&body)?;
    if let Some(problem) = answer["error"]["message"].as_str() {
        return Err(io::Error::other(problem));
    }
    Ok(serde_json::from_value(answer["result"].take())?)
}
