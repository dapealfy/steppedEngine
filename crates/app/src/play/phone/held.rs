//! His hand with the phone in front of the player. It is a model of its own, which the renderer draws
//! close to the camera: here it comes up and goes away again, sways along with his steps, and
//! moves its thumb with the keys. Its glass shows a page that is drawn far beside the window.

use egui::{Rect, Vec2, pos2, vec2};
use glam::camera::rh;
use glam::{EulerRot, Mat4, Quat, UVec2, uvec2, vec3};
use studio_play::Play;
use studio_play::phone::{Phone, Press};
use studio_render::Grip;

use super::{GLASS, eased};

/// The page is drawn there, in points. No window is that wide.
const FAR: f32 = 8192.0;
/// So many times as fine as one sees it, so that small words stay sharp however he holds it.
const FINER: f32 = 1.5;
/// How much of the window's height the lens sees that looks at his hand, as an angle, and how far
/// away he holds it, in metres.
const LENS: f32 = std::f32::consts::FRAC_PI_4;
const AWAY: f32 = 0.33;
/// Half the size of the phone and the height of its glass, in metres.
const HALF: Vec2 = vec2(0.0357, 0.0772);
const HIGH: f32 = 0.1362;
/// Between the phone and the right side of the window is room for the ball of his thumb, and it is
/// so far below the middle.
const PALM: f32 = 0.052;
const LOWER: f32 = 0.030;
/// What else has to be in the picture: his fingers at its left side, and how far it sways.
const AROUND: Vec2 = vec2(0.055, 0.036);
/// So far to the left of where it is held its left edge gets, as it is a little tilted and sways.
const SWAYS: f32 = 0.007;
/// Seconds in which his thumb goes to a key, and back.
const TAPS: [f32; 2] = [0.045, 0.16];
/// It stays there for so long at least.
const STAYS: f32 = 0.07;

/// What the renderer has to draw in this frame: how he holds it, and how many pixels his hand and
/// the page have.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub grip: Grip,
    pub size: UVec2,
    pub page: UVec2,
}

#[derive(Default)]
pub struct Held {
    clock: f32,
    /// For how long each of the moves of his thumb goes on, and how far it has come with it.
    taps: [f32; 5],
    thumb: [f32; 5],
    /// How the camera looked in the frame before, and how fast it turns by now, right and up.
    looked: Option<(f32, f32)>,
    turns: glam::Vec2,
    /// How much he sways with his steps, from 0 to 2 for a run.
    walks: f32,
    /// It has been in the picture in the frame before.
    seen: bool,
}

impl Held {
    /// A key was pressed, and his thumb does it.
    pub fn tap(&mut self, press: Press) {
        let which = match press {
            Press::Up => 0,
            Press::Down | Press::Away => 1,
            Press::Left | Press::Back => 2,
            Press::Right => 3,
            Press::Choose => 4,
        };
        self.taps[which] = STAYS;
    }

    /// He does not hold it any more.
    pub fn rest(&mut self) {
        *self = Self { clock: self.clock, ..Self::default() };
    }

