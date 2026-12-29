//! What he has with him, on a wheel around the middle of the window: eight cards of dark glass, one for each
//! [`Place`], with a drawing of what is there, and what one of them holds in the middle. It is there for as
//! long as its key is held, and the world behind it is blurred and slow meanwhile. The mouse points to a
//! card, E and Q go through what there is on it, and he takes that once the key is let go.

mod pictures;

use std::f32::consts::{FRAC_PI_4, FRAC_PI_8, PI, TAU};

use egui::epaint::StrokeKind;
use egui::text::LayoutJob;
use egui::{Align, Color32, FontId, InputState, Key, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureId, Ui, pos2};
use glam::{Vec2, vec2};
use studio_play::Play;
use studio_play::items::{Item, Place, Thing};

use super::banner::{self, Blurred};
use super::{begins, hint};
use crate::ui::{bold, poster};
use pictures::Pictures;

/// Whoever holds the key for less than so many seconds wants something else than the wheel.
const TAP: f32 = 0.16;
/// Seconds in which it opens, and in which one card lights up and another one goes out.
const OPENS: f32 = 0.20;
const TURNS: f32 = 0.045;
/// How fast the world goes on while it is open.
const SLOW: f32 = 0.12;
/// So far the mouse has to move until it points somewhere, how far away from the middle it gets at most,
/// and how much closer to another card it has to be than to this one, in radians.
const POINTS: f32 = 26.0;
const REACH: f32 = 90.0;
const STAYS: f32 = 0.07;

/// How far the middles of the cards are from the middle of the wheel, right and down, clockwise from the top,
/// and how wide and high each of them is. The window is 900 of these units high.
const CARDS: [egui::Vec2; 8] = {
    use egui::vec2;
    [vec2(0.0, -246.0), vec2(209.0, -157.0), vec2(264.0, 0.0), vec2(209.0, 157.0), vec2(0.0, 246.0), vec2(-209.0, 157.0), vec2(-264.0, 0.0), vec2(-209.0, -157.0)]
};
const CARD: egui::Vec2 = egui::vec2(172.0, 111.0);
/// How high the strip at its lower edge is that has the number, and how wide and high the picture above that is
/// at most.
const STRIP: f32 = 31.0;
const PICTURE: egui::Vec2 = egui::vec2(116.0, 64.0);
/// The frame around the card that he points to.
const FRAME: f32 = 3.6;
/// The cards come from so much closer to the middle.
const COMES: f32 = 0.10;

const WHITE: Color32 = Color32::WHITE;
const GOLD: Color32 = Color32::from_rgb(255, 190, 84);
const LILAC: Color32 = Color32::from_rgb(196, 188, 212);
const DARK: Color32 = Color32::from_rgba_unmultiplied_const(34, 32, 43, 226);
/// What lies over the world behind it, so that its colours don't compete with the pictures, and over a card.
const VEIL: Color32 = Color32::from_rgba_unmultiplied_const(15, 15, 17, 124);
const PALE: Color32 = Color32::from_rgb(206, 206, 196);

/// What the keys and the mouse do to it in a frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moves {
    /// Its key goes down, or is held.
    pub begins: bool,
    pub held: bool,
    /// He wants nothing from it after all.
    pub leaves: bool,
    /// How often the next thing on the card is wanted, or below zero the one before.
    pub turns: i32,
    /// Where a stick points to, right and up.
    pub stick: Vec2,
}

impl Moves {
    /// What the keyboard does. Only if it `may` be there it opens and stays open.
    pub fn of(input: &InputState, may: bool) -> Self {
        let others = input.modifiers.alt || input.modifiers.ctrl || input.modifiers.command;
        Self {
            begins: may && !others && begins(input, Key::Tab),
            held: input.key_down(Key::Tab),
            leaves: !may || !input.focused || input.key_pressed(Key::Escape),
            turns: i32::from(begins(input, Key::E)) - i32::from(begins(input, Key::Q)),
            stick: Vec2::ZERO,
        }
    }

    /// Adds what a controller does to it, which opens it only if it `may` be there.
    pub fn join(&mut self, pad: &Self, may: bool) {
        self.begins |= may && pad.begins;
        self.held |= pad.held;
        self.leaves |= pad.leaves;
        self.turns += pad.turns;
        self.stick += pad.stick;
    }
}

