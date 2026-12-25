//! Tripo fleet: retain its segmented body and fit either reusable wheel model.
use std::path::Path;
use glam::{Mat3, Vec3, vec3};
use crate::model;

pub(super) struct Spec {
    pub name: &'static str,
    pub folder: &'static str,
    pub ahead: Vec3,
    pub scale: f32,
    pub dimensions: [f32; 3],
    pub materials: Vec<(String, u32)>,
}

pub(super) fn load(folder: &Path) -> Result<Vec<(Spec, model::Model)>, String> {
    let choices: [(&str, &str, Vec3, f32, &[usize], usize); 5] = [
        ("Fleet MPV 1", "mpv1", Vec3::NEG_Z, 4.5, &[2, 3, 4, 5], 1),
        ("Fleet MPV 2", "mpv2", Vec3::Z, 4.6, &[2, 4, 5, 13], 2),
        ("Fleet SUV 1", "suv1", Vec3::Z, 4.4, &[2, 4, 5, 7], 1),
        ("Fleet SUV 2", "suv2", Vec3::X, 4.6, &[4, 5, 6], 2),
        ("Fleet Sedan", "sedan", Vec3::Z, 4.6, &[1, 2, 3, 4], 1),
    ];
    let mut cars = Vec::new();
    for (name, file, ahead, scale, wheel_parts, style) in choices {
        let path = folder.join(format!("{file}-segmented.glb"));
        let mut model = model::Model::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let wheel_path = folder.join(format!("wheel{style}.glb"));
        let wheel = model::Model::read(&wheel_path).map_err(|e| format!("{}: {e}", wheel_path.display()))?;
        let turn = Mat3::from_cols(Vec3::Y.cross(ahead), Vec3::Y, ahead).transpose();
        let all = model.pieces.iter().flat_map(|p| p.places.iter().map(|&p| turn * p));
        let (low, high) = all.fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
        let size = (high - low) * scale;
        let mut axles: [Option<Vec3>; 4] = [None; 4];
        let mut diameters = Vec::new();
        for &part in wheel_parts {
            let piece = model.pieces.iter().find(|p| p.name == format!("tripo_part_{part}"))
                .ok_or_else(|| format!("{file}: missing wheel segment {part}"))?;
            let (a, b) = piece.places.iter().map(|&p| turn * p).fold((Vec3::MAX, Vec3::MIN), |(a,b),p| (a.min(p),b.max(p)));
            let mid = (a + b) * 0.5;
            let index = 2 * usize::from(mid.z < 0.0) + usize::from(mid.x < 0.0);
            axles[index] = Some(mid);
            diameters.push((b.y - a.y + b.z - a.z) * 0.5);
        }
        for i in 0..4 {
            if axles[i].is_none() {
                let other = axles[i ^ 1].ok_or_else(|| format!("{file}: missing axle {i}"))?;
                axles[i] = Some(other.with_x(-other.x));
            }
        }
        let centers = axles.map(Option::unwrap);
        let diameter = diameters.iter().sum::<f32>() / diameters.len() as f32;
        // Carve the old tyres out of the segmented body, including small rim pieces.
        for p in &mut model.pieces {
            p.triangles = p.triangles.chunks_exact(3).filter(|tri| {
                let c = tri.iter().map(|&i| turn * p.places[i as usize]).sum::<Vec3>() / 3.0;
                !centers.iter().any(|w| c.x.signum() == w.x.signum()
                    && c.x.abs() > w.x.abs() - diameter * 0.45
                    && (c.y - w.y).hypot(c.z - w.z) < diameter * 0.53)
            }).flatten().copied().collect();
        }
        let material = model.materials.len();
        model.materials.extend(wheel.materials.clone());
        for (i, center) in centers.into_iter().enumerate() {
            for source in &wheel.pieces {
                let mut p = source.clone();
                p.name = format!("fleet_wheel_{i}");
                p.material += material;
                let orient = |v: Vec3| if style == 1 { v } else { vec3(v.z, v.y, -v.x) };
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let flip = |v: Vec3| vec3(v.x * side, v.y, v.z * side);
                p.places.iter_mut().for_each(|v| *v = turn.transpose() * (center + flip(orient(*v)) * diameter));
                p.normals.iter_mut().for_each(|v| *v = turn.transpose() * flip(orient(*v)));
                model.pieces.push(p);
            }
        }
        let materials = model.materials.iter().enumerate().map(|(i, m)| {
            let side = if i == 0 { 2048 } else if i == 1 || i == material { 1024 } else { 256 };
            (m.name.clone(), side)
        }).collect();
        cars.push((Spec { name, folder: file, ahead, scale, dimensions: size.to_array(), materials }, model));
    }
    Ok(cars)
}
