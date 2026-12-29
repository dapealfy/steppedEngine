//! The maps of Play, in the muted colours of dusk. The small one in the corner
//! looks over the player's shoulder, along the camera. M opens the large one,
//! north up, around the player: it has its own view, independent of the player
//! and the 3D camera.
mod chart;
mod choose;
mod ground;
mod guidance;
mod icons;
pub(super) mod inks;
mod legend;
pub(super) mod mobile;
mod patrols;

use std::cell::RefCell;

use egui::epaint::{Shadow, Vertex};
use egui::{
    Align2, Color32, CursorIcon, FontId, Key, Painter, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, TextureHandle, Ui, pos2, vec2,
};
use glam::{Vec2, Vec3Swizzles};
use studio_core::{BuildingKind, Scene};
use studio_play::phone::Press;
use studio_play::pocket::Address;
use studio_play::story::{Pin, What};
use studio_play::{Land, Rice, Status};

use super::pad::caps::{Hands, hands};
use super::{hint, pad};
use icons::{Icons, Kind};
use inks::{DUSK, Inks};

/// The dark glass of cards, and the thin light line around them.
const PANEL: Color32 = Color32::from_rgba_unmultiplied_const(16, 20, 29, 228);
const RIM: Color32 = Color32::from_rgba_premultiplied(34, 36, 40, 40);
const HOVER: Color32 = Color32::from_rgb(52, 59, 74);
const INK: Color32 = Color32::from_rgb(240, 242, 247);
const GREY: Color32 = Color32::from_rgb(162, 170, 185);
/// The one bright colour: the way to go, and what can be pressed.
const ACCENT: Color32 = Color32::from_rgb(255, 176, 46);
/// The frame of the small map.
const FRAME_INK: Color32 = Color32::from_rgb(17, 21, 30);

/// Metres of ground from the top to the bottom of the full map as it opens.
const AROUND: f32 = 900.0;
/// How far the small map stays from the edges of the window, the frame around it, its round corners
/// and the strip for the name.
const ASIDE: f32 = 18.0;
const FRAME: f32 = 3.0;
const ROUND: f32 = 11.0;
const STRIP: f32 = 22.0;
/// How steeply the small map looks down, in degrees: 90 would be straight down.
const TILT: f32 = 52.0;
/// How large the signs are on the small map and on the full one.
const SMALL_SIGN: f32 = 19.0;
const SIGN: f32 = 23.0;
/// How large the dot of somebody is who races against him, on the small map.
const RACER: f32 = 4.7;
/// Seconds in which the small map comes and goes.
const COMES: f32 = 0.25;
/// How far a stick that is tilted all the way moves over the full map in a second, in what one sees of it, and how fast a
/// trigger brings it closer.
const PANS: f32 = 0.95;
const ZOOMS: f32 = 2.1;

#[derive(Default)]
pub(super) struct Minimap {
    ground: Option<Drawn>,
    rice: Option<Rice>,
    places: Option<Vec<Place>>,
    icons: RefCell<Icons>,
    pub expanded: bool,
    /// RydeGo has opened the full map, for him to put his mark on it.
    picks: bool,
    choice: choose::Choice,
    /// The full map has just been opened.
    opened: bool,
    legend_shut: bool,
    view: MapView,
    gps: guidance::Gps,
    /// Where the story has sent the player last.
    goal: Option<Vec2>,
    /// How much of the small map one sees, from 0 to 1. It is only there while it is needed.
    shown: f32,
    /// What he does to the full map with a controller, and how far he has held the button that leaves Play.
    pad: (pad::Chart, f32),
}

/// The ground, ready to be drawn.
struct Drawn {
    /// Whether the rice fields were known for it.
    rice: bool,
    /// One for each kind of map.
    textures: Vec<TextureHandle>,
    shore: Vec<ground::Shore>,
}

struct MapView {
    centre: Vec2,
    zoom: f32,
}

impl Default for MapView {
    fn default() -> Self {
        Self {
            centre: Vec2::ZERO,
            zoom: 1.0,
        }
    }
}

impl MapView {
    fn projection(&self, rect: Rect, world: f32) -> Projection {
        Projection::new(rect, self.centre, self.span(world), 0.0)
    }

    /// How many metres one sees across the shorter side of the window.
    fn span(&self, world: f32) -> f32 {
        world / self.zoom
    }

    fn constrain(&mut self, world: f32) {
        // At full extent the whole world fits. At street level allow the
        // coast to reach the middle, but never lose sight of the world.
        let limit = Vec2::splat(0.5 * world * (1.0 - self.zoom.recip()));
        self.centre = self.centre.clamp(-limit, limit);
    }

    fn zoom_by(&mut self, factor: f32, anchor: Vec2, world: f32) {
        let before = self.zoom;
        self.zoom = (before * factor).clamp(1.0, (world / 64.0).max(1.0));
        self.centre = anchor + (self.centre - anchor) * (before / self.zoom);
        self.constrain(world);
    }

    fn zoom_in(&mut self, player: Vec2, world: f32) {
        // With no cursor anchor, start at the player, then respect any pan.
        if self.zoom == 1.0 {
            self.centre = player;
        }
        self.zoom_by(2.0, self.centre, world);
    }

    fn locate(&mut self, player: Vec2, world: f32) {
        self.zoom = self.zoom.max(world / 235.0);
        self.centre = player;
        self.constrain(world);
    }

    /// The streets around the player.
    fn around(&mut self, player: Vec2, world: f32) {
        self.zoom = (world / AROUND).clamp(1.0, (world / 64.0).max(1.0));
        self.centre = player;
        self.constrain(world);
    }

    /// The same with a controller. What is in the middle of the picture stays there while it comes closer.
    fn steer(&mut self, wants: &pad::Chart, world: f32, player: Vec2, seconds: f32) {
        self.centre += wants.pans * PANS * self.span(world) * seconds;
        self.constrain(world);
        if wants.zooms != 0.0 {
            self.zoom_by((ZOOMS * wants.zooms * seconds).exp(), self.centre, world);
        }
        if wants.finds {
            self.locate(player, world);
        }
    }

    fn navigate(&mut self, ui: &Ui, rect: Rect, world: f32, player: Vec2) -> Option<Vec2> {
        let canvas = ui.interact(rect, ui.scope_id().with("atlas"), Sense::click_and_drag());
        let click = canvas
            .clicked()
            .then(|| canvas.interact_pointer_pos())
            .flatten();
        let drag = canvas.drag_delta();
        if self.zoom > 1.0 {
            let dragging = canvas.dragged();
            canvas.on_hover_cursor(if dragging {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            });
        }
        if ui.ctx().current_pass_index() != 0 {
            return None;
        }
        let map = self.projection(rect, world);
        self.centre -= Vec2::new(drag.x, drag.y) / map.scale;
        self.constrain(world);
        if pressed(ui, Key::Num0) {
            *self = Self::default();
        } else if pressed(ui, Key::Home) {
            self.locate(player, world);
        } else if pressed(ui, Key::Plus) || pressed(ui, Key::Equals) {
            self.zoom_in(player, world);
        } else if pressed(ui, Key::Minus) {
            self.zoom_by(0.5, self.centre, world);
        }
        ui.input(|input| {
            // egui separates pinch / command-scroll from ordinary wheel motion.
            let factor = input.zoom_delta() * (input.smooth_scroll_delta().y * 0.006).exp();
            if factor != 1.0 {
                let at = input.pointer.hover_pos().unwrap_or(rect.center());
                let offset = at - rect.center();
                let anchor = self.centre + Vec2::new(offset.x, offset.y) / map.scale;
                self.zoom_by(factor, anchor, world);
            }
        });
        click
            .map(|at| {
                let p = at - rect.center();
                map.centre + Vec2::new(p.x, p.y) / map.scale
            })
            .filter(|p| p.abs().max_element() <= world * 0.5)
    }
}

