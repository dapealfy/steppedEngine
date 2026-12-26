//! Pamer on his phone: what others have posted, one below the other in its first tab and as small
//! pictures in its second one, and a single post with all that others have written below it. He
//! only looks.

use std::sync::Arc;

use egui::epaint::Shadow;
use egui::{Align2, Color32, Galley, Rect, Stroke, pos2, vec2};
use studio_play::phone::{PHOTOS, Page};

use super::icons;
use super::pages::{View, WHITE};
use super::pen::{FOOT, GLASS, GREY, INK, Pen, Sign, YELLOW};
use crate::play::pamer::{Kind, Post, ago};

/// Where the name of the app ends, and where its tabs begin.
const TOP: f32 = 92.0;
const TABS: f32 = FOOT - 50.0;
/// How high the line with the name above a picture is.
const HEAD: f32 = 48.0;
/// What lies between two small pictures.
const GAP: f32 = 2.0;
const WAITS: Color32 = Color32::from_rgb(226, 226, 230);
/// The colour of a tab that is not open.
const AWAY: Color32 = Color32::from_rgb(150, 150, 156);

/// Between two places of a list that lie beside each other.
fn between(moved: f32, at: impl Fn(usize) -> f32) -> f32 {
    let (low, share) = (moved.max(0.0).floor(), moved.max(0.0).fract());
    at(low as usize) * (1.0 - share) + at(low as usize + 1) * share
}