/// What he wants once its key is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Takes(Thing),
    /// He has only tapped the key.
    Tap,
}

#[derive(Default)]
pub struct Wheel {
    /// Seconds for which its key has been held, while it is.
    held: Option<f32>,
    /// How far it is open.
    share: f32,
    /// Where the mouse has gone since then, right and up, and whether he has chosen something with it.
    points: Vec2,
    chooses: bool,
    /// The card that he points to, and which of the things on each of them is seen, clockwise from the top.
    card: usize,
    seen: [usize; 8],
    /// How bright each of them is because of that.
    lit: [f32; 8],
    pictures: Pictures,
}

impl Wheel {
    /// It is open, or about to be.
    pub fn shows(&self) -> bool {
        self.held.is_some() || self.share > 0.0
    }

    /// It goes without anything chosen.
    pub fn close(&mut self) {
        self.held = None;
    }

    /// The keys and the mouse are for it now, and not for him.
    pub fn is_open(&self) -> bool {
        self.held.is_some_and(|it| it >= TAP)
    }

    /// How fast the world goes on.
    pub fn slows(&self) -> f32 {
        1.0 + (SLOW - 1.0) * eased(self.share)
    }

    pub fn mouse_moved(&mut self, by: Vec2) {
        self.points = (self.points + vec2(by.x, -by.y)).clamp_length_max(REACH);
        self.point(self.points / POINTS);
    }

    /// Turns to the card in that direction, if it is longer than one.
    fn point(&mut self, way: Vec2) {
        if way.length() < 1.0 {
            return;
        }
        let at = way.x.atan2(way.y);
        let own = apart(at, FRAC_PI_4 * self.card as f32).abs();
        if own > FRAC_PI_8 + STAYS {
            self.card = (at / FRAC_PI_4).round().rem_euclid(8.0) as usize % 8;
        }
        self.chooses = true;
    }

    /// Goes on by a frame of so many real seconds, and tells what he wants once he lets go of the key.
    pub fn go_on(&mut self, play: &Play, moves: Moves, seconds: f32) -> Option<Choice> {
        if moves.begins {
            self.held = Some(0.0);
            // It opens where he finds what he has in his hand.
            let place = play.place_in_hand();
            self.card = Place::ALL.iter().position(|it| *it == place).unwrap_or_default();
            self.seen[self.card] = play.items(place).iter().position(|it| it.used).unwrap_or(self.seen[self.card]);
        }
        let was_open = self.is_open();
        self.held = self.held.map(|it| it + seconds).filter(|_| !moves.leaves);
        if self.is_open() && !was_open {
            (self.points, self.chooses) = (Vec2::ZERO, false);
        }
        if self.is_open() {
            self.point(moves.stick * 2.0);
            let many = play.items(Place::ALL[self.card]).len();
            if many > 0 && moves.turns != 0 {
                let seen = self.seen[self.card].min(many - 1) as i32;
                self.seen[self.card] = (seen + moves.turns).rem_euclid(many as i32) as usize;
                self.chooses = true;
            }
        }
        let opens = if self.is_open() { seconds } else { -seconds };
        self.share = (self.share + opens / OPENS).clamp(0.0, 1.0);
        let turns = 1.0 - (-seconds / TURNS).exp();
        for (card, lit) in self.lit.iter_mut().enumerate() {
            *lit += (f32::from(card == self.card) - *lit) * turns;
        }
        if moves.held || self.held.is_none() {
            return None;
        }
        let open = self.is_open();
        self.held = None;
        if !open {
            return Some(Choice::Tap);
        }
        self.sees(play).1.filter(|it| it.open && self.chooses).map(|it| Choice::Takes(it.thing))
    }

    /// Where he points to, and what he sees there, if he has something for that place.
    fn sees(&self, play: &Play) -> (Place, Option<Item>) {
        let place = Place::ALL[self.card];
        let mut items = play.items(place);
        let last = items.len().saturating_sub(1);
        (place, (!items.is_empty()).then(|| items.swap_remove(self.seen[self.card].min(last))))
    }

