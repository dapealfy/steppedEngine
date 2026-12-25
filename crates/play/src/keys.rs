//! Keys written down as text, for trying out how somebody moves without a keyboard.

use glam::{Vec2, vec2};

use crate::{Controls, RATE};

/// What is pressed in every step of the physics for keys and seconds such as
/// "D 1.5, Ar 2, . 1": W A S D as on the keyboard, `r` to run, `j` to jump and `f` to get
/// in or out of a car as it begins, and `.` for nothing at all.
pub fn keys(script: &str) -> Option<Vec<Controls>> {
    let mut all = Vec::new();
    for part in script.split(',') {
        let (keys, seconds) = part.trim().split_once(' ')?;
        let seconds: f32 = seconds.trim().parse().ok()?;
        if !keys.chars().all(|key| "WASDrjf.".contains(key)) {
            return None;
        }
        let held = |key: char| if keys.contains(key) { 1.0 } else { 0.0 };
        let go: Vec2 = vec2(held('D') - held('A'), held('W') - held('S'));
        let run = keys.contains('r');
        for step in 0..(seconds * RATE).round() as usize {
            let begins = |key: char| step == 0 && keys.contains(key);
            all.push(Controls { go, run, jump: begins('j'), enter: begins('f'), ..Controls::default() });
        }
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_held_as_long_as_it_says() {
        let all = keys("A 0.5, Dr 0.25, j 0.1").unwrap();
        assert_eq!(all.len(), 51);
        assert!(all[..30].iter().all(|it| it.go == vec2(-1.0, 0.0) && !it.run));
        assert!(all[30..45].iter().all(|it| it.go == vec2(1.0, 0.0) && it.run));
        assert!(all[45].jump && !all[46].jump);
        assert!(keys("X 1").is_none() && keys("A").is_none());
    }
}
