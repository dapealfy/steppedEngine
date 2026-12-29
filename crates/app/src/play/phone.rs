//! Rafael's phone on the screen: in his hand at the lower right, a plain one with an edge above and
//! below its screen, with its home screen and the pages of its apps. Its camera takes the whole
//! window.

pub mod held;
mod bengkel;
mod icons;
pub mod pages;
mod pen;
mod pamer;
mod plates;
mod ryde;
mod walls;

use egui::epaint::StrokeKind;
use egui::{Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, TextureId, pos2, vec2};
use glam::Vec2;
use studio_play::Play;
use studio_play::notice::{About, Notice};
use studio_play::phone::{App, Facts, Page, Phone, Work, ZOOMS};

use super::banner::{self, Banners, Side, Way};
use super::minimap::mobile::{Atlas, Look, Ways};
use held::{Held, Shot};
use pages::{Moment, View, icon_at, is_dark, moves_to, paper};
pub use icons::{draw as icon, vehicle};
pub use pen::{Pen, RED, RYDE, Sign};
use pen::{GLASS, ROUND, YELLOW};
pub use ryde::{pin, waits};
use ryde::{Land, is_map};

const WHITE: Color32 = Color32::WHITE;
/// How broad the edge is beside the screen, above it and below it, and how round the corners of
/// the phone are, in units.
const SIDE: f32 = 7.0;
const BROW: f32 = 42.0;
const CHIN: f32 = 38.0;
const CORNER: f32 = 24.0;
/// How many of these units the window is high: the phone takes a little more than half of that.
const WINDOW: f32 = 1240.0;
/// Seconds that it takes to go from one page to the next.
const TURNS: f32 = 0.34;
/// In so many seconds a list has come most of the way to what is chosen.
const GLIDES: f32 = 0.075;
/// Seconds that the picture is dark after the shutter.
const BLINKS: f32 = 0.16;
/// How many metres one sees across the map of somebody who waits for something to do, goes
/// somewhere, sits behind a driver, or drives themselves.
const WAITS: f32 = 620.0;
const STANDS: f32 = 360.0;
const RIDES: f32 = 420.0;
const DRIVES: f32 = 250.0;

#[derive(Default)]
pub struct Handset {
    clock: f32,
    /// So much of the window it takes at its right side, and how far it has come to that.
    takes: (f32, f32),
    /// Seconds since he has taken a picture, and since the camera is on.
    taken: Option<f32>,
    films: f32,
    /// How far it has sunk while one holds the key that puts it away.
    sinks: f32,
    /// Where the map of RydeGo looks, and the ways that are drawn on it.
    look: Option<Look>,
    ways: Ways,
    /// What comes up on its screen while he looks at it.
    banners: Banners,
    /// The picture of the hand that holds it, if somebody draws one, how it does so, and what of
    /// that there is to draw for this frame.
    pub hand: Option<TextureId>,
    held: Held,
    pub shot: Option<Shot>,
    /// The pictures that he has taken, the newest first.
    pub photos: Vec<TextureHandle>,
    pub pamer: super::pamer::Pamer,
    /// Where the page that is open has moved to.
    moved: (Page, f32),
    /// The pictures of the workshop, once somebody has drawn the phone.
    plates: Option<plates::Plates>,
}

/// What there is to see on it: his phone, what it knows, and the streets around him.
#[derive(Clone, Copy)]
pub struct Shows<'a> {
    pub phone: &'a Phone,
    pub facts: &'a Facts,
    /// Without it nobody holds the phone.
    pub play: Option<&'a Play>,
    pub atlas: Option<Atlas<'a>>,
    /// Whoever calls or writes, and what RydeGo has for him.
    pub notices: &'a [Notice],
}

