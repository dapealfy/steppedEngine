//! The radio, as one sees it: a row of squares with the signs of its stations, the one that is on in the middle, and
//! below that its name, what it plays and who talks there. A tap on its key turns to the next station, and the row is
//! there for a moment. While the key is held the world behind it is blurred and slow, and Q and E, the mouse or a
//! stick go along the row. Which song is on stands below all that, and by itself for a few seconds once it begins, or
//! once he has got in.

use std::collections::HashMap;

use egui::epaint::StrokeKind;
use egui::epaint::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, ColorImage, Context, FontId, InputState, Key, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, TextureId, TextureOptions, Ui, pos2};
use glam::Vec2;
use studio_assets::radio::Song;
use studio_assets::{Content, Image};
use studio_play::{Play, Tuned};

use super::banner::{self, Blurred};
use super::wheel::Moves;
use super::{begins, hint};
use crate::ui::{bold, poster};

macro_rules! signs {
    ($($name:literal)*) => {
        &[$(($name, include_bytes!(concat!("../../../../assets/radio/", $name, ".png"))),)*]
    };
}

/// The signs that `scripts/make-radio.py` has drawn, by the station, and how wide they are in pixels.
const SIGNS: &[(&str, &[u8])] = signs!["ombak" "kopi" "nirwana" "tokek" "santai" "off"];
const MADE: f32 = 512.0;
/// The last place in the row, for whoever wants to hear none of them.
const OFF: &str = "off";

/// Whoever holds the key for less than so many seconds wants the next station.
const TAP: f32 = 0.20;
/// Seconds in which the row comes and goes, in which it slides about two thirds of the way to another place, and for
/// which it stays after a tap.
const OPENS: f32 = 0.18;
const SLIDES: f32 = 0.065;
const STAYS: f32 = 2.8;
/// How fast the world goes on while it is held.
const SLOW: f32 = 0.18;
/// So far the mouse has to move for the next station, and so many seconds a stick has to stay tilted, beyond that share.
const MOVES: f32 = 130.0;
const REPEATS: f32 = 0.36;
const TILTED: f32 = 0.55;
/// For how many seconds it says what is on once he has got in, or once another song begins, and how long one reads how
/// to use it, and when that begins.
const NEWS: f32 = 5.5;
const TIP: [f32; 2] = [2.0, 10.0];

/// Everything below is in units of which the window is 900 high. How far below its upper edge the middle of the row is,
/// how wide the sign in the middle and the others are, and how far it is from one to the next.
const ROW: f32 = 138.0;
const WIDE: [f32; 2] = [102.0, 89.0];
const APART: f32 = 119.0;
/// How strong a sign is in the middle, beside it, and further away, and where the row ends.
const STRONG: [f32; 4] = [1.0, 0.86, 0.46, 0.0];
const ENDS: f32 = 2.6;
/// The white frame around the middle: how far away it is, and how thick.
const FRAME: [f32; 2] = [3.4, 2.2];
/// How far below the middle of the row the keys are, how far those are from its middle, and half the line between them.
const KEYS: egui::Vec2 = egui::vec2(48.0, 83.0);
const LINE: f32 = 26.0;
/// How far below it the name is, what it plays, who talks there, and the three lines about the song. After a tap there
/// are no keys and nobody who talks, and all of it stands so much higher, away from the road.
const LINES: [f32; 6] = [128.0, 157.0, 176.0, 212.0, 231.0, 247.0];
const HIGHER: [f32; 6] = [45.0, 45.0, 45.0, 68.0, 68.0, 68.0];

const WHITE: Color32 = Color32::WHITE;
/// How bright the blurred world is while the key is held, and what lies over it.
const BEHIND: Color32 = Color32::from_gray(186);
const VEIL: Color32 = Color32::from_rgba_unmultiplied_const(30, 25, 23, 84);

/// What the keyboard does to it. Only if it `may` be there it opens and stays open.
pub fn moves(input: &InputState, may: bool) -> Moves {
    let others = input.modifiers.alt || input.modifiers.ctrl || input.modifiers.command;
    let taps = |keys: [Key; 2]| i32::from(keys.into_iter().any(|it| begins(input, it)));
    Moves {
        begins: may && !others && begins(input, Key::R),
        held: input.key_down(Key::R),
        leaves: !may || !input.focused || input.key_pressed(Key::Escape),
        turns: taps([Key::E, Key::ArrowRight]) - taps([Key::Q, Key::ArrowLeft]),
        stick: Vec2::ZERO,
    }
}

