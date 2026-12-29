//! Rafael works for RydeGo. Somebody wants something to eat, or sends a parcel: he fetches it
//! with whatever he rides or drives, or on foot, brings it to them and is paid at the door,
//! with a tip if it comes quickly and in one piece. Only the map shows where. Whoever waits
//! there waves when he comes into sight.

use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles, vec3};
use studio_assets::cars::Class;
use studio_assets::crowd::Passers;
use studio_core::{BuildingKind, RoadKind};
use studio_town::{Lot, Mesh};

use crate::crowd::{Luck, Said, Waiting};
use crate::door::ease;
use crate::math::{from_physics, heading_of};
use crate::notice::{About, Notice};
use crate::phone::{App, Job, Page, Work, far};
use crate::pocket::Pocket;
use crate::purse::coins;
use crate::story::{Model, ground_at, ground_of, model};
use crate::traffic::Walking;
use crate::{Mover, Play};

/// Seconds until somebody needs him: at least, and at most. The first one comes sooner.
const PAUSES: [f32; 2] = [5.0, 14.0];
const FIRST: f32 = 3.5;
/// If there is nobody at first, RydeGo looks again a little further away after so many seconds,
/// and once it has looked everywhere, after so many.
const AGAIN: [f32; 2] = [1.0, 6.0];
/// Seconds that RydeGo waits for his answer.
pub(crate) const ASKS: f32 = 25.0;
/// How far it is, as the crow flies, from where he is to where he fetches it, and from there to
/// where he brings it. On foot it is only so much of that.
const FETCHES: [f32; 2] = [70.0, 520.0];
const BRINGS: [f32; 2] = [260.0, 1150.0];
const ON_FOOT: f32 = 0.42;
/// If there is nothing within that, he has to go so many times as far to the first one, but never
/// more than so many metres.
const FURTHER: [f32; 4] = [1.0, 2.0, 4.0, 10.0];
const FURTHEST: f32 = 5_000.0;
/// What he gets for coming, and for every metre by road.
const COMES: f32 = 8_000.0;
const METRE: f32 = 8.0;
/// The largest tip, compared to that, how long a good driver needs, and how fast he goes.
const TIPS: f32 = 0.5;
const PICKS: f32 = 22.0;
const PACE: [f32; 2] = [8.5, 3.0];
/// Whoever loses so much speed in one step has driven into something, in metres a second.
const BUMPS: f32 = 3.5;
/// So close to whoever waits he has to come on foot. If he stops on the road in front of them with
/// what he drives, they walk up to it, so many metres and for so many seconds at most.
const REACH: f32 = 1.6;
const COMES_UP: f32 = 11.0;
const WALKS_UP: f32 = 7.0;
/// That is how still he stands, in metres a second.
const STILL: f32 = 0.7;
/// Seconds that it takes to hand something over, and when it changes hands.
const HANDS: f32 = 1.9;
const CHANGES: f32 = 1.0;
/// People come so far away from him, where he can't see that, and are gone again.
const THERE: f32 = 105.0;
const GONE: f32 = 70.0;
/// What he has to do is seen for so many seconds.
const READS: f32 = 9.0;

const FOOD: [&str; 8] = ["Nasi goreng", "Ayam geprek", "Mie goreng", "Sate lilit", "Bakso", "Nasi campur", "Martabak", "Soto ayam"];
const CAFES: [&str; 4] = ["Two iced coffees", "Kopi susu and cake", "Banana pancakes", "Four iced teas"];
const PARCELS: [&str; 6] = ["A parcel", "A pair of sandals", "Spare parts", "Documents", "A phone case", "A birthday present"];
/// Who gets it, and whether that is a woman.
const PEOPLE: [(&str, bool); 12] = [
    ("Wati", true), ("Nengah", false), ("Dewi", true), ("Rudi", false), ("Ayu", true), ("Komar", false),
    ("Rina", true), ("Eko", false), ("Lastri", true), ("Surya", false), ("Intan", true), ("Bagus", false),
];

/// What they write once he has it.
const HUNGRY: [&str; 4] = [
    "I'm waiting out front!",
    "I'm starving, bro.",
    "They didn't forget the chilli, did they?",
    "Don't spill it, please.",
];
const CURIOUS: [&str; 3] = [
    "I'm waiting out front!",
    "Careful, please. Don't drop it.",
    "What time will you be here?",
];

