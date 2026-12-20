# Assets

Every texture, model and font that ships with the app or is downloaded for it, with its source and license.

## Fonts

| Asset | Used for | Source | License |
| --- | --- | --- | --- |
| Ubuntu Light, Hack, Noto Emoji, emoji-icon-font | fallback typefaces, compiled into the app by egui | [epaint_default_fonts](https://crates.io/crates/epaint_default_fonts) 0.38.1 | Ubuntu Font License 1.0; MIT and Bitstream Vera; SIL OFL 1.1; MIT |

San Francisco, the Mac's own typeface, is read from the system at run time. It is not copied or distributed.

## Textures and models

All of them come from [Poly Haven](https://polyhaven.com) and are [CC0](https://creativecommons.org/publicdomain/zero/1.0/). They are not in this repository: `scripts/fetch-assets.py` downloads what [assets/sources.json](assets/sources.json) lists into `assets/downloads`, and `cargo run --release --bin prepare-assets` turns that into `assets/library`.

| Textures | Used for | By |
| --- | --- | --- |
| dense_sand, aerial_beach_01 | sand, up close and from further away | Dimitrios Savva; Rob Tuytel |
| forrest_ground_01, rocky_terrain_02 | grass | Rob Tuytel; Amal Kumar |
| forest_leaves_02 | the floor of the forest | Rob Tuytel |
| mud_forest, dirt_aerial_02 | soil | eye-candy.xyz; Rob Tuytel |
| rock_face_03, coast_land_rocks_01 | rock | Dario Barresi, Rico Cilliers; Rob Tuytel, Rico Cilliers |
| mossy_rock, aerial_rocks_02 | mossy rock | Rob Tuytel |
| rocky_trail, aerial_ground_rock | scree | Amal Kumar; Rob Tuytel |
| dry_river_pebbles | pebbles | Amal Kumar |
| snow_02, snow_field_aerial | snow | Rob Tuytel |
| palm_tree_bark | coconut palms | Dimitrios Savva, Rico Cilliers |
| chinese_hackberry_bark | broad-leaved trees | Charlotte Baglioni |
| tarred_gravel, aerial_asphalt_01 | asphalt, up close and from further away | Dimitrios Savva; Rob Tuytel |
| asphalt_02 | old, cracked asphalt | Rob Tuytel |
| asphalt_pit_lane | patches of fresh asphalt | Dimitrios Savva |
| road_damaged | potholes | Dimitrios Savva |
| concrete_pavers | pavements in towns | Amal Kumar |
| dirty_concrete | kerbs, gutters, bridges | Rob Tuytel |

| Models | Used for | By |
| --- | --- | --- |
| fern_02, calathea_orbifolia_01, anthurium_botany_01, weed_plant_02, nettle_plant, pachira_aquatica_01 | undergrowth | Rob Tuytel, Rico Cilliers |
| rock_moss_set_01, rock_moss_set_02 | mossy rocks | Kless Gyzen |
| boulder_01 | boulders | Rico Cilliers |
| dead_tree_trunk | fallen logs | Rob Tuytel |

Palms, banana plants, trees, grass and taro are made by the app itself, and so are the textures of their leaves.
