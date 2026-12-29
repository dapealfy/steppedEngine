//! What the apps of his phone show, page by page. RydeGo and its app for drivers have a file of
//! their own.

use egui::{Align2, Color32, Pos2, Rect, Stroke, TextureHandle, Vec2, pos2, vec2};
use studio_play::phone::{App, COLUMNS, Facts, PHOTOS, Page, Phone, WALLS};
use studio_play::purse::written;

use super::icons;
use super::pen::{BLUE, FOOT, GLASS, GREEN, GREY, INK, LINE, PAPER, Pen, RED, Sign, YELLOW, mixed};
use super::ryde::Land;
use super::walls;
use crate::play::purse::coin;

pub(super) const WHITE: Color32 = Color32::WHITE;
/// Lists end so far above the lower edge.
const ENDS: f32 = 26.0;

pub(super) const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// What the sky over him is like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sky {
    #[default]
    Clear,
    Clouds,
    Rain,
}

/// What a phone knows about the moment.
#[derive(Clone, Debug, Default)]
pub struct Moment {
    /// Such as 18:13.
    pub clock: String,
    pub night: bool,
    pub sky: Sky,
    pub degrees: i32,
    /// Where he is.
    pub place: String,
}

/// One page and all that it needs.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub pen: Pen<'a>,
    pub facts: &'a Facts,
    pub phone: &'a Phone,
    pub moment: &'a Moment,
    pub posts: &'a [crate::play::pamer::Post],
    pub photos: &'a [TextureHandle],
    /// What the cars and the scooter look like.
    pub plates: &'a super::plates::Plates,
    /// The streets around him, for pages with a map.
    pub land: Option<Land<'a>>,
    /// What is chosen on this page, unless it only slides away, and what a list has moved up for.
    pub cursor: Option<usize>,
    pub at: usize,
    /// How far such a list has really moved by now, where it moves smoothly: see [`moves_to`].
    pub moved: f32,
}

/// Where a list that moves smoothly is once it rests: at one of its rows.
pub fn moves_to(page: Page, at: usize) -> f32 {
    if page == Page::Feed { (at / PHOTOS) as f32 } else { at as f32 }
}

/// Whether the clock and the battery are light on this page.
pub fn is_dark(page: Page) -> bool {
    matches!(page, Page::Home | Page::Album | Page::Photo(_) | Page::Clubs | Page::Camera | Page::Driver)
}

/// The colour below a page.
pub fn paper(page: Page) -> Color32 {
    match page {
        Page::Contacts | Page::Letters(_) | Page::Messages | Page::Chat(_) => WHITE,
        Page::RydeGo | Page::Mark | Page::With(_) => rgb(236, 235, 230),
        Page::Driver => rgb(35, 39, 48),
        Page::Album | Page::Photo(_) | Page::Camera => rgb(0, 0, 0),
        it if it.is_pamer() => WHITE,
        Page::Clubs => rgb(16, 13, 26),
        _ => PAPER,
    }
}

/// Where an app is on the home screen, to grow out of it.
pub fn icon_at(pen: &Pen, facts: &Facts, app: App) -> Rect {
    const SIDE: f32 = 72.0;
    let place = App::all(facts).iter().position(|it| *it == app).unwrap_or(0);
    let left = 20.0 + (GLASS.x - 40.0 - SIDE) * (place % COLUMNS) as f32 / (COLUMNS - 1) as f32;
    pen.rect(left, 250.0 + 112.0 * (place / COLUMNS) as f32, SIDE, SIDE)
}

