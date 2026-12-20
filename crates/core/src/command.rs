use std::fmt;

use crate::{Scene, Sun};

/// One change to a scene. Buttons, brush strokes and AI requests all become commands.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    SetSun(Sun),
}

impl Command {
    fn run(self, scene: &mut Scene) -> Result<(), CommandError> {
        match self {
            Self::SetSun(sun) => {
                check("sun azimuth", sun.azimuth, 0.0, 360.0)?;
                check("sun elevation", sun.elevation, 0.0, 90.0)?;
                scene.sun = sun;
            }
        }
        Ok(())
    }
}

/// Why a command was refused. The scene is unchanged.
#[derive(Clone, Debug, PartialEq)]
pub enum CommandError {
    OutOfRange {
        what: &'static str,
        value: f32,
        min: f32,
        max: f32,
    },
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange {
                what,
                value,
                min,
                max,
            } => write!(f, "{what} is {value}, but must be from {min} to {max}"),
        }
    }
}

impl std::error::Error for CommandError {}

fn check(what: &'static str, value: f32, min: f32, max: f32) -> Result<(), CommandError> {
    // NaN fails this too, because it is inside no range.
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(CommandError::OutOfRange {
            what,
            value,
            min,
            max,
        })
    }
}

/// Owns the scene. Others can read it, but only [`Document::apply`] can change it.
#[derive(Default)]
pub struct Document {
    scene: Scene,
}

impl Document {
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Runs a command completely or not at all.
    pub fn apply(&mut self, command: Command) -> Result<(), CommandError> {
        let mut next = self.scene.clone();
        command.run(&mut next)?;
        self.scene = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_changes_the_scene() {
        let mut document = Document::default();
        let sun = Sun {
            azimuth: 270.0,
            elevation: 12.0,
        };
        document.apply(Command::SetSun(sun)).unwrap();
        assert_eq!(document.scene().sun, sun);
    }

    #[test]
    fn a_refused_command_changes_nothing() {
        let mut document = Document::default();
        for (azimuth, elevation) in [(10.0, 120.0), (-1.0, 45.0), (f32::NAN, 45.0)] {
            let sun = Sun { azimuth, elevation };
            assert!(document.apply(Command::SetSun(sun)).is_err(), "{sun:?}");
            assert_eq!(*document.scene(), Scene::default());
        }
    }

    #[test]
    fn errors_say_what_is_allowed() {
        let sun = Sun {
            azimuth: 10.0,
            elevation: 120.0,
        };
        let error = Document::default().apply(Command::SetSun(sun)).unwrap_err();
        assert_eq!(
            error.to_string(),
            "sun elevation is 120, but must be from 0 to 90"
        );
    }
}