/// A key goes down for the full map, and not for a word that he types over it.
fn pressed(ui: &Ui, key: Key) -> bool {
    !ui.ctx().egui_wants_keyboard_input() && ui.input(|it| it.key_pressed(key))
}

/// How the ground lies on a map: seen from straight above, or leaning back like
/// a table that one sits at.
struct Projection {
    rect: Rect,
    centre: Vec2,
    // Points per metre at `centre`, and the rotation from world to map coordinates.
    scale: f32,
    rotation: Vec2,
    radius: f32,
    /// Where `centre` lies.
    anchor: Pos2,
    /// How much a leaning map is foreshortened from front to back, and how fast
    /// things get smaller with every point further ahead.
    squash: f32,
    shrink: f32,
    inks: &'static Inks,
    /// How large letters, signs and thin lines are beside those on the large map.
    fine: f32,
}

impl Projection {
    fn new(rect: Rect, centre: Vec2, span: f32, heading: f32) -> Self {
        let scale = rect.width().min(rect.height()) / span;
        Self {
            rect,
            centre,
            scale,
            rotation: Vec2::from_angle(-heading),
            // The circumscribed circle includes the corners at every angle.
            radius: 0.5 * rect.size().length() / scale,
            anchor: rect.center(),
            squash: 1.0,
            shrink: 0.0,
            inks: &DUSK,
            fine: 1.0,
        }
    }

    fn drawn_with(self, inks: &'static Inks, fine: f32) -> Self {
        Self { inks, fine, ..self }
    }

    /// The same ground seen from above and behind `centre`, which sits low in
    /// the picture, so that more of what lies ahead is in it.
    fn lean(mut self) -> Self {
        let (sin, cos) = TILT.to_radians().sin_cos();
        self.anchor = pos2(self.rect.center().x, self.rect.top() + 0.72 * self.rect.height());
        self.squash = sin;
        self.shrink = cos / (1.05 * self.rect.height());
        let corners = [self.rect.left_top(), self.rect.right_top(), self.rect.left_bottom(), self.rect.right_bottom()];
        self.radius = corners.map(|at| self.ground(at).distance(self.centre)).into_iter().fold(0.0, f32::max);
        self
    }

    /// How close one looks: points for every metre, as on the large map.
    fn close(&self) -> f32 {
        self.scale / self.fine
    }

    fn tilted(&self) -> bool {
        self.shrink > 0.0
    }

    /// How far ahead of `centre` a place is, in points, and how much smaller it
    /// looks for that. What is behind the eye stays far below the picture.
    fn ahead(&self, local: Vec2) -> (f32, f32) {
        let ahead = (-local.y).max(-0.6 / self.shrink);
        (ahead, 1.0 + ahead * self.shrink)
    }

    /// Where something on the ground beside `centre` is drawn: `offset` is in
    /// points, as it would be seen from straight above.
    fn lay(&self, offset: egui::Vec2) -> Pos2 {
        let (ahead, small) = self.ahead(Vec2::new(offset.x, offset.y));
        self.anchor + vec2(offset.x, -ahead * self.squash) / small
    }

    /// How high a thing that lies on the map at `at` looks, beside its width.
    /// Far off it would be only a sliver, so it is never quite as flat as that.
    fn flat(&self, at: Pos2) -> f32 {
        if self.tilted() { (self.squash * self.depth(self.ground(at))).clamp(0.62, 0.9) } else { 1.0 }
    }

    fn at(&self, point: Vec2) -> Pos2 {
        let local = self.rotation.rotate(point - self.centre) * self.scale;
        self.lay(vec2(local.x, local.y))
    }

    /// How large things at a place look, beside those at `centre`.
    fn depth(&self, point: Vec2) -> f32 {
        1.0 / self.ahead(self.rotation.rotate(point - self.centre) * self.scale).1
    }

    /// The place on the ground that is drawn at `at`.
    fn ground(&self, at: Pos2) -> Vec2 {
        let out = at - self.anchor;
        let up = -out.y;
        let ahead = up / (self.squash - self.shrink * up).max(0.05 * self.squash);
        let local = Vec2::new(out.x * (1.0 + ahead * self.shrink), -ahead);
        self.centre + Vec2::new(self.rotation.x, -self.rotation.y).rotate(local) / self.scale
    }

    /// Where a sign for `point` goes on a small map: on it, or, if it is out of
    /// `room`, at the edge of that in its direction.
    fn held(&self, point: Vec2, room: Rect) -> Pos2 {
        let at = self.at(point);
        if room.contains(at) {
            return at;
        }
        // What is far behind has no place in the picture, only a direction.
        let toward = if self.depth(point) < 1.5 {
            at - self.anchor
        } else {
            let local = self.rotation.rotate(point - self.centre);
            vec2(local.x, local.y * self.squash)
        };
        to_edge(self.anchor, toward, room)
    }

    fn visible(&self, point: Vec2, extent: f32) -> bool {
        self.centre.distance_squared(point) <= (self.radius + extent).powi(2)
    }

    /// The part of a straight line on the ground that may be in the picture. What lies behind the eye that looks at a
    /// leaning map has no place in it, and a line there would lead somewhere else.
    fn clip(&self, from: Vec2, to: Vec2) -> Option<[Vec2; 2]> {
        let (way, off) = (to - from, from - self.centre);
        let (long, along) = (way.length_squared(), way.dot(off));
        let within = along * along - long * (off.length_squared() - self.radius.powi(2));
        if long < 1e-6 || within <= 0.0 {
            return None;
        }
        let (mut first, mut last) = (((-along - within.sqrt()) / long).max(0.0), ((-along + within.sqrt()) / long).min(1.0));
        if self.tilted() {
            // How far behind the middle of the map its ends are, and how far they may be at most.
            let behind = |it: Vec2| self.rotation.rotate(it - self.centre).y * self.scale;
            let (starts, grows, most) = (behind(from), behind(to) - behind(from), 0.55 / self.shrink);
            if grows.abs() > 1e-6 {
                let edge = (most - starts) / grows;
                (first, last) = if grows > 0.0 { (first, last.min(edge)) } else { (first.max(edge), last) };
            } else if starts > most {
                return None;
            }
        }
        (first < last).then(|| [from + way * first, from + way * last])
    }

