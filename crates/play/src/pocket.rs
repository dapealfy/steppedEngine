//! What Rafael has in his pockets: a phone and some money. Here the phone learns how things
//! stand in the world, and what he chooses on it happens: somebody comes for him and is paid,
//! nobody picks up, or he begins to work.

mod hand;

use std::collections::HashMap;

use glam::{Mat4, Vec2, Vec3, Vec3Swizzles, vec2};
use serde::{Deserialize, Serialize};
use studio_assets::crowd::Passers;
use studio_assets::story::StoryIndex;
use studio_core::Id;
use studio_town::Mesh;

use crate::crowd::{Luck, Said};
use crate::follow::View;
use crate::door::ease;
use crate::math::{approach, heading_of};
use crate::notice::{About, Notice};
use crate::phone::{App, Contact, Driver, Facts, Goal, Mail, Page, Phone, Press, Spot, Wish, Work, price};
use crate::purse::{Purse, written};
use crate::rydego::Shift;
use crate::hearing::Heard;
use crate::story::{Band, Cue, Pin, What};
use crate::{Controls, Mover, Play, Ride, Stage, dealer};
pub(crate) use hand::{Finder, own_eyes};
use hand::Hand;

/// What he has as the story begins, after Bobby has had his savings.
pub const BEGINS_WITH: i64 = 268_000;
/// RydeGo offers him so many places, and none that is closer than that.
const GOALS: usize = 12;
const CLOSE: f32 = 150.0;
/// A way by road is about so many times longer than the straight one, as long as nobody has
/// looked for it.
const WINDS: f32 = 1.35;
/// Once he has gone further than that the places are put into their order anew.
const MOVES: f32 = 60.0;
/// Whoever comes for him and stands further away than that has not got through to him.
const AFAR: f32 = 18.0;
/// Seconds that it rings before he gives up, that somebody needs who has their hands full, and
/// that one reads what comes of it.
const RINGS: f32 = 9.0;
const HANGS_UP: f32 = 4.2;
const READS: f32 = 6.5;
/// What RydeGo's app for drivers says once it is on his phone.
const INSTALLED: &str = "Installed. Open it to take jobs.";
/// So many messages are on the screen at once, and so many of everybody are kept.
const AT_ONCE: usize = 2;
const LETTERS: usize = 12;
/// How much of what the map shows from top to bottom his mark moves in a second, at first and
/// later, and the seconds until then.
const PACES: [f32; 2] = [0.26, 1.05];
const RACES: [f32; 2] = [0.4, 2.0];
/// Once it has stood still for so long, it begins slowly again.
const RESTS: f32 = 0.35;
/// Seconds that he holds the key to be there at once, how far it has to be for that, and where
/// he finds himself again: so many metres before they arrive.
const HOLDS: f32 = 0.9;
const WORTH: f32 = 220.0;
const BEFORE: f32 = 70.0;
/// Seconds in which it gets dark for that, and light again.
const DARKENS: f32 = 0.4;
/// Those who come for him, the ones that he knows first. Their names in the cast are small.
const BIKERS: [&str; 7] = ["Udin", "Wayan", "Agus", "Ketut", "Rizal", "Made", "Yanto"];
const DRIVERS: [&str; 6] = ["Tini", "Joko", "Putu", "Slamet", "Dewa", "Hendra"];

/// Somewhere that RydeGo knows, and what it is called.
#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    pub name: String,
    pub place: Vec2,
}

/// What is still there when he comes back another day.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub rusos: i64,
    pub wallpaper: usize,
    #[serde(default)]
    pub silent: bool,
    /// What he has earned with RydeGo, and with how many jobs.
    pub earned: (i64, usize),
    /// What it was as the story began to count.
    #[serde(default)]
    pub counts: Option<i64>,
    /// Whether a bike of RydeGo took him to Merak, or a car, if any did.
    #[serde(default = "Kept::took_before")]
    pub took: Option<bool>,
    /// His own cars and his bike, with where they stand.
    #[serde(default)]
    pub vehicles: Vec<crate::owned::Vehicle>,
    /// His fishing rod, and what he has caught with it.
    #[serde(default)]
    pub tackle: crate::fishing::Tackle,
    /// What he owns to put on, and what of it he wears.
    #[serde(default)]
    pub closet: crate::closet::Closet,
    /// His weapons, and the rounds for them.
    #[serde(default)]
    pub arsenal: crate::arms::Arsenal,
    /// The one who sells them knows him.
    #[serde(default)]
    pub known: bool,
    /// How he surfs.
    #[serde(default)]
    pub surfing: crate::surfing::Records,
    /// How he races.
    #[serde(default)]
    pub races: crate::racing::Records,
}

impl Kept {
    /// Whoever played before this was kept went there on the bike.
    fn took_before() -> Option<bool> {
        Some(true)
    }
}

/// Whoever he has ordered.
struct Booked {
    name: String,
    bike: bool,
    goal: Address,
    rusos: i64,
    paid: bool,
    /// He knows that they are there, and later that they can't get any closer to where he wants
    /// to go.
    greeted: bool,
    sorry: bool,
}

/// He calls somebody.
struct Calling {
    name: String,
    since: f32,
}

/// The mark that he puts on the map, to go anywhere.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Mark {
    place: Vec2,
    /// Seconds for which it has been moved, and for which it has stood still since then.
    runs: f32,
    still: f32,
}

impl Mark {
    fn at(place: Vec2) -> Self {
        Self { place, ..Self::default() }
    }

