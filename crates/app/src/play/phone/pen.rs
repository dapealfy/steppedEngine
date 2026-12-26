//! What everything on the glass is drawn with: letters, cards, gradients and small signs, as
//! one knows them from a good phone. All lengths are in units of the phone.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use egui::epaint::{CornerRadius, StrokeKind};
use egui::emath::Rot2;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align2, Color32, FontId, Galley, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

use crate::ui::bold;

/// How wide and high the screen is: 18 to 9, with square corners, as on a plain phone.
pub const GLASS: Vec2 = vec2(300.0, 600.0);
pub const ROUND: f32 = 0.0;
/// Pages count from so far above the screen to its lower edge.
const LIFT: f32 = 22.0;
pub const FOOT: f32 = GLASS.y + LIFT;

pub const PAPER: Color32 = Color32::from_rgb(242, 242, 247);
pub const INK: Color32 = Color32::from_rgb(12, 12, 14);
pub const GREY: Color32 = Color32::from_rgb(138, 138, 143);
pub const LINE: Color32 = Color32::from_rgb(216, 216, 221);
pub const BLUE: Color32 = Color32::from_rgb(0, 122, 255);
pub const GREEN: Color32 = Color32::from_rgb(52, 199, 89);
pub const RED: Color32 = Color32::from_rgb(255, 59, 48);
pub const YELLOW: Color32 = Color32::from_rgb(255, 207, 10);
/// The colour of RydeGo.
pub const RYDE: Color32 = Color32::from_rgb(250, 108, 22);

/// Small signs that are drawn with lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign {
    Onwards,
    Backwards,
    /// He hangs up with it, or calls somebody.
    Receiver,
    Call,
    /// What somebody says.
    Bubble,
    /// Something to eat, and where somebody lives.
    Bag,
    Home,
    Person,
    Pin,
    Glass,
    Tick,
    Bell,
    /// Many small pictures, and one that moves.
    Grid,
    Play,
}

#[derive(Clone, Copy)]
pub struct Pen<'a> {
    pub painter: &'a Painter,
    /// The page. While it slides in, it lies beside the glass.
    pub page: Rect,
    pub unit: f32,
    /// Seconds, for whatever moves.
    pub clock: f32,
}

pub fn mixed(from: Color32, to: Color32, share: f32) -> Color32 {
    from.lerp_to_gamma(to, share.clamp(0.0, 1.0))
}

