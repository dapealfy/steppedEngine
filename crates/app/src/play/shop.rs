//! The screen on which he chooses what the gun dealer sells him: one weapon, very large, in a soft light in front of
//! the dark, or on the other tab a box of rounds for one. The tabs are at the upper left, with what sort of weapon it is
//! below them, what it costs is at the lower left, and what it can do at the lower right.

use std::collections::HashMap;

use egui::epaint::StrokeKind;
use egui::{Align2, Color32, ColorImage, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2};
use studio_assets::Image;
use studio_play::arms::{Arm, Class, Facts, Lack, Shelf, Tab};
use studio_play::purse::written;

use super::banner::{self, Blurred};
use super::{hint, purse};
use crate::ui::{bold, poster};

macro_rules! picture {
    ($name:literal) => {
        include_bytes!(concat!("../../../../assets/shop/", $name, ".png"))
    };
}

/// How far everything stays from the edges of the window, which is 900 of these units high.
const EDGE: Vec2 = vec2(56.0, 44.0);
/// How wide the card with what it can do is, and how high the strip with its name and each of its lines are.
const CARD: f32 = 344.0;
const HEAD: f32 = 56.0;
const LINE: f32 = 35.0;
/// Seconds in which the screen comes, and in which one weapon goes and the next one comes.
const COMES: f32 = 0.24;
const TURNS: f32 = 0.34;
/// So many units a weapon comes from the side.
const ASIDE: f32 = 190.0;

const WHITE: Color32 = Color32::from_rgb(246, 246, 244);
const GREY: Color32 = Color32::from_rgb(150, 151, 156);
const DEAR: Color32 = Color32::from_rgb(255, 138, 122);
const GAIN: Color32 = Color32::from_rgb(150, 220, 160);
/// How bright the world behind it still is, and what lies over that.
const WORLD: Color32 = Color32::from_gray(70);
const VEIL: Color32 = Color32::from_rgba_unmultiplied_const(6, 7, 10, 196);

/// How much of the window a weapon fills at most, or a box of rounds, as shares of how wide and how high that is.
fn room(tab: Tab, arm: Arm) -> Vec2 {
    if tab == Tab::Ammo {
        return vec2(0.46, 0.56);
    }
    match arm {
        Arm::Kancil => vec2(0.52, 0.60),
        Arm::Cakar => vec2(0.60, 0.70),
        Arm::Badak => vec2(0.62, 0.68),
        Arm::Banteng => vec2(0.80, 0.60),
        Arm::Nanas => vec2(0.60, 0.64),
    }
}

/// Without a jolt at either end.
fn eased(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

fn file(tab: Tab, arm: Arm) -> &'static [u8] {
    match (tab, arm) {
        (_, Arm::Nanas) => picture!("nanas"),
        (Tab::Weapons, Arm::Kancil) => picture!("kancil"),
        (Tab::Weapons, Arm::Cakar) => picture!("cakar"),
        (Tab::Weapons, Arm::Badak) => picture!("badak"),
        (Tab::Weapons, Arm::Banteng) => picture!("longgun"),
        (Tab::Ammo, Arm::Kancil) => picture!("rounds38"),
        (Tab::Ammo, Arm::Cakar) => picture!("rounds9"),
        (Tab::Ammo, Arm::Badak) => picture!("rounds45"),
        (Tab::Ammo, Arm::Banteng) => picture!("shells12"),
    }
}

