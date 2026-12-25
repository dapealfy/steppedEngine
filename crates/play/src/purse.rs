//! His money. On Nirwana one pays in rusos, and nobody has smaller coins than a thousand of them.
//! So everything is written in thousands, with the sign that the island has for that: a K with two
//! lines through it that one only sees at its sides. The fonts in crates/app/fonts have it.

/// The smallest coin.
pub const COIN: i64 = 1_000;
/// The sign for a thousand rusos.
pub const SIGN: char = '\u{20ad}';

/// Seconds that one sees what he has paid or earned last.
const SHOWN: f32 = 5.0;
/// He never has more changes in his head than that.
const REMEMBERS: usize = 12;

/// Something he has paid, below nothing, or earned.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub what: String,
    pub rusos: i64,
    /// Seconds since then.
    pub since: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Purse {
    rusos: i64,
    /// The last ones, the newest first.
    changes: Vec<Change>,
}

impl Purse {
    pub fn with(rusos: i64) -> Self {
        Self { rusos: whole(rusos).max(0), changes: Vec::new() }
    }

    pub fn rusos(&self) -> i64 {
        self.rusos
    }

    pub fn has(&self, rusos: i64) -> bool {
        self.rusos >= rusos
    }

    /// Pays for something. Returns whether he could: nobody gives him credit here.
    pub fn pay(&mut self, what: &str, rusos: i64) -> bool {
        if rusos < 0 || !self.has(rusos) {
            return false;
        }
        self.change(what, -rusos);
        true
    }

    pub fn earn(&mut self, what: &str, rusos: i64) {
        self.change(what, rusos.max(0));
    }

    fn change(&mut self, what: &str, rusos: i64) {
        let rusos = whole(rusos);
        if rusos == 0 {
            return;
        }
        self.rusos += rusos;
        self.changes.insert(0, Change { what: what.into(), rusos, since: 0.0 });
        self.changes.truncate(REMEMBERS);
    }

    pub fn go_on(&mut self, seconds: f32) {
        self.changes.iter_mut().for_each(|it| it.since += seconds);
    }

    /// The last ones, the newest first.
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }

    /// Those that have only just happened.
    pub fn news(&self) -> impl Iterator<Item = &Change> {
        self.changes.iter().filter(|it| it.since < SHOWN)
    }
}

/// Without what is less than the smallest coin.
fn whole(rusos: i64) -> i64 {
    rusos / COIN * COIN
}

/// Something that costs about so much, in coins that there are.
pub fn coins(rusos: f32) -> i64 {
    COIN * (rusos / COIN as f32).round() as i64
}

/// As it is written on the island: `200K`, `1,175K` and `-54K`, with its own sign for the K.
pub fn written(rusos: i64) -> String {
    let digits = (rusos.unsigned_abs() / COIN.unsigned_abs()).to_string();
    let mut text = String::from(if rusos <= -COIN { "-" } else { "" });
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text.push(SIGN);
    text
}

/// The same words with that sign wherever somebody has typed an amount with a plain K, such as 80K.
pub fn signed(words: &str) -> String {
    let all: Vec<char> = words.chars().collect();
    let is_amount = |at: usize| {
        let digit = at > 0 && all[at - 1].is_ascii_digit();
        all[at] == 'K' && digit && !all.get(at + 1).is_some_and(|it| it.is_alphanumeric())
    };
    (0..all.len()).map(|at| if is_amount(at) { SIGN } else { all[at] }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_pays_with_what_he_does_not_have() {
        let mut purse = Purse::with(50_000);
        assert!(!purse.pay("RydeGo by car", 54_000) && purse.rusos() == 50_000 && purse.changes().is_empty());
        assert!(purse.pay("RydeGo by bike", 18_000) && purse.rusos() == 32_000);
        purse.earn("Nasi goreng for Jalan Melati", 24_000);
        assert_eq!(purse.rusos(), 56_000);
        assert_eq!(purse.changes().iter().map(|it| it.rusos).collect::<Vec<_>>(), [24_000, -18_000]);
        // One only sees for a while what it was for.
        purse.go_on(SHOWN + 1.0);
        assert_eq!((purse.news().count(), purse.changes().len()), (0, 2));
        assert!(!purse.pay("a trick", -5) && purse.rusos() == 56_000);
    }

    #[test]
    fn nobody_has_half_a_thousand() {
        // He still had that from the days when there were smaller coins.
        let mut purse = Purse::with(250_500);
        assert_eq!(purse.rusos(), 250_000);
        purse.earn("Found on the road", 900);
        assert!(purse.rusos() == 250_000 && purse.changes().is_empty());
        assert_eq!([12_499.0, 12_500.0, 400.0].map(coins), [12_000, 13_000, 0]);
    }

    #[test]
    fn money_is_written_in_thousands() {
        let all = [0, 18_000, 268_500, 1_175_000, 50_000_000, -54_000].map(written);
        assert_eq!(all, ["0₭", "18₭", "268₭", "1,175₭", "50,000₭", "-54₭"]);
    }

    #[test]
    fn a_typed_amount_gets_its_sign() {
        assert_eq!(signed("The scooter is 80K, OK? Pay 5K."), "The scooter is 80₭, OK? Pay 5₭.");
        assert_eq!(signed("K, 4Kids and 10KM"), "K, 4Kids and 10KM");
    }
}
