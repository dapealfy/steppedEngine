//! A controller in the player's hands, one for the Xbox or for the PlayStation, and what its buttons do.
//!
//! On his feet the left stick walks and the right one looks around, LT turns him to somebody or aims, RT hits or shoots,
//! and LB opens the wheel, in which the right stick points. In a vehicle he is filmed as in a film once he taps Menu while
//! he holds the way down of the pad, see `pad/cinema.rs`. All the rest stands in `pad/sheet.rs`, which also shows it on the
//! screen.
//!
//! macOS knows such controllers by itself, see `pad/apple.rs`. One that it doesn't know is left to gilrs, and so are all
//! of them on every other system. Either of them tells a [`Tracker`] how the controller stands, so that no tap gets lost
//! between two pictures. [`Pad::asks`] makes of that what the player wants. It knows nothing about the keys and the mouse,
//! and the game adds one to the other.

#[cfg(target_os = "macos")]
mod apple;
pub mod caps;
mod cinema;
#[cfg(target_os = "macos")]
mod rumble;
mod sheet;

use std::cell::RefCell;
use std::ops::{BitAnd, BitOr, BitOrAssign, Not};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Event, InputState};
use gilrs::{Axis, GamepadId, Gilrs};
use glam::{Vec2, vec2};
use studio_play::Controls;
use studio_play::arms::Trigger;
use studio_play::crowd::Social;
use studio_play::phone::Press;

use super::wheel::Moves;
use caps::Hands;

/// Closer to the middle than this a stick counts as let go, and beyond that as tilted all the way. None of them comes back
/// to its middle exactly, nor does each reach its edge.
const DEAD: [f32; 2] = [0.17, 0.96];
/// From so far on a trigger is pulled, and until it is back here.
const PULLED: [f32; 2] = [0.35, 0.2];
/// Radians a second that the right stick turns the view when it is tilted all the way, to the side and up, and how much
/// of that is left while he aims.
const TURNS: Vec2 = vec2(2.9, 1.9);
const AIMING: f32 = 0.8;
/// In so many seconds or so the view gathers that speed.
const GATHERS: f32 = 0.06;
/// Whoever tilts the stick at all walks at least at this share of his pace: nobody creeps.
const STROLLS: f32 = 0.45;
/// How fast the stick turns the steering wheel, and how fast that comes back, in locks a second.
const STEERS: [f32; 2] = [5.0, 8.0];
/// On a list the second step comes after so many seconds, and the next ones after so many more.
const STEPS: [f32; 2] = [0.42, 0.13];
/// How long the button for it has to be held on the large map until he leaves Play.
const LEAVES: f32 = 1.5;
/// How long the sheet with all the buttons stays after a tap.
const READS: f32 = 6.0;
/// Whoever has not touched it for so many seconds has left it, and the screen may turn off.
const LEFT_ALONE: f32 = 300.0;
/// The mouse has to go so far within a moment before the hints speak of it again: a table shakes too.
const SHAKES: f32 = 30.0;

/// A button, by where it lies. The four for the thumb are called what they are on one for the Xbox. The triggers are
/// among them, once they are pulled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Button {
    A,
    B,
    X,
    Y,
    Up,
    Down,
    Left,
    Right,
    Lb,
    Rb,
    Lt,
    Rt,
    Ls,
    Rs,
    Menu,
    View,
}

/// Some of the buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Set(u16);