    /// Draws it over everything else in the window.
    pub fn draw(&mut self, ui: &Ui, play: &Play, blurred: Option<Blurred>) {
        if self.share <= 0.0 {
            return;
        }
        let (whole, unit) = (ui.max_rect(), banner::unit(ui.max_rect().height()));
        let pen = Pen { painter: ui.painter(), middle: whole.center(), unit, blurred };
        let share = eased(self.share);
        pen.world(whole, share);
        for (card, away) in CARDS.into_iter().enumerate() {
            let items = play.items(Place::ALL[card]);
            let seen = self.seen[card].min(items.len().saturating_sub(1));
            let item = items.get(seen);
            let picture = self.pictures.of(ui.ctx(), Place::ALL[card], item.map(|it| it.thing), PICTURE.x * unit * ui.ctx().pixels_per_point());
            pen.card(away, self.opens(card), self.lit[card], item, [seen + 1, items.len()], picture);
        }
        let (place, item) = self.sees(play);
        let [name, kind, about] = item.as_ref().map_or(place.without(), |it| [it.name, it.kind, it.about.as_str()]);
        pen.words(share, name, kind, about);
    }

    /// How far a card is there: the one that he points to first, and the ones across from it last.
    fn opens(&self, card: usize) -> f32 {
        let far = (card as i32 - self.card as i32).rem_euclid(8);
        eased(1.45 * self.share - 0.45 * far.min(8 - far) as f32 / 4.0)
    }
}