    /// The picture of the whole world, as far as it is in view: in small squares
    /// of the screen, so that a leaning map comes out right.
    fn terrain(&self, painter: &Painter, texture: &TextureHandle, world: f32) {
        const ACROSS: u32 = 24;
        const DOWN: u32 = 16;
        let mut mesh = egui::Mesh::with_texture(texture.id());
        for row in 0..=DOWN {
            for column in 0..=ACROSS {
                let share = vec2(column as f32 / ACROSS as f32, row as f32 / DOWN as f32);
                let pos = self.rect.min + share * self.rect.size();
                let place = self.ground(pos) / world + 0.5;
                mesh.vertices.push(Vertex { pos, uv: pos2(place.x, place.y), color: Color32::WHITE });
            }
        }
        for row in 0..DOWN {
            for column in 0..ACROSS {
                let first = row * (ACROSS + 1) + column;
                let below = first + ACROSS + 1;
                mesh.add_triangle(first, first + 1, below);
                mesh.add_triangle(first + 1, below + 1, below);
            }
        }
        painter.add(mesh);
    }
}

/// Where the way from `from` toward `toward` leaves `room`.
fn to_edge(from: Pos2, toward: egui::Vec2, room: Rect) -> Pos2 {
    let reach = |toward: f32, low: f32, high: f32, from: f32| {
        if toward > 0.0 {
            (high - from) / toward
        } else if toward < 0.0 {
            (low - from) / toward
        } else {
            f32::INFINITY
        }
    };
    let share = reach(toward.x, room.left(), room.right(), from.x).min(reach(toward.y, room.top(), room.bottom(), from.y));
    if share.is_finite() { from + toward * share.max(0.0) } else { from }
}

/// Something on the island that has a sign on the maps.
struct Place {
    kind: Kind,
    at: Vec2,
    name: String,
}

fn places(scene: &Scene, land: &Land) -> Vec<Place> {
    use BuildingKind::*;
    let place = |lot: &studio_town::Lot| {
        let kind = match lot.kind {
            GasStation => Kind::Fuel,
            NightClub | Merak => Kind::Club,
            Rental => Kind::Scooter,
            PickUp => Kind::Ride,
            MiniMart => Kind::Shop,
            ClothesShop => Kind::Clothes,
            FastFood => Kind::Food,
            FleaMarket => Kind::Market,
            Airport => Kind::Airport,
            Harbour => Kind::Harbour,
            Monument | Statue => Kind::Landmark,
            Temple | CliffTemple => Kind::Temple,
            _ => return None,
        };
        // What was placed by hand has a name of its own.
        let own = scene.buildings.iter().find(|it| it.id == lot.owner);
        let name = own.map_or_else(|| kind.label().into(), |it| it.name.clone());
        // The airport's sign stands on its terminal, not out on the airfield.
        let at = match lot.kind {
            Airport => lot.at(0.0, 30.0 * chart::airfield_scale(lot)),
            _ => lot.middle(),
        };
        Some(Place { kind, at, name })
    };
    let fish = land.settled.facts.iter().filter_map(|it| it.market).map(|it| Place { kind: Kind::Fish, at: it.xz(), name: Kind::Fish.label().into() });
    let surf = studio_play::surfing::spots(land).into_iter().map(|(at, name)| Place { kind: Kind::Surf, at, name: format!("{name} Surf Beach") });
    let races = studio_play::racing::spots(land).into_iter().map(|(at, name)| Place { kind: Kind::Race, at, name: format!("{name} Bike Race") });
    land.settled.lots.iter().filter_map(place).chain(fish).chain(surf).chain(races).collect()
}

/// Draws the land with all that is built on it, and returns what of its roads is in view.
fn lay(painter: &Painter, map: &Projection, ground: Option<&Drawn>, land: &Land) -> Vec<chart::Run> {
    let [r, g, b] = map.inks.earth.land.map(|it| it as u8);
    painter.rect_filled(map.rect, 0.0, if land.sea.is_some() { map.inks.water } else { Color32::from_rgb(r, g, b) });
    if let Some(drawn) = ground {
        map.terrain(painter, &drawn.textures[map.inks.ground], land.heights.size());
        chart::shore(painter, map, &drawn.shore);
    }
    chart::lots(painter, map, land);
    chart::roads(painter, map, land)
}

/// Where RydeGo can take somebody: everything that has a sign on the maps. What has no name of its
/// own is told from others like it by its street.
pub fn addresses(scene: &Scene, land: &Land) -> Vec<Address> {
    let address = |it: Place| {
        // Many of them have no name of their own.
        let name = if it.name == it.kind.label() {
            let street = land.roads.closest(it.at, 90.0).and_then(|at| street(scene, land, at));
            format!("{}, {}", it.name, street.unwrap_or_else(|| location(scene, land, it.at)))
        } else {
            it.name
        };
        Address { name, place: it.at }
    };
    let all = places(scene, land).into_iter();
    all.filter(|it| !matches!(it.kind, Kind::Scooter | Kind::Ride)).map(address).collect()
}

/// A click on a sign means the place that it stands for.
fn snap(places: &[Place], click: Vec2, scale: f32) -> Vec2 {
    places
        .iter()
        .filter(|it| scale >= it.kind.shown_from())
        .map(|it| it.at)
        .filter(|it| it.distance(click) * scale < 0.6 * SIGN)
        .min_by(|a, b| a.distance(click).total_cmp(&b.distance(click)))
        .unwrap_or(click)
}

struct Sign<'a> {
    kind: Kind,
    at: Pos2,
    name: &'a str,
    /// Of the story: it has its name beside it, and is never left out.
    story: bool,
}

/// What of the small map signs can stand in: not on its frame or its name strip.
fn room(rect: Rect, margin: f32) -> Rect {
    Rect::from_min_max(rect.min + vec2(margin, margin), rect.max - vec2(margin, margin + 0.6 * STRIP))
}

/// The signs to draw, without those that would lie on top of more important ones. On the small map there is only what
/// really lies within it.
fn signs<'a>(places: &'a [Place], pins: &'a [Pin], map: &Projection, expanded: bool, size: f32) -> Vec<Sign<'a>> {
    let mut signs: Vec<Sign> = pins
        .iter()
        .map(|pin| {
            let kind = match pin.what {
                What::Goal => Kind::Mission,
                What::Scooters => Kind::Scooter,
                What::RydeGo => Kind::Ride,
                What::Dealer => Kind::Guns,
            };
            Sign { kind, at: map.at(pin.place), name: &pin.name, story: true }
        })
        // What is not on the small map yet is not on it: only the way leads there.
        .filter(|it| expanded || room(map.rect, 0.5 * size + 1.0).contains(it.at))
        .collect();
    // The story marks these itself.
    let told = |kind: Kind| {
        pins.iter().any(|pin| matches!((pin.what, kind), (What::Scooters, Kind::Scooter) | (What::RydeGo, Kind::Ride)))
    };
    let mut others: Vec<&Place> = places
        .iter()
        .filter(|it| !told(it.kind) && map.scale >= it.kind.shown_from() && map.visible(it.at, size / map.scale))
        .collect();
    others.sort_by_key(|it| it.kind);
    for place in others {
        let at = map.at(place.at);
        // Half a sign at the frame of the small map looks like a mistake.
        if !expanded && !room(map.rect, 0.5 * size + 1.0).contains(at) {
            continue;
        }
        if signs.iter().all(|it| it.at.distance(at) > 0.85 * size) {
            signs.push(Sign { kind: place.kind, at, name: &place.name, story: false });
        }
    }
    signs
}

