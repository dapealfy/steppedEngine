//! Bengkel, the app of a workshop: his own cars and his bike with what can be done with each,
//! and below them the used ones that are for sale.

use egui::{Align2, Color32, Rect, Vec2, vec2};
use studio_play::owned::{BIKES, CARS};
use studio_play::phone::{Offer, Owned, far};
use studio_play::purse::written;

use super::pages::{View, WHITE, rgb};
use super::pen::{GLASS, GREEN, GREY, INK, Pen, RED};

/// The orange of its signboard.
const ORANGE: Color32 = rgb(236, 120, 24);

/// The colour of a car as a small plate with two wheels, or of a bike with one behind the other.
fn plate(pen: &Pen, middle: egui::Pos2, size: f32, paint: [u8; 3], bike: bool) {
    let side = size * pen.unit;
    let body = Rect::from_center_size(middle - vec2(0.0, 0.06 * side), vec2(if bike { 0.62 } else { 0.92 } * side, 0.40 * side));
    pen.fill(Rect::from_center_size(middle, Vec2::splat(1.15 * side)), 0.26 * size, rgb(232, 233, 238));
    pen.fill(body, 0.11 * size, rgb(paint[0], paint[1], paint[2]));
    if !bike {
        let roof = Rect::from_center_size(body.center_top() + vec2(-0.04 * side, -0.07 * side), vec2(0.46 * side, 0.24 * side));
        pen.fill(roof, 0.09 * size, rgb(paint[0], paint[1], paint[2]));
    }
    for wheel in [-1.0, 1.0] {
        let at = body.center_bottom() + vec2(wheel * if bike { 0.30 } else { 0.27 } * side, 0.02 * side);
        pen.painter.circle_filled(at, if bike { 0.15 } else { 0.115 } * side, rgb(34, 35, 40));
        pen.painter.circle_filled(at, 0.05 * side, rgb(190, 192, 198));
    }
}

fn about(it: &Owned) -> String {
    format!("Tank {:.0} % · {} away", 100.0 * it.fuel, far(it.metres))
}

impl View<'_> {
    /// What is his, and what he could buy.
    pub(super) fn bengkel(&self) {
        let pen = &self.pen;
        let facts = self.facts;
        pen.text(pen.at(18.0, 86.0), Align2::LEFT_CENTER, "Bengkel", pen.heavy(31.0), ORANGE);
        let has = format!("Cars {} of {CARS} · bike {} of {BIKES}", facts.garage[0], facts.garage[1]);
        pen.text(pen.at(19.0, 114.0), Align2::LEFT_CENTER, &has, pen.plain(13.5), GREY);
        let own = facts.vehicles.len();
        self.list(own + facts.offers.len(), 66.0, 130.0, |place, row| {
            self.row(place, row, ORANGE);
            let (name, bike, paint) = match place.checked_sub(own) {
                None => (&facts.vehicles[place].name, facts.vehicles[place].bike, facts.vehicles[place].paint),
                Some(it) => (&facts.offers[it].name, facts.offers[it].bike, facts.offers[it].paint),
            };
            plate(pen, row.left_center() + vec2(36.0, 0.0) * pen.unit, 38.0, paint, bike);
            pen.cut(row.left_center() + vec2(70.0, -10.0) * pen.unit, Align2::LEFT_CENTER, name, pen.heavy(17.5), INK, 205.0);
            match place.checked_sub(own) {
                None => {
                    let it = &facts.vehicles[place];
                    let colour = if it.mends.is_some() || it.fuel < 0.12 { RED } else { GREY };
                    pen.cut(row.left_center() + vec2(70.0, 12.0) * pen.unit, Align2::LEFT_CENTER, &about(it), pen.plain(13.5), colour, 205.0);
                }
                Some(it) => {
                    let words = format!("Used · {}", written(facts.offers[it].rusos));
                    pen.cut(row.left_center() + vec2(70.0, 12.0) * pen.unit, Align2::LEFT_CENTER, &words, pen.plain(13.5), ORANGE, 205.0);
                }
            }
        });
    }

    /// The rows of buttons below a car, and what the workshop said last.
    fn deals(&self, top: f32, rows: &[(&str, String, Color32)]) {
        let pen = &self.pen;
        for (place, (words, costs, colour)) in rows.iter().enumerate() {
            let card = pen.rect(18.0, top + 58.0 * place as f32, GLASS.x - 36.0, 50.0);
            let chosen = self.is_chosen(place);
            pen.fill(card, 15.0, if chosen { *colour } else { WHITE });
            if chosen {
                self.choice(card, 15.0, *colour);
            }
            let ink = if chosen { WHITE } else { INK };
            pen.text(card.left_center() + vec2(16.0, 0.0) * pen.unit, Align2::LEFT_CENTER, words, pen.heavy(16.0), ink);
            pen.text(card.right_center() - vec2(16.0, 0.0) * pen.unit, Align2::RIGHT_CENTER, costs, pen.plain(15.0), if chosen { WHITE } else { GREY });
        }
        let below = top + 58.0 * rows.len() as f32 + 8.0;
        pen.lines(pen.at(20.0, below), &self.facts.answer, pen.plain(13.5), GREY, 260.0);
    }

    fn head(&self, name: &str, about: &str, paint: [u8; 3], bike: bool) {
        let pen = &self.pen;
        self.back("Bengkel", ORANGE);
        plate(pen, pen.at(150.0, 158.0), 92.0, paint, bike);
        pen.cut(pen.at(150.0, 238.0), Align2::CENTER_CENTER, name, pen.heavy(24.0), INK, 270.0);
        pen.text(pen.at(150.0, 264.0), Align2::CENTER_CENTER, about, pen.plain(14.5), GREY);
    }

    /// One of his own.
    pub(super) fn vehicle(&self, which: usize) {
        let Some(it) = self.facts.vehicles.get(which) else { return };
        self.head(&it.name, &about(it), it.paint, it.bike);
        let costs = |it: Option<i64>, none: &str| it.map_or_else(|| none.to_owned(), written);
        self.deals(290.0, &[
            ("Bring it here", written(it.tow), ORANGE),
            ("Mend it", costs(it.mends, "nothing to mend"), ORANGE),
            ("Fill the tank", costs(it.fills, "it is full"), ORANGE),
            ("Sell it", format!("you get {}", written(it.sells)), RED),
        ]);
    }

    /// One that is for sale.
    pub(super) fn offer(&self, which: usize) {
        let Some(Offer { name, bike, rusos, paint }) = self.facts.offers.get(which) else { return };
        let [cars, bikes] = self.facts.garage;
        let room = if *bike { format!("You have {bikes} of {BIKES} bike.") } else { format!("You have {cars} of {CARS} cars.") };
        self.head(name, &room, *paint, *bike);
        self.deals(300.0, &[("Buy it used", written(*rusos), GREEN)]);
    }
}
