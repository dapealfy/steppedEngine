//! What is on Rafael's phone, and how one gets around in it. The up arrow takes it out, and as
//! long as he holds it, the arrows go from one thing to the next, so that he can walk on and drive
//! on with all other keys. Nothing here is drawn: the app draws the page that is open, and `press`
//! tells Play what the player wants.

use glam::Vec2;

/// Seconds that it takes to get it out of the pocket, and to put it away.
const TAKES: f32 = 0.42;
/// Seconds that one holds the down arrow until it goes back there.
const PULLS: f32 = 0.45;
/// Things in a row on the home screen, in the album, and among the wallpapers.
pub const COLUMNS: usize = 3;
pub const PHOTOS: usize = 3;
pub const WALLS: usize = 3;
/// How many wallpapers there are.
pub const WALLPAPERS: usize = 9;
/// How far one can zoom.
pub const ZOOMS: [f32; 4] = [0.5, 1.0, 2.0, 5.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Contacts,
    /// All that anybody has written to him.
    Messages,
    /// Takes him somewhere.
    RydeGo,
    /// Gives him work.
    Driver,
    Camera,
    Pamer,
    Settings,
    /// A workshop that sells used cars and looks after his own.
    Bengkel,
    Clubs,
}

impl App {
    /// All that are on the home screen, row after row. The one for drivers only comes with the
    /// work, and Clubs with the first one that he owns.
    pub fn all(facts: &Facts) -> Vec<Self> {
        let first = [Self::Contacts, Self::Messages, Self::RydeGo];
        let later = [Self::Camera, Self::Pamer, Self::Bengkel, Self::Settings];
        let driver = facts.hired.then_some(Self::Driver);
        first.into_iter().chain(driver).chain(later).chain(facts.clubs.then_some(Self::Clubs)).collect()
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Contacts => "Contacts",
            Self::Messages => "Messages",
            Self::RydeGo => "RydeGo",
            Self::Driver => "RydeGo Driver",
            Self::Camera => "Camera",
            Self::Pamer => "Pamer",
            Self::Settings => "Settings",
            Self::Bengkel => "Bengkel",
            Self::Clubs => "Club Manager",
        }
    }

    fn page(self) -> Page {
        match self {
            Self::Pamer => Page::Pamer,
            Self::Clubs => Page::Clubs,
            Self::Contacts => Page::Contacts,
            Self::Messages => Page::Messages,
            Self::Camera => Page::Camera,
            Self::RydeGo => Page::RydeGo,
            Self::Driver => Page::Driver,
            Self::Settings => Page::Settings,
            Self::Bengkel => Page::Bengkel,
        }
    }
}

/// What the player presses while it is out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Left,
    Right,
    Up,
    Down,
    Choose,
    /// One page back, and from the home screen into the pocket.
    Back,
    /// Into the pocket from any page.
    Away,
}

/// What it shows. Numbers are places in the lists of [`Facts`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Home,
    Camera,
    Album,
    Photo(usize),
    Contacts,
    Contact(usize),
    /// What they have written to him.
    Letters(usize),
    /// Everybody who has written to him, whoever wrote last first.
    Messages,
    /// What one of them has written: their place in the mail.
    Chat(usize),
    /// The first tab of Pamer: what others have posted, one below the other, the newest first.
    Pamer,
    /// Its second tab: the same as small pictures, whatever people talk about most first.
    Feed,
    /// One of them with all that others have written below it.
    Post(usize),
    /// Where RydeGo can take him, or who comes for him.
    RydeGo,
    /// A map that he moves below a mark, to go anywhere.
    Mark,
    /// A bike or a car to that place.
    With(usize),
    /// Driving for RydeGo, which is an app of its own.
    Driver,
    Settings,
    Wallpapers,
    Clubs,
    /// His own cars and his bike, and below them what is for sale.
    Bengkel,
    /// One of his own, and what the workshop can do with it.
    Vehicle(usize),
    /// One that is for sale.
    Offer(usize),
}

impl Page {
    pub fn is_pamer(self) -> bool {
        matches!(self, Self::Pamer | Self::Feed | Self::Post(_))
    }
}

/// Somebody whose number he has, who they are to him, and what they have written, the newest last.
#[derive(Clone, Debug, PartialEq)]
pub struct Contact {
    pub name: String,
    pub about: String,
    pub letters: Vec<String>,
}

/// One of his own cars, or his bike, as the workshop sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct Owned {
    pub name: String,
    pub bike: bool,
    pub paint: [u8; 3],
    /// How full its tank is, from 0 to 1, and how far away it stands, in metres.
    pub fuel: f32,
    pub metres: f32,
    /// What it costs to have it brought to him, mended where it stands, and filled up, if there
    /// is something to mend or to fill, and what he gets for it, unless it is not his to sell.
    pub tow: i64,
    pub mends: Option<i64>,
    pub fills: Option<i64>,
    pub sells: Option<i64>,
}

/// A used one that is for sale.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub name: String,
    pub bike: bool,
    pub rusos: i64,
    pub paint: [u8; 3],
}

/// What he wants from the workshop, with one of his own or with one that is for sale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deal {
    Tow(usize),
    Mend(usize),
    Fill(usize),
    Sell(usize),
    Buy(usize),
}

