//! Terrain Studio: the window, the interface and the command line.

mod brush;
mod cli;
mod export;
mod files;
mod ground;
mod headless;
mod houses;
mod macos;
mod map;
mod models;
mod navigate;
mod perf;
mod play;
mod studio;
mod tools;
mod ui;
mod unity;
mod window;

use std::process::ExitCode;

use cli::Request;

fn main() -> ExitCode {
    let request = match cli::parse(std::env::args().skip(1)) {
        Ok(request) => request,
        Err(message) => {
            eprintln!("{message}\n\n{}", cli::HELP);
            return ExitCode::from(2);
        }
    };
    let result = match request {
        Request::Help => {
            print!("{}", cli::HELP);
            Ok(())
        }
        Request::Window { project, bench, play, story } => window::run(project, bench, play, story),
        Request::Screenshot(shot) => headless::screenshot(&shot),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