/// How far it is from one direction to another, the shorter way around.
fn apart(to: f32, from: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// From 0 to 1 without a jolt at either end.
fn eased(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// Draws the parts of the wheel.
struct Pen<'a> {
    painter: &'a Painter,
    middle: Pos2,
    unit: f32,
    blurred: Option<Blurred>,
}

impl Pen<'_> {
    /// What is behind something, blurred, and as dark as that colour.
    fn glass(&self, rect: Rect, dark: Color32) {
        banner::behind(self.painter, rect, dark, self.blurred);
    }

    /// The world behind the wheel goes on, but far away.
    fn world(&self, whole: Rect, share: f32) {
        if self.blurred.is_some() {
            self.glass(whole, Color32::from_gray(128).gamma_multiply(share));
            self.painter.rect_filled(whole, 0.0, VEIL.gamma_multiply(share));
        } else {
            self.painter.rect_filled(whole, 0.0, Color32::from_black_alpha((190.0 * share) as u8));
        }
    }

    /// One card, so far from the middle of the wheel: what is on it, if there is anything, and which one that is
    /// of how many. One sees so much of it, and he points to it so far as it is `lit`.
    fn card(&self, away: egui::Vec2, share: f32, lit: f32, item: Option<&Item>, [seen, many]: [usize; 2], (texture, size): (TextureId, egui::Vec2)) {
        let rect = Rect::from_center_size(self.middle + self.unit * (1.0 - COMES * (1.0 - share)) * away, self.unit * CARD);
        let has = if item.is_some() { 1.0 } else { 0.0 };
        self.glass(rect, Color32::from_gray((82.0 + 14.0 * has + 24.0 * lit) as u8).gamma_multiply(share));
        let veil = |alpha: f32| PALE.gamma_multiply(alpha * share);
        self.fades(rect, veil(0.09 + 0.07 * has + 0.10 * lit), veil(0.14 + 0.11 * has + 0.15 * lit));
        let (mut free, strip) = (rect, Rect::from_min_max(pos2(rect.left(), rect.bottom() - STRIP * self.unit), rect.max));
        if many > 1 {
            free.max.y = strip.top();
        }
        if item.is_some_and(|it| it.used) {
            self.glow(free, GOLD.gamma_multiply(share));
        }
        let fits = (PICTURE.x / size.x).min(PICTURE.y / size.y) * self.unit;
        // What he doesn't have is only a shadow of itself.
        let strong = match item {
            Some(it) if it.open => 1.0,
            Some(_) => 0.42,
            None => 0.30 + 0.16 * lit,
        };
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        self.painter.image(texture, Rect::from_center_size(free.center(), fits * size), whole, WHITE.gamma_multiply(strong * share));
        if many > 1 {
            self.painter.rect_filled(strip, 0.0, DARK.gamma_multiply(share));
            let words = if lit > 0.5 { format!("[Q|←]   {seen}/{many}   [E|→]") } else { format!("{seen}/{many}") };
            let mut job = hint::keyed(&words, &bold(17.0 * self.unit), WHITE.gamma_multiply(share));
            for section in job.sections.iter_mut().filter(|it| it.format.background != Color32::TRANSPARENT) {
                section.format.background = section.format.background.gamma_multiply(share);
            }
            hint::centred(self.painter, strip.center(), job);
        }
        self.painter.rect_stroke(rect, 0.0, Stroke::new(self.unit.max(1.0), veil(0.13)), StrokeKind::Inside);
        if lit > 0.01 {
            self.painter.rect_stroke(rect, 0.0, Stroke::new(FRAME * self.unit, WHITE.gamma_multiply(lit * share)), StrokeKind::Outside);
        }
    }

    /// From one colour at its upper edge to another one at the lower one.
    fn fades(&self, rect: Rect, above: Color32, below: Color32) {
        let mut mesh = Mesh::default();
        for (at, colour) in [(rect.left_top(), above), (rect.right_top(), above), (rect.right_bottom(), below), (rect.left_bottom(), below)] {
            mesh.colored_vertex(at, colour);
        }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        self.painter.add(Shape::mesh(mesh));
    }

    /// Light that comes up from its lower edge, for what he uses already.
    fn glow(&self, rect: Rect, colour: Color32) {
        const PARTS: u32 = 32;
        const HIGH: f32 = 25.0;
        let mut mesh = Mesh::default();
        for it in 0..=PARTS {
            let across = 2.0 * it as f32 / PARTS as f32 - 1.0;
            let round = (1.0 - across * across).max(0.0);
            for (up, strong) in [(0.0, 0.92), (0.30, 0.62), (0.65, 0.20), (1.0, 0.0)] {
                let at = pos2(rect.center().x + 0.5 * across * rect.width(), rect.bottom() - up * HIGH * self.unit * round.sqrt());
                mesh.colored_vertex(at, colour.gamma_multiply(strong * round));
            }
        }
        for it in 0..PARTS {
            for row in 0..3 {
                let [a, b] = [4 * it + row, 4 * it + 4 + row];
                mesh.indices.extend([a, b, b + 1, a, b + 1, a + 1]);
            }
        }
        self.painter.add(Shape::mesh(mesh));
    }

    /// What it is called, of what sort it is, and what there is to know about it.
    fn words(&self, share: f32, name: &str, kind: &str, about: &str) {
        let write = |text: String, font: FontId, wide: f32, colour: Color32| {
            let mut job = LayoutJob::simple(text, font, colour.gamma_multiply(share), wide * self.unit);
            job.halign = Align::Center;
            self.painter.layout_job(job)
        };
        let lines = [
            (write(name.to_uppercase(), poster(33.0 * self.unit), 320.0, WHITE), 0.0),
            (write(kind.to_uppercase(), bold(18.0 * self.unit), 320.0, LILAC), 1.0),
            (write(about.to_owned(), FontId::proportional(16.0 * self.unit), 250.0, WHITE.gamma_multiply(0.80)), 9.0),
        ];
        // The first two stay where they are, whatever stands below them.
        let mut at = self.middle - egui::vec2(0.0, 42.0 * self.unit);
        for (line, below) in lines {
            at.y += below * self.unit;
            let high = line.size().y;
            self.painter.galley(at, line, WHITE);
            at.y += high;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::Vec3;
    use studio_assets::people::wardrobe::{Garment, Sort};
    use studio_core::{HeightField, Network, Swell};
    use studio_play::arms::Arm;
    use studio_play::{Land, Start};
    use studio_town::Settled;

    use super::*;

    const HELD: Moves = Moves { begins: false, held: true, leaves: false, turns: 0, stick: Vec2::ZERO };

    fn somebody() -> Play {
        let land = Land {
            heights: Arc::new(HeightField::level(512.0, 65)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut play = Play::new(land, Start::Standing { feet: Vec3::ZERO, facing: 0.0 });
        play.pocket.arsenal.takes(Arm::Banteng);
        play.wardrobe = vec![Garment { id: "tank-top".into(), shown: "Tank Top".into(), sort: Sort::Tee, price: 0, shop: None }];
        play
    }

    fn opened(play: &Play) -> Wheel {
        let mut wheel = Wheel::default();
        wheel.go_on(play, Moves { begins: true, ..HELD }, 0.02);
        for _ in 0..20 {
            assert_eq!(wheel.go_on(play, HELD, 0.02), None);
        }
        assert!(wheel.is_open() && (wheel.slows() - SLOW).abs() < 1e-3);
        wheel
    }

    #[test]
    fn he_takes_what_he_points_to_once_he_lets_go() {
        let play = somebody();
        let takes = |mouse: Vec2, turns: i32| {
            let mut wheel = opened(&play);
            wheel.mouse_moved(mouse);
            wheel.go_on(&play, Moves { turns, ..HELD }, 0.02);
            match wheel.go_on(&play, Moves::default(), 0.02) {
                Some(Choice::Takes(thing)) => Some(thing),
                other => other.map(|it| panic!("{it:?}")),
            }
        };
        assert_eq!(takes(vec2(-60.0, 5.0), 0), Some(Thing::Arm(Arm::Banteng)));
        assert_eq!(takes(vec2(40.0, -40.0), 0), Some(Thing::Mask));
        // E and Q go around, from the last one to the first one.
        let looks = vec2(-40.0, 40.0);
        assert_eq!([0, 1, 2, -1].map(|turns| takes(looks, turns)), [Thing::Clothes, Thing::Hair, Thing::Clothes, Thing::Hair].map(Some));
        assert_eq!(takes(vec2(0.0, -60.0), 0), None, "he has no pistol");
        assert_eq!(takes(vec2(-9.0, 5.0), 0), None, "he has hardly touched the mouse");
    }

    #[test]
    fn a_tap_opens_nothing_and_whoever_leaves_takes_nothing() {
        let play = somebody();
        let mut wheel = Wheel::default();
        wheel.go_on(&play, Moves { begins: true, ..HELD }, 0.05);
        assert!(!wheel.is_open() && wheel.slows() == 1.0);
        assert_eq!(wheel.go_on(&play, Moves::default(), 0.05), Some(Choice::Tap));
        let mut wheel = opened(&play);
        wheel.mouse_moved(vec2(-60.0, 0.0));
        assert_eq!(wheel.go_on(&play, Moves { leaves: true, ..HELD }, 0.02), None);
        assert!(!wheel.is_open());
        (0..20).for_each(|_| assert_eq!(wheel.go_on(&play, HELD, 0.02), None));
        assert!(!wheel.shows() && wheel.slows() == 1.0);
    }

    #[test]
    fn the_cards_leave_room_for_each_other_and_for_the_words() {
        let rects = CARDS.map(|it| Rect::from_center_size(it.to_pos2(), CARD).expand(FRAME));
        for (index, card) in rects.iter().enumerate() {
            assert!(rects[index + 1..].iter().all(|it| !it.intersects(*card)), "{card}");
            assert!(card.top() > -450.0 && !card.intersects(Rect::from_center_size(Pos2::ZERO, egui::vec2(320.0, 100.0))), "{card}");
            // Each of them is where the mouse points to for it.
            let at = card.center();
            assert_eq!((at.x.atan2(-at.y) / FRAC_PI_4).round().rem_euclid(8.0) as usize % 8, index);
        }
    }

    #[test]
    fn it_can_be_drawn_with_and_without_glass() {
        let ctx = egui::Context::default();
        crate::ui::set_style(&ctx);
        let play = somebody();
        let mut wheel = opened(&play);
        let window = Rect::from_min_size(Pos2::ZERO, egui::vec2(1440.0, 900.0));
        for blurred in [None, Some(Blurred { texture: TextureId::default(), rect: window })] {
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(window), ..Default::default() }, |ui| wheel.draw(ui, &play, blurred));
            assert!(output.shapes.len() > 8 * 3 + 3, "each card has its glass, its picture and its edge, and there are three lines");
            output.textures_delta.clear();
        }
    }
}