/// What he can do with one of his own, in the order of the buttons. The last of them is to sell
/// it, which is not there for one that somebody has given him.
pub const DEALS: usize = 4;

/// Somewhere that RydeGo can take him, and how many metres that is by road.
#[derive(Clone, Debug, PartialEq)]
pub struct Goal {
    pub name: String,
    pub metres: f32,
}

/// The road that is closest to his mark, and how many metres that is from where he stands, by road,
/// and from the mark.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spot {
    pub road: String,
    pub metres: f32,
    pub walks: f32,
}

impl Spot {
    /// Nobody orders a ride to where he stands.
    pub fn is_here(&self) -> bool {
        self.metres < 40.0
    }
}

/// How things stand with whoever takes him, or with his own work for RydeGo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Work {
    /// He does not work now.
    #[default]
    Off,
    /// He waits for somebody who needs him.
    Waits,
    /// He still does, but there is nobody anywhere near him.
    Quiet,
    /// Somebody does, and he can take it or leave it.
    Offered,
    /// He is on his way.
    Busy,
}

/// Whoever comes for him with RydeGo, or takes him along.
#[derive(Clone, Debug, PartialEq)]
pub struct Driver {
    pub name: String,
    pub bike: bool,
    /// He sits on it already.
    pub aboard: bool,
    /// Metres until they are there: at first where he waits, and then where he wants to go.
    pub metres: f32,
    pub goal: String,
    pub rusos: i64,
}

/// What RydeGo has for him to do.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// Such as "Nasi goreng for Ibu Wati".
    pub what: String,
    pub from: String,
    pub to: String,
    /// How far it is to the first of them as it is offered, and from there to the other.
    pub away: f32,
    pub metres: f32,
    pub rusos: i64,
    /// What he has to do next, once he has taken it.
    pub next: String,
    /// Where both of them are, and to which one he goes now.
    pub stops: [Vec2; 2],
    pub leg: usize,
}

/// What somebody has written to him, whether he has their number or not, the newest last.
#[derive(Clone, Debug, PartialEq)]
pub struct Mail {
    pub from: String,
    /// Who they are to him, or the app through which they write.
    pub about: String,
    pub letters: Vec<String>,
    /// The later they wrote last, the higher.
    pub last: u32,
}

/// All that it has to know of the world to show its pages.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub contacts: Vec<Contact>,
    pub mail: Vec<Mail>,
    pub goals: Vec<Goal>,
    pub photos: usize,
    /// How many have written something below each post of Pamer, the newest post first, and in which
    /// order its second tab shows them.
    pub comments: Vec<usize>,
    pub feed: Vec<usize>,
    pub rusos: i64,
    /// He owns a club.
    pub clubs: bool,
    /// RydeGo has taken him on as a driver: its app for drivers is on his phone.
    pub hired: bool,
    pub driver: Option<Driver>,
    pub work: Work,
    pub job: Option<Job>,
    /// What he has earned with it since he put on the jacket, and with how many jobs.
    pub earned: (i64, usize),
    /// Where RydeGo would let him get off if he put his mark there, if that is anywhere.
    pub mark: Option<Spot>,
    /// His own cars and his bike, what is for sale, and how many cars and bikes he has.
    pub vehicles: Vec<Owned>,
    pub offers: Vec<Offer>,
    pub garage: [usize; 2],
    /// What the workshop said last, and whether that was a no.
    pub answer: String,
    pub refused: bool,
}

impl Facts {
    /// Those who have written, whoever wrote last first: their places in the mail.
    pub fn mailbox(&self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.mail.len()).collect();
        all.sort_by_key(|&it| std::cmp::Reverse(self.mail[it].last));
        all
    }
}

/// What Play or the app has to do after the player has pressed something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    /// The shutter.
    Photo,
    /// The camera looks at him instead of away from him, or the other way round.
    Flip,
    Call(usize),
    /// A bike, or else a car, to one of the goals.
    Order { bike: bool, goal: usize },
    /// He wants to go where his mark is.
    Mark,
    /// Whoever comes for him need not come any more.
    Cancel,
    /// He begins to work, or has had enough.
    Work(bool),
    /// He takes what is offered, or leaves it.
    Take(bool),
    Wallpaper(usize),
    Deal(Deal),
}

/// A way by road, as people say it.
pub fn far(metres: f32) -> String {
    match metres {
        it if it < 950.0 => format!("{:.0} m", (it / 50.0).round().max(1.0) * 50.0),
        it => format!("{:.1} km", it / 1000.0),
    }
}

/// What a bike, or else a car, costs for a way of so many metres, in rusos. The first way, from the
/// airport to Merak, has always been 18.000 and 54.000.
pub fn price(bike: bool, metres: f32) -> i64 {
    let bikes = 6_000.0 + 5.4 * metres.max(0.0);
    let price = if bike { bikes } else { 3.0 * bikes };
    crate::purse::coins(price)
}