/// Somewhere that he has to go for it.
#[derive(Clone, Debug, PartialEq)]
struct Stop {
    name: String,
    /// Where somebody stands and waits, the road in front of that, and where they go then.
    place: Vec2,
    road: Vec2,
    inside: Vec2,
}

#[derive(Clone, Debug, PartialEq)]
struct Order {
    what: &'static str,
    /// Food, or else a parcel.
    food: bool,
    who: (&'static str, bool),
    /// Where he fetches it, and where he brings it.
    stops: [Stop; 2],
    /// How far that is by road: from where he is to the first of them, and from there to the other.
    away: f32,
    metres: f32,
    rusos: i64,
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Off,
    /// Nobody needs him for so many seconds.
    Waits(f32),
    /// Somebody does, and RydeGo waits so long for his answer.
    Offered(Order, f32),
    /// He is on his way to the first stop (0) or to the second one (1).
    Goes(Order, usize),
    /// Seconds since it began to change hands there.
    Hands(Order, usize, f32),
}

/// What he carries, and how it was drawn last.
struct Bag {
    model: Model,
    drawn: Option<Mat4>,
}

#[derive(Default)]
pub(crate) struct Shift {
    state: State,
    /// Rusos, and with how many jobs.
    pub earned: (i64, usize),
    /// Whoever waits at the stop to which he goes, and those who are done.
    waiting: Option<Waiting>,
    others: Vec<Waiting>,
    bag: Option<Bag>,
    /// How long he has had it, and what has happened to it.
    took: f32,
    bumps: u32,
    went: Vec3,
    /// For how many seconds he has stood on the road in front of them.
    stands: f32,
    /// So often in a row RydeGo has found nobody who needs him.
    none: usize,
    /// What he has to do, and for how long that has been on the screen.
    task: Option<(String, f32)>,
    rounds: u64,
}

impl Order {
    /// As the app shows it, with what he has to do on his way to one of the stops.
    fn job(&self, leg: Option<usize>) -> Job {
        let [from, to] = self.stops.each_ref().map(|it| it.name.clone());
        let next = leg.map_or(String::new(), |it| self.next(it));
        let stops = self.stops.each_ref().map(|it| it.road);
        Job { what: format!("{} for {}", self.what, self.who.0), from, to, away: self.away, metres: self.metres, rusos: self.rusos, next, stops, leg: leg.unwrap_or(0) }
    }

    /// What he has to do on his way there.
    fn next(&self, leg: usize) -> String {
        match leg {
            0 => format!("Fetch it: {}.", self.what.to_lowercase()),
            _ => format!("Bring it to {}.", self.who.0),
        }
    }

    /// The same with where that is, in one line.
    fn task(&self, leg: usize) -> String {
        format!("{} {}.", self.next(leg), self.stops[leg.min(1)].name)
    }
}

/// What he gets for a way of so many metres.
fn fare(metres: f32) -> i64 {
    coins(COMES + METRE * metres.max(0.0))
}

/// What somebody adds to that, who has waited so many seconds for something that he has hit so many
/// things with.
fn tip(rusos: i64, metres: f32, on_foot: bool, took: f32, bumps: u32) -> i64 {
    let usual = PICKS + metres / PACE[usize::from(on_foot)];
    let quick = (1.6 - took / usual).clamp(0.0, 1.0);
    coins(TIPS * rusos as f32 * quick * 0.5_f32.powi(bumps as i32))
}

/// What is sold there, if one can order it: food, or something that comes in a parcel.
fn sells(kind: BuildingKind) -> Option<(&'static [&'static str], bool)> {
    match kind {
        BuildingKind::Warung => Some((&FOOD, true)),
        BuildingKind::Cafe => Some((&CAFES, true)),
        BuildingKind::Shophouses | BuildingKind::Office => Some((&PARCELS, false)),
        _ => None,
    }
}

fn lives(kind: BuildingKind) -> bool {
    use BuildingKind::{Compound, Cottage, Guesthouse, House, Villa};
    matches!(kind, Compound | House | Villa | Cottage | Guesthouse)
}

impl Shift {
    /// He begins to work, or has had enough.
    pub fn works(&mut self, works: bool) {
        match (&self.state, works) {
            (State::Off, true) => self.state = State::Waits(FIRST),
            (_, false) => self.stop(),
            _ => {}
        }
    }