impl View<'_> {
    pub fn draw(&self, page: Page) {
        if !matches!(page, Page::Home) {
            self.pen.fill(self.pen.page, super::pen::ROUND, paper(page));
        }
        match page {
            Page::Home => self.home(),
            Page::Contacts => self.contacts(),
            Page::Contact(who) => self.contact(who),
            Page::Letters(who) => {
                if let Some(it) = self.facts.contacts.get(who) {
                    self.letters(&it.name, &it.letters);
                }
            }
            Page::Messages => self.messages(),
            Page::Chat(who) => {
                if let Some(it) = self.facts.mail.get(who) {
                    self.letters(&it.from, &it.letters);
                }
            }
            Page::RydeGo | Page::Mark | Page::With(_) | Page::Driver => {
                self.streets(page);
                self.sheet(page, 0.0);
            }
            Page::Settings => self.settings(),
            Page::Wallpapers => self.wallpapers(),
            Page::Pamer | Page::Feed | Page::Post(_) => self.pamer(page),
            Page::Clubs => self.clubs(),
            Page::Bengkel => self.bengkel(),
            Page::Vehicle(which) => self.vehicle(which),
            Page::Offer(which) => self.offer(which),
            Page::Album => self.album(),
            Page::Photo(which) => self.photo(which),
            Page::Camera => {}
        }
    }

    pub(super) fn is_chosen(&self, place: usize) -> bool {
        self.cursor == Some(place)
    }

    /// A soft light around what is chosen, that breathes.
    pub(super) fn choice(&self, rect: Rect, round: f32, colour: Color32) {
        let breathes = 0.80 + 0.20 * (4.0 * self.pen.clock).sin();
        self.pen.ring(rect.expand(1.5 * self.pen.unit), round + 1.5, 2.8, colour.gamma_multiply(breathes));
    }

    /// Something that one can press.
    pub(super) fn button(&self, rect: Rect, place: Option<usize>, words: &str, [colour, ink]: [Color32; 2], ring: Color32) {
        self.pen.fill(rect, 15.0, colour);
        if place.is_some_and(|it| self.is_chosen(it)) {
            self.choice(rect, 15.0, ring);
        }
        self.pen.text(rect.center(), Align2::CENTER_CENTER, words, self.pen.heavy(17.5), ink);
    }

    fn home(&self) {
        let pen = &self.pen;
        walls::draw(pen, self.phone.wallpaper, pen.page, super::pen::ROUND, 18);
        // What time it is, and what the weather is like where he is.
        let card = pen.rect(16.0, 66.0, GLASS.x - 32.0, 108.0);
        pen.fill(card, 26.0, Color32::from_black_alpha(92));
        pen.painter.rect_stroke(card, 26.0 * pen.unit, Stroke::new(pen.unit.max(1.0), Color32::from_white_alpha(38)), egui::StrokeKind::Inside);
        pen.text(card.min + vec2(18.0, 44.0) * pen.unit, Align2::LEFT_CENTER, &self.moment.clock, pen.heavy(47.0), WHITE);
        pen.cut(card.min + vec2(20.0, 85.0) * pen.unit, Align2::LEFT_CENTER, &self.moment.place, pen.plain(15.5), WHITE.gamma_multiply(0.92), 140.0);
        self.weather(card);
        // And what he has with him.
        let card = pen.rect(16.0, 184.0, GLASS.x - 32.0, 46.0);
        pen.fill(card, 23.0, Color32::from_black_alpha(92));
        pen.painter.rect_stroke(card, 23.0 * pen.unit, Stroke::new(pen.unit.max(1.0), Color32::from_white_alpha(38)), egui::StrokeKind::Inside);
        coin(pen.painter, card.left_center() + vec2(24.0, 0.0) * pen.unit, 15.0 * pen.unit);
        pen.text(card.left_center() + vec2(48.0, 0.0) * pen.unit, Align2::LEFT_CENTER, &written(self.facts.rusos), pen.heavy(20.0), WHITE);
        pen.text(card.right_center() - vec2(18.0, 0.0) * pen.unit, Align2::RIGHT_CENTER, "Cash", pen.plain(15.5), WHITE.gamma_multiply(0.92));
        for (place, app) in App::all(self.facts).into_iter().enumerate() {
            let mut rect = icon_at(pen, self.facts, app);
            let chosen = self.is_chosen(place);
            if chosen {
                rect = rect.expand(4.0 * pen.unit);
                self.choice(rect, 0.225 * rect.width() / pen.unit, WHITE);
            }
            pen.shade(rect, 16.0, 0.4);
            icons::draw(pen, app, rect);
            // The one that is chosen can be read from afar.
            let (font, high) = if chosen { (pen.heavy(14.5), 13.0) } else { (pen.plain(13.0), 14.0) };
            let middle = pos2(rect.center().x, rect.bottom() + high * pen.unit);
            for by in [vec2(0.0, 1.0), vec2(0.0, 2.0), vec2(-1.0, 0.6), vec2(1.0, 0.6)] {
                pen.text(middle + by * pen.unit, Align2::CENTER_CENTER, app.title(), font.clone(), Color32::from_black_alpha(96));
            }
            pen.text(middle, Align2::CENTER_CENTER, app.title(), font, WHITE);
        }
    }

    /// In the right half of the card with the clock.
    fn weather(&self, card: Rect) {
        let (pen, moment) = (&self.pen, self.moment);
        let at = |x: f32, y: f32| card.min + vec2(x, y) * pen.unit;
        pen.text(at(250.0, 40.0), Align2::RIGHT_CENTER, &format!("{}°", moment.degrees), pen.plain(33.0), WHITE);
        let words = match moment.sky {
            Sky::Rain => "Rain",
            Sky::Clouds => "Cloudy",
            Sky::Clear if moment.night => "Clear",
            Sky::Clear => "Sunny",
        };
        let left = pen.text(at(250.0, 85.0), Align2::RIGHT_CENTER, words, pen.plain(15.5), WHITE.gamma_multiply(0.92)).left();
        let (middle, unit) = (pos2(left - 21.0 * pen.unit, at(0.0, 84.0).y), pen.unit);
        if moment.night {
            let moon: Vec<Pos2> = (0..=16).map(|it| 0.35 * std::f32::consts::PI + 1.5 * std::f32::consts::PI * it as f32 / 16.0).map(|it| middle + 9.0 * unit * Vec2::angled(it - 0.6)).collect();
            let inner: Vec<Pos2> = (0..=16).map(|it| 1.0 - (it as f32 / 8.0 - 1.0).powi(2)).zip(&moon).map(|(deep, edge)| *edge + (middle + vec2(5.0, -3.4) * unit - *edge) * 0.78 * deep).collect();
            pen.band(&moon, &inner, rgb(255, 238, 180));
        } else {
            for ray in 0..8 {
                let way = Vec2::angled(std::f32::consts::TAU * ray as f32 / 8.0) * unit;
                pen.painter.line_segment([middle + 9.0 * way, middle + 12.0 * way], Stroke::new(1.8 * unit, YELLOW));
            }
            pen.painter.circle_filled(middle, 6.8 * unit, YELLOW);
        }
        if moment.sky != Sky::Clear {
            for (x, y, radius) in [(-4.0, 4.0, 6.5), (4.0, 1.0, 8.0), (12.0, 4.5, 6.0), (4.0, 6.0, 5.5)] {
                pen.painter.circle_filled(middle + vec2(x, y) * unit, radius * unit, rgb(240, 244, 250));
            }
        }
        if moment.sky == Sky::Rain {
            for x in [-3.0, 4.0, 11.0] {
                pen.painter.line_segment([middle + vec2(x, 12.0) * unit, middle + vec2(x - 2.0, 17.0) * unit], Stroke::new(1.5 * unit, rgb(180, 214, 255)));
            }
        }
    }

    /// The way back, in the upper left corner.
    pub(super) fn back(&self, words: &str, colour: Color32) {
        let pen = &self.pen;
        pen.sign(Sign::Backwards, pen.at(23.0, 66.0), 19.0, colour);
        pen.text(pen.at(35.0, 66.0), Align2::LEFT_CENTER, words, pen.plain(17.0), colour);
    }

    fn title(&self, words: &str) {
        self.pen.text(self.pen.at(18.0, 86.0), Align2::LEFT_CENTER, words, self.pen.heavy(31.0), INK);
    }

    /// Rows below each other. Longer lists move up as far as what is chosen needs it.
    pub(super) fn list(&self, count: usize, high: f32, top: f32, draw: impl Fn(usize, Rect)) {
        let pen = &self.pen;
        let room = FOOT - top - ENDS;
        let fit = (room / high).floor().max(1.0) as usize;
        let first = (self.at + 1).saturating_sub(fit);
        for place in first..count.min(first + fit) {
            draw(place, pen.rect(8.0, top + high * (place - first) as f32, GLASS.x - 16.0, high));
        }
        if count > fit {
            // How far down the list one is.
            let (bar, long) = (fit as f32 / count as f32 * room, first as f32 / count as f32 * room);
            pen.fill(pen.rect(GLASS.x - 6.0, top + long, 3.0, bar), 1.5, Color32::from_black_alpha(60));
        }
    }

    pub(super) fn row(&self, place: usize, row: Rect, colour: Color32) {
        if self.is_chosen(place) {
            let row = row.shrink(1.5 * self.pen.unit);
            self.pen.fill(row, 14.0, colour.gamma_multiply(0.13));
            self.choice(row.shrink(1.5 * self.pen.unit), 12.0, colour);
        } else {
            self.line(row.left() + 62.0 * self.pen.unit, row.right(), row.bottom());
        }
    }

    pub(super) fn line(&self, from: f32, to: f32, y: f32) {
        self.pen.painter.hline(from..=to, y, Stroke::new(self.pen.unit.max(1.0) * 0.8, LINE));
    }

    fn contacts(&self) {
        let pen = &self.pen;
        self.title("Contacts");
        self.list(self.facts.contacts.len(), 68.0, 116.0, |place, row| {
            self.row(place, row, GREEN);
            let it = &self.facts.contacts[place];
            pen.face(row.left_center() + vec2(36.0, 0.0) * pen.unit, &it.name, 23.0);
            pen.cut(row.left_center() + vec2(70.0, -10.0) * pen.unit, Align2::LEFT_CENTER, &it.name, pen.heavy(18.5), INK, 200.0);
            pen.cut(row.left_center() + vec2(70.0, 12.0) * pen.unit, Align2::LEFT_CENTER, &it.about, pen.plain(14.0), GREY, 200.0);
        });
    }

    fn contact(&self, who: usize) {
        let pen = &self.pen;
        let Some(it) = self.facts.contacts.get(who) else { return };
        self.back("Contacts", BLUE);
        pen.face(pen.at(150.0, 188.0), &it.name, 64.0);
        pen.text(pen.at(150.0, 284.0), Align2::CENTER_CENTER, &it.name, pen.heavy(29.0), INK);
        pen.text(pen.at(150.0, 314.0), Align2::CENTER_CENTER, &it.about, pen.plain(16.0), GREY);
        for (place, (sign, words, colour)) in [(Sign::Call, "Call", GREEN), (Sign::Bubble, "Message", BLUE)].into_iter().enumerate() {
            let card = pen.rect(18.0 + 137.0 * place as f32, 346.0, 127.0, 82.0);
            let chosen = self.is_chosen(place);
            pen.fill(card, 18.0, if chosen { colour } else { WHITE });
            if chosen {
                self.choice(card, 18.0, colour);
            }
            let ink = if chosen { WHITE } else { colour };
            pen.sign(sign, card.center() - vec2(0.0, 11.0) * pen.unit, 27.0, ink);
            pen.text(card.center() + vec2(0.0, 23.0) * pen.unit, Align2::CENTER_CENTER, words, pen.heavy(15.0), ink);
        }
    }

    /// Everybody who has written to him, whoever wrote last at the top, with what that was.
    fn messages(&self) {
        let pen = &self.pen;
        self.title("Messages");
        let all = self.facts.mailbox();
        self.list(all.len(), 68.0, 116.0, |place, row| {
            self.row(place, row, BLUE);
            let it = &self.facts.mail[all[place]];
            pen.face(row.left_center() + vec2(36.0, 0.0) * pen.unit, &it.from, 23.0);
            pen.cut(row.left_center() + vec2(70.0, -10.0) * pen.unit, Align2::LEFT_CENTER, &it.from, pen.heavy(18.5), INK, 120.0);
            pen.cut(row.right_center() + vec2(-14.0, -10.0) * pen.unit, Align2::RIGHT_CENTER, &it.about, pen.plain(12.5), GREY, 86.0);
            let last = it.letters.last().map_or("", String::as_str);
            pen.cut(row.left_center() + vec2(70.0, 12.0) * pen.unit, Align2::LEFT_CENTER, last, pen.plain(14.0), GREY, 204.0);
        });
        if all.is_empty() {
            pen.lines(pen.at(150.0, 330.0), "No messages yet.", pen.plain(16.0), GREY, 230.0);
        }
    }

    /// What somebody has written, the newest at the bottom.
    fn letters(&self, name: &str, letters: &[String]) {
        let pen = &self.pen;
        let mut foot = FOOT - 40.0;
        for text in letters.iter().rev() {
            let galley = pen.galley(text, pen.plain(16.0), INK, GLASS.x - 90.0);
            let high = galley.size().y / pen.unit;
            let at = pen.at(30.0, foot - high);
            let bubble = Rect::from_min_size(at, galley.size()).expand2(vec2(14.0, 10.0) * pen.unit);
            if bubble.bottom() < pen.at(0.0, 130.0).y {
                break;
            }
            let grey = rgb(233, 233, 236);
            pen.fill(bubble, 19.0, grey);
            // The little tail of whoever speaks.
            let end = bubble.left_bottom();
            pen.shape(end + vec2(4.0, -7.0) * pen.unit, &[end + vec2(1.0, -16.0) * pen.unit, end + vec2(-6.0, 0.5) * pen.unit, end + vec2(14.0, -2.0) * pen.unit], grey);
            pen.painter.galley(at, galley, INK);
            foot -= high + 34.0;
        }
        if letters.is_empty() {
            pen.lines(pen.at(150.0, 330.0), "No messages yet.", pen.plain(16.0), GREY, 230.0);
        }
        // Whatever is too long goes on behind the head of the page.
        pen.painter.rect_filled(pen.rect(0.0, 0.0, GLASS.x, 126.0), 0.0, rgb(247, 247, 249));
        self.line(pen.page.left(), pen.page.right(), pen.at(0.0, 126.0).y);
        self.back("", BLUE);
        pen.face(pen.at(150.0, 78.0), name, 21.0);
        pen.text(pen.at(150.0, 112.0), Align2::CENTER_CENTER, name, pen.heavy(14.5), INK);
    }

    /// Only what one can really change.
    fn settings(&self) {
        const ROW: f32 = 62.0;
        let pen = &self.pen;
        self.title("Settings");
        let card = pen.rect(14.0, 118.0, GLASS.x - 28.0, 2.0 * ROW);
        pen.fill(card, 16.0, WHITE);
        self.line(card.left() + 60.0 * pen.unit, card.right(), card.center().y);
        for (place, name) in ["Wallpaper", "Sound"].into_iter().enumerate() {
            let row = pen.rect(14.0, 118.0 + ROW * place as f32, GLASS.x - 28.0, ROW);
            if self.is_chosen(place) {
                pen.fill(row, 16.0, BLUE.gamma_multiply(0.13));
                self.choice(row, 16.0, BLUE);
            }
            let icon = Rect::from_center_size(row.left_center() + vec2(32.0, 0.0) * pen.unit, Vec2::splat(35.0 * pen.unit));
            pen.fill(icon, 9.0, if place == 0 { rgb(44, 190, 224) } else { RED });
            pen.text(row.left_center() + vec2(60.0, 0.0) * pen.unit, Align2::LEFT_CENTER, name, pen.plain(18.0), INK);
            if place == 0 {
                (0..6).for_each(|petal| {
                    let way = Vec2::angled(std::f32::consts::TAU * petal as f32 / 6.0) * pen.unit;
                    pen.painter.circle_filled(icon.center() + 6.2 * way, 3.8 * pen.unit, WHITE);
                });
                pen.text(row.right_center() - vec2(28.0, 0.0) * pen.unit, Align2::RIGHT_CENTER, walls::NAMES[self.phone.wallpaper], pen.plain(16.0), GREY);
                pen.sign(Sign::Onwards, row.right_center() - vec2(15.0, 0.0) * pen.unit, 13.0, rgb(190, 190, 196));
            } else {
                pen.sign(Sign::Bell, icon.center(), 21.0, WHITE);
                self.switch(row.right_center() - vec2(39.0, 0.0) * pen.unit, !self.phone.silent);
            }
        }
        let words = if self.phone.silent { "Messages come without a sound." } else { "It rings when somebody writes." };
        pen.text(card.left_bottom() + vec2(16.0, 18.0) * pen.unit, Align2::LEFT_CENTER, words, pen.plain(13.5), GREY);
    }

    fn switch(&self, middle: Pos2, on: bool) {
        let pen = &self.pen;
        let rect = Rect::from_center_size(middle, vec2(50.0, 30.0) * pen.unit);
        pen.fill(rect, 15.0, if on { GREEN } else { rgb(222, 222, 227) });
        let knob = middle + vec2(if on { 10.0 } else { -10.0 }, 0.0) * pen.unit;
        pen.painter.circle_filled(knob + vec2(0.0, 1.2) * pen.unit, 13.0 * pen.unit, Color32::from_black_alpha(40));
        pen.painter.circle_filled(knob, 13.0 * pen.unit, WHITE);
    }

    fn wallpapers(&self) {
        let pen = &self.pen;
        self.back("Settings", BLUE);
        pen.text(pen.at(GLASS.x - 18.0, 66.0), Align2::RIGHT_CENTER, "Wallpaper", pen.heavy(17.0), INK);
        let (wide, high) = (80.0, 146.0);
        for (place, name) in walls::NAMES.iter().enumerate() {
            let (column, line) = ((place % WALLS) as f32, (place / WALLS) as f32);
            let rect = pen.rect(17.0 + 93.0 * column, 92.0 + 172.0 * line, wide, high);
            pen.shade(rect, 12.0, 0.25);
            let inside = pen.painter.with_clip_rect(rect.intersect(pen.painter.clip_rect()));
            walls::draw(&Pen { painter: &inside, ..*pen }, place, rect, 12.0, 8);
            if self.is_chosen(place) {
                self.choice(rect, 12.0, BLUE);
            }
            if self.phone.wallpaper == place {
                let at = rect.right_bottom() - vec2(13.0, 13.0) * pen.unit;
                pen.painter.circle_filled(at, 9.5 * pen.unit, WHITE);
                pen.painter.circle_filled(at, 8.0 * pen.unit, BLUE);
                pen.sign(Sign::Tick, at, 10.0, WHITE);
            }
            pen.text(rect.center_bottom() + vec2(0.0, 10.0) * pen.unit, Align2::CENTER_CENTER, name, pen.plain(12.5), GREY);
        }
    }

    /// Before the first club there is nothing in it, and then it isn't on the phone either.
    fn clubs(&self) {
        let pen = &self.pen;
        pen.smooth(pen.page, super::pen::ROUND, [6, 10], |x, y| mixed(rgb(40, 26, 70), rgb(10, 8, 18), y + 0.2 * x));
        pen.text(pen.at(18.0, 86.0), Align2::LEFT_CENTER, "Clubs", pen.heavy(31.0), WHITE);
        pen.lines(pen.at(150.0, 300.0), "Your clubs will be here.", pen.plain(17.0), WHITE.gamma_multiply(0.7), 220.0);
    }

    fn album(&self) {
        let pen = &self.pen;
        pen.text(pen.at(18.0, 86.0), Align2::LEFT_CENTER, "Album", pen.heavy(31.0), WHITE);
        if self.photos.is_empty() {
            pen.lines(pen.at(150.0, 300.0), "No pictures yet. Take one with the camera.", pen.plain(16.0), GREY, 210.0);
        }
        let side = (GLASS.x - 4.0) / PHOTOS as f32;
        let fit = PHOTOS * 5;
        let first = (self.at / PHOTOS + 1).saturating_sub(5) * PHOTOS;
        for (place, picture) in self.photos.iter().enumerate().skip(first).take(fit) {
            let at = place - first;
            let rect = pen.rect(1.0 + (side + 1.0) * (at % PHOTOS) as f32, 112.0 + (side + 1.0) * (at / PHOTOS) as f32, side, side);
            self.picture(picture, rect, true);
            if self.is_chosen(place) {
                self.choice(rect.shrink(3.0 * pen.unit), 2.0, YELLOW);
            }
        }
    }

    fn photo(&self, which: usize) {
        self.back("Album", BLUE);
        let Some(picture) = self.photos.get(which) else { return };
        self.picture(picture, self.pen.rect(0.0, 200.0, GLASS.x, GLASS.x * 0.75), false);
        self.pen.text(self.pen.at(GLASS.x - 18.0, 66.0), Align2::RIGHT_CENTER, &format!("{} of {}", which + 1, self.photos.len()), self.pen.heavy(17.0), WHITE);
    }

    /// One of his pictures: all of it, or as much as fills the rectangle.
    pub(super) fn picture(&self, picture: &TextureHandle, rect: Rect, fills: bool) {
        let size = picture.resolution_vec2();
        let (own, wants) = (size.x / size.y.max(1.0), rect.width() / rect.height());
        let half = 0.5 * if own > wants { vec2(wants / own, 1.0) } else { vec2(1.0, own / wants) };
        let (rect, uv) = if fills {
            (rect, Rect::from_center_size(pos2(0.5, 0.5), 2.0 * half))
        } else {
            let fits = if own > wants { vec2(rect.width(), rect.width() / own) } else { vec2(rect.height() * own, rect.height()) };
            (Rect::from_center_size(rect.center(), fits), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)))
        };
        self.pen.painter.image(picture.id(), rect, uv, WHITE);
    }
}