/// What it can do, and what that is called.
fn abilities(facts: &Facts) -> [(&'static str, f32); 4] {
    [("DAMAGE", facts.damage), ("ACCURACY", facts.accuracy), ("HANDLING", facts.handling), ("RANGE", facts.range)]
}

/// What stands at the lower left below what one buys: whether he has it, or what he has of it.
fn owned(shelf: &Shelf) -> String {
    let (facts, stock) = (shelf.arm.facts(), shelf.stock);
    let full = if shelf.lacks == Some(Lack::Room) { ". You can't carry more" } else { "" };
    match shelf.tab {
        Tab::Ammo if shelf.lacks == Some(Lack::Weapon) => format!("For the {}, which you don't have", facts.name),
        Tab::Ammo => format!("For the {}{full}", facts.name),
        Tab::Weapons if !stock.owned => "Not owned".to_owned(),
        Tab::Weapons if facts.class == Class::Grenade => format!("Owned: {}{full}", stock.spare),
        Tab::Weapons => "Owned".to_owned(),
    }
}

/// One line of the card at the lower right: what it is called, how full its bar is and was on the one before, from 0 to
/// 1, what stands behind it, and how full the bar would be without what is different about it.
struct Row {
    label: &'static str,
    now: f32,
    old: f32,
    tells: String,
    against: Option<f32>,
}

/// What a weapon can do, beside the one that he would hold instead, or how many rounds he has for it, and would have.
fn rows(shelf: &Shelf) -> Vec<Row> {
    let facts = shelf.arm.facts();
    if shelf.tab == Tab::Ammo {
        let (stock, gets) = (shelf.stock, if shelf.lacks.is_none() { facts.box_of.0 } else { 0 });
        let will = (stock.spare + gets).min(facts.most);
        let part = |of: u32, all: u32| of as f32 / all.max(1) as f32;
        let loaded = part(stock.loaded, facts.holds);
        return vec![
            Row { label: "LOADED", now: loaded, old: loaded, tells: format!("{} / {}", stock.loaded, facts.holds), against: None },
            Row { label: "IN YOUR BAG", now: part(will, facts.most), old: part(will, facts.most), tells: format!("{} / {}", stock.spare, facts.most), against: Some(part(stock.spare, facts.most)) },
        ];
    }
    let before = shelf.before.filter(|it| it.0 == Tab::Weapons).map_or(facts, |it| it.1.facts());
    let against = shelf.against.map(|it| abilities(&it.facts()));
    let all = abilities(&facts).into_iter().zip(abilities(&before)).enumerate();
    all.map(|(row, ((label, now), (_, old)))| Row { label, now: now / 10.0, old: old / 10.0, tells: format!("{now:.1}"), against: against.map(|it| it[row].1 / 10.0) }).collect()
}

/// The screen, with the pictures that it has loaded.
#[derive(Default)]
pub struct Shop {
    pictures: HashMap<(Tab, Arm), TextureHandle>,
}

impl Shop {
    fn picture(&mut self, ctx: &Context, tab: Tab, arm: Arm) -> TextureHandle {
        let load = || {
            let image = Image::decode(file(tab, arm)).expect("a PNG file");
            let size = [image.width, image.height].map(|it| it as usize);
            ctx.load_texture(format!("{tab:?} {arm:?}"), ColorImage::from_rgba_unmultiplied(size, bytemuck::cast_slice(&image.pixels)), TextureOptions::LINEAR)
        };
        self.pictures.entry((tab, arm)).or_insert_with(load).clone()
    }

    pub fn draw(&mut self, ui: &Ui, shelf: &Shelf, blurred: Option<Blurred>) {
        let (whole, mut painter) = (ui.max_rect(), ui.painter().clone());
        painter.multiply_opacity(eased(shelf.since / COMES));
        let unit = banner::unit(whole.height());
        let pen = Pen { painter: &painter, unit, room: whole.shrink2(EDGE * unit) };
        pen.ground(whole, blurred);
        let since = shelf.before.map_or(TURNS, |it| it.3);
        let turned = eased(since / TURNS);
        // It hangs there and hardly moves.
        let sways = vec2((0.7 * shelf.since).sin() * 4.0, (1.1 * shelf.since).sin() * 2.5) * unit;
        if let Some((tab, arm, side, _)) = shelf.before.filter(|_| turned < 1.0) {
            let picture = self.picture(ui.ctx(), tab, arm);
            pen.weapon(whole, room(tab, arm), &picture, sways - vec2(side * ASIDE * unit * turned, 0.0), 1.0 - 1.6 * turned);
        }
        let from = shelf.before.map_or(0.0, |it| it.2 * ASIDE * unit * (1.0 - turned));
        let picture = self.picture(ui.ctx(), shelf.tab, shelf.arm);
        pen.weapon(whole, room(shelf.tab, shelf.arm), &picture, sways + vec2(from, 0.0), 1.6 * turned - 0.6);
        pen.fades(whole);
        pen.title(shelf);
        pen.price(shelf);
        pen.card(shelf, turned);
        pen.keys(shelf);
    }
}

/// Draws the parts of it.
struct Pen<'a> {
    painter: &'a Painter,
    unit: f32,
    /// What is left of the window inside of its edges.
    room: Rect,
}

