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
| asphalt_pit_lane | patches of fresh asphalt | Dimitrios Savva |
| road_damaged | potholes | Dimitrios Savva |
| concrete_pavers | pavements in towns | Amal Kumar |
| dirty_concrete | kerbs, gutters, bridges | Rob Tuytel |
| painted_plaster_wall, worn_mossy_plasterwall | walls of houses | Amal Kumar |
| red_brick, stone_tile_wall, volcanic_rock_tiles | brick, stone and rubble walls | Rob Tuytel; Charlotte Baglioni; Charlotte Baglioni |
| roof_09, roof_tiles, thatch_roof_angled | tiled and thatched roofs | Rob Tuytel; Stephan Seeliger; Rob Tuytel, Dimitrios Savva |
| wood_planks, bamboo_wall_02 | wood and bamboo | Amal Kumar |
| worn_corrugated_iron, painted_metal_shutter | iron roofs and shop shutters | Jenelle van Heerden, Dimitrios Savva; Dario Barresi, Rico Cilliers, Charlotte Baglioni |
| terracotta_floor_tiles, concrete_pavement | floors and yards | Dimitrios Savva; Charlotte Baglioni |

| Models | Used for | By |
| --- | --- | --- |
| fern_02, calathea_orbifolia_01, anthurium_botany_01, weed_plant_02, nettle_plant, pachira_aquatica_01 | undergrowth | Rob Tuytel, Rico Cilliers |
| rock_moss_set_01, rock_moss_set_02 | mossy rocks | Kless Gyzen |
| boulder_01 | boulders | Rico Cilliers |
| dead_tree_trunk | fallen logs | Rob Tuytel |

Palms, banana plants, trees, mast trees, frangipani, shrubs, grass and taro are made by the app itself, and so are the textures of their leaves. So are all houses, temples, bridges and the monument in Renon.

## Banners and signs

Every business, brand and price on the signs is made up. `scripts/make-signs.py` draws the pages in `assets/town`, and they are kept in this repository.

The food, drinks and other things on them were photographed for this app with [Blender](https://www.blender.org) by `scripts/products/render.py`, and the pictures are kept in `assets/town/products`. Most of what they show is modelled there. These parts are scans from [Poly Haven](https://polyhaven.com), all [CC0](https://creativecommons.org/publicdomain/zero/1.0/), which `scripts/products/fetch.py` downloads:

| Models | By |
| --- | --- |
| food_apple_01, food_avocado_01, food_kiwi_01, food_lime_01, food_lychee_01, food_pomegranate_01 | Oliver Harries |
| bananas, hamburger_buns | Alexander Shulha |
| lemon, strawberry_chocolate_cake, wooden_bowl_02, wooden_cutting_board | Kuutti Siitonen |
| croissant | Greg Zaal, Dario Barresi |
| carved_wooden_plate | Jan Martens |
| tea_set_01 | James Ray Cock, Rico Cilliers, Jurita Burger |
| wine_bottles_01 | Rico Cilliers, Jurita Burger |
| potted_plant_01 | Rico Cilliers |
| Camera_01 | Rajil Jose Macatangay |
| round_spectacles | Sean Buckley |
| studio_small_09, the light of the studio | Sergej Majboroda |

The landscapes on the signs are pictures of the app's own island. The lettering uses typefaces from [Google Fonts](https://github.com/google/fonts), which `scripts/banners/kit.py` downloads and which are not in this repository:

| Typefaces | License |
| --- | --- |
| Abril Fatface, Alfa Slab One, Anton, Archivo Black, Bangers, Bebas Neue, Black Ops One, Bungee, Caveat Brush, DM Serif Display, Great Vibes, Kaushan Script, Knewave, Lilita One, Lobster, Pacifico, Playfair Display SC, Poppins, Righteous, Rye, Sacramento, Shrikhand, Staatliches, Titan One | SIL Open Font License 1.1 |
| Luckiest Guy, Permanent Marker, Syncopate | Apache License 2.0 |
