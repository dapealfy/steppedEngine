//! Prepares what scripts/fetch-assets.py has downloaded, so that the app can
//! load it fast: `cargo run --release --bin prepare-assets`. With `ground`,
//! `plants` or `town` behind `--` it does only that part. A folder behind that
//! gets copies of the pictures of plants and buildings to look at.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use studio_assets::{downloads, drawings, ground, library, library_folder, town};

fn main() -> ExitCode {
    let start = Instant::now();
    let only = std::env::args().nth(1);
    let pictures = std::env::args().nth(2).map(PathBuf::from);
    let tell = |what: &str| println!("{:>5.1} s  {what}", start.elapsed().as_secs_f32());
    let folder = library_folder();
    let cache = folder.join("cache");
    type Part<'a> = (&'a str, &'a str, &'a dyn Fn(&Path) -> Result<(), String>);
    let parts: [Part<'_>; 3] = [
        ("ground", ground::FILE, &|to| {
            ground::prepare(&downloads(), to, tell)
        }),
        ("plants", library::FILE, &|to| {
            library::prepare(&downloads(), to, &cache, pictures.as_deref(), tell)
        }),
        ("town", town::FILE, &|to| {
            town::prepare(&downloads(), &drawings(), to, pictures.as_deref(), tell)
        }),
    ];
    for (name, file, prepare) in parts {
        if only.as_deref().is_some_and(|only| only != name) {
            continue;
        }
        let to = folder.join(file);
        if let Err(problem) = prepare(&to) {
            eprintln!("{problem}\nRun scripts/fetch-assets.py first.");
            return ExitCode::FAILURE;
        }
        let size = std::fs::metadata(&to).map_or(0, |file| file.len() / 1_000_000);
        tell(&format!("done: {file}, {size} MB"));
    }
    ExitCode::SUCCESS
}
