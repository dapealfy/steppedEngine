use std::path::PathBuf;
use std::time::Duration;

use glam::{UVec2, uvec2};
use studio_core::project::{self, ProjectError};
use studio_core::{Scene, Sun};
use studio_play::story::Part;

use crate::play::story::sheet::Sheet;

pub const HELP: &str = "\
Terrain Studio

  terrain-studio [PROJECT]            open the app, with a project folder if there is one
  terrain-studio --screenshot FILE    draw a PNG without opening a window
      --world valley|island|coast|lopsided|PROJECT   which example or project folder to draw
      --ui                            include the interface or Play HUD
      --select NAME                   with the lake, road, town or other thing of that name selected
      --size WIDTHxHEIGHT             in pixels (1600x1000, or 2560x1600 with --ui)
      --eye X,Y,Z                     where the camera stands, in metres
      --target X,Y,Z                  what it looks at
      --sun DIRECTION,HEIGHT          in degrees, clockwise from north and above the horizon, below 0 for dusk and night
      --also FILE X,Y,Z X,Y,Z         another picture in the same go, from there towards that; may come many times
  terrain-studio --bench SECONDS      open the app, fly over the scene, print measurements
      --resolution PERCENT            draw the scene smaller, from 25 to 100
      --frames COUNT                  gather this many frames into a screenshot, for smooth edges
      --unity-ground FOLDER           refresh only the Surface folder of an existing Unity export
      --unity FOLDER                  also export the scene for Unity into FOLDER, seen from the same camera
      --world valley|island|coast|PROJECT   which example or project folder to fly over
      --story PART                    play the story from there instead of flying, without its sound
  terrain-studio --play               open the app and play at once, where the camera looks
  terrain-studio --drive ROAD         open the island and drive along a road without hands, print measurements
      --drive ROAD                    again for the next road, or several names with commas between them
      --resolution PERCENT            draw the scene smaller, from 25 to 100
  terrain-studio --screenshot FILE --play|--ride|--drive ROAD   a picture from Play
      --ride                          in a car below the camera, straight ahead at full throttle
      --seconds SECONDS               of play before the picture, 4 if not given
      --from X,Y,Z                    looking at the player from there, instead of from behind
      --listen FILE.wav               also write what one hears until then
  terrain-studio --story PART         open the island and play the story from there: gold, arrivals, to_merak,
                                      rental, bike, car, door, field, after, road, call, north, harbour,
                                      window, hungry, komang, earn, supper, dark, sink, shelf, pier, rusli, crates,
                                      paid, lex, coffee, utara, half, rent, speakers, gadai, gently, stage, poster,
                                      walls, pot, nine, fuse, rice, nadia, dawn, yosep or roam
  terrain-studio --screenshot FILE --story PART   small pictures of a scene side by side, each WIDTHxHEIGHT (640x400)
      --every SECONDS                 between two of them, 1.5 if not given
      --during FROM,UNTIL             only from so many seconds after its beginning until then
                                      With PART..PART all parts between two of them, in which the player is at once
                                      where he has to go (STORY_WAY=bike, car or rental tells how he gets to Merak)
      --listen FILE.wav               also write what one hears meanwhile

X points east, Y up and Z south. A height like +20 is measured from the ground.
";

#[derive(Debug, PartialEq)]
pub enum Request {
    Help,
    Window {
        project: Option<PathBuf>,
        bench: Option<Flight>,
        /// Play at once.
        play: bool,
        /// Play the story from this part on.
        story: Option<String>,
    },
    Screenshot(Box<Shot>),
}

/// What there is to see.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum World {
    #[default]
    Valley,
    Island,
    Coast,
    /// A small world for proving that the Unity export mirrors nothing.
    Lopsided,
    Project(PathBuf),
}

impl World {
    pub fn scene(&self) -> Result<Scene, ProjectError> {
        match self {
            Self::Valley => Ok(Scene::valley()),
            Self::Island => Ok(Scene::island()),
            Self::Coast => Ok(Scene::coast()),
            Self::Lopsided => Ok(crate::unity::lopsided()),
            Self::Project(folder) => project::load(folder),
        }
    }
}

/// A measured flight over the scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    pub world: World,
    pub length: Duration,
    /// Scene pixels per window pixel, along each side.
    pub resolution: f32,
    /// Roads to drive along without hands instead of flying, one after the other.
    pub drive: Vec<String>,
}