/// From 0 to 1 without a jolt at either end.
fn eased(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

fn between(from: Rect, to: Rect, share: f32) -> Rect {
    Rect::from_min_max(from.min.lerp(to.min, share), from.max.lerp(to.max, share))
}

/// Where the map of a page looks, and the ways on it, from one place to the next. `shape` is how wide
/// the part of it is that one sees, compared to its height.
fn wants(phone: &Phone, facts: &Facts, atlas: &Atlas) -> (Look, Vec<[Vec2; 2]>, bool) {
    let ((him, heading), pocket) = (atlas.him(), &atlas.play.pocket);
    let still = |look: Look, ways: Vec<[Vec2; 2]>| (look, ways, false);
    let all = |ways: Vec<[Vec2; 2]>| (Look::at(him, STANDS), ways, true);
    let ahead = Look { heading, leans: 1.0, ..Look::at(him, DRIVES) };
    match (phone.page(), &facts.driver) {
        (Page::Driver, _) => match &facts.job {
            Some(job) if facts.work == Work::Busy => still(ahead, vec![[him, job.stops[job.leg]]]),
            Some(job) => all(vec![[him, job.stops[0]], job.stops]),
            None => still(Look::at(him, WAITS), Vec::new()),
        },
        (_, Some(driver)) if driver.aboard => still(Look::at(him, RIDES), pocket.ride_goal().map(|it| [him, it]).into_iter().collect()),
        (_, Some(_)) => all(atlas.taxi().map(|it| [it.0, him]).into_iter().collect()),
        (page, None) => {
            let chosen = if let Page::With(goal) = page { Some(goal) } else { phone.cursor.checked_sub(1) };
            match chosen.and_then(|it| pocket.goal(it)) {
                Some(goal) => all(vec![[him, goal]]),
                None => still(Look::at(him, STANDS), Vec::new()),
            }
        }
    }
}

impl Handset {
    /// He has just taken a picture.
    pub fn clicks(&mut self, picture: TextureHandle) {
        self.photos.insert(0, picture);
        self.taken = Some(0.0);
    }

    /// A key was pressed on it.
    pub fn tap(&mut self, press: studio_play::phone::Press) {
        self.held.tap(press);
    }

    /// The part of the window beside it, for a title that comes while it is out.
    pub fn leaves(&self, whole: Rect) -> Rect {
        let (wide, share) = self.takes;
        whole.with_max_x(whole.right() - wide * share)
    }

    /// Whether it needs the streets around him: also while he puts it away.
    pub fn needs_map(phone: &Phone) -> bool {
        (phone.is_out() || phone.up() > 0.0) && (is_map(phone.page()) || is_map(phone.before))
    }

    /// Draws it, if it is out.
    pub fn draw(&mut self, painter: &Painter, whole: Rect, shows: Shows, moment: &Moment, seconds: f32) {
        let phone = shows.phone;
        self.clock += seconds;
        self.taken = self.taken.map(|it| it + seconds).filter(|it| *it < 2.0);
        self.films = if phone.films() { self.films + seconds } else { 0.0 };
        (self.takes, self.shot) = ((0.0, 0.0), None);
        if phone.films() && self.films > 0.18 {
            self.held.rest();
            self.finder(painter, whole, phone);
            return;
        }
        if phone.up() <= 0.0 {
            self.look = None;
            self.held.rest();
            return;
        }
        if let Some((hand, play)) = self.hand.zip(shows.play) {
            if phone.page() == Page::Mark {
                // The large map lies over all of the window.
                self.held.rest();
                return;
            }
            let (shot, there, paper) = self.held.hold((whole, painter.pixels_per_point()), play, phone, seconds);
            self.shot = Some(shot);
            self.takes = (there.width(), (phone.up() / 0.5).min(1.0));
            painter.image(hand, there, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), WHITE);
            // That is outside of the window.
            let mut beside = painter.clone();
            beside.set_clip_rect(paper);
            self.glass(&beside, paper, shows, moment, seconds);
            return;
        }
        // Large enough to read, and small enough to see where he walks meanwhile.
        let unit = (whole.height() / WINDOW).clamp(0.5, 1.6);
        let size = (GLASS + vec2(2.0 * SIDE, BROW + CHIN)) * unit;
        // Nobody sees it move who only taps the key.
        self.sinks += ((phone.pulled() - 0.35).max(0.0) - self.sinks) * (1.0 - (-seconds / 0.06).exp());
        let down = (size.y + 34.0 * unit) * (1.0 - phone.up()) + 60.0 * unit * self.sinks;
        self.takes = (size.x + 50.0 * unit, (phone.up() / 0.5).min(1.0));
        let case = Rect::from_min_size(whole.right_bottom() - size - vec2(40.0 * unit, 26.0 * unit - down), size);
        self.case(painter, case, unit);
        let glass = Rect::from_min_size(case.min + vec2(SIDE, BROW) * unit, GLASS * unit);
        self.glass(&painter.with_clip_rect(glass.intersect(painter.clip_rect())), glass, shows, moment, seconds);
    }

    /// All that is on its screen.
    fn glass(&mut self, painter: &Painter, glass: Rect, shows: Shows, moment: &Moment, seconds: f32) {
        let Shows { phone, facts, atlas, notices, .. } = shows;
        let pen = Pen { painter, page: glass, unit: glass.width() / GLASS.x, clock: self.clock };
        let photos = std::mem::take(&mut self.photos);
        let goal = moves_to(phone.page(), phone.cursor);
        let from = if self.moved.0 == phone.page() { self.moved.1 } else { goal };
        self.moved = (phone.page(), from + (goal - from) * (1.0 - (-seconds / GLIDES).exp()));
        if self.plates.is_none() {
            self.plates = Some(plates::Plates::load(painter.ctx()));
        }
        let Some(plates) = &self.plates else { return };
        let view = View { pen, facts, phone, moment, posts: self.pamer.posts(), photos: &photos, plates, land: None, cursor: Some(phone.cursor), at: phone.cursor, moved: self.moved.1 };
        if let Some(atlas) = atlas.as_ref().filter(|_| is_map(phone.page())) {
            let (look, ways, fits) = wants(phone, facts, atlas);
            self.ways.follow(atlas.play, ways);
            let free = view.free(phone.page());
            let ends = self.ways.asked().iter().flatten().chain(self.ways.lines.iter().flatten()).copied();
            let look = Look::over(ends, free.width() / free.height()).filter(|_| fits).unwrap_or(look);
            match &mut self.look {
                Some(it) if phone.before != Page::Home || phone.since > TURNS => it.follow(look, seconds),
                it => *it = Some(look),
            }
        }
        let land = atlas.zip(self.look).map(|(atlas, look)| Land { atlas, look, ways: &self.ways.lines });
        let dark = self.pages(&View { land, ..view });
        self.status(&pen, moment, if dark { WHITE } else { pen::INK });
        self.photos = photos;
        // Nobody needs to be told what is on the page already.
        let is_told = |it: &&Notice| match (phone.page(), it.about) {
            (Page::Driver, About::Order) => true,
            (Page::Letters(who), About::Text) => facts.contacts.get(who).is_some_and(|own| it.app.is_none() && own.name == it.from),
            (Page::Chat(who), About::Text) => facts.mail.get(who).is_some_and(|own| own.from == it.from),
            _ => false,
        };
        let notices = notices.iter().filter(|it| !is_told(it)).cloned().collect();
        let unit = (GLASS.x - 14.0) / banner::wide() * pen.unit;
        let way = Way { side: Side::Top, room: pen.rect(7.0, 54.0, GLASS.x - 14.0, 400.0), unit, keys: false, blurred: None, clock: self.clock };
        self.banners.draw(painter, notices, way, seconds);
    }

    /// A plain phone: a dark frame around black glass, an earpiece and a small camera above the
    /// screen, and both of its buttons at the right.
    fn case(&self, painter: &Painter, case: Rect, unit: f32) {
        let (round, grey) = (CORNER * unit, Color32::from_gray);
        for step in 0..7 {
            let out = (2.0 + 4.0 * step as f32) * unit;
            painter.rect_filled(case.expand(out).translate(vec2(0.0, 6.0 * unit)), round + out, Color32::from_black_alpha(20 - 2 * step));
        }
        for (y, high) in [(142.0, 92.0), (262.0, 46.0)] {
            let button = Rect::from_min_size(case.right_top() + vec2(0.0, y) * unit, vec2(4.6, high) * unit);
            painter.rect_filled(button, 1.6 * unit, grey(36));
        }
        painter.rect_filled(case.expand(2.4 * unit), round + 2.4 * unit, grey(58));
        painter.rect_stroke(case.expand(1.9 * unit), round + 1.9 * unit, Stroke::new(0.9 * unit, grey(118)), StrokeKind::Middle);
        painter.rect_filled(case, round, grey(10));
        let brow = case.center_top() + vec2(0.0, 0.5 * BROW) * unit;
        painter.rect_filled(Rect::from_center_size(brow, vec2(50.0, 4.6) * unit), 2.3 * unit, grey(40));
        let eye = brow - vec2(48.0, 0.0) * unit;
        painter.circle_filled(eye, 5.4 * unit, grey(26));
        painter.circle_filled(eye, 2.5 * unit, Color32::from_rgb(36, 48, 90));
    }

    /// The page that is open, and for a moment the one before it. Returns whether it is dark.
    fn pages(&self, view: &View) -> bool {
        let (phone, pen) = (view.phone, &view.pen);
        let (page, before) = (phone.page(), phone.before);
        let share = eased(phone.since / TURNS);
        if share >= 1.0 || page == before {
            view.draw(page);
            return is_dark(page);
        }
        // The page before this one stays where it was.
        let place = |it: Page| if it == page { phone.cursor } else { phone.left };
        let moved = |it: Page| if it == page { view.moved } else { moves_to(it, phone.left) };
        let quiet = View { cursor: None, at: phone.left, moved: moved(before), ..*view };
        if is_map(page) && is_map(before) {
            // The same map: only what lies on it changes.
            view.streets(page);
            if share < 0.4 {
                quiet.sheet(before, share / 0.4);
            } else {
                view.sheet(page, (1.0 - share) / 0.6);
            }
            return is_dark(page);
        }
        let wide = GLASS.x * pen.unit;
        let beside = |by: f32| Pen { page: pen.page.translate(vec2(by * wide, 0.0)), ..*pen };
        if matches!((page, before), (Page::Pamer, Page::Feed) | (Page::Feed, Page::Pamer)) {
            // Two tabs beside each other. What is above and below them stays.
            let along = if page == Page::Feed { share } else { 1.0 - share };
            for (tab, by) in [(Page::Pamer, -along), (Page::Feed, 1.0 - along)] {
                View { pen: beside(by), cursor: None, at: place(tab), moved: moved(tab), ..*view }.draw(tab);
            }
            view.frame(page);
            return false;
        }
        if page != Page::Home && before != Page::Home {
            // From the right over the page before it, and back again.
            let (low, high, share) = if phone.deeper { (before, page, share) } else { (page, before, 1.0 - share) };
            View { pen: beside(-0.3 * share), at: place(low), moved: moved(low), ..quiet }.draw(low);
            pen.fill(pen.page, 0.0, Color32::from_black_alpha((70.0 * share) as u8));
            View { pen: beside(1.0 - share), cursor: view.cursor.filter(|_| phone.deeper), at: place(high), moved: moved(high), ..*view }.draw(high);
            return is_dark(if share > 0.5 { high } else { low });
        }
        // An app grows out of its icon, and shrinks into it.
        let (app, open) = if phone.deeper { (page, share) } else { (before, 1.0 - share) };
        quiet.draw(Page::Home);
        let own = icon_at(pen, view.facts, app_of(app));
        let card = between(own, pen.page, open);
        let round = 16.0 + (ROUND - 16.0) * open;
        let seen = (4.0 * open).min(1.0);
        pen.fill(card, round, paper(app).gamma_multiply(seen));
        if open > 0.62 {
            let mut fades = pen.painter.with_clip_rect(card.intersect(pen.painter.clip_rect()));
            fades.multiply_opacity((open - 0.62) / 0.38);
            View { pen: Pen { painter: &fades, ..*pen }, at: place(app), moved: moved(app), ..*view }.draw(app);
        } else {
            let side = own.width() * (1.0 + 0.5 * open);
            icons::draw(pen, app_of(app), Rect::from_center_size(card.center(), vec2(side, side)));
        }
        is_dark(if open > 0.6 { app } else { Page::Home })
    }

    /// The clock, how well it hears the network, and its battery.
    fn status(&self, pen: &Pen, moment: &Moment, ink: Color32) {
        let y = 38.0;
        pen.text(pen.at(17.0, y), Align2::LEFT_CENTER, &moment.clock, pen.heavy(15.5), ink);
        for bar in 0..4 {
            let high = 3.6 + 2.4 * bar as f32;
            let colour = if bar < 3 { ink } else { ink.gamma_multiply(0.3) };
            pen.fill(pen.rect(208.0 + 4.4 * bar as f32, y + 5.4 - high, 3.1, high), 1.0, colour);
        }
        pen.text(pen.at(235.0, y + 0.5), Align2::CENTER_CENTER, "4G", pen.heavy(11.5), ink);
        let cell = pen.rect(247.0, y - 5.8, 23.0, 11.6);
        pen.painter.rect_stroke(cell, 3.4 * pen.unit, Stroke::new(1.1 * pen.unit, ink.gamma_multiply(0.5)), StrokeKind::Inside);
        pen.fill(Rect::from_min_size(cell.min + vec2(2.0, 2.0) * pen.unit, vec2(11.8, 7.6) * pen.unit), 1.8, ink);
        pen.fill(pen.rect(270.8, y - 2.1, 1.7, 4.2), 0.8, ink.gamma_multiply(0.5));
    }

    /// The whole window as the finder of its camera, held sideways.
    fn finder(&self, painter: &Painter, whole: Rect, phone: &Phone) {
        let unit = (whole.height() / 900.0).clamp(0.6, 1.9);
        let pen = Pen { painter, page: whole, unit, clock: self.clock };
        let side = (0.5 * (whole.width() - whole.height() * 4.0 / 3.0)).max(104.0 * unit);
        let picture = Rect::from_min_max(whole.min + vec2(side, 0.0), whole.max - vec2(side, 0.0));
        for strip in [Rect::from_min_max(whole.min, pos2(picture.left(), whole.bottom())), Rect::from_min_max(pos2(picture.right(), whole.top()), whole.max)] {
            painter.rect_filled(strip, 0.0, Color32::BLACK);
        }
        let thin = Stroke::new(1.0, Color32::from_white_alpha(46));
        for third in [1.0 / 3.0, 2.0 / 3.0] {
            painter.hline(picture.x_range(), picture.top() + third * picture.height(), thin);
            painter.vline(picture.left() + third * picture.width(), picture.y_range(), thin);
        }
        // What it looks at sharply, when it has just been turned on.
        if self.films < 1.5 {
            let size = (150.0 - 40.0 * eased(self.films / 0.3)) * unit;
            let square = Rect::from_center_size(picture.center(), vec2(size, size));
            painter.rect_stroke(square, 0.0, Stroke::new(1.5 * unit, YELLOW.gamma_multiply((1.5 - self.films).min(1.0))), StrokeKind::Inside);
        }
        // How far it reaches.
        let zooms: Vec<Pos2> = (0..ZOOMS.len()).map(|it| pos2(picture.right() - 34.0 * unit, picture.center().y + (54.0 - 36.0 * it as f32) * unit)).collect();
        painter.rect_filled(Rect::from_two_pos(zooms[0], zooms[ZOOMS.len() - 1]).expand(20.0 * unit), 20.0 * unit, Color32::from_black_alpha(80));
        for (place, at) in zooms.into_iter().enumerate() {
            let chosen = place == phone.zoom;
            let words = if ZOOMS[place] < 1.0 { "0.5".into() } else { format!("{:.0}", ZOOMS[place]) };
            painter.circle_filled(at, if chosen { 17.0 } else { 13.0 } * unit, Color32::from_black_alpha(130));
            let (font, colour) = if chosen { (pen.heavy(13.0), YELLOW) } else { (pen.heavy(11.5), WHITE) };
            painter.text(at, Align2::CENTER_CENTER, if chosen { format!("{words}×") } else { words }, font, colour);
        }
        let right = 0.5 * (picture.right() + whole.right());
        let shutter = pos2(right, whole.center().y);
        painter.circle_stroke(shutter, 33.0 * unit, Stroke::new(4.0 * unit, WHITE));
        let pressed = self.taken.map_or(0.0, |it| 1.0 - (it / 0.25).min(1.0));
        painter.circle_filled(shutter, (27.5 - 4.0 * pressed) * unit, WHITE);
        painter.text(shutter - vec2(0.0, 62.0 * unit), Align2::CENTER_CENTER, "PHOTO", pen.heavy(13.0), YELLOW);
        // Turned to him, or away from him.
        let turn = pos2(right, whole.top() + 66.0 * unit);
        painter.circle_filled(turn, 23.0 * unit, Color32::from_white_alpha(34));
        for half in 0..2 {
            let angle = |it: usize| std::f32::consts::PI * (half as f32 + 0.12 + 0.76 * it as f32 / 12.0);
            let bow: Vec<Pos2> = (0..=12).map(angle).map(|it| turn + vec2(it.cos(), it.sin()) * 11.0 * unit).collect();
            let (end, way) = (bow[12], (bow[12] - bow[11]).normalized());
            painter.add(Shape::line(bow, Stroke::new(2.2 * unit, WHITE)));
            let side = way.rot90();
            painter.add(Shape::convex_polygon(vec![end + way * 6.0 * unit, end + side * 4.6 * unit, end - side * 4.6 * unit], WHITE, Stroke::NONE));
        }
        // The last picture.
        let last = Rect::from_center_size(pos2(right, whole.bottom() - 70.0 * unit), vec2(54.0, 54.0) * unit);
        painter.rect_filled(last, 8.0 * unit, Color32::from_gray(40));
        if let Some(it) = self.photos.first() {
            let size = it.resolution_vec2();
            let half = 0.5 * size.y / size.x.max(1.0);
            let grown = last.expand(10.0 * pressed * unit);
            painter.image(it.id(), grown, Rect::from_min_max(pos2(0.5 - half, 0.0), pos2(0.5 + half, 1.0)), WHITE);
        }
        painter.rect_stroke(last, 0.0, Stroke::new(1.5 * unit, WHITE), StrokeKind::Outside);
        let left = 0.5 * (whole.left() + picture.left());
        pen.sign(Sign::Person, pos2(left, whole.top() + 66.0 * unit), 26.0, if phone.selfie { YELLOW } else { Color32::from_white_alpha(70) });
        if let Some(since) = self.taken.filter(|it| *it < BLINKS) {
            painter.rect_filled(picture, 0.0, Color32::from_black_alpha((235.0 * (1.0 - since / BLINKS)) as u8));
        }
    }
}