    /// He takes what is offered, or leaves it.
    pub fn takes(&mut self, takes: bool) {
        match std::mem::take(&mut self.state) {
            State::Offered(order, _) if takes => {
                self.task = Some((order.task(0), 0.0));
                (self.took, self.bumps) = (0.0, 0);
                self.state = State::Goes(order, 0);
            }
            State::Offered(..) => self.state = State::Waits(PAUSES[0]),
            it => self.state = it,
        }
    }

    fn stop(&mut self) {
        (self.state, self.task, self.bag, self.none) = (State::Off, None, None, 0);
        self.others.extend(self.waiting.take());
    }

    /// For the page of the app.
    pub fn stands(&self) -> (Work, Option<Job>) {
        match &self.state {
            State::Off => (Work::Off, None),
            State::Waits(_) => (if self.none < FURTHER.len() { Work::Waits } else { Work::Quiet }, None),
            State::Offered(order, _) => (Work::Offered, Some(order.job(None))),
            State::Goes(order, leg) | State::Hands(order, leg, _) => (Work::Busy, Some(order.job(Some(*leg)))),
        }
    }

    /// What comes up on the screen while somebody waits for his answer.
    pub fn offer(&self) -> Option<Notice> {
        let State::Offered(order, left) = &self.state else { return None };
        let [from, to] = &order.stops.each_ref().map(|it| it.name.as_str());
        let job = Notice::of(App::Driver, format!("{from} \u{2192} {to}, {}", far(order.away + order.metres)), *left);
        let title = format!("{} for {}", order.what, order.who.0);
        Some(Notice { about: About::Order, title, rusos: Some(order.rusos), asks: true, since: ASKS - left, ..job })
    }

    /// Where the map leads him, and what that is called.
    pub fn goal(&self) -> Option<(Vec2, String)> {
        let (State::Goes(order, leg) | State::Hands(order, leg, _)) = &self.state else { return None };
        let stop = &order.stops[*leg];
        Some((stop.road, stop.name.clone()))
    }

    /// Where somebody waits for him there, and the road in front of that.
    pub fn next_stop(&self) -> Option<(Vec2, Vec2)> {
        let (State::Goes(order, leg) | State::Hands(order, leg, _)) = &self.state else { return None };
        Some((order.stops[*leg].place, order.stops[*leg].road))
    }

    /// The same for where he fetches it, as long as he has to.
    pub fn fetches(&self) -> Option<(Vec2, Vec2)> {
        let (State::Goes(order, 0) | State::Hands(order, 0, _)) = &self.state else { return None };
        Some((order.stops[0].place, order.stops[0].road))
    }

    /// He has an order with him, in his left hand while he is on foot.
    pub fn has_bag(&self) -> bool {
        matches!(self.state, State::Goes(_, 1) | State::Hands(..))
    }

    /// What he has with him then: whether one can eat it, and what it is and for whom.
    pub(crate) fn brings(&self) -> Option<(bool, String)> {
        match &self.state {
            State::Goes(order, 1) | State::Hands(order, ..) => Some((order.food, format!("{} for {}", order.what, order.who.0))),
            _ => None,
        }
    }

    /// Something changes hands right now.
    pub fn hands_over(&self) -> bool {
        matches!(self.state, State::Hands(..))
    }

    /// What he has to do, and how much of that is seen now.
    pub fn task(&self) -> Option<(&str, f32)> {
        let (words, since) = self.task.as_ref()?;
        Some((words.as_str(), (since / 0.5).min((READS - since) / 0.6).clamp(0.0, 1.0)))
    }

    pub fn says(&self) -> impl Iterator<Item = Said> {
        self.waiting.iter().chain(&self.others).filter_map(Waiting::says)
    }

    pub fn show(&self, passers: &mut Passers) {
        self.waiting.iter().chain(&self.others).for_each(|it| it.show(passers));
    }

    /// Those who are on the road because of him.
    pub fn walking(&self) -> impl Iterator<Item = Walking> {
        self.waiting.iter().chain(&self.others).map(Waiting::walking)
    }

    pub fn bump(&self, feet: Vec3, wish: &mut Vec2, velocity: &mut Vec3) {
        self.waiting.iter().chain(&self.others).for_each(|it| it.bump(feet, wish, velocity));
    }

