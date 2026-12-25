//! The large map as RydeGo opens it, to go anywhere: he puts his mark on it with the arrow keys or
//! the mouse, sees where they stop and what the way there costs, and orders.

use egui::{Align2, Color32, CursorIcon, Painter, Rect, Sense, Shape, Stroke, StrokeKind, Ui, vec2};
use glam::Vec2;
use studio_play::Play;
use studio_play::phone::{App, Press, far, price};
use studio_play::purse::written;

use super::mobile::Ways;
use super::{GREY, INK, MapView, Projection, card, guidance};
use crate::play::phone::{Pen, RYDE, Sign, icon, pin, vehicle};

/// How large the card is that says what is below his mark, and how far above the lower edge.
const SIZE: egui::Vec2 = vec2(452.0, 124.0);
const ABOVE: f32 = 54.0;
/// A mark further from the road than that says so, in metres.
const WALKS: f32 = 14.0;
/// Metres from where he stands from which on he has moved his mark at all.
const MOVED: f32 = 20.0;
/// Seconds for which the map goes on moving along with his mark, and how fast it does.
const FOLLOWS: f32 = 0.6;
const GLIDES: f32 = 0.10;

#[derive(Default)]
pub(super) struct Choice {
    /// The way to where they stop.
    ways: Ways,
    /// Where his mark was a moment ago, and for how long the map still moves along with it.
    mark: Vec2,
    follows: f32,
    /// What he has clicked on since anybody asked for it: a place, or something on the card.
    pub place: Option<Vec2>,
    pub press: Option<Press>,
}

/// Where the card is.
pub(super) fn area(whole: Rect) -> Rect {
    let size = SIZE.min(whole.size() - vec2(28.0, 0.0));
    Rect::from_min_size(egui::pos2(whole.center().x - 0.5 * size.x, whole.bottom() - ABOVE - size.y), size)
}

impl Choice {
    /// Keeps his mark in view once he has moved it: the map glides along before it gets to an edge.
    pub fn follow(&mut self, view: &mut MapView, whole: Rect, world: f32, mark: Vec2, seconds: f32) {
        if self.mark != mark {
            (self.mark, self.follows) = (mark, FOLLOWS);
        }
        self.follows -= seconds;
        if self.follows <= 0.0 {
            return;
        }
        let map = view.projection(whole, world);
        let mut room = whole.shrink2(0.2 * whole.size());
        // At its fastest his mark gets a tenth of the window further than that.
        room.max.y = (area(whole).top() - 0.12 * whole.height()).max(room.min.y);
        let at = map.at(mark);
        let beyond = at - room.clamp(at);
        view.centre += Vec2::new(beyond.x, beyond.y) / map.scale * (1.0 - (-seconds / GLIDES).exp());
        view.constrain(world);
    }

    /// The way that they would take. While the mark moves nobody looks for one.
    pub fn way(&mut self, painter: &Painter, map: &Projection, play: &Play) {
        let (him, pocket) = (play.status().place, &play.pocket);
        let ends = pocket.spot().filter(|_| pocket.mark_rests() && pocket.facts().mark.as_ref().is_some_and(|it| !it.is_here()));
        self.ways.follow(play, ends.map(|it| [him, it]).into_iter().collect());
        for line in &self.ways.lines {
            guidance::way(painter, map, line);
        }
    }

    /// His mark, and where they stop for it: that is always on a road.
    pub fn mark(&self, painter: &Painter, map: &Projection, play: &Play, clock: f32) {
        let tip = map.at(play.pocket.mark());
        if let Some(spot) = play.pocket.spot().map(|it| map.at(it)) {
            if spot.distance(tip) > 9.0 {
                painter.extend(Shape::dashed_line(&[tip, spot], Stroke::new(3.4, RYDE), 5.0, 6.0));
            }
            painter.circle_filled(spot, 8.5, Color32::WHITE);
            painter.circle_filled(spot, 5.8, RYDE);
        }
        painter.circle_filled(tip, 4.0, Color32::from_black_alpha(110));
        pin(&Pen { painter, page: map.rect, unit: 1.4, clock }, tip, RYDE, Sign::Person);
    }