impl Pen<'_> {
    /// The world behind it, nearly black, with a little light from above in the middle.
    fn ground(&self, whole: Rect, blurred: Option<Blurred>) {
        self.painter.rect_filled(whole, 0.0, Color32::BLACK);
        banner::behind(self.painter, whole, WORLD, blurred);
        self.painter.rect_filled(whole, 0.0, VEIL);
        let (middle, reach) = (pos2(whole.center().x, whole.top() + 0.36 * whole.height()), vec2(0.52 * whole.width(), 0.62 * whole.height()));
        let mut mesh = Mesh::default();
        mesh.colored_vertex(middle, Color32::from_rgba_unmultiplied(196, 206, 222, 26));
        const PARTS: u32 = 48;
        for ring in 1..=3 {
            let far = ring as f32 / 3.0;
            let light = Color32::from_rgba_unmultiplied(196, 206, 222, (26.0 * (1.0 - far).powi(2)) as u8);
            for part in 0..PARTS {
                mesh.colored_vertex(middle + reach * far * Vec2::angled(std::f32::consts::TAU * part as f32 / PARTS as f32), light);
            }
        }
        for part in 0..PARTS {
            let next = (part + 1) % PARTS;
            mesh.add_triangle(0, 1 + part, 1 + next);
            for ring in 0..2 {
                let [a, b] = [1 + ring * PARTS, 1 + (ring + 1) * PARTS];
                mesh.add_triangle(a + part, b + part, b + next);
                mesh.add_triangle(a + part, b + next, a + next);
            }
        }
        self.painter.add(Shape::mesh(mesh));
    }

    /// One weapon or box in the middle, or so far beside that, no larger than that share of the window, of which one
    /// sees so much.
    fn weapon(&self, whole: Rect, fills: Vec2, picture: &TextureHandle, aside: Vec2, share: f32) {
        let (size, most) = (picture.resolution_vec2(), fills * whole.size());
        let size = size * (most.x / size.x).min(most.y / size.y);
        let middle = pos2(whole.center().x, whole.top() + 0.455 * whole.height());
        let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        self.painter.image(picture.id(), Rect::from_center_size(middle + aside, size), all, Color32::WHITE.gamma_multiply(share.clamp(0.0, 1.0)));
    }

    /// The light does not reach the lower part of the window, nor its upper edge.
    fn fades(&self, whole: Rect) {
        let dark = |alpha: u8| Color32::from_rgba_unmultiplied(4, 5, 7, alpha);
        let mut mesh = Mesh::default();
        for (row, (down, alpha)) in [(0.0, 120), (0.16, 0), (0.50, 0), (0.74, 120), (1.0, 226)].into_iter().enumerate() {
            let y = whole.top() + down * whole.height();
            [whole.left(), whole.right()].into_iter().for_each(|x| mesh.colored_vertex(pos2(x, y), dark(alpha)));
            if row > 0 {
                let last = 2 * row as u32;
                mesh.add_triangle(last - 2, last - 1, last + 1);
                mesh.add_triangle(last - 2, last + 1, last);
            }
        }
        self.painter.add(Shape::mesh(mesh));
    }

    /// The tabs with the key for them, what sort of weapon it is or which rounds these are, and what he has.
    fn title(&self, shelf: &Shelf) {
        let (unit, corner) = (self.unit, self.room.min);
        let mut left = corner.x;
        for tab in Tab::ALL {
            let here = tab == shelf.tab;
            let words = if tab == Tab::Weapons { "WEAPONS" } else { "AMMO" };
            let there = self.painter.text(pos2(left, corner.y), Align2::LEFT_TOP, words, bold(21.0 * unit), if here { WHITE } else { GREY });
            if here {
                let line = Rect::from_min_size(there.left_bottom() + vec2(0.0, 4.0 * unit), vec2(there.width(), 3.0 * unit));
                self.painter.rect_filled(line, 0.0, WHITE);
            }
            left = there.right() + 26.0 * unit;
        }
        hint::centred(self.painter, pos2(left + 6.0 * unit, corner.y + 12.0 * unit), hint::keyed("[Q]", &bold(16.0 * unit), WHITE));
        let kind = if shelf.tab == Tab::Ammo { shelf.arm.facts().rounds } else { shelf.arm.class().title() };
        self.painter.text(corner + vec2(0.0, 42.0) * unit, Align2::LEFT_TOP, kind.to_uppercase(), poster(58.0 * unit), WHITE);
        let has = self.painter.layout_no_wrap(written(shelf.rusos), bold(27.0 * unit), WHITE);
        let at = self.room.right_top() + vec2(-has.size().x, 6.0 * unit);
        purse::coin(self.painter, at + vec2(-24.0 * unit, 0.5 * has.size().y), 13.0 * unit);
        self.painter.galley(at, has, WHITE);
    }

    /// What the key buys, for how much, and whether he has it.
    fn price(&self, shelf: &Shelf) {
        let (unit, corner) = (self.unit, self.room.left_bottom());
        let at = |up: f32| corner - vec2(0.0, up * unit);
        self.painter.text(at(0.0), Align2::LEFT_BOTTOM, owned(shelf), egui::FontId::proportional(17.0 * unit), GREY);
        let line = Rect::from_min_size(at(33.0), vec2(300.0 * unit, unit.max(1.0)));
        self.painter.rect_filled(line, 0.0, Color32::from_white_alpha(70));
        self.painter.text(at(40.0), Align2::LEFT_BOTTOM, shelf.what.to_uppercase(), poster(31.0 * unit), WHITE);
        if shelf.lacks != Some(Lack::Has) {
            let ink = match shelf.lacks {
                Some(_) => GREY,
                None if shelf.price > shelf.rusos => DEAR,
                None => WHITE,
            };
            purse::coin(self.painter, at(99.0) + vec2(17.0 * unit, 0.0), 16.0 * unit);
            self.painter.text(at(100.0) + vec2(44.0 * unit, 0.0), Align2::LEFT_CENTER, written(shelf.price), bold(43.0 * unit), ink);
        }
    }

    /// The card with its name and what it can do, or how many rounds he has. The part of a bar that it has more or less
    /// of than the weapon that he would hold instead has another colour, and so has what a box adds.
    fn card(&self, shelf: &Shelf, turned: f32) {
        let (unit, facts, rows) = (self.unit, shelf.arm.facts(), rows(shelf));
        let size = vec2(CARD, HEAD + rows.len() as f32 * LINE + 20.0) * unit;
        let rect = Rect::from_min_size(self.room.right_bottom() - size - vec2(0.0, 46.0 * unit), size);
        let round = CornerRadius::from(3.0 * unit);
        self.painter.rect_filled(rect, round, Color32::from_rgba_unmultiplied(12, 13, 17, 176));
        let head = Rect::from_min_size(rect.min, vec2(size.x, HEAD * unit));
        self.painter.rect_filled(head, round, Color32::from_white_alpha(17));
        self.painter.rect_stroke(rect, round, Stroke::new(unit.max(1.0), Color32::from_white_alpha(20)), StrokeKind::Inside);
        let left = head.left() + 18.0 * unit;
        self.painter.text(pos2(left, head.center().y - 1.0 * unit), Align2::LEFT_BOTTOM, facts.name.to_uppercase(), bold(18.5 * unit), WHITE);
        self.painter.text(pos2(left, head.center().y + 2.0 * unit), Align2::LEFT_TOP, facts.kind.to_uppercase(), bold(12.5 * unit), GREY);
        self.emblem(shelf.arm, head.right_center() - vec2(36.0 * unit, 0.0), 18.0 * unit);
        for (row, it) in rows.iter().enumerate() {
            let y = head.bottom() + (10.0 + LINE * (row as f32 + 0.5)) * unit;
            self.painter.text(pos2(left, y), Align2::LEFT_CENTER, it.label, bold(13.5 * unit), Color32::from_rgb(198, 199, 203));
            self.painter.text(pos2(rect.right() - 18.0 * unit, y), Align2::RIGHT_CENTER, &it.tells, bold(17.0 * unit), WHITE);
            // Two numbers need more room than one.
            let ends = if shelf.tab == Tab::Ammo { 92.0 } else { 62.0 };
            let bar = Rect::from_min_max(pos2(left + 104.0 * unit, y - 2.6 * unit), pos2(rect.right() - ends * unit, y + 2.6 * unit));
            let part = |from: f32, to: f32, ink: Color32| {
                let x = |share: f32| bar.left() + bar.width() * share.clamp(0.0, 1.0);
                self.painter.rect_filled(Rect::from_min_max(pos2(x(from), bar.top()), pos2(x(to), bar.bottom())), 0.0, ink);
            };
            part(0.0, 1.0, Color32::from_white_alpha(38));
            let shown = it.old + (it.now - it.old) * turned;
            part(0.0, shown, WHITE);
            if let Some(other) = it.against.filter(|_| turned >= 1.0) {
                part(other.min(shown), other.max(shown), if shown > other { GAIN } else { DEAR.gamma_multiply(0.62) });
            }
        }
    }

    /// The sign of a weapon: ears, claws, a horn, two of them, or the crown of a pineapple.
    fn emblem(&self, arm: Arm, middle: Pos2, size: f32) {
        let ink = Color32::from_white_alpha(150);
        let leaf = |from: Vec2, to: Vec2, wide: f32| {
            let along = to - from;
            // Around it clockwise, as they have to be for smooth edges.
            let side = vec2(along.y, -along.x).normalized() * wide;
            let points = [0.0, 0.25, 0.5, 0.75, 1.0_f32].map(|it| (from + along * it, (it * std::f32::consts::PI).sin().powf(0.8)));
            let there = points.iter().map(|(at, wide)| *at + side * *wide);
            let back = points[1..4].iter().rev().map(|(at, wide)| *at - side * *wide);
            let line: Vec<Pos2> = there.chain(back).map(|it| middle + it * size).collect();
            self.painter.add(Shape::convex_polygon(line, ink, Stroke::NONE));
        };
        match arm {
            Arm::Kancil => {
                [-1.0, 1.0].into_iter().for_each(|side| leaf(vec2(0.22 * side, 0.25), vec2(0.86 * side, -0.86), 0.24));
                leaf(vec2(0.0, -0.05), vec2(0.0, 1.0), 0.32);
            }
            Arm::Cakar => [-0.55, 0.0, 0.55].into_iter().for_each(|x| leaf(vec2(x + 0.28, -0.95), vec2(x - 0.28, 0.95), 0.12)),
            Arm::Badak => {
                leaf(vec2(-0.75, 0.80), vec2(0.75, -0.95), 0.30);
                leaf(vec2(0.05, 0.85), vec2(0.80, 0.05), 0.17);
            }
            Arm::Banteng => {
                for side in [-1.0, 1.0] {
                    leaf(vec2(0.10 * side, 0.45), vec2(0.95 * side, 0.10), 0.20);
                    leaf(vec2(0.82 * side, 0.30), vec2(0.74 * side, -0.85), 0.14);
                }
            }
            Arm::Nanas => {
                leaf(vec2(0.0, -0.25), vec2(0.0, 1.0), 0.50);
                [(-0.55, -0.80), (0.0, -1.0), (0.55, -0.80)].into_iter().for_each(|(x, y)| leaf(vec2(0.4 * x, -0.22), vec2(x, y), 0.13));
            }
        }
    }

    /// What the keys do, which of the weapons this is, and what has come of the last thing that he wanted.
    fn keys(&self, shelf: &Shelf) {
        let unit = self.unit;
        let words = match (shelf.lacks, shelf.tab) {
            (Some(_), _) => "Back [Esc]",
            (None, Tab::Weapons) => "Buy [E|A]     Back [Esc]",
            (None, Tab::Ammo) => "Buy a box [E|A]     Back [Esc]",
        };
        let galley = self.painter.layout_job(hint::keyed(words, &bold(17.0 * unit), WHITE));
        self.painter.galley(self.room.right_bottom() - galley.mesh_bounds.max.to_vec2(), galley, WHITE);

        let middle = pos2(self.room.center().x, self.room.bottom() - 10.0 * unit);
        let all = shelf.tab.arms();
        let many = all.len();
        for (place, arm) in all.iter().enumerate() {
            let at = middle + vec2((place as f32 - 0.5 * (many - 1) as f32) * 34.0 * unit, 0.0);
            let ink = if *arm == shelf.arm { WHITE } else { Color32::from_white_alpha(58) };
            self.painter.rect_filled(Rect::from_center_size(at, vec2(26.0, 3.0) * unit), 0.0, ink);
        }
        for (side, key) in [(-1.0, "[A|←]"), (1.0, "[D|→]")] {
            hint::centred(self.painter, middle + vec2(side * 17.0 * (many as f32 + 1.6) * unit, 0.0), hint::keyed(key, &bold(16.0 * unit), WHITE));
        }
        if let Some((words, good, since)) = shelf.says {
            let share = eased(since / 0.12) * eased((2.6 - since) / 0.4);
            let mut job = hint::keyed(words, &bold(19.0 * unit), if good { WHITE } else { DEAR });
            job.sections.iter_mut().for_each(|it| it.format.color = it.format.color.gamma_multiply(share));
            for section in job.sections.iter_mut().filter(|it| it.format.background != Color32::TRANSPARENT) {
                section.format.background = section.format.background.gamma_multiply(share);
            }
            hint::centred(self.painter, middle - vec2(0.0, 40.0 * unit), job);
        }
    }
}