    pub fn go_on(&mut self, pocket: &mut Pocket, play: &mut Play, seconds: f32) {
        if play.story().is_some_and(|it| it.leads()) && !matches!(self.state, State::Off) {
            self.stop();
        }
        if let Some((_, since)) = &mut self.task {
            *since += seconds;
        }
        self.task.take_if(|it| it.1 > READS);
        self.feel(play, seconds);
        let (place, velocity) = play.focus();
        let on_foot = play.driving.is_none();
        self.state = match std::mem::take(&mut self.state) {
            State::Off => State::Off,
            State::Waits(left) if left > 0.0 => State::Waits(left - seconds),
            State::Waits(_) => match self.find(pocket, play) {
                Some(order) => {
                    pocket.sound("ping", -6.0);
                    self.none = 0;
                    State::Offered(order, ASKS)
                }
                None => {
                    self.none += 1;
                    State::Waits(AGAIN[usize::from(self.none >= FURTHER.len())])
                }
            },
            State::Offered(order, left) if left > 0.0 => State::Offered(order, left - seconds),
            State::Offered(..) => {
                if !(pocket.phone.is_out() && pocket.phone.page() == Page::Driver) {
                    pocket.note(App::Driver, "Somebody else has taken it.".into());
                }
                State::Waits(PAUSES[1])
            }
            State::Goes(order, leg) => {
                let still = velocity.length() < STILL && !play.is_down() && play.boarding.is_none();
                let window = self.waiting.as_ref().filter(|_| still).and_then(|it| window(play, it.home()));
                self.stands = if window.is_some() { self.stands + seconds } else { 0.0 };
                let comes = self.waiting.as_mut().is_some_and(|it| it.comes_to(window)) || self.stands > WALKS_UP;
                let near = on_foot && self.waiting.as_ref().is_some_and(|it| it.feet().distance(place) < REACH);
                if near && still || comes {
                    self.waiting.iter_mut().for_each(Waiting::hands_over);
                    State::Hands(order, leg, 0.0)
                } else {
                    State::Goes(order, leg)
                }
            }
            State::Hands(order, leg, since) if since < HANDS => {
                if (since..since + seconds).contains(&CHANGES) {
                    pocket.sound("rustle", -4.0);
                }
                State::Hands(order, leg, since + seconds)
            }
            State::Hands(order, 0, _) => {
                self.leave(play, true);
                let words: &[&str] = if order.food { &HUNGRY } else { &CURIOUS };
                pocket.write(order.who.0, Some(App::Driver), self.luck().pick(words));
                self.task = Some((order.task(1), 0.0));
                State::Goes(order, 1)
            }
            State::Hands(order, _, _) => {
                self.leave(play, self.bumps < 2);
                self.pay(&order, pocket, on_foot);
                State::Waits(PAUSES[0] + (PAUSES[1] - PAUSES[0]) * self.luck().share())
            }
        };
        self.meet(play, place, velocity, seconds);
        self.reach_out(play);
    }

    /// Whoever is on foot turns to them, and stretches out his left hand to give or to take it.
    fn reach_out(&self, play: &mut Play) {
        let since = if let State::Hands(_, _, since) = &self.state { Some(*since) } else { None };
        let there = since.filter(|_| play.driving.is_none()).zip(self.waiting.as_ref());
        if let Some((_, it)) = there {
            play.person.face(heading_of(it.feet() - play.person.feet));
        }
        let (feet, facing) = (play.person.feet, play.person.facing);
        let Some(body) = &mut play.body else { return };
        body.gives = there.and_then(|(since, it)| {
            let share = ease(0.0, 0.8, since) * (1.0 - ease(1.2, HANDS, since));
            Some((body.frame(feet, facing).inverse().transform_point3(it.hand()?.w_axis.truncate()), share))
        });
    }

    fn luck(&mut self) -> Luck {
        self.rounds += 1;
        Luck::new(0x0790_60d3 ^ (self.rounds << 8) ^ self.earned.0 as u64)
    }

    fn pay(&mut self, order: &Order, pocket: &mut Pocket, on_foot: bool) {
        let tip = tip(order.rusos, order.metres, on_foot, self.took, self.bumps);
        pocket.purse.earn("RydeGo", order.rusos);
        pocket.purse.earn("Tip", tip);
        self.earned = (self.earned.0 + order.rusos + tip, self.earned.1 + 1);
        (self.task, self.bag) = (None, None);
        let words = match (self.bumps, tip * 5 > order.rusos) {
            (0, true) => "So fast! Thanks, bro.",
            (0, false) => "Thank you!",
            (1, _) => "Why is it dented?",
            _ => "Has this been through a war?",
        };
        pocket.write(order.who.0, Some(App::Driver), words);
    }

