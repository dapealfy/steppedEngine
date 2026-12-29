//! The person: built anew every frame, in the world's coordinates, and drawn like
//! the houses, from curved surfaces, with arms and legs that swing as they walk.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Mat4, Vec3, vec2, vec3};
use studio_town::mesh::{Kit, Paint, look};
use studio_town::{Detail, Mesh};

use crate::math::way_of;

/// What a person wears, and the colour of their skin.
#[derive(Clone, Copy, Debug)]
pub struct Clothes {
    pub skin: [u8; 3],
    pub hair: [u8; 3],
    pub shirt: [u8; 3],
    pub trousers: [u8; 3],
    /// Shorts leave the shins bare.
    pub shorts: bool,
}

impl Default for Clothes {
    fn default() -> Self {
        Self {
            skin: [176, 122, 86],
            hair: [24, 20, 18],
            shirt: [41, 57, 65],
            trousers: [81, 74, 63],
            shorts: true,
        }
    }
}

fn paint(look: u8, colour: [u8; 3], gloss: u8) -> Paint {
    Paint::new(look, colour).aged(0.0).with([gloss, 0, 0])
}

/// A person standing at `feet`, facing `facing`, with legs `stride` radians
/// through their swing at `pace` metres a second.
pub fn person(mesh: &mut Mesh, feet: Vec3, facing: f32, stride: f32, pace: f32, clothes: &Clothes) {
    let ahead = way_of(facing);
    let mut kit = Kit::new(mesh, Detail::Near, feet, vec2(ahead.x, ahead.z));
    let skin = paint(look::PAINT, clothes.skin, 40);
    let hair = paint(look::PAINT, clothes.hair, 60);
    let shirt = paint(look::CLOTH, clothes.shirt, 3);
    let trousers = paint(look::CLOTH, clothes.trousers, 0);
    let shoes = paint(look::PAINT, [40, 34, 30], 30);

    // How much the limbs swing: nothing standing, more running.
    let moving = (pace / 1.2).clamp(0.0, 1.0);
    let running = ((pace - 2.4) / 2.0).clamp(0.0, 1.0);
    let swing = moving * (0.42 + 0.28 * running);
    let bob = -0.025 * moving * (1.0 - (2.0 * stride).cos().abs()) - 0.04 * running;
    let lean = 0.12 * running;

    let hip_height = 0.92 + bob;
    for (side, phase) in [(1.0_f32, stride), (-1.0, stride + PI)] {
        // Forward is positive, and the knee bends while the leg comes forward.
        let thigh = swing * phase.sin();
        let knee_bend = (0.12 + 1.1 * swing) * phase.cos().max(0.0) + 0.06 * moving;
        let hip = vec3(0.095 * side, hip_height, 0.0);
        let knee = hip + vec3(0.0, -0.45 * thigh.cos(), 0.45 * thigh.sin());
        let shin = thigh - knee_bend;
        let ankle = knee + vec3(0.0, -0.43 * shin.cos(), 0.43 * shin.sin());
        // The foot stays flat on the ground when it is down, and points down when it lifts.
        let lift = (ankle.y - 0.08).max(0.0);
        let toe = ankle + vec3(0.0, -0.06 - 0.3 * lift, 0.17 * (1.0 - lift));
        let shin_top = knee.lerp(hip, 0.28);
        let below = if clothes.shorts { skin } else { trousers };
        kit.tube(
            &[shin_top, knee, knee.lerp(ankle, 0.32) - Vec3::Z * 0.013, knee.lerp(ankle, 0.75), ankle],
            &[0.071, 0.059, 0.064, 0.042, 0.036], 12, below,
        );
        let hem = hip.lerp(knee, if clothes.shorts { 0.85 } else { 1.06 });
        kit.tube(
            &[hip + Vec3::Y * 0.075, hip, hip.lerp(hem, 0.48), hem.lerp(hip, 0.08), hem, hem],
            &[0.083, 0.104, 0.098, 0.083, 0.086, 0.058], 14, trousers,
        );
        let heel = ankle - vec3(0.0, 0.004, 0.055);
        let tip = toe + Vec3::Y * 0.018;
        kit.tube(
            &[heel, heel, ankle, heel.lerp(tip, 0.72), tip, tip + Vec3::Z * 0.02],
            &[0.0, 0.036, 0.052, 0.044, 0.035, 0.0], 12, shoes,
        );
    }

    // Shape the fabric in horizontal sections. The hem hangs loose over the
    // hips while the yoke follows the shoulders as the runner leans forward.
    let waist = Vec3::Y * hip_height;
    let chest = waist + vec3(0.0, 0.50, lean.sin() * 0.4);
    let sections = [
        vec3(0.196, -0.073, 0.130), vec3(0.201, -0.054, 0.136),
        vec3(0.193, 0.025, 0.118), vec3(0.173, 0.13, 0.106),
        vec3(0.186, 0.23, 0.120), vec3(0.202, 0.35, 0.131),
        vec3(0.219, 0.43, 0.120), vec3(0.192, 0.482, 0.102),
        vec3(0.071, 0.53, 0.073),
    ];
    kit.surface(
        [32, sections.len() - 1], vec2(1.04, 0.61),
        &|u, v| {
            let row = v * (sections.len() - 1) as f32;
            let i = (row as usize).min(sections.len() - 2);
            let section = sections[i].lerp(sections[i + 1], row - i as f32);
            let angle = u * 2.0 * PI;
            let fold = 0.007 * (8.0 * angle + 3.0 * v).sin() * (1.0 - v);
            waist + vec3(
                (section.x + fold) * angle.sin(),
                section.y + fold,
                (section.z + fold) * angle.cos() + chest.z * v,
            )
        },
        &|p| vec3(p.x, 0.0, p.z - chest.z),
        0.88, shirt,
    );
    let collar = chest + Vec3::Y * 0.02;
    kit.lathe(collar, &[(0.083, 0.0), (0.077, 0.04), (0.057, 0.04)], 18, shirt);
    kit.lathe(collar, &[(0.07, 0.0), (0.059, 0.064), (0.07, 0.135)], 16, skin);
    let head = collar + vec3(0.0, 0.075, 0.022);
    kit.lathe(head, &[
        (0.0, 0.0), (0.056, 0.008), (0.082, 0.056), (0.091, 0.113),
        (0.082, 0.163), (0.04, 0.205), (0.0, 0.21),
    ], 18, skin);
    // The hairline drops from the forehead to the nape.
    kit.surface(
        [24, 10], vec2(0.6, 0.22),
        &|u, v| {
            let angle = 2.0 * PI * u;
            let wave = (angle * 7.0 + 1.7 * v).sin();
            let start = 0.51 * angle.cos() - 0.24 + 0.07 * wave;
            let tilt = start + v * (FRAC_PI_2 - start);
            let radius = (0.104 + wave * 0.003) * tilt.cos();
            head + vec3(radius * angle.sin(), 0.114 + 0.117 * tilt.sin(), radius * angle.cos() - 0.007)
        },
        &|p| p - head - Vec3::Y * 0.114, 0.85, hair,
    );
    kit.tube(&[head + vec3(0.0, 0.078, 0.093), head + vec3(0.0, 0.123, 0.082)], &[0.016, 0.009], 8, skin);

    for (side, phase) in [(1.0_f32, stride + PI), (-1.0, stride)] {
        let ear = head + vec3(side * 0.09, 0.063, 0.0);
        kit.lathe(ear, &[(0.0, 0.0), (0.015, 0.012), (0.017, 0.047), (0.0, 0.06)], 10, skin);
        let swing = 0.8 * swing * phase.sin();
        let shoulder = chest + vec3(0.185 * side, -0.074, 0.0);
        let elbow = shoulder + vec3(0.066 * side, -0.28 * swing.cos(), 0.28 * swing.sin());
        let forearm = swing + 0.25 + 0.9 * running;
        let hand = elbow + vec3(-0.026 * side, -0.25 * forearm.cos(), 0.25 * forearm.sin());
        let cuff = shoulder.lerp(elbow, 0.68);
        kit.tube(
            &[shoulder - (elbow - shoulder) * 0.22, shoulder, cuff.lerp(shoulder, 0.14), cuff, cuff],
            &[0.025, 0.079, 0.073, 0.075, 0.046], 12, shirt,
        );
        let palm = (hand - elbow).normalize();
        kit.tube(
            &[shoulder.lerp(elbow, 0.43), elbow, elbow.lerp(hand, 0.3), hand, hand + palm * 0.055,
                hand + palm * 0.122, hand + palm * 0.138],
            &[0.059, 0.044, 0.047, 0.029, 0.039, 0.028, 0.0], 12, skin,
        );
        if side > 0.0 {
            kit.tube(&[hand - palm * 0.04, hand - palm * 0.013], &[0.037, 0.035], 12, shoes);
        }
    }
}

