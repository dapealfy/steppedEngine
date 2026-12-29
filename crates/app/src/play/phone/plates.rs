//! Pictures of the cars and of the scooter from their side, for the pages of the workshop. They
//! are made from pictures of the game: `PLAY_PLATES` in `crates/app/src/play/plates.rs` takes
//! them, and `scripts/phone/plates.py` cuts the cars out.

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use studio_assets::{Content, Image};

/// The scooter that Ibu Komang's son has left behind has faded in the sun.
const FADED: [u8; 3] = [126, 148, 138];

/// A picture as it lies in the program: the end of what its make is called, the colour of the
/// one in it unless that is the first colour of the make, and the file.
struct Source {
    make: &'static str,
    paint: Option<[u8; 3]>,
    file: &'static [u8],
}

macro_rules! plate {
    ($name:literal) => {
        Source { make: $name, paint: None, file: include_bytes!(concat!("../../../../../assets/bengkel/", $name, ".png")) }
    };
    ($name:literal, $paint:expr, $file:literal) => {
        Source { make: $name, paint: Some($paint), file: include_bytes!(concat!("../../../../../assets/bengkel/", $file, ".png")) }
    };
}

const PLATES: &[Source] = &[
    plate!("akane"),
    plate!("ambrose"),
    plate!("bluestem"),
    plate!("brimstone"),
    plate!("brina"),
    plate!("caldera"),
    plate!("capung"),
    plate!("falena"),
    plate!("harrow"),
    plate!("hibari"),
    plate!("iwao"),
    plate!("jalak"),
    plate!("kerbau"),
    plate!("knapp"),
    plate!("kogane"),
    plate!("kotori"),
    plate!("landak"),
    plate!("lebah"),
    plate!("lebah", FADED, "lebah-126-148-138"),
    plate!("longpine"),
    plate!("nordlys"),
    plate!("penyu"),
    plate!("rimba"),
    plate!("semut"),
    plate!("shigure"),
    plate!("skarv"),
    plate!("strega"),
    plate!("tafano"),
    plate!("tagaya"),
    plate!("tidewater"),
    plate!("vind"),
];

/// So many sizes of each picture there are, each half as wide as the one before it: a small one
/// in a list would glitter if it were drawn from the large one.
const SIZES: usize = 3;

struct Plate {
    make: &'static str,
    paint: Option<[u8; 3]>,
    /// The largest first, and how many pixels wide that is.
    sizes: Vec<TextureHandle>,
    wide: f32,
}

pub struct Plates(Vec<Plate>);

impl Plates {
    pub fn load(ctx: &Context) -> Self {
        let plate = |&Source { make, paint, file }: &Source| {
            let mut image = Image::decode(file).ok()?;
            let wide = image.width as f32;
            let mut sizes = Vec::new();
            for _ in 0..SIZES {
                let picture = ColorImage::from_rgba_unmultiplied([image.width as usize, image.height as usize], bytemuck::cast_slice(&image.pixels));
                sizes.push(ctx.load_texture("Bengkel", picture, TextureOptions::LINEAR));
                image = image.halved(Content::Cutout);
            }
            Some(Plate { make, paint, sizes, wide })
        };
        Self(PLATES.iter().filter_map(plate).collect())
    }

    /// The picture of a make in that colour, or else in its first one, for a place that is so
    /// many pixels wide.
    pub fn of(&self, make: &str, paint: [u8; 3], pixels: f32) -> Option<&TextureHandle> {
        let make = make.to_lowercase();
        let all = || self.0.iter().filter(|it| make.ends_with(it.make));
        let plate = all().find(|it| it.paint == Some(paint)).or_else(|| all().find(|it| it.paint.is_none()))?;
        let smaller = (plate.wide / pixels.max(1.0)).log2().floor().max(0.0) as usize;
        plate.sizes.get(smaller.min(plate.sizes.len() - 1))
    }
}