/// What there is to know of the radio in a frame.
#[derive(Clone, Copy, Debug)]
struct Now {
    car: u32,
    /// How many places the row has: one for each station, and one for none. And the one that is on.
    places: usize,
    place: usize,
    song: Option<u64>,
}

impl Now {
    fn of(radio: &Tuned) -> Self {
        let many = radio.stations.len();
        Self { car: radio.car, places: many + 1, place: radio.station.unwrap_or(many), song: radio.song.map(|it| it.0) }
    }
}

#[derive(Default)]
pub struct Radio {
    /// Seconds for which its key has been held, while it is.
    held: Option<f32>,
    /// How far the world behind it is away, how much one sees of the row, and for how many seconds more that is there.
    share: f32,
    row: f32,
    stays: f32,
    /// Which place is in the middle. It is counted on where the row goes round, and `at` is on its way there.
    place: i32,
    at: f32,
    /// How far the mouse has gone towards the next one, from -1 to 1, and whether a stick is tilted.
    goes: f32,
    tilted: bool,
    /// The vehicle, and what is on there. For how many seconds it still says so, and how much one sees of that.
    car: Option<u32>,
    song: Option<u64>,
    news: f32,
    said: f32,
    /// For how many seconds he has been able to use it, until he has done that.
    knows: f32,
    signs: HashMap<String, Option<TextureHandle>>,
}

impl Radio {
    /// The keys and the mouse are for it now, and not for him.
    pub fn is_open(&self) -> bool {
        self.held.is_some_and(|it| it >= TAP)
    }

    /// The world behind it is blurred.
    pub fn is_far(&self) -> bool {
        self.share > 0.0 || self.held.is_some()
    }

    /// How fast the world goes on.
    pub fn slows(&self) -> f32 {
        1.0 + (SLOW - 1.0) * eased(self.share)
    }

    pub fn mouse_moved(&mut self, by: Vec2) {
        self.goes += by.x / MOVES;
    }

    /// How to use it, for whoever has never done that.
    pub fn tip(&self) -> Option<String> {
        (TIP[0]..TIP[1]).contains(&self.knows).then(|| "Press [R|←] for the next radio station. Hold it to choose one.".into())
    }

    /// Goes on by a frame of so many real seconds, and turns the radio to whatever he wants to hear.
    pub fn go_on(&mut self, play: &mut Play, moves: Moves, seconds: f32) {
        let now = play.radio().map(|it| Now::of(&it));
        if let (Some(place), Some(now)) = (self.follow(now, moves, seconds), now) {
            play.tune((place + 1 < now.places).then_some(place));
        }
    }

    /// The same, and tells the place in the row to which he goes.
    fn follow(&mut self, now: Option<Now>, moves: Moves, seconds: f32) -> Option<usize> {
        let steps = now.map_or(0, |now| self.steps(now, moves, seconds));
        if now.is_none() {
            // He has got out, or it is broken.
            (self.held, self.stays, self.news, self.car) = (None, 0.0, 0.0, None);
        }
        let comes = |there: bool| if there { seconds / OPENS } else { -seconds / OPENS };
        self.stays -= seconds;
        self.news -= seconds;
        self.share = (self.share + comes(self.is_open())).clamp(0.0, 1.0);
        self.row = (self.row + comes(self.is_open() || self.stays > 0.0)).clamp(0.0, 1.0);
        if self.row > 0.0 {
            // The row says it already.
            self.news = 0.0;
        }
        self.said = (self.said + comes(self.news > 0.0)).clamp(0.0, 1.0);
        self.place += steps;
        self.at += (self.place as f32 - self.at) * (1.0 - (-seconds / SLIDES).exp());
        now.filter(|_| steps != 0).map(|now| self.place.rem_euclid(now.places as i32) as usize)
    }