    /// Moves it east and south over a map that shows so many metres from top to bottom. The longer
    /// that takes, the faster it goes.
    fn steer(&mut self, way: Vec2, metres: f32, seconds: f32) {
        let way = way.clamp_length_max(1.0);
        if way == Vec2::ZERO {
            self.still += seconds;
            if self.still > RESTS {
                self.runs = 0.0;
            }
            return;
        }
        (self.runs, self.still) = (self.runs + seconds, 0.0);
        let far = ease(RACES[0], RACES[1], self.runs);
        self.place += way * (PACES[0] + (PACES[1] - PACES[0]) * far) * metres * seconds;
    }
}

/// He does not want to see the way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Skip {
    #[default]
    No,
    Darkens,
    /// Seconds since they have been put there, and whether they have been put there again once
    /// the ground was made.
    Waits(f32, bool),
}

#[derive(Default)]
pub struct Pocket {
    pub phone: Phone,
    pub purse: Purse,
    /// His own cars and his bike.
    pub fleet: Vec<crate::owned::Vehicle>,
    /// His fishing rod, and what he has caught with it.
    pub tackle: crate::fishing::Tackle,
    /// What he owns to put on.
    pub closet: crate::closet::Closet,
    /// His weapons, and the rounds for them, and whether the one who sells them knows him.
    pub arsenal: crate::arms::Arsenal,
    pub known: bool,
    /// The waves that he has ridden so far.
    pub surfing: crate::surfing::Records,
    /// The races that he has ridden so far.
    pub races: crate::racing::Records,
    facts: Facts,
    /// All that RydeGo knows, and what it offers him where he is, in the order of its page.
    addresses: Vec<Address>,
    goals: Vec<Address>,
    /// Where he was as they were put into that order, and how many ways have been measured.
    sorted: Option<Vec3>,
    measured: usize,
    /// The first of them is where the story wants him to go, and the others are in the order of
    /// the ways to them.
    led: bool,
    by_road: bool,
    /// What the streets are called.
    streets: HashMap<Id, String>,
    booked: Option<Booked>,
    calling: Option<Calling>,
    /// What came up by itself, the newest first, and whether something has since the last frame.
    told: Vec<Notice>,
    rung: bool,
    /// Where his mark is on its map, the closest place on a road to that, for which place that is,
    /// and whether the last of the goals is what he has chosen like this.
    mark: Mark,
    spot: Option<Address>,
    looked: Option<Vec2>,
    marked: bool,
    /// The corners of the land on which there are roads.
    within: Option<[Vec2; 2]>,
    pub(crate) shift: Shift,
    /// What he had earned with it as the story began to count that, if it does.
    pub(crate) counts: Option<i64>,
    /// Whether a bike of RydeGo took him to Merak, or a car, if any did.
    took: Option<bool>,
    band: Option<Band>,
    luck: Luck,
    skip: Skip,
    held: f32,
    /// How dark it is while he is brought to the end of a way, from 0 to 1.
    pub dark: f32,
    /// The phone has come out by itself, where one waits for a ride.
    came_out: bool,
    hand: Hand,
    /// Seconds until RydeGo's app for drivers is on his phone, while it is on its way there.
    installs: Option<f32>,
}

/// Whose numbers he has.
fn numbers() -> Vec<Contact> {
    let known = [("Mama", "Lombok"), ("Bobby", "Boss"), (dealer::NAME, dealer::ABOUT)];
    known.map(|(name, about)| Contact { name: name.into(), about: about.into(), letters: Vec::new() }).into()
}

impl Pocket {
    /// As the story begins.
    pub fn new() -> Self {
        let facts = Facts { contacts: numbers(), ..Facts::default() };
        Self { purse: Purse::with(BEGINS_WITH), facts, luck: Luck::new(0x0070_e0e1), ..Self::default() }
    }

    /// Tells it which places there are, and what the streets are called.
    pub fn learn(&mut self, addresses: Vec<Address>, streets: HashMap<Id, String>) {
        (self.addresses, self.streets) = (addresses, streets);
        self.sorted = None;
    }

    /// Somebody comes for him, or takes him along, whom he has ordered himself.
    pub(crate) fn has_booked(&self) -> bool {
        self.booked.is_some()
    }

    /// Whoever comes has been ordered with the phone, for trying out such a trip.
    #[cfg(test)]
    pub(crate) fn has_ordered(&mut self, to: Vec3) {
        let goal = Address { name: "There".into(), place: to.xz() };
        self.booked = Some(Booked { name: "Joko".into(), bike: false, goal, rusos: 0, paid: false, greeted: true, sorry: true });
    }

    pub fn knows_places(&self) -> bool {
        !self.addresses.is_empty()
    }

    /// Lets one hear it.
    pub fn let_ring(&mut self, library: StoryIndex) {
        self.band = Some(Band::apart(library));
    }

    pub fn facts(&self) -> &Facts {
        &self.facts
    }

    /// What the workshop knows about his cars and about those that are for sale.
    pub(crate) fn set_garage(&mut self, vehicles: Vec<crate::phone::Owned>, offers: Vec<crate::phone::Offer>, garage: [usize; 2]) {
        (self.facts.vehicles, self.facts.offers, self.facts.garage) = (vehicles, offers, garage);
    }

    /// How many have written something below each post of Pamer, and in which order its second tab
    /// shows them. Without an order that stays as it is.
    pub fn set_pamer(&mut self, comments: Vec<usize>, feed: Option<Vec<usize>>) {
        self.facts.comments = comments;
        self.facts.feed = feed.unwrap_or_else(|| std::mem::take(&mut self.facts.feed));
    }

    pub fn set_photos(&mut self, photos: usize) {
        self.facts.photos = photos;
    }

