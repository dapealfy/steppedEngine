//! His money at the upper right: a card of dark glass with a coin, only while some comes or goes
//! and when he asks for it. All of the time it is on the home screen of his phone.

use std::f32::consts::TAU;

use egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use studio_play::purse::{Change, Purse, SIGN, written};

use super::banner::{Blurred, glass};
use crate::ui::bold;

const WHITE: Color32 = Color32::WHITE;
const GAIN: Color32 = Color32::from_rgb(132, 232, 142);
const LOSS: Color32 = Color32::from_rgb(255, 138, 122);
/// Seconds for which he sees it once he has asked, in which it comes in, and until the amount on
/// it is the new one.
const ASKED: f32 = 4.0;
const COMES: f32 = 0.30;
const COUNTS: f32 = 0.8;
/// How high the line with the amount is, how high one of the changes below it is, and how many of
/// those there are. The window is 900 of these units high.
const LINE: f32 = 56.0;
const ROW: f32 = 23.0;
const MOST: usize = 3;

/// From 0 to 1 without a jolt at either end.
fn eased(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

#[derive(Default)]
pub struct Balance {
    /// Seconds for which he still wants to see it.
    asked: f32,
    /// How far it has come in, and how large the card is by now.
    share: f32,
    size: Option<Vec2>,
}

impl Balance {
    /// He wants to know what he has.
    pub fn ask(&mut self) {
        self.asked = ASKED;
    }

    /// Whether he has just asked for it.
    pub fn asked(&self) -> bool {
        self.asked > 0.0
    }

    /// Whether there is anything to see, and so a picture to blur.
    pub fn shows(&self) -> bool {
        self.share > 0.0
    }

    /// Draws it at the upper right of `room`, and returns how far down it needs that.
    pub fn draw(&mut self, painter: &Painter, room: Rect, purse: &Purse, blurred: Option<Blurred>, seconds: f32) -> f32 {
        self.asked -= seconds;
        let news: Vec<&Change> = purse.news().take(MOST).collect();
        let wanted = self.asked > 0.0 || !news.is_empty();
        self.share = (self.share + if wanted { seconds } else { -seconds } / COMES).clamp(0.0, 1.0);
        if self.share <= 0.0 {
            self.size = None;
            return 0.0;
        }
        let unit = (room.height() / 900.0).clamp(0.62, 2.2);
        // What has just come or gone is counted, and not simply there.
        let changing: f32 = news.iter().map(|it| it.rusos as f32 * (1.0 - eased(it.since / COUNTS))).sum();
        let mut fades = painter.clone();
        let share = 1.0 - (1.0 - self.share).powi(3);
        fades.multiply_opacity(share);
        let amount = fades.layout_no_wrap(written(purse.rusos() - changing as i64), bold(29.0 * unit), WHITE);
        let rows: Vec<_> = (news.iter())
            .map(|it| {
                let ink = if it.rusos > 0 { GAIN } else { LOSS };
                let words = if it.rusos > 0 { format!("+{}", written(it.rusos)) } else { written(it.rusos) };
                [fades.layout_no_wrap(it.what.clone(), egui::FontId::proportional(15.0 * unit), WHITE.gamma_multiply(0.84)), fades.layout_no_wrap(words, bold(16.0 * unit), ink)]
            })
            .collect();
        let widest = rows.iter().map(|[what, words]| what.size().x + words.size().x + 58.0 * unit).fold(0.0, f32::max);
        let wide = (amount.size().x + 78.0 * unit).max(widest);
        let high = LINE + if rows.is_empty() { 0.0 } else { ROW * rows.len() as f32 + 11.0 };
        // It grows into its new size.
        let wanted = vec2(wide, high * unit);
        let size = self.size.get_or_insert(wanted);
        *size += (wanted - *size) * (1.0 - (-seconds / 0.07).exp());
        let needs = (size.y + 12.0 * unit) * share;
        let rect = Rect::from_min_size(pos2(room.right() - size.x, room.top() - 16.0 * unit * (1.0 - share)), *size);
        glass(&fades, rect, 23.0, unit, blurred);
        let inside = fades.with_clip_rect(rect.intersect(fades.clip_rect()));
        let fresh = news.iter().map(|it| 1.0 - it.since / 0.45).fold(0.0, f32::max);
        let middle = rect.min + vec2(30.0, 0.5 * LINE) * unit;
        coin(&inside, middle, 17.5 * unit * (1.0 + 0.14 * eased(fresh)));
        let at = pos2(rect.min.x + 57.0 * unit, middle.y - 0.5 * amount.size().y);
        inside.galley(at, amount, WHITE);
        for (index, ([what, words], news)) in rows.into_iter().zip(&news).enumerate() {
            let mut own = inside.clone();
            own.multiply_opacity(eased(news.since / 0.25));
            let y = rect.top() + (LINE + ROW * (index as f32 + 0.5) - 3.0) * unit;
            own.galley(pos2(rect.left() + 20.0 * unit, y - 0.5 * what.size().y), what, WHITE);
            own.galley(pos2(rect.right() - 20.0 * unit - words.size().x, y - 0.5 * words.size().y), words, WHITE);
        }
        needs
    }
}

/// A coin of Nirwana: gold, with a rim, and the sign for money on it.
pub fn coin(painter: &Painter, middle: Pos2, radius: f32) {
    let gold = |light: f32| Color32::from_rgb(150, 92, 14).lerp_to_gamma(Color32::from_rgb(255, 226, 128), light.clamp(0.0, 1.0));
    painter.circle_filled(middle + vec2(0.0, 0.08 * radius), 1.04 * radius, Color32::from_black_alpha(80));
    // Light falls on it from the upper left, and into its hollow the other way around.
    let disc = |radius: f32, from: f32, to: f32| {
        let mut mesh = Mesh::default();
        mesh.colored_vertex(middle, gold(0.5 * (from + to)));
        for step in 0..=40 {
            let way = Vec2::angled(TAU * step as f32 / 40.0);
            let light = 0.5 - 0.5 * (0.45 * way.x + 0.89 * way.y);
            mesh.colored_vertex(middle + radius * way, gold(from + (to - from) * light));
        }
        (1..=40).for_each(|it| mesh.add_triangle(0, it, it + 1));
        painter.add(mesh);
    };
    painter.circle_filled(middle, radius, gold(0.4));
    disc(0.97 * radius, 0.28, 1.0);
    painter.circle_filled(middle, 0.80 * radius, gold(0.12));
    disc(0.76 * radius, 0.86, 0.46);
    for (down, ink) in [(0.05, gold(1.0)), (0.0, Color32::from_rgb(112, 64, 6))] {
        painter.text(middle + vec2(0.0, down * radius), Align2::CENTER_CENTER, SIGN, bold(1.02 * radius), ink);
    }
    // A gleam on its rim.
    let bow = (0..=12).map(|it| Vec2::angled((200.0 + 60.0 * it as f32 / 12.0_f32).to_radians()));
    painter.add(Shape::line(bow.map(|it| middle + 0.885 * radius * it).collect(), Stroke::new(0.09 * radius, Color32::from_white_alpha(170))));
}
