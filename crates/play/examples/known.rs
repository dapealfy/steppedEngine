//! From where the player can speak to the people of the story who stand around between two scenes,
//! on the real island and without a window. For each of them he is put down in circles around them
//! and looks at them: `o` they have an ear for him, `.` something is in between, `x` nobody can
//! stand there. A line is a direction, counted clockwise from where they look, and a column how
//! far away he is.
//! `cargo run --release -p studio-play --example known -- [NAME ...]`

use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use glam::{Vec3, vec2, vec3};
use studio_assets::acts::Acts;
use studio_core::*;
use studio_play::crowd::Social;
use studio_play::story::{Book, Part, Story};
use studio_play::{Controls, Land, Play, STEP, Start};
use studio_town::Settled;

/// Who stands where in which part, as assets/story/chapter-1.json has it: the mark, and how far
/// to the right, up and ahead of it.
const ALL: [(&str, &str, &str, [f32; 3]); 9] = [
    ("Nyoman", "rental", "airport.nyoman", [0.0, 0.0, 0.0]),
    ("Gede", "earn", "harbour.clerk", [0.0, 0.0, 0.2]),
    ("Komang", "earn", "komang.counter", [0.0, 0.0, 0.0]),
    ("Rusli", "coffee", "harbour.rusli", [0.0, 0.0, 0.0]),
    ("Lex", "half", "utara.lot", [-1.5, 0.15, 24.54]),
    ("Lex", "gently", "utara.stage", [0.0, 0.0, -2.75]),
    ("Lex", "walls", "utara.stage", [0.0, 0.0, -2.75]),
    ("Lex", "roam", "utara.stage", [0.0, 0.0, -2.75]),
    ("Darma", "gently", "gadai.counter", [0.0, 0.0, 0.0]),
];
const AWAY: [f32; 8] = [0.9, 1.3, 1.8, 2.5, 3.5, 4.5, 6.0, 7.5];

fn main() {
    let names: Vec<String> = std::env::args().skip(1).collect();
    let gpu = Gpu::open().expect("a GPU");
    let scene = Scene::island();
    let network = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&network);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();
    let pools: Vec<Pool> = scene.lakes.iter().filter_map(|lake| lake.fill(&heights, scene.sea)).collect();
    let settled = Arc::new(Settled::new(&scene, &network, &heights, &pools));
    let heights = Arc::new(settled.ground(&heights));
    let library = studio_assets::library_folder();
    let looks = studio_assets::crowd::wardrobe(&library.join(studio_assets::crowd::FILE)).expect("people").looks(1);
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/story");
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).expect("the film lies there");
    let marks: BTreeMap<String, [f32; 4]> = serde_json::from_str(&read("marks.json")).unwrap();
    let runs: Vec<_> = ALL.iter().filter(|it| names.is_empty() || names.iter().any(|name| name.eq_ignore_ascii_case(it.0))).collect();
    for some in runs.chunks(3) {
        std::thread::scope(|scope| {
            let all: Vec<_> = some.iter().map(|&&(who, part, mark, by)| {
                let (marks, looks, land) = (&marks, looks.clone(), Land {
                    heights: heights.clone(),
                    roads: settled.roads.clone(),
                    settled: settled.clone(),
                    sea: scene.sea,
                    pools: pools.clone(),
                    swell: Swell::default(),
                });
                let book = Book {
                    film: vec![read("prologue.json"), read("chapter-1.json")],
                    lines: ["prologue-lines.json", "chapter-1-lines.json", "known-lines.json"].map(read).to_vec(),
                    marks: read("marks.json"),
                    sounds: Default::default(),
                    acts: Acts::open(&library.join(studio_assets::acts::FILE)).unwrap_or_default(),
                };
                scope.spawn(move || {
                    let [x, y, z, heading] = marks[mark];
                    let heading = heading.to_radians();
                    let (right, ahead) = (vec2(heading.cos(), heading.sin()), vec2(heading.sin(), -heading.cos()));
                    let at = vec2(x, z) + right * by[0] + ahead * by[2];
                    let place = vec3(at.x, y + by[1], at.y);
                    let mut play = Play::new(land, Start::Looking { eye: place + Vec3::Y * 1.7, forward: vec3(0.3, -0.6, -0.7).normalize() });
                    play.populate(looks);
                    play.tell(Story::new(book, Part::named(part).unwrap()).unwrap());
                    ask(&mut play, who, part, place, heading)
                })
            }).collect();
            all.into_iter().for_each(|it| print!("{}", it.join().expect("a report")));
        });
    }
}

fn go_on(play: &mut Play, seconds: f32, focus: bool) {
    for _ in 0..(seconds / STEP).ceil() as usize {
        play.time += STEP;
        play.update(STEP, &Controls { social: Social { focus, ..Social::default() }, ..Controls::default() });
    }
}

fn ask(play: &mut Play, who: &str, part: &str, place: Vec3, heading: f32) -> String {
    for _ in 0..4000 {
        if !play.story().unwrap().leads() {
            break;
        }
        go_on(play, 0.1, false);
        std::thread::sleep(Duration::from_millis(1));
    }
    let mut told = format!("== {who} in {part}, at {place:.1}\n     {}\n", AWAY.map(|it| format!("{it:4.1}")).join(""));
    let (mut hears, mut stands) = (0, 0);
    for step in 0..16 {
        let turn = step as f32 / 16.0 * 2.0 * PI;
        let way = vec2((heading + turn).sin(), -(heading + turn).cos());
        let marks = AWAY.map(|away| {
            let at = vec2(place.x, place.z) + way * away;
            play.put_down(at, (heading + turn + PI).rem_euclid(2.0 * PI));
            go_on(play, 0.15, true);
            let feet = play.feet();
            if feet.distance(vec3(at.x, place.y, at.y)) > 0.45 || play.status().loading {
                return "   x";
            }
            stands += 1;
            match play.prompts() {
                Some(it) if it.kind == who => {
                    hears += 1;
                    "   o"
                }
                _ => "   .",
            }
        });
        told += &format!("{:4.0} {}\n", turn.to_degrees(), marks.join(""));
    }
    told + &format!("     from {hears} of {stands} places\n")
}