    /// Who calls, what RydeGo has for him, and who has written, in the order in which one wants to
    /// know that.
    pub fn notices(&self) -> Vec<Notice> {
        // He sees that already.
        let sees = self.phone.is_out() && self.phone.page() == Page::Driver;
        let (calls, writes): (Vec<_>, Vec<_>) = self.told.iter().cloned().partition(|it| it.about == About::Call);
        calls.into_iter().chain(self.shift.offer().filter(|_| !sees)).chain(writes).collect()
    }

    /// How much is left of the time that RydeGo waits for his answer, from 1 to 0.
    pub fn offer_left(&self) -> Option<f32> {
        self.shift.offer().map(|it| it.left / crate::rydego::ASKS)
    }

    /// Where his mark is, and whether nobody moves it right now.
    pub fn mark(&self) -> Vec2 {
        self.mark.place
    }

    pub fn mark_rests(&self) -> bool {
        self.mark.still > 0.0
    }

    /// He puts it there at once.
    pub fn put_mark(&mut self, place: Vec2) {
        self.mark = Mark::at(place);
    }

    /// Where he would get off if his mark stayed where it is.
    pub fn spot(&self) -> Option<Vec2> {
        self.spot.as_ref().map(|it| it.place)
    }

    /// Where one of the goals on its page is.
    pub fn goal(&self, index: usize) -> Option<Vec2> {
        self.goals.get(index).map(|it| it.place)
    }

    /// Where whoever takes him along goes.
    pub fn ride_goal(&self) -> Option<Vec2> {
        self.booked.as_ref().map(|it| it.goal.place)
    }

    /// He moves his mark east and south over a map that shows so many metres from top to bottom.
    pub fn steer(&mut self, way: Vec2, metres: f32, seconds: f32) {
        self.mark.steer(way, metres, seconds);
    }

    pub fn street(&self, id: Id) -> Option<&str> {
        self.streets.get(&id).map(String::as_str)
    }

    /// What RydeGo would offer him at a place of the island, for `examples/jobs.rs`.
    pub fn would_offer(&mut self, play: &Play, place: Vec2, on_foot: bool) -> Option<crate::phone::Job> {
        let mut shift = std::mem::take(&mut self.shift);
        let found = shift.finds(self, play, place, on_foot);
        self.shift = shift;
        found
    }

    /// Where his work takes him.
    pub fn pin(&self) -> Option<Pin> {
        let (place, name) = self.shift.goal()?;
        Some(Pin { place, what: What::Goal, name })
    }

    /// What he has to do for RydeGo now, and how much of that one sees.
    pub fn task(&self) -> Option<(&str, f32)> {
        self.shift.task()
    }

    pub fn kept(&self) -> Kept {
        let (vehicles, tackle, closet, arsenal) = (self.fleet.clone(), self.tackle.clone(), self.closet.clone(), self.arsenal.clone());
        Kept { rusos: self.purse.rusos(), wallpaper: self.phone.wallpaper, silent: self.phone.silent, earned: self.shift.earned, counts: self.counts, took: self.took, vehicles, tackle, closet, arsenal, known: self.known, surfing: self.surfing, races: self.races }
    }

    pub fn restore(&mut self, kept: Kept) {
        self.purse = Purse::with(kept.rusos);
        self.phone.wallpaper = kept.wallpaper % crate::phone::WALLPAPERS;
        self.phone.silent = kept.silent;
        self.shift.earned = kept.earned;
        self.counts = kept.counts;
        self.fleet = kept.vehicles;
        self.tackle = kept.tackle;
        self.closet = kept.closet;
        (self.arsenal, self.known) = (kept.arsenal, kept.known);
        (self.surfing, self.races) = (kept.surfing, kept.races);
        if let Some(bike) = kept.took {
            self.rode_with(bike);
        }
    }

    /// RydeGo takes him on as a driver, or has not done so yet. With `after`, its app for drivers
    /// comes onto his phone that many seconds later and says so; without, it is there or not.
    pub fn hire(&mut self, hired: bool, after: Option<f32>) {
        match after.filter(|_| hired && !self.facts.hired) {
            Some(seconds) => self.installs = Some(seconds),
            None => (self.facts.hired, self.installs) = (hired, None),
        }
    }

    /// A driver of RydeGo has taken him to Merak, on a bike or in a car. Only that one's number
    /// he has from then on.
    pub(crate) fn rode_with(&mut self, bike: bool) {
        self.took = Some(bike);
        let (name, about) = if bike { ("Udin", "RydeGo, bike") } else { ("Tini", "RydeGo, car") };
        self.meets(name, about);
    }

    /// What he has earned with RydeGo since the story began to count it, which is now if it has not
    /// yet.
    pub(crate) fn earned_since(&mut self) -> i64 {
        let earned = self.shift.earned.0;
        earned - *self.counts.get_or_insert(earned)
    }

    pub(crate) fn is_handing_over(&self) -> bool {
        self.shift.hands_over()
    }

    /// He has the number of somebody from now on. Returns whether he had not had it before.
    pub(crate) fn meets(&mut self, name: &str, about: &str) -> bool {
        let new = self.facts.contacts.iter().all(|it| it.name != name);
        if new {
            self.facts.contacts.push(Contact { name: name.into(), about: about.into(), letters: Vec::new() });
        }
        new
    }

    pub(crate) fn sound(&mut self, name: &str, level: f32) {
        if !self.phone.silent || !matches!(name, "ping" | "click") {
            self.signals(name, level);
        }
    }

    /// The same for what does not come out of his phone, however silent that is.
    pub(crate) fn signals(&mut self, name: &str, level: f32) {
        if let Some(band) = &mut self.band {
            band.sound(&Cue::simple(name, level), None);
        }
    }

    /// Whether his phone has told him something since it was asked the last time.
    pub(crate) fn has_rung(&mut self) -> bool {
        std::mem::take(&mut self.rung)
    }