#[derive(Clone, Debug)]
pub struct Phone {
    out: bool,
    /// How far it is out, from 0 to 1.
    up: f32,
    page: Page,
    /// Which of the things on this page is chosen.
    pub cursor: usize,
    /// The pages before this one, and what was chosen there.
    trail: Vec<(Page, usize)>,
    /// Seconds since this page came, whether it lies deeper than the one before it, and which
    /// one that was.
    pub since: f32,
    pub deeper: bool,
    pub before: Page,
    /// What was chosen on that one.
    pub left: usize,
    pub wallpaper: usize,
    /// It makes no sound when somebody writes.
    pub silent: bool,
    /// Which of the zooms the camera has, and whether it looks at him.
    pub zoom: usize,
    pub selfie: bool,
    /// What was chosen on the other tab of Pamer.
    beside: usize,
    /// How his work stood a moment ago.
    work: Work,
    /// Seconds that the down arrow has been held by now.
    pulled: f32,
}

impl Default for Phone {
    fn default() -> Self {
        Self {
            out: false,
            up: 0.0,
            page: Page::Home,
            cursor: 2,
            trail: Vec::new(),
            since: 9.0,
            deeper: true,
            before: Page::Home,
            left: 0,
            wallpaper: 0,
            silent: false,
            zoom: 1,
            selfie: false,
            beside: 0,
            work: Work::Off,
            pulled: 0.0,
        }
    }
}

impl Phone {
    /// He holds it in his hand, or is about to.
    pub fn is_out(&self) -> bool {
        self.out
    }

    /// How far it is out of his pocket, from 0 to 1, without a jolt at either end.
    pub fn up(&self) -> f32 {
        self.up * self.up * (3.0 - 2.0 * self.up)
    }

    pub fn page(&self) -> Page {
        self.page
    }

    /// The camera is on, so the player looks through it.
    pub fn films(&self) -> bool {
        self.out && self.page == Page::Camera
    }

    /// Takes it out, or puts it away. It always begins on its home screen.
    pub fn toggle(&mut self) {
        if self.out {
            self.out = false;
            return;
        }
        let own = (self.wallpaper, self.silent, self.zoom);
        *self = Self { out: true, up: self.up, wallpaper: own.0, silent: own.1, zoom: own.2, ..Self::default() };
    }

    pub fn put_away(&mut self) {
        self.out = false;
    }

    /// The down arrow does two things: whoever taps it goes down, and whoever holds it puts the
    /// phone away. Returns which of them has just happened.
    pub fn pull(&mut self, held: bool, seconds: f32) -> Option<Press> {
        if !self.out || self.page == Page::Mark {
            // There it moves the map.
            self.pulled = 0.0;
            return None;
        }
        if held {
            self.pulled += seconds;
            return (self.pulled >= PULLS).then_some(Press::Away);
        }
        (std::mem::take(&mut self.pulled) > 0.0).then_some(Press::Down)
    }

    /// How far it is on its way back into the pocket while one holds that arrow, from 0 to 1.
    pub fn pulled(&self) -> f32 {
        (self.pulled / PULLS).min(1.0)
    }

    /// Takes it out with a page that somebody else has opened. Back leads to the home screen.
    pub fn open(&mut self, page: Page) {
        if !self.out {
            self.toggle();
        }
        if self.page != page {
            self.go_to(page, 0);
        }
    }

    /// The same, with something on it already chosen.
    pub fn open_at(&mut self, page: Page, cursor: usize) {
        self.open(page);
        self.cursor = cursor;
    }

    /// One page back, with something else chosen there than before: what was there is gone, or
    /// something new has come.
    pub(crate) fn back_to(&mut self, cursor: usize) {
        self.go_back();
        self.cursor = cursor;
    }

    pub fn go_on(&mut self, facts: &Facts, seconds: f32) {
        self.since += seconds;
        let goal = if self.out { 1.0 } else { 0.0 };
        self.up += (goal - self.up).clamp(-seconds / TAKES, seconds / TAKES);
        // Somebody needs him while he waits for just that: one key takes it.
        if self.page == Page::Driver && facts.work != self.work {
            self.cursor = usize::from(facts.work == Work::Offered);
        }
        self.work = facts.work;
        // Lists get shorter while one looks at them.
        self.cursor = self.cursor.min(self.things(facts).saturating_sub(1));
    }

    fn go_to(&mut self, page: Page, cursor: usize) {
        self.trail.push((self.page, self.cursor));
        (self.before, self.left, self.page, self.cursor) = (self.page, self.cursor, page, cursor);
        (self.since, self.deeper) = (0.0, true);
    }

    /// To a tab beside this one. Whoever goes back from there leaves the app, as from this one.
    fn turn_to(&mut self, page: Page) {
        // Both of them know where he was.
        let cursor = std::mem::replace(&mut self.beside, self.cursor);
        (self.before, self.left, self.page, self.cursor) = (self.page, self.cursor, page, cursor);
        (self.since, self.deeper) = (0.0, page == Page::Feed);
    }

    fn go_back(&mut self) {
        let Some((page, cursor)) = self.trail.pop() else { return self.put_away() };
        (self.before, self.left, self.page, self.cursor) = (self.page, self.cursor, page, cursor);
        (self.since, self.deeper) = (0.0, false);
    }

