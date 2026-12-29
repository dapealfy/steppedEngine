//! How he holds his phone, and what its camera sees while the player looks through it.

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use studio_assets::acts::{Act, Acts};
use studio_core::Lamp;
use studio_town::Mesh;

use super::Pocket;
use crate::body::Holding;
use crate::follow::{View, look_way};
use crate::math::{approach, heading_of, smoothing, way_of};
use crate::person::{RUN, WALK};
use crate::phone::ZOOMS;
use crate::story::{Model, glow_of, model};
use crate::{Controls, Mover, Play};

/// Half the height of a picture that is held sideways, for a lens with zoom 1, of the camera at
/// its back and of the one above its glass.
const SENSORS: [f32; 2] = [0.499, 0.564];
/// Seconds after which the player looks through it, and in which his arm is stretched out.
const OPENS: f32 = 0.18;
const REACHES: f32 = 0.35;
/// So far from his eyes he holds it for a picture of himself, in metres, and so far to his right
/// and at least and at most above them, in radians.
const ARM: f32 = 0.60;
const ASIDE: f32 = 0.33;
const ABOVE: [f32; 2] = [-0.22, 0.75];
/// So far from his eyes he holds it in a car, whose windscreen is close, and so far to the middle
/// of the car and above them. On a scooter it is as on his feet.
const INSIDE: (f32, f32, f32) = (0.47, 0.72, 0.03);
/// His arm is not that long, and his hand would be in the picture. So it is closer to him than the
/// lens, below what that sees, and a little to his right, in metres.
const HAND: Vec3 = vec3(-0.06, -0.28, 0.16);
/// How fast the keys for left and right turn him while it looks at him, in radians a second.
const TURNS: f32 = 1.5;
/// Where he looks at it while he reads, in his own frame.
const READS: Vec3 = vec3(-0.07, 1.33, 0.34);
/// Its light at night, as far as he has it up.
const SEEN: f32 = 0.12;
/// Slower than that he stands, in metres a second.
const STILL: f32 = 0.15;
/// Seconds in which the camera comes to his own eyes once he takes it out, and goes back again.
const NEARS: f32 = 0.34;
/// Seconds in which he has lifted something heavy, or put it down.
const LIFTS: f32 = 0.35;

/// What its camera sees.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Finder {
    pub view: View,
    /// It looks at him from so many metres away.
    pub selfie: Option<f32>,
}

/// What he knows how to do with it.
#[derive(Clone)]
pub(super) struct Gestures {
    reads: Act,
}

/// How he holds it right now.
#[derive(Default)]
pub(super) struct Hand {
    gestures: Option<Gestures>,
    /// How he sits down somewhere, how he sits there, and how he gets up again.
    sits: Option<[Act; 3]>,
    /// Seconds that it has been out, that its camera has been on, and how far his arm is
    /// stretched out.
    since: f32,
    films: f32,
    stretched: f32,
    /// How far his arm swings with it, because he runs.
    swings: f32,
    /// The zoom that the lens has reached.
    lens: f32,
    /// How far the camera has come to his own eyes, because he has it out.
    nears: f32,
    /// He looks at it, and shows it a smile, until it is away.
    watched: bool,
    smiles: bool,
    model: Option<Model>,
    before: Option<Mat4>,
    /// Between his eyes as he was drawn last, in his own frame, and the same without how his head
    /// goes to and fro.
    eyes: Option<Vec3>,
    face: Vec3,
    glow: Option<Lamp>,
}

impl Pocket {
    /// Lets him hold it as he does in the films.
    pub fn teach(&mut self, acts: &Acts) {
        self.hand.gestures = acts.find("rafael", "read").map(|it| Gestures { reads: it.clone() });
        if let [Some(down), Some(rests), Some(up)] = ["sit_down", "sit", "stand_up"].map(|it| acts.find("rafael", it)) {
            self.hand.sits = Some([down.clone(), rests.clone(), up.clone()]);
        }
    }

