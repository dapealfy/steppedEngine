//! Lists the junctions of the island that have traffic lights, with their roads, how
//! long each of those has green, where its lights stand, and which other roads join
//! it between those and the junction.
//! `cargo run --release -p studio-core --example signal_check`

use studio_core::*;

fn main() {
    let scene = Scene::island();
    let network = Network::of(&scene);
    let name = |way: usize| scene.roads.iter().find(|it| it.id == network.ways[way].id).map_or("?", |it| it.name.as_str());
    for signal in &network.signals {
        let first = signal.approaches[0].timing;
        println!("[{:6.0}, {:6.0}]  a round takes {} s", signal.place.x, signal.place.y, first.cycle);
        for it in &signal.approaches {
            let way = &network.ways[it.way];
            let ahead = it.ahead(&network);
            let from = match (ahead.x.abs() > ahead.y.abs(), ahead.x > 0.0, ahead.y > 0.0) {
                (true, true, _) => "west",
                (true, false, _) => "east",
                (false, _, true) => "north",
                (false, _, false) => "south",
            };
            let lights = it.before(it.lights());
            let place = way.course.at(lights).place;
            let stands = if network.is_parted(it) { "on the middle" } else { "at the kerb" };
            println!(
                "    from the {from:5}  {:?} {:.1} m, middle {:.1} m, green {} s from {} s on, {} {stands} at [{:.0}, {:.0}]  {}",
                way.kind,
                2.0 * way.half,
                2.0 * way.median,
                it.timing.green,
                it.timing.start,
                if it.crossing { "crossing," } else { "no crossing," },
                place.x,
                place.y,
                name(it.way),
            );
            let (near, far) = (it.before(0.0).min(it.stop()), it.before(0.0).max(it.stop()));
            for other in network.junctions(it.way) {
                let (from, to) = (other.from as f32 + 0.5, other.to as f32 + 0.5);
                if to > near && from < far {
                    let away = (0.5 * (from + to) - it.before(0.0)).abs();
                    println!("        {:?} {} joins {away:.0} m before it", network.ways[other.with].kind, name(other.with));
                }
            }
            let left = if it.forward { it.stop() } else { way.course.length - it.stop() };
            if left < 8.0 {
                println!("        only {left:.0} m to wait");
            }
        }
    }
    let approaches: usize = network.signals.iter().map(|it| it.approaches.len()).sum();
    println!("\n{} junctions with lights, {approaches} roads that lead up to them", network.signals.len());
}