impl Set {
    pub fn has(self, button: Button) -> bool {
        self.0 & (1 << button as u8) != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    fn put(&mut self, button: Button, there: bool) {
        self.0 = self.0 & !(1 << button as u8) | u16::from(there) << button as u8;
    }
}

impl FromIterator<Button> for Set {
    fn from_iter<T: IntoIterator<Item = Button>>(buttons: T) -> Self {
        Self(buttons.into_iter().fold(0, |all, it| all | 1 << it as u8))
    }
}

impl BitOr for Set {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOrAssign for Set {
    fn bitor_assign(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

impl BitAnd for Set {
    type Output = Self;
    fn bitand(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}

impl Not for Set {
    type Output = Self;
    fn not(self) -> Self {
        Self(!self.0)
    }
}

/// How a controller stands at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    /// The sticks, right and up, from -1 to 1.
    pub left: Vec2,
    pub right: Vec2,
    /// How far the left and the right trigger are pulled, from 0 to 1.
    pub pulls: [f32; 2],
    pub held: Set,
}

/// Hears how the controller stands whenever that changes, and keeps what has gone down and up since the game looked last.
#[derive(Default)]
pub struct Tracker {
    now: State,
    began: Set,
}

impl Tracker {
    fn hears(&mut self, mut state: State) {
        for (pull, button) in state.pulls.into_iter().zip([Button::Lt, Button::Rt]) {
            state.held.put(button, pull > PULLED[usize::from(self.now.held.has(button))]);
        }
        self.began |= state.held & !self.now.held;
        self.now = state;
    }

    fn takes(&mut self) -> Reading {
        Reading { state: self.now, began: std::mem::take(&mut self.began) }
    }
}

/// How it stands in a frame, and which buttons have gone down since the one before.
#[derive(Clone, Copy, Debug, Default)]
struct Reading {
    state: State,
    began: Set,
}

impl Reading {
    /// Somebody has it in his hands: he does something with it.
    fn is_used(&self) -> bool {
        let tilted = [self.state.left, self.state.right].iter().any(|it| it.length() > 2.0 * DEAD[0]);
        tilted || !self.began.is_empty()
    }
}

/// What goes on in the game, by which the buttons do one thing or another.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    /// A scene that he only watches, and how it ends for him.
    pub film: bool,
    pub ends: bool,
    /// He chooses clothes or a weapon.
    pub dresses: bool,
    /// The large map, on which RydeGo may want his mark.
    pub chart: bool,
    pub marks: bool,
    /// The wheel is open.
    pub wheel: bool,
    /// There is a radio within his reach, and he goes along its stations.
    pub radio: bool,
    pub tunes: bool,
    /// The phone is out.
    pub phone: bool,
    /// Something on the screen wants a yes or a no, or a scooter and a car wait for him.
    pub asked: bool,
    pub hails: bool,
    /// He is at the wheel, or at the helm, or somebody else drives him.
    pub drives: bool,
    pub rides: bool,
    /// What he drives is a helicopter.
    pub flies: bool,
    /// He could be filmed on his way as in a film, or he is, and his car drives itself.
    pub films: bool,
    pub filmed: bool,
    pub itself: bool,
    /// What he has in his hands.
    pub armed: bool,
    pub angles: bool,
    pub carries: bool,
}

/// Where he is, as far as that changes what the buttons do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Film,
    End,
    Shop,
    Mark,
    Chart,
    Seat,
    Foot,
}

impl Moment {
    fn place(&self) -> Place {
        match self {
            it if it.ends => Place::End,
            it if it.film => Place::Film,
            it if it.dresses => Place::Shop,
            it if it.marks => Place::Mark,
            it if it.chart => Place::Chart,
            it if it.drives || it.rides => Place::Seat,
            _ => Place::Foot,
        }
    }
}

/// What he does to the large map.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Chart {
    /// Where he moves over it, east and south, and how much closer he wants to see it, from -1 to 1.
    pub pans: Vec2,
    pub zooms: f32,
    /// He wants to go there, doesn't want to go anywhere, wants to see himself, or the legend.
    pub goes: bool,
    pub clears: bool,
    pub finds: bool,
    pub folds: bool,
}

/// What he wants in a frame.
#[derive(Clone, Debug, Default)]
pub struct Asks {
    pub controls: Controls,
    pub horn: bool,
    pub wheel: Moves,
    pub radio: Moves,
    pub chart: Chart,
    /// On his phone, and in a shop.
    pub presses: Vec<Press>,
    /// The way down on the phone is held, which puts it away.
    pub pulls: bool,
    /// Where he moves the mark on RydeGo's map, east and south.
    pub steers: Vec2,
    /// He wants his phone, to see his money, the large map, a yes or a no, and a scooter or else a car.
    pub takes: bool,
    pub counts: bool,
    pub map: bool,
    pub answers: Option<bool>,
    pub hails: Option<bool>,
    /// He wants to be filmed on his way, or no longer, and his car is to drive itself, or no longer.
    pub films: Option<bool>,
    pub lets_go: bool,
    /// What he has over his shoulder comes or goes, and he wants both hands free.
    pub slings: bool,
    pub frees: bool,
    /// Back to editing.
    pub leaves: bool,
    /// A button has gone down.
    pub any: bool,
}

impl Asks {
    /// Adds that to what he does with the keys and the mouse.
    pub fn join(&self, keys: &mut Controls) {
        let own = &self.controls;
        if own.stick && own.go.y == 0.0 {
            // The pedals may still be keys.
            keys.go.x = own.go.x;
        } else if own.go != Vec2::ZERO {
            keys.go = own.go;
        }
        keys.stick |= own.stick;
        keys.look += own.look;
        keys.look_front |= own.look_front;
        (keys.throttle, keys.brake) = (keys.throttle.max(own.throttle), keys.brake.max(own.brake));
        let pairs = [
            (&mut keys.run, own.run),
            (&mut keys.space, own.space),
            (&mut keys.jump, own.jump),
            (&mut keys.enter, own.enter),
            (&mut keys.fish, own.fish),
            (&mut keys.social.focus, own.social.focus),
            (&mut keys.social.greet, own.social.greet),
            (&mut keys.social.taunt, own.social.taunt),
            (&mut keys.social.punch, own.social.punch),
            (&mut keys.social.block, own.social.block),
            (&mut keys.social.dodge, own.social.dodge),
            (&mut keys.social.accept, own.social.accept),
            (&mut keys.arms.aims, own.arms.aims),
            (&mut keys.arms.holds, own.arms.holds),
            (&mut keys.arms.pulls, own.arms.pulls),
            (&mut keys.arms.reloads, own.arms.reloads),
            (&mut keys.arms.stick, own.arms.stick && own.arms.aims),
        ];
        pairs.into_iter().for_each(|(one, other)| *one |= other);
    }
}

/// Steps on a list: the first one at once, and more of them while the stick stays tilted or the button is held.
#[derive(Default)]
struct Steps {
    way: Option<Press>,
    next: f32,
}

impl Steps {
    /// Where the stick or the pad points to.
    fn points(&self, left: Vec2, held: Set) -> Option<Press> {
        let pad = [(Button::Up, Press::Up), (Button::Down, Press::Down), (Button::Left, Press::Left), (Button::Right, Press::Right)];
        let pressed = pad.into_iter().find(|it| held.has(it.0)).map(|it| it.1);
        let far = if self.way.is_some() { 0.35 } else { 0.6 };
        let tilted = match left.abs() {
            _ if left.length() < far => None,
            it if it.x > it.y => Some(if left.x > 0.0 { Press::Right } else { Press::Left }),
            _ => Some(if left.y > 0.0 { Press::Up } else { Press::Down }),
        };
        pressed.or(tilted)
    }

    fn go_on(&mut self, left: Vec2, held: Set, began: Set, seconds: f32) -> Option<Press> {
        let now = self.points(left, held | began);
        self.next -= seconds;
        let taps = self.points(Vec2::ZERO, began).is_some();
        if now != self.way || taps {
            (self.way, self.next) = (now, STEPS[0]);
            return now;
        }
        if self.next > 0.0 {
            return None;
        }
        self.next = STEPS[1];
        now
    }
}

/// Where a stick stands, without the little by which it is off in its middle.
fn tilt(stick: Vec2) -> Vec2 {
    let far = stick.length();
    if far <= DEAD[0] {
        return Vec2::ZERO;
    }
    stick / far * ((far - DEAD[0]) / (DEAD[1] - DEAD[0])).min(1.0)
}

/// What knows the controllers.
struct Source {
    #[cfg(target_os = "macos")]
    apple: Option<apple::Pads>,
    #[cfg(target_os = "macos")]
    rumble: rumble::Rumble,
    /// For all others. Without it, keys and the mouse still work.
    others: Option<Gilrs>,
    used: Option<GamepadId>,
    /// For tests: one that nobody holds.
    #[cfg(test)]
    made: Option<State>,
}

impl Source {
    fn new(tracker: &Rc<RefCell<Tracker>>) -> Self {
        #[cfg(not(target_os = "macos"))]
        let _ = tracker;
        Self {
            #[cfg(target_os = "macos")]
            apple: apple::Pads::new(tracker),
            #[cfg(target_os = "macos")]
            rumble: rumble::Rumble::new(),
            others: Gilrs::new().ok(),
            used: None,
            #[cfg(test)]
            made: None,
        }
    }

