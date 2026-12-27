//! Writes the cards with leaves and flowers, and the trees that carry them, as
//! pictures without the light of the game, to judge their shapes by eye:
//! `cargo run --release -p studio-assets --example sprays -- FOLDER [SIDE]`

use std::path::Path;

use studio_assets::mesh::{Detail, Mesh};
use studio_assets::{Image, downloads, foliage, plants, sheet, sprays};

fn main() {
    let mut words = std::env::args().skip(1);
    let folder = words.next().expect("a folder");
    let side: u32 = words.next().and_then(|it| it.parse().ok()).unwrap_or(1024);
    let show = |name: &str, picture: &Image| {
        picture.write_for_viewing(&Path::new(&folder).join(format!("{name}.png"))).expect("it can be written");
    };
    let plain = |light: u8| Image { width: 4, height: 4, pixels: vec![[light, light, light, 255]; 16] };
    // The layers in the order of studio_assets::plants.
    let mut layers = vec![plain(188), plain(128), plain(128)];
    let kinds = [
        ("broad", &sprays::BROAD),
        ("fig", &sprays::FIG),
        ("", &sprays::FIG),
        ("feather", &sprays::FEATHER),
        ("glossy", &sprays::GLOSSY),
        ("long", &sprays::LONG),
        ("toothed", &sprays::TOOTHED),
    ];
    for (index, (name, kind)) in kinds.into_iter().enumerate() {
        if name.is_empty() {
            layers.push(plain(188));
            continue;
        }
        let [colours, _] = sprays::sprays(&downloads(), 1 + index as u32 * 8, side, kind).expect("run scripts/fetch-assets.py first");
        show(&format!("card-{name}"), &colours);
        layers.push(colours);
    }
    let [colours, _] = sprays::blooms(&downloads(), side).expect("run scripts/fetch-assets.py first");
    show("card-blooms", &colours);
    layers.push(colours);

    let photo = Image::read(&downloads().join(foliage::PIGMENT)).expect("run scripts/fetch-assets.py first");
    let made = [("banana", foliage::banana(&photo, side)), ("leaflet", foliage::leaflet(&photo, side)), ("sheaths", foliage::sheaths(side))];
    for (name, [colours, normals]) in made {
        show(&format!("card-{name}"), &colours);
        show(&format!("card-{name}-normals"), &normals);
        layers.push(colours);
    }

    type Make = fn(u32, Detail) -> Mesh;
    let grown: [(&str, u32, Make); 14] = [
        ("canopy_tree", 1, plants::canopy_tree),
        ("round_tree", 4, plants::round_tree),
        ("slim_tree", 7, plants::slim_tree),
        ("banyan", 1, plants::banyan),
        ("flame_tree", 1, plants::flame_tree),
        ("column_tree", 1, plants::column_tree),
        ("frangipani", 1, plants::frangipani),
        ("coconut_palm", 1, plants::coconut_palm),
        ("coconut_palm-2", 3, plants::coconut_palm),
        ("banana", 1, plants::banana),
        ("banana-2", 2, plants::banana),
        ("shrub", 1, plants::shrub),
        ("shrub-pink", 11, plants::shrub),
        ("shrub-large", 31, plants::shrub),
    ];
    for (name, seed, make) in grown {
        let counts = Detail::ALL.map(|it| make(seed, it).triangles());
        println!("{name}: {counts:?}");
        show(name, &sheet::portrait(&make(seed, Detail::Full), &layers, 640));
        show(&format!("{name}-low"), &sheet::portrait(&make(seed, Detail::Low), &layers, 320));
    }
}