    fn silence(&mut self, name: &str) {
        if let Some(band) = &mut self.band {
            band.sound(&Cue { ends: true, ..Cue::simple(name, 0.0) }, None);
        }
    }

    /// Somebody writes, or somebody whom he only knows from an app.
    pub(crate) fn write(&mut self, from: &str, app: Option<App>, text: &str) {
        self.keep(from, text);
        self.file(from, app, text);
        self.tell(Notice::from(from, app, text.to_owned(), READS));
    }

    /// An app has something to say.
    pub(crate) fn note(&mut self, app: App, text: String) {
        self.tell(Notice::of(app, text, READS));
    }

    fn tell(&mut self, notice: Notice) {
        self.sound("ping", -6.0);
        self.rung = true;
        self.told.insert(0, notice);
        let mut texts = 0;
        self.told.retain(|it| {
            texts += usize::from(it.about == About::Text);
            it.about != About::Text || texts <= AT_ONCE
        });
    }

    /// He can read it again on his phone, if he has their number.
    fn keep(&mut self, from: &str, text: &str) {
        let Some(contact) = self.facts.contacts.iter_mut().find(|it| it.name == from) else { return };
        if contact.letters.last().is_none_or(|it| it != text) {
            contact.letters.push(text.to_owned());
            let more = contact.letters.len().saturating_sub(LETTERS);
            contact.letters.drain(..more);
        }
    }

    /// All that anybody writes is among his messages, whoever they are.
    fn file(&mut self, from: &str, app: Option<App>, text: &str) {
        let facts = &mut self.facts;
        let last = facts.mail.iter().map(|it| it.last).max().unwrap_or(0) + 1;
        let place = facts.mail.iter().position(|it| it.from == from).unwrap_or(facts.mail.len());
        if place == facts.mail.len() {
            let known = facts.contacts.iter().find(|it| it.name == from).map(|it| it.about.clone());
            let about = known.or(app.map(|it| it.title().to_owned())).unwrap_or_default();
            facts.mail.push(Mail { from: from.into(), about, letters: Vec::new(), last });
        }
        let mail = &mut facts.mail[place];
        if mail.letters.last().is_none_or(|it| it != text) {
            mail.letters.push(text.to_owned());
            let more = mail.letters.len().saturating_sub(LETTERS);
            mail.letters.drain(..more);
        }
        mail.last = last;
    }

    pub(crate) fn mix(&mut self, heard: &mut Heard, view: &View) {
        if let Some(band) = &mut self.band {
            band.mix(heard, view, &[]);
        }
    }

    pub(crate) fn show(&self, passers: &mut Passers) {
        self.shift.show(passers);
    }

    /// `hands` is where he would hold something in his left hand and in his right one.
    pub(crate) fn build(&mut self, play: &Play, hands: [Option<Mat4>; 2], mesh: &mut Mesh, movers: &mut Vec<Mover>) {
        self.shift.build(play, hands[0], mesh, movers);
        let (feet, facing) = play.person.shown(play.share());
        let own = play.body.as_ref().zip(play.head()).map(|(it, (eyes, _))| it.frame(feet, facing).inverse().transform_point3(eyes));
        self.build_phone(hands[1], own, mesh, movers);
    }

    pub(crate) fn says(&self) -> impl Iterator<Item = Said> {
        self.shift.says()
    }

    pub(crate) fn bump(&self, feet: Vec3, wish: &mut Vec2, velocity: &mut Vec3) {
        self.shift.bump(feet, wish, velocity);
    }

    fn go_on(&mut self, play: &mut Play, controls: &Controls, seconds: f32) {
        self.purse.go_on(seconds);
        if let Some(band) = &mut self.band {
            band.go_on(seconds);
        }
        let filmed = play.is_filmed();
        if filmed || play.is_down() {
            self.phone.put_away();
        }
        if let Some(left) = self.installs.filter(|_| !filmed) {
            self.installs = Some(left - seconds).filter(|it| *it > 0.0);
            if self.installs.is_none() {
                self.facts.hired = true;
                self.note(App::Driver, INSTALLED.to_owned());
            }
        }
        if filmed {
            // Nobody in the film knows anything of this.
            self.hang_up();
            self.told.clear();
            (self.booked, self.skip, self.dark, self.came_out) = (None, Skip::No, 0.0, false);
        }
        if let Some(it) = play.story.as_ref().and_then(|it| it.screen.phone.as_ref()).filter(|it| !it.call) {
            self.keep(&it.from, &it.text);
        }
        self.phone.go_on(&self.facts, seconds);
        play.hold_phone(self, controls, seconds);
        self.call_on(seconds, || play.calls_dealer());
        for it in &mut self.told {
            (it.since, it.left) = (it.since + seconds, it.left - seconds);
        }
        self.told.retain(|it| it.left > 0.0);
        self.ride_on(play);
        self.skip_on(play, controls, seconds);
        let mut shift = std::mem::take(&mut self.shift);
        shift.go_on(self, play, seconds);
        self.shift = shift;
        self.wait_for_ride(play);
        self.look_around(play);
        self.facts.rusos = self.purse.rusos();
        self.facts.earned = self.shift.earned;
        (self.facts.work, self.facts.job) = self.shift.stands();
    }

    /// Where RydeGo picks up in the story the phone comes out by itself, with the way to the club.
    fn wait_for_ride(&mut self, play: &Play) {
        let waits = play.story.as_ref().is_some_and(|it| it.screen.rides);
        if waits && !self.came_out && !self.phone.is_out() {
            self.sort(play);
            self.phone.open(Page::With(0));
        } else if !waits && self.came_out && self.phone.page() == Page::With(0) {
            self.phone.put_away();
        }
        self.came_out = waits;
    }