    /// How many places he goes on, or back.
    fn steps(&mut self, now: Now, moves: Moves, seconds: f32) -> i32 {
        if self.car.replace(now.car) != Some(now.car) {
            // The row begins where the radio of this one is.
            (self.place, self.at) = (now.place as i32, now.place as f32);
            self.news = if now.song.is_some() { NEWS } else { 0.0 };
        } else if self.song != now.song && now.song.is_some() {
            self.news = NEWS;
        }
        self.song = now.song;
        self.knows += if self.knows < TIP[1] { seconds } else { 0.0 };
        if moves.begins {
            (self.held, self.goes, self.tilted) = (Some(0.0), 0.0, false);
            self.knows = TIP[1];
        }
        self.held = self.held.map(|it| it + seconds).filter(|_| !moves.leaves);
        if !self.is_open() {
            self.goes = 0.0;
        }
        let mut steps = 0;
        if self.is_open() {
            let tilted = moves.stick.x.abs() > TILTED;
            if tilted {
                // The first step comes at once.
                self.goes = if self.tilted { self.goes + moves.stick.x.signum() * seconds / REPEATS } else { moves.stick.x.signum() };
            }
            self.tilted = tilted;
            steps = moves.turns + self.goes as i32;
            self.goes = self.goes.fract();
        }
        if !moves.held {
            match self.held.take() {
                Some(held) if held < TAP => (steps, self.stays) = (1, STAYS),
                // One still sees for a moment what he has chosen.
                Some(_) => self.stays = 0.5,
                None => {}
            }
        }
        steps
    }

    /// Draws it over everything else in the window.
    pub fn draw(&mut self, ui: &Ui, radio: Option<Tuned>, blurred: Option<Blurred>) {
        let Some(radio) = radio.filter(|_| self.share.max(self.row).max(self.said) > 0.0) else { return };
        let whole = ui.max_rect();
        let unit = banner::unit(whole.height());
        let middle = pos2(whole.center().x, whole.top() + ROW * unit);
        let pen = Pen { painter: ui.painter(), middle, unit };
        pen.world(whole, eased(self.share), eased(self.row), blurred);
        if self.row > 0.0 {
            self.show(ui.ctx(), &pen, &radio);
        }
        if let Some((_, song)) = radio.song.filter(|_| self.said > 0.0) {
            let name = radio.station.map_or("", |it| &radio.stations[it].name);
            // By itself it stands where the row would be.
            let pen = Pen { middle: pos2(middle.x, whole.top()), ..pen };
            pen.write(44.0, name, poster(25.0 * unit), 0.4, eased(self.said), true);
            pen.song([72.0, 90.0, 105.0], song, eased(self.said), true);
        }
    }

    /// The row, and what there is to say about the place in its middle.
    fn show(&mut self, ctx: &Context, pen: &Pen, radio: &Tuned) {
        let (row, held) = (eased(self.row), eased(self.share));
        let places = radio.stations.len() + 1;
        let place = |at: i32| at.rem_euclid(places as i32) as usize;
        let station = |place: usize| radio.stations.get(place);
        let sharp = WIDE[0] * pen.unit * ctx.pixels_per_point();
        // The ones that are furthest away first.
        let mut signs: Vec<i32> = (-3..=3).map(|it| it + self.at.round() as i32).collect();
        signs.sort_by(|a, b| (*b as f32 - self.at).abs().total_cmp(&(*a as f32 - self.at).abs()));
        for at in signs {
            let away = at as f32 - self.at;
            if away.abs() < ENDS {
                let own = station(place(at));
                let texture = self.sign(ctx, own.map_or(OFF, |it| &it.id), sharp);
                pen.sign(away, texture, own.map_or("", |it| &it.name), row);
            }
        }
        pen.frame(row);
        if held > 0.0 {
            pen.keys(place(self.place) as f32 + self.goes, places, held);
        }
        let below = |line: usize| LINES[line] - (1.0 - held) * HIGHER[line];
        let told = |line: usize, words: &str, font: FontId, space: f32, share: f32| pen.write(below(line), &words.to_uppercase(), font, space, share * row, false);
        let Some(own) = station(place(self.place)) else {
            told(0, "Radio off", poster(33.0 * pen.unit), 0.3, 1.0);
            return;
        };
        told(0, &own.name, poster(33.0 * pen.unit), 0.3, 1.0);
        told(1, &own.plays, bold(12.5 * pen.unit), 0.7, 1.0);
        told(2, &own.hosts, FontId::proportional(11.0 * pen.unit), 0.8, 0.72 * held);
        if let Some((_, song)) = radio.song {
            pen.song([3, 4, 5].map(below), song, row, false);
        }
    }