    /// Which road that is, how far it is and what it costs.
    pub fn card(&mut self, ui: &Ui, whole: Rect, play: &Play, clock: f32) {
        let (rect, painter) = (area(whole), ui.painter());
        // Nobody puts the mark below it by accident.
        ui.interact(rect, ui.scope_id().with("choice"), Sense::click());
        card(painter, rect, 18.0);
        let pen = Pen { painter, page: rect, unit: 1.0, clock };
        let at = |x: f32, y: f32| rect.min + vec2(x, y);
        icon(&pen, App::RydeGo, Rect::from_min_size(at(14.0, 14.0), vec2(48.0, 48.0)));
        let spot = play.pocket.facts().mark.as_ref().filter(|it| !it.is_here());
        let (left, right) = (76.0, rect.width() - 16.0);
        match spot {
            Some(it) => {
                for (y, bike) in [(27.0, true), (51.0, false)] {
                    let costs = price(bike, it.metres);
                    let ink = if play.pocket.purse.has(costs) { INK } else { Color32::from_rgb(255, 120, 110) };
                    pen.text(at(right, y), Align2::RIGHT_CENTER, &written(costs), pen.heavy(17.0), ink);
                    vehicle(&pen, bike, at(right - 70.0, y + 1.0), 27.0, RYDE);
                }
                let wide = right - 96.0 - left;
                pen.cut(at(left, 27.0), Align2::LEFT_CENTER, &it.road, pen.heavy(18.0), INK, wide);
                let stops = if it.walks > WALKS { format!("{}, stops {:.0} m from your mark", far(it.metres), it.walks) } else { format!("{} away", far(it.metres)) };
                pen.cut(at(left, 51.0), Align2::LEFT_CENTER, &stops, pen.plain(14.0), if it.walks > WALKS { Color32::from_rgb(255, 176, 120) } else { GREY }, wide);
            }
            None => {
                // The road that is closest to his mark may be the one beside him.
                let moved = play.pocket.mark().distance(play.status().place) > MOVED;
                let (asks, says) = match moved {
                    false => ("Where do you want to go?", "Click anywhere, or move the mark with the arrow keys."),
                    true => ("You are already there", "No road leads closer to your mark than this one."),
                };
                pen.text(at(left, 27.0), Align2::LEFT_CENTER, asks, pen.heavy(18.0), INK);
                pen.text(at(left, 51.0), Align2::LEFT_CENTER, says, pen.plain(14.0), GREY);
            }
        }
        let back = 158.0;
        let orange = if spot.is_some() { RYDE } else { Color32::from_rgb(74, 79, 90) };
        let go = Rect::from_min_max(at(14.0, 74.0), at(rect.width() - 24.0 - back, 112.0));
        for (rect, words, key, colour, press) in [
            (go, "Go here", "Enter", orange, Press::Choose),
            (Rect::from_min_size(go.right_top() + vec2(10.0, 0.0), vec2(back, 38.0)), "Back", "Backspace", Color32::from_rgb(52, 57, 69), Press::Back),
        ] {
            let touched = ui.interact(rect, ui.scope_id().with(words), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            pen.fill(rect, 11.0, colour);
            if touched.hovered() {
                pen.fill(rect, 11.0, Color32::from_white_alpha(22));
            }
            if touched.clicked() {
                self.press = Some(press);
            }
            // The word and its key stand in the middle together.
            let name = painter.layout_no_wrap(words.into(), pen.heavy(16.0), Color32::WHITE);
            let cap = painter.layout_no_wrap(key.into(), pen.heavy(11.0), Color32::WHITE);
            let long = name.size().x + 10.0 + cap.size().x + 12.0;
            let from = rect.center() - vec2(0.5 * long, 0.0);
            let box_ = Rect::from_min_size(from + vec2(name.size().x + 10.0, -9.0), vec2(cap.size().x + 12.0, 18.0));
            painter.galley(from - vec2(0.0, 0.5 * name.size().y), name, Color32::WHITE);
            painter.rect(box_, 5.0, Color32::from_black_alpha(52), Stroke::new(1.0, Color32::from_white_alpha(40)), StrokeKind::Inside);
            painter.galley(box_.center() - 0.5 * cap.size(), cap, Color32::WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_moves_along_with_his_mark() {
        let (whole, world) = (Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(1600.0, 1000.0)), 8_000.0);
        let (mut choice, mut view) = (Choice::default(), MapView::default());
        view.around(Vec2::ZERO, world);
        // Nothing moves as long as one can see it well.
        choice.follow(&mut view, whole, world, Vec2::new(80.0, 0.0), 0.02);
        assert_eq!(view.centre, Vec2::ZERO);
        let mut mark = Vec2::ZERO;
        for _ in 0..200 {
            mark += Vec2::new(8.0, 12.0);
            choice.follow(&mut view, whole, world, mark, 0.02);
            assert!(whole.contains(view.projection(whole, world).at(mark)), "it is always in view");
            assert!(view.projection(whole, world).at(mark).y < area(whole).top(), "and never below the card");
        }
        // He may look around without his mark.
        (0..60).for_each(|_| choice.follow(&mut view, whole, world, mark, 0.02));
        view.centre = Vec2::ZERO;
        choice.follow(&mut view, whole, world, mark, 0.02);
        assert_eq!(view.centre, Vec2::ZERO);
    }
}
