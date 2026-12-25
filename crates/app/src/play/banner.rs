//! What comes up by itself, as on a good phone: a small card of dark glass, with whoever calls or
//! writes, or the work that RydeGo has for him. His phone stays where it is, and the card is at the
//! lower right. While he holds the phone in his hand, it is on its screen.

use egui::epaint::{RectShape, StrokeKind};
use egui::{Align2, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, TextureId, Vec2, pos2, vec2};
use studio_play::notice::{About, Notice};
use studio_play::phone::App;
use studio_play::purse::written;

use super::phone::{Pen, RED, Sign, icon};

const WHITE: Color32 = Color32::WHITE;
/// How wide a card is, how round its corners are, how far its words stay from its edge, and the
/// space between two of them. The window is 900 of these units high.
const WIDE: f32 = 348.0;
const ROUND: f32 = 23.0;
const EDGE: f32 = 14.0;
const APART: f32 = 9.0;
/// Whoever it is from, and the space to the left of the words.
const FACE: f32 = 42.0;
const WORDS: f32 = EDGE + FACE + 12.0;
/// Seconds in which one comes in, and in which the others make room.
const COMES: f32 = 0.34;
const MAKES_ROOM: f32 = 0.09;
/// The dark that lies over what is behind it, with and without a blur below it.
const TINT: Color32 = Color32::from_black_alpha(138);
const PLAIN: Color32 = Color32::from_rgba_unmultiplied_const(24, 27, 33, 226);

/// The picture behind the cards, blurred, and where on the screen it belongs.
#[derive(Clone, Copy)]
pub struct Blurred {
    pub texture: TextureId,
    pub rect: Rect,
}

struct Card {
    notice: Notice,
    /// How far it has come in, and how far away from the edge it stands.
    share: f32,
    away: Option<f32>,
    goes: bool,
}

/// Where the cards are: at the lower right of a window, the first one in its corner and the others
/// above it, or below each other in the middle of its upper edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Corner,
    Top,
}

/// How they are drawn.
#[derive(Clone, Copy)]
pub struct Way {
    pub side: Side,
    /// Where they have to stay, and how large one of their units is.
    pub room: Rect,
    pub unit: f32,
    /// He can answer them right away, with keys that they show.
    pub keys: bool,
    pub blurred: Option<Blurred>,
    pub clock: f32,
}

/// The cards that are on the screen, the most important one first.
#[derive(Default)]
pub struct Banners(Vec<Card>);

/// How large a unit is in a window that is so high.
pub fn unit(high: f32) -> f32 {
    (high / 900.0).clamp(0.62, 2.2)
}

/// How wide a card is in units.
pub const fn wide() -> f32 {
    WIDE
}

impl Banners {
    /// Whether there is anything to see, and so a picture to blur.
    pub fn show(&self) -> bool {
        !self.0.is_empty()
    }

    /// What there is to say now. Whatever is no longer among that goes.
    fn follow(&mut self, notices: Vec<Notice>, seconds: f32) {
        self.0.iter_mut().for_each(|it| it.goes = true);
        for (place, notice) in notices.into_iter().enumerate() {
            match self.0.iter().position(|it| it.goes && it.notice.is(&notice)) {
                Some(at) => {
                    let mut card = self.0.remove(at);
                    (card.notice, card.goes) = (notice, false);
                    self.0.insert(place.min(self.0.len()), card);
                }
                None => self.0.insert(place.min(self.0.len()), Card { notice, share: 0.0, away: None, goes: false }),
            }
        }
        for card in &mut self.0 {
            card.share = (card.share + if card.goes { -seconds } else { seconds } / COMES).clamp(0.0, 1.0);
        }
        self.0.retain(|it| it.share > 0.0 || !it.goes);
    }

    /// How much of the lower right corner they need by now, from 0 to 1.
    pub fn share(&self) -> f32 {
        self.0.iter().map(|it| it.share).fold(0.0, f32::max)
    }

