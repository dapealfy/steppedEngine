//! Records what would come out of the loudspeakers, for checking it without any.

use std::convert::Infallible;

use kira::backend::{Backend, Renderer};

/// Frames a second.
pub const RATE: u32 = 48_000;

pub struct Tape {
    renderer: Option<Renderer>,
}

impl Backend for Tape {
    type Settings = ();
    type Error = Infallible;

    fn setup(_: (), _: usize) -> Result<(Self, u32), Infallible> {
        Ok((Self { renderer: None }, RATE))
    }

    fn start(&mut self, renderer: Renderer) -> Result<(), Infallible> {
        self.renderer = Some(renderer);
        Ok(())
    }
}

impl Tape {
    /// The next frames, left and right in turn.
    pub fn record(&mut self, sound: &mut [f32]) {
        if let Some(renderer) = &mut self.renderer {
            renderer.on_start_processing();
            renderer.process(sound, 2);
        }
    }
}
