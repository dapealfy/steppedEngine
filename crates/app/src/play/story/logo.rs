//! The name of the game, as it appears at the end of the prologue over the last picture of the
//! film: its letters light up one after the other, like windows on one sunset, and then a white
//! border snaps around them. scripts/story/logo.py has drawn it in layers that fit on each other.

use std::io::Cursor;

use egui::epaint::Vertex;
use egui::{Color32, ColorImage, Context, Mesh, Painter, Pos2, Shape, TextureHandle, TextureId, TextureOptions, Ui, Vec2, pos2, vec2};
use serde::Deserialize;
use studio_play::story::SNAPS;

use super::eased;

macro_rules! layers {
    ($($name:literal)*) => {
        [$(($name, include_bytes!(concat!("../../../../../assets/story/logo/", $name, ".png")) as &[u8]),)*]
    };
}

/// From below. The sky and what is in front of it lie behind the letters, which are holes in
/// the plate.
const LAYERS: [(&str, &[u8]); 5] = layers!["border" "sky" "clouds" "figures" "plate"];
const ABOUT: &str = include_str!("../../../../../assets/story/logo/layers.json");
/// Seconds from one letter to the next, and until one of them is lit.
const NEXT: f32 = 0.17;
const LIGHTS: f32 = 0.55;
/// Seconds in which the border comes from far in front of the picture.
const COMES: f32 = 0.15;

/// Where everything lies in the layers, in their pixels.
#[derive(Deserialize)]
struct About {
    size: [f32; 2],
    /// Everything that is seen of the sky lies in here.
    cut: [f32; 4],
    sticker: [f32; 4],
    letters: Vec<Letter>,
    /// How far the finished sticker leans, in degrees.
    tilt: f32,
    ink: [u8; 3],
    drift: Drift,
}

#[derive(Deserialize)]
struct Letter {
    at: [f32; 4],
}

/// Parts of the width of the layers in a second.
#[derive(Deserialize)]
struct Drift {
    sky: f32,
    clouds: f32,
}

struct Art {
    about: About,
    layers: [TextureHandle; 5],
}

#[derive(Default)]
pub struct Logo {
    art: Option<Art>,
}

/// From the pixels of the layers onto the screen.
struct Stage<'a> {
    painter: &'a Painter,
    middle: Pos2,
    scale: f32,
    /// The cosine and the sine of how far it leans.
    lean: Vec2,
    of: Vec2,
}

impl Stage<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        let from = self.scale * (vec2(x, y) - self.of);
        self.middle + vec2(self.lean.x * from.x - self.lean.y * from.y, self.lean.y * from.x + self.lean.x * from.y)
    }

    /// A part of a layer, or of nothing but a colour.
    fn part(&self, layer: Option<(&TextureHandle, [f32; 2], f32)>, [left, top, right, bottom]: [f32; 4], tint: Color32) {
        let texture = layer.map_or(TextureId::default(), |it| it.0.id());
        let mut mesh = Mesh::with_texture(texture);
        for (x, y) in [(left, top), (right, top), (right, bottom), (left, bottom)] {
            let uv = layer.map_or(egui::epaint::WHITE_UV, |(_, size, drift)| pos2(x / size[0] + drift, y / size[1]));
            mesh.vertices.push(Vertex { pos: self.at(x, y), uv, color: tint });
        }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        self.painter.add(Shape::mesh(mesh));
    }
}

impl Art {
    fn load(ctx: &Context) -> Self {
        let about = serde_json::from_str(ABOUT).expect("scripts/story/logo.py wrote it");
        let layers = LAYERS.map(|(name, file)| ctx.load_texture(name, picture(file), TextureOptions::LINEAR));
        Self { about, layers }
    }
}

fn picture(file: &[u8]) -> ColorImage {
    let mut reader = png::Decoder::new(Cursor::new(file)).read_info().expect("a PNG file");
    let mut pixels = vec![0; reader.output_buffer_size().expect("not too large")];
    let info = reader.next_frame(&mut pixels).expect("a PNG file");
    let size = [info.width as usize, info.height as usize];
    match info.color_type {
        png::ColorType::Rgba => ColorImage::from_rgba_unmultiplied(size, &pixels[..info.buffer_size()]),
        png::ColorType::Rgb => ColorImage::from_rgb(size, &pixels[..info.buffer_size()]),
        other => panic!("the logo is made of {other:?}"),
    }
}