    pub fn draw(&mut self, painter: &Painter, notices: Vec<Notice>, way: Way, seconds: f32) {
        self.follow(notices, seconds);
        let Way { side, room, unit, keys, blurred, clock } = way;
        // How far they are from that edge of the room at which they begin.
        let mut away = 0.0;
        for card in &mut self.0 {
            let high = Face { painter, unit, clock }.high(&card.notice, keys);
            let eased = 1.0 - (1.0 - card.share).powi(3);
            let stands = card.away.get_or_insert(away);
            *stands += (away - *stands) * (1.0 - (-seconds / MAKES_ROOM).exp());
            let size = vec2(WIDE, high) * unit;
            let rect = match side {
                // From the right.
                Side::Corner => Rect::from_min_size(pos2(room.right() - size.x + (WIDE + 40.0) * unit * (1.0 - eased), room.bottom() - *stands - size.y), size),
                // From above.
                Side::Top => Rect::from_min_size(pos2(room.center().x - 0.5 * size.x, room.top() + *stands - (high + 20.0) * unit * (1.0 - eased)), size),
            };
            let mut fades = painter.clone();
            fades.multiply_opacity(eased);
            Face { painter: &fades, unit, clock }.draw(rect, &card.notice, keys, blurred);
            away += (high + APART) * unit * eased;
        }
    }
}

/// How one of them looks.
struct Face<'a> {
    painter: &'a Painter,
    unit: f32,
    clock: f32,
}