    /// The sign of a station, for so many pixels on the screen, if there is one.
    fn sign(&mut self, ctx: &Context, id: &str, wide: f32) -> Option<TextureId> {
        if !self.signs.contains_key(id) {
            let texture = SIGNS.iter().find(|it| it.0 == id).map(|(name, file)| {
                let mut image = Image::decode(file).expect("a PNG file");
                // A large picture would glitter if it were drawn that small.
                let mut finer = MADE / wide.max(1.0);
                while finer >= 1.9 && image.width > 32 {
                    image = image.halved(Content::Colour);
                    finer /= 2.0;
                }
                let pixels = ColorImage::from_rgba_unmultiplied([image.width, image.height].map(|it| it as usize), bytemuck::cast_slice(&image.pixels));
                ctx.load_texture(*name, pixels, TextureOptions::LINEAR)
            });
            self.signs.insert(id.into(), texture);
        }
        self.signs[id].as_ref().map(TextureHandle::id)
    }
}

/// From 0 to 1 without a jolt at either end.
fn eased(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// How strong a sign is that is so many places away from the middle.
fn strong(away: f32) -> f32 {
    let far = away.abs();
    let (step, share) = if far < 2.0 { (far as usize, far.fract()) } else { (2, ((far - 2.0) / (ENDS - 2.0)).min(1.0)) };
    STRONG[step] + (STRONG[step + 1] - STRONG[step]) * share
}

/// Draws the parts of it.
struct Pen<'a> {
    painter: &'a Painter,
    /// The middle of the row.
    middle: Pos2,
    unit: f32,
}

impl Pen<'_> {
    /// While the key is held the world goes on far away. After a tap only its sky gets darker, so that one can read.
    fn world(&self, whole: Rect, far: f32, row: f32, blurred: Option<Blurred>) {
        if far > 0.0 && blurred.is_some() {
            banner::behind(self.painter, whole, BEHIND.gamma_multiply(far), blurred);
        }
        self.painter.rect_filled(whole, 0.0, VEIL.gamma_multiply(far));
        let mut shade = Mesh::default();
        for (y, dark) in [(0.0, 120.0), (ROW + 60.0, 92.0), (ROW + LINES[5] - HIGHER[5] + 70.0, 0.0)] {
            for x in [whole.left(), whole.right()] {
                shade.colored_vertex(pos2(x, whole.top() + y * self.unit), Color32::from_black_alpha((dark * row * (1.0 - far)) as u8));
            }
        }
        shade.indices = vec![0, 1, 3, 0, 3, 2, 2, 3, 5, 2, 5, 4];
        self.painter.add(Shape::mesh(shade));
    }

    /// One sign, so many places to the right of the middle. A station without one has its name there.
    fn sign(&self, away: f32, texture: Option<TextureId>, name: &str, share: f32) {
        let close = (1.0 - away.abs()).max(0.0);
        let wide = (WIDE[1] + (WIDE[0] - WIDE[1]) * close) * self.unit;
        let rect = Rect::from_center_size(self.middle + egui::vec2(away * APART * self.unit, 0.0), egui::Vec2::splat(wide));
        let share = share * strong(away);
        if let Some(texture) = texture {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            self.painter.image(texture, rect, whole, WHITE.gamma_multiply(share));
            return;
        }
        self.painter.rect_filled(rect, 0.0, Color32::from_rgb(58, 62, 78).gamma_multiply(share));
        let mut job = LayoutJob::simple(name.to_uppercase(), poster(0.19 * wide), WHITE.gamma_multiply(share), 0.86 * wide);
        job.halign = Align::Center;
        let words = self.painter.layout_job(job);
        self.painter.galley(rect.center() - egui::vec2(0.0, 0.5 * words.size().y), words, WHITE);
    }

    fn frame(&self, share: f32) {
        let around = Rect::from_center_size(self.middle, egui::Vec2::splat((WIDE[0] + 2.0 * FRAME[0]) * self.unit));
        self.painter.rect_stroke(around, 0.0, Stroke::new(FRAME[1] * self.unit, WHITE.gamma_multiply(share)), StrokeKind::Outside);
    }

    /// The keys that go along the row, and between them where in all of it he is.
    fn keys(&self, at: f32, places: usize, share: f32) {
        let mut fades = self.painter.clone();
        fades.multiply_opacity(share);
        for (words, side) in [("[Q|LB]", -1.0), ("[E|RB]", 1.0)] {
            hint::centred(&fades, self.middle + egui::vec2(side * KEYS.x, KEYS.y) * self.unit, hint::keyed(words, &bold(15.0 * self.unit), WHITE));
        }
        let middle = self.middle + egui::vec2(0.0, KEYS.y) * self.unit;
        let line = |half: f32, high: f32, x: f32| Rect::from_center_size(middle + egui::vec2(x * self.unit, 0.0), egui::vec2(2.0 * half, high) * self.unit);
        fades.rect_filled(line(LINE, 1.6, 0.0), 0.0, WHITE.gamma_multiply(0.42));
        let share = (at / (places - 1) as f32).clamp(0.0, 1.0);
        fades.rect_filled(line(4.2, 6.2, (2.0 * share - 1.0) * (LINE - 4.2)), 0.8 * self.unit, WHITE);
    }

    /// A line of words around the middle, so far below it, with some space between its letters. By itself on the picture
    /// it needs a shadow.
    fn write(&self, below: f32, words: &str, font: FontId, space: f32, share: f32, shaded: bool) {
        let job = |colour: Color32| {
            let format = TextFormat { extra_letter_spacing: space * self.unit, ..TextFormat::simple(font.clone(), colour) };
            let mut job = LayoutJob { halign: Align::Center, ..LayoutJob::default() };
            job.append(words, 0.0, format);
            self.painter.layout_job(job)
        };
        let line = job(WHITE.gamma_multiply(share));
        let at = self.middle + egui::vec2(0.0, below * self.unit - 0.5 * line.size().y);
        if shaded {
            let dark = Color32::from_black_alpha((150.0 * share) as u8);
            for (x, y) in [(0.0, 1.4), (1.1, 0.7), (-1.1, 0.7), (0.0, -0.6)] {
                self.painter.galley(at + egui::vec2(x, y) * self.unit, job(dark), dark);
            }
        }
        self.painter.galley(at, line, WHITE);
    }

    /// Its title, who plays it, and what its licence wants to be said wherever it is heard.
    fn song(&self, below: [f32; 3], song: &Song, share: f32, shaded: bool) {
        self.write(below[0], &song.title, bold(15.5 * self.unit), 0.1, share, shaded);
        self.write(below[1], &song.artist, FontId::proportional(13.0 * self.unit), 0.1, 0.92 * share, shaded);
        self.write(below[2], &song.credit, FontId::proportional(9.5 * self.unit), 0.2, 0.70 * share, shaded);
    }
}

