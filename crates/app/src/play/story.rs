//! What the story shows on the screen: black bars, subtitles, titles, the phone, what to do
//! next, and the name of the game. It also keeps how far the player has come.

mod logo;
pub mod sheet;
mod title;

use std::path::PathBuf;

use egui::epaint::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align, Align2, Color32, FontId, Galley, Painter, Pos2, Rect, Ui, pos2, vec2};
use studio_assets::acts::{self, Acts};
use studio_assets::{library_folder, story as library};
use studio_play::Play;
use studio_play::notice::Notice;
use studio_play::story::{Book, Part, Screen, Story};
use std::sync::Arc;

use super::banner::{self, Banners, Blurred, Side, Way};
use super::minimap::mobile::Atlas;
use super::phone::pages::Moment;
use super::phone::{self, Handset};
use super::purse::Balance;
use crate::ui::bold;

/// How wide the picture is compared to its height, between the bars.
const WIDE: f32 = 2.39;

/// Where on the screen the island is seen. What lies behind the bars isn't drawn at all.
pub fn picture(whole: Rect, screen: &Screen) -> Rect {
    let high = if screen.framed { whole.height().min(whole.width() / WIDE) } else { whole.height() };
    Rect::from_center_size(whole.center(), vec2(whole.width(), high))
}
/// The name of whoever speaks, and what they say.
const NAME: Color32 = Color32::from_rgb(255, 196, 92);
const TEXT: Color32 = Color32::from_rgb(250, 248, 242);
/// What is written down of the story, one file for every chapter, and the places in it. For trying
/// something out, a file whose name is in one of these variables takes the place of the one that is
/// called the same.
const FILM: (&str, [(&str, &str); 2]) = ("STORY_FILM", [
    ("prologue.json", include_str!("../../../../assets/story/prologue.json")),
    ("chapter-1.json", include_str!("../../../../assets/story/chapter-1.json")),
]);
const LINES: (&str, [(&str, &str); 2]) = ("STORY_LINES", [
    ("prologue-lines.json", include_str!("../../../../assets/story/prologue-lines.json")),
    ("chapter-1-lines.json", include_str!("../../../../assets/story/chapter-1-lines.json")),
]);
const MARKS: (&str, [(&str, &str); 1]) = ("STORY_MARKS", [("marks.json", include_str!("../../../../assets/story/marks.json"))]);

fn read<const N: usize>((variable, own): (&str, [(&str, &str); N])) -> Result<Vec<String>, String> {
    let other = std::env::var_os(variable).map(PathBuf::from);
    if let Some(file) = other.as_ref().filter(|it| own.iter().all(|own| !it.ends_with(own.0))) {
        return Err(format!("{} has the name of none of those that it could replace", file.display()));
    }
    let text = |(name, own): (&str, &str)| match other.as_ref().filter(|it| it.ends_with(name)) {
        Some(file) => std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display())),
        None => Ok(own.into()),
    };
    own.into_iter().map(text).collect()
}

/// Whether the story can be played in this world: the film knows its places by their coordinates.
pub fn takes_place_in(scene: &studio_core::Scene) -> Result<(), String> {
    if scene.buildings.iter().any(|it| it.kind == studio_core::BuildingKind::Merak) {
        return Ok(());
    }
    Err("The story takes place on Nirwana. Choose New, Nirwana Island, and then Story again.".into())
}

/// The story from one of its parts on.
pub fn open(part: Part) -> Result<Story, String> {
    // Without its recordings there are only the subtitles.
    let sounds = library::index(&library_folder().join(library::FILE)).unwrap_or_default();
    // Without its motions they do what people in the streets do.
    let acts = Acts::open(&library_folder().join(acts::FILE))?;
    Story::new(Book { film: read(FILM)?, lines: read(LINES)?, marks: read(MARKS)?.concat(), sounds, acts }, part)
}

fn checkpoint() -> Option<PathBuf> {
    Some(studio_mcp::support_folder()?.join("story"))
}

/// Where the player left the story, if it has ever begun.
pub fn reached() -> Option<Part> {
    Part::named(std::fs::read_to_string(checkpoint()?).ok()?.trim())
}

/// Remembers it.
pub fn reach(part: Part) {
    if let Some(file) = checkpoint() {
        // If that fails, it only begins a little earlier the next time.
        let _ = std::fs::write(file, part.checkpoint().id());
    }
}

#[derive(Default)]
pub struct Display {
    logo: logo::Logo,
    pub handset: Handset,
    /// What comes up by itself: calls, messages and jobs, and what he has. For that the picture
    /// behind them is blurred, if somebody does so.
    banners: Banners,
    pub balance: Balance,
    pub blurred: Option<Blurred>,
    clock: f32,
    /// Seconds since a key was pressed during a scene: only then it says how to skip it.
    pressed: f32,
    /// Where the small map ends.
    pub map: f32,
}