impl Minimap {
    pub fn navigate_to(&mut self, pin: Vec2) {
        self.gps.set(pin);
    }

    pub fn toggle(&mut self) {
        self.expanded = !self.expanded;
        self.view = MapView::default();
        self.opened = self.expanded;
    }

    /// What he does with a controller, until the map is drawn next.
    pub fn steer(&mut self, chart: pad::Chart, leaving: f32) {
        self.pad = (chart, leaving);
    }

    /// Opens the full map for his mark, or shuts it again. With M he only looks at it.
    pub fn pick(&mut self, picks: bool) {
        if self.picks != picks {
            self.picks = picks;
            self.choice = choose::Choice::default();
            if self.expanded != picks {
                self.toggle();
            }
        }
    }

    /// Where he has clicked to put his mark, and what he has clicked on beside it.
    pub fn picked(&mut self) -> (Option<Vec2>, Option<Press>) {
        (self.choice.place.take(), self.choice.press.take())
    }

    /// How many metres the full map shows from top to bottom.
    pub fn span(&self, world: f32) -> f32 {
        self.view.span(world)
    }

    /// For pictures: the full map with all of the island.
    pub fn open_whole(&mut self) {
        self.expanded = true;
        self.view = MapView::default();
        self.opened = false;
    }

    /// Which squares of the world rice grows in, for the green of the fields.
    pub fn set_rice(&mut self, rice: Option<Rice>) {
        if rice.is_some() {
            self.rice = rice;
        }
    }

    /// Paints the ground for all maps, once that is known, and learns what has a sign on them.
    pub fn survey(&mut self, ctx: &egui::Context, scene: &Scene, land: &Land) {
        self.places.get_or_insert_with(|| places(scene, land));
        let rice = self.rice.is_some();
        if self.ground.as_ref().is_none_or(|it| rice && !it.rice) {
            let picture = ground::picture(land, scene, self.rice.as_ref());
            let texture = |it| ctx.load_texture("Play map", it, egui::TextureOptions::LINEAR);
            self.ground = Some(Drawn { rice, textures: picture.images.into_iter().map(texture).collect(), shore: picture.shore });
        }
    }

    /// Where he wants to go, if he has said so: his own mark on the map, or the last goal of the story.
    pub fn target(&self) -> Option<Vec2> {
        self.gps.target
    }