#[cfg(test)]
mod tests {
    use glam::vec2;
    use studio_assets::radio::Station;

    use super::*;

    const HELD: Moves = Moves { begins: false, held: true, leaves: false, turns: 0, stick: Vec2::ZERO };
    const DOWN: Moves = Moves { begins: true, ..HELD };
    const FRAME: f32 = 0.02;

    fn at(place: usize) -> Option<Now> {
        Some(Now { car: 7, places: 5, place, song: Some(place as u64) })
    }

    fn opened(place: usize) -> Radio {
        let mut radio = Radio::default();
        assert_eq!(radio.follow(at(place), DOWN, FRAME), None);
        (0..20).for_each(|_| assert_eq!(radio.follow(at(place), HELD, FRAME), None));
        assert!(radio.is_open() && (radio.slows() - SLOW).abs() < 1e-3);
        radio
    }

    #[test]
    fn a_tap_turns_to_the_next_station_and_slows_nothing() {
        let mut radio = Radio::default();
        for (place, next) in [(0, 1), (1, 2), (2, 3), (3, 4), (4, 0)] {
            assert_eq!(radio.follow(at(place), DOWN, FRAME), None);
            assert_eq!(radio.follow(at(place), Moves::default(), FRAME), Some(next));
            assert!(!radio.is_open() && radio.slows() == 1.0);
        }
        // The row is there for a while, and then it goes.
        assert!(radio.row > 0.0);
        (0..200).for_each(|_| assert_eq!(radio.follow(at(0), Moves::default(), FRAME), None));
        assert_eq!(radio.row, 0.0);
    }

