//! What the alpha of the picture says of a pixel besides its colour: shaders/marks.wgsl tells it all. Here is
//! what blending adds to it, which is set for a whole pass.

/// Somebody's body. A hair brings a share of it along, as large as the share of the pixel that it covers.
/// Matches marks.wgsl.
pub const BODY: wgpu::Color = wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.00390625 };

/// Spray, fire and smoke where they cover all of a pixel. From a sixth of that on they count as water, which
/// moves by itself.
pub const VEIL: wgpu::Color = wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 9.0 };

#[cfg(test)]
mod tests {
    use bytemuck::Zeroable;
    use glam::{Vec4, vec4};

    use super::*;
    use crate::frame::tests::answers;

    // The kinds of things that are asked about.
    const SOMEBODY: f32 = 0.0;
    const WORN: f32 = 1.0;
    const LEAF: f32 = 2.0;
    const GLOSS: f32 = 3.0;
    const SPRAY: f32 = 4.0;

    /// What the shaders read again in a pixel where something of a kind, so strong, covers such a share: how
    /// far a leaf has swung, whether somebody (1) or cloth (2) is there, how much it mirrors, and the number
    /// itself.
    fn read(questions: &[[f32; 3]]) -> Vec<Vec4> {
        const ANSWER: &str = "
            fn kept(says: f32) -> f32 {
                return unpack2x16float(pack2x16float(vec2f(says, 0.0))).x;
            }
            fn answer(it: vec4f) -> vec4f {
                let sprays = 1.0 + it.w * select(0.0, it.y, it.y >= THINNEST);
                let says = array(BODY, LOOSE, has_swung(it.y), has_gloss(it.y), sprays)[u32(it.x)];
                let shown = kept(mix(1.0, kept(says), it.z));
                return vec4f(swing_of(shown), select(f32(somebody(shown)), 2.0, flutters(shown)), gloss_of(shown), shown);
            }";
        let questions: Vec<Vec4> = questions.iter().map(|&[kind, strong, share]| vec4(kind, strong, share, VEIL.a as f32)).collect();
        answers(&(wgsl!("shaders/marks.wgsl") + ANSWER), &Zeroable::zeroed(), &questions)
    }

    /// Else the blending of frames looks for them in the wrong place, and smears them.
    #[test]
    fn nobody_is_ever_taken_for_a_leaf() {
        // A hair covers any share of a pixel.
        let questions: Vec<_> = [SOMEBODY, WORN].into_iter().flat_map(|kind| (0..=1000).map(move |it| [kind, 0.0, it as f32 / 1000.0])).collect();
        let all = read(&questions);
        assert_eq!(all[1000].w, BODY.a as f32, "marks.wgsl says something else than marks.rs");
        for ([kind, _, share], it) in questions.iter().zip(all) {
            assert_eq!((it.x, it.z), (0.0, 0.0), "{share} of a pixel swings or mirrors");
            assert!(it.y > 0.0 || *share < 0.25, "nobody is seen in {share} of a pixel");
            assert!(it.y < 2.0 || *kind == WORN, "skin flutters in {share} of a pixel");
            assert!(it.y == 2.0 || *kind == SOMEBODY || *share < 1.0, "cloth does not flutter");
        }
    }

    #[test]
    fn leaves_say_how_far_they_have_swung() {
        let questions: Vec<_> = (-24..=24).map(|it| [LEAF, 0.001 * it as f32, 1.0]).collect();
        for ([_, by, _], it) in questions.iter().zip(read(&questions)) {
            assert!((it.x - by).abs() < 0.001, "{by} m became {} m", it.x);
            assert_eq!((it.y, it.z), (0.0, 0.0), "a leaf that has swung {by} m is taken for something else");
        }
    }

    #[test]
    fn what_mirrors_is_never_taken_for_a_leaf() {
        // An edge covers a quarter of a pixel, a half or three quarters.
        let shares = [0.25, 0.5, 0.75, 1.0];
        let questions: Vec<_> = (-58..=70).flat_map(|it| shares.map(|share| [GLOSS, 0.01 * it as f32, share])).collect();
        for ([_, gloss, share], it) in questions.iter().zip(read(&questions)) {
            assert_eq!((it.x, it.y), (0.0, 0.0), "{share} of a pixel that mirrors {gloss}");
            let seen = if gloss.abs() < 0.025 { 0.0 } else { *gloss };
            assert!(*share < 1.0 || (it.z - seen).abs() < 0.001, "{gloss} became {}", it.z);
        }
        let questions: Vec<_> = (0..=1000).map(|it| [SPRAY, 0.001 * it as f32, 1.0]).collect();
        for ([_, thick, _], it) in questions.iter().zip(read(&questions)) {
            assert_eq!((it.x, it.y), (0.0, 0.0), "spray that covers {thick} says {}", it.w);
        }
    }
}