    /// The small map is there whenever something on it shows him where to go: a mark of his own, his
    /// work for RydeGo, whoever comes for him, the police, or what the story has put on it. Without any
    /// of that it only comes for a moment when he has `asked` for it.
    pub fn draw(
        &mut self,
        ui: &Ui,
        scene: &Scene,
        play: &studio_play::Play,
        status: Status,
        heading: f32,
        asked: bool,
    ) {
        let land = play.land();
        let whole = ui.max_rect();
        let world = land.heights.size();
        let police = play.wanted();
        // Nor is it there in the picture of the camera that films him on his way, unless he races.
        let leads = self.gps.target.is_some() || !play.pins().is_empty() || police.is_some();
        let wanted = asked || play.is_racing() || leads && !play.is_cinematic();
        let seconds = ui.input(|it| it.stable_dt).min(0.1);
        self.shown = (self.shown + if wanted { seconds } else { -seconds } / COMES).clamp(0.0, 1.0);
        let mut painter = ui.painter().clone();
        if !self.expanded {
            painter.multiply_opacity(self.shown);
        }
        let painter = &painter;
        self.survey(ui.ctx(), scene, land);
        let places: &[Place] = self.places.as_deref().unwrap_or_default();
        let map = if self.expanded {
            if std::mem::take(&mut self.opened) {
                self.view.around(status.place, world);
            }
            if let Some(click) = self.view.navigate(ui, whole, world, status.place) {
                let scale = self.view.projection(whole, world).scale;
                let place = snap(places, click, scale);
                if self.picks {
                    self.choice.place = Some(place);
                } else {
                    self.gps.set(place);
                }
            }
            let wants = std::mem::take(&mut self.pad.0);
            self.view.steer(&wants, world, status.place, seconds);
            if self.picks {
                let seconds = ui.input(|it| it.stable_dt).min(0.1);
                self.choice.follow(&mut self.view, whole, world, play.pocket.mark(), seconds);
            } else if wants.clears || pressed(ui, Key::Backspace) || ui.input(|i| i.pointer.secondary_clicked()) {
                self.gps = guidance::Gps::default();
            } else if wants.goes {
                let scale = self.view.projection(whole, world).scale;
                self.gps.set(snap(places, self.view.centre, scale));
            }
            if wants.folds || pressed(ui, Key::L) {
                self.legend_shut = !self.legend_shut;
            }
            self.view.projection(whole, world)
        } else {
            let outer = corner(whole);
            let rect = outer.shrink(FRAME);
            let shadow = Shadow { offset: [0, 4], blur: 18, spread: 0, color: Color32::from_black_alpha(120) };
            painter.add(shadow.as_shape(outer, ROUND + FRAME));
            painter.rect_filled(outer, ROUND + FRAME, FRAME_INK);
            let span = if status.driving { 270.0 } else { 160.0 };
            Projection::new(rect, status.place, span, heading).lean()
        };

        let chart = painter.with_clip_rect(map.rect);
        let runs = lay(&chart, &map, self.ground.as_ref(), land);
        let clock = ui.input(|it| it.time) as f32;
        if let Some(police) = &police {
            patrols::circle(&chart, &map, police, clock);
        }

        let pins = play.pins();
        // It shows the way there once. Afterwards the player may choose another one.
        let goal = pins.iter().find(|it| it.what == What::Goal).map(|it| it.place);
        if self.goal != goal {
            // The way to the last goal of the story is over with it.
            if self.gps.target == self.goal {
                self.gps = guidance::Gps::default();
            }
            self.goal = goal;
            goal.into_iter().for_each(|it| self.gps.set(it));
        }
        // The way to his mark is the only one that counts while he looks for a place for it.
        let race = play.race_way();
        let advice = self.gps.follow(ui.ctx(), scene, play).filter(|_| !self.picks && race.is_none());
        if self.picks {
            self.choice.way(&chart, &map, play);
        } else if let Some(line) = &race {
            // There is only one way as long as he races.
            guidance::way(&chart, &map, line);
        } else {
            self.gps.route(&chart, &map, status.place);
        }

        let player = map.at(status.place);
        let rotation = if self.expanded { 0.0 } else { heading };
        let size = if self.expanded { SIGN } else { SMALL_SIGN };
        let signs = signs(places, &pins, &map, self.expanded, size);
        // Names of the story's places stand beside their signs.
        let mut told = Vec::new();
        if self.expanded {
            let mut taken = covered(whole, super::task(play).is_some());
            if self.picks {
                let mark = map.at(play.pocket.mark());
                taken.extend([choose::area(whole), Rect::from_center_size(mark - vec2(0.0, 27.0), vec2(46.0, 66.0))]);
            }
            taken.extend(signs.iter().map(|it| Rect::from_center_size(it.at, vec2(size, size))));
            taken.push(Rect::from_center_size(player, vec2(28.0, 28.0)));
            for sign in signs.iter().filter(|it| it.story) {
                let galley = painter.layout_no_wrap(sign.name.to_owned(), FontId::proportional(13.0), INK);
                let label = Rect::from_min_size(sign.at + vec2(0.5 * size + 5.0, -0.5 * galley.size().y), galley.size());
                taken.push(label);
                told.push((galley, label.center()));
            }
            chart::towns(&chart, &map, scene, &mut taken);
            chart::names(&chart, &map, scene, land, &runs, &mut taken);
        }
        // The important ones last, so that they lie on top.
        for sign in signs.iter().rev() {
            let larger = if sign.kind == Kind::Mission { 3.0 } else { 0.0 };
            self.icons.borrow_mut().draw(&chart, sign.kind, sign.at, size + larger, map.flat(sign.at));
        }
        for (galley, middle) in told {
            chart::lettering(&chart, galley, middle, 0.0, [INK, DUSK.halo]);
        }
        // Where the player wants to go. The goal of the story has its own sign.
        if let Some(target) = self.gps.target.filter(|&it| Some(it) != goal && !self.picks) {
            let at = map.at(target);
            // A pin stands on its tip, so it needs room above. As long as it is not on the small map the way that
            // leads there is enough.
            let mut free = room(map.rect, 10.0);
            free.min.y += 15.0;
            if self.expanded || free.contains(at) {
                self.icons.borrow_mut().draw(&chart, Kind::Destination, at, size + 3.0, map.flat(at));
            }
        }
        patrols::dots(&chart, &map, play, clock);
        racers(&chart, &map, play);
        // On the leaning map the player's mark lies flat on it, as the signs do.
        if self.expanded {
            marker(&chart, status.heading - rotation, 1.0, |offset| player + offset);
        } else {
            marker(&chart, status.heading - rotation, 1.15, |offset| map.lay(offset));
        }

        if self.picks {
            self.choice.mark(&chart, &map, play, clock);
        }

        let name = location(scene, land, status.place);
        if self.expanded {
            let mut kinds: Vec<Kind> = places
                .iter()
                .map(|it| it.kind)
                .chain(signs.iter().map(|it| it.kind))
                .chain([Kind::Destination])
                .collect();
            kinds.sort();
            kinds.dedup();
            let corner = whole.left_bottom() + vec2(14.0, -52.0);
            let legend = legend::draw(ui, corner, &mut self.icons.borrow_mut(), &kinds, police.is_some(), &mut self.legend_shut);
            // The name of what the pointer is on, or what lies in the middle for whoever has a controller.
            let cross = (hands() != Hands::Keys && !self.picks).then(|| whole.center());
            if let Some(at) = cross {
                crosshair(painter, at);
            }
            let pointer = cross.or_else(|| ui.input(|i| i.pointer.hover_pos()).filter(|&at| !legend.contains(at)));
            if let Some(sign) = pointer.and_then(|at| signs.iter().find(|it| !it.story && it.at.distance(at) < 0.6 * size)) {
                let galley = painter.layout_no_wrap(sign.name.to_owned(), FontId::proportional(13.0), INK);
                let tip = Rect::from_center_size(sign.at - vec2(0.0, size + 6.0), galley.size() + vec2(18.0, 10.0));
                card(painter, tip, 8.0);
                painter.galley(tip.center() - 0.5 * galley.size(), galley, INK);
            }
            self.controls(ui, whole, &name, status.place, world);
            if self.picks {
                self.choice.card(ui, whole, play, clock);
            }
            scale_bar(painter, &map);
            north(painter, map.rect.right_top() + vec2(-126.0, 31.0));
        } else {
            let bar = Rect::from_min_max(pos2(map.rect.left(), map.rect.bottom() - STRIP), map.rect.max);
            painter.rect_filled(bar, 0.0, Color32::from_rgba_unmultiplied(14, 18, 26, 205));
            round_corners(painter, map.rect, ROUND, FRAME_INK);
            painter.rect_stroke(map.rect.expand(FRAME), ROUND + FRAME, Stroke::new(1.2, RIM), StrokeKind::Inside);
            key(painter, bar.right_center() - vec2(15.0, 0.0));
            // How far it is to where the way leads, before the key.
            let mut end = bar.right() - 30.0;
            if let Some(left) = advice.as_ref().and_then(|it| it.left.as_deref()) {
                let at = pos2(end, bar.center().y);
                end = painter.text(at, Align2::RIGHT_CENTER, left, FontId::proportional(12.0), ACCENT).left() - 8.0;
            }
            caption(
                painter,
                Rect::from_min_max(bar.min + vec2(10.0, 0.0), pos2(end, bar.bottom())),
                name.replacen("Jalan ", "Jl. ", 1),
                11.5,
                INK,
            );
            // North, on the frame on its side.
            let toward = Vec2::from_angle(-heading).rotate(Vec2::new(0.0, -1.0));
            north(painter, to_edge(map.rect.center(), vec2(toward.x, toward.y), map.rect.expand(FRAME + 1.0)));
        }

        if let Some(advice) = advice {
            let panel = if self.expanded {
                Rect::from_min_size(whole.min + vec2(14.0, 58.0), vec2(268.0, 52.0))
            } else {
                Rect::from_min_size(map.rect.min - vec2(FRAME, 66.0), vec2(map.rect.width() + 2.0 * FRAME, 50.0))
            };
            card(painter, panel, 12.0);
            let (top, bottom) = panel.shrink2(vec2(12.0, 5.0)).split_top_bottom_at_fraction(0.55);
            caption(painter, top, advice.title, 14.0, INK);
            caption(painter, bottom, advice.detail, 12.0, GREY);
            // The small map has the distance in its own corner.
            if self.expanded && let Some(left) = advice.left {
                painter.text(panel.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, left, FontId::proportional(14.0), ACCENT);
            }
            let clear = Rect::from_min_size(panel.right_top() + vec2(6.0, 0.0), vec2(60.0, 32.0));
            let points = hands() == Hands::Keys;
            if self.expanded && points && self.gps.target.is_some() && button(ui, clear, "Clear", 13.0) {
                self.gps = guidance::Gps::default();
            }
        }
    }