/// A picture from Play: where the camera looks, or on a test drive.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rehearsal {
    pub on: bool,
    pub drive: Vec<String>,
    /// In a car below the camera, straight ahead.
    pub ride: bool,
    /// Of play before the picture.
    pub seconds: f32,
    /// Where the picture is taken from, if not from behind the player.
    pub from: Option<Spot>,
    /// Where to write what one hears.
    pub listen: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub file: PathBuf,
    pub world: World,
    pub ui: bool,
    /// What is selected in a picture of the interface.
    pub select: Option<String>,
    pub size: UVec2,
    pub eye: Option<Spot>,
    pub target: Option<Spot>,
    pub sun: Option<Sun>,
    /// Frames gathered into the picture, from a camera that shakes by less
    /// than a pixel.
    pub frames: u32,
    /// Where to export the scene for Unity as well.
    pub unity: Option<PathBuf>,
    pub unity_ground: Option<PathBuf>,
    pub play: Rehearsal,
    /// A scene of the story instead, in many small pictures.
    pub story: Option<Sheet>,
    /// Further pictures of the same moment: where to write each, where it is taken from,
    /// and what it looks at.
    pub also: Vec<(PathBuf, Spot, Spot)>,
}

/// A place in the world, whose height may count from the ground there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub above_ground: bool,
}

pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Request, String> {
    let mut arguments = arguments.into_iter();
    let (mut file, mut bench, mut size) = (None, None, None);
    let (mut eye, mut target, mut sun) = (None, None, None);
    let (mut resolution, mut world, mut project) = (None, None, None);
    let mut ui = false;
    let mut frames = None;
    let mut unity = None;
    let mut unity_ground = None;
    let mut select = None;
    let (mut play, mut drive, mut play_seconds) = (false, Vec::new(), None);
    let (mut ride, mut from, mut listen) = (false, None, None);
    let mut also = Vec::new();
    let (mut story, mut every, mut during) = (None, None, None);
    while let Some(name) = arguments.next() {
        let mut value = || {
            arguments
                .next()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match name.as_str() {
            "--help" | "-h" => return Ok(Request::Help),
            "--ui" => ui = true,
            "--screenshot" => file = Some(PathBuf::from(value()?)),
            "--bench" => bench = Some(seconds(&value()?)?),
            "--resolution" => resolution = Some(percentage(&value()?)?),
            "--world" => world = Some(example(value()?)),
            "--size" => size = Some(dimensions(&value()?)?),
            "--eye" => eye = Some(spot(&value()?)?),
            "--target" => target = Some(spot(&value()?)?),
            "--sun" => sun = Some(sun_position(&value()?)?),
            "--unity-ground" => unity_ground = Some(PathBuf::from(value()?)),
            "--unity" => unity = Some(PathBuf::from(value()?)),
            "--select" => select = Some(value()?),
            "--play" => play = true,
            "--ride" => ride = true,
            "--from" => from = Some(spot(&value()?)?),
            "--listen" => listen = Some(PathBuf::from(value()?)),
            "--also" => also.push((PathBuf::from(value()?), spot(&value()?)?, spot(&value()?)?)),
            "--drive" => drive.push(value()?),
            "--story" => story = Some(parts(value()?)?),
            "--every" => every = Some(value()?.parse::<f32>().ok().filter(|it| *it > 0.0).ok_or("--every needs a number of seconds")?),
            "--during" => during = Some(span(&value()?)?),
            "--seconds" => {
                let seconds: f32 = value()?
                    .parse()
                    .ok()
                    .filter(|it: &f32| (0.0..=3600.0).contains(it))
                    .ok_or("--seconds needs a number from 0 to 3600")?;
                play_seconds = Some(seconds);
            }
            "--frames" => {
                let count: u32 = value()?
                    .parse()
                    .map_err(|_| "--frames needs a whole number")?;
                if !(1..=256).contains(&count) {
                    return Err("--frames goes from 1 to 256".into());
                }
                frames = Some(count);
            }
            _ if name.starts_with('-') || project.is_some() => {
                return Err(format!("unknown option {name}"));
            }
            _ => project = Some(PathBuf::from(name)),
        }
    }
    if project.is_some() && (file.is_some() || bench.is_some()) {
        return Err("--world chooses the project for --screenshot and --bench".into());
    }
    let Some(file) = file else {
        if ui
            || size.is_some()
            || eye.is_some()
            || target.is_some()
            || sun.is_some()
            || frames.is_some()
            || unity.is_some()
            || unity_ground.is_some()
            || select.is_some()
            || ride
            || from.is_some()
            || listen.is_some()
            || !also.is_empty()
        {
            return Err(
                "--ui, --select, --size, --eye, --target, --sun, --frames, --unity, --ride, --from, --listen and --also only go with --screenshot"
                    .into(),
            );
        }
        if bench.is_none() && drive.is_empty() && (resolution.is_some() || world.is_some()) {
            return Err("--resolution and --world only go with --bench, --drive or --screenshot".into());
        }
        if play_seconds.is_some() {
            return Err("--seconds only goes with --screenshot".into());
        }
        if (play || !drive.is_empty()) && (bench.is_some() || project.is_some() && !drive.is_empty()) {
            return Err("--play and --drive can't go with --bench, nor --drive with a project".into());
        }
        let bench = if drive.is_empty() {
            // The story is played as large as in the app, and on its island.
            let told = story.is_some();
            bench.map(|length| Flight {
                world: world.unwrap_or(if told { World::Island } else { World::default() }),
                length,
                resolution: resolution.unwrap_or(if told { 0.7 } else { 1.0 }),
                drive: Vec::new(),
            })
        } else {
            // The roads of the island, unless another world is chosen. It ends
            // when the car has arrived.
            Some(Flight {
                world: world.unwrap_or(World::Island),
                length: Duration::from_secs(7200),
                resolution: resolution.unwrap_or(0.7),
                drive,
            })
        };
        let drives = bench.as_ref().is_some_and(|it| !it.drive.is_empty());
        if every.is_some() || during.is_some() || story.is_some() && (play || drives || project.is_some()) {
            return Err("--every and --during only go with --screenshot and --story, and --story with nothing else but --bench".into());
        }
        let story = match story {
            Some((_, Some(_))) => return Err("only --screenshot shows the story from one part to another".into()),
            it => it.map(|it| it.0),
        };
        return Ok(Request::Window { project, bench, play, story });
    };
    if bench.is_some() || resolution.is_some() {
        return Err("--bench and --resolution can't go with --screenshot".into());
    }
    if unity_ground.is_some() && (ui || unity.is_some()) {
        return Err("--unity-ground cannot be combined with --unity or --ui".into());
    }
    if select.is_some() && !ui {
        return Err("--select only goes with --ui".into());
    }
    let (from_then, until) = during.unwrap_or((0.0, f32::MAX));
    let story = story.map(|(part, to)| Sheet { part, to, every: every.unwrap_or(1.5), from: from_then, until, listen: listen.take() });
    if story.is_some() && (play || ride || ui || !drive.is_empty()) || story.is_none() && every.is_some() {
        return Err("--story does not go with --play, --ride, --drive and --ui, and --every only goes with --story".into());
    }
    let play = Rehearsal {
        on: play || ride || !drive.is_empty(),
        drive,
        ride,
        seconds: play_seconds.unwrap_or(4.0),
        from,
        listen,
    };
    if (from.is_some() || play.listen.is_some()) && !play.on {
        return Err("--from and --listen only go with --play, --ride and --drive".into());
    }
    if play.on && (unity.is_some() || unity_ground.is_some()) {
        return Err("--play and --drive can't go with --unity".into());
    }
    let default_size = if ui {
        uvec2(2560, 1600)
    } else if story.is_some() {
        uvec2(640, 400)
    } else {
        uvec2(1600, 1000)
    };
    Ok(Request::Screenshot(Box::new(Shot {
        file,
        world: world.unwrap_or(if story.is_some() { World::Island } else { World::default() }),
        ui,
        select,
        size: size.unwrap_or(default_size),
        eye,
        target,
        sun,
        frames: frames.unwrap_or(1),
        unity,
        unity_ground,
        play,
        story,
        also,
    })))
}

/// One part of the story, or the first and the last one of several.
fn parts(text: String) -> Result<(String, Option<String>), String> {
    match text.split_once("..") {
        Some((from, to)) => Ok((part(from.into())?, Some(part(to.into())?))),
        None => Ok((part(text)?, None)),
    }
}

/// A part of the story, by its name.
fn part(text: String) -> Result<String, String> {
    if Part::named(&text).is_some() { Ok(text) } else { Err(format!("the story has no part called {text}")) }
}

/// Two numbers of seconds.
fn span(text: &str) -> Result<(f32, f32), String> {
    let (from, until) = text.split_once(',').ok_or("--during needs FROM,UNTIL")?;
    match (from.trim().parse(), until.trim().parse()) {
        (Ok(from), Ok(until)) if from < until => Ok((from, until)),
        _ => Err(format!("{text} is no span of seconds")),
    }
}

fn seconds(text: &str) -> Result<Duration, String> {
    text.parse()
        .ok()
        .filter(|&seconds: &u64| seconds > 0)
        .map(Duration::from_secs)
        .ok_or_else(|| format!("{text} is not a number of seconds"))
}

fn example(text: String) -> World {
    match text.as_str() {
        "valley" => World::Valley,
        "island" => World::Island,
        "coast" => World::Coast,
        "lopsided" => World::Lopsided,
        _ => World::Project(text.into()),
    }
}

fn percentage(text: &str) -> Result<f32, String> {
    text.parse()
        .ok()
        .filter(|percent| (25.0..=100.0).contains(percent))
        .map(|percent: f32| percent / 100.0)
        .ok_or_else(|| format!("{text} is not a percentage from 25 to 100"))
}

fn dimensions(text: &str) -> Result<UVec2, String> {
    text.split_once('x')
        .and_then(|(x, y)| Some(uvec2(x.parse().ok()?, y.parse().ok()?)))
        // 8192 is the widest texture wgpu promises.
        .filter(|size| size.min_element() >= 16 && size.max_element() <= 8192)
        .ok_or_else(|| format!("{text} is not a size like 1600x1000, from 16 to 8192 a side"))
}

fn numbers<const N: usize>(text: &str) -> Option<[f32; N]> {
    let numbers: Option<Vec<f32>> = text
        .split(',')
        .map(|part| part.trim().parse().ok().filter(|n: &f32| n.is_finite()))
        .collect();
    numbers?.try_into().ok()
}

fn spot(text: &str) -> Result<Spot, String> {
    let [x, y, z] =
        numbers(text).ok_or_else(|| format!("{text} is not a position like 100,20,-50"))?;
    let height = text.split(',').nth(1).expect("there are three numbers");
    Ok(Spot {
        x,
        y,
        z,
        above_ground: height.trim().starts_with('+'),
    })
}

pub fn sun_position(text: &str) -> Result<Sun, String> {
    numbers(text)
        .map(|[azimuth, elevation]| Sun { azimuth, elevation })
        .ok_or_else(|| format!("{text} is not a sun position like 120,30"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Request, String> {
        super::parse(line.split_whitespace().map(String::from))
    }

    #[test]
    fn opens_a_window_by_default() {
        let window = |project| {
            Ok(Request::Window {
                project,
                bench: None,
                play: false,
                story: None,
            })
        };
        assert_eq!(parse(""), window(None));
        assert_eq!(parse("Bali"), window(Some("Bali".into())));
        let flight = |resolution| {
            let length = Duration::from_secs(600);
            let bench = Some(Flight {
                world: World::Island,
                length,
                resolution,
                drive: Vec::new(),
            });
            Ok(Request::Window {
                project: None,
                bench,
                play: false,
                story: None,
            })
        };
        assert_eq!(parse("--bench 600 --world island"), flight(1.0));
        assert_eq!(
            parse("--bench 600 --resolution 50 --world island"),
            flight(0.5)
        );
        // The story is measured where it is played, and as large as the app draws it.
        let told = parse("--bench 600 --story door").unwrap();
        let Ok(Request::Window { bench, .. }) = flight(0.7) else { unreachable!() };
        assert_eq!(told, Request::Window { project: None, bench, play: false, story: Some("door".into()) });
    }

    #[test]
    fn reads_a_screenshot_request() {
        let expected = Shot {
            file: "a.png".into(),
            world: World::Valley,
            ui: false,
            select: None,
            size: uvec2(800, 600),
            eye: Some(Spot {
                x: -1.5,
                y: 20.0,
                z: 3.0,
                above_ground: true,
            }),
            target: None,
            sun: Some(Sun {
                azimuth: 120.0,
                elevation: 5.5,
            }),
            frames: 1,
            unity: None,
            unity_ground: None,
            play: Rehearsal { seconds: 4.0, ..Rehearsal::default() },
            story: None,
            also: Vec::new(),
        };
        let line = "--screenshot a.png --size 800x600 --eye -1.5,+20,3 --sun 120,5.5";
        assert_eq!(parse(line), Ok(Request::Screenshot(Box::new(expected.clone()))));
        let spot = |x, y, z| Spot { x, y, z, above_ground: false };
        let also = vec![(PathBuf::from("b.png"), spot(1.0, 2.0, 3.0), spot(4.0, 5.0, 6.0))];
        assert_eq!(parse(&format!("{line} --also b.png 1,2,3 4,5,6")), Ok(Request::Screenshot(Box::new(Shot { also, ..expected }))));
    }

    #[test]
    fn rejects_what_it_cannot_do() {
        for line in [
            "--screenshot",
            "--screenshot a.png --size 800",
            "--screenshot a.png --size 0x600",
            "--screenshot a.png --size 99999x600",
            "--screenshot a.png --eye 1,2",
            "--screenshot a.png --eye 1,2,nan",
            "--screenshot a.png --sun 1,2,3",
            "--sun 120,5",
            "--screenshot a.png --bench 5",
            "--screenshot a.png --select Lake",
            "--screenshot a.png --listen a.wav",
            "--play --listen a.wav",
            "--story spoon",
            "--story gold --play",
            "--story gold --every 2",
            "--story gold..field",
            "--screenshot a.png --story gold..spoon",
            "--screenshot a.png --every 2",
            "--screenshot a.png --story gold --during 5,2",
            "--bench 0",
            "--bench 5 --resolution 10",
            "--resolution 50",
            "--world island",
            "Bali Java",
            "Bali --bench 5",
            "--ui",
            "--nonsense",
        ] {
            assert!(parse(line).is_err(), "{line} was accepted");
        }
    }
}
