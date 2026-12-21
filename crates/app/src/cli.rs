use std::path::PathBuf;
use std::time::Duration;

use glam::{UVec2, uvec2};
use studio_core::project::{self, ProjectError};
use studio_core::{Scene, Sun};

pub const HELP: &str = "\
Terrain Studio

  terrain-studio [PROJECT]            open the app, with a project folder if there is one
  terrain-studio --screenshot FILE    draw a PNG without opening a window
      --world valley|island|coast|lopsided|PROJECT   which example or project folder to draw
      --ui                            include the interface
      --select NAME                   with the lake, road, town or other thing of that name selected
      --size WIDTHxHEIGHT             in pixels (1600x1000, or 2560x1600 with --ui)
      --eye X,Y,Z                     where the camera stands, in metres
      --target X,Y,Z                  what it looks at
      --sun DIRECTION,HEIGHT          in degrees, clockwise from north and above the horizon
  terrain-studio --bench SECONDS      open the app, fly over the scene, print measurements
      --resolution PERCENT            draw the scene smaller, from 25 to 100
      --frames COUNT                  gather this many frames into a screenshot, for smooth edges
      --unity FOLDER                  also export the scene for Unity into FOLDER, seen from the same camera
      --world valley|island|coast|PROJECT   which example or project folder to fly over

X points east, Y up and Z south. A height like +20 is measured from the ground.
";

#[derive(Debug, PartialEq)]
pub enum Request {
    Help,
    Window {
        project: Option<PathBuf>,
        bench: Option<Flight>,
    },
    Screenshot(Shot),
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
}

#[derive(Debug, PartialEq)]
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
    let mut select = None;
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
            "--unity" => unity = Some(PathBuf::from(value()?)),
            "--select" => select = Some(value()?),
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
            || select.is_some()
        {
            return Err(
                "--ui, --select, --size, --eye, --target, --sun, --frames and --unity only go with --screenshot"
                    .into(),
            );
        }
        if bench.is_none() && (resolution.is_some() || world.is_some()) {
            return Err("--resolution and --world only go with --bench or --screenshot".into());
        }
        let bench = bench.map(|length| Flight {
            world: world.unwrap_or_default(),
            length,
            resolution: resolution.unwrap_or(1.0),
        });
        return Ok(Request::Window { project, bench });
    };
    if bench.is_some() || resolution.is_some() {
        return Err("--bench and --resolution can't go with --screenshot".into());
    }
    if select.is_some() && !ui {
        return Err("--select only goes with --ui".into());
    }
    let default_size = if ui {
        uvec2(2560, 1600)
    } else {
        uvec2(1600, 1000)
    };
    Ok(Request::Screenshot(Shot {
        file,
        world: world.unwrap_or_default(),
        ui,
        select,
        size: size.unwrap_or(default_size),
        eye,
        target,
        sun,
        frames: frames.unwrap_or(1),
        unity,
    }))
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

fn sun_position(text: &str) -> Result<Sun, String> {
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
            });
            Ok(Request::Window {
                project: None,
                bench,
            })
        };
        assert_eq!(parse("--bench 600 --world island"), flight(1.0));
        assert_eq!(
            parse("--bench 600 --resolution 50 --world island"),
            flight(0.5)
        );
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
        };
        assert_eq!(
            parse("--screenshot a.png --size 800x600 --eye -1.5,+20,3 --sun 120,5.5"),
            Ok(Request::Screenshot(expected))
        );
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