    /// How he sits down on something, how he sits there, and how he gets up again.
    pub(crate) fn sits(&self) -> Option<[Act; 3]> {
        self.hand.sits.clone()
    }

    /// Between his eyes, in his own frame, and how far the camera has come to them. The player sees
    /// through them as long as he has it out: on his feet, at a wheel, on a saddle, and while
    /// somebody else drives him.
    pub(crate) fn nears(&self) -> Option<(Vec3, f32)> {
        (self.hand.nears > 0.0).then_some((self.hand.face, self.hand.nears))
    }

    /// The light of its glass.
    pub(crate) fn glow(&self) -> Option<Lamp> {
        self.hand.glow
    }

    /// Shows it in his hand, whose palm is there. `eyes` is between his eyes, in his own frame.
    pub(super) fn build_phone(&mut self, palm: Option<Mat4>, eyes: Option<Vec3>, mesh: &mut Mesh, movers: &mut Vec<Mover>) {
        let up = self.phone.up();
        self.hand.eyes = eyes;
        let Some(now) = palm.filter(|_| up > SEEN && self.hand.films <= 0.0 && self.hand.gestures.is_some()) else {
            (self.hand.before, self.hand.glow) = (None, None);
            return;
        };
        if self.hand.model.is_none() {
            self.hand.model = model("phone.home", 1.0);
        }
        let before = self.hand.before.replace(now).unwrap_or(now);
        if let Some(model) = &self.hand.model {
            model.show(mesh, now, before);
            let half = vec3(0.045, 0.085, 0.016);
            movers.push(Mover { now, before, low: -half, high: half });
        }
        self.hand.glow = glow_of("phone", now.transform_point3(0.10 * Vec3::Z), up);
    }
}

/// Where somebody has their eyes who stands there and looks that way, whatever their body does.
/// `eyes` is where they are in their own frame. No wall is closer to them than their chest is.
pub(crate) fn own_eyes(feet: Vec3, eyes: Vec3, heading: f32) -> Vec3 {
    feet + eyes.y * Vec3::Y + eyes.z.min(0.10) * way_of(heading)
}