impl View<'_> {
    pub(super) fn pamer(&self, page: Page) {
        let pen = &self.pen;
        let foot = if let Page::Post(_) = page { FOOT } else { TABS };
        let room = pen.rect(0.0, TOP, GLASS.x, foot - TOP);
        let inside = pen.painter.with_clip_rect(room.intersect(pen.painter.clip_rect()));
        let view = View { pen: Pen { painter: &inside, ..*pen }, ..*self };
        match page {
            Page::Pamer => view.posts(),
            Page::Feed => view.grid(),
            Page::Post(which) => {
                if let Some(it) = self.posts.get(which) {
                    view.post(it);
                }
            }
            _ => {}
        }
        self.frame(page);
    }

    /// What does not move with a page: the name of the app, and its tabs.
    pub(super) fn frame(&self, page: Page) {
        let pen = &self.pen;
        pen.painter.rect_filled(pen.rect(0.0, 0.0, GLASS.x, TOP), 0.0, WHITE);
        self.line(pen.page.left(), pen.page.right(), pen.at(0.0, TOP).y);
        if let Page::Post(_) = page {
            pen.sign(Sign::Backwards, pen.at(23.0, 71.0), 19.0, INK);
            pen.text(pen.at(150.0, 71.0), Align2::CENTER_CENTER, "Post", pen.heavy(18.0), INK);
            return;
        }
        let logo = pen.rect(13.0, 57.0, 27.0, 27.0);
        pen.gradient(logo, 7.0, icons::PAMER);
        icons::pamer(pen, logo.min, logo.width());
        pen.text(pen.at(48.0, 71.0), Align2::LEFT_CENTER, "Pamer", pen.heavy(23.0), INK);
        pen.painter.rect_filled(pen.rect(0.0, TABS, GLASS.x, FOOT - TABS), 0.0, WHITE);
        self.line(pen.page.left(), pen.page.right(), pen.at(0.0, TABS).y);
        for (x, sign, words, tab) in [(85.0, Sign::Home, "Home", Page::Pamer), (215.0, Sign::Grid, "Feed", Page::Feed)] {
            let ink = if page == tab { INK } else { AWAY };
            pen.sign(sign, pen.at(x, TABS + 18.0), 22.0, ink);
            pen.text(pen.at(x, TABS + 38.5), Align2::CENTER_CENTER, words, if page == tab { pen.heavy(12.5) } else { pen.plain(12.5) }, ink);
        }
    }

    /// As much of its picture as fills a square, or something grey until it is there.
    fn shown(&self, post: &Post, rect: Rect, plays: bool) {
        let painter = self.pen.painter;
        match &post.image {
            Some(it) => {
                let part = post.part(if plays { self.pen.clock } else { 0.0 });
                painter.image(it.id(), rect, part, WHITE);
            }
            None => {
                painter.rect_filled(rect, 0.0, WAITS);
            }
        }
    }

    /// A small sign in the upper right corner of whatever moves.
    fn plays(&self, rect: Rect, size: f32) {
        let pen = &self.pen;
        let at = pos2(rect.right(), rect.top()) + vec2(-0.8, 0.8) * size * pen.unit;
        pen.painter.circle_filled(at, 0.62 * size * pen.unit, Color32::from_black_alpha(120));
        pen.sign(Sign::Play, at, 0.62 * size, WHITE);
    }

    fn caption(&self, post: &Post) -> Arc<Galley> {
        self.pen.said(&post.author, &post.caption, 14.5, GLASS.x - 26.0)
    }

    /// How high a post is in the first tab, with its picture and all of its words.
    fn high(&self, post: &Post) -> f32 {
        HEAD + GLASS.x + 12.0 + self.caption(post).size().y / self.pen.unit + 48.0
    }

    /// Who has posted something and where, its picture, and what they say about it. Returns where that
    /// ends.
    fn card(&self, post: &Post, top: f32, plays: bool) -> f32 {
        let pen = &self.pen;
        pen.face(pen.at(27.0, top + 0.5 * HEAD), &post.author, 16.0);
        pen.cut(pen.at(52.0, top + 16.5), Align2::LEFT_CENTER, &post.author, pen.heavy(15.5), INK, 176.0);
        let place = if post.kind == Kind::Promo { format!("Sponsored · {}", post.place) } else { post.place.clone() };
        pen.cut(pen.at(52.0, top + 34.0), Align2::LEFT_CENTER, &place, pen.plain(12.5), GREY, 236.0);
        pen.text(pen.at(GLASS.x - 13.0, top + 16.5), Align2::RIGHT_CENTER, &ago(post.age), pen.plain(12.5), GREY);
        let picture = pen.rect(0.0, top + HEAD, GLASS.x, GLASS.x);
        self.shown(post, picture, plays);
        if post.moves {
            self.plays(picture, 22.0);
        }
        let caption = self.caption(post);
        let y = top + HEAD + GLASS.x + 12.0;
        let high = caption.size().y / pen.unit;
        pen.painter.galley(pen.at(13.0, y), caption, INK);
        y + high
    }

    /// The first tab: the one that is chosen is at the top.
    fn posts(&self) {
        let pen = &self.pen;
        if self.posts.is_empty() {
            return;
        }
        let first = (self.moved.max(0.0) as usize).min(self.posts.len() - 1);
        let mut top = TOP - (self.moved - first as f32).clamp(0.0, 1.0) * self.high(&self.posts[first]);
        for (place, post) in self.posts.iter().enumerate().skip(first) {
            if top > TABS {
                break;
            }
            let foot = self.card(post, top, place == self.at);
            let words = match post.comments.len() {
                0 => "No comments yet".into(),
                1 => "1 comment".into(),
                it => format!("{it} comments"),
            };
            let words = pen.text(pen.at(33.0, foot + 16.0), Align2::LEFT_CENTER, &words, pen.plain(13.5), GREY);
            pen.sign(Sign::Bubble, pen.at(20.0, foot + 16.5), 13.0, GREY);
            if self.is_chosen(place) && !post.comments.is_empty() {
                // What the key does that opens things.
                pen.sign(Sign::Onwards, words.right_center() + vec2(9.0, 0.5) * pen.unit, 9.0, GREY);
            }
            top += self.high(post);
            self.line(pen.page.left(), pen.page.right(), pen.at(0.0, top).y);
        }
        if self.moved < 0.5 && self.posts.len() > 1 {
            return;
        }
        // How far down one is.
        let (room, all) = (TABS - TOP, self.posts.len() as f32);
        pen.fill(pen.rect(GLASS.x - 5.0, TOP + room * self.moved / all, 3.0, (room / all).max(16.0)), 1.5, Color32::from_black_alpha(70));
    }

    /// The second tab.
    fn grid(&self) {
        let pen = &self.pen;
        let side = (GLASS.x - GAP * (PHOTOS - 1) as f32) / PHOTOS as f32;
        let step = side + GAP;
        // Up as far as the chosen row needs it, with a part of the next one below.
        let lifts = between(self.moved, |row| ((row + 1) as f32 * step + 0.35 * side - (TABS - TOP)).max(0.0));
        let last = self.facts.feed.len().div_ceil(PHOTOS) as f32 * step - (TABS - TOP);
        let lifts = lifts.min(last.max(0.0));
        let mut chosen = None;
        for (place, post) in self.facts.feed.iter().enumerate().filter_map(|(place, it)| Some((place, self.posts.get(*it)?))) {
            let rect = pen.rect((place % PHOTOS) as f32 * step, TOP + (place / PHOTOS) as f32 * step - lifts, side, side);
            if rect.bottom() < pen.at(0.0, TOP).y || rect.top() > pen.at(0.0, TABS).y {
                continue;
            }
            self.shown(post, rect, self.is_chosen(place));
            if post.moves {
                self.plays(rect, 15.0);
            }
            chosen = chosen.or(self.is_chosen(place).then_some(rect));
        }
        if let Some(rect) = chosen {
            pen.painter.add(Shadow { offset: [0, 0], blur: (10.0 * pen.unit) as u8, spread: 0, color: Color32::from_black_alpha(150) }.as_shape(rect, 0.0));
            // It lies on top of those around it, but not of its own shade.
            if let Some(post) = self.cursor.and_then(|it| self.posts.get(*self.facts.feed.get(it)?)) {
                self.shown(post, rect, true);
                if post.moves {
                    self.plays(rect, 15.0);
                }
            }
            self.choice(rect.shrink(3.0 * pen.unit), 2.0, YELLOW);
        }
    }

    /// What somebody has written, how high that is, and where the letters begin in it.
    fn comment(&self, (who, words): &(String, String)) -> (Arc<Galley>, f32) {
        let galley = self.pen.said(who, words, 14.5, GLASS.x - 68.0);
        let high = (galley.size().y / self.pen.unit + 18.0).max(42.0);
        (galley, high)
    }

    /// One of them, with all that is below it. The comments move up as far as it takes to see the one
    /// that is chosen.
    fn post(&self, post: &Post) {
        const REST: f32 = 24.0;
        let pen = &self.pen;
        let comments: Vec<_> = post.comments.iter().map(|it| self.comment(it)).collect();
        let head = self.high(post) - 48.0 + REST;
        let until = |place: usize| head + comments.iter().take(place).map(|it| it.1).sum::<f32>();
        let lifts = between(self.moved, |place| if place == 0 { 0.0 } else { (until(place) + 12.0 - (FOOT - TOP)).max(0.0) });
        let foot = self.card(post, TOP - lifts, true);
        self.line(pen.at(13.0, 0.0).x, pen.at(GLASS.x - 13.0, 0.0).x, pen.at(0.0, foot + 0.55 * REST).y);
        for (place, (galley, high)) in comments.iter().enumerate() {
            let top = TOP - lifts + until(place);
            if top > FOOT || top + high < TOP {
                continue;
            }
            if self.is_chosen(place + 1) {
                pen.fill(pen.rect(6.0, top, GLASS.x - 12.0, *high), 10.0, Color32::from_rgb(240, 240, 244));
            }
            pen.face(pen.at(29.0, top + 21.0), &post.comments[place].0, 14.0);
            let lines = galley.size().y / pen.unit;
            let at = pen.at(52.0, top + (21.0 - 0.5 * lines).max(9.0));
            pen.painter.galley(at, galley.clone(), INK);
        }
        if comments.is_empty() {
            pen.lines(pen.at(150.0, foot + REST + 14.0), "No comments yet.", pen.plain(15.0), GREY, 230.0);
        }
        // Without this one would not know that there are more of them below.
        let left = until(comments.len()) + 12.0 - lifts - (FOOT - TOP);
        if left > 6.0 {
            let strip = pen.rect(0.0, FOOT - 34.0, GLASS.x, 34.0);
            pen.smooth(strip, 0.0, [1, 4], |_, y| WHITE.gamma_multiply(y));
            let at = strip.center_bottom() - vec2(0.0, 11.0) * pen.unit;
            let wing = |x: f32| at + vec2(x, -5.0) * pen.unit;
            pen.painter.add(egui::Shape::line(vec![wing(-8.0), at, wing(8.0)], Stroke::new(2.0 * pen.unit, GREY)));
        }
    }
}