impl Display {
    /// Draws all of it over the island. Without a story there is still his phone, which needs an
    /// `atlas` while it shows a map.
    pub fn draw(&mut self, ui: &Ui, play: &Play, atlas: Option<Atlas>, moment: &Moment, seconds: f32) {
        let (painter, whole, pocket) = (ui.painter(), ui.max_rect(), &play.pocket);
        let nothing = Screen::default();
        let screen = play.story().map_or(&nothing, |it| &it.screen);
        let leads = play.story().is_some_and(|it| it.leads());
        // It gets dark with the picture that it lies on.
        if let Some(since) = screen.logo {
            self.logo.draw(ui, since);
        }
        let dark = screen.dark.max(pocket.dark);
        if dark > 0.0 {
            painter.rect_filled(whole, 0.0, Color32::from_black_alpha((255.0 * dark) as u8));
        }
        let bar = 0.5 * (whole.height() - whole.width() / WIDE).max(0.0) * eased(screen.bars);
        if bar > 0.0 {
            let strip = vec2(whole.width(), bar);
            for corner in [whole.min, whole.left_bottom() - vec2(0.0, bar)] {
                painter.rect_filled(Rect::from_min_size(corner, strip), 0.0, Color32::BLACK);
            }
        }
        // While he plays nothing that one has to read hides behind his phone, a message or the map.
        let beside = |left: f32| {
            if screen.bars > 0.0 {
                return whole;
            }
            let (room, share) = (self.handset.leaves(whole, left), self.banners.share());
            Rect::from_x_y_ranges(room.left().max(whole.left() + (left - whole.left()) * share)..=room.right().min(self.corner(whole)), whole.y_range())
        };
        let free = beside(self.map + 14.0);
        if let Some((title, since)) = &screen.title {
            // On the picture between the black bars.
            let (wide, high) = (beside(whole.left()), whole.height().min(whole.width() / WIDE));
            title::draw(painter, Rect::from_center_size(wide.center(), vec2(wide.width(), high)), title, *since);
        }
        let notices = pocket.notices();
        let shows = phone::Shows { phone: &pocket.phone, facts: pocket.facts(), play: Some(play), atlas, notices: &notices };
        self.handset.draw(painter, whole, shows, moment, seconds);
        let mut bottom = if screen.bars > 0.5 { whole.bottom() - bar + 10.0 } else { whole.bottom() - 0.15 * whole.height() };
        let (service, low) = (play.service_line(), play.low_fuel_line());
        if let Some((name, text)) = &screen.subtitle {
            let galley = subtitle(painter, free, name, text);
            // Inside the bar if there is room for it.
            let high = galley.size().y;
            if screen.bars > 0.5 {
                bottom = if high + 16.0 < bar { bottom + 0.4 * (bar - high - 10.0) } else { whole.bottom() - high - 14.0 };
            }
            write(painter, pos2(free.center().x, bottom), galley, 1.0);
        } else if let Some((words, share)) = service.as_ref().map(|it| (it.0.as_str(), it.1)).or(pocket.task().filter(|it| it.1 > 0.0)).or(screen.goal.as_ref().map(|it| (it.0.as_str(), it.1))).or(low.as_ref().map(|it| (it.0.as_str(), it.1))) {
            // One small line at the lower edge, which grows upwards.
            let galley = lines(painter, words, (0.019 * whole.height()).clamp(13.0, 28.0), free.width());
            write(painter, pos2(free.center().x, whole.bottom() - 0.035 * whole.height() - galley.size().y), galley, share);
        }
        self.pressed = if ui.input(|it| it.events.iter().any(|it| matches!(it, egui::Event::Key { pressed: true, .. }))) { 3.0 } else { self.pressed - seconds };
        if screen.bars > 0.5 && screen.logo.is_none() && (self.pressed > 0.0 || screen.skips > 0.0) {
            skip(painter, whole, screen.skips, "Hold Space to skip");
        } else if let Some(share) = pocket.skips(play).filter(|_| !leads && !pocket.phone.is_out()) {
            skip(painter, whole, share, "Hold Space to be there at once");
        }
        if screen.loads {
            painter.text(whole.left_bottom() + vec2(28.0, -24.0), Align2::LEFT_BOTTOM, "Making the surroundings…", FontId::proportional(14.0), TEXT.gamma_multiply(0.7));
        }
    }
}

impl Display {
    /// Where the cards in the lower right corner begin.
    pub fn corner(&self, whole: Rect) -> f32 {
        whole.right() - self.banners.share() * (banner::wide() * banner::unit(whole.height()) + 0.045 * whole.height())
    }

    /// Whether there is a card of glass, and so a picture to blur.
    pub fn has_glass(&self) -> bool {
        self.banners.show() || self.balance.shows()
    }