#[cfg(test)]
mod tests {
    use studio_play::arms::Stock;

    use super::*;

    fn shelf<'a>(tab: Tab, arm: Arm, stock: Stock, lacks: Option<Lack>) -> Shelf<'a> {
        Shelf { tab, arm, since: 1.0, before: None, stock, against: None, what: String::new(), price: 0, lacks, rusos: 0, says: None }
    }

    #[test]
    fn everything_that_one_can_buy_has_a_picture_without_a_ground() {
        for (tab, arm) in Tab::ALL.into_iter().flat_map(|tab| tab.arms().iter().map(move |arm| (tab, *arm))) {
            let image = Image::decode(file(tab, arm)).unwrap();
            assert!(image.width > 600 && image.pixels.iter().any(|it| it[3] == 0) && image.pixels.iter().any(|it| it[3] == 255), "{tab:?} {arm:?}");
            // No two of them are the same.
            let same = tab.arms().iter().filter(|it| file(tab, **it) == file(tab, arm)).count();
            assert_eq!(same, 1, "{tab:?} {arm:?}");
        }
    }

    #[test]
    fn it_says_what_he_has() {
        let none = Stock::default();
        assert_eq!(owned(&shelf(Tab::Weapons, Arm::Cakar, none, None)), "Not owned");
        assert_eq!(owned(&shelf(Tab::Ammo, Arm::Cakar, none, Some(Lack::Weapon))), "For the Cakar 9, which you don't have");
        let some = Stock { owned: true, loaded: 15, spare: 30 };
        assert_eq!(owned(&shelf(Tab::Weapons, Arm::Cakar, some, Some(Lack::Has))), "Owned");
        let full = Stock { owned: true, loaded: 0, spare: 9 };
        assert_eq!(owned(&shelf(Tab::Weapons, Arm::Nanas, full, Some(Lack::Room))), "Owned: 9. You can't carry more");
        // The green part of the bar is what a box adds.
        let bag = &rows(&shelf(Tab::Ammo, Arm::Cakar, some, None))[1];
        assert!((bag.now - 60.0 / 180.0).abs() < 1e-5 && bag.against.is_some_and(|it| (it - 30.0 / 180.0).abs() < 1e-5) && bag.tells == "30 / 180");
        assert_eq!(rows(&shelf(Tab::Weapons, Arm::Cakar, none, None)).len(), 4);
    }
}
