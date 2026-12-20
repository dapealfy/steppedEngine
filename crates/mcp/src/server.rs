//! The server inside the app.

use std::io;
use std::net::{Ipv4Addr, TcpListener};
use std::path::Path;
use std::sync::Arc;
use std::thread;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ListToolsResult,
    PaginatedRequestParams, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, RoleServer, ServerHandler};
use serde_json::Value;
use tokio::sync::oneshot;

use crate::calls::Call;
use crate::connection::Connection;
use crate::tools::{info, tools};

/// Where the server is found, unless something else is there already.
const PORT: u16 = 17845;

/// Hands a call to the app, which answers when it is done.
pub type App = Arc<dyn Fn(Call) -> oneshot::Receiver<Reply> + Send + Sync>;

/// What the app answers.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    pub text: String,
    /// A JPEG.
    pub picture: Option<Vec<u8>>,
    pub failed: bool,
}

impl Reply {
    pub fn failure(problem: impl Into<String>) -> Self {
        Self {
            text: problem.into(),
            picture: None,
            failed: true,
        }
    }
}

impl From<Reply> for CallToolResult {
    fn from(reply: Reply) -> Self {
        let mut content = vec![ContentBlock::text(reply.text)];
        if let Some(picture) = reply.picture {
            let picture = BASE64_STANDARD.encode(picture);
            content.push(ContentBlock::image(picture, "image/jpeg"));
        }
        if reply.failed {
            Self::error(content)
        } else {
            Self::success(content)
        }
    }
}

/// Runs until it is dropped.
pub struct Server {
    pub connection: Connection,
    /// Dropping it stops the server.
    _running: oneshot::Sender<()>,
}

impl Server {
    /// Starts listening on this computer only, and leaves a note in `folder` for
    /// clients that look for it.
    pub fn start(folder: &Path, app: App) -> io::Result<Self> {
        let mut ports = (PORT..PORT + 10).chain([0]);
        let listener = ports
            .find_map(|port| TcpListener::bind((Ipv4Addr::LOCALHOST, port)).ok())
            .ok_or_else(|| io::Error::other("no port is free"))?;
        listener.set_nonblocking(true)?;
        let connection = Connection::announce(folder, listener.local_addr()?.port())?;
        let (running, stopped) = oneshot::channel::<()>();
        let router = router(app, connection.clone());
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        thread::Builder::new()
            .name("mcp server".into())
            .spawn(move || {
                runtime.block_on(async {
                    let listener = match tokio::net::TcpListener::from_std(listener) {
                        Ok(listener) => listener,
                        Err(error) => return eprintln!("no AI control: {error}"),
                    };
                    tokio::select! {
                        result = axum::serve(listener, router).into_future() => {
                            if let Err(error) = result {
                                eprintln!("AI control ended: {error}");
                            }
                        }
                        _ = stopped => {}
                    }
                });
            })?;
        Ok(Self {
            connection,
            _running: running,
        })
    }
}

fn router(app: App, connection: Connection) -> Router {
    // Every request stands on its own, so a client survives a restart of the app.
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        // Programs send no Origin. Websites do, and none of them is welcome.
        .enforce_origin_validation();
    let service = StreamableHttpService::new(
        move || Ok(Tools { app: app.clone() }),
        Arc::new(NeverSessionManager::default()),
        config,
    );
    Router::new()
        .nest_service("/mcp", service)
        .layer(middleware::from_fn_with_state(
            Arc::new(connection),
            check_token,
        ))
}

async fn check_token(
    State(connection): State<Arc<Connection>>,
    request: Request,
    next: Next,
) -> Response {
    let header = request.headers().get(header::AUTHORIZATION);
    let shown = header.and_then(|value| value.to_str().ok()?.strip_prefix("Bearer "));
    if shown.is_some_and(|token| connection.admits(token)) {
        return next.run(request).await;
    }
    let problem = "Terrain Studio needs the token from its mcp.json as a Bearer token.";
    let headers = [(header::WWW_AUTHENTICATE, "Bearer")];
    (StatusCode::UNAUTHORIZED, headers, problem).into_response()
}

struct Tools {
    app: App,
}

impl ServerHandler for Tools {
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
        let arguments = Value::Object(request.arguments.unwrap_or_default());
        let reply = match Call::parse(&request.name, arguments) {
            Ok(call) => (self.app)(call)
                .await
                .unwrap_or_else(|_| Reply::failure("Terrain Studio is closing.")),
            Err(problem) => Reply::failure(problem),
        };
        Ok(CallToolResult::from(reply).into())
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;
    use crate::{bridge, http};

    /// A server whose app answers every call with a picture and its own name.
    struct Rig {
        server: Option<Server>,
        folder: PathBuf,
    }

