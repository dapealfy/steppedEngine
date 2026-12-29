//! The controllers that macOS knows by itself: those for the Xbox, the PlayStation and the Switch, and whatever else says
//! that it has the same buttons. It tells where each of these is, however its maker has numbered them, which gilrs has to
//! look up in a list, and which it doesn't know for a newer one.
//!
//! No crate has bindings for this framework here, and only a few of its methods are needed, so they are called by their
//! names.

use std::cell::RefCell;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::{Block, RcBlock};
use glam::vec2;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2_foundation::{NSArray, NSString};

use super::caps::Hands;
use super::{Button, State, Tracker};

#[link(name = "GameController", kind = "framework")]
unsafe extern "C" {}

/// What macOS calls whenever something on a controller has changed: with its buttons, and with the one that it was.
type Hears = dyn Fn(NonNull<AnyObject>, NonNull<AnyObject>);

/// macOS keeps the presses of some buttons for itself, such as for a picture of the screen, unless one asks it not to.
const NOT_FOR_THE_SYSTEM: isize = 2;

pub struct Pads {
    class: &'static AnyClass,
    hears: RcBlock<Hears>,
    /// The controller that is followed.
    held: Option<Held>,
}

struct Held {
    controller: Retained<AnyObject>,
    buttons: Retained<AnyObject>,
    own: Hands,
}

impl Pads {
    /// Nothing on a system without the framework.
    pub fn new(tracker: &Rc<RefCell<Tracker>>) -> Option<Self> {
        let class = AnyClass::get(c"GCController")?;
        let tracker = tracker.clone();
        let hears = move |buttons: NonNull<AnyObject>, _: NonNull<AnyObject>| {
            // SAFETY: macOS hands over the buttons of a controller, which live for as long as this call. It calls on the
            // main thread, where the game is as well, and so never while the game looks at the tracker.
            let state = unsafe { stands(buttons.as_ref()) };
            if let Ok(mut tracker) = tracker.try_borrow_mut() {
                tracker.hears(state);
            }
        };
        Some(Self { class, hears: RcBlock::new(hears), held: None })
    }

    /// Tells the tracker how the controller stands that was used last, and returns whose it is.
    pub fn follow(&mut self, tracker: &RefCell<Tracker>) -> Option<Hands> {
        let found = self.used_last();
        let same = match (&self.held, &found) {
            (Some(held), Some(found)) => Retained::as_ptr(&held.controller) == Retained::as_ptr(found),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.lets_go();
            self.held = found.and_then(|it| self.takes(it));
        }
        let held = self.held.as_ref()?;
        // SAFETY: these are the buttons of a controller.
        tracker.borrow_mut().hears(unsafe { stands(&held.buttons) });
        Some(held.own)
    }

    /// The controller itself, for what it can do besides, such as shake.
    pub fn controller(&self) -> Option<&Retained<AnyObject>> {
        self.held.as_ref().map(|it| &it.controller)
    }

    /// The one that he has used last, or else any that has all the buttons.
    fn used_last(&self) -> Option<Retained<AnyObject>> {
        // SAFETY: both are methods of the class, without arguments, and return an object or nothing, and an array.
        let (current, all): (Option<Retained<AnyObject>>, Retained<NSArray<AnyObject>>) =
            unsafe { (msg_send![self.class, current], msg_send![self.class, controllers]) };
        let mut all: Vec<_> = all.iter().collect();
        // One that is gone may still be the one used last.
        if let Some(current) = current.and_then(|current| all.iter().position(|it| Retained::as_ptr(it) == Retained::as_ptr(&current))) {
            all.swap(0, current);
        }
        all.into_iter().find(|it| buttons_of(it).is_some())
    }

    fn takes(&self, controller: Retained<AnyObject>) -> Option<Held> {
        let buttons = buttons_of(&controller)?;
        // SAFETY: the types are those of the framework's headers. It copies the block, which stays valid for as long as
        // it is needed.
        unsafe {
            let kept: [Option<Retained<AnyObject>>; 2] = [msg_send![&*buttons, buttonMenu], msg_send![&*buttons, buttonOptions]];
            for button in kept.iter().flatten() {
                let () = msg_send![&**button, setPreferredSystemGestureState: NOT_FOR_THE_SYSTEM];
            }
            let hears: &Block<Hears> = &self.hears;
            let () = msg_send![&*buttons, setValueChangedHandler: hears];
        }
        Some(Held { own: whose(&controller), controller, buttons })
    }

    fn lets_go(&mut self) {
        if let Some(held) = self.held.take() {
            let nothing: Option<&Block<Hears>> = None;
            // SAFETY: the handler may be nothing.
            unsafe { msg_send![&*held.buttons, setValueChangedHandler: nothing] }
        }
    }
}

impl Drop for Pads {
    fn drop(&mut self) {
        self.lets_go();
    }
}

fn buttons_of(controller: &AnyObject) -> Option<Retained<AnyObject>> {
    // SAFETY: a method of every controller, which returns nothing for one that has not all of the buttons.
    unsafe { msg_send![controller, extendedGamepad] }
}