impl Pen<'_> {
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.page.min + vec2(x, y - LIFT) * self.unit
    }

    pub fn rect(&self, x: f32, y: f32, wide: f32, high: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(wide, high) * self.unit)
    }

    pub fn fill(&self, rect: Rect, round: f32, colour: Color32) {
        self.painter.rect_filled(rect, CornerRadius::from(round * self.unit), colour);
    }

    pub fn ring(&self, rect: Rect, round: f32, wide: f32, colour: Color32) {
        self.painter.rect_stroke(rect, CornerRadius::from(round * self.unit), Stroke::new(wide * self.unit, colour), StrokeKind::Outside);
    }

    /// A shade below something that lies on the page.
    pub fn shade(&self, rect: Rect, round: f32, strength: f32) {
        for step in 0..5 {
            let out = (1.0 + 2.2 * step as f32) * self.unit;
            let colour = Color32::from_black_alpha((strength * 26.0 / (1.0 + step as f32)) as u8);
            self.painter.rect_filled(rect.expand(out).translate(vec2(0.0, 2.5 * self.unit)), CornerRadius::from(round * self.unit + out), colour);
        }
    }

    pub fn plain(&self, size: f32) -> FontId {
        FontId::proportional(size * self.unit)
    }

    pub fn heavy(&self, size: f32) -> FontId {
        bold(size * self.unit)
    }

    /// Writes one line and returns where it is.
    pub fn text(&self, at: Pos2, align: Align2, words: &str, font: FontId, colour: Color32) -> Rect {
        self.painter.text(at, align, words, font, colour)
    }

    /// The same, but no wider than that: what doesn't fit gives way to three dots.
    pub fn cut(&self, at: Pos2, align: Align2, words: &str, font: FontId, colour: Color32, wide: f32) -> Rect {
        let long = |words: &str| self.painter.layout_no_wrap(words.into(), font.clone(), colour).size().x;
        if long(words) <= wide * self.unit {
            return self.text(at, align, words, font, colour);
        }
        let mut kept: String = words.into();
        while kept.pop().is_some() && long(&format!("{}…", kept.trim_end())) > wide * self.unit {}
        self.text(at, align, &format!("{}…", kept.trim_end()), font, colour)
    }

    /// Several lines around a middle, from there down.
    pub fn lines(&self, top: Pos2, words: &str, font: FontId, colour: Color32, wide: f32) -> Rect {
        let galley = self.galley(words, font, colour, wide);
        let at = top - vec2(0.5 * galley.size().x, 0.0);
        let rect = Rect::from_min_size(at, galley.size());
        // Every line around the middle, and not only the longest one.
        let mut y = at.y;
        for row in &galley.rows {
            let text: String = row.glyphs.iter().map(|it| it.chr).collect();
            let font = galley.job.sections[0].format.font_id.clone();
            self.text(pos2(top.x, y + 0.5 * row.height()), Align2::CENTER_CENTER, text.trim(), font, colour);
            y += row.height();
        }
        rect
    }

    /// Somebody's name, and what they say behind it.
    pub fn said(&self, who: &str, words: &str, size: f32, wide: f32) -> Arc<Galley> {
        let mut job = LayoutJob { wrap: TextWrapping { max_width: wide * self.unit, ..TextWrapping::default() }, ..LayoutJob::default() };
        job.append(who, 0.0, TextFormat::simple(self.heavy(size), INK));
        job.append(words, 0.38 * size * self.unit, TextFormat::simple(self.plain(size), INK));
        self.painter.layout_job(job)
    }

    pub fn galley(&self, words: &str, font: FontId, colour: Color32, wide: f32) -> Arc<Galley> {
        self.painter.layout(words.into(), font, colour, wide * self.unit)
    }

    /// Colours that run into each other, with round corners. `paint` gets the share of the way
    /// to the right and down.
    pub fn smooth(&self, rect: Rect, round: f32, [across, down]: [usize; 2], paint: impl Fn(f32, f32) -> Color32) {
        // What shows at its edge is smoothed by egui, and what lies in it only by its colours. A
        // whole page needs no such edge: it ends where the screen does.
        let edge = if round > 0.0 { 0.6 } else { 0.0 };
        if edge > 0.0 {
            self.fill(rect, round, paint(0.5, 0.5));
        }
        let rect = rect.shrink(edge);
        let round = (round * self.unit - edge).clamp(0.0, 0.5 * rect.width().min(rect.height()));
        let mut rows: Vec<f32> = (0..=down).map(|it| rect.top() + round + (rect.height() - 2.0 * round) * it as f32 / down as f32).collect();
        for step in 1..=8 {
            let off = round * (0.25 * TAU * step as f32 / 8.0).sin();
            rows.push(rect.top() + round - off);
            rows.push(rect.bottom() - round + off);
        }
        rows.sort_by(f32::total_cmp);
        let mut mesh = Mesh::default();
        for y in &rows {
            let off = (rect.top() + round - y).max(y - rect.bottom() + round).max(0.0);
            let inset = round - (round * round - off * off).max(0.0).sqrt();
            for step in 0..=across {
                let share = step as f32 / across as f32;
                let x = rect.left() + inset + (rect.width() - 2.0 * inset) * share;
                let colour = paint((x - rect.left()) / rect.width(), (y - rect.top()) / rect.height());
                mesh.colored_vertex(pos2(x, *y), colour);
            }
        }
        let wide = across as u32 + 1;
        for row in 0..rows.len() as u32 - 1 {
            for step in 0..across as u32 {
                let corner = row * wide + step;
                mesh.add_triangle(corner, corner + 1, corner + wide);
                mesh.add_triangle(corner + 1, corner + wide + 1, corner + wide);
            }
        }
        self.painter.add(mesh);
    }

    /// From the upper left to the lower right.
    pub fn gradient(&self, rect: Rect, round: f32, [from, to]: [Color32; 2]) {
        self.smooth(rect, round, [4, 6], |x, y| mixed(from, to, 0.25 * x + 0.75 * y));
    }

    /// A shape that one can see all of from its middle, filled and with a smooth edge.
    pub fn shape(&self, middle: Pos2, edge: &[Pos2], colour: Color32) {
        let mut mesh = Mesh::default();
        mesh.colored_vertex(middle, colour);
        edge.iter().for_each(|it| mesh.colored_vertex(*it, colour));
        let count = edge.len() as u32;
        (0..count).for_each(|it| mesh.add_triangle(0, 1 + it, 1 + (it + 1) % count));
        self.painter.add(mesh);
        self.painter.add(Shape::closed_line(edge.to_vec(), Stroke::new(1.0, colour)));
    }

    /// What lies between two lines that run beside each other, with smooth edges.
    pub fn band(&self, one: &[Pos2], other: &[Pos2], colour: Color32) {
        let mut mesh = Mesh::default();
        for (index, (a, b)) in one.iter().zip(other).enumerate() {
            mesh.colored_vertex(*a, colour);
            mesh.colored_vertex(*b, colour);
            if index > 0 {
                let first = 2 * (index as u32 - 1);
                mesh.add_triangle(first, first + 1, first + 2);
                mesh.add_triangle(first + 1, first + 3, first + 2);
            }
        }
        self.painter.add(mesh);
        let around = one.iter().chain(other.iter().rev()).copied().collect();
        self.painter.add(Shape::closed_line(around, Stroke::new(1.0, colour)));
    }

    /// The land below a line that rises and falls, from the left edge of a rectangle to its
    /// right one: `line` returns how far down it is, from 0 to 1.
    pub fn hills(&self, rect: Rect, colours: [Color32; 2], line: impl Fn(f32) -> f32) {
        const STEPS: u32 = 40;
        let (mut mesh, mut crest) = (Mesh::default(), Vec::new());
        for step in 0..=STEPS {
            let share = step as f32 / STEPS as f32;
            let top = pos2(rect.left() + share * rect.width(), rect.top() + line(share).clamp(0.0, 1.0) * rect.height());
            crest.push(top);
            mesh.colored_vertex(top, colours[0]);
            mesh.colored_vertex(pos2(top.x, rect.bottom()), colours[1]);
        }
        for step in 0..STEPS {
            mesh.add_triangle(2 * step, 2 * step + 2, 2 * step + 1);
            mesh.add_triangle(2 * step + 2, 2 * step + 3, 2 * step + 1);
        }
        self.painter.add(mesh);
        self.painter.add(Shape::line(crest, Stroke::new(1.0, colours[0])));
    }

    /// The first letter of a name in a circle.
    pub fn face(&self, middle: Pos2, name: &str, radius: f32) {
        // Everybody has a colour of their own that stays.
        const COLOURS: [[Color32; 2]; 6] = [
            [Color32::from_rgb(255, 150, 110), Color32::from_rgb(232, 88, 84)],
            [Color32::from_rgb(122, 190, 255), Color32::from_rgb(56, 118, 232)],
            [Color32::from_rgb(140, 218, 150), Color32::from_rgb(48, 160, 98)],
            [Color32::from_rgb(208, 164, 255), Color32::from_rgb(138, 88, 220)],
            [Color32::from_rgb(255, 206, 112), Color32::from_rgb(236, 148, 38)],
            [Color32::from_rgb(168, 176, 192), Color32::from_rgb(108, 116, 134)],
        ];
        let which = name.bytes().fold(7_usize, |sum, it| sum.wrapping_mul(31).wrapping_add(it.into())) % COLOURS.len();
        let rect = Rect::from_center_size(middle, Vec2::splat(2.0 * radius * self.unit));
        self.gradient(rect, radius, COLOURS[which]);
        let first: String = name.split_whitespace().filter_map(|it| it.chars().next()).take(2).collect();
        self.text(middle, Align2::CENTER_CENTER, &first, self.heavy(0.86 * radius), Color32::WHITE);
    }

    /// One of the small signs, around a middle and so large.
    pub fn sign(&self, sign: Sign, middle: Pos2, size: f32, colour: Color32) {
        let size = size * self.unit;
        let p = |x: f32, y: f32| middle + vec2(x, y) * size;
        let stroke = Stroke::new((0.11 * size).max(1.0), colour);
        let line = |points: Vec<Pos2>| {
            self.painter.add(Shape::line(points, stroke));
        };
        let bow = |x: f32, y: f32, radius: [f32; 2], from: f32, to: f32| -> Vec<Pos2> {
            let turn = |it: usize| (from + (to - from) * it as f32 / 14.0).to_radians();
            (0..=14).map(turn).map(|it| p(x + radius[0] * it.cos(), y + radius[1] * it.sin())).collect()
        };
        match sign {
            Sign::Onwards => line(vec![p(-0.18, -0.36), p(0.18, 0.0), p(-0.18, 0.36)]),
            Sign::Backwards => line(vec![p(0.18, -0.40), p(-0.22, 0.0), p(0.18, 0.40)]),
            Sign::Tick => line(vec![p(-0.34, 0.02), p(-0.10, 0.27), p(0.36, -0.28)]),
            Sign::Receiver | Sign::Call => {
                // A bow with two thick ends. Whoever calls holds it slanting, with its inside up.
                let turn = Rot2::from_angle(if sign == Sign::Call { -0.75 * PI } else { 0.0 });
                let lies = |x: f32, y: f32| middle + turn * vec2(x, y - 0.03) * size;
                let (mut out, mut inside) = (Vec::new(), Vec::new());
                for step in -14..=14 {
                    let along = step as f32 / 14.0;
                    let far = along.abs();
                    let end = ((far - 0.44) / 0.14).clamp(0.0, 1.0);
                    let end = end * end * (3.0 - 2.0 * end);
                    // Both ends are round.
                    let round = ((far - 0.86) / 0.14).max(0.0).powi(2);
                    let (x, y) = (0.45 * along, 0.20 * along * along - 0.10);
                    out.push(lies(x + 0.03 * along * end, y - 0.105 + 0.055 * round));
                    inside.push(lies(x - 0.02 * along * end, y + 0.065 + 0.150 * end - 0.065 * round));
                }
                self.band(&out, &inside, colour);
            }
            Sign::Bubble => {
                let rect = Rect::from_min_max(p(-0.46, -0.38), p(0.46, 0.24));
                self.painter.rect_filled(rect, 0.27 * size, colour);
                self.shape(p(-0.24, 0.20), &[p(-0.34, 0.12), p(-0.10, 0.18), p(-0.38, 0.44)], colour);
            }
            Sign::Bag => {
                self.shape(p(0.0, 0.14), &[p(-0.30, -0.14), p(0.30, -0.14), p(0.37, 0.42), p(-0.37, 0.42)], colour);
                line(bow(0.0, -0.14, [0.15, 0.25], 180.0, 360.0));
            }
            Sign::Home => {
                self.shape(p(0.0, -0.10), &[p(0.0, -0.44), p(0.44, -0.04), p(-0.44, -0.04)], colour);
                self.painter.rect_filled(Rect::from_min_max(p(-0.30, -0.08), p(-0.09, 0.38)), 0.03 * size, colour);
                self.painter.rect_filled(Rect::from_min_max(p(0.09, -0.08), p(0.30, 0.38)), 0.03 * size, colour);
                self.painter.rect_filled(Rect::from_min_max(p(-0.12, -0.08), p(0.12, 0.10)), 0.0, colour);
            }
            Sign::Person => {
                self.painter.circle_filled(p(0.0, -0.20), 0.21 * size, colour);
                self.shape(p(0.0, 0.38), &bow(0.0, 0.44, [0.38, 0.34], 180.0, 360.0), colour);
            }
            Sign::Pin => {
                let mut edge = bow(0.0, -0.12, [0.30, 0.30], 155.0, 385.0);
                edge.push(p(0.0, 0.48));
                self.shape(p(0.0, -0.05), &edge, colour);
                let hole = if colour == Color32::WHITE { RYDE } else { Color32::WHITE };
                self.painter.circle_filled(p(0.0, -0.12), 0.11 * size, hole);
            }
            Sign::Glass => {
                self.painter.circle_stroke(p(-0.08, -0.08), 0.28 * size, stroke);
                line(vec![p(0.14, 0.14), p(0.38, 0.38)]);
            }
            Sign::Grid => {
                for (x, y) in [(-0.21, -0.21), (0.21, -0.21), (-0.21, 0.21), (0.21, 0.21)] {
                    self.painter.rect_filled(Rect::from_center_size(p(x, y), Vec2::splat(0.34 * size)), 0.07 * size, colour);
                }
            }
            Sign::Play => self.shape(p(-0.04, 0.0), &[p(-0.26, -0.36), p(0.38, 0.0), p(-0.26, 0.36)], colour),
            Sign::Bell => {
                self.shape(p(0.0, 0.0), &[bow(0.0, -0.06, [0.27, 0.32], 180.0, 360.0), vec![p(0.38, 0.26), p(-0.38, 0.26)]].concat(), colour);
                self.painter.circle_filled(p(0.0, 0.36), 0.10 * size, colour);
            }
        }
    }
}
