//! What stands on the caps in the hints: a key while he plays with the keys, and otherwise the button of his controller
//! that does the same. Those on a controller for the PlayStation have signs of their own, which are no letters:
//! scripts/fonts/pad.py makes them.
//!
//! Wherever a hint is written it names the key, as in "Press [E] to fish.". If the button for that is not the one that
//! does the same elsewhere, it names both, as in "[E|A] Buy". Keys that are one button together name that once, as in
//! "[W|Left stick] [A|] [S|] [D|]".

use std::cell::Cell;

/// What he has used last, and what is in his hands then.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hands {
    #[default]
    Keys,
    Xbox,
    PlayStation,
}

thread_local! {
    static HANDS: Cell<Hands> = const { Cell::new(Hands::Keys) };
    /// The controller that is there, whether he uses it or not.
    static OWNS: Cell<Hands> = const { Cell::new(Hands::Xbox) };
}

/// From now on the hints speak of that.
pub fn hold(hands: Hands) {
    HANDS.set(hands);
    if hands != Hands::Keys {
        owns(hands);
    }
}

pub fn hands() -> Hands {
    HANDS.get()
}

pub fn owns(controller: Hands) {
    OWNS.set(controller);
}

/// What stands on a cap, and whether it is a round one, as the four buttons for the thumb are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cap<'a> {
    pub says: &'a str,
    pub round: bool,
}

/// The cap for what stands in the brackets of a hint.
pub fn cap(words: &str) -> Cap<'_> {
    let (key, button) = words.split_once('|').map_or((words, None), |(key, button)| (key, Some(button)));
    // These two are on no keyboard.
    let own = matches!(key, "Menu" | "View");
    match hands() {
        Hands::Keys if own => on(key, OWNS.get()),
        Hands::Keys => Cap { says: key, round: false },
        hands => on(button.unwrap_or_else(|| does(key)), hands),
    }
}

/// The button that does the same as a key, unless a hint says that it is another one there.
fn does(key: &str) -> &str {
    match key {
        "E" => "→",
        "F" => "Y",
        "Q" => "RB",
        "R" => "X",
        "G" => "←",
        "Space" | "Enter" | "Click" => "A",
        "Tab" => "LB",
        "Backspace" | "Esc" => "B",
        "M" => "Menu",
        "Right mouse" => "LT",
        "Left mouse" => "RT",
        "Mouse" => "Right stick",
        "Arrow keys" => "Left stick",
        other => other,
    }
}

/// A button as it looks on a controller. Its name here is the one that it has on one for the Xbox.
fn on(button: &str, hands: Hands) -> Cap<'_> {
    let sony = hands == Hands::PlayStation;
    let round = matches!(button, "A" | "B" | "X" | "Y");
    let says = match button {
        "A" if sony => "\u{e900}",
        "B" if sony => "\u{e901}",
        "X" if sony => "\u{e902}",
        "Y" if sony => "\u{e903}",
        "LB" if sony => "L1",
        "RB" if sony => "R1",
        "LT" if sony => "L2",
        "RT" if sony => "R2",
        "LS" if sony => "L3",
        "RS" if sony => "R3",
        "Pad" => "\u{e904}",
        "↑" => "\u{e905}",
        "↓" => "\u{e906}",
        "←" => "\u{e907}",
        "→" => "\u{e908}",
        "↑↓" => "\u{e909}",
        "←→" => "\u{e90a}",
        "Menu" => "\u{e90b}",
        "View" if sony => "\u{e90d}",
        "View" => "\u{e90c}",
        "Left stick" => "L\u{e90e}",
        "Right stick" => "R\u{e90e}",
        other => other,
    };
    Cap { says, round }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Lets the hints speak of that while something is looked at, and of the keys again afterwards.
    pub fn with(hands: Hands, looks: impl FnOnce()) {
        hold(hands);
        looks();
        hold(Hands::Keys);
    }

    #[test]
    fn a_hint_names_what_he_has_in_his_hands() {
        let says = |it| cap(it).says;
        assert_eq!([says("E"), says("E|A"), says("Right mouse")], ["E", "E", "Right mouse"]);
        with(Hands::Xbox, || {
            assert_eq!([says("E"), says("E|A"), says("Right mouse"), says("Tab")], ["\u{e908}", "A", "LT", "LB"]);
            assert!(cap("F").round && !cap("Tab").round);
        });
        with(Hands::PlayStation, || {
            assert_eq!([says("Space"), says("E|A"), says("Right mouse"), says("Tab")], ["\u{e900}", "\u{e900}", "L2", "L1"]);
            assert!(cap("F").round);
        });
    }

    #[test]
    fn a_button_that_no_key_stands_for_is_always_one_of_his_controller() {
        hold(Hands::PlayStation);
        hold(Hands::Keys);
        assert_eq!(cap("View").says, "\u{e90d}");
        owns(Hands::Xbox);
        assert_eq!(cap("View").says, "\u{e90c}");
    }
}