fn whose(controller: &AnyObject) -> Hands {
    // SAFETY: a method of every controller.
    let kind: Retained<NSString> = unsafe { msg_send![controller, productCategory] };
    if kind.to_string().contains("Dual") { Hands::PlayStation } else { Hands::Xbox }
}

/// How the buttons stand right now.
///
/// # Safety
///
/// They have to be those of a `GCExtendedGamepad`.
unsafe fn stands(buttons: &AnyObject) -> State {
    // SAFETY: the types are those of the framework's headers, and only what may be missing there is an option.
    unsafe {
        let is_down = |it: &AnyObject| -> bool { msg_send![it, isPressed] };
        let along = |it: &AnyObject| -> f32 { msg_send![it, value] };
        let stick = |it: Retained<AnyObject>| {
            let (x, y): (Retained<AnyObject>, Retained<AnyObject>) = (msg_send![&*it, xAxis], msg_send![&*it, yAxis]);
            vec2(along(&x), along(&y))
        };
        let pad: Retained<AnyObject> = msg_send![buttons, dpad];
        let all: [(Button, Option<Retained<AnyObject>>); 14] = [
            (Button::A, msg_send![buttons, buttonA]),
            (Button::B, msg_send![buttons, buttonB]),
            (Button::X, msg_send![buttons, buttonX]),
            (Button::Y, msg_send![buttons, buttonY]),
            (Button::Up, msg_send![&*pad, up]),
            (Button::Down, msg_send![&*pad, down]),
            (Button::Left, msg_send![&*pad, left]),
            (Button::Right, msg_send![&*pad, right]),
            (Button::Lb, msg_send![buttons, leftShoulder]),
            (Button::Rb, msg_send![buttons, rightShoulder]),
            (Button::Ls, msg_send![buttons, leftThumbstickButton]),
            (Button::Rs, msg_send![buttons, rightThumbstickButton]),
            (Button::Menu, msg_send![buttons, buttonMenu]),
            (Button::View, msg_send![buttons, buttonOptions]),
        ];
        let triggers: [Retained<AnyObject>; 2] = [msg_send![buttons, leftTrigger], msg_send![buttons, rightTrigger]];
        State {
            left: stick(msg_send![buttons, leftThumbstick]),
            right: stick(msg_send![buttons, rightThumbstick]),
            pulls: triggers.map(|it| along(&it)),
            held: all.iter().filter(|it| it.1.as_ref().is_some_and(|it| is_down(it))).map(|it| it.0).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use objc2::ClassType;
    use objc2::runtime::NSObject;

    use super::*;

    /// A controller that nobody holds, whose buttons can be set.
    fn made() -> (Retained<AnyObject>, Retained<AnyObject>) {
        let _ = NSObject::class();
        let class = AnyClass::get(c"GCController").expect("every Mac has the framework");
        // SAFETY: a method of the class that makes one with all the buttons.
        let controller: Retained<AnyObject> = unsafe { msg_send![class, controllerWithExtendedGamepad] };
        let buttons = buttons_of(&controller).expect("it was made with them");
        (controller, buttons)
    }

    #[test]
    fn it_reads_every_button_where_it_lies() {
        let (controller, buttons) = made();
        // SAFETY: the types are those of the framework's headers.
        unsafe {
            assert_eq!(stands(&buttons), State::default());
            let [stick, a, trigger, pad, options]: [Option<Retained<AnyObject>>; 5] = [
                msg_send![&*buttons, leftThumbstick],
                msg_send![&*buttons, buttonA],
                msg_send![&*buttons, leftTrigger],
                msg_send![&*buttons, dpad],
                msg_send![&*buttons, buttonOptions],
            ];
            let () = msg_send![&*stick.unwrap(), setValueForXAxis: 0.5_f32, yAxis: -0.25_f32];
            let () = msg_send![&*a.unwrap(), setValue: 1.0_f32];
            let () = msg_send![&*trigger.unwrap(), setValue: 0.75_f32];
            let () = msg_send![&*pad.unwrap(), setValueForXAxis: 1.0_f32, yAxis: 0.0_f32];
            let has_options = options.is_some();
            if let Some(options) = options {
                let () = msg_send![&*options, setValue: 1.0_f32];
            }
            let state = stands(&buttons);
            assert_eq!((state.left, state.pulls), (vec2(0.5, -0.25), [0.75, 0.0]));
            let held = [Button::A, Button::Right].into_iter().chain(has_options.then_some(Button::View));
            assert_eq!(state.held, held.collect());
        }
        assert_eq!(whose(&controller), Hands::Xbox);
    }

    #[test]
    fn it_can_be_followed_and_let_go() {
        let tracker = Rc::new(RefCell::new(Tracker::default()));
        let mut pads = Pads::new(&tracker).expect("every Mac has the framework");
        let (controller, buttons) = made();
        pads.held = pads.takes(controller);
        assert!(pads.held.is_some());
        // SAFETY: a method of every one of them, whose block may be nothing.
        let hears = || unsafe {
            let block: *const Block<Hears> = msg_send![&*buttons, valueChangedHandler];
            !block.is_null()
        };
        assert!(hears());
        pads.lets_go();
        assert!(!hears() && pads.held.is_none());
    }
}