    /// Tells the tracker how the controller stands that was used last, and returns whose it is. Without one it returns
    /// nothing.
    fn follow(&mut self, tracker: &RefCell<Tracker>) -> Option<Hands> {
        #[cfg(test)]
        if let Some(made) = self.made {
            tracker.borrow_mut().hears(made);
            return Some(Hands::Xbox);
        }
        #[cfg(target_os = "macos")]
        if let Some(own) = self.apple.as_mut().and_then(|it| it.follow(tracker)) {
            // gilrs hears the same buttons, and would keep all that for later.
            while self.others.as_mut().is_some_and(|it| it.next_event().is_some()) {}
            return Some(own);
        }
        let gilrs = self.others.as_mut()?;
        while let Some(event) = gilrs.next_event() {
            self.used = Some(event.id);
            if let Some(pad) = gilrs.connected_gamepad(event.id) {
                tracker.borrow_mut().hears(stands(&pad));
            }
        }
        let used = self.used.filter(|it| gilrs.connected_gamepad(*it).is_some());
        self.used = used.or_else(|| gilrs.gamepads().next().map(|it| it.0));
        let pad = gilrs.connected_gamepad(self.used?)?;
        tracker.borrow_mut().hears(stands(&pad));
        let sony = pad.vendor_id() == Some(0x054c) || ["Sony", "PLAYSTATION", "PS4", "PS5", "DualS"].iter().any(|it| pad.name().contains(it));
        Some(if sony { Hands::PlayStation } else { Hands::Xbox })
    }

    /// How strongly its left and its right grip shake from now on. One that only gilrs knows stays still.
    fn shakes(&mut self, strong: Vec2) {
        #[cfg(target_os = "macos")]
        self.rumble.shakes(self.apple.as_ref().and_then(|it| it.controller()), strong.to_array());
        #[cfg(not(target_os = "macos"))]
        let _ = strong;
    }
}

/// How one stands that gilrs knows.
fn stands(pad: &gilrs::Gamepad) -> State {
    use gilrs::Button as Theirs;
    let all = [
        (Theirs::South, Button::A),
        (Theirs::East, Button::B),
        (Theirs::West, Button::X),
        (Theirs::North, Button::Y),
        (Theirs::DPadUp, Button::Up),
        (Theirs::DPadDown, Button::Down),
        (Theirs::DPadLeft, Button::Left),
        (Theirs::DPadRight, Button::Right),
        (Theirs::LeftTrigger, Button::Lb),
        (Theirs::RightTrigger, Button::Rb),
        (Theirs::LeftThumb, Button::Ls),
        (Theirs::RightThumb, Button::Rs),
        (Theirs::Start, Button::Menu),
        (Theirs::Select, Button::View),
    ];
    let pull = |it| pad.button_data(it).map_or(0.0, |it| it.value());
    State {
        left: vec2(pad.value(Axis::LeftStickX), pad.value(Axis::LeftStickY)),
        right: vec2(pad.value(Axis::RightStickX), pad.value(Axis::RightStickY)),
        pulls: [pull(Theirs::LeftTrigger2), pull(Theirs::RightTrigger2)],
        held: all.into_iter().filter(|it| pad.is_pressed(it.0)).map(|it| it.1).collect(),
    }
}

pub struct Pad {
    tracker: Rc<RefCell<Tracker>>,
    source: Source,
    /// Whose controller is there, and how it stands in this frame.
    own: Option<Hands>,
    now: Reading,
    /// Where he was in the frame before. What he still holds from there does nothing until he has let go of it.
    place: Place,
    stale: Set,
    steps: Steps,
    /// He runs until he lets go of the stick.
    runs: bool,
    /// Where the steering wheel is, and how fast the view turns.
    steering: f32,
    turning: Vec2,
    /// For how many seconds the button is held that leaves Play, and for how many the sheet is still there.
    leaving: f32,
    reads: f32,
    /// What he does with two of the buttons in a vehicle.
    cinema: cinema::Cinema,
    /// How far the mouse has gone within the last moment.
    shaken: f32,
    /// The window is in front, and seconds since he has touched the controller.
    front: bool,
    rests: f32,
    /// The screen stays on while he plays with it.
    #[cfg(target_os = "macos")]
    lit: Option<crate::macos::Awake>,
}

impl Pad {
    pub fn new() -> Self {
        let tracker = Rc::new(RefCell::new(Tracker::default()));
        caps::hold(Hands::Keys);
        Self {
            source: Source::new(&tracker),
            tracker,
            own: None,
            now: Reading::default(),
            place: Place::Foot,
            stale: Set::default(),
            steps: Steps::default(),
            runs: false,
            steering: 0.0,
            turning: Vec2::ZERO,
            leaving: 0.0,
            reads: 0.0,
            cinema: cinema::Cinema::default(),
            shaken: 0.0,
            front: true,
            rests: 0.0,
            #[cfg(target_os = "macos")]
            lit: None,
        }
    }

    /// Looks at the controller, once a frame. What there is to say about it is whether there is one.
    pub fn follow(&mut self, input: &InputState, mouse: Vec2) -> Option<String> {
        static TOLD: AtomicBool = AtomicBool::new(false);
        let own = self.source.follow(&self.tracker);
        if own.is_none() || !input.focused {
            // Nobody presses anything on one that is gone, or while another window is in front.
            self.tracker.borrow_mut().hears(State::default());
        }
        self.now = self.tracker.borrow_mut().takes();
        if !input.focused {
            self.now = Reading::default();
        }
        // The hints speak of what he has used last.
        self.shaken = (self.shaken + mouse.length()) * (-6.0 * input.stable_dt.min(0.1)).exp();
        let keys = input.events.iter().any(|it| matches!(it, Event::Key { pressed: true, repeat: false, .. } | Event::PointerButton { pressed: true, .. }));
        if let Some(own) = own.filter(|_| self.now.is_used()) {
            self.shaken = 0.0;
            caps::hold(own);
        } else if own.is_none() || keys || self.shaken > SHAKES {
            caps::hold(Hands::Keys);
        }
        self.front = input.focused;
        self.rests = if self.now.is_used() { 0.0 } else { self.rests + input.stable_dt };
        #[cfg(target_os = "macos")]
        {
            let plays = self.is_used() && self.front && self.rests < LEFT_ALONE;
            if plays != self.lit.is_some() {
                self.lit = plays.then(crate::macos::stay_lit);
            }
        }
        let had = std::mem::replace(&mut self.own, own);
        match (had, own) {
            (Some(_), None) => {
                TOLD.store(false, Ordering::Relaxed);
                Some("Controller disconnected.".into())
            }
            (None, Some(own)) => {
                caps::owns(own);
                // The one that has been there all the time is no news when he plays again.
                (!TOLD.swap(true, Ordering::Relaxed)).then(|| "Controller connected. Hold [View] to see what its buttons do.".into())
            }
            _ => None,
        }
    }

