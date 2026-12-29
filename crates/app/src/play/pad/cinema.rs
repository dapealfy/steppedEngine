//! The camera that films him on his way as in a film, and the car that drives itself, as far as the buttons go. While he
//! holds the way down of the pad he taps Menu, and he is filmed. Held on its own it ends that. While he is filmed he holds
//! B, and the car goes to the marker by itself, or he drives it again.

use super::{Asks, Button, Moment, Set};

/// For so many seconds the way down is held until he is not filmed any more, and B until the car drives itself.
const ENDS: f32 = 0.45;
const LETS_GO: f32 = 0.6;
/// What he holds is told once it is held for so much of that. Before that it may still be a tap.
const TELLS: f32 = 0.25;

/// A button that does something once it has been held for a while: for how many seconds it is, as long as it may do that.
#[derive(Clone, Copy, Debug, Default)]
struct Held(Option<f32>);

impl Held {
    /// One frame. Returns whether he has let go of it before it has done anything, so that this was a tap.
    fn goes_on(&mut self, began: bool, held: bool, seconds: f32) -> bool {
        if began {
            self.0 = Some(0.0);
        }
        if held {
            self.0 = self.0.map(|it| it + seconds);
            return false;
        }
        self.0.take().is_some()
    }

    /// Whether he has held it for so many seconds. After that it does nothing until he presses it again.
    fn has(&mut self, long: f32) -> bool {
        self.0.take_if(|it| *it >= long).is_some()
    }

    /// How far he has held it, from 0 to 1.
    fn share(&self, long: f32) -> Option<f32> {
        self.0.map(|it| (it / long).min(1.0)).filter(|it| *it > TELLS)
    }
}

#[derive(Default)]
pub(super) struct Cinema {
    down: Held,
    other: Held,
    /// What happens if he goes on holding one of them, and how far he has held it.
    pub says: Option<(&'static str, f32)>,
}

impl Cinema {
    /// One frame. `sits` tells that he rides in something.
    pub fn goes_on(&mut self, asks: &mut Asks, (now, sits): (&Moment, bool), (began, held): (Set, Set), seconds: f32) {
        if !sits || !(now.films || now.filmed) || now.phone || now.wheel || now.tunes {
            // The same buttons are for something else.
            *self = Self::default();
            return;
        }
        // As long as he holds it nobody knows whether he only wants to see what he has.
        let tapped = self.down.goes_on(began.has(Button::Down), held.has(Button::Down), seconds);
        asks.counts = tapped;
        if began.has(Button::Menu) && (tapped || held.has(Button::Down)) {
            (asks.map, asks.counts, asks.films) = (false, false, Some(!now.filmed));
            self.down = Held::default();
        } else if now.filmed && self.down.has(ENDS) {
            asks.films = Some(false);
        }
        if now.itself || now.filmed && !now.flies {
            self.other.goes_on(began.has(Button::B), held.has(Button::B), seconds);
            asks.lets_go = self.other.has(LETS_GO);
        } else {
            self.other = Held::default();
        }
        let ends = self.down.share(ENDS).filter(|_| now.filmed).map(|it| ("Hold [|↓] for the normal camera.", it));
        let drives = if now.itself { "Hold [|B] to drive yourself." } else { "Hold [|B] and the car drives to your marker by itself." };
        self.says = ends.or_else(|| self.other.share(LETS_GO).map(|it| (drives, it)));
    }
}