    /// How many things one can choose on this page.
    pub fn things(&self, facts: &Facts) -> usize {
        match self.page {
            Page::Home => App::all(facts).len(),
            Page::Contacts => facts.contacts.len(),
            Page::Messages => facts.mail.len(),
            Page::Album => facts.photos,
            Page::Pamer => facts.comments.len(),
            Page::Feed => facts.feed.len(),
            // The picture, and whatever has been written below it.
            Page::Post(post) => 1 + facts.comments.get(post).copied().unwrap_or(0),
            Page::Wallpapers => WALLPAPERS,
            // While somebody comes one can put it away or call them off. The first of the others is
            // his own mark.
            Page::RydeGo => if facts.driver.is_some() { 2 } else { 1 + facts.goals.len() },
            Page::With(_) | Page::Contact(_) => 2,
            Page::Driver => if matches!(facts.work, Work::Offered | Work::Busy) { 2 } else { 1 },
            Page::Settings => 2,
            Page::Bengkel => facts.vehicles.len() + facts.offers.len(),
            Page::Vehicle(which) => DEALS - usize::from(facts.vehicles.get(which).is_some_and(|it| it.sells.is_none())),
            Page::Offer(_) => 1,
            Page::Camera | Page::Photo(_) | Page::Clubs | Page::Mark | Page::Letters(_) | Page::Chat(_) => 0,
        }
    }

    /// The app at that place of the home screen.
    pub fn app(facts: &Facts, place: usize) -> Option<App> {
        App::all(facts).get(place).copied()
    }

    /// The player presses something while it is out. Returns what somebody has to do then.
    pub fn press(&mut self, press: Press, facts: &Facts) -> Option<Wish> {
        if !self.out {
            return None;
        }
        match press {
            Press::Away => {
                self.put_away();
                None
            }
            Press::Back => {
                self.go_back();
                None
            }
            Press::Choose => self.choose(facts),
            _ if self.page == Page::Camera => self.turn_camera(press, facts),
            // Where nothing lies beside it, these two lead from page to page.
            Press::Left if self.page == Page::Feed && self.cursor.is_multiple_of(PHOTOS) => {
                self.turn_to(Page::Pamer);
                None
            }
            Press::Right if self.page == Page::Pamer => {
                self.turn_to(Page::Feed);
                None
            }
            Press::Left if self.is_leftmost(facts) => {
                self.go_back();
                None
            }
            Press::Right if self.leads_on(facts) => self.choose(facts),
            _ => {
                self.go(press, facts);
                None
            }
        }
    }

    /// Nothing on this page is to the left of what is chosen. On the home screen that means nothing.
    fn is_leftmost(&self, facts: &Facts) -> bool {
        match self.page {
            Page::Home => false,
            Page::Album | Page::Wallpapers | Page::Contact(_) => self.cursor == 0,
            // There it leads to the first tab.
            Page::Feed => false,
            Page::RydeGo => facts.driver.is_none() || self.cursor == 0,
            Page::Driver => !matches!(facts.work, Work::Offered | Work::Busy) || self.cursor == 0 && facts.work == Work::Busy,
            // That moves the map.
            Page::Mark => false,
            _ => true,
        }
    }

    /// What is chosen only opens the next page, and nobody is called or paid for that.
    fn leads_on(&self, facts: &Facts) -> bool {
        match self.page {
            Page::Contacts | Page::Messages | Page::Bengkel => true,
            Page::Settings => self.cursor == 0,
            Page::RydeGo => facts.driver.is_none(),
            _ => false,
        }
    }

    /// Up and down zoom, with the left arrow it turns to him and back, and the right one shows what
    /// he has taken.
    fn turn_camera(&mut self, press: Press, facts: &Facts) -> Option<Wish> {
        match press {
            Press::Up => self.zoom = (self.zoom + 1).min(ZOOMS.len() - 1),
            Press::Down => self.zoom = self.zoom.saturating_sub(1),
            Press::Right if facts.photos > 0 => self.go_to(Page::Album, 0),
            Press::Right => {}
            _ => {
                self.selfie = !self.selfie;
                return Some(Wish::Flip);
            }
        }
        None
    }

    fn go(&mut self, press: Press, facts: &Facts) {
        let all = self.things(facts);
        if all == 0 {
            return;
        }
        let at = self.cursor;
        // Two buttons beside each other.
        let beside = match self.page {
            Page::Driver | Page::Contact(_) => true,
            Page::RydeGo => facts.driver.is_some(),
            _ => false,
        };
        self.cursor = match self.page {
            Page::Home | Page::Album | Page::Feed | Page::Wallpapers => {
                let columns = match self.page {
                    Page::Home => COLUMNS,
                    Page::Album | Page::Feed => PHOTOS,
                    _ => WALLS,
                };
                match press {
                    Press::Left => at.saturating_sub(1),
                    Press::Right => (at + 1).min(all - 1),
                    Press::Up => at.checked_sub(columns).unwrap_or(at),
                    Press::Down if at + columns < all => at + columns,
                    // Into the last row, though it is not full.
                    Press::Down if at / columns < (all - 1) / columns => all - 1,
                    _ => at,
                }
            }
            _ if beside => match press {
                Press::Left | Press::Up => 0,
                _ => all - 1,
            },
            _ => match press {
                Press::Up => at.saturating_sub(1),
                Press::Down => (at + 1).min(all - 1),
                _ => at,
            },
        };
    }