impl Play {
    /// He holds it as its page wants it, and turns along with the player who looks through it.
    pub(super) fn hold_phone(&mut self, pocket: &mut Pocket, controls: &Controls, seconds: f32) {
        let (up, films) = (pocket.phone.up(), pocket.phone.films());
        let led = self.story.as_ref().is_some_and(|it| it.leads());
        let on_foot = self.driving.is_none() && self.boarding.is_none() && !self.is_aboard() && !self.is_down();
        // Also at the wheel, but there one does not see how he holds it.
        let turned = films && pocket.phone.selfie;
        let selfie = turned && on_foot;
        let aboard = if on_foot { None } else { self.eyes_aboard() };
        let seated = aboard.filter(|_| turned).map(|(eyes, turn, right)| {
            let (arm, aside, above) = if right == 0.0 { (ARM, -ASIDE, 0.06) } else { (INSIDE.0, INSIDE.1 * right, INSIDE.2) };
            (eyes + turn * (arm * vec3(aside.sin() * above.cos(), above.sin(), aside.cos() * above.cos())), eyes)
        });
        let hand = &mut pocket.hand;
        hand.since = if up > 0.0 { hand.since + seconds } else { 0.0 };
        hand.films = if films { hand.films + seconds } else { 0.0 };
        // At a wheel, on a saddle and behind or beside somebody who drives him it is the same.
        let sits = self.is_carried() || self.driving.is_some() && self.boarding.is_none();
        let near = f32::from((on_foot || sits) && pocket.phone.is_out());
        // The camera of a film is somewhere else in the next picture.
        hand.nears = if led || !(on_foot || sits) { 0.0 } else { approach(hand.nears, near, seconds / NEARS) };
        // Whoever looks through it holds it in front of them, too, so that it is there already when it
        // turns to him.
        hand.stretched = approach(hand.stretched, f32::from(films && on_foot), seconds / REACHES);
        // Nobody reads while they run.
        let runs = !films && self.person.velocity.xz().length() > 0.5 * (WALK + RUN);
        hand.swings = approach(hand.swings, f32::from(runs), seconds / REACHES);
        let zoom = ZOOMS[pocket.phone.zoom.min(ZOOMS.len() - 1)];
        hand.lens = if hand.films > seconds { hand.lens + (zoom - hand.lens) * smoothing(seconds, 0.07) } else { zoom };
        let rest = self.body.as_ref().map_or(vec3(0.0, 1.62, 0.09), |it| it.eyes_at_rest());
        // On a kerb he stands lower than that.
        let eyes = hand.eyes.filter(|it| it.distance(rest) < 0.5).unwrap_or(rest);
        // Nobody could read if the picture went up and down with each of his steps.
        let calm = hand.face != Vec3::ZERO && (hand.films > seconds || hand.nears > 0.0);
        hand.face = if calm { hand.face + (eyes - hand.face) * smoothing(seconds, 0.2) } else { eyes };
        let eyes = hand.face;
        // Its camera goes around his face as he looks up and down.
        let above = (0.10 - self.follow.aim.y).clamp(ABOVE[0], ABOVE[1]);
        let away = vec3(-ASIDE.sin() * above.cos(), above.sin(), ASIDE.cos() * above.cos());
        let held = eyes + ARM * away;
        let below = -Vec3::X.cross(-away).normalize_or(Vec3::Y);
        // A wide lens sees more of what is below.
        let lower = HAND.y * (1.0 / hand.lens.max(0.1)).clamp(1.0, 1.6);
        let palm = rest + held - eyes + HAND.x * Vec3::X - lower * below - HAND.z * away;
        // A little beside his face, so that one sees where he is.
        let looks = eyes + vec3(0.05, -0.05, 0.0) - held;
        let opens = hand.films > OPENS;
        if opens && selfie {
            self.follow.aim.x = (self.follow.aim.x + TURNS * controls.go.x * seconds).rem_euclid(TAU);
            self.person.face((self.follow.aim.x - (-looks.x).atan2(looks.z)).rem_euclid(TAU));
        } else if (opens || hand.nears > 0.5) && on_foot && controls.go == Vec2::ZERO && self.person.velocity.xz().length() < STILL {
            // Whoever walks meanwhile faces where they go, whatever they look at.
            self.person.face(self.follow.aim.x.rem_euclid(TAU));
        }
        if let Some(body) = &mut self.body {
            body.carries = approach(body.carries, f32::from(self.carrying && on_foot), seconds / LIFTS);
            let stretched = hand.stretched * hand.stretched * (3.0 - 2.0 * hand.stretched);
            body.phone = hand.gestures.as_ref().filter(|_| up > 0.0 && on_foot).map(|it| Holding {
                share: up,
                swings: hand.swings * hand.swings * (3.0 - 2.0 * hand.swings),
                reads: it.reads.at(hand.since),
                films: (stretched > 0.0).then_some((palm, stretched)),
            });
        }
        // As he is drawn in this frame.
        let (feet, facing) = self.person.shown(self.share());
        let frame = self.body.as_ref().map(|it| it.frame(feet, facing));
        let reads = up > 0.35 && on_foot && !films && hand.swings < 0.5;
        let place = frame.filter(|_| reads || selfie).map(|it| it.transform_point3(if selfie { held } else { READS }));
        let place = place.or(seated.map(|it| it.0));
        if place.is_some() || hand.watched {
            self.watch_with_eyes(place);
            if let Some(body) = &mut self.body {
                body.watches = place.filter(|_| selfie);
            }
            hand.watched = place.is_some();
        }
        if turned != hand.smiles || turned {
            hand.smiles = turned;
            let (smile, brows) = if turned { (0.62, 0.22) } else { (0.0, 0.0) };
            (self.expression.mien.smile, self.expression.mien.brows) = (smile, brows);
        }
        let lens = hand.lens;
        let finder = opens.then(|| {
            let fov = 2.0 * (SENSORS[usize::from(turned)] / lens).atan();
            if let Some((held, eyes)) = seated {
                let way = (eyes - 0.04 * Vec3::Y - held).normalize_or(Vec3::NEG_Z);
                return Some(View { eye: held, heading: heading_of(way), pitch: way.y.asin(), fov });
            }
            if let Some(frame) = frame.filter(|_| selfie) {
                let way = frame.transform_vector3(looks).normalize_or(Vec3::NEG_Z);
                return Some(View { eye: frame.transform_point3(held), heading: heading_of(way), pitch: way.y.asin(), fov });
            }
            if on_foot {
                // At his face, wherever the rest of him goes.
                let aim = self.follow.aim;
                return Some(View { eye: own_eyes(feet, eyes, aim.x), heading: aim.x, pitch: aim.y, fov });
            }
            let aim = vec2(self.follow.view().heading, self.follow.view().pitch + 0.12);
            let eyes = aboard.map(|it| it.0).or_else(|| Some(self.head()?.0))?;
            Some(View { eye: eyes + 0.12 * look_way(aim.x, aim.y), heading: aim.x, pitch: aim.y, fov })
        });
        let away = seated.map_or(ARM, |(held, eyes)| held.distance(eyes));
        let finder = finder.flatten().map(|view| Finder { view, selfie: turned.then_some(away) });
        let was = self.finder.map(|it| it.selfie.is_some());
        if was != finder.map(|it| it.selfie.is_some()) {
            self.cuts = true;
            if finder.is_none() && was == Some(true) && on_foot {
                // Behind him again.
                self.follow.aim = vec2(self.person.facing, -0.18);
            }
        }
        self.finder = finder;
    }

