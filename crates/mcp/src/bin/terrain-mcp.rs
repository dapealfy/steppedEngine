//! Connects an MCP client that starts local programs with the running app.

fn main() -> std::process::ExitCode {
    if std::env::args().len() > 1 {
        eprintln!(
            "terrain-mcp lets an AI work in Terrain Studio.\n\
             It takes no options and is started by an MCP client, for example with\n\n  \
             claude mcp add terrain-studio -- terrain-mcp"
        );
        return std::process::ExitCode::from(2);
    }
    match studio_mcp::bridge::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("terrain-mcp: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
