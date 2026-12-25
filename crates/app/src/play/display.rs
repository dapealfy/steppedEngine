//! For looking at props: `PLAY_PROPS="bench 1200,-2230,90; ferry 1230,-2210,0"` puts them there
//! in Play, so many metres east and south and with their front so many degrees clockwise from
//! north, on the ground or on the water. A height behind that lifts them. A name with a `*`
//! behind it, as in `airliner* 0,0,90,60`, flies ahead at walking speed, to see things that move.
//! `form:0.5` is the paper of the scooter rental with half of the name on it, whose reader looks
//! that way, and `card:3` one of the cards at the arrivals.

use std::sync::LazyLock;

use glam::{Mat4, Vec2, Vec3, vec2, vec3};
use studio_play::Play;
use studio_town::{Detail, Mesh, Prop, mesh::Kit};

enum What {
    Prop(Prop),
    Form(f32),
    Card(usize),
}

impl What {
    fn read(name: &str) -> Option<Self> {
        match name.split_once(':') {
            Some(("form", written)) => written.parse().ok().map(Self::Form),
            Some(("card", index)) => index.parse().ok().map(Self::Card),
            _ => Prop::ALL.iter().find(|it| it.name() == name).map(|it| Self::Prop(*it)),
        }
    }
}

struct Exhibit {
    what: What,
    place: Vec2,
    heading: f32,
    height: f32,
    moves: bool,
}

static EXHIBITS: LazyLock<Vec<Exhibit>> = LazyLock::new(|| {
    let words = std::env::var("PLAY_PROPS").unwrap_or_default();
    let read = |words: &str| {
        let (name, place) = words.split_once(' ')?;
        let what = What::read(name.trim_end_matches('*'))?;
        let numbers: Vec<f32> = place.split(',').filter_map(|it| it.trim().parse().ok()).collect();
        let &[x, z, heading, ref rest @ ..] = numbers.as_slice() else { return None };
        let height = rest.first().copied().unwrap_or(0.0);
        Some(Exhibit { what, place: vec2(x, z), heading: heading.to_radians(), height, moves: name.ends_with('*') })
    };
    let all = words.split(';').map(str::trim).filter(|it| !it.is_empty());
    all.filter_map(|it| read(it).or_else(|| {
        eprintln!("PLAY_PROPS needs a prop, a place and a heading, not {it}");
        None
    }))
    .collect()
});

/// Adds them to what Play shows, `seconds` after the frame before.
pub fn put(mesh: &mut Mesh, play: &Play, seconds: f32) {
    for it in EXHIBITS.iter() {
        let ahead = vec2(it.heading.sin(), -it.heading.cos());
        let level = play.land().water(it.place).unwrap_or(f32::MIN).max(play.land().ground(it.place)) + it.height;
        let at = |time: f32| {
            let place = it.place + ahead * if it.moves { 1.4 * time } else { 0.0 };
            vec3(place.x, level, place.y)
        };
        let turned = |time, more: f32| Mat4::from_translation(at(time)) * Mat4::from_rotation_y(more - it.heading);
        let facing = |time| turned(time, std::f32::consts::PI);
        match it.what {
            What::Prop(prop) if it.moves => mesh.prop(prop, facing(play.time), facing(play.time - seconds)),
            What::Prop(prop) => Kit::new(mesh, Detail::Near, at(0.0), ahead).prop(prop, Vec3::ZERO, 0.0),
            What::Form(written) => mesh.put(&studio_town::form(written), turned(0.0, 0.0)),
            What::Card(index) => mesh.put(&studio_town::name_card(index), facing(0.0)),
        }
    }
}
