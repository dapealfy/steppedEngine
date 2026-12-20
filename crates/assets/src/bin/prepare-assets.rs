//! Prepares what scripts/fetch-assets.py has downloaded, so that the app can
//! load it fast: `cargo run --release --bin prepare-assets`

use std::process::ExitCode;
use std::time::Instant;

use studio_assets::{downloads, ground, library};

fn main() -> ExitCode {
    let start = Instant::now();
    let to = library().join(ground::FILE);
    let tell = |what: &str| println!("{:>5.1} s  {what}", start.elapsed().as_secs_f32());
    match ground::prepare(&downloads(), &to, tell) {
        Ok(()) => {
            let size = std::fs::metadata(&to).map_or(0, |file| file.len() / 1_000_000);
            println!(
                "{:>5.1} s  done: {}, {size} MB",
                start.elapsed().as_secs_f32(),
                to.display()
            );
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}\nRun scripts/fetch-assets.py first.");
            ExitCode::FAILURE
        }
    }
}