    #[test]
    fn while_the_key_is_held_everything_goes_along_the_row() {
        let mut radio = opened(1);
        assert_eq!(radio.follow(at(1), Moves { turns: 1, ..HELD }, FRAME), Some(2));
        assert_eq!(radio.follow(at(2), Moves { turns: -1, ..HELD }, FRAME), Some(1));
        radio.mouse_moved(vec2(-0.6 * MOVES, 40.0));
        assert_eq!(radio.follow(at(1), HELD, FRAME), None);
        radio.mouse_moved(vec2(-0.6 * MOVES, 0.0));
        assert_eq!(radio.follow(at(1), HELD, FRAME), Some(0));
        // To the left of the first one there is the last one.
        assert_eq!(radio.follow(at(0), Moves { turns: -1, ..HELD }, FRAME), Some(4));
        let tilts = Moves { stick: vec2(1.0, 0.0), ..HELD };
        let steps = (0..50).filter(|_| radio.follow(at(4), tilts, FRAME).is_some()).count();
        assert_eq!(steps, 3, "one at once, and one more each time");
        assert_eq!(radio.follow(at(2), Moves::default(), FRAME), None, "what he has found stays");
        assert!(!radio.is_open());
    }

    #[test]
    fn whoever_gets_out_leaves_the_row_and_finds_that_of_the_next_vehicle() {
        let mut radio = opened(2);
        radio.follow(None, HELD, FRAME);
        assert!(!radio.is_open());
        (0..20).for_each(|_| assert_eq!(radio.follow(None, HELD, FRAME), None));
        assert!(!radio.is_far() && radio.row == 0.0 && radio.slows() == 1.0);
        radio.follow(Some(Now { car: 8, ..at(3).unwrap() }), Moves::default(), FRAME);
        assert_eq!((radio.place, radio.at), (3, 3.0));
        assert!(radio.news > 0.0, "it says what is on");
    }

    #[test]
    fn it_tells_how_it_works_until_he_has_used_it() {
        let mut radio = Radio::default();
        let tells = |radio: &mut Radio| (0..700).filter(|_| {
            radio.follow(at(0), Moves::default(), FRAME);
            radio.tip().is_some()
        }).count();
        assert!((390..=410).contains(&tells(&mut radio)));
        assert_eq!(tells(&mut radio), 0, "once is enough");
        let mut knows = opened(0);
        assert_eq!(tells(&mut knows), 0);
    }

    #[test]
    fn every_station_has_a_sign() {
        let list = std::fs::read_to_string(studio_assets::stations()).unwrap();
        let list: serde_json::Value = serde_json::from_str(&list).unwrap();
        let ids: Vec<&str> = list["stations"].as_array().unwrap().iter().map(|it| it["id"].as_str().unwrap()).collect();
        assert!(ids.len() >= 4);
        for id in ids.into_iter().chain([OFF]) {
            let file = SIGNS.iter().find(|it| it.0 == id).unwrap_or_else(|| panic!("{id} has no sign")).1;
            let image = Image::decode(file).unwrap();
            assert_eq!((image.width, image.height), (MADE as u32, MADE as u32), "{id}");
        }
    }

    #[test]
    fn it_can_be_drawn_with_and_without_glass() {
        let ctx = Context::default();
        crate::ui::set_style(&ctx);
        let station = |id: &str| Station { id: id.into(), name: id.into(), plays: "Everything".into(), hosts: "With Sari".into(), songs: vec![0] };
        // The last one has no sign.
        let stations = ["ombak", "kopi", "nirwana", "new"].map(station);
        let song = Song { title: "A Song".into(), artist: "Somebody".into(), credit: "CC BY 4.0".into(), block: 0, ending: "mp3".into(), rate: 44_100, from: 0.0, until: 60.0, gain: 1.0 };
        let window = Rect::from_min_size(Pos2::ZERO, egui::vec2(1440.0, 900.0));
        for (station, blurred) in [(Some(3), None), (None, None), (Some(0), Some(Blurred { texture: TextureId::default(), rect: window }))] {
            let mut radio = opened(station.unwrap_or(4));
            let tuned = Tuned { car: 7, stations: &stations, station, song: station.map(|_| (1, &song)) };
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(window), ..Default::default() }, |ui| radio.draw(ui, Some(tuned), blurred));
            assert!(output.shapes.len() > 5 + 1 + 4, "five signs, a frame, and the keys with their line");
            output.textures_delta.clear();
        }
    }
}