impl Face<'_> {
    fn pen(&self, rect: Rect) -> Pen<'_> {
        Pen { painter: self.painter, page: rect, unit: self.unit, clock: self.clock }
    }

    /// The words of a message, in as many lines as they need.
    fn text(&self, notice: &Notice) -> std::sync::Arc<egui::Galley> {
        let pen = self.pen(Rect::NOTHING);
        let mut galley = pen.galley(&notice.text, pen.plain(15.0), WHITE.gamma_multiply(0.94), WIDE - WORDS - EDGE);
        if galley.rows.len() > 4 {
            // Nobody reads more than that while he drives.
            let words: String = notice.text.chars().take(150).collect();
            galley = pen.galley(&format!("{}…", words.trim_end()), pen.plain(15.0), WHITE.gamma_multiply(0.94), WIDE - WORDS - EDGE);
        }
        galley
    }

    fn high(&self, notice: &Notice, keys: bool) -> f32 {
        let hints = if notice.asks && keys { 24.0 } else { 0.0 };
        match notice.about {
            About::Call => 70.0 + hints,
            About::Order => 92.0 + hints,
            About::Text => {
                let title = if notice.title.is_empty() { 0.0 } else { 19.0 };
                (2.0 * EDGE + 17.0 + title + self.text(notice).size().y / self.unit).max(70.0)
            }
        }
    }

    fn draw(&self, rect: Rect, notice: &Notice, keys: bool, blurred: Option<Blurred>) {
        let (pen, unit) = (self.pen(rect), self.unit);
        glass(self.painter, rect, ROUND, self.unit, blurred);
        let at = |x: f32, y: f32| rect.min + vec2(x, y) * unit;
        let middle = match notice.about {
            About::Text => rect.center().y.min(at(0.0, 46.0).y),
            About::Call => at(0.0, 35.0).y,
            About::Order => at(0.0, 40.0).y,
        };
        self.portrait(&pen, pos2(at(EDGE + 0.5 * FACE, 0.0).x, middle), notice);
        match notice.about {
            About::Call => {
                let right = if notice.asks || notice.text.ends_with('…') || notice.text.contains(':') { WIDE - EDGE - 46.0 } else { WIDE - EDGE };
                pen.cut(at(WORDS, 25.0), Align2::LEFT_CENTER, &notice.from, pen.heavy(17.0), WHITE, right - WORDS);
                pen.cut(at(WORDS, 46.0), Align2::LEFT_CENTER, &notice.text, pen.plain(15.0), WHITE.gamma_multiply(0.8), right - WORDS);
                if right < WIDE - EDGE {
                    let button = at(WIDE - EDGE - 18.0, 35.0);
                    self.painter.circle_filled(button, 18.0 * unit, RED);
                    pen.sign(Sign::Receiver, button, 23.0, WHITE);
                }
                if notice.asks && keys {
                    self.hints(&pen, rect, &[("Backspace", "hang up")]);
                }
            }
            About::Order => {
                let pay = notice.rusos.map(|it| pen.text(at(WIDE - EDGE - 2.0, 24.0), Align2::RIGHT_CENTER, &written(it), pen.heavy(23.0), rgb(132, 232, 142)));
                let right = pay.map_or(WIDE - EDGE, |it| (it.left() - rect.left()) / unit - 10.0);
                pen.cut(at(WORDS, 21.0), Align2::LEFT_CENTER, &notice.from, pen.plain(13.5), WHITE.gamma_multiply(0.72), right - WORDS);
                pen.cut(at(WORDS, 42.0), Align2::LEFT_CENTER, &notice.title, pen.heavy(16.5), WHITE, WIDE - WORDS - EDGE);
                pen.cut(at(WORDS, 62.0), Align2::LEFT_CENTER, &notice.text, pen.plain(14.0), WHITE.gamma_multiply(0.86), WIDE - WORDS - EDGE);
                // How long it still waits.
                let whole = notice.since + notice.left;
                let bar = Rect::from_min_size(at(WORDS, 77.0), vec2(WIDE - WORDS - EDGE, 3.0) * unit);
                pen.fill(bar, 1.5, WHITE.gamma_multiply(0.18));
                let left = (notice.left / whole.max(1e-3)).clamp(0.0, 1.0);
                pen.fill(Rect::from_min_size(bar.min, vec2(bar.width() * left, bar.height())), 1.5, rgb(255, 138, 40));
                if notice.asks && keys {
                    self.hints(&pen, rect, &[("Enter", "take it"), ("Backspace", "leave it")]);
                }
            }
            About::Text => {
                let when = if notice.since < 60.0 { "now".into() } else { format!("{:.0}m ago", (notice.since / 60.0).floor()) };
                let time = pen.text(at(WIDE - EDGE, EDGE + 8.0), Align2::RIGHT_CENTER, &when, pen.plain(13.0), WHITE.gamma_multiply(0.6));
                pen.cut(at(WORDS, EDGE + 8.0), Align2::LEFT_CENTER, &notice.from, pen.heavy(15.5), WHITE, (time.left() - rect.left()) / unit - WORDS - 8.0);
                let mut y = EDGE + 18.0;
                if !notice.title.is_empty() {
                    pen.cut(at(WORDS, y + 9.0), Align2::LEFT_CENTER, &notice.title, pen.heavy(15.0), WHITE, WIDE - WORDS - EDGE);
                    y += 19.0;
                }
                self.painter.galley(at(WORDS, y), self.text(notice), WHITE);
            }
        }
    }

    /// Whoever it is from, with the app that it came with, or the app alone.
    fn portrait(&self, pen: &Pen, middle: Pos2, notice: &Notice) {
        let square = |middle: Pos2, side: f32| Rect::from_center_size(middle, Vec2::splat(side * self.unit));
        if !notice.person {
            icon(pen, notice.app.unwrap_or(App::Contacts), square(middle, FACE));
            return;
        }
        if notice.about == About::Call && notice.text.ends_with('…') {
            // It rings.
            for ring in 0..2 {
                let share = (0.7 * self.clock + 0.5 * ring as f32).fract();
                self.painter.circle_stroke(middle, (0.5 * FACE + 9.0 * share) * self.unit, Stroke::new(1.6 * self.unit, WHITE.gamma_multiply(0.5 * (1.0 - share))));
            }
        }
        pen.face(middle, &notice.from, 0.5 * FACE);
        let corner = middle + Vec2::splat(0.37 * FACE * self.unit);
        match (notice.app, notice.about) {
            (Some(app), _) => icon(pen, app, square(corner, 19.0)),
            (None, About::Call) => {}
            (None, _) => {
                // An ordinary message.
                let badge = square(corner, 19.0);
                pen.gradient(badge, 5.0, [rgb(104, 226, 112), rgb(28, 184, 62)]);
                pen.sign(Sign::Bubble, badge.center() + vec2(0.0, 0.5) * self.unit, 12.5, WHITE);
            }
        }
    }

    /// Which keys do something, at the lower edge.
    fn hints(&self, pen: &Pen, rect: Rect, keys: &[(&str, &str)]) {
        let mut at = rect.left_bottom() + vec2(WORDS, -21.0) * self.unit;
        for (key, does) in keys {
            let galley = self.painter.layout_no_wrap((*key).into(), pen.heavy(12.0), WHITE);
            let cap = Rect::from_min_size(at - vec2(0.0, 9.0) * self.unit, vec2(galley.size().x + 12.0 * self.unit, 18.0 * self.unit));
            pen.fill(cap, 5.0, WHITE.gamma_multiply(0.20));
            self.painter.galley(cap.center() - 0.5 * galley.size(), galley, WHITE);
            let words = pen.text(cap.right_center() + vec2(6.0, 0.0) * self.unit, Align2::LEFT_CENTER, does, pen.plain(13.5), WHITE.gamma_multiply(0.86));
            at.x = words.right() + 16.0 * self.unit;
        }
    }
}