    /// Which places there are around him, and how far it is to them by road: one of them in every
    /// frame, and only while he holds the phone.
    fn look_around(&mut self, play: &Play) {
        if !self.phone.is_out() {
            return;
        }
        let place = play.focus().0;
        if self.phone.page() == Page::Mark {
            return self.look_at_mark(play);
        }
        // Their order does not change while he looks at them, but how far they are does.
        let chooses = !self.goals.is_empty() && matches!(self.phone.page(), Page::RydeGo | Page::With(_));
        if self.sorted.is_none_or(|it| it.distance(place) > MOVES) {
            if chooses {
                (self.sorted, self.measured) = (Some(place), 0);
            } else {
                self.sort(play);
            }
        } else if let Some(goal) = self.goals.get(self.measured) {
            if let Some(metres) = play.metres_between(place, goal.place) {
                self.facts.goals[self.measured].metres = metres;
            }
            self.measured += 1;
        } else if !self.by_road && !chooses {
            self.sort_by_road();
        }
    }

    /// Which road is closest to his mark, and what the way there costs. RydeGo only stops where one
    /// can drive, whatever he has put it on.
    fn look_at_mark(&mut self, play: &Play) {
        if self.within.is_none() {
            self.within = play.streets_within();
        }
        let Some([low, high]) = self.within else { return };
        self.mark.place = self.mark.place.clamp(low, high);
        let mark = self.mark.place;
        if self.looked == Some(mark) {
            return;
        }
        let from = play.focus().0;
        let Some((id, spot)) = play.closest_stop(mark) else { return };
        let road = self.street(id).unwrap_or("A road without a name").to_owned();
        let mut stop = Spot { road: road.clone(), metres: WINDS * from.xz().distance(spot), walks: spot.distance(mark) };
        // Finding the way takes longer than a frame has, while the mark moves.
        if self.mark_rests() {
            self.looked = Some(mark);
            stop.metres = play.metres_between(from, spot).unwrap_or(stop.metres);
        }
        self.facts.mark = Some(stop);
        self.spot = Some(Address { name: road, place: spot });
    }

    /// He wants to go where his mark is. That is one more goal, after all the others.
    fn go_to_mark(&mut self) {
        let Some((address, spot)) = self.spot.clone().zip(self.facts.mark.clone()) else { return };
        if std::mem::replace(&mut self.marked, true) {
            self.goals.pop();
            self.facts.goals.pop();
        }
        self.facts.goals.push(Goal { name: address.name.clone(), metres: spot.metres });
        self.goals.push(address);
        self.phone.open(Page::With(self.goals.len() - 1));
    }

    /// The way can be much longer than it looks: there may be a gorge in between.
    fn sort_by_road(&mut self) {
        if std::mem::take(&mut self.marked) {
            self.goals.pop();
            self.facts.goals.pop();
        }
        let mut both: Vec<_> = self.goals.drain(..).zip(self.facts.goals.drain(..)).collect();
        let stays = usize::from(self.led).min(both.len());
        both[stays..].sort_by(|a, b| a.1.metres.total_cmp(&b.1.metres));
        (self.goals, self.facts.goals) = both.into_iter().unzip();
        self.by_road = true;
    }

    /// The closest ones first, after the one that the story wants him to go to.
    fn sort(&mut self, play: &Play) {
        let place = play.focus().0;
        let away = |it: &Address| it.place.distance(place.xz());
        let told = play.story.as_ref().and_then(|it| it.screen.pins.iter().find(|it| it.what == What::Goal));
        let first = told.map(|it| Address { name: it.name.clone(), place: it.place });
        (self.led, self.by_road, self.marked) = (first.is_some(), false, false);
        let same = |it: &Address| first.as_ref().is_some_and(|first| first.place.distance(it.place) < 80.0);
        let mut others: Vec<&Address> = self.addresses.iter().filter(|it| away(it) > CLOSE && !same(it)).collect();
        others.sort_by(|a, b| away(a).total_cmp(&away(b)));
        let others: Vec<Address> = others.into_iter().take(GOALS).cloned().collect();
        self.goals = first.into_iter().chain(others).collect();
        self.facts.goals = self.goals.iter().map(|it| Goal { name: it.name.clone(), metres: WINDS * away(it) }).collect();
        (self.sorted, self.measured) = (Some(place), 0);
    }

    /// He calls somebody, whoever that is.
    fn call(&mut self, who: usize) {
        let Some(name) = self.facts.contacts.get(who).map(|it| it.name.clone()) else { return };
        self.hang_up();
        self.told.retain(|it| it.about != About::Call);
        self.sound("dial", -8.0);
        self.told.insert(0, Notice { asks: true, ..Notice::call(&name, "Calling…", RINGS + 3.0) });
        self.calling = Some(Calling { name, since: 0.0 });
        // One line at the edge of the screen says all there is to say.
        self.phone.put_away();
    }

    /// Returns whether he was calling anybody.
    fn hang_up(&mut self) -> bool {
        let calls = self.calling.take().is_some();
        if calls {
            self.silence("dial");
            self.told.retain(|it| it.about != About::Call);
        }
        calls
    }

