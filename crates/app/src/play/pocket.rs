//! What the phone in Rafael's pocket needs from the app: the time and the weather, the places and
//! streets that it knows, the pictures that he takes with it, and a file that keeps his money.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use glam::{UVec2, Vec2, uvec2};
use studio_assets::acts::{self, Acts};
use studio_assets::{library_folder, story as library};
use studio_core::{Gpu, Id, Scene, Sun};
use studio_play::pocket::{Address, BEGINS_WITH, Kept, Pocket};
use studio_play::story::Part;
use studio_play::{Land, Play};
use studio_render::Renderer;

use super::minimap;
use super::phone::Handset;
use super::phone::pages::{Moment, Sky};
use super::weather::Weather;

/// How high his pictures are, and how high the phone shows them.
const HIGH: u32 = 1200;
const SMALL: u32 = 360;
/// So many of them it shows, the newest ones.
const MOST: usize = 30;

/// The hour of the day when the sun stands there: on this island it rises at six.
fn hour(sun: Sun) -> f32 {
    let from_noon = (90.0 - sun.elevation) / 15.0;
    if sun.azimuth.rem_euclid(360.0) < 180.0 { 12.0 - from_noon } else { 12.0 + from_noon }
}

fn clock(hours: f32) -> String {
    let minutes = (60.0 * hours).round().rem_euclid(1440.0) as u32;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The town that somebody is in, or at least close to.
pub(super) fn town(scene: &Scene, at: Vec2) -> String {
    let towns = scene.towns.iter().filter(|it| it.visible).map(|it| (at.distance(it.centre) - it.radius, &it.name));
    towns.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|it| it.0 < 1500.0).map_or("Nirwana".into(), |it| it.1.clone())
}

/// What there is to know about this moment, for somebody who is there. The story may know better than
/// the sun what time it is.
pub fn moment(scene: &Scene, at: Vec2, sun: Sun, hours: Option<f32>, weather: &Weather) -> Moment {
    let sky = match (weather.rain > 0.05, weather.cover > 0.4) {
        (true, _) => Sky::Rain,
        (_, true) => Sky::Clouds,
        _ => Sky::Clear,
    };
    let warm = 26.0 + 6.0 * sun.elevation.to_radians().sin().max(0.0) - 3.0 * weather.rain;
    Moment { clock: clock(hours.unwrap_or_else(|| hour(sun))), night: sun.elevation < -1.0, sky, degrees: warm.round() as i32, place: town(scene, at) }
}

/// Every place that RydeGo can take him to, and what all streets are called.
fn learn(pocket: &mut Pocket, scene: &Scene, land: &Land) {
    let mut addresses = minimap::addresses(scene, land);
    let towns = scene.towns.iter().filter(|it| it.visible);
    addresses.extend(towns.map(|it| Address { name: it.name.clone(), place: it.centre }));
    let streets: HashMap<Id, String> = scene.roads.iter().map(|it| (it.id, it.name.clone())).collect();
    pocket.learn(addresses, streets);
}

/// All that it needs once, as somebody begins to play.
pub fn prepare(play: &mut Play, scene: &Scene) {
    let mut pocket = std::mem::take(&mut play.pocket);
    learn(&mut pocket, scene, play.land());
    // Without his motions he leaves his hand where it is.
    pocket.teach(&Acts::open(&library_folder().join(acts::FILE)).unwrap_or_default());
    if let Ok(sounds) = library::index(&library_folder().join(library::FILE)) {
        pocket.let_ring(sounds);
    }
    play.pocket = pocket;
}

fn file() -> Option<PathBuf> {
    Some(studio_mcp::support_folder()?.join("pocket.json"))
}

/// Money, wallpaper and work, as they were the last time.
#[derive(Default)]
pub struct Savings {
    /// What the file says, if anything is kept at all.
    kept: Option<Kept>,
    /// Seconds until it may be written again.
    waits: f32,
}