/// Dark glass: what is behind it shows through, but blurred.
pub fn glass(painter: &Painter, rect: Rect, corner: f32, unit: f32, blurred: Option<Blurred>) {
    let round = CornerRadius::from(corner * unit);
    for step in 0..5 {
        let out = (1.0 + 3.0 * step as f32) * unit;
        painter.rect_filled(rect.expand(out).translate(vec2(0.0, 3.0 * unit)), CornerRadius::from(corner * unit + out), Color32::from_black_alpha(16 - 3 * step));
    }
    match blurred {
        Some(it) => {
            let share = |at: Pos2| ((at - it.rect.min) / it.rect.size()).to_pos2();
            let behind = Rect::from_min_max(share(rect.min), share(rect.max));
            painter.add(Shape::Rect(RectShape::filled(rect, round, WHITE).with_texture(it.texture, behind)));
            painter.rect_filled(rect, round, TINT);
        }
        None => {
            painter.rect_filled(rect, round, PLAIN);
        }
    }
    painter.rect_stroke(rect, round, Stroke::new(unit.max(1.0), Color32::from_white_alpha(44)), StrokeKind::Inside);
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_stays_itself_while_its_words_change() {
        let mut banners = Banners::default();
        banners.follow(vec![Notice::call("Mama", "Calling…", 9.0)], 1.0);
        banners.follow(vec![Notice::call("Mama", "00:01", 9.0), Notice::from("Udin", None, "On my way".into(), 5.0)], 0.1);
        assert_eq!(banners.0.len(), 2);
        assert!(banners.0[0].share == 1.0 && banners.0[1].share < 1.0, "only the second one still comes in");
        assert_eq!(banners.0[0].notice.text, "00:01");
        // It is over, and she has nothing more to say.
        banners.follow(vec![Notice::from("Udin", None, "On my way".into(), 5.0)], 0.1);
        assert!(banners.0.iter().any(|it| it.goes) && banners.show());
        banners.follow(Vec::new(), 1.0);
        banners.follow(Vec::new(), 1.0);
        assert!(!banners.show());
    }

    #[test]
    fn all_of_them_can_be_drawn() {
        let ctx = egui::Context::default();
        crate::ui::set_style(&ctx);
        let order = Notice { about: About::Order, title: "Bakso for Bu Wati".into(), rusos: Some(11_000), asks: true, ..Notice::of(App::Driver, "Warung Sari → Jalan Melati, 1.8 km".into(), 25.0) };
        let long = "Bro sorry!! Busy busy. ".repeat(12);
        let all = vec![Notice { asks: true, ..Notice::call("Mister Bobby", "Calling…", 9.0) }, order, Notice::from("Mister Bobby", None, long, 6.0)];
        for side in [Side::Corner, Side::Top] {
            let mut banners = Banners::default();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                for _ in 0..5 {
                    let way = Way { side, room: ui.max_rect(), unit: 1.0, keys: true, blurred: None, clock: 1.0 };
                    banners.draw(ui.painter(), all.clone(), way, 0.1);
                }
            });
            output.textures_delta.clear();
            let away: Vec<f32> = banners.0.iter().filter_map(|it| it.away).collect();
            assert!(away.windows(2).all(|it| it[0] < it[1]), "none of them covers another one: {away:?}");
        }
    }
}