    /// How he holds it in a window that is `whole`, with `scale` pixels to a point: what there is to
    /// draw, where in the window that belongs, and where the page is drawn.
    pub fn hold(&mut self, (whole, scale): (Rect, f32), play: &Play, phone: &Phone, seconds: f32) -> (Shot, Rect, Rect) {
        self.clock += seconds;
        self.move_thumb(phone, seconds);
        let view = play.view();
        let (stride, pace) = play.steps();
        let status = play.status();
        let steps = if status.driving { 0.0 } else { (pace / 1.45).min(2.0) };
        self.walks += (steps - self.walks) * soon(seconds, 0.12);
        let way = (view.heading, view.pitch);
        if let Some(before) = self.looked.replace(way).filter(|_| seconds > 0.0) {
            let right = (way.0 - before.0 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let now = (glam::vec2(right, way.1 - before.1) / seconds).clamp_length_max(5.0);
            self.turns += (now - self.turns) * soon(seconds, 0.09);
        }
        let all = (whole.size() * scale).round();
        let (lens, from) = lens(all);
        let size = (all - from).max(Vec2::splat(1.0));
        let grip = Grip {
            place: self.place(phone, across(all), stride, status.speed),
            lens,
            thumb: self.thumb,
            stands: view.eye,
            ahead: 0.9,
            shines: eased(phone.up()),
            window: (glam::vec2(from.x, from.y) / glam::vec2(all.x, all.y), glam::vec2(size.x, size.y) / glam::vec2(all.x, all.y)),
            seconds: self.seen.then_some(seconds),
        };
        self.seen = true;
        let fine = (all.y * HIGH / tall() * FINER).round().max(8.0);
        let page = uvec2((fine * GLASS.x / GLASS.y).round() as u32, fine as u32);
        let shot = Shot { grip, size: uvec2(size.x as u32, size.y as u32), page };
        let there = Rect::from_min_size(whole.min + from / scale, size / scale);
        let paper = Rect::from_min_size(pos2(FAR, 0.0), vec2(page.x as f32, page.y as f32) / scale);
        (shot, there, paper)
    }

    fn move_thumb(&mut self, phone: &Phone, seconds: f32) {
        if phone.pulled() > 0.0 {
            self.tap(Press::Down);
        }
        for (tap, thumb) in self.taps.iter_mut().zip(&mut self.thumb) {
            let (to, takes) = if *tap > 0.0 { (1.0, TAPS[0]) } else { (0.0, TAPS[1]) };
            *thumb += (to - *thumb) * soon(seconds, 0.45 * takes);
            *tap = (*tap - seconds).max(0.0);
        }
        // It can only be in one place.
        let all: f32 = self.thumb.iter().sum();
        if all > 1.0 {
            self.thumb.iter_mut().for_each(|it| *it /= all);
        }
    }

    /// From the frame of the phone into that of the camera.
    fn place(&self, phone: &Phone, wide: f32, stride: f32, speed: f32) -> Mat4 {
        let below = 1.0 - phone.up();
        let sinks = (phone.pulled() - 0.35).max(0.0);
        let (slow, walks) = (self.clock * 1.35, self.walks);
        // He breathes, and with each step it goes down a little and to the other side.
        let mut at = vec3(0.5 * wide - PALM - HALF.x, -LOWER, -AWAY);
        at += vec3(0.0005 * (0.7 * slow).sin(), 0.0008 * slow.sin(), 0.0);
        at += walks * vec3(0.0022 * stride.sin(), -0.0021 * (2.0 * stride).cos(), 0.0008 * stride.cos());
        // On the road it trembles.
        let shakes = (speed / 90.0).min(1.0) * 0.0005;
        at += shakes * vec3((31.0 * self.clock).sin(), (43.0 * self.clock + 1.3).sin(), 0.0);
        // It lags behind the view as that turns.
        let lags = self.turns * glam::vec2(0.0045, 0.0040);
        at += vec3(-lags.x, -lags.y, 0.0);
        at += vec3(0.020, -0.235, 0.020) * below + vec3(0.0, -0.030, 0.0) * sinks;
        let turn = Quat::from_euler(
            EulerRot::ZYX,
            0.070 + 0.006 * walks * stride.sin() - 0.012 * self.turns.x - 0.30 * below,
            -0.150 + 0.020 * self.turns.x + 0.20 * below,
            -0.110 - 0.010 * self.turns.y + 0.004 * slow.sin() - 0.55 * below - 0.15 * sinks,
        );
        Mat4::from_rotation_translation(turn, at)
    }
}

/// How much of the world is in the picture where he holds it, in metres: from top to bottom, and in a
/// window of that size from side to side.
fn tall() -> f32 {
    2.0 * AWAY * (0.5 * LENS).tan()
}

fn across(window: Vec2) -> f32 {
    tall() * window.x / window.y
}

/// How much of the right side of a window that is so high his phone covers while he holds it.
pub fn wide(high: f32) -> f32 {
    high * (2.0 * HALF.x + PALM + SWAYS) / tall()
}

/// Only the lower right part of the window is drawn anew: the lens for that, and the whole pixel at
/// which it begins.
fn lens(window: Vec2) -> (Mat4, Vec2) {
    let shares = vec2(1.0 - (2.0 * HALF.x + PALM + AROUND.x) / across(window), 0.5 - (HALF.y + AROUND.y - LOWER) / tall());
    let from = (window * shares.max(Vec2::ZERO)).floor();
    (cropped(rh::proj::directx::perspective(LENS, window.x / window.y, 0.04, 3.0), from / window), from)
}

fn soon(seconds: f32, takes: f32) -> f32 {
    1.0 - (-seconds / takes).exp()
}

/// The part of a picture that begins at `from`, in shares of it from the upper left, and goes on to its
/// lower right corner.
fn cropped(lens: Mat4, from: Vec2) -> Mat4 {
    let (left, top) = (2.0 * from.x - 1.0, 1.0 - 2.0 * from.y);
    let grown = vec3(2.0 / (1.0 - left), 2.0 / (1.0 + top), 1.0);
    let aside = vec3(-1.0 - left * grown.x, -1.0 + grown.y, 0.0);
    Mat4::from_translation(aside) * Mat4::from_scale(grown) * lens
}

/// Takes what belongs onto the page out of what the interface has drawn, and brings it to where the
/// page begins.
pub fn page(shapes: &mut Vec<egui::epaint::ClippedShape>) -> Vec<egui::epaint::ClippedShape> {
    let back = Vec2::new(-FAR, 0.0);
    let (page, window) = std::mem::take(shapes).into_iter().partition(|it: &egui::epaint::ClippedShape| it.clip_rect.left() >= FAR);
    *shapes = window;
    let mut page: Vec<_> = page;
    for it in &mut page {
        it.clip_rect = it.clip_rect.translate(back);
        it.shape.translate(back);
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_sees_all_of_his_phone() {
        let mut phone = Phone::default();
        phone.toggle();
        (0..40).for_each(|_| phone.go_on(&Default::default(), 0.05));
        for window in [vec2(1600.0, 1000.0), vec2(2560.0, 1440.0), vec2(1280.0, 960.0)] {
            let (lens, from) = lens(window);
            let held = Held::default().place(&phone, across(window), 0.0, 0.0);
            // Where a place on it is seen in the window, in shares of it.
            let seen = |x: f32, y: f32| {
                let it = (lens * held).project_point3(vec3(x * HALF.x, y * HALF.y, 0.0));
                let own = vec2(0.5 + 0.5 * it.x, 0.5 - 0.5 * it.y);
                assert!((0.02..0.98).contains(&own.x) && (0.02..0.98).contains(&own.y), "{window:?}: {own:?} is cut off");
                (from + own * (window - from)) / window
            };
            let corners = [seen(-1.0, 1.0), seen(1.0, 1.0), seen(-1.0, -1.0), seen(1.0, -1.0)];
            assert!(corners.iter().all(|it| it.x > 0.55 && it.y > 0.25), "{window:?}: it leaves most of the picture free, {corners:?}");
        }
    }

    #[test]
    fn his_thumb_comes_back_from_every_key() {
        let (mut held, phone) = (Held::default(), Phone::default());
        held.tap(Press::Down);
        held.move_thumb(&phone, 0.06);
        assert!(held.thumb[1] > 0.8, "{:?}", held.thumb);
        held.tap(Press::Choose);
        (0..3).for_each(|_| held.move_thumb(&phone, 0.02));
        assert!(held.thumb.iter().sum::<f32>() <= 1.0001, "it is only in one place: {:?}", held.thumb);
        (0..40).for_each(|_| held.move_thumb(&phone, 0.02));
        assert!(held.thumb.iter().all(|it| *it < 0.01), "{:?}", held.thumb);
    }
}