    impl Rig {
        fn new(name: &str) -> Self {
            let folder = format!("terrain-studio-mcp-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(folder);
            let app: App = Arc::new(|call| {
                let (sender, receiver) = oneshot::channel();
                let picture = matches!(call, Call::CaptureView(_)).then(|| vec![1, 2, 3]);
                let reply = Reply {
                    text: format!("{call:?}"),
                    picture,
                    failed: false,
                };
                sender.send(reply).unwrap();
                receiver
            });
            Self {
                server: Some(Server::start(&folder, app).unwrap()),
                folder,
            }
        }

        fn connection(&self) -> &Connection {
            &self.server.as_ref().unwrap().connection
        }

        /// Sends a request with headers in place of the usual ones.
        fn post(&self, changed: &[(&str, &str)], method: &str, params: Value) -> (u16, Value) {
            let port = self.connection().port;
            let bearer = format!("Bearer {}", self.connection().token);
            let host = format!("127.0.0.1:{port}");
            let mut headers = vec![("Host", host.as_str()), ("Authorization", &bearer)];
            for (name, value) in changed {
                headers.retain(|(old, _)| old != name);
                if !value.is_empty() {
                    headers.push((name, value));
                }
            }
            let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
            let (status, body) = wait_for(http::post(port, &headers, &body.to_string())).unwrap();
            (status, serde_json::from_str(&body).unwrap_or(Value::Null))
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    fn wait_for<T>(future: impl Future<Output = T>) -> T {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        runtime.unwrap().block_on(future)
    }

    #[test]
    fn strangers_are_turned_away() {
        let rig = Rig::new("strangers");
        let list = |changed: &[(&str, &str)]| rig.post(changed, "tools/list", json!({})).0;
        assert_eq!(list(&[]), 200);
        assert_eq!(list(&[("Authorization", "")]), 401);
        let mut wrong = format!("Bearer {}", rig.connection().token);
        wrong.pop();
        assert_eq!(list(&[("Authorization", &wrong)]), 401);
        assert_eq!(list(&[("Authorization", &format!("{wrong}xx"))]), 401);
        // A website, and one that pretends its name is this computer's.
        assert_eq!(list(&[("Origin", "https://example.com")]), 403);
        assert_eq!(list(&[("Origin", "http://localhost:17845")]), 403);
        assert_eq!(list(&[("Host", "example.com")]), 403);

        let note = std::fs::metadata(rig.folder.join("mcp.json")).unwrap();
        assert_eq!(note.permissions().mode() & 0o777, 0o600);
        assert_eq!(rig.connection().token.len(), 64);
    }

    #[test]
    fn a_client_gets_to_know_the_tools_and_calls_them() {
        let rig = Rig::new("client");
        let hello = json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "test", "version": "1" },
        });
        let (_, answer) = rig.post(&[], "initialize", hello);
        let instructions = answer["result"]["instructions"].as_str().unwrap();
        assert!(instructions.contains("Z south"));
        let (_, answer) = rig.post(&[], "tools/list", json!({}));
        assert_eq!(
            answer["result"]["tools"].as_array().unwrap().len(),
            tools().len()
        );

        let call = json!({ "name": "capture_view", "arguments": { "view": "map" } });
        let (_, answer) = rig.post(&[], "tools/call", call);
        let content = &answer["result"]["content"];
        assert!(
            content[0]["text"]
                .as_str()
                .unwrap()
                .starts_with("CaptureView")
        );
        assert_eq!(content[1]["data"], "AQID");
        assert_eq!(content[1]["mimeType"], "image/jpeg");

        let call = json!({ "name": "undo", "arguments": { "stepz": 1 } });
        let (status, answer) = rig.post(&[], "tools/call", call);
        assert_eq!((status, &answer["result"]["isError"]), (200, &json!(true)));
        let problem = answer["result"]["content"][0]["text"].as_str().unwrap();
        assert!(problem.contains("stepz"), "{problem}");
    }

    #[test]
    fn the_bridge_passes_calls_on_and_says_when_the_app_is_gone() {
        let mut rig = Rig::new("bridge");
        let arguments = json!({ "view": "map" }).as_object().cloned();
        let call = || bridge::forward(&rig.folder, "capture_view", arguments.clone());
        let result = wait_for(call());
        assert_eq!((result.content.len(), result.is_error), (2, Some(false)));

        let before = rig.connection().clone();
        rig.server = None;
        let gone = || {
            let result = wait_for(bridge::forward(&rig.folder, "get_scene", None));
            let text = serde_json::to_string(&result.content).unwrap();
            result.is_error == Some(true) && text.contains("not running")
        };
        let start = std::time::Instant::now();
        while !gone() {
            assert!(start.elapsed().as_secs() < 10, "the server never stops");
        }
        // After a restart the token is still the same.
        let again = Connection::announce(&rig.folder, 1).unwrap();
        assert_eq!(again.token, before.token);
    }
}