    fn choose(&mut self, facts: &Facts) -> Option<Wish> {
        let at = self.cursor;
        match self.page {
            Page::Home => {
                let app = Self::app(facts, at)?;
                (self.selfie, self.beside) = (false, 0);
                // Whoever has been offered something wants to take it.
                self.go_to(app.page(), usize::from(app == App::Driver && facts.work == Work::Offered));
                None
            }
            Page::Pamer => {
                if at < facts.comments.len() {
                    self.go_to(Page::Post(at), 0);
                }
                None
            }
            Page::Feed => {
                self.go_to(Page::Post(*facts.feed.get(at)?), 0);
                None
            }
            Page::Camera => Some(Wish::Photo),
            Page::Album => {
                if facts.photos > 0 {
                    self.go_to(Page::Photo(at), 0);
                }
                None
            }
            Page::Contacts => {
                if at < facts.contacts.len() {
                    self.go_to(Page::Contact(at), 0);
                }
                None
            }
            Page::Bengkel => {
                match at.checked_sub(facts.vehicles.len()) {
                    None => self.go_to(Page::Vehicle(at), 0),
                    Some(offer) if offer < facts.offers.len() => self.go_to(Page::Offer(offer), 0),
                    _ => {}
                }
                None
            }
            // Whoever does it says where the phone goes then: the workshop may say no.
            Page::Vehicle(which) => Some(Wish::Deal([Deal::Tow(which), Deal::Mend(which), Deal::Fill(which), Deal::Sell(which)][at.min(DEALS - 1)])),
            Page::Offer(which) => Some(Wish::Deal(Deal::Buy(which))),
            Page::Contact(who) if at == 0 => Some(Wish::Call(who)),
            Page::Contact(who) => {
                self.go_to(Page::Letters(who), 0);
                None
            }
            Page::RydeGo if facts.driver.is_some() => {
                if at > 0 {
                    return Some(Wish::Cancel);
                }
                self.put_away();
                None
            }
            Page::RydeGo => {
                match at.checked_sub(1) {
                    None => self.go_to(Page::Mark, 0),
                    Some(goal) if goal < facts.goals.len() => self.go_to(Page::With(goal), 0),
                    _ => {}
                }
                None
            }
            Page::Mark => facts.mark.as_ref().filter(|it| !it.is_here()).map(|_| Wish::Mark),
            Page::With(goal) => {
                let bike = at == 0;
                let costs = price(bike, facts.goals.get(goal)?.metres);
                if facts.driver.is_some() || facts.rusos < costs {
                    return None;
                }
                // Back to where one sees who comes. Nobody calls them off by pressing the key twice.
                self.trail.truncate(1);
                (self.before, self.page, self.cursor) = (self.page, Page::RydeGo, 0);
                (self.since, self.deeper) = (0.0, true);
                Some(Wish::Order { bike, goal })
            }
            Page::Driver => match facts.work {
                Work::Off => Some(Wish::Work(true)),
                Work::Offered => Some(Wish::Take(at == 1)),
                Work::Busy if at == 0 => {
                    self.put_away();
                    None
                }
                Work::Waits | Work::Quiet | Work::Busy => Some(Wish::Work(false)),
            },
            Page::Settings => {
                if at == 0 {
                    self.go_to(Page::Wallpapers, self.wallpaper);
                } else {
                    self.silent = !self.silent;
                }
                None
            }
            Page::Wallpapers => {
                self.wallpaper = at;
                Some(Wish::Wallpaper(at))
            }
            Page::Messages => {
                if let Some(&who) = facts.mailbox().get(at) {
                    self.go_to(Page::Chat(who), 0);
                }
                None
            }
            Page::Photo(_) | Page::Clubs | Page::Letters(_) | Page::Chat(_) | Page::Post(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        let goal = |name: &str, metres: f32| Goal { name: name.into(), metres };
        let contact = |name: &str| Contact { name: name.into(), about: String::new(), letters: Vec::new() };
        Facts {
            contacts: vec![contact("Mama"), contact("Gede")],
            goals: vec![goal("Macanraja harbour", 900.0), goal("Merak", 5_400.0)],
            photos: 5,
            comments: vec![2, 0, 3, 1, 4],
            feed: vec![4, 2, 0, 3, 1],
            rusos: 60_000,
            hired: true,
            ..Facts::default()
        }
    }

    fn at_home() -> Phone {
        let mut phone = Phone::default();
        phone.toggle();
        phone
    }

    /// Goes to it on the home screen with the arrows, and opens it.
    fn open(phone: &mut Phone, app: App, facts: &Facts) {
        let place = App::all(facts).iter().position(|it| *it == app).unwrap();
        (0..COLUMNS).for_each(|_| assert_eq!(phone.press(Press::Up, facts), None));
        (0..COLUMNS).for_each(|_| assert_eq!(phone.press(Press::Left, facts), None));
        (0..place / COLUMNS).for_each(|_| assert_eq!(phone.press(Press::Down, facts), None));
        (0..place % COLUMNS).for_each(|_| assert_eq!(phone.press(Press::Right, facts), None));
        assert_eq!((phone.page(), Phone::app(facts, phone.cursor)), (Page::Home, Some(app)));
        phone.press(Press::Choose, facts);
    }

    fn udin() -> Driver {
        Driver { name: "Udin".into(), bike: true, aboard: false, metres: 80.0, goal: "Merak".into(), rusos: 35_000 }
    }

    #[test]
    fn it_comes_out_and_goes_away_with_the_same_key() {
        let (mut phone, facts) = (Phone::default(), facts());
        assert_eq!(phone.press(Press::Choose, &facts), None, "it is in his pocket");
        assert_eq!(phone.page(), Page::Home);
        phone.toggle();
        phone.go_on(&facts, 0.2);
        assert!(phone.is_out() && phone.up() > 0.2 && phone.up() < 0.8);
        phone.go_on(&facts, 0.4);
        assert_eq!(phone.up(), 1.0);
        open(&mut phone, App::Camera, &facts);
        assert!(phone.films());
        phone.toggle();
        assert!(!phone.films());
        phone.go_on(&facts, 1.0);
        assert_eq!(phone.up(), 0.0);
        // It has forgotten which page was open.
        phone.toggle();
        assert_eq!(phone.page(), Page::Home);
    }

    #[test]
    fn a_tap_goes_down_and_whoever_holds_the_key_puts_it_away() {
        let (mut phone, facts) = (Phone::default(), facts());
        assert_eq!((phone.pull(true, 1.0), phone.pull(false, 0.1)), (None, None), "it is in his pocket");
        phone.toggle();
        assert_eq!(phone.pull(false, 1.0), None, "nobody has touched the key");
        // However short that was.
        assert_eq!((phone.pull(true, 0.01), phone.pull(false, 0.01)), (None, Some(Press::Down)));
        assert_eq!(phone.pull(false, 0.01), None, "once is enough");
        // From a page deep inside, and its camera does not even zoom on the way.
        open(&mut phone, App::Camera, &facts);
        let zoom = phone.zoom;
        let held = (1..100).find(|_| phone.pull(true, 0.05).is_some_and(|it| phone.press(it, &facts).is_none())).unwrap();
        assert!((8..=10).contains(&held), "after about half a second, not {held} times 0.05 s");
        assert!(!phone.is_out() && phone.zoom == zoom);
        // It is still held, but the phone has gone.
        assert_eq!((phone.pull(true, 0.5), phone.pull(false, 0.1)), (None, None));
        phone.toggle();
        assert_eq!(phone.pulled(), 0.0);
        // Where that key moves a map it does nothing else.
        phone.open(Page::Mark);
        assert_eq!((phone.pull(true, 2.0), phone.pull(false, 0.1)), (None, None));
        assert!(phone.is_out());
    }

    #[test]
    fn left_and_right_lead_through_the_pages() {
        let (mut phone, facts) = (at_home(), facts());
        (0..5).for_each(|_| assert_eq!(phone.press(Press::Left, &facts), None));
        assert_eq!((phone.is_out(), phone.page(), phone.cursor), (true, Page::Home, 0), "home is where it ends");
        open(&mut phone, App::Contacts, &facts);
        phone.press(Press::Down, &facts);
        phone.press(Press::Right, &facts);
        assert_eq!(phone.page(), Page::Contact(1));
        // Beside the button that calls them is what they have written.
        assert_eq!(phone.press(Press::Right, &facts), None, "nobody is called by that");
        assert_eq!((phone.page(), phone.cursor), (Page::Contact(1), 1));
        assert_eq!(phone.press(Press::Choose, &facts), None);
        assert_eq!(phone.page(), Page::Letters(1));
        phone.press(Press::Left, &facts);
        phone.press(Press::Left, &facts);
        assert_eq!(phone.press(Press::Choose, &facts), Some(Wish::Call(1)));
        phone.press(Press::Left, &facts);
        assert_eq!((phone.page(), phone.cursor), (Page::Contacts, 1));
        phone.press(Press::Left, &facts);
        assert_eq!(phone.page(), Page::Home);
        // Nor is anybody ordered, or called off.
        open(&mut phone, App::RydeGo, &facts);
        phone.press(Press::Down, &facts);
        phone.press(Press::Right, &facts);
        assert_eq!((phone.page(), phone.press(Press::Right, &facts)), (Page::With(0), None));
        let called = Facts { driver: Some(udin()), ..facts.clone() };
        phone.press(Press::Left, &called);
        assert_eq!((phone.page(), phone.press(Press::Right, &called)), (Page::RydeGo, None));
        // Two answers lie beside each other, and in the album there are three pictures in a row.
        phone.open(Page::Driver);
        let offered = Facts { work: Work::Offered, ..facts.clone() };
        phone.press(Press::Right, &offered);
        phone.press(Press::Left, &offered);
        phone.press(Press::Left, &offered);
        assert_eq!((phone.page(), phone.cursor), (Page::Driver, 0));
        phone.press(Press::Left, &facts);
        assert_eq!(phone.page(), Page::RydeGo);
        phone.open(Page::Album);
        phone.press(Press::Right, &facts);
        phone.press(Press::Left, &facts);
        assert_eq!((phone.page(), phone.cursor), (Page::Album, 0));
        phone.press(Press::Left, &facts);
        assert_eq!(phone.page(), Page::RydeGo);
    }

    #[test]
    fn pamer_has_two_tabs_and_whatever_is_below_a_picture() {
        let (mut phone, facts) = (at_home(), facts());
        open(&mut phone, App::Pamer, &facts);
        (0..9).for_each(|_| assert_eq!(phone.press(Press::Down, &facts), None));
        assert_eq!((phone.page(), phone.cursor), (Page::Pamer, 4), "the last one is where it ends");
        phone.press(Press::Up, &facts);
        phone.press(Press::Choose, &facts);
        assert_eq!((phone.page(), phone.things(&facts)), (Page::Post(3), 2));
        assert_eq!(phone.press(Press::Choose, &facts), None, "he only reads what others write");
        phone.press(Press::Left, &facts);
        assert_eq!((phone.page(), phone.cursor), (Page::Pamer, 3));
        // The second tab lies to the right of the first one, and has three pictures in a row.
        phone.press(Press::Right, &facts);
        assert_eq!((phone.page(), phone.cursor), (Page::Feed, 0));
        phone.press(Press::Right, &facts);
        phone.press(Press::Down, &facts);
        assert_eq!(phone.cursor, 4);
        phone.press(Press::Choose, &facts);
        assert_eq!(phone.page(), Page::Post(1), "that is what the feed has there");
        phone.press(Press::Back, &facts);
        phone.press(Press::Left, &facts);
        assert_eq!((phone.page(), phone.cursor), (Page::Feed, 3));
        phone.press(Press::Left, &facts);
        assert_eq!((phone.page(), phone.cursor), (Page::Pamer, 3), "each of them knows where he was");
        phone.press(Press::Right, &facts);
        assert_eq!((phone.page(), phone.cursor), (Page::Feed, 3));
        // From both of them one key leads out of the app.
        phone.press(Press::Back, &facts);
        assert_eq!(phone.page(), Page::Home);
        phone.press(Press::Choose, &facts);
        phone.press(Press::Left, &facts);
        assert_eq!(phone.page(), Page::Home);
    }

    #[test]
    fn one_gets_to_every_app_and_back() {
        let mut facts = facts();
        for clubs in [false, true] {
            facts.clubs = clubs;
            for app in App::all(&facts) {
                let mut phone = at_home();
                open(&mut phone, app, &facts);
                assert_eq!(phone.page(), app.page());
                phone.press(Press::Back, &facts);
                assert_eq!((phone.page(), Phone::app(&facts, phone.cursor)), (Page::Home, Some(app)), "it knows where one was");
                phone.press(Press::Back, &facts);
                assert!(!phone.is_out(), "from the home screen it goes into his pocket");
            }
        }
        // The last row is not full, and still one gets into it from everywhere.
        let mut phone = at_home();
        open(&mut phone, App::Pamer, &facts);
        phone.press(Press::Back, &facts);
        phone.press(Press::Down, &facts);
        assert_eq!(Phone::app(&facts, phone.cursor), Some(App::Clubs));
        assert!(!App::all(&Facts::default()).contains(&App::Clubs), "it only comes with a club");
        assert!(!App::all(&Facts::default()).contains(&App::Driver), "and that one with the work");
    }

    #[test]
    fn whoever_orders_a_ride_needs_the_money_for_it() {
        let (mut phone, facts) = (at_home(), facts());
        open(&mut phone, App::RydeGo, &facts);
        phone.press(Press::Down, &facts);
        phone.press(Press::Down, &facts);
        phone.press(Press::Choose, &facts);
        assert_eq!(phone.page(), Page::With(1));
        // The car to Merak is too expensive, the bike is not.
        phone.press(Press::Down, &facts);
        assert_eq!(phone.press(Press::Choose, &facts), None);
        assert_eq!(phone.page(), Page::With(1));
        phone.press(Press::Up, &facts);
        assert_eq!(phone.press(Press::Choose, &facts), Some(Wish::Order { bike: true, goal: 1 }));
        // Now it shows who comes, and one can call it off, but not with the same key at once.
        let called = Facts { driver: Some(udin()), ..facts };
        assert_eq!((phone.page(), phone.cursor), (Page::RydeGo, 0));
        phone.press(Press::Right, &called);
        assert_eq!(phone.press(Press::Choose, &called), Some(Wish::Cancel));
        phone.press(Press::Left, &called);
        assert_eq!(phone.press(Press::Choose, &called), None);
        assert!(!phone.is_out(), "and with that key he walks on");
    }

    #[test]
    fn he_can_go_anywhere() {
        let (mut phone, mut facts) = (at_home(), facts());
        open(&mut phone, App::RydeGo, &facts);
        phone.press(Press::Choose, &facts);
        assert_eq!(phone.page(), Page::Mark);
        // The arrows move the map, and lead nowhere else.
        for press in [Press::Left, Press::Right, Press::Up, Press::Down] {
            assert_eq!((phone.press(press, &facts), phone.page()), (None, Page::Mark));
        }
        // He is there already.
        let spot = |metres: f32| Some(Spot { road: "Jalan Raya".into(), metres, walks: 3.0 });
        facts.mark = spot(12.0);
        assert_eq!(phone.press(Press::Choose, &facts), None);
        facts.mark = spot(1_200.0);
        assert_eq!(phone.press(Press::Choose, &facts), Some(Wish::Mark));
        phone.press(Press::Back, &facts);
        assert_eq!((phone.page(), phone.cursor), (Page::RydeGo, 0));
    }

    #[test]
    fn the_way_from_the_airport_costs_what_it_always_did() {
        assert_eq!((price(true, 2_226.0), price(false, 2_226.0)), (18_000, 54_000));
        assert!(price(true, 0.0) == 6_000 && price(false, 1_234.0) % crate::purse::COIN == 0);
        assert_eq!([0.0, 80.0, 420.0, 1_234.0].map(far), ["50 m", "100 m", "400 m", "1.2 km"]);
    }

    #[test]
    fn an_offer_is_taken_with_one_key() {
        let (mut phone, mut facts) = (at_home(), facts());
        open(&mut phone, App::Driver, &facts);
        assert_eq!((phone.page(), phone.press(Press::Choose, &facts)), (Page::Driver, Some(Wish::Work(true))));
        facts.work = Work::Waits;
        phone.go_on(&facts, 0.1);
        facts.work = Work::Offered;
        phone.go_on(&facts, 0.1);
        assert_eq!(phone.press(Press::Choose, &facts), Some(Wish::Take(true)));
        // He can still say no, and nothing brings him back to yes.
        phone.press(Press::Left, &facts);
        phone.go_on(&facts, 0.1);
        assert_eq!(phone.press(Press::Choose, &facts), Some(Wish::Take(false)));
        // The same if he looks at something else as it comes.
        phone.press(Press::Back, &facts);
        phone.press(Press::Choose, &facts);
        assert_eq!((phone.page(), phone.press(Press::Choose, &facts)), (Page::Driver, Some(Wish::Take(true))));
        facts.work = Work::Busy;
        phone.go_on(&facts, 0.1);
        // The same key once more only puts the phone away: his job stays his.
        assert_eq!((phone.press(Press::Choose, &facts), phone.is_out()), (None, false));
        phone.toggle();
        phone.open(Page::Driver);
        phone.press(Press::Right, &facts);
        assert_eq!(phone.press(Press::Choose, &facts), Some(Wish::Work(false)));
    }

    #[test]
    fn rows_that_are_not_full_can_be_reached() {
        let (mut phone, facts) = (at_home(), facts());
        phone.open(Page::Album);
        phone.press(Press::Right, &facts);
        phone.press(Press::Right, &facts);
        assert_eq!(phone.cursor, 2);
        phone.press(Press::Down, &facts);
        assert_eq!(phone.cursor, 4, "five pictures make a row of three and one of two");
        phone.press(Press::Down, &facts);
        assert_eq!(phone.cursor, 4);
        phone.press(Press::Up, &facts);
        assert_eq!(phone.cursor, 1);
        // Somebody deletes most of them.
        phone.go_on(&Facts { photos: 1, ..facts.clone() }, 0.1);
        assert_eq!(phone.cursor, 0);
        phone.press(Press::Choose, &facts);
        assert_eq!(phone.page(), Page::Photo(0));
    }

    #[test]
    fn the_camera_zooms_and_turns_to_him() {
        let (mut phone, facts) = (at_home(), facts());
        open(&mut phone, App::Camera, &facts);
        assert!(phone.films() && ZOOMS[phone.zoom] == 1.0);
        for _ in 0..5 {
            phone.press(Press::Up, &facts);
        }
        assert_eq!(ZOOMS[phone.zoom], 5.0);
        assert_eq!(phone.press(Press::Left, &facts), Some(Wish::Flip));
        assert!(phone.selfie);
        assert_eq!(phone.press(Press::Choose, &facts), Some(Wish::Photo));
        phone.press(Press::Right, &facts);
        assert_eq!(phone.page(), Page::Album);
        phone.press(Press::Back, &facts);
        assert!(phone.films() && phone.selfie, "it still looks at him");
        phone.press(Press::Right, &Facts { photos: 0, ..facts.clone() });
        assert!(phone.films(), "there is nothing to see in it yet");
        phone.press(Press::Back, &facts);
        assert!(!phone.films() && phone.is_out());
    }

    #[test]
    fn its_settings_stay_when_it_goes_into_the_pocket() {
        let (mut phone, facts) = (at_home(), facts());
        phone.open(Page::Settings);
        phone.press(Press::Down, &facts);
        phone.press(Press::Choose, &facts);
        assert!(phone.silent);
        phone.press(Press::Up, &facts);
        phone.press(Press::Choose, &facts);
        phone.press(Press::Down, &facts);
        assert_eq!(phone.press(Press::Choose, &facts), Some(Wish::Wallpaper(WALLS)));
        phone.toggle();
        phone.toggle();
        assert_eq!((phone.wallpaper, phone.silent), (WALLS, true));
    }
}
