//! Bengkel, the app of a workshop: his own cars and his bike with what can be done with each,
//! and below them the used ones that are for sale. Each of them shows as it really looks, from
//! its side.

use egui::{Align2, Color32, Rect, pos2, vec2};
use studio_play::owned::{BIKES, CARS};
use studio_play::phone::{Offer, Owned, far};
use studio_play::purse::written;

use super::pages::{View, WHITE, rgb};
use super::pen::{FOOT, GLASS, GREEN, GREY, INK, Pen, RED};

/// The orange of its signboard.
const ORANGE: Color32 = rgb(236, 120, 24);
/// What pictures lie on, and the green of what is his.
const CARD: Color32 = rgb(232, 233, 238);
const OWN: Color32 = rgb(36, 150, 72);
/// How high a row of its list is, and how wide and high the card with the picture in it.
const ROW: f32 = 72.0;
const SMALL: [f32; 2] = [96.0, 54.0];

/// Something that has no picture: its colour as a small plate with two wheels, or of a bike
/// with one behind the other.
fn drawn(pen: &Pen, card: Rect, paint: [u8; 3], bike: bool) {
    let side = 0.8 * card.height();
    let body = Rect::from_center_size(card.center() - vec2(0.0, 0.06 * side), vec2(if bike { 0.62 } else { 0.92 } * side, 0.40 * side));
    let colour = rgb(paint[0], paint[1], paint[2]);
    pen.painter.rect_filled(body, 0.12 * side, colour);
    if !bike {
        let roof = Rect::from_center_size(body.center_top() + vec2(-0.04 * side, -0.07 * side), vec2(0.46 * side, 0.24 * side));
        pen.painter.rect_filled(roof, 0.10 * side, colour);
    }
    for wheel in [-1.0, 1.0] {
        let at = body.center_bottom() + vec2(wheel * if bike { 0.30 } else { 0.27 } * side, 0.02 * side);
        pen.painter.circle_filled(at, if bike { 0.15 } else { 0.115 } * side, rgb(34, 35, 40));
        pen.painter.circle_filled(at, 0.05 * side, rgb(190, 192, 198));
    }
}

/// Closer than this, in metres, it stands where he is.
const HERE: f32 = 14.0;

fn about(it: &Owned) -> String {
    let where_it_is = if it.metres < HERE { "beside you".to_owned() } else { format!("{} away", far(it.metres)) };
    format!("Tank {:.0} % · {where_it_is}", 100.0 * it.fuel)
}

