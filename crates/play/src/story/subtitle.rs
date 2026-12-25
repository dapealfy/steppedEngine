//! What the subtitle shows of a line. A long one comes in parts, each of them for as long as
//! it is said, so that nobody has to read three rows at once.

use studio_assets::story::Line;
use studio_assets::voices::MOUTH;

/// So many letters of a line at the most, or a little more if a sentence ends there.
const MOST: usize = 72;
/// A mouth that stands open less than that is shut.
const SHUT: u8 = 24;
/// A part changes in the longest silence, so many seconds before or after it is due.
const AROUND: f32 = 0.7;

/// What is shown of a line that has been said for so many seconds.
pub fn part(line: &Line, since: f32) -> &str {
    let text = line.shown.as_str();
    let ends = ends(text);
    let begun = ends.iter().take_while(|&&end| since >= silence(line, line.seconds * end as f32 / text.len() as f32)).count();
    let from = if begun > 0 { ends[begun - 1] } else { 0 };
    text[from..ends.get(begun).copied().unwrap_or(text.len())].trim()
}

/// Where all parts but the last one end, always after a sentence, as evenly as that goes.
fn ends(text: &str) -> Vec<usize> {
    let sentences: Vec<usize> = text.match_indices(". ").chain(text.match_indices("? ")).chain(text.match_indices("! ")).map(|it| it.0 + 1).collect();
    let parts = text.len().div_ceil(MOST);
    let mut ends: Vec<usize> = (1..parts).filter_map(|it| sentences.iter().copied().min_by_key(|end| end.abs_diff(text.len() * it / parts))).collect();
    ends.sort_unstable();
    ends.dedup();
    ends
}

/// When the longest silence close to a moment ends, or that moment if there is none.
fn silence(line: &Line, at: f32) -> f32 {
    let moment = |seconds: f32| ((seconds.max(0.0) * MOUTH) as usize).min(line.mouth.len());
    let (mut longest, mut ends, mut long) = (0, at, 0);
    for index in moment(at - AROUND)..moment(at + AROUND) {
        long = if line.mouth[index] < SHUT { long + 1 } else { 0 };
        if long > longest {
            (longest, ends) = (long, (index + 1) as f32 / MOUTH);
        }
    }
    ends
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, seconds: f32) -> Line {
        Line { id: "one".into(), who: "ann".into(), name: "Ann".into(), shown: text.into(), phone: false, seconds, mouth: Vec::new(), track: None }
    }

    #[test]
    fn long_lines_come_in_parts() {
        let mut it = line("Everybody's mother has gold. You know how many boys I have? Every week a new one. They cry, they go home.", 8.0);
        let (first, second) = ("Everybody's mother has gold. You know how many boys I have?", "Every week a new one. They cry, they go home.");
        assert_eq!([0.0, 4.2, 4.8, 9.0].map(|since| part(&it, since)), [first, first, second, second]);
        // They take a breath earlier than one would think.
        it.mouth = (0..(8.0 * MOUTH) as usize).map(|at| if (3.7..4.0).contains(&(at as f32 / MOUTH)) { 0 } else { 200 }).collect();
        assert_eq!([3.6, 4.1].map(|since| part(&it, since)), [first, second]);
    }

    #[test]
    fn short_lines_stay_whole() {
        assert_eq!(part(&line("Good for you. Write your name here. The full name, please.", 4.0), 3.9).len(), 58);
        // Nothing to divide it at.
        assert!(ends(&"never ending ".repeat(9)).is_empty());
    }
}