impl Savings {
    /// Gives him what he had when he was here last, or at that part of the story, in which he has to
    /// pay what he `owes`.
    pub fn open(pocket: &mut Pocket, part: Option<Part>, reached: Option<Part>, owes: i64) -> Self {
        let kept = file().and_then(|it| serde_json::from_str::<Kept>(&std::fs::read_to_string(it).ok()?).ok());
        let mut own = kept.unwrap_or(pocket.kept());
        if let Some(rusos) = part.and_then(|it| spent(it, own.rusos, owes)) {
            own.rusos = rusos;
        }
        if part == Some(Part::Gold) {
            own.earned = Default::default();
        }
        if part.is_some_and(|it| it <= Part::Rental) {
            // Nobody has driven him anywhere yet.
            own.took = None;
        }
        if part != reached {
            // Whatever he had earned for the story counts only where he goes on with it.
            own.counts = None;
        }
        pocket.restore(own);
        Self { kept, waits: 0.0 }
    }

    pub fn go_on(&mut self, pocket: &Pocket, seconds: f32) {
        self.waits -= seconds;
        let now = pocket.kept();
        if self.kept == Some(now) || self.waits > 0.0 {
            return;
        }
        (self.kept, self.waits) = (Some(now), 2.0);
        if let (Some(file), Ok(words)) = (file(), serde_json::to_string(&now)) {
            // If that fails, he only has what he had before the next time.
            let _ = std::fs::write(file, words);
        }
    }
}

/// What he has at that part of the story, who had `now` the last time: before he has paid for the
/// way to Merak it is always the same, and afterwards it depends on how he went there. Where he
/// `owes` something he has at least that much.
fn spent(part: Part, now: i64, owes: i64) -> Option<i64> {
    let rode = BEGINS_WITH - 18_000;
    match part {
        it if it < Part::Door => Some(BEGINS_WITH),
        it if it < Part::Window => (now >= BEGINS_WITH - 10_000).then_some(rode),
        Part::Window => (now < owes).then_some(rode),
        _ => (now < owes).then_some(owes),
    }
}

/// The pictures that he has taken.
pub struct Album {
    /// The same small pictures as on the handset, for sharing with Pamer.
    pub images: Vec<ColorImage>,
    /// Where they are, unless nobody wants to keep them.
    folder: Option<PathBuf>,
}

impl Album {
    /// Only keeps them if somebody really plays.
    pub fn open(ctx: &Context, handset: &mut Handset, keeps: bool) -> Self {
        let folder = studio_mcp::support_folder().map(|it| it.join("photos")).filter(|_| keeps);
        let mut files: Vec<PathBuf> = folder.iter().filter_map(|it| std::fs::read_dir(it.join("small")).ok()).flatten().flatten().map(|it| it.path()).collect();
        files.retain(|it| it.extension().is_some_and(|it| it == "png"));
        files.sort();
        let newest = files.iter().rev().take(MOST).filter_map(|it| read(it));
        let images: Vec<_> = newest.collect();
        handset.photos = images.iter().cloned().map(|it| texture(ctx, it)).collect();
        Self { folder, images }
    }

    /// Takes the picture that is on the screen, and the middle of it as the phone has it.
    pub fn take(&mut self, ctx: &Context, gpu: &Gpu, renderer: &Renderer, shown: UVec2, handset: &mut Handset) {
        let wide = (HIGH as f32 * shown.x as f32 / shown.y.max(1) as f32).round() as u32;
        let size = uvec2(wide.max(4), HIGH);
        let pixels = renderer.snapshot(gpu, size);
        let own = uvec2((HIGH * 4 / 3).min(size.x), HIGH);
        let whole = middle(&pixels, size, own);
        let less = uvec2(own.x * SMALL / HIGH, SMALL);
        let small = smaller(&whole, own, less);
        self.images.insert(0, picture(&small, less));
        self.images.truncate(MOST);
        handset.clicks(texture(ctx, self.images[0].clone()));
        handset.photos.truncate(MOST);
        let Some(folder) = self.folder.clone() else { return };
        // The file takes longer than a frame.
        std::thread::spawn(move || {
            let stamp = std::time::SystemTime::UNIX_EPOCH.elapsed().map_or(0, |it| it.as_millis());
            let write = |folder: PathBuf, size, pixels: &[u8]| {
                std::fs::create_dir_all(&folder).map_err(|it| it.to_string())?;
                crate::export::photo(&folder.join(format!("{stamp}.png")), size, pixels)
            };
            if let Err(problem) = write(folder.clone(), own, &whole).and_then(|()| write(folder.join("small"), less, &small)) {
                eprintln!("the picture is not kept: {problem}");
            }
        });
    }
}

