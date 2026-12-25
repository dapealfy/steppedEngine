//! Which sounds the words of a line are made of, and when each of them is heard, so that lips can
//! form them. Nobody has written down when that is. But how loud a recording is one knows many times
//! a second, and vowels are loud, an "s" is not, and at a comma it may be quiet: the sounds are laid
//! along it so that all of that fits as well as it can. Where macOS hears the words of the prologue
//! they are 0.08 s away from that on average.

use glam::{Vec2, vec2};

/// Some letters, how round the lips are for them, or how far drawn apart below 0, and how close
/// together they come, up to 1 where they meet. Then how loud that is beside the loudest, and how
/// many seconds it takes, both on average in the recordings of the prologue.
type Sound = (&'static str, f32, f32, f32, f32);

/// Two letters that make one sound come first.
const SOUNDS: [Sound; 43] = [
    ("sh", 0.35, 0.55, 0.25, 0.100),
    ("ch", 0.35, 0.55, 0.20, 0.090),
    ("th", 0.00, 0.60, 0.43, 0.050),
    ("ph", -0.10, 0.85, 0.20, 0.080),
    ("wh", 0.80, 0.70, 0.68, 0.066),
    ("qu", 0.80, 0.70, 0.30, 0.090),
    ("ck", 0.00, 0.45, 0.14, 0.080),
    ("ng", 0.00, 0.50, 0.55, 0.100),
    ("ee", -0.70, 0.45, 0.82, 0.148),
    ("ea", -0.65, 0.40, 0.83, 0.153),
    ("oo", 0.80, 0.60, 0.86, 0.144),
    ("ou", 0.50, 0.30, 0.79, 0.130),
    ("ow", 0.50, 0.30, 0.75, 0.153),
    ("oa", 0.55, 0.30, 0.90, 0.140),
    ("ai", -0.40, 0.20, 0.90, 0.149),
    ("ay", -0.40, 0.20, 0.80, 0.176),
    ("ey", -0.50, 0.35, 0.80, 0.120),
    ("a", -0.10, 0.00, 0.81, 0.146),
    ("e", -0.35, 0.30, 0.83, 0.100),
    ("i", -0.45, 0.35, 0.82, 0.123),
    ("o", 0.50, 0.20, 0.85, 0.147),
    ("u", 0.35, 0.35, 0.84, 0.131),
    ("y", -0.50, 0.40, 0.75, 0.100),
    ("m", 0.00, 1.00, 0.74, 0.070),
    ("b", 0.00, 1.00, 0.40, 0.060),
    ("p", 0.00, 1.00, 0.19, 0.090),
    ("f", -0.10, 0.85, 0.14, 0.085),
    ("v", -0.10, 0.85, 0.55, 0.058),
    ("w", 0.80, 0.70, 0.76, 0.088),
    ("r", 0.30, 0.45, 0.71, 0.058),
    ("l", 0.00, 0.35, 0.74, 0.072),
    ("n", 0.00, 0.50, 0.70, 0.075),
    ("d", 0.00, 0.50, 0.50, 0.047),
    ("t", 0.00, 0.55, 0.20, 0.052),
    ("s", -0.20, 0.65, 0.18, 0.083),
    ("z", -0.20, 0.65, 0.30, 0.080),
    ("c", 0.00, 0.45, 0.29, 0.078),
    ("k", 0.00, 0.45, 0.29, 0.065),
    ("g", 0.00, 0.45, 0.60, 0.051),
    ("h", 0.00, 0.30, 0.60, 0.055),
    ("j", 0.35, 0.55, 0.34, 0.092),
    ("x", 0.00, 0.55, 0.20, 0.100),
    ("q", 0.60, 0.60, 0.20, 0.070),
];
/// Any other letter.
const OTHER: Sound = ("", 0.0, 0.4, 0.5, 0.070);
/// At a comma or a full stop, for as long as it is quiet.
const PAUSE: Sound = (" ", 0.0, 0.3, 0.0, 0.0);
/// Between two other words, where hardly anybody pauses.
const NEXT: Sound = ("_", 0.0, 0.3, 0.0, 0.0);
const VOWELS: [char; 6] = ['a', 'e', 'i', 'o', 'u', 'y'];
/// Lips are there so many seconds before one hears it.
const AHEAD: f32 = 0.045;

/// How lips move for a line that somebody says.
#[derive(Clone, Debug, Default)]
pub struct Speech {
    /// When each sound is over, in seconds since the line began, and how the lips are for it.
    sounds: Vec<(f32, Vec2)>,
}

impl Speech {
    /// These words, said so loud, `rate` times a second.
    pub fn of(words: &str, loud: &[u8], rate: f32) -> Self {
        let most = f32::from(loud.iter().copied().max().unwrap_or(0).max(1));
        let loud: Vec<f32> = loud.iter().map(|it| (f32::from(*it) / most).powf(0.4)).collect();
        let (sounds, mut steps) = (sounds(words), 0);
        if loud.is_empty() || sounds.len() < 2 {
            return Self::default();
        }
        let lasts = lengths(&sounds, &loud, rate);
        let ends = lasts.into_iter().map(|it| {
            steps += it;
            steps as f32 / rate
        });
        Self { sounds: ends.zip(&sounds).map(|(end, it)| (end, vec2(it.1, it.2))).collect() }
    }

    /// How the lips are when the line has been said for so many seconds: how round, or below 0 how far
    /// drawn apart, and how close together, up to 1. Nothing if nobody knows, or if it is over.
    pub fn at(&self, since: f32) -> Option<Vec2> {
        let now = self.sounds.partition_point(|it| it.0 <= since + AHEAD);
        self.sounds.get(now).map(|it| it.1)
    }
}

/// The sounds of these words, with a pause before the first and after the last, or what else is
/// between two of them.
fn sounds(words: &str) -> Vec<&'static Sound> {
    let mut all = vec![&PAUSE];
    for word in words.split_inclusive(|it: char| !it.is_alphabetic() && it != '\'') {
        let pauses = word.ends_with(|it: char| !it.is_alphabetic() && !it.is_whitespace() && !"'-".contains(it));
        let word: String = word.chars().filter(|it| it.is_alphabetic()).flat_map(char::to_lowercase).collect();
        if word.is_empty() && !pauses {
            continue;
        }
        if word.is_empty() {
            all.pop();
        }
        // One doesn't hear the last letter of "give", but that of "me".
        let silent = word.strip_suffix('e').filter(|it| it.contains(VOWELS) && !it.ends_with(VOWELS));
        let (mut rest, mut before) = (silent.unwrap_or(&word), None);
        while let Some(first) = rest.chars().next() {
            let sound = SOUNDS.iter().find(|it| rest.starts_with(it.0)).unwrap_or(&OTHER);
            // Two of the same are heard once.
            if sound.0.len() > 1 || before != Some(first) {
                all.push(sound);
            }
            before = Some(first);
            rest = &rest[sound.0.len().max(first.len_utf8())..];
        }
        all.push(if pauses { &PAUSE } else { &NEXT });
    }
    all.pop();
    all.push(&PAUSE);
    all
}

