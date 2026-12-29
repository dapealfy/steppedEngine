//! The drawings of what is on the wheel, which `scripts/props/wheel.py` has made, and pale shadows of them for
//! what he doesn't have.

use std::collections::HashMap;

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions, Vec2, vec2};
use studio_assets::{Content, Image};
use studio_play::arms::Arm;
use studio_play::items::{Place, Thing};
use studio_town::fish::FISH;

macro_rules! pictures {
    ($($name:literal)*) => {
        &[$(($name, include_bytes!(concat!("../../../../../assets/wheel/", $name, ".png"))),)*]
    };
}

const PICTURES: &[(&str, &[u8])] = pictures![
    "mask" "rod" "mackerel" "snapper" "skipjack" "trevally" "tilapia" "carp" "catfish" "meal" "parcel" "hands" "clothes" "hair"
    "kancil" "cakar" "badak" "longgun" "nanas"
];

/// How wide they have been made at most, in pixels.
const MADE: f32 = 448.0;

#[derive(Default)]
pub struct Pictures {
    /// By name, and whether it is only a shadow. With how wide and how high it has been made.
    loaded: HashMap<(&'static str, bool), (TextureHandle, Vec2)>,
}

impl Pictures {
    /// The picture of a thing, or of what is missing in a place that has nothing, and its size. The widest
    /// ones are so many pixels `wide` on the screen.
    pub fn of(&mut self, ctx: &Context, place: Place, thing: Option<Thing>, wide: f32) -> (TextureId, Vec2) {
        let name = thing.map_or_else(|| missing(place), named);
        let (texture, size) = self.loaded.entry((name, thing.is_none())).or_insert_with(|| {
            let mut image = decode(name);
            let size = vec2(image.width as f32, image.height as f32);
            // A large picture would glitter if it were drawn that small.
            let mut finer = MADE / wide.max(1.0);
            while finer >= 1.9 && image.width > 16 {
                image = image.halved(Content::Cutout);
                finer /= 2.0;
            }
            if thing.is_none() {
                image.pixels.iter_mut().for_each(|it| *it = shadow(*it));
            }
            let pixels = ColorImage::from_rgba_unmultiplied([image.width, image.height].map(|it| it as usize), bytemuck::cast_slice(&image.pixels));
            (ctx.load_texture(name, pixels, TextureOptions::LINEAR), size)
        });
        (texture.id(), *size)
    }
}

/// Pale all over, with only a little of its own light and dark.
fn shadow([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    let light = (u32::from(r) + 2 * u32::from(g) + u32::from(b)) / 4;
    let light = (116 + light / 2).min(255) as u8;
    [light, light, light, a]
}

fn named(thing: Thing) -> &'static str {
    match thing {
        Thing::Rod => "rod",
        Thing::Fish(kind) => FISH[kind].prop.name(),
        Thing::Order { food: true } => "meal",
        Thing::Order { food: false } | Thing::Parcel => "parcel",
        Thing::Nothing => "hands",
        Thing::Mask => "mask",
        Thing::Clothes => "clothes",
        Thing::Hair => "hair",
        Thing::Arm(Arm::Kancil) => "kancil",
        Thing::Arm(Arm::Cakar) => "cakar",
        Thing::Arm(Arm::Badak) => "badak",
        Thing::Arm(Arm::Banteng) => "longgun",
        Thing::Arm(Arm::Nanas) => "nanas",
    }
}

fn missing(place: Place) -> &'static str {
    match place {
        Place::Pistols => "cakar",
        Place::Masks => "mask",
        Place::Rods => "rod",
        Place::Bag => "snapper",
        Place::Empty => "hands",
        Place::Looks => "clothes",
        Place::LongGuns => "longgun",
        Place::Grenades => "nanas",
    }
}

fn decode(name: &str) -> Image {
    let file = PICTURES.iter().find(|it| it.0 == name).expect("everything has a picture").1;
    Image::decode(file).expect("a PNG file")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_has_a_picture() {
        let things = [Thing::Rod, Thing::Order { food: true }, Thing::Parcel, Thing::Nothing, Thing::Mask, Thing::Clothes, Thing::Hair];
        let others = (0..FISH.len()).map(Thing::Fish).chain(Arm::ALL.map(Thing::Arm));
        let names = things.into_iter().chain(others).map(named).chain(Place::ALL.map(missing));
        for name in names {
            let image = decode(name);
            assert!(image.width.max(image.height) > 200 && image.width <= 448 && image.pixels.iter().any(|it| it[3] == 255), "{name}");
        }
    }
}
