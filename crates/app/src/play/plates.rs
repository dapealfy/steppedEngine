//! Pictures of every make of car and of the scooter from its side, for the pages of the workshop
//! on his phone.
//!
//! `PLAY_PLATES=folder` with `--screenshot a.png --play` puts each of them where the first car
//! stands, alone, and writes two pictures of the same view into the folder: `lebah-a.png` with
//! it and `lebah-b.png` without. `scripts/phone/plates.py` cuts it out of the first with the
//! help of the second. `PLAY_PLATES="folder|Lebah=126,148,138"` also makes one of these in
//! another colour, called `lebah-126-148-138`.

use std::f32::consts::FRAC_PI_2;
use std::path::Path;

use glam::{UVec2, Vec3, uvec2, vec2};
use studio_core::Gpu;
use studio_play::{Controls, STEP};
use studio_render::Camera;

use super::film::step;
use crate::studio::Studio;

/// Of each picture, before it is cut out and made smaller.
const SIZE: UVec2 = uvec2(2048, 1024);
/// From so far away and so far above the middle of its side the camera looks at it, in metres,
/// so that it is almost flat, and so many metres fit into the picture from left to right.
const AWAY: f32 = 40.0;
const ABOVE: f32 = 3.4;
const SPAN: f32 = 6.8;
/// How high above the ground the middle of the picture is.
const MIDDLE: f32 = 0.85;
/// Seconds until it stands still on its wheels.
const SETTLES: f32 = 1.5;

pub fn make(gpu: &Gpu, studio: &mut Studio, words: &str) -> Result<(), String> {
    let (folder, more) = words.split_once('|').unwrap_or((words, ""));
    std::fs::create_dir_all(folder).map_err(|error| format!("{folder}: {error}"))?;
    let mut also = Vec::new();
    for it in more.split(';').map(str::trim).filter(|it| !it.is_empty()) {
        let (name, paint) = it.split_once('=').ok_or("PLAY_PLATES needs a name and a colour, as in Lebah=126,148,138")?;
        let paint: Vec<u8> = paint.split(',').filter_map(|it| it.trim().parse().ok()).collect();
        let [red, green, blue] = *paint.as_slice() else { return Err(format!("{it} is no colour")) };
        also.push((name.trim().to_lowercase(), [red, green, blue]));
    }
    let play = &mut studio.playing.as_mut().ok_or("nobody plays")?.play;
    play.empty_streets(true, true);
    let at = play.parking().ok_or("there is no car whose place they could take")?;
    let (place, heading) = at;
    // From its left, so that its nose points to the left of the picture.
    let side = Vec3::new((heading - FRAC_PI_2).sin(), 0.0, -(heading - FRAC_PI_2).cos());
    // He waits behind the camera.
    let waits = place + side * (AWAY + 12.0);
    play.put_down(vec2(waits.x, waits.z), heading);
    let target = place + Vec3::Y * MIDDLE;
    let eye = target + side * AWAY + Vec3::Y * ABOVE;
    let fov = 2.0 * (0.25 * SPAN / eye.distance(target)).atan();
    let camera = Camera { fov, ..Camera::looking_at(eye, target) };
    // With `--sun` from there, their shadows fall behind them.
    println!("the camera stands {:.0} degrees clockwise from north of them", (heading - FRAC_PI_2).to_degrees().rem_euclid(360.0));
    for number in play.fleet() {
        let mut paints = vec![(None, String::new())];
        for turn in 0.. {
            let Some((paint, end)) = paints.get(turn).cloned() else { break };
            let play = &mut studio.playing.as_mut().ok_or("nobody plays")?.play;
            let Some((name, _)) = play.stand_alone(number, paint, at) else { break };
            let name = name.rsplit(' ').next().unwrap_or(name).to_lowercase();
            if turn == 0 {
                paints.extend(also.iter().filter(|it| it.0 == name).map(|it| (Some(it.1), format!("-{}-{}-{}", it.1[0], it.1[1], it.1[2]))));
            }
            (0..(SETTLES / STEP) as usize).try_for_each(|_| step(gpu, studio, &Controls::default(), &mut None))?;
            studio.view.camera = camera;
            let write = |studio: &mut Studio, end: &str| -> Result<(), String> {
                // The shadows of the picture before this one are gone after a few frames.
                studio.picture(gpu, SIZE / 8, 6);
                let pixels = studio.picture(gpu, SIZE, 8);
                let file = Path::new(folder).join(format!("{name}{end}.png"));
                crate::headless::write_png(&file, SIZE, &pixels).map_err(|error| error.to_string())
            };
            write(studio, &format!("{end}-a"))?;
            // The same moment without it: nothing else has moved.
            let Studio { playing, renderer, .. } = studio;
            let playing = playing.as_mut().ok_or("nobody plays")?;
            playing.play.clear_cars();
            playing.show(gpu, renderer, 0.0);
            write(studio, &format!("{end}-b"))?;
            println!("{name}{end}");
        }
    }
    Ok(())
}