    /// Whoever was waiting has nothing to do with him any more.
    fn leave(&mut self, play: &mut Play, thanks: bool) {
        let Some(mut waiting) = self.waiting.take() else { return };
        if let Some(streets) = &mut play.streets {
            waiting.go_inside(streets, thanks);
        }
        self.others.push(waiting);
    }

    /// What happens to it on the way.
    fn feel(&mut self, play: &Play, seconds: f32) {
        let (_, velocity) = play.focus();
        let lost = self.went.length() - velocity.length();
        if let State::Goes(_, 1) = self.state {
            self.took += seconds;
            let crashes = play.driving.is_some_and(|it| {
                let body = play.around.world.bodies.get(play.cars[it].body);
                body.is_some_and(|it| from_physics(it.linvel()).distance(self.went) > BUMPS)
            });
            if crashes && lost > 0.6 * BUMPS || play.is_down() && self.went.length() > 1.0 && lost > 1.0 {
                self.bumps += 1;
            }
        }
        self.went = velocity;
    }

    /// What RydeGo offers him where he is. Where there are hardly any shops, he has further to go
    /// to the first one.
    fn find(&mut self, pocket: &Pocket, play: &Play) -> Option<Order> {
        let (place, on_foot) = (play.focus().0.xz(), play.driving.is_none());
        self.find_within(pocket, play, place, on_foot, FURTHER[self.none.min(FURTHER.len() - 1)])
    }

    /// The same for somewhere else, for `examples/jobs.rs`.
    pub(crate) fn finds(&mut self, pocket: &Pocket, play: &Play, place: Vec2, on_foot: bool) -> Option<Job> {
        let order = FURTHER.iter().find_map(|further| self.find_within(pocket, play, place, on_foot, *further))?;
        Some(order.job(None))
    }

    /// Somebody who sells something, and somebody who wants it. Both live at a road that one can
    /// drive on.
    fn find_within(&mut self, pocket: &Pocket, play: &Play, place: Vec2, on_foot: bool, further: f32) -> Option<Order> {
        let land = play.land();
        let far = if on_foot { ON_FOOT } else { 1.0 };
        let within = |lot: &Lot, from: Vec2, [least, most]: [f32; 2]| (least * far..most * far).contains(&lot.front.distance(from));
        let road = |lot: &Lot| {
            let near = land.roads.at(lot.front - lot.into * (lot.verge + 1.2))?;
            let way = &land.roads.ways[near.way];
            (crate::traffic::is_open(way) && way.kind != RoadKind::Highway && !lot.inner && !lot.in_park).then_some((way.id, near.station.place))
        };
        let shops: Vec<&Lot> = land.settled.lots.iter().filter(|it| sells(it.kind).is_some() && within(it, place, [FETCHES[0], further * FETCHES[1]])).collect();
        let mut luck = self.luck();
        for _ in 0..8 {
            let shop = *(!shops.is_empty()).then(|| luck.pick(&shops))?;
            let homes: Vec<&Lot> = land.settled.lots.iter().filter(|it| lives(it.kind) && within(it, shop.front, BRINGS)).collect();
            if homes.is_empty() {
                continue;
            }
            let home = *luck.pick(&homes);
            let (Some(from), Some(to)) = (road(shop), road(home)) else { continue };
            let Some(metres) = play.metres_between(land_at(play, shop.front), home.front) else { continue };
            let away = play.metres_between(land_at(play, place), shop.front).unwrap_or(shop.front.distance(place));
            // Nobody sends somebody all around a mountain for a bowl of soup, unless he is there
            // himself.
            let around = |by_road: f32, a: Vec2, b: Vec2| by_road > 3.2 * a.distance(b) + 200.0;
            let last = Some(&further) == FURTHER.last();
            if around(metres, shop.front, home.front) || away > FURTHEST || !last && around(away, place, shop.front) {
                continue;
            }
            let (goods, food) = sells(shop.kind)?;
            let street = |id| pocket.street(id).unwrap_or("the next street").to_owned();
            let stop = |lot: &Lot, road: Vec2, name: String| {
                // Beside the gate, on the pavement.
                let aside = if lot.seed.is_multiple_of(2) { 1.0 } else { -1.0 } * (0.22 * lot.width).min(1.7);
                Stop { name, place: lot.at(aside, -0.45), road, inside: lot.at(0.4 * aside, 0.9) }
            };
            let shop_name = match shop.kind {
                BuildingKind::Warung => "Warung",
                BuildingKind::Cafe => "Café",
                BuildingKind::Office => "Office",
                _ => "Shop",
            };
            return Some(Order {
                what: luck.pick(goods),
                food,
                who: *luck.pick(&PEOPLE),
                stops: [
                    stop(shop, from.1, format!("{shop_name}, {}", street(from.0))),
                    stop(home, to.1, format!("{} {}", street(to.0), 1 + home.seed % 88)),
                ],
                away,
                metres,
                rusos: fare(metres),
            });
        }
        None
    }