    fn call_on(&mut self, seconds: f32, answers: impl FnOnce() -> Option<f32>) {
        let Some(calling) = &mut self.calling else { return };
        calling.since += seconds;
        let (name, since) = (calling.name.clone(), calling.since);
        if name == dealer::NAME && (since - seconds..since).contains(&dealer::PICKS_UP) && let Some(lasts) = answers() {
            self.calling = None;
            self.silence("dial");
            if let Some(it) = self.told.iter_mut().find(|it| it.about == About::Call) {
                (it.text, it.left, it.asks) = ("On the phone".into(), lasts, false);
            }
            return;
        }
        // Those who drive have both hands on something else.
        if self.facts.contacts.iter().any(|it| it.name == name && it.about.starts_with("RydeGo")) && since > HANGS_UP {
            self.hang_up();
            self.sound("hang", -10.0);
            self.write(&name, None, "I'm on the road, bro. Just order me in RydeGo.");
        } else if since > RINGS {
            self.calling = None;
            self.silence("dial");
            self.sound("hang", -10.0);
            if let Some(it) = self.told.iter_mut().find(|it| it.about == About::Call) {
                (it.text, it.left, it.asks) = ("No answer".into(), 2.4, false);
            }
        }
    }

    /// Whoever he has ordered comes, takes him along and is paid.
    fn ride_on(&mut self, play: &mut Play) {
        let ride = play.ride();
        let Some(mut booked) = self.booked.take() else {
            self.facts.driver = None;
            return;
        };
        let Some(ride) = ride.filter(|it| it.stage != Stage::Leaves) else {
            if !booked.paid {
                self.note(App::RydeGo, format!("{} could not wait any longer.", booked.name));
            }
            self.facts.driver = None;
            return;
        };
        if ride.stage == Stage::Waits && !booked.paid && !booked.greeted {
            booked.greeted = true;
            let away = ride.place.distance(play.feet());
            let words = if away > AFAR { format!("I'm stuck in the traffic, {away:.0} m away. Can you come here?") } else { "I'm here, bro.".into() };
            self.write(&booked.name, Some(App::RydeGo), &words);
        }
        if ride.stage == Stage::Rides && !booked.paid {
            // He could not have ordered it without having that much.
            booked.paid = true;
            self.told.retain(|it| it.app != Some(App::RydeGo));
            self.purse.pay(if booked.bike { "RydeGo by bike" } else { "RydeGo by car" }, booked.rusos);
        }
        self.facts.driver = Some(Driver {
            name: booked.name.clone(),
            bike: booked.bike,
            aboard: ride.aboard,
            metres: if ride.left < 1e6 { ride.left } else { 0.0 },
            goal: booked.goal.name.clone(),
            rusos: booked.rusos,
        });
        if ride.stage == Stage::Rides && ride.there {
            let away = ride.place.xz().distance(booked.goal.place);
            if away > AFAR && !std::mem::replace(&mut booked.sorry, true) {
                self.write(&booked.name, Some(App::RydeGo), &format!("Macet, Bro. (It's jammed.) {} is {away:.0} m from here.", booked.goal.name));
            }
            play.get_off();
        }
        if booked.paid && ride.stage == Stage::Waits {
            play.send_away();
            self.facts.driver = None;
            return;
        }
        self.booked = Some(booked);
    }

    /// Nobody has to sit through a long way.
    fn skip_on(&mut self, play: &mut Play, controls: &Controls, seconds: f32) {
        let far = play.ride().is_some_and(|it| it.stage == Stage::Rides && !it.there && it.left > WORTH && it.left < 1e6);
        match self.skip {
            Skip::No => {
                let holds = far && self.booked.is_some() && controls.space && !self.phone.is_out();
                self.held = if holds { self.held + seconds } else { 0.0 };
                self.dark = approach(self.dark, 0.0, seconds / DARKENS);
                if self.held > HOLDS {
                    (self.skip, self.held) = (Skip::Darkens, 0.0);
                }
            }
            Skip::Darkens => {
                self.dark = approach(self.dark, 1.0, seconds / DARKENS);
                if self.dark >= 1.0 {
                    self.skip = if play.jump_ahead(BEFORE) { Skip::Waits(0.0, false) } else { Skip::No };
                }
            }
            Skip::Waits(since, again) => {
                let there = play.is_there() || since > 12.0;
                self.skip = match (there, again) {
                    // They have gone on while the ground was made.
                    (true, false) if since > 0.3 => {
                        play.jump_ahead(BEFORE);
                        Skip::Waits(0.0, true)
                    }
                    (true, true) if since > 0.3 => Skip::No,
                    _ => Skip::Waits(since + seconds, again),
                };
            }
        }
    }

    /// How far he has held the key to be there at once, from 0 to 1. Nothing if he cannot.
    pub fn skips(&self, play: &Play) -> Option<f32> {
        let ride = play.ride()?;
        let can = self.booked.is_some() && ride.stage == Stage::Rides && !ride.there && ride.left > WORTH && ride.left < 1e6;
        can.then_some(self.held / HOLDS)
    }
}

impl Play {
    /// He takes the phone out, or puts it away. Not while the story has him, and not while he
    /// lies on the road.
    pub fn toggle_phone(&mut self) {
        if !self.pocket.phone.is_out() && !self.frees_a_hand() {
            return;
        }
        let hands = self.boarding.is_none() && !self.is_down() && !self.is_filmed();
        if self.pocket.phone.is_out() || hands && self.started {
            self.pocket.phone.toggle();
            let work = self.pocket.facts.work;
            if self.pocket.phone.is_out() && matches!(work, Work::Offered | Work::Busy) {
                // Somebody waits for an answer, which takes one more key, or for what he brings: then he
                // sees the way there.
                self.pocket.phone.open_at(Page::Driver, usize::from(work == Work::Offered));
            }
        }
    }

    /// The player answers what has come up on the screen, without taking the phone out: takes the
    /// job, or leaves it, hangs up, or has read it. False if there is nothing to answer.
    pub fn answer(&mut self, yes: bool) -> bool {
        if !yes && self.pocket.hang_up() {
            self.pocket.sound("hang", -10.0);
        } else if self.pocket.facts.work == Work::Offered {
            self.pocket.shift.takes(yes);
            self.pocket.sound(if yes { "ping" } else { "hang" }, -14.0);
        } else if yes || self.pocket.told.is_empty() {
            return false;
        } else {
            self.pocket.told.remove(0);
        }
        true
    }

