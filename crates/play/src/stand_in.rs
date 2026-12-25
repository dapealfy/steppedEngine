//! A small hatchback made of plain faces. It stands in for every car until its
//! model is there, and has all the parts that a real one has.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::LazyLock;

use glam::{Quat, Vec3, vec2, vec3};
use studio_assets::cars::{Corner, Model, NO_PICTURE, Role, divide, facing, stuff};
use studio_town::mesh::{Kit, Paint};
use studio_town::{Detail, Mesh};

use crate::kinds::HATCH;

pub static STAND_IN: LazyLock<Model> = LazyLock::new(build);

/// Edges longer than this could not bend.
const FINE: f32 = 0.13;

/// What a face is made of, its colour, how rough it is, and how much of a metal,
/// both from 0 to 255.
fn made_of(what: u8, colour: [u8; 3], rough: u8, metal: u8) -> Paint {
    Paint::new(what, colour).with([0, rough, metal])
}

/// Builds a part in the car's frame, except that x points to the right here.
fn part(model: &mut Model, role: Role, build: impl FnOnce(&mut Kit<'_>)) {
    let mut mesh = Mesh::default();
    build(&mut Kit::new(&mut mesh, Detail::Near, Vec3::ZERO, vec2(0.0, 1.0)));
    let mut corners: Vec<Corner> = mesh
        .corners
        .iter()
        .map(|it| Corner {
            position: it.position,
            normal: it.normal.map(|it| i16::from(it) * 258),
            uv: [0; 2],
            tint: [it.tint[0], it.tint[1], it.tint[2], NO_PICTURE],
            look: it.look,
        })
        .collect();
    let mut indices = mesh.indices;
    if !matches!(role, Role::Wheel(_)) {
        divide(&mut corners, &mut indices, FINE);
    }
    model.add(role, &corners, &indices);
}

fn build() -> Model {
    let shell = made_of(stuff::PAINT, [255; 3], 90, 0);
    let glass = made_of(stuff::GLASS, [150, 160, 158], 10, 0);
    let black = made_of(stuff::PLAIN, [24, 24, 26], 170, 0);
    let dark = made_of(stuff::PLAIN, [34, 33, 33], 220, 0);
    let chrome = made_of(stuff::PLAIN, [190, 192, 196], 50, 255);
    let steel = made_of(stuff::PLAIN, [120, 122, 126], 120, 220);
    let cloth = made_of(stuff::PLAIN, [66, 62, 58], 235, 0);
    let plate = made_of(stuff::PLAIN, [16, 16, 16], 120, 0);
    let letters = made_of(stuff::PLAIN, [215, 215, 212], 150, 0);

    let (cabin, cabin_at) = (HATCH.cabin, HATCH.cabin_at);
    let (w, h, l) = (HATCH.body.x, HATCH.body.y, HATCH.body.z);
    let belt = h - 0.02;
    let low = -h + 0.06;
    // Front and back end higher than the sills, so that the tyres show below them.
    let lip = low + 0.12;
    let screen = cabin_at.z + cabin.z + 0.1;
    let back = cabin_at.z - cabin.z;
    let (cw, top) = (cabin.x, cabin_at.y + cabin.y);
    let roof = (back + 0.18, cabin_at.z + cabin.z - 0.32);
    // The pillar between the doors.
    let pillar = 0.5 * (back + screen) - 0.1;

    let mut model = Model { name: HATCH.name.into(), ..Model::default() };
    part(&mut model, Role::Body, |kit| {
        for x in [w, -w] {
            let inner = 0.94 * x;
            let edge = pillar + 0.04;
            for (a, b) in [(-l + 0.05, edge), (screen, l - 0.12)] {
                let end = if b == edge { vec3(x, belt, b) } else { vec3(x, belt - 0.1, l) };
                kit.face([vec3(x, low, a), vec3(x, low, b), end, vec3(x, belt, a)], Vec3::X * x, 0.8, shell);
            }
            kit.face([vec3(inner, low, back), vec3(inner, low, edge), vec3(inner, belt, edge), vec3(inner, belt, back)], Vec3::NEG_X * x, 0.25, dark);
            kit.level([inner.min(x), back, inner.max(x), edge], belt, 0.6, dark);
            // Dark arches, so that the wheels sit in the body.
            for z in [HATCH.wheels[0].z, HATCH.wheels[2].z] {
                let rim = (0..=8).map(|step| {
                    let angle = PI * step as f32 / 8.0;
                    vec3(x + 0.005 * x.signum(), -0.25 + 0.36 * angle.sin(), z + 0.38 * angle.cos())
                });
                let outline: Vec<Vec3> = rim.collect();
                kit.fan(&outline, Vec3::X * x, 0.4, black);
            }
        }
        kit.face([vec3(-w, lip, l - 0.1), vec3(w, lip, l - 0.1), vec3(w, belt - 0.1, l), vec3(-w, belt - 0.1, l)], Vec3::Z, 0.8, shell);
        kit.face([vec3(-w, lip, -l), vec3(w, lip, -l), vec3(w, belt, -l + 0.05), vec3(-w, belt, -l + 0.05)], Vec3::NEG_Z, 0.8, shell);
        kit.face([vec3(-w, low, -l + 0.2), vec3(w, low, -l + 0.2), vec3(w, low, l - 0.25), vec3(-w, low, l - 0.25)], Vec3::NEG_Y, 0.2, dark);

        // The roof, and the frames around the windows.
        kit.face([vec3(-cw + 0.1, top, roof.0), vec3(cw - 0.1, top, roof.0), vec3(cw - 0.1, top, roof.1), vec3(-cw + 0.1, top, roof.1)], Vec3::Y, 1.0, shell);
        kit.face([vec3(-cw + 0.1, top - 0.03, roof.0), vec3(cw - 0.1, top - 0.03, roof.0), vec3(cw - 0.1, top - 0.03, roof.1), vec3(-cw + 0.1, top - 0.03, roof.1)], Vec3::NEG_Y, 0.3, cloth);
        for x in [cw, -cw] {
            let inset = 0.1 * x.signum();
            kit.beam(vec3(x, belt, screen), vec3(x - inset, top, roof.1), 0.06, 0.05, shell);
            kit.beam(vec3(x, belt, back), vec3(x - inset, top, roof.0), 0.12, 0.06, shell);
            kit.beam(vec3(x, belt, pillar), vec3(x - inset, top, pillar), 0.03, 0.09, black);
            kit.beam(vec3(x - inset, top - 0.01, roof.0), vec3(x - inset, top - 0.01, roof.1), 0.05, 0.05, shell);
        }

        // Below the bonnet: walls, the engine with its cover, and the battery.
        let bay = [-w + 0.06, screen - 0.05, w - 0.06, l - 0.14];
        kit.level(bay, -0.12, 0.15, dark);
        kit.upright(vec2(bay[0], bay[1]), vec2(bay[2], bay[1]), -0.12, belt - 0.01, [0.2, 0.5], dark);
        for x in [bay[0], bay[2]] {
            kit.face([vec3(x, -0.12, bay[1]), vec3(x, -0.12, bay[3]), vec3(x, belt - 0.12, bay[3]), vec3(x, belt - 0.03, bay[1])], Vec3::NEG_X * x, 0.3, dark);
        }
        kit.block(vec3(-0.42, -0.12, 0.98), vec3(0.24, 0.08, 1.5), steel);
        kit.block(vec3(-0.34, 0.08, 1.04), vec3(0.16, 0.13, 1.44), black);
        kit.block(vec3(0.36, -0.12, 1.02), vec3(0.62, 0.09, 1.22), black);
        kit.block(vec3(-0.6, -0.12, 1.58), vec3(0.6, 0.1, 1.66), steel);
        // Behind both bumpers there is a beam.
        kit.block(vec3(-w + 0.08, lip + 0.02, l - 0.1), vec3(w - 0.08, lip + 0.14, l - 0.05), steel);
        kit.block(vec3(-w + 0.08, lip + 0.02, -l), vec3(w - 0.08, lip + 0.14, -l + 0.05), steel);

        // Inside: the floor, the dashboard, two seats in front and a bench.
        kit.level([-w + 0.05, back, w - 0.05, screen], low + 0.03, 0.12, dark);
        kit.block_shaded(vec3(-cw, low, 0.42), vec3(cw, belt + 0.03, screen - 0.04), black, [0.2, 0.7], false);
        for (from, to) in [(-0.58, -0.12), (0.12, 0.58)] {
            kit.block_shaded(vec3(from, low, -0.42), vec3(to, 0.0, 0.08), cloth, [0.15, 0.45], false);
            kit.block_shaded(vec3(from + 0.02, -0.05, -0.55), vec3(to - 0.02, 0.45, -0.4), cloth, [0.2, 0.6], false);
            kit.block_shaded(vec3(from + 0.1, 0.45, -0.54), vec3(to - 0.1, 0.62, -0.44), cloth, [0.3, 0.6], false);
        }
        kit.block_shaded(vec3(-0.6, low, back + 0.05), vec3(0.6, 0.0, -0.75), cloth, [0.15, 0.45], false);
        kit.block_shaded(vec3(-0.6, -0.05, back), vec3(0.6, 0.38, back + 0.12), cloth, [0.2, 0.6], false);
    });
    part(&mut model, Role::Bonnet, |kit| {
        kit.face([vec3(-w + 0.02, belt, screen), vec3(w - 0.02, belt, screen), vec3(w - 0.04, belt - 0.1, l), vec3(-w + 0.04, belt - 0.1, l)], Vec3::Y, 1.0, shell);
        kit.face([vec3(-w + 0.05, belt - 0.02, screen), vec3(w - 0.05, belt - 0.02, screen), vec3(w - 0.07, belt - 0.12, l - 0.02), vec3(-w + 0.07, belt - 0.12, l - 0.02)], Vec3::NEG_Y, 0.4, dark);
    });
    part(&mut model, Role::Boot, |kit| {
        kit.face([vec3(-w + 0.02, belt, -l + 0.05), vec3(w - 0.02, belt, -l + 0.05), vec3(w - 0.02, belt, back), vec3(-w + 0.02, belt, back)], Vec3::Y, 1.0, shell);
    });
    // Bumpers with the plates, black with white letters.
    for (role, end) in [(Role::FrontBumper, 1.0_f32), (Role::BackBumper, -1.0)] {
        part(&mut model, role, |kit| {
            let across = |from: f32, to: f32| (end * from).min(end * to)..(end * from).max(end * to);
            let depth = across(l - 0.18, l + 0.03);
            kit.block_shaded(vec3(-w - 0.01, lip, depth.start), vec3(w + 0.01, lip + 0.2, depth.end), black, [0.6, 0.9], true);
            let depth = across(l + 0.03, l + 0.05);
            kit.block(vec3(-0.25, lip + 0.04, depth.start), vec3(0.25, lip + 0.16, depth.end), plate);
            let depth = across(l + 0.05, l + 0.055);
            for (index, x) in [-0.2, -0.13, -0.09, -0.05, -0.01, 0.07, 0.11, 0.15].into_iter().enumerate() {
                let tall = if index % 3 == 1 { 0.05 } else { 0.06 };
                kit.block(vec3(x, lip + 0.07, depth.start), vec3(x + 0.025, lip + 0.07 + tall, depth.end), letters);
            }
        });
    }
    for side in [1.0_f32, -1.0] {
        part(&mut model, Role::Door, |kit| {
            let (x, edge) = (side * w, pillar + 0.04);
            let inner = 0.94 * x;
            kit.block(vec3(inner.min(x), low, edge), vec3(inner.max(x), belt, screen), shell);
            kit.face([vec3(inner, low, edge), vec3(inner, low, screen), vec3(inner, belt, screen), vec3(inner, belt, edge)]
                .map(|it| it - Vec3::X * side * 0.002), Vec3::NEG_X * x, 0.35, dark);
            kit.beam(vec3(x, belt - 0.07, edge + 0.07), vec3(x, belt - 0.07, edge + 0.23), 0.04, 0.05, chrome);
            kit.beam(vec3(side * cw, belt, edge), vec3(side * (cw - 0.1), top, edge), 0.04, 0.04, black);
        });
        part(&mut model, Role::Mirror, |kit| {
            let mirror = vec3(side * (w + 0.08), belt + 0.08, screen - 0.2);
            kit.block_shaded(mirror - vec3(0.07, 0.05, 0.03), mirror + vec3(0.07, 0.05, 0.03), shell, [0.7, 1.0], true);
            let face = [vec3(-0.06, -0.04, -0.032), vec3(0.06, -0.04, -0.032), vec3(0.06, 0.04, -0.032), vec3(-0.06, 0.04, -0.032)];
            kit.face(face.map(|it| mirror + it), Vec3::NEG_Z, 1.0, chrome);
        });
        part(&mut model, Role::Lamp, |kit| {
            let x = side * (w - 0.2);
            let lamp = made_of(stuff::HEAD, [235, 238, 240], 20, 0);
            kit.block(vec3(x - 0.15, belt - 0.2, l - 0.04), vec3(x + 0.15, belt - 0.1, l + 0.012), lamp);
        });
        part(&mut model, Role::Lamp, |kit| {
            let x = side * (w - 0.2);
            let (lamp, white) = (made_of(stuff::TAIL, [170, 14, 16], 40, 0), made_of(stuff::BACK, [225, 225, 222], 40, 0));
            kit.block(vec3(x - 0.13, belt - 0.17, -l - 0.012), vec3(x + 0.13, belt - 0.06, -l + 0.04), lamp);
            kit.block(vec3(x - 0.13, belt - 0.24, -l - 0.012), vec3(x + 0.13, belt - 0.17, -l + 0.04), white);
        });
        // Two windows on each side, before and behind the pillar.
        let x = side * cw;
        let inset = 0.1 * side;
        for (foot, head) in [((pillar + 0.04, screen), (pillar + 0.04, roof.1)), ((back, pillar - 0.04), (roof.0, pillar - 0.04))] {
            part(&mut model, Role::Pane, |kit| {
                let places = [vec3(x, belt, foot.0), vec3(x, belt, foot.1), vec3(x - inset, top, head.1), vec3(x - inset, top, head.0)];
                kit.face(places, vec3(side, 0.25, 0.0), 0.8, glass);
            });
        }
    }
    for (foot, head, out) in [(screen, roof.1, 1.0), (back, roof.0, -1.0)] {
        part(&mut model, Role::Pane, |kit| {
            let places = [vec3(-cw, belt, foot), vec3(cw, belt, foot), vec3(cw - 0.1, top, head), vec3(-cw + 0.1, top, head)];
            kit.face(places, vec3(0.0, 0.5, out), 0.9, glass);
        });
    }
    part(&mut model, Role::SteeringWheel, |kit| {
        // On the right, since traffic keeps left.
        let middle = vec3(0.35, belt + 0.02, 0.36);
        let lean = Quat::from_rotation_x(-0.45);
        let rim: Vec<Vec3> = (0..=18)
            .map(|step| {
                let angle = TAU * step as f32 / 18.0;
                middle + lean * vec3(0.18 * angle.cos(), 0.18 * angle.sin(), 0.0)
            })
            .collect();
        kit.tube(&rim, &[0.014], 8, black);
        kit.beam(rim[0], rim[9], 0.03, 0.02, black);
        kit.beam(middle, rim[13], 0.03, 0.02, black);
    });
    for (index, middle) in HATCH.wheels.into_iter().enumerate() {
        let mut one = Model::default();
        part(&mut one, Role::Wheel(index as u8), wheel);
        // Built standing up, and turned onto its axle with the rim outside.
        let turn = Quat::from_rotation_z(-FRAC_PI_2 * middle.x.signum());
        for corner in &mut one.corners {
            corner.position = (turn * Vec3::from(corner.position) + middle).to_array();
            let [x, y, z, open] = corner.normal;
            let way = turn * vec3(x.into(), y.into(), z.into());
            corner.normal = facing(way.normalize_or(Vec3::Y), f32::from(open) / 32_767.0);
        }
        model.add(Role::Wheel(index as u8), &one.corners, &one.indices);
    }
    if let Some(wheel) = model.parts.iter_mut().find(|it| it.role == Role::SteeringWheel) {
        wheel.axis = Quat::from_rotation_x(-0.45) * Vec3::Z;
    }
    model.fix();
    model
}

/// A wheel standing up around the vertical, as a lathe makes it.
fn wheel(kit: &mut Kit<'_>) {
    let tyre = made_of(stuff::PLAIN, [27, 27, 28], 225, 0);
    let rim = made_of(stuff::PLAIN, [168, 170, 174], 75, 230);
    let drum = made_of(stuff::PLAIN, [38, 37, 36], 190, 120);
    let (r, half) = (HATCH.wheel_radius, 0.5 * HATCH.wheel_width);
    let outside = [
        (0.18, -half),
        (r - 0.03, -half),
        (r - 0.008, -half + 0.012),
        (r, -half + 0.04),
        (r, half - 0.04),
        (r - 0.008, half - 0.012),
        (r - 0.03, half),
        (0.18, half),
    ];
    kit.lathe(Vec3::ZERO, &outside, 28, tyre);
    kit.lathe(Vec3::ZERO, &[(0.18, half), (0.172, half - 0.05), (0.0, half - 0.055)], 28, drum);
    kit.lathe(Vec3::ZERO, &[(0.186, half - 0.004), (0.176, half + 0.004), (0.166, half - 0.012)], 28, rim);
    kit.lathe(Vec3::ZERO, &[(0.05, half - 0.012), (0.044, half + 0.004), (0.0, half + 0.006)], 16, rim);
    // Five spokes, so that one sees it turn.
    for spoke in 0..5 {
        let angle = spoke as f32 / 5.0 * TAU;
        let out = vec3(angle.cos(), 0.0, angle.sin());
        kit.beam(out * 0.03 + Vec3::Y * (half - 0.006), out * 0.172 + Vec3::Y * (half - 0.004), 0.05, 0.016, rim);
    }
    // The inner side, which one sees from the other side of the car.
    kit.lathe(Vec3::ZERO, &[(0.0, -half + 0.03), (0.18, -half)], 16, drum);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_has_every_part_that_can_break() {
        let model = &*STAND_IN;
        let count = |role: fn(&Role) -> bool| model.parts.iter().filter(|it| role(&it.role)).count();
        assert_eq!(count(|it| matches!(it, Role::Wheel(_))), 4);
        assert_eq!(count(|it| *it == Role::Pane), 6);
        assert_eq!(count(|it| *it == Role::Door), 2);
        assert_eq!(count(|it| *it == Role::Lamp), 4);
        assert_eq!(count(|it| *it == Role::Mirror), 2);
        for role in [Role::Body, Role::Bonnet, Role::Boot, Role::FrontBumper, Role::BackBumper] {
            assert!(model.parts.iter().any(|it| it.role == role), "{role:?} is missing");
        }
        let (low, high) = model.bounds();
        println!("{} triangles, {} corners, from {low} to {high}", model.indices.len() / 3, model.corners.len());
        assert!((low.y + HATCH.ride()).abs() < 0.01, "its tyres stand on the road");
        for (index, middle) in HATCH.wheels.into_iter().enumerate() {
            let wheel = model.parts.iter().find(|it| it.role == Role::Wheel(index as u8)).expect("it was counted");
            assert!(wheel.middle().distance(middle) < 0.02);
        }
        // The driver sits on the right, the car's negative x.
        let steering = model.parts.iter().find(|it| it.role == Role::SteeringWheel).expect("one can steer");
        assert!(steering.middle().x < -0.2);
    }
}
