//! Writes what a car sounds like into WAV files, without loudspeakers:
//! `cargo run --release -p studio-sound --example motor -- FOLDER`

use std::path::{Path, PathBuf};

use studio_assets::signal::loudness;
use studio_assets::sounds::{self, write_wav};
use studio_sound::{Motor, Placing, RATE, Sounds};

const STEP: f32 = 1.0 / 60.0;

fn main() -> Result<(), String> {
    let folder = PathBuf::from(std::env::args().nth(1).ok_or("where should the files go?")?);
    let near = Placing { level: 0.0, side: 0.0, width: 0.6, clear: 20_000.0, pitch: 1.0 };
    let still = Motor { placing: near, runs: 1.0, rolls: 1.0, ..Motor::SILENT };
    let steady = |revs: f32, load: f32, speed: f32| Motor { revs, load, speed, ..still };
    write(&folder, "idle", 5.0, |_| still)?;
    write(&folder, "revs", 12.0, |time| Motor { revs: 850.0 + 5150.0 * time / 12.0, load: 1.0, ..still })?;
    write(&folder, "coasting", 12.0, |time| Motor { revs: 6000.0 - 5150.0 * time / 12.0, ..still })?;
    write(&folder, "town", 5.0, |_| steady(2100.0, 0.25, 12.0))?;
    write(&folder, "highway", 5.0, |_| steady(3200.0, 0.45, 30.0))?;
    write(&folder, "gravel", 5.0, |_| Motor { rough: 1.0, ..steady(2400.0, 0.4, 8.0) })?;
    write(&folder, "sliding", 5.0, |time| {
        Motor { slides: (2.0 * (time - 1.0)).clamp(0.0, 1.0), ..steady(2400.0, 0.0, 14.0) }
    })?;
    write(&folder, "rolling", 5.0, |_| Motor { runs: 0.0, ..steady(850.0, 0.0, 14.0) })
}

fn write(folder: &Path, name: &str, seconds: f32, motor: impl Fn(f32) -> Motor) -> Result<(), String> {
    let mut sounds = Sounds::tape(&studio_assets::library_folder().join(sounds::FILE), 1)?;
    let mut all = Vec::new();
    // The first moments fade in and are left out.
    let mut part = vec![0.0; 2 * (RATE as f32 * STEP) as usize];
    for step in 0..((seconds + 1.0) / STEP) as usize {
        let time = step as f32 * STEP - 1.0;
        sounds.hear(&[], Some(motor(time.max(0.0))));
        sounds.record(&mut part)?;
        if time >= 0.0 {
            all.extend_from_slice(&part);
        }
    }
    let frames: Vec<[f32; 2]> = all.chunks_exact(2).map(|it| [it[0], it[1]]).collect();
    let peak = all.iter().fold(0.0_f32, |most, it| most.max(it.abs()));
    println!("{name}: {:.1} LUFS, highest sample {peak:.2}", loudness(&frames, RATE));
    let numbers: Vec<i16> = all.iter().map(|it| (it * 32_767.0) as i16).collect();
    write_wav(&folder.join(name).with_extension("wav"), RATE, 2, &numbers)
}
