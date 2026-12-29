//! What the story shows on the screen: black bars, subtitles, titles, the phone, what to do
//! next, and the name of the game. It also keeps how far the player has come. What people say and
//! what to do stand in the middle of the lower edge, and nothing that comes up there moves them.

mod logo;
pub mod sheet;
mod title;

use std::path::PathBuf;

use egui::epaint::TextShape;
use egui::epaint::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align, Color32, FontId, Galley, Painter, Pos2, Rect, Ui, pos2, vec2};
use studio_assets::acts::{self, Acts};
use studio_assets::{library_folder, story as library};
use studio_play::Play;
use studio_play::notice::Notice;
use studio_play::phone::Page;
use studio_play::story::{Book, Part, Screen, Story};
use std::sync::Arc;

use super::banner::{self, Banners, Blurred, Side, Way};
use super::hint::{self, Hints};
use super::minimap::{self, mobile::Atlas};
use super::phone::pages::Moment;
use super::phone::{self, Handset, held};
use super::police::Heat;
use super::prompts::List;
use super::purse::Balance;
use super::race::Card;
use super::surf::Scores;
use crate::ui::bold;

/// How wide the picture is compared to its height, between the bars.
const WIDE: f32 = 2.39;

/// Where on the screen the island is seen. What lies behind the bars isn't drawn at all once they are all the way in.
pub fn picture(whole: Rect, framed: bool) -> Rect {
    let high = if framed { whole.height().min(whole.width() / WIDE) } else { whole.height() };
    Rect::from_center_size(whole.center(), vec2(whole.width(), high))
}
/// The name of whoever speaks, and what they say.
const NAME: Color32 = Color32::from_rgb(255, 196, 92);
const TEXT: Color32 = Color32::from_rgb(250, 248, 242);
/// What somebody in the streets has said can be read for so many seconds after it.
const STAYS: f32 = 0.7;
/// As shares of the window's height: how far the cards stay from its edges, how far above its lower
/// edge the line ends that says what to do, and where what people say ends, which is above that.
const EDGE: f32 = 0.026;
const TASK: f32 = 0.035;
const TALK: f32 = 0.10;
/// What is written down of the story, one file for every chapter, and the places in it. For trying
/// something out, a file whose name is in one of these variables takes the place of the one that is
/// called the same.
const FILM: (&str, [(&str, &str); 2]) = ("STORY_FILM", [
    ("prologue.json", include_str!("../../../../assets/story/prologue.json")),
    ("chapter-1.json", include_str!("../../../../assets/story/chapter-1.json")),
]);
const LINES: (&str, [(&str, &str); 3]) = ("STORY_LINES", [
    ("prologue-lines.json", include_str!("../../../../assets/story/prologue-lines.json")),
    ("chapter-1-lines.json", include_str!("../../../../assets/story/chapter-1-lines.json")),
    ("known-lines.json", include_str!("../../../../assets/story/known-lines.json")),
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
    /// How badly the police want him, and his health.
    heat: Heat,
    /// Below both of that, at the upper right, there is room for more.
    pub corner: Pos2,
    pub blurred: Option<Blurred>,
    clock: f32,
    /// Seconds since a key was pressed during a scene: only then it says how to skip it.
    pressed: f32,
    /// The box that tells him everything else, such as how to fish. It is `quiet` while the keys that it
    /// speaks of do something else.
    hints: Hints,
    pub quiet: bool,
    /// What he hasn't used yet, such as the radio, if there is nothing else to tell.
    pub tip: Option<String>,
    /// What the button does that he holds in a vehicle, and how far he has held it.
    pub held: Option<(&'static str, f32)>,
    /// What the keys do to whoever he has turned to.
    prompts: List,
    /// What the wave that he surfs is worth, and how a heat stands.
    scores: Scores,
    /// How the race stands that he is in.
    race: Card,
    /// Who said what in the streets last, and for how many seconds that is still read.
    said: Option<(String, String, f32)>,
}

impl Display {
    /// He has pressed something: for a moment a scene says how to skip it.
    pub fn stirs(&mut self) {
        self.pressed = 3.0;
    }

    /// Draws all of it over the island. Without a story there is still his phone, which needs an
    /// `atlas` while it shows a map. A `note` is what Play itself has to say, such as what has come of a cheat code.
    pub fn draw(&mut self, ui: &Ui, play: &Play, atlas: Option<Atlas>, moment: &Moment, note: Option<String>, seconds: f32) {
        let (painter, whole, pocket) = (ui.painter(), ui.max_rect(), &play.pocket);
        let nothing = Screen::default();
        let (screen, leads) = (play.scene().unwrap_or(&nothing), play.is_filmed());
        // It gets dark with the picture that it lies on.
        if let Some(since) = screen.logo {
            self.logo.draw(ui, since);
        }
        let dark = screen.dark.max(pocket.dark).max(play.race_dark());
        if dark > 0.0 {
            painter.rect_filled(whole, 0.0, Color32::from_black_alpha((255.0 * dark) as u8));
        }
        // The camera that films him on his way brings them at once, with its first look.
        let share = if play.is_cinematic() { 1.0 } else { eased(screen.bars) };
        let bar = 0.5 * (whole.height() - whole.width() / WIDE).max(0.0) * share;
        if bar > 0.0 {
            let strip = vec2(whole.width(), bar);
            for corner in [whole.min, whole.left_bottom() - vec2(0.0, bar)] {
                painter.rect_filled(Rect::from_min_size(corner, strip), 0.0, Color32::BLACK);
            }
        }
        if let Some((title, since)) = &screen.title {
            // On the picture between the black bars, and beside his phone.
            let (free, high) = (self.handset.leaves(whole), whole.height().min(whole.width() / WIDE));
            title::draw(painter, Rect::from_center_size(free.center(), vec2(free.width(), high)), title, *since);
        }
        let notices = pocket.notices();
        let shows = phone::Shows { phone: &pocket.phone, facts: pocket.facts(), play: Some(play), atlas, notices: &notices };
        self.handset.draw(painter, whole, shows, moment, seconds);
        let now = play.street_talk().map(|(name, text)| (name.to_owned(), text.to_owned(), STAYS));
        self.said = now.or(self.said.take().map(|(name, text, left)| (name, text, left - seconds))).filter(|it| it.2 > 0.0);
        let barred = screen.bars > 0.5;
        let (middle, [talk, task]) = (whole.center().x, rooms(whole));
        let said = self.said.as_ref().filter(|_| !leads).map(|(name, text, left)| (name, text, (left / 0.2).min(1.0)));
        if let Some((name, text, share)) = screen.subtitle.as_ref().map(|(name, text)| (name, text, 1.0)).or(said) {
            let galley = subtitle(painter, whole, if barred { whole.width() } else { talk }, name, text);
            let high = galley.size().y;
            let top = if !barred {
                whole.bottom() - TALK * whole.height() - high
            } else if high + 16.0 < bar {
                // Inside the bar if there is room for it.
                whole.bottom() - bar + 10.0 + 0.4 * (bar - high - 10.0)
            } else {
                whole.bottom() - high - 14.0
            };
            write(painter, pos2(middle, top), galley, share);
        }
        // What he has taken on in the streets, his work for RydeGo, or what the story wants.
        let lead = play.street_hud().lead.filter(|_| !leads).map(|it| (it, 1.0));
        let work = || pocket.task().filter(|it| it.1 > 0.0 && !play.watches_show()).map(|(words, share)| (words.to_owned(), share));
        if let Some((words, share)) = lead.or_else(work).or_else(|| screen.goal.clone()).filter(|_| screen.subtitle.is_none()) {
            let galley = lines(painter, &words, (0.019 * whole.height()).clamp(13.0, 28.0), task);
            write(painter, pos2(middle, whole.bottom() - TASK * whole.height() - galley.size().y), galley, share);
        }
        self.pressed -= seconds;
        if ui.input(|it| it.events.iter().any(|it| matches!(it, egui::Event::Key { pressed: true, .. }))) {
            self.stirs();
        }
        let told = note.map(|it| (it, 0.0)).or_else(|| self.hint(play, screen, leads)).filter(|_| !self.quiet);
        let mut fades = painter.clone();
        // In a scene one can still skip what is told in the dark.
        fades.multiply_opacity(if leads { 1.0 } else { 1.0 - dark });
        self.hints.draw(&fades, whole, told, seconds);
    }

    /// What there is to tell him, the most important thing first, and how far the key for it is held.
    fn hint(&self, play: &Play, screen: &Screen, leads: bool) -> Option<(String, f32)> {
        let pocket = &play.pocket;
        if play.watches_show() {
            let asks = play.may_leave_show() && self.pressed > 0.0;
            return play.show_line().or_else(|| asks.then(|| ("Hold [Space] to leave the show.".into(), screen.skips)));
        }
        if leads || screen.bars > 0.5 {
            let can = screen.bars > 0.5 && screen.logo.is_none() && (self.pressed > 0.0 || screen.skips > 0.0);
            return can.then(|| ("Hold [Space] to skip.".into(), screen.skips));
        }
        if let Some((words, share)) = self.held {
            return Some((words.into(), share));
        }
        if let Some(share) = play.is_grabbed() {
            return Some(("Somebody drags you out. Drive faster to shake them off.".into(), share));
        }
        if pocket.phone.films() {
            // The camera has all of the window.
            return None;
        }
        if let Some(share) = pocket.skips(play).filter(|_| !pocket.phone.is_out()) {
            return Some(("Hold [Space] to be there at once.".into(), share));
        }
        if let Some(line) = play.show_line() {
            return Some(line);
        }
        let ride = || {
            let looks = pocket.phone.is_out() && pocket.phone.page() == Page::RydeGo;
            let driver = pocket.facts().driver.as_ref().filter(|it| looks && phone::waits(it))?;
            Some(format!("Press [F] to get {}.", if driver.bike { "on" } else { "in" }))
        };
        let words = play.autodrive_line().or_else(|| play.flight_line()).or_else(|| play.toll_line()).or_else(|| play.race_line()).or_else(|| play.service_line()).or_else(|| play.surf_line()).or_else(|| play.dining_line()).or_else(|| play.fishing_line()).or_else(|| play.closet_line()).map(|it| it.0);
        let hidden = || {
            let wanted = play.wanted()?;
            let hurt = play.health().is_some_and(|it| it < 0.5) && !play.status().driving;
            let words = match wanted.level {
                _ if wanted.seen => (wanted.level > 2 && hurt).then_some("Stand still to give yourself up.")?,
                _ if wanted.hides => "You are hidden. Stay there until they give up.",
                _ if wanted.left < 0.55 => return None,
                _ if !wanted.met => "The police are on their way. Get out of the circle on the map.",
                1 => "Stay out of sight, or leave the circle on the map.",
                _ => "They have lost you. Stay out of sight.",
            };
            Some(words.to_owned())
        };
        let calls = || play.street_hud().called.then(|| "Somebody is calling the police.".to_owned());
        let words = words.or_else(ride).or_else(hidden).or_else(calls).or_else(|| Some(play.low_fuel_line()?.0));
        words.or_else(|| self.tip.clone()).map(|it| (it, 0.0))
    }

    /// Whether there is a card of glass, and so a picture to blur.
    pub fn has_glass(&self) -> bool {
        self.banners.show() || self.balance.shows()
    }

    /// What he has at the upper right, and at the lower right whoever calls or writes, and what
    /// RydeGo has for him. That lies on top of everything else, the full map as well, which has buttons
    /// of its own at its edges.
    pub fn tell(&mut self, ui: &Ui, play: &Play, full_map: bool, seconds: f32) {
        let (painter, whole, pocket) = (ui.painter(), ui.max_rect(), &play.pocket);
        let nothing = Screen::default();
        let (screen, leads) = (play.scene().unwrap_or(&nothing), play.is_filmed());
        self.clock += seconds;
        let edge = EDGE * whole.height();
        let mut room = whole.shrink(edge);
        if full_map {
            (room.min.y, room.max.y) = (whole.top() + 56.0, room.bottom().min(whole.bottom() - 56.0 - 0.45 * edge));
        }
        if leads {
            // In the picture between the black bars.
            let picture = picture(whole, screen.framed);
            (room.min.y, room.max.y) = (room.top().max(picture.top() + 0.8 * edge), room.bottom().min(picture.bottom() - 0.8 * edge));
        } else {
            // What he has stands below what the police want of him.
            let below = self.heat.draw(painter, room, play, full_map, banner::unit(whole.height()), seconds);
            let rest = Rect::from_min_max(room.min + vec2(0.0, below), room.max);
            let needs = self.balance.draw(painter, rest, &pocket.purse, self.blurred, seconds);
            self.corner = rest.right_top() + vec2(0.0, needs);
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
        let cards = self.banners.draw(painter, told.chain(own).collect(), way, seconds);
        // Above the cards in that corner, or in their place.
        let above = if films { 0.0 } else { cards };
        let hud = play.street_hud();
        let prompts = play.prompts().filter(|_| !leads).map(|it| (it, hud.fight.map(|bars| (bars, hud.warning))));
        let surfs = play.surf_table().filter(|_| !leads && !out && !full_map && prompts.is_none());
        let races = play.race_table().filter(|_| !leads && !out && !full_map && prompts.is_none());
        self.prompts.draw(painter, room.right_bottom() - vec2(0.0, above), way.unit, prompts, seconds);
        self.scores.draw(painter, room.right_bottom() - vec2(0.0, above), way.unit, surfs, seconds);
        self.race.draw(painter, (whole, room.right_bottom() - vec2(0.0, above)), way.unit, races, seconds);
    }
}

/// From 0 to 1 without a jolt at either end.
fn eased(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// How wide what people say may be, and the line that says what to do. Both stand in the middle, and
/// are always so narrow that neither the small map nor a card in the other corner covers them, and
/// his phone not what is said above that line. So nothing has to make room for those.
fn rooms(whole: Rect) -> [f32; 2] {
    let high = whole.height();
    let card = EDGE * high + banner::wide() * banner::unit(high);
    let beside = card.max(minimap::corner(whole).right() - whole.left());
    [beside.max(held::wide(high)), beside].map(|it| (whole.width() - 2.0 * (it + 0.012 * high)).max(0.36 * whole.width()))
}

/// Around a middle, in as many lines as it needs.
fn lines(painter: &Painter, text: &str, size: f32, most: f32) -> Arc<Galley> {
    let mut job = hint::keyed(text, &FontId::proportional(size), TEXT);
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
fn subtitle(painter: &Painter, whole: Rect, most: f32, name: &str, text: &str) -> Arc<Galley> {
    let size = (0.030 * whole.height()).clamp(16.0, 40.0);
    let format = |font_id, color| TextFormat { font_id, color, ..TextFormat::default() };
    let mut job = LayoutJob { halign: Align::Center, ..LayoutJob::default() };
    job.append(name, 0.0, format(bold(size), NAME));
    job.append(text, 0.45 * size, format(FontId::proportional(size), TEXT));
    even(painter, job, size, most.min(0.66 * whole.width()).min(32.0 * size))
}

/// Light letters that one can read on anything.
fn write(painter: &Painter, at: Pos2, galley: Arc<Galley>, share: f32) {
    let shade = hint::shade(painter, &galley);
    for by in [vec2(1.5, 0.0), vec2(-1.5, 0.0), vec2(0.0, 1.5), vec2(0.0, -1.5), vec2(0.0, 2.5)] {
        painter.add(TextShape::new(at + by, shade.clone(), Color32::BLACK).with_opacity_factor(0.75 * share));
    }
    painter.add(TextShape::new(at, galley, TEXT).with_opacity_factor(share));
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