    /// Somebody comes to where he has to go before he can see that, and those who are done go
    /// inside.
    fn meet(&mut self, play: &mut Play, place: Vec3, velocity: Vec3, seconds: f32) {
        let next = match &self.state {
            State::Goes(order, leg) => Some((order.stops[*leg].clone(), if *leg == 1 { Some(order.who.1) } else { None }, order.food)),
            _ => None,
        };
        let Some(mut streets) = play.streets.take() else { return };
        if let Some((stop, woman, food)) = next.filter(|_| self.waiting.is_none()) {
            let at = land_at(play, stop.place);
            if at.distance(place) < THERE && play.around.is_ready(at) {
                let (at, inside) = (ground_at(play, at), land_at(play, stop.inside));
                let mut luck = Luck::new(u64::from(stop.place.x.to_bits()) ^ self.rounds);
                self.waiting = Waiting::new(&streets, woman, at, stop.road, inside, &mut luck);
                if self.bag.is_none() {
                    self.bag = model(if food { "meal" } else { "parcel" }, 0.0).map(|model| Bag { model, drawn: None });
                }
            }
        }
        let carries = matches!(self.state, State::Goes(_, 0) | State::Hands(_, 0, _));
        for it in self.waiting.iter_mut().chain(&mut self.others) {
            let level = it.feet().y;
            if it.go_on(&mut streets, (place, velocity), carries, ground_of(play, level), seconds) {
                self.bumps += 1;
            }
        }
        let view = play.view();
        self.others.retain(|it| {
            let away = it.feet().distance(place);
            let gone = it.is_inside() || away > GONE;
            !(gone && (away > 1.6 * GONE || !crate::crowd::visible(&play.around, &view, it.feet() + Vec3::Y)))
        });
        play.streets = Some(streets);
    }

    /// Draws what he carries: in their hand until they give it to him, and then in his own, or
    /// at the hook in front of the seat of a scooter.
    pub fn build(&mut self, play: &Play, own: Option<Mat4>, mesh: &mut Mesh, movers: &mut Vec<Mover>) {
        // How much of it he has, and not somebody else.
        let taken = |since: f32| ease(CHANGES - 0.12, CHANGES + 0.12, since);
        let his = match &self.state {
            State::Goes(_, leg) => *leg as f32,
            State::Hands(_, 0, since) => taken(*since),
            State::Hands(_, _, since) => 1.0 - taken(*since),
            _ => return,
        };
        let Some(bag) = &mut self.bag else { return };
        let hangs = |hand: Vec3, heading: f32| Mat4::from_rotation_translation(Quat::from_rotation_y(std::f32::consts::PI - heading), hand);
        let own = match play.driving.map(|it| &play.cars[it]) {
            Some(it) if it.kind.class == Class::Scooter => {
                let (place, turn) = it.drawn((play.behind / crate::STEP).clamp(0.0, 1.0));
                let hook = it.kind.seat[1] + vec3(0.0, 0.47, 0.17);
                Some(Mat4::from_rotation_translation(turn, place) * Mat4::from_translation(hook))
            }
            // Beside him on the seat, where nobody sees it.
            Some(_) => None,
            None => own.map(|it| hangs(it.w_axis.truncate(), play.person.facing)),
        };
        let theirs = self.waiting.as_ref().and_then(|it| Some(hangs(it.hand()?.w_axis.truncate(), it.heading())));
        let now = match (theirs, own) {
            (theirs, own) if his <= 0.0 || his >= 1.0 => if his > 0.5 { own } else { theirs },
            (Some(theirs), Some(own)) => {
                let [(_, from, at), (_, to, there)] = [theirs, own].map(|it| it.to_scale_rotation_translation());
                Some(Mat4::from_rotation_translation(from.slerp(to, his), at.lerp(there, his)))
            }
            (theirs, own) => theirs.or(own),
        };
        let Some(now) = now else {
            bag.drawn = None;
            return;
        };
        let before = bag.drawn.replace(now).unwrap_or(now);
        bag.model.show(mesh, now, before);
        if !bag.model.mesh.corners.is_empty() {
            let (low, high) = bag.model.mesh.bounds();
            movers.push(Mover { now, before, low: low - 0.01, high: high + 0.01 });
        }
    }

}