/// A box around a figure in its own frame, for blending frames.
pub fn person_box() -> (Vec3, Vec3) {
    (vec3(-0.6, -0.1, -0.6), vec3(0.6, 1.95, 0.6))
}

/// Pleated cloth fitted to the moving eye frame. Kit measures x to the right
/// of the viewer, so convert world points back to its local axes.
pub(crate) fn mask(mesh:&mut Mesh,eyes:Vec3,head:glam::Quat){
    let mut kit=Kit::new(mesh,Detail::Near,eyes,vec2(0.0,1.0));
    let cloth=paint(look::CLOTH,[30,35,42],4);
    let point=|v:Vec3| (head*v)*vec3(-1.0,1.0,1.0);
    let at=|u:f32,v:f32|{
        let angle=(u-0.5)*2.56;
        let depth=0.139 + 0.003*(v*PI*6.0).sin();
        point(vec3(0.092*angle.sin(),-0.024-0.101*v+0.022*angle.abs()*v,depth*angle.cos()-0.097))
    };
    kit.surface([18,12],vec2(0.24,0.115),&at,&|_|point(Vec3::Z),0.9,cloth);
    for u in [0.0,1.0] {
        let ear=point(vec3((u-0.5)*0.193,-0.028,-0.124));
        kit.tube(&[at(u,0.04),ear,at(u,0.96)],&[0.003;3],5,cloth);
    }
}

/// Where a long gun hangs across his back, from his hip on one side to the other shoulder, and the canvas
/// strap that holds it. `back` is as [`Body::back`](crate::body::Body::back) says.
pub(crate) fn slung(mesh:&mut Mesh,back:Mat4)->Mat4{
    let mut strap=Mesh::default();
    Kit::new(&mut strap,Detail::Near,Vec3::ZERO,vec2(0.0,1.0)).beam(vec3(-0.18,0.90,-0.214),vec3(0.17,1.47,-0.1),0.032,0.012,paint(look::CLOTH,[56,60,43],4));
    mesh.put(&strap,back);
    let along=vec3(-0.50,0.91,0.0).normalize();
    // Its sights look away from his spine.
    let up=vec3(0.91,0.50,0.0).normalize();
    back*Mat4::from_cols(up.cross(along).extend(0.0),up.extend(0.0),along.extend(0.0),vec3(-0.075,1.362,-0.214).extend(1.0))
}