    /// Where RydeGo picks up in the story: a bike or else a car, without choosing it on the phone.
    pub fn rides(&mut self, bike: bool) {
        if self.story.as_ref().is_some_and(|it| it.screen.rides) {
            self.book(bike, 0);
        }
    }

    /// The player presses something while the phone is out. What only the app can do is returned.
    pub fn press_phone(&mut self, press: Press) -> Option<Wish> {
        if press == Press::Back && self.pocket.hang_up() {
            self.pocket.sound("hang", -10.0);
            return None;
        }
        let was = self.pocket.phone.page();
        let facts = std::mem::take(&mut self.pocket.facts);
        let wish = self.pocket.phone.press(press, &facts);
        self.pocket.facts = facts;
        if !matches!(wish, Some(Wish::Deal(_))) {
            // What the workshop said was about something else.
            self.pocket.facts.answer.clear();
            self.pocket.facts.refused = false;
        }
        if self.pocket.phone.page() == Page::Mark && was == Page::RydeGo {
            // It begins where he stands.
            (self.pocket.mark, self.pocket.looked) = (Mark::at(self.focus().0.xz()), None);
        }
        match wish? {
            Wish::Call(who) => self.pocket.call(who),
            Wish::Order { bike, goal } => self.book(bike, goal),
            Wish::Mark => self.pocket.go_to_mark(),
            Wish::Cancel => self.unbook(),
            Wish::Work(works) => self.pocket.shift.works(works),
            Wish::Take(takes) => {
                self.pocket.shift.takes(takes);
                if takes {
                    // Now he needs his hands, and the map shows the way. On this page the same key
                    // would give it up again.
                    self.pocket.phone.put_away();
                }
            }
            Wish::Flip => self.flip_camera(),
            Wish::Photo => {
                self.pocket.sound("click", -8.0);
                return Some(Wish::Photo);
            }
            it @ Wish::Wallpaper(_) => return Some(it),
            Wish::Deal(deal) => {
                let answer = self.deal(deal);
                self.pocket.sound(if answer.is_ok() { "ping" } else { "hang" }, -10.0);
                match (deal, &answer) {
                    // The new one is the last of his own, and what he has sold is gone: the list
                    // shows that.
                    (crate::phone::Deal::Buy(_), Ok(_)) => self.pocket.phone.back_to(self.pocket.fleet.len().saturating_sub(1)),
                    (crate::phone::Deal::Sell(which), Ok(_)) => self.pocket.phone.back_to(which.min(self.pocket.fleet.len().saturating_sub(1))),
                    _ => {}
                }
                self.pocket.facts.refused = answer.is_err();
                self.pocket.facts.answer = answer.unwrap_or_else(|no| no);
            }
        }
        None
    }

    /// He orders a bike, or else a car, to one of the places on the screen.
    fn book(&mut self, bike: bool, goal: usize) {
        let Some((address, metres)) = self.pocket.goals.get(goal).cloned().zip(self.pocket.facts.goals.get(goal).map(|it| it.metres)) else { return };
        let rusos = price(bike, metres);
        if !self.pocket.purse.has(rusos) {
            // The phone shows that by itself, but not whoever stands where RydeGo picks up.
            let has = written(self.pocket.purse.rusos());
            self.pocket.note(App::RydeGo, format!("That costs {}, and you have {has}.", written(rusos)));
            return;
        }
        if self.story.as_mut().is_some_and(|it| it.takes_ride(bike)) {
            self.pocket.purse.pay(if bike { "RydeGo by bike" } else { "RydeGo by car" }, rusos);
            self.pocket.phone.put_away();
            return;
        }
        let names: &[&str] = if bike { &BIKERS } else { &DRIVERS };
        let name = *self.pocket.luck.pick(names);
        let cast = name.trim_start_matches("Bu ").to_lowercase();
        let place = self.focus().0;
        let to = address.place.extend(self.around.land.ground(address.place)).xzy();
        let kind = if bike { Ride::Bike } else { Ride::Car };
        if self.order(kind, &cast, place, to) {
            self.pocket.sound("ping", -8.0);
            // Where he has put his mark himself is where they get to.
            let sorry = self.pocket.marked && goal + 1 == self.pocket.goals.len();
            self.pocket.booked = Some(Booked { name: name.into(), bike, goal: address, rusos, paid: false, greeted: false, sorry });
        } else {
            self.pocket.note(App::RydeGo, "Nobody finds a way to you. Try it at a road.".into());
        }
    }

    /// He does not need them any more, or wants to get off right here.
    fn unbook(&mut self) {
        let rides = self.ride().is_some_and(|it| it.stage == Stage::Rides);
        let Some(booked) = self.pocket.booked.as_mut() else { return };
        if rides {
            // He has paid already.
            (booked.goal.name, booked.sorry) = ("the next kerb".into(), true);
            self.stop_ride();
        } else {
            self.pocket.booked = None;
            self.send_away();
        }
    }

    pub(crate) fn tend_pocket(&mut self, controls: &Controls, seconds: f32) {
        let mut pocket = std::mem::take(&mut self.pocket);
        pocket.go_on(self, controls, seconds);
        self.pocket = pocket;
    }

    /// He has earned something, whatever for.
    pub fn earns(&mut self, what: &str, rusos: i64) {
        self.pocket.purse.earn(what, rusos);
    }