/// The middle of a picture with four bytes a pixel.
fn middle(pixels: &[u8], size: UVec2, own: UVec2) -> Vec<u8> {
    let left = (size.x - own.x) / 2;
    let row = |y: u32| {
        let from = 4 * (y * size.x + left) as usize;
        &pixels[from..from + 4 * own.x as usize]
    };
    (0..own.y).flat_map(row).copied().collect()
}

/// The same picture with fewer pixels, each of them the average of those that it stands for.
fn smaller(pixels: &[u8], from: UVec2, to: UVec2) -> Vec<u8> {
    let span = |at: u32, from: u32, to: u32| at * from / to..((at + 1) * from / to).max(at * from / to + 1);
    let mut all = Vec::with_capacity(4 * (to.x * to.y) as usize);
    for y in 0..to.y {
        for x in 0..to.x {
            let (mut sum, mut count) = ([0_u32; 3], 0);
            for v in span(y, from.y, to.y) {
                for u in span(x, from.x, to.x) {
                    let at = 4 * (v * from.x + u) as usize;
                    sum.iter_mut().zip(&pixels[at..at + 3]).for_each(|(sum, it)| *sum += u32::from(*it));
                    count += 1;
                }
            }
            all.extend(sum.map(|it| (it / count) as u8));
            all.push(255);
        }
    }
    all
}

fn picture(pixels: &[u8], size: UVec2) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([size.x as usize, size.y as usize], pixels)
}

fn texture(ctx: &Context, picture: ColorImage) -> TextureHandle {
    ctx.load_texture("photo", picture, TextureOptions::LINEAR)
}

/// One of its files, if that is still what was written there.
fn read(file: &Path) -> Option<ColorImage> {
    let mut reader = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(file).ok()?)).read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let about = reader.next_frame(&mut pixels).ok()?;
    let sound = about.color_type == png::ColorType::Rgb && about.bit_depth == png::BitDepth::Eight && about.width <= 2 * SMALL;
    sound.then(|| ColorImage::from_rgb([about.width as usize, about.height as usize], &pixels[..about.buffer_size()]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_goes_with_the_sun() {
        let at = |azimuth, elevation| clock(hour(Sun { azimuth, elevation }));
        assert_eq!(at(90.0, 0.0), "06:00");
        assert_eq!(at(100.0, 45.0), "09:00");
        assert_eq!(at(0.0, 90.0), "12:00");
        assert_eq!(at(286.0, 4.8), "17:41");
        assert_eq!(at(262.0, -30.0), "20:00");
        assert_eq!(at(-90.0, -90.0), "00:00");
    }

    #[test]
    fn he_has_less_once_he_has_been_driven() {
        assert_eq!(spent(Part::Arrivals, 5, 0), Some(BEGINS_WITH));
        assert_eq!(spent(Part::Door, BEGINS_WITH, 0), Some(BEGINS_WITH - 18_000));
        let owes = |part| super::super::story::open(part).unwrap().owes();
        assert_eq!(spent(Part::Door, BEGINS_WITH - owes(Part::Rental), 0), None, "he rented the scooter");
        let [ticket, rent] = [Part::Window, Part::Supper].map(owes);
        assert!(owes(Part::Earn) == 0 && ticket < BEGINS_WITH - 18_000 && rent > 0, "{ticket} {rent}");
        assert_eq!((spent(Part::Window, ticket, ticket), spent(Part::Window, 30_000, ticket)), (None, Some(BEGINS_WITH - 18_000)));
        assert_eq!((spent(Part::Earn, 0, 0), spent(Part::Supper, 5_000, rent)), (None, Some(rent)));
    }

    #[test]
    fn a_picture_keeps_its_middle_and_its_colours() {
        let size = uvec2(8, 4);
        let pixels: Vec<u8> = (0..size.y).flat_map(|_| (0..size.x).flat_map(|x| [30 * x as u8, 7, 200, 255])).collect();
        let own = uvec2(4, 4);
        let cut = middle(&pixels, size, own);
        assert_eq!((cut.len(), cut[0], cut[12]), (64, 60, 150));
        assert_eq!(smaller(&cut, own, uvec2(2, 1)), [75, 7, 200, 255, 135, 7, 200, 255]);
    }
}
