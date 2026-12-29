//! RydeGo, which takes him anywhere, and RydeGo Driver, which gives him work. Both of them are a map
//! of the streets around him with a sheet over its lower part.

use egui::{Align2, Color32, Pos2, Rect, Shape, Stroke, Vec2, vec2};
use glam::Vec2 as Place;
use studio_play::phone::{Driver, Page, Work, far, price};
use studio_play::purse::written;

use super::icons;
use super::pages::{View, WHITE, rgb};
use super::pen::{FOOT, GLASS, GREEN, GREY, INK, Pen, RED, RYDE, Sign, mixed};
use crate::play::minimap::inks::{DAY, NIGHT};
use crate::play::minimap::mobile::{Atlas, Chart, Look, Sheet, arrow, himself};

/// The sheet of the app for drivers, a card on it, and its second colour for letters.
const NIGHTLY: Color32 = rgb(21, 24, 31);
const CARD: Color32 = rgb(42, 46, 57);
const SOFT: Color32 = rgb(156, 164, 182);
/// What is chosen on a light sheet.
const LIT: Color32 = rgb(255, 240, 230);
/// Rows of places begin so far below the upper edge of their sheet, and are so high.
const ROWS: f32 = 54.0;
const ROW: f32 = 54.0;

/// Whoever is closer than that is there, in metres.
const HERE: f32 = 14.0;

/// The streets around him, as his phone shows them now.
#[derive(Clone, Copy)]
pub struct Land<'a> {
    pub atlas: Atlas<'a>,
    pub look: Look,
    /// The ways that are drawn on it.
    pub ways: &'a [Vec<Place>],
}

/// Whether that page is one with a map, and so belongs to the same map as another one like it.
pub fn is_map(page: Page) -> bool {
    matches!(page, Page::RydeGo | Page::Mark | Page::With(_) | Page::Driver)
}

/// Such as "4 min": how long somebody drives for so many metres.
fn minutes(metres: f32) -> String {
    format!("{:.0} min", (metres / 480.0).ceil().max(1.0))
}

/// Whoever he has ordered is there, and he only has to get on.
pub fn waits(it: &Driver) -> bool {
    !it.aboard && it.metres < HERE
}