/// Where somebody comes up to what he drives, if that stands close enough to where they wait: next
/// to him, on the side that is closer to them.
fn window(play: &Play, home: Vec3) -> Option<Vec3> {
    let car = &play.cars[play.driving?];
    let (place, turn) = car.now;
    let side = (turn.inverse() * (home - place)).x.signum();
    let spot = place + turn * vec3(side * (car.kind.body.x + 0.5), 0.0, car.kind.seat[0].z + 0.3);
    let away = spot - home;
    (away.xz().length() < COMES_UP && away.y.abs() < 3.0).then_some(spot)
}

fn land_at(play: &Play, at: Vec2) -> Vec3 {
    vec3(at.x, play.around.land.ground(at), at.y)
}

#[cfg(test)]
mod tests {
    use glam::vec2;

    use super::*;
    use crate::purse::COIN;

    fn order() -> Order {
        let stop = |name: &str, x: f32| Stop { name: name.into(), place: vec2(x, 0.0), road: vec2(x, 4.0), inside: vec2(x, -3.0) };
        Order { what: "Bakso", food: true, who: PEOPLE[0], stops: [stop("Warung, Jalan Wira", 0.0), stop("Jalan Wira 7", 500.0)], away: 150.0, metres: 600.0, rusos: fare(600.0) }
    }

    #[test]
    fn a_few_jobs_pay_for_a_week_in_a_room() {
        assert_eq!(fare(0.0), 8_000);
        assert_eq!(fare(600.0), 13_000);
        assert!(fare(1_234.5) % COIN == 0);
        // With the tips, that is about ten of them.
        let each = fare(900.0) + tip(fare(900.0), 900.0, false, 95.0, 0);
        assert!((8..=14).contains(&(200_000 / each)), "{each}");
    }

    #[test]
    fn whoever_is_quick_and_careful_gets_a_tip() {
        let (rusos, metres) = (fare(800.0), 800.0);
        let quick = tip(rusos, metres, false, 60.0, 0);
        assert!(quick > rusos / 3, "{quick}");
        assert!((2 * tip(rusos, metres, false, 60.0, 1) - quick).abs() <= COIN, "half of it, in whole coins");
        assert!(tip(rusos, metres, false, 110.0, 0) < quick);
        assert_eq!(tip(rusos, metres, false, 400.0, 0), 0, "it is cold by then");
        assert!(tip(rusos, metres, true, 200.0, 0) > 0, "on foot it takes longer");
    }

    #[test]
    fn he_takes_what_is_offered_or_waits_for_the_next() {
        let mut shift = Shift::default();
        assert_eq!(shift.stands().0, Work::Off);
        shift.works(true);
        assert_eq!(shift.stands().0, Work::Waits);
        shift.state = State::Offered(order(), 10.0);
        assert!(shift.stands().0 == Work::Offered && shift.goal().is_none());
        let offer = shift.offer().unwrap();
        assert!(offer.asks && offer.title == "Bakso for Wati" && offer.rusos == Some(13_000) && offer.left == 10.0);
        shift.takes(false);
        assert_eq!(shift.stands().0, Work::Waits);
        shift.state = State::Offered(order(), 10.0);
        shift.takes(true);
        assert_eq!(shift.offer(), None, "he has answered");
        let (work, job) = shift.stands();
        assert!(work == Work::Busy && job.is_some_and(|it| it.next.starts_with("Fetch")));
        assert_eq!(shift.goal(), Some((vec2(0.0, 4.0), "Warung, Jalan Wira".into())));
        shift.works(false);
        assert!(shift.goal().is_none() && shift.stands().0 == Work::Off);
    }
}