/// The app whose first page that is.
fn app_of(page: Page) -> App {
    match page {
        Page::Camera | Page::Album | Page::Photo(_) => App::Camera,
        Page::Contacts | Page::Contact(_) | Page::Letters(_) => App::Contacts,
        Page::Messages | Page::Chat(_) => App::Messages,
        it if it.is_pamer() => App::Pamer,
        Page::Settings | Page::Wallpapers => App::Settings,
        Page::Clubs => App::Clubs,
        Page::Bengkel | Page::Vehicle(_) | Page::Offer(_) => App::Bengkel,
        Page::Driver => App::Driver,
        _ => App::RydeGo,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::uvec2;
    use studio_core::{Gpu, read_texture};
    use studio_play::phone::{Contact, Driver, Goal, Job, Offer, Owned, Press, WALLPAPERS};

    fn facts() -> Facts {
        let contact = |name: &str, about: &str| Contact { name: name.into(), about: about.into(), letters: Vec::new() };
        let goal = |name: &str, metres: f32| Goal { name: name.into(), metres };
        let mut mama = contact("Mama", "Lombok");
        mama.letters = ["Did you get there safely? Call me when you can.", "Don't forget to eat."].map(String::from).into();
        Facts {
            contacts: vec![
                mama,
                contact("Bobby", "Boss"),
                contact("Udin", "RydeGo, bike"),
                contact("Tini", "RydeGo, car"),
                contact("Komang", "Kos Komang, Macanraja"),
                contact("Gede", "Fisherman"),
            ],
            goals: vec![goal("Pelabuhan Macanraja", 850.0), goal("Kos Komang", 1_250.0), goal("Merak, Canggala", 7_240.0), goal("Nirwana Airport", 10_400.0)],
            rusos: 268_000,
            earned: (62_000, 3),
            hired: true,
            ..Facts::default()
        }
    }

    /// What the workshop knows of somebody who has the scooter that he was given, and a car.
    fn garage() -> Facts {
        let offer = |name: &str, bike: bool, rusos: i64, paint: [u8; 3]| Offer { name: name.into(), bike, rusos, paint };
        let own = |name: &str, bike: bool, paint: [u8; 3], sells: Option<i64>| Owned { name: name.into(), bike, paint, fuel: 0.62, metres: 340.0, tow: 20_000, mends: Some(45_000), fills: Some(12_000), sells };
        Facts {
            vehicles: vec![own("Suryaka Lebah", true, [126, 148, 138], None), own("Suryaka Penyu", false, [36, 58, 120], Some(288_000))],
            offers: vec![
                offer("Suryaka Lebah", true, 450_000, [214, 214, 208]),
                offer("Suryaka Penyu", false, 722_000, [36, 58, 120]),
                offer("Kitamori Hibari", false, 1_112_000, [150, 30, 34]),
                offer("Verrani Strega", false, 4_960_000, [190, 28, 30]),
            ],
            garage: [1, 1],
            ..facts()
        }
    }

    #[test]
    fn every_page_can_be_drawn() {
        let ctx = egui::Context::default();
        crate::ui::set_style(&ctx);
        let (facts, garage) = (facts(), garage());
        let pages = [Page::Home, Page::Contact(9), Page::Letters(0), Page::Letters(9), Page::RydeGo, Page::Mark, Page::With(9), Page::Photo(9), Page::Driver, Page::Camera, Page::Clubs];
        let own = [Page::Bengkel, Page::Vehicle(0), Page::Vehicle(1), Page::Vehicle(9), Page::Offer(2), Page::Offer(9)];
        let mut plates = None;
        for (page, facts) in pages.into_iter().map(|it| (it, &facts)).chain(own.into_iter().map(|it| (it, &garage))) {
            let mut phone = Phone::default();
            phone.toggle();
            phone.open(page);
            let mut handset = Handset { plates: plates.take(), ..Handset::default() };
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                for _ in 0..4 {
                    phone.go_on(facts, 0.1);
                    handset.draw(ui.painter(), ui.max_rect(), Shows { phone: &phone, facts, play: None, atlas: None, notices: &[] }, &Moment::default(), 0.1);
                }
            });
            output.textures_delta.clear();
            plates = handset.plates;
        }
    }

    /// For looking at all pages without the game: they are beside each other in `target/phone.png`.
    #[test]
    #[ignore = "only makes a picture"]
    fn a_picture_of_all_pages() {
        let gpu = Gpu::open().expect("this needs a GPU");
        let ctx = egui::Context::default();
        crate::ui::set_style(&ctx);
        // As large as on a laptop, with two pixels to every point.
        let (one, across, fine) = (uvec2(290, 640), 9, 2.0);
        let udin = Driver { name: "Udin".into(), bike: true, aboard: false, metres: 80.0, goal: "Merak, Canggala".into(), rusos: 35_000 };
        let stops = [Vec2::ZERO; 2];
        let job = Job { what: "Nasi goreng for Wati".into(), from: "Warung Sari".into(), to: "Jalan Melati 12".into(), away: 300.0, metres: 1_840.0, rusos: 24_000, next: "Fetch it at Warung Sari.".into(), stops, leg: 0 };
        let (mut pamer, comments, feed) = crate::play::pamer::Pamer::first_seen(&ctx);
        let mut plates = None;
        let facts = || Facts { comments: comments.clone(), feed: feed.clone(), ..facts() };
        let mut views: Vec<(Page, usize, f32, Facts)> = vec![
            (Page::Home, 2, 9.0, facts()),
            (Page::Contacts, 1, 9.0, facts()),
            (Page::Contact(0), 0, 9.0, facts()),
            (Page::Letters(0), 0, 9.0, facts()),
            (Page::RydeGo, 0, 9.0, facts()),
            (Page::RydeGo, 2, 9.0, facts()),
            (Page::RydeGo, 1, 9.0, Facts { driver: Some(udin.clone()), ..facts() }),
            (Page::RydeGo, 0, 9.0, Facts { driver: Some(Driver { aboard: true, metres: 2_100.0, ..udin }), ..facts() }),
            (Page::With(2), 1, 9.0, facts()),
            (Page::Driver, 0, 9.0, facts()),
            (Page::Driver, 0, 9.0, Facts { work: Work::Waits, ..facts() }),
            (Page::Driver, 0, 9.0, Facts { work: Work::Quiet, ..facts() }),
            (Page::Driver, 1, 9.0, Facts { work: Work::Offered, job: Some(job.clone()), ..facts() }),
            (Page::Driver, 0, 9.0, Facts { work: Work::Busy, job: Some(job), ..facts() }),
            (Page::Settings, 0, 9.0, facts()),
            (Page::Wallpapers, 4, 9.0, facts()),
            (Page::Pamer, 0, 9.0, facts()),
            (Page::Pamer, 3, 9.0, facts()),
            (Page::Feed, 4, 9.0, facts()),
            (Page::Feed, 19, 9.0, facts()),
            (Page::Post(1), 0, 9.0, facts()),
            (Page::Post(1), 5, 9.0, facts()),
            (Page::Clubs, 0, 9.0, Facts { clubs: true, ..facts() }),
            (Page::Album, 0, 9.0, facts()),
            (Page::RydeGo, 0, 0.10, facts()),
            (Page::RydeGo, 0, 0.18, facts()),
            (Page::RydeGo, 0, 0.26, facts()),
            (Page::Bengkel, 0, 9.0, garage()),
            (Page::Bengkel, 3, 9.0, Facts { answer: "Your Suryaka Penyu stands beside you.".into(), ..garage() }),
            (Page::Vehicle(0), 0, 9.0, garage()),
            (Page::Vehicle(1), 3, 9.0, Facts { answer: "Get out first.".into(), refused: true, ..garage() }),
            (Page::Offer(1), 0, 9.0, garage()),
            (Page::Offer(1), 0, 9.0, Facts { answer: "That costs 722K. You have 268K.".into(), refused: true, ..garage() }),
            (Page::Offer(3), 0, 9.0, Facts { rusos: 6_000_000, ..garage() }),
        ];
        views.extend((1..WALLPAPERS).step_by(2).map(|it| (Page::Home, 100 + it, 9.0, Facts { clubs: true, ..facts() })));
        let points = uvec2(one.x * across, one.y * (views.len() as u32).div_ceil(across));
        let size = points * fine as u32;
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("phone"),
            size: wgpu::Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mut renderer = egui_wgpu::Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, Default::default());
        let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(points.x as f32, points.y as f32))), ..Default::default() };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(fine);
        for pass in 0..2 {
            let mut output = ctx.run_ui(input.clone(), |ui| {
                ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::from_rgb(70, 84, 78));
                for (index, (page, cursor, since, facts)) in views.iter().enumerate() {
                    let corner = pos2((one.x * (index as u32 % across)) as f32, (one.y * (index as u32 / across)) as f32);
                    let cell = Rect::from_min_size(corner, vec2(one.x as f32, one.y as f32));
                    let mut phone = Phone::default();
                    phone.toggle();
                    if *cursor >= 100 {
                        phone.wallpaper = cursor - 100;
                    }
                    if *page != Page::Home {
                        phone.open(*page);
                    }
                    phone.go_on(facts, 1.0);
                    phone.press(Press::Up, facts);
                    phone.cursor = if *cursor >= 100 { 4 + cursor % 2 } else { *cursor };
                    phone.since = *since;
                    phone.left = 0;
                    let moment = Moment { clock: "18:13".into(), night: index % 2 == 1, degrees: 28, place: "Macanraja".into(), ..Moment::default() };
                    let mut handset = Handset { clock: 0.6, pamer: std::mem::take(&mut pamer), plates: plates.take(), ..Handset::default() };
                    let shows = Shows { phone: &phone, facts, play: None, atlas: None, notices: &[] };
                    handset.draw(&ui.painter().with_clip_rect(cell), cell, shows, &moment, 0.0);
                    (pamer, plates) = (handset.pamer, handset.plates);
                }
            });
            for (id, changes) in &output.textures_delta.set {
                changes.iter().for_each(|it| renderer.update_texture(&gpu.device, &gpu.queue, *id, it));
            }
            output.textures_delta.clear();
            if pass == 1 {
                let shapes = ctx.tessellate(output.shapes, fine);
                let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [size.x, size.y], pixels_per_point: fine };
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                renderer.update_buffers(&gpu.device, &gpu.queue, &mut encoder, &shapes, &screen);
                let view = target.create_view(&Default::default());
                let mut pass = encoder
                    .begin_render_pass(&wgpu::RenderPassDescriptor {
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                        })],
                        ..Default::default()
                    })
                    .forget_lifetime();
                renderer.render(&mut pass, &shapes, &screen);
                drop(pass);
                gpu.queue.submit([encoder.finish()]);
            }
        }
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/phone.png");
        crate::headless::write_png(&file, size, &read_texture(&gpu, &target)).expect("the picture can be written");
    }
}