    /// Nothing that he does with it counts in this frame.
    pub fn let_go(&mut self) {
        self.now = Reading::default();
    }

    /// Somebody plays with it: then nobody needs the pointer.
    pub fn is_used(&self) -> bool {
        caps::hands() != Hands::Keys
    }

    /// Lets it shake that strongly, on the left and on the right, from 0 to 1. One that nobody has in his hands lies
    /// still.
    pub fn shakes(&mut self, strong: Vec2) {
        let strong = if self.is_used() && self.front { strong } else { Vec2::ZERO };
        self.source.shakes(strong);
    }

    /// How far he has held the button that leaves Play, from 0 to 1.
    pub fn leaving(&self) -> f32 {
        (self.leaving / LEAVES).min(1.0)
    }

    /// What happens if he goes on holding a button in a vehicle, and how far he has held it, from 0 to 1.
    pub fn holds(&self) -> Option<(&'static str, f32)> {
        self.cinema.says
    }

    /// Whether there is one at all.
    pub fn is_there(&self) -> bool {
        self.own.is_some()
    }

    /// What he wants now.
    pub fn asks(&mut self, now: &Moment, seconds: f32) -> Asks {
        let Reading { state, began } = self.now;
        let place = now.place();
        if self.place != place {
            self.place = place;
            self.stale |= state.held & !began;
            self.steps = Steps { way: self.steps.points(state.left, Set::default()), next: STEPS[0] };
            (self.runs, self.leaving) = (false, 0.0);
        }
        self.stale = self.stale & state.held;
        let held = state.held & !self.stale;
        let mut asks = Asks { any: !began.is_empty(), ..Asks::default() };
        if place != Place::Chart {
            self.shows_sheet(began, held, seconds);
        }
        if !matches!(place, Place::Film | Place::End) {
            asks.controls.look = self.looks(tilt(state.right), held.has(Button::Lt) && now.armed && place == Place::Foot, seconds);
        }
        match place {
            Place::Film => asks.controls.space = held.has(Button::A) || held.has(Button::X),
            Place::End => asks.controls.jump = [Button::A, Button::B, Button::X, Button::Y, Button::Rt].iter().any(|it| began.has(*it)),
            Place::Shop => self.shops(&mut asks, began, held, seconds),
            Place::Mark | Place::Chart => self.charts(&mut asks, place == Place::Mark, began, held, seconds),
            Place::Seat => self.drives(&mut asks, now, began, held, seconds),
            Place::Foot => self.walks(&mut asks, now, began, held),
        }
        if matches!(place, Place::Seat | Place::Foot) {
            asks.controls.look_front = held.has(Button::Rs);
            Self::reaches(&mut asks, now, began, held, tilt(state.right));
        }
        self.cinema.goes_on(&mut asks, (now, place == Place::Seat), (began, held), seconds);
        asks
    }

    /// How far the right stick turns the view in this frame. A little tilt turns it much more slowly, so that one can
    /// aim, and it gathers its speed for a moment.
    fn looks(&mut self, right: Vec2, aims: bool, seconds: f32) -> Vec2 {
        let wanted = right * right.length().powf(0.9);
        self.turning = if wanted == Vec2::ZERO { Vec2::ZERO } else { self.turning + (wanted - self.turning) * (1.0 - (-seconds / GATHERS).exp()) };
        self.turning * TURNS * if aims { AIMING } else { 1.0 } * seconds
    }

    /// All the buttons are on the screen as long as he holds that one, and for a while after a tap.
    fn shows_sheet(&mut self, began: Set, held: Set, seconds: f32) {
        self.reads = (self.reads - seconds).max(0.0);
        if began.has(Button::View) {
            self.reads = if self.reads > 0.5 { 0.0 } else { READS };
        } else if !began.is_empty() {
            self.reads = 0.0;
        }
        // Whoever has held it and lets go has read what he wanted.
        self.leaving = if held.has(Button::View) { self.leaving + seconds } else { 0.0 };
        if self.leaving > 0.4 {
            self.reads = 0.1;
        }
    }

    fn shops(&mut self, asks: &mut Asks, began: Set, held: Set, seconds: f32) {
        asks.presses.extend(self.steps.go_on(tilt(self.now.state.left), held, began, seconds));
        // To the other list of the one who sells weapons.
        let other = began.has(Button::Lb) || began.has(Button::Rb);
        asks.presses.extend(other.then_some(Press::Up));
        asks.presses.extend(began.has(Button::A).then_some(Press::Choose));
        asks.presses.extend(began.has(Button::B).then_some(Press::Back));
    }

    fn charts(&mut self, asks: &mut Asks, marks: bool, began: Set, held: Set, seconds: f32) {
        let State { left, right, pulls, .. } = self.now.state;
        let way = |one, other| f32::from(held.has(one)) - f32::from(held.has(other));
        let pad = vec2(way(Button::Right, Button::Left), way(Button::Up, Button::Down));
        let [left, right] = [tilt(left) + pad, tilt(right)].map(|it| vec2(it.x, -it.y));
        // A little tilt is for the last few metres.
        let eased = |it: Vec2| it.clamp_length_max(1.0) * it.length().min(1.0);
        asks.controls.look = Vec2::ZERO;
        asks.chart.zooms = pulls[1] - pulls[0];
        asks.chart.folds = began.has(Button::Rb);
        if marks {
            asks.steers = eased(left);
            asks.chart.pans = eased(right);
            asks.presses.extend(began.has(Button::A).then_some(Press::Choose));
            asks.presses.extend((began.has(Button::B) || began.has(Button::Menu)).then_some(Press::Back));
            return;
        }
        asks.chart.pans = eased(left + right);
        asks.chart.goes = began.has(Button::A);
        asks.chart.clears = began.has(Button::X);
        asks.chart.finds = began.has(Button::Y);
        asks.map = began.has(Button::B) || began.has(Button::Menu);
        // Only here he can leave Play, and not with a tap.
        self.leaving = if held.has(Button::View) { self.leaving + seconds } else { 0.0 };
        asks.leaves = self.leaving >= LEAVES;
    }