    /// What the map shows beside what is always there: where the story sends him, his work, and
    /// whoever comes for him.
    pub fn pins(&self) -> Vec<Pin> {
        let told = self.story.iter().flat_map(|it| it.screen.pins.iter().cloned());
        let own = self.pocket.pin().filter(|_| !self.story.as_ref().is_some_and(|it| it.leads()));
        // One goal is enough: his work is on top of what the story wants.
        let pins = own.iter().cloned().chain(told.filter(|it| own.is_none() || it.what != What::Goal));
        let lead=self.streets.as_ref().and_then(|s| s.lead_pin()).map(|(place,name)|Pin{place,what:What::Goal,name:name.into()});
        pins.chain(self.driver_pin()).chain(self.dealer_pin()).chain(lead).collect()
    }

    /// Where his driver is, until he has got on.
    fn driver_pin(&self) -> Option<Pin> {
        let booked = self.pocket.booked.as_ref().filter(|it| !it.paid)?;
        Some(Pin { place: self.ride()?.place.xz(), what: What::RydeGo, name: booked.name.clone() })
    }

    /// Puts him a few steps away from whoever waits for him at the next stop of his work, or what he
    /// drives on the road there: for looking at that without going there. Returns whether he has any.
    ///
    /// With `before` he is so many metres before that, on the road.
    pub fn jump_to_work(&mut self, before: f32) -> bool {
        let roads = &self.around.land.roads;
        let goal = self.story.as_ref().and_then(|it| it.screen.pins.iter().find(|it| it.what == What::Goal)).map(|it| it.place);
        let stop = self.pocket.shift.next_stop().or_else(|| Some((goal?, roads.closest(goal?, 60.0)?)));
        let Some((place, road)) = stop else { return false };
        let out = (road - place).normalize_or(Vec2::Y);
        // The house is to the left of whoever drives there.
        let ahead = vec2(out.y, -out.x);
        let road = roads.closest(road - before * ahead, 25.0).unwrap_or(road);
        if let Some(index) = self.driving {
            let ground = self.around.land.ground(road);
            self.park_at(self.cars[index].key, Vec3::new(road.x, ground, road.y), heading_of(Vec3::new(ahead.x, 0.0, ahead.y)));
        } else if before > 0.0 {
            self.put_down(road, heading_of(Vec3::new(ahead.x, 0.0, ahead.y)));
        } else {
            self.put_down(place + 5.0 * out, heading_of(Vec3::new(-out.x, 0.0, -out.y)));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_gives_up_when_nobody_picks_up() {
        let mut pocket = Pocket::new();
        pocket.phone.toggle();
        pocket.call(1);
        assert!(!pocket.phone.is_out(), "he does not need the whole phone for that");
        assert!(pocket.notices().iter().any(|it| it.about == About::Call && it.asks && it.from == "Bobby"));
        (0..100).for_each(|_| pocket.call_on(0.1, || None));
        assert_eq!(pocket.notices().iter().map(|it| (it.text.as_str(), it.asks)).collect::<Vec<_>>(), [("No answer", false)]);
        assert!(!pocket.hang_up(), "it is over already");
        pocket.call(2);
        (0..50).for_each(|_| pocket.call_on(0.1, || Some(4.0)));
        assert_eq!(pocket.notices().iter().map(|it| (it.text.as_str(), it.asks)).collect::<Vec<_>>(), [("On the phone", false)]);
        pocket.rode_with(true);
        pocket.call(3);
        (0..50).for_each(|_| pocket.call_on(0.1, || None));
        assert!(pocket.notices().iter().all(|it| it.about == About::Text && it.from == "Udin"), "he writes instead");
        assert_eq!(pocket.facts.contacts[3].letters.len(), 1, "and that can be read again");
    }

    #[test]
    fn only_the_newest_messages_are_on_the_screen() {
        let mut pocket = Pocket::new();
        pocket.call(1);
        for text in ["one", "two", "three", "three"] {
            pocket.write("Mama", None, text);
        }
        let shown = pocket.notices();
        assert_eq!(shown.iter().map(|it| it.text.as_str()).collect::<Vec<_>>(), ["Calling…", "three", "three"]);
        assert_eq!(pocket.facts.contacts[0].letters, ["one", "two", "three"]);
        assert!(shown[1].is(&shown[2]) && !shown[0].is(&shown[1]));
        for _ in 0..30 {
            pocket.write("Mama", None, "again");
            pocket.write("Mama", None, "and again");
        }
        assert_eq!(pocket.facts.contacts[0].letters.len(), LETTERS);
    }

    #[test]
    fn his_mark_goes_faster_the_longer_he_moves_it() {
        let mut mark = Mark::at(Vec2::ZERO);
        mark.steer(Vec2::X, 900.0, 0.05);
        assert!(mark.place.x > 5.0 && mark.place.x < 30.0, "a tap moves it by a house or two, not {}", mark.place.x);
        (0..60).for_each(|_| mark.steer(Vec2::X, 900.0, 0.05));
        let far = mark.place.x;
        assert!(far > 1_500.0 && mark.place.y == 0.0 && mark.still == 0.0, "after three seconds it is somewhere else, not at {far}");
        (0..10).for_each(|_| mark.steer(Vec2::ZERO, 900.0, 0.05));
        assert!(mark.place.x == far && mark.still > 0.0);
        mark.steer(Vec2::X, 900.0, 0.05);
        assert!(mark.place.x - far < 30.0, "and it begins slowly again");
    }

    #[test]
    fn what_he_has_is_still_there_the_next_day() {
        let mut pocket = Pocket::new();
        pocket.purse.pay("Nasi campur", 25_000);
        pocket.phone.wallpaper = 3;
        let mut later = Pocket::default();
        later.restore(pocket.kept());
        assert_eq!(later.kept(), pocket.kept());
        assert_eq!(later.purse.rusos(), BEGINS_WITH - 25_000);
    }
}