/// How many steps each sound takes, so that together they fit best to how loud it is, and none is
/// much shorter or longer than it usually is.
fn lengths(sounds: &[&Sound], loud: &[f32], rate: f32) -> Vec<usize> {
    let steps = loud.len();
    let usual: f32 = sounds.iter().map(|it| it.4).sum();
    let heard = loud.iter().filter(|it| **it > 0.18).count() as f32;
    let pace = (heard / usual.max(0.05)).max(0.3 * rate);
    // How badly the sounds so far fit at best if they are over after so many steps.
    let mut best = vec![f32::INFINITY; steps + 1];
    best[0] = 0.0;
    let mut taken = Vec::new();
    for sound in sounds {
        let (next, typical) = (sound.0 == NEXT.0, sound.4 * pace);
        let pause = next || sound.0 == PAUSE.0;
        let weight = if pause { 4.0 } else { 1.0 };
        let mut odd = vec![0.0];
        odd.extend(loud.iter().scan(0.0, |sum, it| {
            *sum += weight * (it - sound.3).powi(2);
            Some(*sum)
        }));
        let least = usize::from(!pause && typical >= 1.6);
        let most = if pause { steps } else { (3.0 * typical) as usize + 2 };
        let unusual = |it: usize| match it {
            1.. if next => 5.0,
            _ if pause => 0.0,
            _ => 0.25 * (it as f32 - typical).powi(2) / typical.max(0.5),
        };
        let ends = |end: usize| {
            let all = (least..=most.min(end)).map(|it| (best[end - it] + odd[end] - odd[end - it] + unusual(it), it));
            all.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((f32::INFINITY, 0))
        };
        let (costs, took): (Vec<f32>, Vec<usize>) = (0..=steps).map(ends).unzip();
        best = costs;
        taken.push(took);
    }
    let mut end = steps;
    let mut lengths: Vec<usize> = taken.iter().rev().map(|took| {
        let it = took[end];
        end -= it;
        it
    }).collect();
    lengths.reverse();
    lengths
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Loud for some steps, quiet for the next, and so on.
    fn loudness(steps: &[usize]) -> Vec<u8> {
        steps.iter().enumerate().flat_map(|(index, it)| vec![if index % 2 == 0 { 230 } else { 0 }; *it]).collect()
    }

    #[test]
    fn words_become_sounds() {
        let heard = |words: &str| sounds(words).iter().map(|it| it.0).collect::<String>();
        assert_eq!(heard("Then give it back."), " then_giv_it_back ");
        assert_eq!(heard("Boss? ... I'll pay me, Ratna"), " bos il_pay_me ratna ");
        assert_eq!(sounds("sheep")[1..4].iter().map(|it| it.0).collect::<Vec<_>>(), ["sh", "ee", "p"]);
        assert_eq!(sounds(" ... ").len(), 1);
        assert_eq!(sounds("Å")[1], &OTHER);
    }

    #[test]
    fn words_lie_where_it_is_loud() {
        // Two words, with half a second of silence between them.
        let loud = loudness(&[0, 4, 9, 15, 9, 6]);
        let speech = Speech::of("Mama, mama.", &loud, 30.0);
        let step = |it: usize| speech.at(it as f32 / 30.0 - AHEAD + 1e-3).expect("it is not over");
        for begins in [4, 28] {
            let word: Vec<Vec2> = (begins..begins + 9).map(step).collect();
            assert!(word[0].y == 1.0, "the lips meet as soon as one hears it: {word:?}");
            assert!((2..=5).contains(&word.iter().filter(|it| it.y == 1.0).count()), "twice, and not for long: {word:?}");
            assert!(word.iter().filter(|it| it.y == 0.0).count() >= 4, "and they open in between: {word:?}");
        }
        assert!((14..27).all(|it| step(it) == vec2(PAUSE.1, PAUSE.2)), "between the words he says nothing");
        assert_eq!(speech.at(3.0), None);
    }

    #[test]
    fn whatever_is_said_fits_into_its_recording() {
        for words in ["I", "One month you say tomorrow, tomorrow.", "Bu.", "Strengths"] {
            for steps in [1, 7, 40, 120] {
                let (all, loud) = (sounds(words), vec![0.8; steps]);
                assert_eq!(lengths(&all, &loud, 30.0).iter().sum::<usize>(), steps, "{words}: {steps}");
            }
        }
        assert_eq!(Speech::of("Nobody has recorded it", &[], 30.0).at(0.1), None);
        assert_eq!(Speech::of("", &[200; 9], 30.0).at(0.1), None);
    }
}