    fn drives(&mut self, asks: &mut Asks, now: &Moment, began: Set, held: Set, seconds: f32) {
        let State { left, pulls, .. } = self.now.state;
        let aside = tilt(vec2(left.x, 0.0)).x;
        let wanted = aside * (0.35 + 0.65 * aside.abs());
        let comes_back = wanted.abs() < self.steering.abs() || wanted * self.steering < 0.0;
        let step = STEERS[usize::from(comes_back)] * seconds;
        self.steering += (wanted - self.steering).clamp(-step, step);
        asks.horn = now.drives && !now.phone && !now.wheel && !now.tunes && held.has(Button::Ls);
        let controls = &mut asks.controls;
        if now.drives && self.steering != 0.0 {
            (controls.go.x, controls.stick) = (self.steering, true);
        }
        let pull = |side: usize, button| if held.has(button) { (pulls[side] - PULLED[1]) / (1.0 - PULLED[1]) } else { 0.0 };
        if now.drives {
            (controls.brake, controls.throttle) = (pull(0, Button::Lt), pull(1, Button::Rt));
        }
        // The same button chooses something on the phone.
        controls.space = !now.tunes && held.has(Button::Rb) || !now.phone && held.has(Button::A);
        if now.flies {
            // The triggers lift it and let it down, and so do these two buttons: `stick_of` in the play crate.
            controls.go.y = tilt(vec2(0.0, left.y)).y;
            controls.run = !now.phone && !now.wheel && !now.tunes && held.has(Button::B);
        }
        controls.enter = began.has(Button::Y);
    }

    fn walks(&mut self, asks: &mut Asks, now: &Moment, began: Set, held: Set) {
        self.steering = 0.0;
        let left = tilt(self.now.state.left);
        self.runs = left != Vec2::ZERO && (self.runs ^ began.has(Button::Ls));
        // While the phone is out he only walks: the other buttons are for that.
        let free = !now.phone;
        let turns = free && held.has(Button::Lt);
        let (focus, hits) = (turns && !now.armed, free && began.has(Button::Rt));
        let controls = &mut asks.controls;
        controls.go = left.normalize_or_zero() * if left == Vec2::ZERO { 0.0 } else { STROLLS + (1.0 - STROLLS) * left.length() };
        controls.run = self.runs || free && !focus && held.has(Button::A);
        controls.space = held.has(Button::X);
        controls.jump = !focus && began.has(Button::X);
        controls.enter = !focus && began.has(Button::Y);
        // With his rod in his hand he casts, and pulls in, with the trigger as well.
        controls.fish = now.angles && !focus && hits;
        controls.arms = Trigger {
            aims: now.armed && turns,
            holds: now.armed && free && held.has(Button::Rt),
            pulls: now.armed && hits,
            reloads: now.armed && free && began.has(Button::B),
            stick: true,
        };
        controls.social = Social {
            focus,
            greet: focus && began.has(Button::X),
            taunt: focus && began.has(Button::B),
            punch: hits && !now.armed && !now.angles,
            block: free && held.has(Button::Rb),
            dodge: focus && began.has(Button::A),
            accept: focus && began.has(Button::Y),
        };
        // On the wheel the same button closes that.
        asks.frees = free && !focus && !now.wheel && !now.armed && now.carries && began.has(Button::B);
    }

