//! Lets a controller shake, by Apple's Core Haptics. Each grip has an engine of its own, on which one shake goes on
//! without an end, and only how strong that is changes. An engine may take a while to start, so all of this happens
//! beside the game, on a thread of its own, which also stops them if the game has not said anything for a moment.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

use block2::{Block, RcBlock};
use objc2::rc::{Allocated, Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::msg_send;
use objc2_foundation::{NSArray, NSError, NSString};

#[link(name = "GameController", kind = "framework")]
unsafe extern "C" {
    static GCHapticsLocalityLeftHandle: &'static NSString;
    static GCHapticsLocalityRightHandle: &'static NSString;
    static GCHapticDurationInfinite: f32;
}

#[link(name = "CoreHaptics", kind = "framework")]
unsafe extern "C" {
    static CHHapticEventTypeHapticContinuous: &'static NSString;
    static CHHapticEventParameterIDHapticIntensity: &'static NSString;
    static CHHapticEventParameterIDHapticSharpness: &'static NSString;
    static CHHapticDynamicParameterIDHapticIntensityControl: &'static NSString;
}

/// If the game says nothing for so long it hangs, or is not in front any more.
const SILENT: Duration = Duration::from_millis(250);
/// How sharp the shake of each grip is: the left one is dull and heavy, and the right one fine.
const SHARP: [f32; 2] = [0.1, 0.65];
/// Weaker than this nobody feels it.
const FAINT: f32 = 0.02;

type Object = Retained<AnyObject>;

/// A controller on its way to the other thread.
struct Sent(Object);

// SAFETY: the other thread only asks it for its haptics, which macOS lets any thread do.
unsafe impl Send for Sent {}

enum Order {
    /// It is this controller from now on that shakes, or none.
    Holds(Option<Sent>),
    /// How strongly each grip shakes.
    Shakes([f32; 2]),
}

pub struct Rumble {
    orders: Sender<Order>,
    /// Which controller it is, and how strongly it shakes.
    held: *const AnyObject,
    strong: [f32; 2],
}

impl Rumble {
    pub fn new() -> Self {
        let (orders, hears) = channel();
        // Without that thread nothing shakes, and all else goes on.
        _ = thread::Builder::new().name("rumble".into()).spawn(move || follow(&hears));
        Self { orders, held: std::ptr::null(), strong: [0.0; 2] }
    }

    /// Once a frame: that is the controller, if there is one, and how strongly each of its grips shakes, from 0 to 1.
    pub fn shakes(&mut self, controller: Option<&Object>, strong: [f32; 2]) {
        let held = controller.map_or(std::ptr::null(), Retained::as_ptr);
        if held != self.held {
            self.held = held;
            _ = self.orders.send(Order::Holds(controller.cloned().map(Sent)));
        }
        let strong = strong.map(|it| if it < FAINT { 0.0 } else { it.min(1.0) });
        // As long as it shakes it hears that again and again.
        if strong != self.strong || strong != [0.0; 2] {
            self.strong = strong;
            _ = self.orders.send(Order::Shakes(strong));
        }
    }
}

/// What the other thread does, until the game lets go of it.
fn follow(orders: &Receiver<Order>) {
    let mut held: Option<Sent> = None;
    let mut grips: Option<[Option<Grip>; 2]> = None;
    let mut shakes = false;
    loop {
        let order = if shakes { orders.recv_timeout(SILENT) } else { orders.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        let mut strong = match order {
            Ok(Order::Shakes(strong)) => Some(strong),
            Ok(Order::Holds(it)) => {
                (held, grips) = (it, None);
                None
            }
            Err(RecvTimeoutError::Timeout) => Some([0.0; 2]),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        // Only the last word counts if it took longer than a frame to get here.
        for order in orders.try_iter() {
            match order {
                Order::Shakes(it) => strong = Some(it),
                Order::Holds(it) => (held, grips, strong) = (it, None, None),
            }
        }
        let (Some(strong), Some(controller)) = (strong, &held) else { continue };
        shakes = strong != [0.0; 2];
        autoreleasepool(|_| {
            // The engines are only there once something has shaken, and anew after macOS has stopped them.
            if shakes && grips.as_ref().is_none_or(|it| it.iter().flatten().any(Grip::is_over)) {
                grips = Some([0, 1].map(|side| Grip::of(&controller.0, side)));
            }
            for (grip, strong) in grips.iter_mut().flatten().zip(strong) {
                if let Some(grip) = grip {
                    grip.shakes(strong);
                }
            }
        });
    }
}

/// One half of a controller.
struct Grip {
    engine: Object,
    player: Object,
    /// macOS has stopped its engine.
    over: Arc<AtomicBool>,
    strong: f32,
}

impl Grip {
    /// Nothing if it cannot shake there.
    fn of(controller: &AnyObject, side: usize) -> Option<Self> {
        // SAFETY: the types are those of the frameworks' headers, and what may be missing there is an option.
        unsafe {
            let haptics: Option<Object> = msg_send![controller, haptics];
            let place = [GCHapticsLocalityLeftHandle, GCHapticsLocalityRightHandle][side];
            let engine: Option<Object> = msg_send![&*haptics?, createEngineWithLocality: place];
            let engine = engine?;
            let over = Arc::new(AtomicBool::new(false));
            let (stops, resets) = (over.clone(), over.clone());
            let stopped: RcBlock<dyn Fn(isize)> = RcBlock::new(move |_| stops.store(true, Ordering::Relaxed));
            let reset: RcBlock<dyn Fn()> = RcBlock::new(move || resets.store(true, Ordering::Relaxed));
            let () = msg_send![&*engine, setStoppedHandler: &*stopped];
            let () = msg_send![&*engine, setResetHandler: &*reset];
            let started: Result<(), Retained<NSError>> = msg_send![&*engine, startAndReturnError: _];
            started.ok()?;
            let player: Result<Object, Retained<NSError>> = msg_send![&*engine, createPlayerWithPattern: &*endless(SHARP[side])?, error: _];
            Some(Self { engine, player: player.ok()?, over, strong: 0.0 })
        }
    }

    fn is_over(&self) -> bool {
        self.over.load(Ordering::Relaxed)
    }

    fn shakes(&mut self, strong: f32) {
        if strong == self.strong || self.is_over() {
            return;
        }
        let before = std::mem::replace(&mut self.strong, strong);
        // SAFETY: the types are those of the framework's headers. At time 0 means at once.
        let done: Result<(), Retained<NSError>> = unsafe {
            if strong == 0.0 {
                msg_send![&*self.player, stopAtTime: 0.0_f64, error: _]
            } else {
                let sent = louder(strong).map_or(Ok(()), |it| msg_send![&*self.player, sendParameters: &*it, atTime: 0.0_f64, error: _]);
                if before == 0.0 { sent.and_then(|()| msg_send![&*self.player, startAtTime: 0.0_f64, error: _]) } else { sent }
            }
        };
        if done.is_err() {
            self.over.store(true, Ordering::Relaxed);
        }
    }
}

impl Drop for Grip {
    fn drop(&mut self) {
        let nothing: Option<&Block<dyn Fn(*mut NSError)>> = None;
        // SAFETY: the types are those of the framework's headers, and the block may be missing.
        unsafe { msg_send![&*self.engine, stopWithCompletionHandler: nothing] }
    }
}

/// A shake without an end, as strong as it can be: how strong it is comes with [`louder`].
fn endless(sharp: f32) -> Option<Object> {
    // SAFETY: the types are those of the frameworks' headers.
    unsafe {
        let facts = [(CHHapticEventParameterIDHapticIntensity, 1.0_f32), (CHHapticEventParameterIDHapticSharpness, sharp)];
        let facts: Vec<Object> = facts
            .into_iter()
            .map(|(id, value)| Some(msg_send![made(c"CHHapticEventParameter")?, initWithParameterID: id, value: value]))
            .collect::<Option<_>>()?;
        let facts = NSArray::from_retained_slice(&facts);
        let event: Object = msg_send![
            made(c"CHHapticEvent")?,
            initWithEventType: CHHapticEventTypeHapticContinuous,
            parameters: &*facts,
            relativeTime: 0.0_f64,
            duration: f64::from(GCHapticDurationInfinite),
        ];
        let (events, none) = (NSArray::from_retained_slice(&[event]), NSArray::<AnyObject>::new());
        let pattern: Result<Object, Retained<NSError>> =
            msg_send![made(c"CHHapticPattern")?, initWithEvents: &*events, parameters: &*none, error: _];
        pattern.ok()
    }
}

/// What tells it how strongly it shakes from now on.
fn louder(strong: f32) -> Option<Retained<NSArray<AnyObject>>> {
    // SAFETY: the types are those of the framework's headers.
    let fact: Object = unsafe {
        msg_send![
            made(c"CHHapticDynamicParameter")?,
            initWithParameterID: CHHapticDynamicParameterIDHapticIntensityControl,
            value: strong,
            relativeTime: 0.0_f64,
        ]
    };
    Some(NSArray::from_retained_slice(&[fact]))
}

/// A new object of a class of the framework, which has yet to be told what it is.
fn made(class: &std::ffi::CStr) -> Option<Allocated<AnyObject>> {
    // SAFETY: every class can do that.
    AnyClass::get(class).map(|it| unsafe { msg_send![it, alloc] })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_shake_is_one_that_the_system_knows() {
        assert!(endless(0.4).is_some());
        assert_eq!(louder(0.7).map(|it| it.len()), Some(1));
    }

    #[test]
    fn a_controller_that_cannot_shake_is_left_alone() {
        let class = AnyClass::get(c"GCController").expect("every Mac has the framework");
        // SAFETY: a method of the class that makes one that nobody holds.
        let controller: Object = unsafe { msg_send![class, controllerWithExtendedGamepad] };
        assert!(Grip::of(&controller, 0).is_none());
        let mut rumble = Rumble::new();
        for strong in [0.5, 0.7, 0.0] {
            rumble.shakes(Some(&controller), [strong, 0.2]);
        }
        rumble.shakes(None, [0.0; 2]);
    }
}