    fn controls(&mut self, ui: &Ui, rect: Rect, name: &str, player: Vec2, world: f32) {
        let painter = ui.painter();
        let inset = rect.shrink(14.0);
        let text = painter.layout_no_wrap(name.to_owned(), FontId::proportional(15.0), INK);
        let width = (text.size().x + 28.0).min((inset.width() - 136.0).max(44.0));
        let title = Rect::from_min_size(inset.left_top(), vec2(width, 36.0));
        card(painter, title, 10.0);
        caption(
            painter,
            title.shrink2(vec2(13.0, 0.0)),
            name.to_owned(),
            15.0,
            INK,
        );
        let close = Rect::from_min_size(inset.right_top() - vec2(87.0, 0.0), vec2(87.0, 34.0));
        let clicked = button(ui, close, "Close", 13.0);
        key(painter, close.right_center() - vec2(16.0, 0.0));
        if clicked && self.picks {
            self.choice.press = Some(Press::Back);
        } else if clicked {
            self.toggle();
        }
        let mut edge = inset.right_bottom();
        // Without a pointer nobody can press these.
        let points = hands() == Hands::Keys;
        for (label, width, font) in [
            ("+", 36.0, 22.0),
            ("−", 36.0, 22.0),
            ("Locate", 66.0, 13.0),
            ("Fit", 44.0, 13.0),
        ]
        .into_iter()
        .filter(|_| points)
        {
            let area = Rect::from_min_size(edge - vec2(width, 36.0), vec2(width, 36.0));
            if button(ui, area, label, font) {
                match label {
                    "+" => self.view.zoom_in(player, world),
                    "−" => self.view.zoom_by(0.5, self.view.centre, world),
                    "Locate" => self.view.locate(player, world),
                    _ => self.view = MapView::default(),
                }
            }
            edge.x -= width + 4.0;
        }
        if let Some(area) = hint_area(rect) {
            card(painter, area, 9.0);
            let words = match (points, self.picks) {
                (true, true) => "[Click] or [Arrow keys] move the mark   [Scroll] zoom   [Drag] pan",
                (true, false) => "[Click] route   [Right-click] clear   [Scroll] zoom   [Drag] pan",
                (false, true) => "[Arrow keys] move the mark   [Mouse] pan   [|LT] [|RT] zoom",
                (false, false) => "[|A] route   [|X] clear   [|Y] locate   [|RB] legend   [|LT] [|RT] zoom",
            };
            hint::centred(painter, area.center(), hint::keyed(words, &FontId::proportional(12.0), GREY));
        }
        // Leaving Play takes a while, so that nobody does it by accident.
        if self.pad.1 > 0.0 {
            let area = Rect::from_center_size(inset.center_bottom() - vec2(20.0, 62.0), vec2(236.0, 34.0));
            card(painter, area, 9.0);
            hint::centred(painter, area.center() - vec2(0.0, 1.0), hint::keyed("Hold [View] to leave Play", &FontId::proportional(13.0), INK));
            let line = Rect::from_min_size(area.left_bottom() + vec2(10.0, -5.0), vec2(self.pad.1 * (area.width() - 20.0), 2.0));
            painter.rect_filled(line, 1.0, ACCENT);
        }
    }
}

/// The others in a race, each in the colour of their bike. On the small map there are only those who are really that close.
fn racers(painter: &Painter, map: &Projection, play: &studio_play::Play) {
    let mut free = room(map.rect, RACER + 1.0);
    free.max.y -= 0.4 * STRIP;
    for (place, [r, g, b]) in play.race_dots() {
        let at = map.at(place);
        if !map.tilted() || free.contains(at) {
            patrols::face(painter, at, if map.tilted() { RACER } else { 1.3 * RACER }, Color32::from_rgb(r, g, b));
        }
    }
}

/// Where the small map is, with its frame.
pub fn corner(whole: Rect) -> Rect {
    let available = whole.width().min(whole.height());
    let high = (available * 0.22).clamp(96.0, 170.0).min(available * 0.36);
    let size = vec2((1.65 * high).min(whole.width() - 2.0 * ASIDE), high) + egui::Vec2::splat(2.0 * FRAME);
    Rect::from_min_size(whole.left_bottom() + vec2(ASIDE, -ASIDE - size.y), size)
}

/// What a controller points with on the full map: always the middle of it.
fn crosshair(painter: &Painter, at: Pos2) {
    for (width, colour) in [(4.4, Color32::from_black_alpha(130)), (2.0, Color32::WHITE)] {
        for way in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
            painter.line_segment([at + 7.0 * way, at + 17.0 * way], Stroke::new(width, colour));
        }
        painter.circle_filled(at, 0.6 * width, colour);
    }
}

/// Where the hints of the full map go, if it is wide enough for them.
fn hint_area(rect: Rect) -> Option<Rect> {
    let inset = rect.shrink(14.0);
    (rect.width() > 850.0).then(|| Rect::from_center_size(inset.center_bottom() - vec2(20.0, 18.0), vec2(392.0, 30.0)))
}

/// What of the full map lies under its cards, where no name should go.
fn covered(whole: Rect, story: bool) -> Vec<Rect> {
    let inset = whole.shrink(14.0);
    let mut covered = vec![
        // The name of where one is, and the advice with its button below it.
        Rect::from_min_size(inset.left_top(), vec2(336.0, 100.0)),
        // North and the button that closes the map.
        Rect::from_min_size(inset.right_top() - vec2(128.0, 0.0), vec2(128.0, 36.0)),
        Rect::from_min_size(inset.right_bottom() - vec2(194.0, 36.0), vec2(194.0, 36.0)),
        // The legend.
        Rect::from_min_max(pos2(whole.left(), whole.bottom() - 356.0), pos2(whole.left() + 325.0, whole.bottom())),
    ];
    covered.extend(hint_area(whole));
    if story {
        // Where the story says what to do.
        covered.push(Rect::from_center_size(whole.center_top() + vec2(0.0, 36.0), vec2(480.0, 44.0)));
    }
    covered
}

/// A card of dark glass with a soft shadow.
fn card(painter: &Painter, rect: Rect, radius: f32) {
    let shadow = Shadow { offset: [0, 3], blur: 14, spread: 0, color: Color32::from_black_alpha(90) };
    painter.add(shadow.as_shape(rect, radius));
    painter.rect(rect, radius, PANEL, Stroke::new(1.0, RIM), StrokeKind::Inside);
}

/// Rounds the corners of the small map: what lies outside of a quarter circle is
/// painted over.
fn round_corners(painter: &Painter, rect: Rect, radius: f32, colour: Color32) {
    for (corner, inward) in [
        (rect.left_top(), vec2(1.0, 1.0)),
        (rect.right_top(), vec2(-1.0, 1.0)),
        (rect.right_bottom(), vec2(-1.0, -1.0)),
        (rect.left_bottom(), vec2(1.0, -1.0)),
    ] {
        let middle = corner + inward * radius;
        let arc: Vec<Pos2> = (0..=10)
            .map(|step| {
                let angle = step as f32 / 10.0 * std::f32::consts::FRAC_PI_2;
                middle - vec2(inward.x * angle.cos(), inward.y * angle.sin()) * radius
            })
            .collect();
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(corner, colour);
        arc.iter().for_each(|&at| mesh.colored_vertex(at, colour));
        for index in 1..arc.len() as u32 {
            mesh.add_triangle(0, index, index + 1);
        }
        painter.add(mesh);
        // A thin line over its round side smooths it.
        painter.add(Shape::line(arc, Stroke::new(1.0, colour)));
    }
}

