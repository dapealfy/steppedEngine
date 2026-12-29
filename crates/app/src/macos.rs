//! What winit leaves to the app on macOS.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use objc2::ffi::class_addMethod;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::NSApplication;
use objc2_foundation::{NSActivityOptions, NSProcessInfo, ns_string};

/// Keeps macOS from slowing the app down while its window is hidden, or from turning
/// off the screen, for as long as it is held.
pub struct Awake {
    _activity: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

pub fn stay_awake() -> Awake {
    let options = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep;
    let reason = ns_string!("An AI may be working in the app");
    Awake {
        _activity: NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, reason),
    }
}

/// For whoever plays with a controller: macOS does not count that as using the computer,
/// and would turn off the screen.
pub fn stay_lit() -> Awake {
    let options = NSActivityOptions::UserInitiated | NSActivityOptions::IdleDisplaySleepDisabled;
    let reason = ns_string!("Somebody plays with a controller");
    Awake {
        _activity: NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, reason),
    }
}

/// The program that connects MCP clients. It lies beside this one.
pub fn bridge() -> Option<PathBuf> {
    let bridge = std::env::current_exe().ok()?.with_file_name("terrain-mcp");
    bridge.is_file().then_some(bridge)
}

static UNSAVED: AtomicBool = AtomicBool::new(false);
static ASK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Whether quitting right now would lose changes.
pub fn set_unsaved(unsaved: bool) {
    UNSAVED.store(unsaved, Ordering::Relaxed);
}

/// Calls `ask` instead of quitting while there are unsaved changes, whether it
/// is the menu, the Dock or the end of the session that wants to quit. winit
/// only tells the app when it is too late.
pub fn guard_quitting(ask: impl Fn() + Send + Sync + 'static) {
    extern "C-unwind" fn should_terminate(_: &AnyObject, _: Sel, _: &AnyObject) -> usize {
        const CANCEL: usize = 0;
        const NOW: usize = 1;
        match ASK.get() {
            Some(ask) if UNSAVED.load(Ordering::Relaxed) => {
                ask();
                CANCEL
            }
            _ => NOW,
        }
    }

    let main = MainThreadMarker::new().expect("windows live on the main thread");
    let app = NSApplication::sharedApplication(main);
    let (Some(delegate), Ok(())) = (app.delegate(), ASK.set(Box::new(ask)).map_err(drop)) else {
        return;
    };
    let object: &AnyObject = delegate.as_ref();
    let class: *const AnyClass = object.class();
    // SAFETY: the function has the signature of `applicationShouldTerminate:`,
    // which takes an object and returns an unsigned integer ("Q@:@"). winit's
    // class doesn't have this method, so nothing is replaced.
    unsafe {
        let function = std::mem::transmute::<
            extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> usize,
            Imp,
        >(should_terminate);
        class_addMethod(
            class.cast_mut(),
            sel!(applicationShouldTerminate:),
            function,
            c"Q@:@".as_ptr(),
        );
    }
    // AppKit finds out what a delegate can do when it is set.
    app.setDelegate(Some(&delegate));
}
