use std::path::PathBuf;
use std::time::Duration;

use glam::{UVec2, Vec3, uvec2};

pub const HELP: &str = "\
Terrain Studio

  terrain-studio                      open the app
  terrain-studio --screenshot FILE    draw a PNG without opening a window
      --ui                            include the interface
      --size WIDTHxHEIGHT             in pixels (1600x1000, or 2560x1600 with --ui)
      --eye X,Y,Z                     where the camera stands, in metres
      --target X,Y,Z                  what it looks at
  terrain-studio --bench SECONDS      open the app, keep the camera turning, print measurements

X points east, Y up and Z south.
";

#[derive(Debug, PartialEq)]
pub enum Request {
    Help,
    Window { bench: Option<Duration> },
    Screenshot(Shot),
}

#[derive(Debug, PartialEq)]
pub struct Shot {
    pub file: PathBuf,
    pub ui: bool,
    pub size: UVec2,
    pub eye: Option<Vec3>,
    pub target: Option<Vec3>,
}

pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Request, String> {
    let mut arguments = arguments.into_iter();
    let (mut file, mut bench, mut size, mut eye, mut target) = (None, None, None, None, None);
    let mut ui = false;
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
            "--size" => size = Some(dimensions(&value()?)?),
            "--eye" => eye = Some(point(&value()?)?),
            "--target" => target = Some(point(&value()?)?),
            _ => return Err(format!("unknown option {name}")),
        }
    }
    let Some(file) = file else {
        if ui || size.is_some() || eye.is_some() || target.is_some() {
            return Err("--ui, --size, --eye and --target only go with --screenshot".into());
        }
        return Ok(Request::Window { bench });
    };
    if bench.is_some() {
        return Err("--bench measures the window, so it can't go with --screenshot".into());
    }
    let default_size = if ui {
        uvec2(2560, 1600)
    } else {
        uvec2(1600, 1000)
    };
    Ok(Request::Screenshot(Shot {
        file,
        ui,
        size: size.unwrap_or(default_size),
        eye,
        target,
    }))
}

fn seconds(text: &str) -> Result<Duration, String> {
    text.parse()
        .ok()
        .filter(|&seconds: &u64| seconds > 0)
        .map(Duration::from_secs)
        .ok_or_else(|| format!("{text} is not a number of seconds"))
}

fn dimensions(text: &str) -> Result<UVec2, String> {
    text.split_once('x')
        .and_then(|(x, y)| Some(uvec2(x.parse().ok()?, y.parse().ok()?)))
        // 8192 is the widest texture wgpu promises.
        .filter(|size| size.min_element() >= 16 && size.max_element() <= 8192)
        .ok_or_else(|| format!("{text} is not a size like 1600x1000, from 16 to 8192 a side"))
}

fn point(text: &str) -> Result<Vec3, String> {
    let numbers: Option<Vec<f32>> = text
        .split(',')
        .map(|part| part.trim().parse().ok().filter(|n: &f32| n.is_finite()))
        .collect();
    numbers
        .and_then(|numbers| <[f32; 3]>::try_from(numbers).ok())
        .map(Vec3::from)
        .ok_or_else(|| format!("{text} is not a position like 100,20,-50"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    fn parse(line: &str) -> Result<Request, String> {
        super::parse(line.split_whitespace().map(String::from))
    }

    #[test]
    fn opens_a_window_by_default() {
        assert_eq!(parse(""), Ok(Request::Window { bench: None }));
        let bench = Some(Duration::from_secs(600));
        assert_eq!(parse("--bench 600"), Ok(Request::Window { bench }));
    }

    #[test]
    fn reads_a_screenshot_request() {
        let expected = Shot {
            file: "a.png".into(),
            ui: false,
            size: uvec2(800, 600),
            eye: Some(vec3(-1.5, 20.0, 3.0)),
            target: None,
        };
        assert_eq!(
            parse("--screenshot a.png --size 800x600 --eye -1.5,20,3"),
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
            "--screenshot a.png --bench 5",
            "--bench 0",
            "--ui",
            "--nonsense",
        ] {
            assert!(parse(line).is_err(), "{line} was accepted");
        }
    }
}