fn button(ui: &Ui, rect: Rect, text: &str, size: f32) -> bool {
    let response = ui
        .interact(rect, ui.scope_id().with(text), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    card(ui.painter(), rect, 9.0);
    if response.hovered() {
        ui.painter().rect(rect, 9.0, HOVER, Stroke::new(1.0, RIM), StrokeKind::Inside);
    }
    let at = if text == "Close" {
        rect.center() - vec2(10.0, 0.0)
    } else {
        rect.center()
    };
    ui.painter().text(
        at,
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(size),
        // The signs for zooming are in the colour of what one can press.
        if size > 20.0 { ACCENT } else { INK },
    );
    response.clicked()
}

fn caption(painter: &Painter, rect: Rect, text: String, size: f32, ink: Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text, FontId::proportional(size), ink);
    job.wrap.max_width = rect.width().max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let name = painter.layout_job(job);
    painter.galley(
        rect.left_center() - vec2(0.0, name.size().y * 0.5),
        name,
        ink,
    );
}

/// The key that opens the full map, and shuts it.
fn key(painter: &Painter, at: Pos2) {
    hint::centred(painter, at, hint::keyed("[M]", &FontId::proportional(13.0), INK));
}

/// Only on the full map: what a length on it stands for.
fn scale_bar(painter: &Painter, map: &Projection) {
    let metres = 84.0 / map.scale;
    let unit = 10.0_f32.powf(metres.log10().floor());
    let distance = unit
        * if metres >= unit * 5.0 {
            5.0
        } else if metres >= unit * 2.0 {
            2.0
        } else {
            1.0
        };
    let label = if distance >= 1000.0 {
        format!("{:.0} km", distance / 1000.0)
    } else {
        format!("{distance:.0} m")
    };
    let left = map.rect.left_bottom() + vec2(16.0, -16.0);
    let right = left + vec2(distance * map.scale, 0.0);
    for stroke in [Stroke::new(3.8, FRAME_INK), Stroke::new(1.4, INK)] {
        painter.line_segment([left, right], stroke);
        for end in [left, right] {
            painter.line_segment([end, end - vec2(0.0, 4.0)], stroke);
        }
    }
    let galley = painter.layout_no_wrap(label, FontId::proportional(10.0), INK);
    let middle = right + vec2(6.0 + 0.5 * galley.size().x, -2.0);
    chart::lettering(painter, galley, middle, 0.0, [INK, DUSK.halo]);
}

/// An N on a dark disc.
fn north(painter: &Painter, at: Pos2) {
    painter.circle_filled(at + vec2(0.0, 1.5), 10.5, Color32::from_black_alpha(80));
    painter.circle(at, 9.5, FRAME_INK, Stroke::new(1.2, ACCENT));
    painter.text(at, Align2::CENTER_CENTER, "N", FontId::proportional(11.0), INK);
}

/// The player: a white arrow on a dark disc, pointing where they face. `lies`
/// says where a point that far from them is drawn: just there on a flat map,
/// foreshortened on the leaning one.
fn marker(painter: &Painter, heading: f32, scale: f32, lies: impl Fn(egui::Vec2) -> Pos2) {
    let ahead = vec2(heading.sin(), -heading.cos()) * scale;
    let side = vec2(-ahead.y, ahead.x);
    let disc = |radius: f32, lower: f32| -> Vec<Pos2> {
        (0..40)
            .map(|step| {
                let angle = step as f32 / 40.0 * std::f32::consts::TAU;
                lies(vec2(angle.cos(), angle.sin()) * radius * scale) + vec2(0.0, lower)
            })
            .collect()
    };
    painter.add(Shape::convex_polygon(disc(12.0, 1.5), Color32::from_black_alpha(90), Stroke::NONE));
    painter.add(Shape::convex_polygon(disc(10.5, 0.0), FRAME_INK, Stroke::new(1.6 * scale, ACCENT)));
    let nose = ahead * 7.4;
    let notch = -ahead * 1.4;
    let back = -ahead * 5.0;
    for wing in [[nose, back + side * 5.6, notch], [nose, notch, back - side * 5.6]] {
        painter.add(Shape::convex_polygon(wing.map(&lies).to_vec(), INK, Stroke::NONE));
    }
}

/// The street that somebody is in.
fn street(scene: &Scene, land: &Land, at: Vec2) -> Option<String> {
    let near = land.roads.at(at)?;
    let way = &land.roads.ways[near.way];
    if way.path || way.river || near.edge >= 12.0 {
        return None;
    }
    scene.roads.iter().find(|it| it.id == way.id).map(|it| it.name.clone())
}