    /// Between his eyes on his seat or saddle, where that is now rather than when he was drawn last,
    /// how it is turned, and 1 if he sits on the right of a car, -1 on its left, 0 in its middle.
    pub(crate) fn eyes_aboard(&self) -> Option<(Vec3, Quat, f32)> {
        let (key, now) = self.carried_by()?;
        let own = self.drawn.get(&key)?.inverse().transform_point3(self.head()?.0);
        let right = if own.x.abs() < 0.12 { 0.0 } else { -own.x.signum() };
        (own.length() < 3.0).then(|| (now.transform_point3(own), Quat::from_mat4(&now), right))
    }

    /// It looks the other way now, at him or at what is ahead of him.
    pub(super) fn flip_camera(&mut self) {
        if self.driving.is_none() && !self.is_aboard() {
            self.follow.aim = vec2((self.follow.aim.x + PI).rem_euclid(TAU), 0.0);
        }
    }

    /// How much slower the view turns while the player looks through a long lens, or aims.
    pub(crate) fn turns_slower(&self, look: Vec2) -> Vec2 {
        look * self.finder.map_or(1.0 - 0.45 * self.weapon.near(), |it| (it.view.fov / 0.96).min(1.0))
    }

    /// So many metres away is what the picture is about, and so blurred is everything else, while
    /// he takes a picture of himself, sees clothes on himself or watches a show, or as it ends, and
    /// while he is filmed from far away.
    pub fn portrait(&self) -> Option<(f32, f32)> {
        let selfie = self.finder.and_then(|it| it.selfie).map(|away| (away, 0.0035));
        self.sharp_on_clothes().or(selfie).or_else(|| self.sharp_at_show()).or_else(|| self.seen_ending()?.1).or_else(|| self.cinema.sharp())
    }

    /// All that shines without belonging to the island.
    pub fn lamps(&self) -> Vec<Lamp> {
        let told = self.story.iter().flat_map(|it| it.lamps());
        told.chain(self.pocket.glow()).chain(self.firelight()).chain(self.shot_lights()).chain(self.trace_lights()).chain(self.stage_lights()).chain(self.searchlight()).collect()
    }
}