impl Logo {
    /// So many seconds after it began.
    pub fn draw(&mut self, ui: &Ui, since: f32) {
        let Art { about, layers } = self.art.get_or_insert_with(|| Art::load(ui.ctx()));
        let [border, sky, clouds, figures, plate] = layers;
        let (painter, whole) = (ui.painter(), ui.max_rect());
        let after = since - SNAPS;

        // It gives a little as the border hits it, and comes closer all the while.
        let hit = if after > 0.0 { (-7.0 * after).exp() } else { 0.0 };
        let [left, top, right, bottom] = about.sticker;
        let fits = (0.80 * whole.width() / (right - left)).min(0.74 * whole.height() / (bottom - top));
        let shakes = 0.006 * whole.height() * hit * vec2((61.0 * after).sin(), (47.0 * after).cos());
        let tilt = (about.tilt * eased(after / 0.12 + 0.5) * f32::from(after > -0.06)).to_radians();
        let stage = |scale: f32, by: Vec2| Stage {
            painter,
            middle: whole.center() + shakes + by,
            scale: fits * scale * (0.94 + 0.006 * since) * (1.0 - 0.035 * hit),
            lean: vec2(tilt.cos(), tilt.sin()),
            of: vec2(0.5 * (left + right), 0.5 * (top + bottom)),
        };
        let all = [0.0, 0.0, about.size[0], about.size[1]];
        let seen = |share: f32| Color32::WHITE.gamma_multiply(share.clamp(0.0, 1.0));

        let comes = ((after + COMES) / COMES).clamp(0.0, 1.0);
        if comes > 0.0 {
            // Only as much as lifts it off the picture behind it.
            for (down, dark) in [(0.020, 0.07), (0.014, 0.09), (0.008, 0.11)] {
                let shade = Color32::from_black_alpha((255.0 * dark * comes * comes) as u8);
                stage(1.0 + 0.2 * down, vec2(0.0, down * whole.height())).part(Some((border, about.size, 0.0)), all, shade);
            }
            stage(1.0 + 0.6 * (1.0 - comes) * (1.0 - comes), Vec2::ZERO).part(Some((border, about.size, 0.0)), all, seen(comes));
        }
        let stage = stage(1.0, Vec2::ZERO);
        let begins = eased(since / 0.5);
        for (layer, drift) in [(sky, about.drift.sky), (clouds, about.drift.clouds), (figures, 0.0)] {
            stage.part(Some((layer, about.size, drift * since)), about.cut, seen(begins));
        }
        stage.part(Some((plate, about.size, 0.0)), all, seen(begins));
        for (index, letter) in about.letters.iter().enumerate() {
            let lit = eased((since - 0.35 - NEXT * index as f32) / LIGHTS);
            let [left, top, right, bottom] = letter.at;
            let [r, g, b] = about.ink;
            // Half of the way to its neighbours belongs to each of them.
            let own = [left - 3.0, top - 3.0, right + 3.0, bottom + 3.0];
            if lit < 1.0 {
                stage.part(None, own, Color32::from_rgb(r, g, b).gamma_multiply((1.0 - lit) * begins));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_layers_fit_on_each_other() {
        let about: About = serde_json::from_str(ABOUT).unwrap();
        assert_eq!(about.letters.len(), "STEPPED".len());
        for (name, file) in LAYERS {
            let size = picture(file).resolution();
            assert_eq!(size.map(|it| it as f32), about.size, "{name}");
        }
        let [left, top, right, bottom] = about.cut;
        let inside = |[a, b, c, d]: [f32; 4]| a >= left - 1.0 && b >= top - 1.0 && c <= right + 1.0 && d <= bottom + 1.0;
        assert!(about.letters.iter().all(|it| inside(it.at)));
        // The clouds must not leave the picture while they drift.
        let most = 12.0 * about.drift.sky.abs().max(about.drift.clouds.abs());
        assert!(right / about.size[0] + most < 1.0, "the sky ends in one of the letters");
    }
}