fn location(scene: &Scene, land: &Land, at: Vec2) -> String {
    if let Some(street) = street(scene, land, at) {
        return street;
    }
    scene
        .towns
        .iter()
        .filter(|t| t.visible && at.distance(t.centre) < t.radius)
        .min_by(|a, b| a.radius.total_cmp(&b.radius))
        .map_or_else(
            || format!("X {:.0}  Z {:.0}", at.x, at.y),
            |t| t.name.clone(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_direction_is_up_on_the_hud() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(180.0, 180.0));
        let centre = Vec2::new(-34.0, 114.0);
        let east = Projection::new(rect, centre, 180.0, std::f32::consts::FRAC_PI_2);
        assert_eq!(east.at(centre), rect.center());
        assert!(east.at(centre + 90.0 * Vec2::X).distance(rect.center_top()) < 0.001);
        assert!(
            east.at(centre - 90.0 * Vec2::Y)
                .distance(rect.left_center())
                < 0.001
        );
        let diagonal = Projection::new(rect, centre, 180.0, std::f32::consts::FRAC_PI_4);
        assert!(diagonal.visible(centre + 120.0 * Vec2::X, 0.0));
    }

    #[test]
    fn the_small_map_sees_far_ahead_and_small() {
        let rect = Rect::from_min_size(pos2(20.0, 500.0), vec2(264.0, 160.0));
        let centre = Vec2::new(-900.0, 1450.0);
        let map = Projection::new(rect, centre, 160.0, 0.6).lean();
        assert!(map.tilted());
        assert!(map.at(centre).distance(map.anchor) < 0.001);
        // Every point of the picture and the ground belong to each other.
        for at in [rect.left_top(), rect.center(), rect.right_bottom(), rect.center_top()] {
            assert!(map.at(map.ground(at)).distance(at) < 0.01);
            assert!(map.visible(map.ground(at), 0.001));
        }
        let far = map.ground(rect.center_top());
        assert!(map.depth(far) < 0.6);
        assert!(far.distance(centre) > 3.0 * map.ground(rect.center_bottom()).distance(centre));
        // What lies on it is foreshortened as it is, and the more the further off.
        let forward = Vec2::new(0.6_f32.sin(), -0.6_f32.cos());
        assert!(map.lay(vec2(0.0, -30.0)).distance(map.at(centre + 30.0 / map.scale * forward)) < 0.001);
        assert!((map.flat(map.anchor) - TILT.to_radians().sin()).abs() < 0.001);
        assert!(map.flat(rect.center_top()) < map.flat(map.anchor));
        // Straight ahead is up, and what is far off is held at the edge.
        let ahead = centre + 2000.0 * Vec2::new(0.6_f32.sin(), -0.6_f32.cos());
        let room = rect.shrink(10.0);
        assert!(map.held(ahead, room).distance(pos2(rect.center().x, room.top())) < 0.1);
        let behind = map.held(2.0 * centre - ahead, room);
        assert!(behind.distance(pos2(rect.center().x, room.bottom())) < 0.1);
    }

    #[test]
    fn a_line_to_somewhere_far_away_points_there() {
        let rect = Rect::from_min_size(pos2(20.0, 500.0), vec2(264.0, 160.0));
        let map = Projection::new(rect, Vec2::ZERO, 160.0, 0.0).lean();
        for step in 0..24 {
            let way = Vec2::from_angle(std::f32::consts::TAU * step as f32 / 24.0);
            let [from, to] = map.clip(Vec2::ZERO, way * 3000.0).unwrap().map(|it| map.at(it));
            assert!(from.distance(map.anchor) < 0.01);
            // It leaves the picture where the place itself would, were it closer.
            let near = map.at(way * 20.0) - from;
            assert!((to - from).normalized().dot(near.normalized()) > 0.999, "{way}");
            assert!(!rect.shrink(1.0).contains(to), "{way}: it ends at {to:?}");
        }
        // Nothing of a line that passes far behind him, or somewhere else.
        assert_eq!(map.clip(Vec2::new(-4000.0, 900.0), Vec2::new(4000.0, 900.0)), None);
        assert_eq!(map.clip(Vec2::new(5000.0, 0.0), Vec2::new(5000.0, 900.0)), None);
    }

    #[test]
    fn zoom_keeps_the_anchor_and_stops_at_street_and_world_scale() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
        let world = 8192.0;
        let point = Vec2::new(1234.0, -456.0);
        let mut view = MapView::default();
        let screen = view.projection(rect, world).at(point);
        view.zoom_by(4.0, point, world);
        assert!(view.projection(rect, world).at(point).distance(screen) < 0.001);
        view.zoom_by(100.0, point, world);
        assert_eq!(world / view.zoom, 64.0);
        view.locate(point, world);
        assert_eq!(view.projection(rect, world).at(point), rect.center());
        view.zoom_by(0.0001, point, world);
        assert_eq!(view.zoom, 1.0);
        assert_eq!(view.centre, Vec2::ZERO);
    }

    #[test]
    fn the_full_map_opens_around_the_player() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
        let player = Vec2::new(-900.0, 1450.0);
        let mut map = Minimap::default();
        map.toggle();
        assert!(map.opened);
        map.view.around(player, 8192.0);
        let seen = map.view.projection(rect, 8192.0);
        assert!(seen.at(player).distance(rect.center()) < 0.001);
        assert!((rect.height() / seen.scale - AROUND).abs() < 0.1);
        map.toggle();
        assert!(!map.opened);
    }

    #[test]
    fn signs_make_way_for_more_important_ones() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0));
        let map = Projection::new(rect, Vec2::ZERO, 200.0, 0.0);
        let place = |kind, x| Place { kind, at: Vec2::new(x, 0.0), name: String::new() };
        let places = [place(Kind::Shop, 5.0), place(Kind::Club, 0.0), place(Kind::Fuel, 60.0)];
        let pin = |what, x| Pin { place: Vec2::new(x, 0.0), what, name: String::new() };
        let kinds = |pins: &[Pin], expanded: bool| signs(&places, pins, &map, expanded, 19.0).iter().map(|it| it.kind).collect::<Vec<_>>();
        assert_eq!(kinds(&[pin(What::Goal, -70.0)], false), [Kind::Mission, Kind::Club, Kind::Fuel]);
        // Nothing waits at the edge of the small map that is further away, the story's goal least of all.
        for beyond in [-900.0, -101.0, -95.0] {
            assert_eq!(kinds(&[pin(What::Goal, beyond), pin(What::Dealer, -beyond)], false), [Kind::Club, Kind::Fuel], "{beyond}");
        }
        assert_eq!(kinds(&[pin(What::Goal, -900.0)], true)[0], Kind::Mission);
        // A click beside a sign takes its place.
        assert_eq!(snap(&places, Vec2::new(64.0, 3.0), 1.0), Vec2::new(60.0, 0.0));
        assert_eq!(snap(&places, Vec2::new(30.0, 40.0), 1.0), Vec2::new(30.0, 40.0));
    }

    #[test]
    fn map_accepts_wheel_pinch_drag_and_buttons() {
        use egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, TouchPhase};
        let mut map = Minimap::default();
        map.toggle();
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(900.0, 600.0));
        let player = Vec2::new(150.0, -250.0);
        let frame = |map: &mut Minimap, events| {
            let input = egui::RawInput {
                screen_rect: Some(rect),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                if let Some(pin) = map.view.navigate(ui, rect, 4096.0, player) {
                    map.navigate_to(pin);
                }
                map.controls(ui, rect, "Street", player, 4096.0);
            });
            output.textures_delta.clear();
        };
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let at = pos2(400.0, 300.0);
        frame(&mut map, vec![Event::PointerMoved(at)]);
        frame(
            &mut map,
            vec![Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, 10.0),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Unknown,
                modifiers: Modifiers::NONE,
            }],
        );
        let zoom = map.view.zoom;
        assert!(zoom > 1.0);
        frame(&mut map, vec![Event::Zoom(2.0)]);
        assert!(map.view.zoom > zoom);
        let before = map.view.centre;
        frame(&mut map, vec![button(at, true)]);
        let to = at + vec2(42.0, 30.0);
        frame(&mut map, vec![Event::PointerMoved(to)]);
        frame(&mut map, vec![button(to, false)]);
        assert!(map.view.centre.x < before.x && map.view.centre.y < before.y);
        let click = |map: &mut Minimap, at| {
            frame(map, vec![Event::PointerMoved(at), button(at, true)]);
            frame(map, vec![button(at, false)]);
        };
        assert!(map.gps.target.is_none(), "drag should only pan");
        click(&mut map, at);
        let pin = map.gps.target.unwrap();
        assert!(map.view.projection(rect, 4096.0).at(pin).distance(at) < 0.01);
        click(&mut map, pos2(770.0, 568.0));
        assert_eq!(map.gps.target, Some(pin));
        assert_eq!(map.view.centre, player);
        click(&mut map, pos2(710.0, 568.0));
        assert_eq!(map.view.zoom, 1.0);
        click(&mut map, pos2(868.0, 568.0));
        assert_eq!(map.view.zoom, 2.0);
        assert_eq!(map.view.centre, player);
        click(&mut map, pos2(828.0, 568.0));
        assert_eq!(map.view.zoom, 1.0);
        click(&mut map, pos2(860.0, 32.0));
        assert!(!map.expanded);
    }

    #[test]
    fn north_is_up_and_the_player_stays_centred() {
        let map = Projection::new(
            Rect::from_min_size(pos2(30.0, 80.0), vec2(180.0, 180.0)),
            Vec2::new(-640.0, 1040.0),
            360.0,
            0.0,
        );
        assert_eq!(map.at(map.centre), map.rect.center());
        assert_eq!(
            map.at(map.centre + Vec2::new(180.0, -180.0)),
            map.rect.right_top()
        );
        assert_eq!(
            map.at(map.centre + Vec2::new(-180.0, 180.0)),
            map.rect.left_bottom()
        );
    }
}