impl View<'_> {
    /// A pale card with one of them on it, as large as fits.
    fn portrait(&self, card: Rect, name: &str, paint: [u8; 3], bike: bool) {
        let pen = &self.pen;
        pen.painter.rect_filled(card, 0.2 * card.height(), CARD);
        // Its pictures are twice as wide as high, and it stands on their lower edge.
        let wide = (0.92 * card.width()).min(1.76 * card.height());
        let place = Rect::from_center_size(card.center() + vec2(0.0, 0.03 * card.height()), vec2(wide, 0.5 * wide));
        match self.plates.of(name, paint, wide * pen.painter.pixels_per_point()) {
            Some(picture) => {
                pen.painter.image(picture.id(), place, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), WHITE);
            }
            None => drawn(pen, card, paint, bike),
        }
    }

    /// What the workshop said last, at the foot of the page.
    fn said(&self, top: f32) {
        let (pen, facts) = (&self.pen, self.facts);
        if facts.answer.is_empty() {
            return;
        }
        let colour = if facts.refused { RED } else { OWN };
        let galley = pen.galley(&facts.answer, pen.heavy(14.0), colour, GLASS.x - 64.0);
        let card = Rect::from_min_size(pen.at(18.0, top), vec2((GLASS.x - 36.0) * pen.unit, galley.size().y + 20.0 * pen.unit));
        pen.fill(card, 14.0, colour.gamma_multiply(0.12));
        pen.painter.galley(card.min + vec2(14.0, 10.0) * pen.unit, galley, colour);
    }

    /// What is his, and what he could buy.
    pub(super) fn bengkel(&self) {
        let pen = &self.pen;
        let facts = self.facts;
        pen.text(pen.at(18.0, 86.0), Align2::LEFT_CENTER, "Bengkel", pen.heavy(31.0), ORANGE);
        let has = format!("Cars {} of {CARS} · bike {} of {BIKES}", facts.garage[0], facts.garage[1]);
        pen.text(pen.at(19.0, 114.0), Align2::LEFT_CENTER, &has, pen.plain(13.5), GREY);
        let own = facts.vehicles.len();
        self.list(own + facts.offers.len(), ROW, 130.0, |place, row| {
            self.row(place, row, ORANGE);
            let (name, bike, paint) = match place.checked_sub(own) {
                None => (&facts.vehicles[place].name, facts.vehicles[place].bike, facts.vehicles[place].paint),
                Some(it) => (&facts.offers[it].name, facts.offers[it].bike, facts.offers[it].paint),
            };
            let card = Rect::from_center_size(row.left_center() + vec2(8.0 + 0.5 * SMALL[0], 0.0) * pen.unit, vec2(SMALL[0], SMALL[1]) * pen.unit);
            self.portrait(card, name, paint, bike);
            let words = row.left_center() + vec2(16.0 + SMALL[0], 0.0) * pen.unit;
            let wide = GLASS.x - 16.0 - 26.0 - SMALL[0];
            pen.cut(words - vec2(0.0, 11.0) * pen.unit, Align2::LEFT_CENTER, name, pen.heavy(16.0), INK, wide);
            match place.checked_sub(own) {
                None => {
                    let it = &facts.vehicles[place];
                    let colour = if it.mends.is_some() || it.fuel < 0.12 { RED } else { GREY };
                    pen.cut(words + vec2(0.0, 9.0) * pen.unit, Align2::LEFT_CENTER, &about(it), pen.plain(12.5), colour, wide);
                    pen.text(words + vec2(0.0, 25.0) * pen.unit, Align2::LEFT_CENTER, "Yours", pen.heavy(11.5), OWN);
                }
                Some(it) => {
                    let costs = facts.offers[it].rusos;
                    let colour = if costs > facts.rusos { GREY } else { ORANGE };
                    pen.cut(words + vec2(0.0, 11.0) * pen.unit, Align2::LEFT_CENTER, &format!("Used · {}", written(costs)), pen.plain(13.5), colour, wide);
                }
            }
        });
        self.said(FOOT - 84.0);
    }

    /// The rows of buttons below a car. Whatever cannot be done now is pale.
    fn deals(&self, top: f32, rows: &[(&str, String, Color32, bool)]) {
        let pen = &self.pen;
        for (place, (words, costs, colour, can)) in rows.iter().enumerate() {
            let card = pen.rect(18.0, top + 56.0 * place as f32, GLASS.x - 36.0, 48.0);
            let chosen = self.is_chosen(place);
            let colour = if *can { *colour } else { GREY };
            pen.fill(card, 15.0, if chosen { colour } else { WHITE });
            if chosen {
                self.choice(card, 15.0, colour);
            }
            let ink = match (chosen, can) {
                (true, _) => WHITE,
                (false, true) => INK,
                (false, false) => GREY,
            };
            pen.text(card.left_center() + vec2(16.0, 0.0) * pen.unit, Align2::LEFT_CENTER, words, pen.heavy(16.0), ink);
            pen.text(card.right_center() - vec2(16.0, 0.0) * pen.unit, Align2::RIGHT_CENTER, costs, pen.plain(15.0), if chosen { WHITE } else { GREY });
        }
        self.said(top + 56.0 * rows.len() as f32 + 4.0);
    }

    fn head(&self, name: &str, about: &str, paint: [u8; 3], bike: bool) {
        let pen = &self.pen;
        self.back("Bengkel", ORANGE);
        self.portrait(pen.rect(30.0, 88.0, GLASS.x - 60.0, 124.0), name, paint, bike);
        pen.cut(pen.at(150.0, 236.0), Align2::CENTER_CENTER, name, pen.heavy(23.0), INK, 270.0);
        pen.text(pen.at(150.0, 261.0), Align2::CENTER_CENTER, about, pen.plain(14.0), GREY);
    }

    /// One of his own.
    pub(super) fn vehicle(&self, which: usize) {
        let Some(it) = self.facts.vehicles.get(which) else { return };
        self.head(&it.name, &about(it), it.paint, it.bike);
        let has = self.facts.rusos;
        let costs = |it: Option<i64>, none: &str| it.map_or_else(|| none.to_owned(), written);
        let can = |it: Option<i64>| it.is_some_and(|it| it <= has);
        let mut rows = vec![
            ("Bring it here", written(it.tow), ORANGE, it.tow <= has),
            ("Mend it", costs(it.mends, "nothing to mend"), ORANGE, can(it.mends)),
            ("Fill the tank", costs(it.fills, "it is full"), ORANGE, can(it.fills)),
        ];
        if let Some(gets) = it.sells {
            rows.push(("Sell it", format!("you get {}", written(gets)), RED, true));
        }
        self.deals(284.0, &rows);
    }

    /// One that is for sale.
    pub(super) fn offer(&self, which: usize) {
        let Some(Offer { name, bike, rusos, paint }) = self.facts.offers.get(which) else { return };
        let [cars, bikes] = self.facts.garage;
        let (has, room) = if *bike { (bikes, BIKES) } else { (cars, CARS) };
        let lacks = *rusos > self.facts.rusos;
        self.head(name, &format!("Used · {}", written(*rusos)), *paint, *bike);
        self.deals(284.0, &[("Buy it used", written(*rusos), GREEN, !lacks && has < room)]);
        if self.facts.answer.is_empty() {
            let (words, colour) = match (lacks, *bike) {
                (true, _) => (format!("You have {}.", written(self.facts.rusos)), RED),
                (false, true) => (format!("You have {bikes} of {BIKES} bike."), GREY),
                (false, false) => (format!("You have {cars} of {CARS} cars."), GREY),
            };
            self.pen.text(self.pen.at(150.0, 358.0), Align2::CENTER_CENTER, &words, self.pen.plain(14.0), colour);
        }
    }
}