    /// What he has at the upper right, and at the lower right whoever calls or writes, and what
    /// RydeGo has for him. That lies on top of everything else, a large map as well. `foot` is what
    /// it has to stay above.
    pub fn tell(&mut self, ui: &Ui, play: &Play, foot: f32, seconds: f32) {
        let (painter, whole, pocket) = (ui.painter(), ui.max_rect(), &play.pocket);
        let nothing = Screen::default();
        let screen = play.story().map_or(&nothing, |it| &it.screen);
        let leads = play.story().is_some_and(|it| it.leads());
        self.clock += seconds;
        let edge = 0.026 * whole.height();
        let mut room = whole.shrink(edge);
        room.max.y = room.max.y.min(foot - 0.45 * edge);
        if leads {
            // In the picture between the black bars.
            let picture = picture(whole, screen);
            (room.min.y, room.max.y) = (room.top().max(picture.top() + 0.8 * edge), room.bottom().min(picture.bottom() - 0.8 * edge));
        } else {
            self.balance.draw(painter, room, &pocket.purse, self.blurred, seconds);
        }
        let told = screen.phone.iter().map(|it| {
            let notice = if it.call { Notice::call(&it.from, &it.text, 9.0) } else { Notice::from(&it.from, None, it.text.clone(), 9.0) };
            Notice { since: it.since, ..notice }
        });
        // On the phone itself they are where one looks anyway, but its camera has all of the window.
        let (out, films) = (pocket.phone.is_out(), pocket.phone.films());
        let own = if out && !films { Vec::new() } else { pocket.notices() };
        let way = Way {
            side: if films { Side::Top } else { Side::Corner },
            room,
            unit: banner::unit(whole.height()),
            keys: !leads && !out,
            blurred: self.blurred,
            clock: self.clock,
        };
        self.banners.draw(painter, told.chain(own).collect(), way, seconds);
    }
}

/// From 0 to 1 without a jolt at either end.
fn eased(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// Around a middle, in as many lines as it needs.
fn lines(painter: &Painter, text: &str, size: f32, most: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple(text.into(), FontId::proportional(size), TEXT, f32::INFINITY);
    job.halign = Align::Center;
    even(painter, job, size, most)
}

/// Lines of about the same length, and no single word in the last one.
fn even(painter: &Painter, mut job: LayoutJob, size: f32, most: f32) -> Arc<Galley> {
    let long = painter.layout_job(job.clone()).size().x;
    let lines = (long / most).ceil().max(1.0);
    job.wrap = TextWrapping { max_width: if lines > 1.0 { (long / lines + 3.0 * size).min(most) } else { most }, ..TextWrapping::default() };
    painter.layout_job(job)
}

/// Who speaks and what they say, around a middle, and never wider than one can read at a
/// glance.
fn subtitle(painter: &Painter, whole: Rect, name: &str, text: &str) -> Arc<Galley> {
    let size = (0.030 * whole.height()).clamp(16.0, 40.0);
    let format = |font_id, color| TextFormat { font_id, color, ..TextFormat::default() };
    let mut job = LayoutJob { halign: Align::Center, ..LayoutJob::default() };
    job.append(name, 0.0, format(bold(size), NAME));
    job.append(text, 0.45 * size, format(FontId::proportional(size), TEXT));
    even(painter, job, size, (0.66 * whole.width()).min(32.0 * size))
}

/// Light letters that one can read on anything.
fn write(painter: &Painter, at: Pos2, galley: Arc<Galley>, share: f32) {
    let shade = Color32::from_black_alpha((190.0 * share) as u8);
    for by in [vec2(1.5, 0.0), vec2(-1.5, 0.0), vec2(0.0, 1.5), vec2(0.0, -1.5), vec2(0.0, 2.5)] {
        painter.galley_with_override_text_color(at + by, galley.clone(), shade);
    }
    painter.add(egui::epaint::TextShape::new(at, galley, TEXT).with_opacity_factor(share));
}

/// How to skip a scene or a way, and how far that is.
fn skip(painter: &Painter, whole: Rect, share: f32, how: &str) {
    let middle = whole.right_bottom() - vec2(34.0, 32.0);
    let ring: Vec<Pos2> = (0..=(40.0 * share) as usize)
        .map(|it| std::f32::consts::TAU * it as f32 / 40.0)
        .map(|it| middle + 11.0 * vec2(it.sin(), -it.cos()))
        .collect();
    painter.circle_stroke(middle, 11.0, egui::Stroke::new(3.0, TEXT.gamma_multiply(0.25)));
    painter.add(egui::Shape::line(ring, egui::Stroke::new(3.0, TEXT)));
    painter.text(middle - vec2(22.0, 0.0), Align2::RIGHT_CENTER, how, FontId::proportional(14.0), TEXT.gamma_multiply(0.75));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_story_can_be_read_from_every_part_on() {
        for part in Part::all() {
            let story = open(part).unwrap_or_else(|error| panic!("{}: {error}", part.id()));
            assert_eq!(story.part, part);
            assert!(story.begins_at().is_some(), "nobody knows where {} begins", part.id());
        }
    }

    #[test]
    fn it_is_only_told_on_its_own_island() {
        assert_eq!(takes_place_in(&studio_core::Scene::island()), Ok(()));
        assert!(takes_place_in(&studio_core::Scene::coast()).is_err());
    }
}