impl View<'_> {
    /// How far down the sheet of a page begins, in units.
    fn sheet_from(&self, page: Page) -> f32 {
        match page {
            Page::RydeGo if self.facts.driver.is_some() => 426.0,
            Page::RydeGo => 304.0,
            Page::With(_) => 350.0,
            Page::Driver => match self.facts.work {
                Work::Off => 424.0,
                Work::Waits | Work::Quiet => 430.0,
                Work::Offered => 346.0,
                Work::Busy => 474.0,
            },
            _ => FOOT,
        }
    }

    /// The part of its map that nothing covers.
    pub fn free(&self, page: Page) -> Rect {
        let (from, to) = match page {
            Page::Driver if self.facts.work == Work::Busy => (150.0, self.sheet_from(page) - 6.0),
            _ => (100.0, self.sheet_from(page) - 14.0),
        };
        self.pen.rect(12.0, from, GLASS.x - 24.0, to - from)
    }

    /// The map of a page with all that is on it.
    pub(super) fn streets(&self, page: Page) {
        let (pen, night) = (&self.pen, page == Page::Driver);
        let inks = if night { &NIGHT } else { &DAY };
        // Without the island, as in tests, there is only the colour of its land.
        if let Some(land) = &self.land {
            // Where he is, and where the ways begin and end.
            let ends = land.ways.iter().flat_map(|it| it.first().into_iter().chain(it.last())).copied();
            let marks: Vec<Place> = ends.chain([land.atlas.him().0]).collect();
            let sheet = Sheet { rect: pen.page, free: self.free(page), fine: pen.unit, inks };
            let map = land.atlas.draw(pen.painter, sheet, &land.look, land.ways, &marks);
            let painter = pen.painter.with_clip_rect(pen.page.intersect(pen.painter.clip_rect()));
            self.marks(&Pen { painter: &painter, ..*pen }, &land.atlas, &map, page);
        }
        // The clock stays legible on it.
        let sky = if night { rgb(20, 23, 30) } else { WHITE };
        pen.smooth(pen.rect(0.0, 22.0, GLASS.x, 84.0), 0.0, [1, 6], |_, down| sky.gamma_multiply(0.92 * (1.0 - down) * (1.0 - down)));
    }

    /// He, where he goes, and whoever comes for him.
    fn marks(&self, pen: &Pen, atlas: &Atlas, map: &Chart, page: Page) {
        let (him, pocket, facts) = (atlas.him(), &atlas.play.pocket, self.facts);
        let room = self.free(page).shrink(16.0 * pen.unit);
        match page {
            Page::Driver => {
                if let Some(job) = &facts.job {
                    let next = if facts.work == Work::Busy { job.leg } else { 0 };
                    for (stop, (sign, colour)) in [(Sign::Bag, RYDE), (Sign::Home, GREEN)].into_iter().enumerate().skip(next) {
                        // Of two stops the later one waits at its own place.
                        if facts.work == Work::Busy && stop != next {
                            continue;
                        }
                        pin(pen, map.held(job.stops[stop], room.with_min_y(room.top() + 18.0 * pen.unit)), colour, sign);
                    }
                } else if facts.work != Work::Off {
                    // It listens all around him.
                    for ring in 0..3 {
                        let share = (0.45 * pen.clock + ring as f32 / 3.0).fract();
                        pen.painter.circle_filled(map.at(him.0), (18.0 + 92.0 * share) * pen.unit, RYDE.gamma_multiply(0.26 * (1.0 - share)));
                    }
                }
                arrow(pen.painter, map, him, 15.0 * pen.unit, RYDE);
            }
            _ => {
                let goal = match (&facts.driver, page) {
                    (Some(it), _) => pocket.ride_goal().filter(|_| it.aboard),
                    (None, Page::With(goal)) => pocket.goal(goal),
                    _ => self.phone.cursor.checked_sub(1).and_then(|it| pocket.goal(it)),
                };
                himself(pen.painter, map, him, 8.5 * pen.unit);
                if let Some(goal) = goal {
                    pin(pen, map.held(goal, room.with_min_y(room.top() + 18.0 * pen.unit)), RYDE, Sign::Person);
                }
                if let Some((driver, (taxi, _))) = facts.driver.as_ref().filter(|it| !it.aboard).zip(atlas.taxi()) {
                    let at = map.held(taxi, room);
                    pen.painter.circle_filled(at + vec2(0.0, 1.5 * pen.unit), 17.0 * pen.unit, Color32::from_black_alpha(60));
                    pen.painter.circle_filled(at, 16.0 * pen.unit, WHITE);
                    pen.painter.circle_filled(at, 13.6 * pen.unit, RYDE);
                    icons::vehicle(pen, driver.bike, at, 19.0, WHITE);
                }
            }
        }
    }

    /// What lies over the map of a page, `down` of its way out of the picture.
    pub(super) fn sheet(&self, page: Page, down: f32) {
        let sinks = vec2(0.0, down * (FOOT - self.sheet_from(page) + 12.0) * self.pen.unit);
        let mut painter = self.pen.painter.clone();
        painter.multiply_opacity((1.0 - 1.4 * down).max(0.0));
        // What is above goes out where it is, and what is below sinks.
        let own = View { pen: Pen { painter: &painter, ..self.pen }, ..*self };
        let low = View { pen: Pen { page: self.pen.page.translate(sinks), ..self.pen }, ..*self };
        match page {
            Page::Driver => {
                own.driver_head();
                low.driver_sheet();
            }
            // Now he looks at the large map instead.
            Page::Mark => {}
            Page::With(goal) => {
                own.back("", INK);
                low.with(goal);
            }
            _ => {
                own.ryde_head();
                match &self.facts.driver {
                    Some(_) => low.comes(),
                    None => low.goals(),
                }
            }
        }
    }

    /// Paper with round corners over the lower part of the map.
    fn paper(&self, from: f32, colour: Color32, handle: Color32) {
        let pen = &self.pen;
        let rect = pen.rect(0.0, from, GLASS.x, FOOT - from + 40.0);
        pen.shade(rect, 24.0, 0.7);
        pen.fill(rect, 24.0, colour);
        pen.fill(pen.rect(132.0, from + 8.0, 36.0, 4.5), 2.2, handle);
    }

    /// The name of the app, and what he has.
    fn ryde_head(&self) {
        let pen = &self.pen;
        let card = pen.rect(12.0, 54.0, 114.0, 38.0);
        pen.shade(card, 19.0, 0.5);
        pen.fill(card, 19.0, WHITE);
        icons::rydego(pen, card.left_center() + vec2(15.0, 0.0) * pen.unit, 20.0, INK);
        self.chip(GLASS.x - 12.0, &written(self.facts.rusos), [WHITE, INK]);
    }

    /// A few words on a small card at the right.
    fn chip(&self, right: f32, words: &str, [colour, ink]: [Color32; 2]) {
        let pen = &self.pen;
        let wide = pen.painter.layout_no_wrap(words.into(), pen.heavy(17.0), ink).size().x / pen.unit + 28.0;
        let card = pen.rect(right - wide, 54.0, wide, 38.0);
        pen.shade(card, 19.0, 0.5);
        pen.fill(card, 19.0, colour);
        pen.text(card.center(), Align2::CENTER_CENTER, words, pen.heavy(17.0), ink);
    }

    /// Anywhere on the island, or one of the places that everybody knows.
    fn goals(&self) {
        let (pen, from) = (&self.pen, self.sheet_from(Page::RydeGo));
        self.paper(from, WHITE, rgb(214, 214, 219));
        pen.text(pen.at(20.0, from + 34.0), Align2::LEFT_CENTER, "Where to?", pen.heavy(23.0), INK);
        self.list(1 + self.facts.goals.len(), ROW, from + ROWS, |place, row| {
            self.row(place, row, RYDE);
            let middle = row.left_center() + vec2(32.0, 0.0) * pen.unit;
            let write = |name: &str, about: &str| {
                pen.cut(row.left_center() + vec2(62.0, -9.0) * pen.unit, Align2::LEFT_CENTER, name, pen.heavy(17.0), INK, 214.0);
                pen.text(row.left_center() + vec2(62.0, 12.0) * pen.unit, Align2::LEFT_CENTER, about, pen.plain(14.0), GREY);
            };
            match place.checked_sub(1).and_then(|it| self.facts.goals.get(it)) {
                Some(goal) => {
                    pen.painter.circle_filled(middle, 17.0 * pen.unit, rgb(255, 232, 217));
                    pen.sign(Sign::Pin, middle, 20.0, RYDE);
                    write(&goal.name, &format!("{}, from {}", far(goal.metres), written(price(true, goal.metres))));
                }
                None => {
                    pen.painter.circle_filled(middle, 17.0 * pen.unit, RYDE);
                    pen.sign(Sign::Glass, middle, 19.0, WHITE);
                    write("Choose on the map", "Go anywhere on Nirwana");
                }
            }
        });
    }

    /// By bike or by car, and what that costs.
    fn with(&self, goal: usize) {
        let (pen, from) = (&self.pen, self.sheet_from(Page::With(goal)));
        self.paper(from, WHITE, rgb(214, 214, 219));
        let Some(it) = self.facts.goals.get(goal) else { return };
        pen.cut(pen.at(20.0, from + 32.0), Align2::LEFT_CENTER, &it.name, pen.heavy(20.0), INK, 262.0);
        pen.text(pen.at(20.0, from + 55.0), Align2::LEFT_CENTER, &format!("{}, about {}", far(it.metres), minutes(it.metres)), pen.plain(15.0), GREY);
        for (place, bike) in [true, false].into_iter().enumerate() {
            let card = pen.rect(12.0, from + 72.0 + 64.0 * place as f32, GLASS.x - 24.0, 60.0);
            let costs = price(bike, it.metres);
            let enough = self.facts.rusos >= costs;
            let chosen = self.is_chosen(place);
            pen.fill(card, 16.0, if chosen { LIT } else { rgb(246, 246, 248) });
            if chosen {
                self.choice(card, 16.0, RYDE);
            }
            icons::vehicle(pen, bike, card.left_center() + vec2(36.0, 0.0) * pen.unit, 46.0, if enough { RYDE } else { GREY });
            let name = pen.text(card.left_center() + vec2(72.0, -10.0) * pen.unit, Align2::LEFT_CENTER, if bike { "Bike" } else { "Car" }, pen.heavy(18.5), INK);
            pen.text(name.right_center() + vec2(10.0, 0.0) * pen.unit, Align2::LEFT_CENTER, &written(costs), pen.heavy(18.5), if enough { RYDE } else { RED });
            pen.text(card.left_center() + vec2(72.0, 13.0) * pen.unit, Align2::LEFT_CENTER, if bike { "Helmet for you" } else { "Air con" }, pen.plain(14.0), GREY);
        }
        let chosen = self.phone.cursor == 0;
        let enough = self.facts.rusos >= price(chosen, it.metres);
        let (words, colour) = match (&self.facts.driver, enough) {
            (Some(_), _) => ("Somebody is coming already", rgb(200, 200, 205)),
            (None, true) => ("Order now", RYDE),
            (None, false) => ("Not enough rusos", rgb(200, 200, 205)),
        };
        self.button(pen.rect(14.0, FOOT - 62.0, GLASS.x - 28.0, 48.0), None, words, [colour, WHITE], INK);
    }

    /// Whoever takes him along.
    fn comes(&self) {
        let (pen, from) = (&self.pen, self.sheet_from(Page::RydeGo));
        self.paper(from, WHITE, rgb(214, 214, 219));
        let Some(it) = &self.facts.driver else { return };
        pen.face(pen.at(43.0, from + 54.0), &it.name, 25.0);
        let here = waits(it);
        let words = if it.aboard { "On the way".into() } else { format!("{} is {}", it.name, if here { "here" } else { "coming" }) };
        pen.cut(pen.at(80.0, from + 42.0), Align2::LEFT_CENTER, &words, pen.heavy(19.0), INK, 200.0);
        let about = match (it.aboard, here) {
            (true, _) => format!("{} to {}", far(it.metres), it.goal),
            (_, true) => format!("Waits for you, {} in cash", written(it.rusos)),
            _ => format!("{} away, {} in cash", far(it.metres), written(it.rusos)),
        };
        pen.cut(pen.at(80.0, from + 66.0), Align2::LEFT_CENTER, &about, pen.plain(15.0), GREY, 206.0);
        let words = if it.aboard { "Stop here" } else { "Cancel" };
        self.buttons([("OK", [rgb(236, 236, 240), INK], RYDE), (words, [RED, WHITE], INK)]);
    }

    /// Two buttons at the lower edge, the second one larger: their words, colours and rings.
    fn buttons(&self, both: [(&str, [Color32; 2], Color32); 2]) {
        let halves = [(14.0, 92.0), (116.0, GLASS.x - 130.0)];
        for (place, ((left, wide), (words, colours, ring))) in halves.into_iter().zip(both).enumerate() {
            self.button(self.pen.rect(left, FOOT - 62.0, wide, 48.0), Some(place), words, colours, ring);
        }
    }

    fn driver_head(&self) {
        let pen = &self.pen;
        if let (Work::Busy, Some(job)) = (self.facts.work, &self.facts.job) {
            // What to do next, as one reads it at a glance while one drives.
            let card = pen.rect(10.0, 54.0, GLASS.x - 20.0, 88.0);
            pen.shade(card, 20.0, 1.0);
            pen.gradient(card, 20.0, [rgb(255, 138, 40), rgb(236, 88, 14)]);
            let middle = card.left_center() + vec2(35.0, 0.0) * pen.unit;
            pen.painter.circle_filled(middle, 21.0 * pen.unit, WHITE);
            pen.sign(if job.leg == 0 { Sign::Bag } else { Sign::Home }, middle, 25.0, RYDE);
            let place = if job.leg == 0 { &job.from } else { &job.to };
            pen.cut(card.left_top() + vec2(68.0, 25.0) * pen.unit, Align2::LEFT_CENTER, if job.leg == 0 { "Fetch it" } else { "Bring it" }, pen.heavy(20.0), WHITE, 200.0);
            pen.cut(card.left_top() + vec2(68.0, 47.0) * pen.unit, Align2::LEFT_CENTER, place, pen.plain(15.0), WHITE, 204.0);
            pen.cut(card.left_top() + vec2(68.0, 67.0) * pen.unit, Align2::LEFT_CENTER, &job.what, pen.plain(15.0), WHITE.gamma_multiply(0.88), 204.0);
            return;
        }
        let card = pen.rect(12.0, 54.0, 151.0, 38.0);
        pen.fill(card, 19.0, NIGHTLY);
        let wide = icons::rydego(pen, card.left_center() + vec2(15.0, 0.0) * pen.unit, 18.0, WHITE);
        pen.text(card.left_center() + vec2(21.0 * pen.unit + wide, 0.0), Align2::LEFT_CENTER, "Driver", pen.plain(15.0), SOFT);
        let on = self.facts.work != Work::Off;
        self.chip(GLASS.x - 12.0, if on { "Online" } else { "Offline" }, if on { [GREEN, WHITE] } else { [CARD, WHITE] });
    }

    fn driver_sheet(&self) {
        let (pen, facts) = (&self.pen, self.facts);
        let from = self.sheet_from(Page::Driver);
        self.paper(from, NIGHTLY, rgb(70, 76, 92));
        let title = |y: f32, words: &str| pen.cut(pen.at(20.0, from + y), Align2::LEFT_CENTER, words, pen.heavy(20.0), WHITE, 262.0);
        let about = |y: f32, words: &str| pen.cut(pen.at(20.0, from + y), Align2::LEFT_CENTER, words, pen.plain(15.0), SOFT, 262.0);
        let whole = pen.rect(14.0, FOOT - 62.0, GLASS.x - 28.0, 48.0);
        let (earned, jobs) = facts.earned;
        let earns = if jobs == 0 { "Nothing earned yet".into() } else { format!("Earned: {} with {jobs} {}", written(earned), if jobs == 1 { "job" } else { "jobs" }) };
        match (facts.work, &facts.job) {
            (Work::Off, _) => {
                title(36.0, "You are offline");
                about(62.0, "Bring people food and parcels.");
                about(83.0, "They pay in cash, and tip.");
                about(108.0, &earns);
                self.button(whole, Some(0), "Go online", [GREEN, WHITE], WHITE);
            }
            (Work::Offered, Some(job)) => {
                // How much longer it waits for his answer.
                if let Some(left) = self.land.as_ref().and_then(|it| it.atlas.play.pocket.offer_left()) {
                    let bar = pen.rect(24.0, from + 21.0, GLASS.x - 48.0, 5.0);
                    pen.fill(bar, 2.5, CARD);
                    pen.fill(Rect::from_min_size(bar.min, vec2(bar.width() * left, bar.height())), 2.5, mixed(RED, RYDE, 3.0 * left));
                }
                let pay = pen.text(pen.at(20.0, from + 52.0), Align2::LEFT_CENTER, &written(job.rusos), pen.heavy(34.0), WHITE);
                pen.text(pay.right_center() + vec2(9.0, 3.0) * pen.unit, Align2::LEFT_CENTER, "+ tip", pen.plain(17.0), SOFT);
                pen.cut(pen.at(20.0, from + 84.0), Align2::LEFT_CENTER, &job.what, pen.heavy(17.0), WHITE, 262.0);
                for (index, (sign, colour, words, metres)) in [(Sign::Bag, RYDE, &job.from, job.away), (Sign::Home, GREEN, &job.to, job.metres)].into_iter().enumerate() {
                    let at = pen.at(31.0, from + 119.0 + 31.0 * index as f32);
                    pen.painter.circle_filled(at, 12.0 * pen.unit, colour);
                    pen.sign(sign, at, 15.0, WHITE);
                    let long = pen.text(at + vec2(21.0, 0.0) * pen.unit, Align2::LEFT_CENTER, &far(metres), pen.heavy(15.0), WHITE);
                    pen.cut(long.right_center() + vec2(8.0, 0.0) * pen.unit, Align2::LEFT_CENTER, words, pen.plain(15.0), SOFT, 170.0);
                }
                self.buttons([("No", [CARD, WHITE], WHITE), ("Take it", [GREEN, WHITE], WHITE)]);
            }
            (Work::Busy, Some(job)) => {
                let pay = pen.text(pen.at(20.0, from + 46.0), Align2::LEFT_CENTER, &written(job.rusos), pen.heavy(30.0), WHITE);
                pen.text(pay.right_center() + vec2(9.0, 3.0) * pen.unit, Align2::LEFT_CENTER, "+ tip", pen.plain(17.0), SOFT);
                self.buttons([("OK", [CARD, WHITE], WHITE), ("Give it up", [CARD, rgb(255, 138, 128)], WHITE)]);
            }
            (work, _) => {
                let quiet = work == Work::Quiet;
                title(36.0, if quiet { "Nobody needs you here" } else { "Looking for a job…" });
                about(62.0, if quiet { "Go closer to a town." } else { &earns });
                self.button(whole, Some(0), "Go offline", [CARD, WHITE], WHITE);
            }
        }
    }
}

/// A pin with its tip at a place, and a small sign on it.
pub fn pin(pen: &Pen, tip: Pos2, colour: Color32, sign: Sign) {
    let radius = 14.0 * pen.unit;
    let head = tip - vec2(0.0, 24.0 * pen.unit);
    let around = |grown: f32| -> Vec<Pos2> {
        let radius = radius + grown;
        let mut edge: Vec<Pos2> = (0..=28).map(|it| (140.0 + 260.0 * it as f32 / 28.0).to_radians()).map(|it| head + radius * Vec2::angled(it)).collect();
        edge.push(tip + vec2(0.0, grown));
        edge
    };
    pen.painter.add(Shape::convex_polygon(around(0.0).iter().map(|it| *it + vec2(0.0, 2.0 * pen.unit)).collect(), Color32::from_black_alpha(70), Stroke::NONE));
    pen.shape(head, &around(2.0 * pen.unit), WHITE);
    pen.shape(head, &around(0.0), colour);
    pen.sign(sign, head, 17.0, WHITE);
}