    /// The phone, the wheel, the radio, the large map, and what the four ways of the pad are for besides.
    fn reaches(asks: &mut Asks, now: &Moment, began: Set, held: Set, right: Vec2) {
        let turns = |button| i32::from(began.has(button));
        asks.wheel = Moves {
            begins: began.has(Button::Lb),
            held: held.has(Button::Lb),
            leaves: now.wheel && began.has(Button::B),
            turns: turns(Button::Right) - turns(Button::Left),
            stick: right,
        };
        asks.radio = Moves {
            // Whatever wants an answer comes first.
            begins: now.radio && !(now.phone || now.asked || now.hails) && began.has(Button::Left),
            held: held.has(Button::Left),
            leaves: now.tunes && began.has(Button::B),
            turns: turns(Button::Rb) - turns(Button::Lb),
            stick: right,
        };
        if now.tunes {
            // The other two go along the stations meanwhile.
            asks.wheel = Moves::default();
        }
        if now.wheel || now.tunes {
            return;
        }
        asks.map = began.has(Button::Menu);
        if now.phone {
            let pad = [(Button::Up, Press::Up), (Button::Left, Press::Left), (Button::Right, Press::Right), (Button::A, Press::Choose), (Button::B, Press::Back)];
            asks.presses.extend(pad.into_iter().filter(|it| began.has(it.0)).map(|it| it.1));
            // How long it is held decides about this one.
            asks.pulls = began.has(Button::Down) || held.has(Button::Down);
            return;
        }
        (asks.takes, asks.counts) = (began.has(Button::Up), began.has(Button::Down));
        let aside = [Button::Left, Button::Right].map(|it| began.has(it));
        if aside == [false; 2] {
            return;
        }
        match () {
            _ if now.asked => asks.answers = Some(aside[1]),
            _ if now.hails => asks.hails = Some(aside[0]),
            _ if aside[1] => asks.controls.fish = !asks.controls.social.focus,
            _ => asks.slings = now.place() == Place::Foot,
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    impl Pad {
        /// Lets somebody hold a controller that is not there.
        pub fn make(&mut self, state: State) {
            self.source.made = Some(state);
        }

        /// What he wants in the next frame, in which the controller stands like that.
        fn goes_on(&mut self, state: State, now: &Moment) -> Asks {
            self.tracker.borrow_mut().hears(state);
            self.now = self.tracker.borrow_mut().takes();
            self.asks(now, FRAME)
        }
    }

    pub fn held(buttons: &[Button]) -> State {
        let pull = |it| if buttons.contains(&it) { 1.0 } else { 0.0 };
        State { held: buttons.iter().copied().collect(), pulls: [pull(Button::Lt), pull(Button::Rt)], ..State::default() }
    }

    #[test]
    fn a_tap_between_two_frames_is_not_lost() {
        let mut tracker = Tracker::default();
        tracker.hears(held(&[Button::X]));
        tracker.hears(State { pulls: [0.0, 0.9], ..State::default() });
        tracker.hears(State::default());
        let reading = tracker.takes();
        assert_eq!((reading.began, reading.state.held), ([Button::X, Button::Rt].into_iter().collect(), Set::default()));
        assert!(tracker.takes().began.is_empty(), "it counts once");
    }

    #[test]
    fn a_trigger_does_not_flutter_where_it_begins() {
        let mut tracker = Tracker::default();
        for (pull, down) in [(0.3, false), (0.36, true), (0.3, true), (0.19, false), (0.3, false)] {
            tracker.hears(State { pulls: [pull, 0.0], ..State::default() });
            assert_eq!(tracker.now.held.has(Button::Lt), down, "at {pull}");
        }
    }

    #[test]
    fn a_stick_that_is_a_little_off_moves_nobody() {
        assert_eq!(tilt(vec2(0.1, -0.12)), Vec2::ZERO);
        assert_eq!(tilt(vec2(0.0, 0.97)), Vec2::Y);
        assert!(tilt(vec2(0.0, 0.2)).y < 0.1, "it begins softly");
        // Many of them reach further than 1 in a corner.
        assert!((tilt(vec2(0.9, 0.9)).length() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn right_stick_click_looks_from_the_front_while_held() {
        let mut pad = Pad::new();
        let foot = Moment::default();
        assert!(pad.goes_on(held(&[Button::Rs]), &foot).controls.look_front);
        assert!(!pad.goes_on(held(&[]), &foot).controls.look_front);
    }

    #[test]
    fn lt_turns_him_to_somebody_and_aims_with_a_weapon() {
        let mut pad = Pad::new();
        let empty = Moment::default();
        let wants = pad.goes_on(held(&[Button::Lt]), &empty).controls;
        assert!(wants.social.focus && !wants.arms.aims);
        let said = pad.goes_on(held(&[Button::Lt, Button::X]), &empty).controls;
        assert!(said.social.greet && !said.jump);
        let taken = pad.goes_on(held(&[Button::Lt, Button::Y]), &empty).controls;
        assert!(taken.social.accept && !taken.enter);
        let ducks = pad.goes_on(held(&[Button::Lt, Button::A]), &empty).controls;
        assert!(ducks.social.dodge && !ducks.run);
        let hits = pad.goes_on(held(&[Button::Lt, Button::Rt]), &empty).controls;
        assert!(hits.social.punch && !hits.arms.pulls);

        let armed = Moment { armed: true, carries: true, ..Moment::default() };
        let mut pad = Pad::new();
        let wants = pad.goes_on(held(&[Button::Lt]), &armed).controls;
        assert!(wants.arms.aims && !wants.social.focus);
        let shoots = pad.goes_on(held(&[Button::Lt, Button::Rt]), &armed).controls;
        assert!(shoots.arms.pulls && shoots.arms.holds && !shoots.social.punch);
        assert!(pad.goes_on(held(&[Button::B]), &armed).controls.arms.reloads);
    }

    #[test]
    fn he_runs_with_a_and_jumps_with_x() {
        let mut pad = Pad::new();
        let ahead = |buttons: &[Button]| State { left: Vec2::Y, ..held(buttons) };
        let foot = Moment::default();
        let walks = pad.goes_on(ahead(&[]), &foot).controls;
        assert_eq!((walks.go, walks.run, walks.stick), (Vec2::Y, false, false));
        let runs = pad.goes_on(ahead(&[Button::A]), &foot).controls;
        // Held with the keys, that would skip what somebody says.
        assert!(runs.run && !runs.space && !runs.jump);
        assert!(pad.goes_on(ahead(&[Button::X]), &foot).controls.jump);
        // The stick itself keeps him running until he lets go of it.
        assert!(pad.goes_on(ahead(&[Button::Ls]), &foot).controls.run);
        assert!(pad.goes_on(ahead(&[]), &foot).controls.run);
        pad.goes_on(held(&[]), &foot);
        assert!(!pad.goes_on(ahead(&[]), &foot).controls.run);
    }

    #[test]
    fn lb_opens_the_wheel_and_the_right_stick_points_in_it() {
        let mut pad = Pad::new();
        let opens = pad.goes_on(held(&[Button::Lb]), &Moment::default()).wheel;
        assert!(opens.begins && opens.held);
        let open = Moment { wheel: true, ..Moment::default() };
        let points = pad.goes_on(State { right: vec2(0.0, -1.0), ..held(&[Button::Lb, Button::Right]) }, &open);
        assert!(points.wheel.held && !points.wheel.begins && points.wheel.turns == 1);
        assert_eq!(points.wheel.stick, vec2(0.0, -1.0));
        assert!(!points.controls.fish && !points.takes, "the pad is for the wheel meanwhile");
        let full = Moment { carries: true, ..open };
        let closes = pad.goes_on(held(&[Button::Lb, Button::B]), &full);
        assert!(closes.wheel.leaves && !closes.frees, "he keeps what he has in his hand");
        assert!(!pad.goes_on(held(&[]), &open).wheel.held);
        assert!(pad.goes_on(held(&[Button::B]), &Moment { carries: true, ..Moment::default() }).frees);
    }

    #[test]
    fn the_left_side_of_the_pad_is_the_radio_at_the_wheel() {
        let mut pad = Pad::new();
        let wheel = Moment { drives: true, radio: true, ..Moment::default() };
        let begins = pad.goes_on(held(&[Button::Left]), &wheel).radio;
        assert!(begins.begins && begins.held);
        let open = Moment { tunes: true, ..wheel };
        let next = pad.goes_on(State { right: vec2(-1.0, 0.0), ..held(&[Button::Left, Button::Rb]) }, &open);
        assert!(next.radio.held && !next.radio.begins && next.radio.turns == 1 && next.radio.stick == -Vec2::X);
        assert!(!next.controls.space, "it is no handbrake meanwhile");
        let last = pad.goes_on(held(&[Button::Left, Button::Lb]), &open);
        assert!(last.radio.turns == -1 && !last.wheel.begins && !last.wheel.held, "nor does the other one open the wheel");
        assert!(pad.goes_on(held(&[Button::Left, Button::B]), &open).radio.leaves);
        pad.goes_on(State::default(), &wheel);
        // Somebody calls, and that is how he says no.
        let asked = pad.goes_on(held(&[Button::Left]), &Moment { asked: true, ..wheel });
        assert!(!asked.radio.begins && asked.answers == Some(false));
        pad.goes_on(State::default(), &Moment::default());
        assert!(!pad.goes_on(held(&[Button::Left]), &Moment::default()).radio.begins, "there is none on his feet");
    }

    #[test]
    fn what_he_still_holds_does_nothing_in_another_place() {
        let mut pad = Pad::new();
        let film = Moment { film: true, ..Moment::default() };
        assert!(pad.goes_on(held(&[Button::A]), &film).controls.space);
        // The scene is over, and he hasn't let go yet.
        let foot = Moment::default();
        let ahead = |buttons: &[Button]| State { left: Vec2::Y, ..held(buttons) };
        assert!(!pad.goes_on(ahead(&[Button::A]), &foot).controls.run);
        pad.goes_on(ahead(&[]), &foot);
        assert!(pad.goes_on(ahead(&[Button::A]), &foot).controls.run);
        // He gets out with his foot on the brake, and turns to nobody.
        let wheel = Moment { drives: true, ..Moment::default() };
        assert!(pad.goes_on(held(&[Button::Lt]), &wheel).controls.brake > 0.9);
        assert!(!pad.goes_on(held(&[Button::Lt]), &foot).controls.social.focus);
    }

    #[test]
    fn at_the_wheel_the_triggers_are_the_pedals() {
        let mut pad = Pad::new();
        let wheel = Moment { drives: true, ..Moment::default() };
        let aside = State { left: vec2(1.0, 0.3), ..held(&[Button::Rt]) };
        let first = pad.goes_on(aside, &wheel).controls;
        assert!((first.throttle - 1.0).abs() < 1e-5 && first.brake == 0.0);
        // The stick turns the steering wheel, though not at once, and is no pedal.
        assert!(first.stick && 0.0 < first.go.x && first.go.x < 0.2 && first.go.y == 0.0);
        let last = (0..30).map(|_| pad.goes_on(aside, &wheel).controls.go.x).last().unwrap();
        assert_eq!(last, 1.0);
        let back = (0..30).map(|_| pad.goes_on(State::default(), &wheel).controls).last().unwrap();
        assert!(!back.stick && back.go == Vec2::ZERO);
        assert!(pad.goes_on(held(&[Button::Rb]), &wheel).controls.space);
        assert!(pad.goes_on(held(&[Button::A]), &wheel).controls.space);
        assert!(pad.goes_on(held(&[Button::Y]), &wheel).controls.enter);
        assert!(pad.goes_on(held(&[Button::Ls]), &wheel).horn);
        assert!(!pad.goes_on(held(&[]), &wheel).horn);
        // A helicopter flies where the same stick leans.
        let air = Moment { flies: true, ..wheel };
        let flies = pad.goes_on(State { left: vec2(0.0, 1.0), ..held(&[Button::Lt]) }, &air).controls;
        assert!(flies.go == Vec2::Y && flies.brake > 0.9 && !flies.run);
        assert!(pad.goes_on(held(&[Button::B]), &air).controls.run && !pad.goes_on(held(&[Button::B]), &wheel).controls.run);
        // With the phone in his hand that button is for the phone.
        let phone = Moment { phone: true, ..wheel };
        pad.goes_on(State::default(), &phone);
        let chooses = pad.goes_on(held(&[Button::A]), &phone);
        assert!(!chooses.controls.space && chooses.presses == [Press::Choose]);
    }

    #[test]
    fn down_and_menu_film_him_and_down_alone_ends_that() {
        let mut pad = Pad::new();
        let wheel = Moment { drives: true, films: true, ..Moment::default() };
        assert!(!pad.goes_on(held(&[Button::Down]), &wheel).counts, "it is not clear yet what he wants");
        let both = pad.goes_on(held(&[Button::Down, Button::Menu]), &wheel);
        assert!(both.films == Some(true) && !both.map && !both.counts);
        // He still holds it from before, and that ends nothing. Nor does he want to see his money as he lets go of it.
        let filmed = Moment { filmed: true, ..wheel };
        for _ in 0..90 {
            let asks = pad.goes_on(held(&[Button::Down]), &filmed);
            assert!(asks.films.is_none() && !asks.counts);
        }
        assert!(!pad.goes_on(State::default(), &filmed).counts);
        let frames = (0..90).take_while(|_| pad.goes_on(held(&[Button::Down]), &filmed).films.is_none()).count();
        assert!((18..40).contains(&frames), "it took {frames} frames");
        assert!((0..90).all(|_| pad.goes_on(held(&[Button::Down]), &wheel).films.is_none()), "once is enough");
        // The other button alone is still the map.
        pad.goes_on(State::default(), &filmed);
        let map = pad.goes_on(held(&[Button::Menu]), &filmed);
        assert!(map.map && map.films.is_none());
    }

    #[test]
    fn a_tap_down_shows_what_he_has_in_a_vehicle_too() {
        let (wheel, foot) = (Moment { drives: true, films: true, ..Moment::default() }, Moment::default());
        for now in [wheel, Moment { filmed: true, ..wheel }] {
            let mut pad = Pad::new();
            assert!(!pad.goes_on(held(&[Button::Down]), &now).counts);
            let asks = pad.goes_on(State::default(), &now);
            assert!(asks.counts && asks.films.is_none());
            assert!(!pad.goes_on(State::default(), &now).counts, "it counts once");
        }
        let mut pad = Pad::new();
        assert!(pad.goes_on(held(&[Button::Down]), &foot).counts, "on his feet it does nothing else");
        let both = pad.goes_on(held(&[Button::Down, Button::Menu]), &foot);
        assert!(both.map && both.films.is_none());
    }

    #[test]
    fn the_car_drives_itself_once_he_holds_b() {
        let mut pad = Pad::new();
        let wheel = Moment { drives: true, films: true, ..Moment::default() };
        let filmed = Moment { filmed: true, ..wheel };
        let mut holds = |now: &Moment| {
            pad.goes_on(State::default(), now);
            let asks: Vec<(bool, bool)> = (0..90).map(|_| (pad.goes_on(held(&[Button::B]), now).lets_go, pad.holds().is_some())).collect();
            (asks.iter().filter(|it| it.0).count(), asks.iter().position(|it| it.0), asks.iter().any(|it| it.1))
        };
        let (times, first, tells) = holds(&filmed);
        assert!(times == 1 && tells && first.is_some_and(|it| (25..50).contains(&it)), "{times} times, after {first:?} frames");
        assert_eq!(holds(&wheel), (0, None, false), "only while he is filmed");
        assert_eq!(holds(&Moment { itself: true, ..wheel }).0, 1, "that is how he gets the wheel back");
        assert_eq!(holds(&Moment { flies: true, ..filmed }), (0, None, false), "a helicopter goes down with it");
        assert_eq!(holds(&Moment { phone: true, ..filmed }), (0, None, false), "it is for the phone");
        pad.goes_on(State::default(), &filmed);
        assert!(!pad.goes_on(held(&[Button::B]), &filmed).lets_go && !pad.goes_on(State::default(), &filmed).lets_go, "that was a tap");
    }

    #[test]
    fn the_pad_is_for_the_phone_while_that_is_out() {
        let mut pad = Pad::new();
        assert!(pad.goes_on(held(&[Button::Up]), &Moment::default()).takes);
        let phone = Moment { phone: true, ..Moment::default() };
        pad.goes_on(State::default(), &phone);
        let up = pad.goes_on(held(&[Button::Up]), &phone);
        assert!(up.presses == [Press::Up] && !up.takes);
        let down = pad.goes_on(held(&[Button::Down]), &phone);
        assert!(down.presses.is_empty() && down.pulls && !down.counts, "how long it is held decides");
        assert_eq!(pad.goes_on(held(&[Button::B]), &phone).presses, [Press::Back]);
        // Nobody gets hit by somebody who looks at his phone.
        assert!(!pad.goes_on(held(&[Button::Rt]), &phone).controls.social.punch);
    }

    #[test]
    fn the_sides_of_the_pad_answer_first() {
        let mut pad = Pad::new();
        let sides = [Button::Left, Button::Right].map(|it| held(&[it]));
        let mut both = |now: Moment| sides.map(|it| {
            pad.goes_on(State::default(), &now);
            pad.goes_on(it, &now)
        });
        let asked = both(Moment { asked: true, ..Moment::default() });
        assert_eq!(asked.map(|it| (it.answers, it.controls.fish, it.slings)), [(Some(false), false, false), (Some(true), false, false)]);
        let hails = both(Moment { hails: true, ..Moment::default() });
        assert_eq!(hails.map(|it| it.hails), [Some(true), Some(false)], "a scooter on the left and a car on the right");
        let else_ = both(Moment::default());
        assert_eq!(else_.map(|it| (it.controls.fish, it.slings)), [(false, true), (true, false)]);
    }

    #[test]
    fn nobody_leaves_play_with_a_tap() {
        let mut pad = Pad::new();
        let (foot, chart) = (Moment::default(), Moment { chart: true, ..Moment::default() });
        for button in [Button::Menu, Button::View, Button::B] {
            for now in [&foot, &chart] {
                assert!(!pad.goes_on(held(&[button]), now).leaves);
                pad.goes_on(State::default(), now);
            }
        }
        // Held for as long as one likes it only shows the sheet.
        (0..200).for_each(|_| assert!(!pad.goes_on(held(&[Button::View]), &foot).leaves));
        pad.goes_on(State::default(), &foot);
        pad.goes_on(State::default(), &chart);
        let frames = (0..200).take_while(|_| !pad.goes_on(held(&[Button::View]), &chart).leaves).count();
        assert!((80..100).contains(&frames), "it took {frames} frames");
    }

    #[test]
    fn the_large_map_has_its_own_buttons() {
        let mut pad = Pad::new();
        assert!(pad.goes_on(held(&[Button::Menu]), &Moment::default()).map);
        let chart = Moment { chart: true, ..Moment::default() };
        assert!(!pad.goes_on(held(&[Button::Menu]), &chart).map, "it is still held");
        pad.goes_on(State::default(), &chart);
        let moves = pad.goes_on(State { left: vec2(0.0, 1.0), ..held(&[Button::A, Button::Rt]) }, &chart);
        assert_eq!((moves.chart.pans, moves.chart.zooms, moves.chart.goes), (vec2(0.0, -1.0), 1.0, true));
        assert!(!moves.controls.run && moves.controls.go == Vec2::ZERO && !moves.controls.social.punch);
        assert!(pad.goes_on(held(&[Button::B]), &chart).map);
        // On the one of RydeGo the left stick moves his mark.
        let marks = Moment { chart: true, marks: true, phone: true, ..Moment::default() };
        pad.goes_on(State::default(), &marks);
        let moves = pad.goes_on(State { left: vec2(1.0, 0.0), ..held(&[Button::A]) }, &marks);
        assert_eq!((moves.steers, moves.chart.pans, moves.presses.as_slice()), (Vec2::X, Vec2::ZERO, &[Press::Choose][..]));
        assert!(!moves.chart.goes);
    }

    #[test]
    fn a_list_goes_on_while_the_stick_stays_tilted() {
        let mut pad = Pad::new();
        let shop = Moment { dresses: true, ..Moment::default() };
        // He comes with the stick still tilted, which is no step yet.
        let down = State { left: vec2(0.1, -1.0), ..State::default() };
        pad.goes_on(down, &Moment::default());
        assert!(pad.goes_on(down, &shop).presses.is_empty());
        pad.goes_on(State::default(), &shop);
        let steps: Vec<Press> = (0..60).flat_map(|_| pad.goes_on(down, &shop).presses).collect();
        assert!(steps.iter().all(|it| *it == Press::Down) && (4..=6).contains(&steps.len()), "{} steps", steps.len());
        // Each tap of the pad is one.
        for _ in 0..3 {
            assert_eq!(pad.goes_on(held(&[Button::Down]), &shop).presses, [Press::Down]);
            assert!(pad.goes_on(State::default(), &shop).presses.is_empty());
        }
        assert_eq!(pad.goes_on(held(&[Button::A]), &shop).presses, [Press::Choose]);
    }

    #[test]
    fn a_little_tilt_turns_the_view_much_more_slowly() {
        let turns = |far: f32| {
            let mut pad = Pad::new();
            let state = State { right: vec2(far, 0.0), ..State::default() };
            (0..60).map(|_| pad.goes_on(state, &Moment::default()).controls.look.x).sum::<f32>()
        };
        assert!((2.5..3.0).contains(&turns(1.0)), "{} radians in a second", turns(1.0));
        assert!(turns(0.4) < 0.15 * turns(1.0) && turns(0.4) > 0.0);
    }
}
