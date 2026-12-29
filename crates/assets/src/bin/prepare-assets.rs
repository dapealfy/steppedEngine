//! Prepares what scripts/fetch-assets.py and scripts/fetch-sounds.py have
//! downloaded, so that the app can load it fast:
//! `cargo run --release --bin prepare-assets`. With `ground`, `sward`, `blaze`, `plants`, `town`,
//! `props`, `cars`, `club`, `people`, `wardrobe`, `hand`, `crowd`, `acts`, `sounds`, `voices`, `story`, `radio` or `screens`
//! behind `--` it does only that part. A folder behind that gets copies of the pictures of plants and
//! buildings to look at, and of the sounds to listen to.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use studio_assets::{
    acts, blaze, characters, club, crowd, downloads, drawings, effects, garage, ground, hand, library, library_folder, people, props, radio, screens, set, sounds, spoken, stations, story,
    sward, town, voices,
};

fn main() -> ExitCode {
    let start = Instant::now();
    let only = std::env::args().nth(1);
    let pictures = std::env::args().nth(2).map(PathBuf::from);
    let tell = |what: &str| println!("{:>5.1} s  {what}", start.elapsed().as_secs_f32());
    let folder = library_folder();
    let cache = folder.join("cache");
    type Part<'a> = (&'a str, &'a str, &'a dyn Fn(&Path) -> Result<(), String>);
    let parts: [Part<'_>; 18] = [
        ("ground", ground::FILE, &|to| {
            ground::prepare(&downloads(), to, tell)
        }),
        // The grass on it is drawn, so it needs no download.
        ("sward", sward::FILE, &|to| {
            sward::prepare(to, pictures.as_deref(), tell)
        }),
        // And so are fire and smoke, which take about a minute.
        ("blaze", blaze::FILE, &|to| {
            blaze::prepare(to, pictures.as_deref(), tell)
        }),
        ("plants", library::FILE, &|to| {
            library::prepare(&downloads(), to, &cache, pictures.as_deref(), tell)
        }),
        ("town", town::FILE, &|to| {
            town::prepare(&downloads(), &drawings(), to, pictures.as_deref(), tell)
        }),
        ("props", props::FILE, &|to| {
            props::prepare(&drawings().join("props"), to, &cache.join("props"), pictures.as_deref(), tell)
        }),
        ("cars", garage::FILE, &|to| {
            garage::prepare(&downloads(), to, &cache.join("cars"), pictures.as_deref(), tell)
        }),
        ("club", club::FILE, &|to| {
            club::prepare(&downloads(), to, &cache.join("club/pictures"), pictures.as_deref(), tell)
        }),
        ("people", people::FILE, &|to| {
            people::prepare(&characters(), to, pictures.as_deref(), tell)
        }),
        ("wardrobe", people::wardrobe::FILE, &|to| {
            let looks = downloads().join("wardrobe");
            people::prepare_wardrobe(&characters().join("wardrobe"), &looks, to, &cache.join("wardrobe"), pictures.as_deref(), tell)
        }),
        ("hand", hand::FILE, &|to| {
            hand::prepare(&characters().join("hand/phone-hand.glb"), to, tell)
        }),
        ("crowd", crowd::FILE, &|to| {
            crowd::prepare(&downloads().join("npcs/parts"), to, pictures.as_deref(), tell)
        }),
        ("acts", acts::FILE, &|to| {
            acts::prepare(&characters().join("acts"), to, tell)
        }),
        ("sounds", sounds::FILE, &|to| {
            sounds::prepare(&downloads(), &effects(), &set(), to, pictures.as_deref(), tell)
        }),
        ("voices", voices::FILE, &|to| {
            voices::prepare(&[&downloads().join("voices"), &spoken()], to, tell)
        }),
        ("story", story::FILE, &|to| {
            story::prepare(&downloads().join("story"), to, tell)
        }),
        ("radio", radio::FILE, &|to| {
            radio::prepare(&stations(), &downloads().join("radio"), to, tell)
        }),
        ("screens", screens::FILE, &|to| {
            screens::prepare(&downloads().join("screens"), to, tell)
        }),
    ];
    for (name, file, prepare) in parts {
        if only.as_deref().is_some_and(|only| only != name) {
            continue;
        }
        // The cars have to be fetched by hand. Without them the game has a plain one of its own.
        if name == "cars" && only.is_none() && !downloads().join("cars").is_dir() {
            tell("no cars: ASSETS.md says where to get them");
            continue;
        }
        // Neither does everyone have the people from Tripo.
        if name == "crowd" && only.is_none() && !downloads().join("npcs/parts").is_dir() {
            tell("no people for the streets: ASSETS.md says where they come from");
            continue;
        }
        // Nor their voices.
        if name == "voices" && only.is_none() && !downloads().join("voices").is_dir() {
            tell("nobody speaks: run scripts/voices/street.py for that");
            continue;
        }
        // Nor the voices and the music of the story.
        if name == "story" && only.is_none() && !downloads().join("story").is_dir() {
            tell("the story is silent: run scripts/voices/eleven.py and scripts/story/score.py for that");
            continue;
        }
        // Nor the songs of the radio.
        if name == "radio" && only.is_none() && !downloads().join("radio").is_dir() {
            tell("no radio in the cars: ASSETS.md says where its songs come from");
            continue;
        }
        // The night club comes out of Blender, which not everyone has.
        if name == "club" && only.is_none() && !downloads().join("club").is_dir() {
            tell("no night club: PROGRESS.md says how Blender builds it");
            continue;
        }
        // Nor does everyone have the adverts of the LED screens, which take a while to draw.
        if name == "screens" && only.is_none() && !downloads().join("screens").is_dir() {
            tell("the screens in the streets stay dark: run scripts/make-screens.py for that");
            continue;
        }
        let to = folder.join(file);
        if let Err(problem) = prepare(&to) {
            let hint = match name {
                "cars" => "ASSETS.md says where to get the cars.",
                "club" => "Build the club with scripts/club/build.py first.",
                "acts" => "Run scripts/character/acts/make.py first.",
                "hand" => "Run scripts/character/phone-hand/make.py first.",
                "wardrobe" => "Run scripts/character/wardrobe/paint.py first.",
                "crowd" => "Run scripts/character/npcs/make.py first. ASSETS.md says where its models come from.",
                "voices" => "Run scripts/voices/street.py first.",
                "story" => "Run scripts/voices/eleven.py and scripts/story/score.py first.",
                "radio" => "Put its songs into assets/downloads/radio first. ASSETS.md says where they come from.",
                "screens" => "Run scripts/make-screens.py first.",
                _ => "Run scripts/fetch-assets.py and scripts/fetch-sounds.py first.",
            };
            eprintln!("{problem}\n{hint}");
            return ExitCode::FAILURE;
        }
        let size = std::fs::metadata(&to).map_or(0, |file| file.len() / 1_000_000);
        tell(&format!("done: {file}, {size} MB"));
    }
    ExitCode::SUCCESS
}
