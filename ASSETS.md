# Assets

Every texture, model and font that ships with the app or is downloaded for it, with its source and license.

## Fonts

| Asset | Used for | Source | License |
| --- | --- | --- | --- |
| TeX Gyre Heros, regular and bold | everything that is written on the screen, in the game and in the studio | [CTAN](https://ctan.org/pkg/tex-gyre-heros), version 2.004, by B. Jackowski and J. M. Nowacki for the TeX users groups | [GUST Font License](crates/app/fonts/GUST-FONT-LICENSE.txt): free, also in a game that is sold |
| Ruso, regular and bold | only the sign for money, a K with two lines at its sides | drawn for this game by [ruso.py](scripts/fonts/ruso.py), out of nothing else | ours |
| Anton | the titles of missions and chapters, and the numbers on the banknotes | [Google Fonts](https://github.com/googlefonts/AntonFont), version 2.116, by Vernon Adams | [SIL OFL 1.1](crates/app/fonts/ANTON-OFL.txt) |
| Ubuntu Light, Hack, Noto Emoji, emoji-icon-font | fallback typefaces, compiled into the app by egui | [epaint_default_fonts](https://crates.io/crates/epaint_default_fonts) 0.38.1 | Ubuntu Font License 1.0; MIT and Bitstream Vera; SIL OFL 1.1; MIT |

The user wished for Neue Haas Grotesk, which has to be paid for. That typeface was renamed Helvetica in 1960, and TeX Gyre Heros is a free drawing of Helvetica. The files lie in `crates/app/fonts` and are compiled into the app.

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
| island_tree_01 (pictures of its leaves only) | leaves of mangoes, figs and banyans | Rob Tuytel, Rico Cilliers |
| jacaranda_tree (the same) | feathery leaves of rain trees and flame trees | Rico Cilliers, Rob Tuytel |
| shrub_01, shrub_02, shrub_03 (the same) | leaves of shrubs, mast trees and slim trees | Rico Cilliers |
| periwinkle_plant (the same) | flowers of frangipani, bougainvillea and flame trees, recoloured | Amal Kumar |

Palms, banana plants, trees, mast trees, frangipani, shrubs, grass and taro are made by the app itself. The leaves and flowers of trees, mast trees, frangipani and shrubs are photographs of the list above, which `crates/assets/src/sprays.rs` lays out as sprays on twigs; the textures of all other leaves are made by the app, those of palms and bananas with the pigment of anthurium_botany_01. So are all houses, temples, bridges and the monument in Renon.

## Cars, boats and the scooter

All 33 of them carry names of our own: no make, model, badge or number plate on them is real (the user's wish). Their shapes come from models on [Sketchfab](https://sketchfab.com) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), which allows using and changing them, also in a game that is sold, as long as their makers are named and the changes are mentioned. **Whoever gets the game has to get this list as well**, for example on a page of credits.

What was changed on all of them: lettering and emblems are taken off, the paint, the glass, the lamps, the badge and the plates are new, and they are cut into parts that can move and come loose. Some got a grille, a steering wheel or an interior that they didn't have. What exactly was done stands in `crates/assets/src/garage`: `alike.rs` for the cars of Daniel Zhabotinsky, `others.rs` for the scooter and the boats, `recipes.rs` for the first four.

| In the game | Made from | By |
| --- | --- | --- |
| Suryaka Rimba | [this model](https://sketchfab.com/3d-models/urban-10-low-poly-model-2866efdfa943484391ef8313768e074d) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Suryaka Penyu | [this model](https://sketchfab.com/3d-models/asia-towner-daihatsu-hijet-05af2473934e4bc68975fa89f842481c) | [Red Fox / nokillnando](https://sketchfab.com/nokillnando) |
| Suryaka Semut | [this model](https://sketchfab.com/3d-models/asian-mini-truck-b5a40b838b414d248db2d2fab6a2bb56) | [Evan Hiltz](https://sketchfab.com/evan.hiltz) |
| Suryaka Jalak | [this model](https://sketchfab.com/3d-models/2011-13-toyota-kijang-innova-20-g-tgn40-3069bcbb3ee843a0bd2aa148c7a43130) | [boiled fish, untitled.vvti (@iwak.rebus)](https://sketchfab.com/iwak.rebus), who asks to be named by this user name, and that the model itself isn't sold on |
| Falkstad Knapp | [this model](https://sketchfab.com/3d-models/british-compact-67-low-poly-model-1269720ec7b84c899eac77c1d325141e) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Falkstad Nordlys | [this model](https://sketchfab.com/3d-models/07-generic-coupe-low-poly-model-22abe5284d4c4b55920b8462eb24a8c1) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Falkstad Skarv | [this model](https://sketchfab.com/3d-models/volkswagen-corrado-vr6-low-poly-model-2e14302c06b546b0821af441da718b68) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Falkstad Vind | [this model](https://sketchfab.com/3d-models/city-compact-95-low-poly-model-122a22d210234596ad23623588d0d166) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Kitamori Akane | [this model](https://sketchfab.com/3d-models/japanese-sedan-86-low-poly-model-5c17c582ef9549798f694b660feea42a) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Kitamori Hibari | [this model](https://sketchfab.com/3d-models/datsun-510-bluebird-wagon-low-poly-model-eea2291a90f04a4b860c9e74be14f2d6) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Kitamori Iwao | [this model](https://sketchfab.com/3d-models/lightbody-pickup-85-low-poly-model-67beae18c3d24be68f9c8f0ec382d8e3) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Kitamori Kogane | [this model](https://sketchfab.com/3d-models/generic-sedan-2010-low-poly-model-7fd6e15785fa4aa9bfd6e31eb7c97ba6) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Kitamori Kotori | [this model](https://sketchfab.com/3d-models/modern-hatchback-low-poly-model-055ff8a21b8d4d279debca089e2fafcd) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Kitamori Shigure | [this model](https://sketchfab.com/3d-models/toyota-ae86-trueno-initial-d-spec-59a0eaaa2af144b2956957e7032d0221) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Kitamori Tagaya | [this model](https://sketchfab.com/3d-models/generic-90s-light-pickup-low-poly-model-6c48c94be8974dc7a5932f697c0ba68f) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Suryaka Capung | [this model](https://sketchfab.com/3d-models/smart-fortwo-w451-low-poly-model-25c6874d173a4f6ca63e150bbd505686) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Suryaka Kerbau | [this model](https://sketchfab.com/3d-models/90-light-commercial-truck-low-poly-model-663a0953c038434a918cb85725c88ffa) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Suryaka Landak | [this model](https://sketchfab.com/3d-models/british-compact-car-low-poly-model-e9dd83b45ce841ac85da3feaa02b9274) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Tolliver Ambrose | [this model](https://sketchfab.com/3d-models/88-american-sedan-low-poly-model-8509a7f82665442592627940b7a1cfab) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Tolliver Bluestem | [this model](https://sketchfab.com/3d-models/compact-pickup-78-low-poly-model-30700a84311c4bea9ef722f0773ce92a) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Tolliver Brimstone | [this model](https://sketchfab.com/3d-models/american-muscle-71-low-poly-model-955edc733c6d44fabc0ad7c246a15896) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Tolliver Caldera | [this model](https://sketchfab.com/3d-models/60s-classic-american-suv-low-poly-model-22015d1863d6455aa31cfd738b972c50) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Tolliver Harrow | [this model](https://sketchfab.com/3d-models/80-american-sedan-low-poly-model-892b2684fb37442299bfad9222cf331c) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Tolliver Longpine | [this model](https://sketchfab.com/3d-models/jeep-cj6-extended-low-poly-model-22732575b0644cc9b65cf21857288189) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Tolliver Tidewater | [this model](https://sketchfab.com/3d-models/old-chevy-van-low-poly-model-09d718c9cf72401b8534d265a06a803f) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Verrani Brina | [this model](https://sketchfab.com/3d-models/italian-group-a-89-hot-hatch-low-poly-model-97b15b067111443ebe05840137b49c65) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Verrani Falena | [this model](https://sketchfab.com/3d-models/opel-speedster-low-poly-model-82fd2008ce304df688ec4dfcd42d41ce) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Verrani Strega | [this model](https://sketchfab.com/3d-models/prototipo-speciale-95-low-poly-model-3ab977050c334c13b6abb5de078b4957) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Verrani Tafano | [this model](https://sketchfab.com/3d-models/generic-group-b-hatchback-d78bdfc34e024ac7926853f9ae863190) | [Daniel Zhabotinsky](https://sketchfab.com/DanielZhabotinsky) |
| Suryaka Lebah, a scooter | [this model](https://sketchfab.com/3d-models/vino-2205f4e69bc64df3aab03c71ab9d7492) | [minghauLoh](https://sketchfab.com/minghau) |
| Falkstad Torsk, a boat with a cabin | [this model](https://sketchfab.com/3d-models/wilson-flyer-a349e1d3445e4a1fbde98dd7e3463a8a) | [BoatUS Foundation](https://sketchfab.com/boatusfoundation) |
| Verrani Ricciola, an inflatable boat | [this model](https://sketchfab.com/3d-models/zodiac-c95fc3bf29e947bfb9f12a8d68066ccc) | [DenisGLabrecque](https://sketchfab.com/DenisGLabrecque) |
| Segara Camar, a canoe with outriggers | [this model](https://sketchfab.com/3d-models/canoe-outrigged-1f9c4d08a8a34107a0593976429b2c77) | [dwiseftiaji](https://sketchfab.com/dwiseftiaji) |

They are not in this repository. `scripts/fetch-cars.py` downloads the 29 that [assets/cars.json](assets/cars.json) lists into `assets/downloads/cars`, 187 MB. Nobody has to sign in for that: they come from [Objaverse](https://huggingface.co/datasets/allenai/objaverse), in which the Allen Institute for AI has collected free models from Sketchfab, each with its maker and its license written into the file. The collection itself is under [ODC-By 1.0](https://opendatacommons.org/licenses/by/1-0/). The first four of the table come from Sketchfab itself, which only hands them out to somebody who is signed in: download each as GLB into a folder of its own, `assets/downloads/cars/rimba`, `penyu`, `semut` and `jalak`. After that, `cargo run --release --bin prepare-assets -- cars` packs all of them.

The names were chosen without looking them up in a register of trademarks, and the shapes still remind of real cars. Both should be looked at before the game is sold.

The game doesn't use the models from Tripo in `assets/cars` any more: the user didn't like how they looked (2026-12-24). The code that prepared them lies beside them as `fleet.rs` and isn't part of any program.

## The player's character

The man whom the player controls is a model that [Tripo Studio](https://studio.tripo3d.ai) made on 2026-12-23 in the user's account, from a picture that the user sent. His shirt, his shorts and his shoes were made there too, from descriptions, and nothing on them stands for a real brand. [scripts/character/player/tripo.json](scripts/character/player/tripo.json) lists all four by their numbers in that account. The files are not in this repository: they belong into `assets/downloads/tripo`, 22 MB, and `scripts/character/player/make.py` turns them into the character for the game.

The light blue shirt that he wears from the first chapter on, `assets/people/kupang-shirt.glb`, is made of `m-batik-shirt.glb`, one of the [forty pieces of clothing](#people) that the people in the streets wear. Only the shape of that model is left. `make.py` with `--shirt blue` makes it one size too large and lets it fall over his shoulders as cloth, in Blender; its colour, its seams, its creases and its buttons are new, and there is no mark on it.

**Before the game is sold,** two things have to be clear: which plan these models were made on, as with those of the [people](#people) below, and whose picture it was, and whether it shows a real person. That is not recorded here.

His bones, his eyes, his beard and his brows come from the character before him, whom the user made for this game with Codex, in Blender: `assets/people/kupang.blend`. That one is nobody in particular. His body began as the base mesh of [MakeHuman](https://static.makehumancommunity.org/) with its bone weights, brought along by the Blender add-on [MPFB 2](https://github.com/makehumancommunity/mpfb2), and both are [CC0](https://creativecommons.org/publicdomain/zero/1.0/). The colours of his face and skin come from pictures that the user had generated. His hair and clothes were made for him.

How he moves was recorded from real people at [Carnegie Mellon University](http://mocap.cs.cmu.edu), who let anybody use it, in products that are sold as well. The files are the [BVH conversion by Bruce Hahne](https://github.com/una-dinosauria/cmu-mocap), who adds no conditions of his own. Some copies of the recordings add that they may not be sold by themselves. The university asks for this line, which belongs into the credits of the game:

> The data used in this project was obtained from mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217.

The recordings are not in this repository: `scripts/fetch-moves.py` downloads the 109 that [assets/moves.json](assets/moves.json) lists into `assets/downloads/moves`, 84 MB. `scripts/character/capture.py` fits what the game needs of them to his body, `assets/people/kupang-moves.glb`, and `cargo run --release --bin prepare-assets -- people` packs him and his moves into `assets/library/people.pack`.

What he and the others do in the prologue, from a telephone call to a night on a bench, is made by `scripts/character/acts/make.py`. It begins with those recordings, and with six clips that [Tripo Studio](https://studio.tripo3d.ai) made on 2026-12-24 in the user's account, each from a description; for these too, look up [before the game is sold](#people) on which plan they were made. What nobody has recorded is set by hand, bone by bone. [scripts/character/acts/tripo.json](scripts/character/acts/tripo.json) lists the clips by their numbers, with the words that made them. The files are not in this repository: they belong into `assets/downloads/acts`, 5 MB. What comes out lies in `assets/people/acts`, and `cargo run --release --bin prepare-assets -- acts` packs it into `assets/library/acts.pack`.

The hand that holds his phone in front of his eyes is one of its own, `assets/people/hand/phone-hand.glb`, because it is seen from so close by. `scripts/character/phone-hand/make.py` makes it in Blender: the arm of [MakeHuman](https://static.makehumancommunity.org/) as MPFB 2 brings it along (CC0, as above), bent around the phone and made finer, with skin, nails and creases painted by the script in the colour of his own arms. The phone in it is ours and looks like none that one can buy. `cargo run --release --bin prepare-assets -- hand` packs both into `assets/library/hand.pack`.

## People

The thirty people in the streets and in the club, and their forty pieces of clothing, are models that [Tripo Studio](https://studio.tripo3d.ai) made on 2026-12-23 in the user's account: the people from three sheets of pictures that the user sent, the clothes from descriptions. They are nobody in particular, and nothing on their clothes stands for a real brand. [scripts/character/npcs/tripo.json](scripts/character/npcs/tripo.json) lists all of them by their numbers in that account, where they are called `npc-…` and `outfit-…`. The files are not in this repository: they belong into `assets/downloads/npcs/people` and `outfits`, 71 MB.

The six people of the story are models from the same account, made on 2026-12-24 from descriptions: head and shoulders of each of them, and four garments that only they wear. They are nobody in particular, and nothing on them stands for a real brand: RydeGo is invented. [scripts/character/npcs/tripo.json](scripts/character/npcs/tripo.json) lists them under `cast` and `cast-outfits`. The files belong into `assets/downloads/npcs/cast` and `outfits`, about 100 MB.

Two more people of the story, Ibu Komang and Kadek, were made on 2026-12-24 from what was there already, and nothing was bought or downloaded for them. The skin of their faces is that of the models of Bu Tini and Udin, pulled over the shape of two of the people in the streets, `southeastasian-f-medium` and `eastasian-m-long`, and their ears are Udin's. Their hair is our own: `scripts/character/npcs/cast_hair.py` lays it lock by lock. Kadek's jacket is cut out of the same model as Udin's (`m-rider-jacket`), with colours and dirt of its own.

Rusli, the foreman on the pier, was made the same way on 2026-12-25: the skin and the ears are Pak Nyoman's, the shape of his face is that of `southeastasian-m-medium`. His undershirt and his shorts are the tank top and the cargo shorts of the streets with new pictures (`scripts/character/npcs/cast_worn.py`), and his towel and his rubber boots are our own.

Lex, the DJ, was made on the same day: Pak Gede's skin and ears, and the face of `european-m-medium`. His shirt is the linen shirt of the streets with a new picture, his hair, his sunglasses and the bands around his wrist are our own. Nothing on them stands for a real brand or a real festival.

**Before the game is sold,** look up in the account which plan these models were made on, and whether they are private. Tripo's own pages don't agree with each other about models from the free plan: by [Pricing & Credits](https://www.tripo3d.ai/product-doc/studio/getting-started/pricing-credits) they may be used commercially if Tripo is named, and by the [help centre](https://www.tripo3d.ai/help/billing/free-plan-features-and-trial-information) not at all. On a paid plan the rights depend on whether a model is set to private. This is from summaries of these pages of 2026-12-23, because they can't be opened by a program.

`scripts/character/npcs/make.py` turns them into people for the game: it finds the average body of all men and of all women, fits every garment to these two, hangs everything on the game's own bones and paints new pictures. The shape that it begins with, the hands and the weights of the bones come from the base mesh of [MakeHuman](https://static.makehumancommunity.org/), as the Blender add-on [MPFB 2](https://github.com/makehumancommunity/mpfb2) brings it along. Both are [CC0](https://creativecommons.org/publicdomain/zero/1.0/), as [MakeHuman explains](https://static.makehumancommunity.org/about/license.html): they may be changed and sold with a game, and nobody has to be named. The code of the add-on is under the GPL, but none of it is in the game or in this repository. The shoes and the phone are our own. `cargo run --release --bin prepare-assets -- crowd` packs all of it into `assets/library/npcs.pack`.

The ten people from before are not in the game any more. `scripts/character/crowd` made them from the same base mesh, and what it made lies in `assets/people/crowd`.

## Props

The boats, the bench, the crates, the airliner and the other single things that `crates/town/src/props.rs` lists are models that [Tripo Studio](https://studio.tripo3d.ai) made on 2026-12-24 in the user's account, each of them from a description. Whatever is made since then is modelled by hand in Blender, by a script for each thing in [scripts/props/models](scripts/props/models): the RydeGo helmet, whose size was taken from Rafael's head. They are no real makes, and nothing on them stands for a real brand or place. [scripts/props/recipes](scripts/props/recipes) has a file for each: its number in that account, the words that made it, and what was changed on it for the game. The models as they came are not in this repository: they belong into `assets/downloads/props`, about 300 MB.

Those by hand that belong to the scene in the yard of the club:

- `hoe`: a cangkul, a hoe of the islands, with wet earth on its blade. All of it is made by [hoe.py](scripts/props/models/hoe.py).
- `lantern`: a storm lantern with chipped red paint, made by [lantern.py](scripts/props/models/lantern.py). Its proportions are those of [Lantern_01](https://polyhaven.com/a/Lantern_01) by Rajil Jose Macatangay (CC0, Poly Haven).
- `rucksack`: a cheap school rucksack, half full, that lies on its back. Its cloth is cut, sewn and dropped onto what is in it by [rucksack.py](scripts/props/models/rucksack.py), and is light grey, so that the game can dye it.
- `parcel`: a parcel in brown paper with tape and string and a torn corner, made by [parcel.py](scripts/props/models/parcel.py).

The places of chapter 1 (Warung Komang, the cinema Utara, the pawnshop) brought more of them. Made by hand, one script each in [scripts/props/models](scripts/props/models): `stool`, `stove`, `wok`, `ricecooker`, `fan` and `cinemaseat`. The others are models from [Poly Haven](https://polyhaven.com), all of them [CC0](https://creativecommons.org/publicdomain/zero/1.0/): they may be changed and sold with a game, and nobody has to be named. Each has its page at `polyhaven.com/a/` and its name. They were thinned out, and names of makes that could be read on some of them were painted over.

| Prop | Model | By |
| --- | --- | --- |
| whitechair | plastic_monobloc_chair_01 | Kuutti Siitonen |
| gastank | small_lpg_tank | Ulan Cabanilla |
| thermos | plastic_thermos | PierreB3D |
| enamelpot | pot_enamel_01 | Kuutti Siitonen |
| plasticcrate | plastic_crate_02 | Fabi_G |
| generator | portable_generator | James Ray Cock |
| torch | pastic_torch_6v | James Cocks |
| ukulele | Ukulele_01 | Joseph Burgan |
| laptop | classic_laptop | Arrangemonk |
| camera | Camera_01 | Rajil Jose Macatangay |
| drill | Drill_01 | Fernando Quinn |
| cassetteplayer | cassette_player | Oday Abuzaeed |
| alarmclock | alarm_clock_01 | Yann Kervran, James Ray Cock |
| ceilingfan | ceiling_fan | Ulan Cabanilla |
| oldtelevision | Television_01 | Gabriel Radić |
| television | television_02 | Benny Weimer |
| boombox | boombox | Thomas Paul Mouilleron |
| cashregister | CashRegister_01 | Joe Seabuhr |
| suitcase | vintage_suitcase | Maximilian Schuster |

**Before the game is sold,** the same has to be looked up for those from Tripo Studio as for the [people](#people).

`scripts/props/make.py` turns such a model, or one from Blender (`build NAME`), which has up to two million triangles, into a prop: four versions for different distances, from 4 to 40 thousand triangles down to a few hundred, each with a picture of its own that is painted from the fine model. It says at its top how to add another one. The results lie in `assets/town/props`, and `cargo run --release --bin prepare-assets -- props` packs them into `assets/library/props.pack`.

## Voices

What people say was written for this game: `scripts/voices/lines.json`. Twelve people who don't exist speak it: [VoxCPM2](https://huggingface.co/openbmb/VoxCPM2) by OpenBMB made their voices up from a description each, and nobody was recorded or imitated for them. The model is free under the [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0), and its page says that it may be used commercially. It also asks for what it speaks to be labelled as made by an AI, so **the credits of the game should say that the voices of the people in the streets are.**

It ran on the user's Mac on 2026-12-23 and 24, in the [8-bit version for MLX](https://huggingface.co/mlx-community/VoxCPM2-8bit) with [mlx-audio](https://github.com/Blaizzy/mlx-audio) (MIT). Neither the model, 3.2 GB, nor the recordings are in this repository. `scripts/voices/speak.py` says at its top how to get the model and speaks the lines, one WAV file each, into `assets/downloads/voices`, and `prepare-assets -- voices` packs them into `assets/library/voices.pack`. Until 2026-12-23 the voices of macOS stood in for them, whose [licence](https://www.apple.com/legal/sla/docs/macOSTahoe.pdf) allows them for private use only. None of those are left.

The people who speak in the story, Rafael first among them, were made by the same model on 2026-12-24 and 25, each from a description in `scripts/voices/cast.py`, and nobody was recorded or imitated for them either. What they say was written for this game: the files ending with `-lines.json` in `assets/story`. **The credits should name them too: "The voices were made by an AI (VoxCPM2)."** The few sentences each of them is known by are in this repository, in `assets/voices`, and `scripts/voices/story.py` speaks everything else from those into `assets/downloads/story/voice`. How Rafael sounds and how to make a new line for him is written in [docs/voice-rafael.md](docs/voice-rafael.md).

## Sounds

The thump of a crash is the car door from the list below, slowed down. Bursting glass and scraping metal are worked out by `crates/assets/src/crashes.rs` and come from no recording. All others but one are field recordings from the sound map [radio aporee](https://aporee.org/maps/), which [archive.org](https://archive.org/details/radio-aporee-maps) keeps, marked there as in the public domain ([Public Domain Mark 1.0](https://creativecommons.org/publicdomain/mark/1.0/)). The gamelan is from [Wikimedia Commons](https://commons.wikimedia.org) and is [CC0](https://creativecommons.org/publicdomain/zero/1.0/). They are not in this repository: `scripts/fetch-sounds.py` downloads what [assets/sounds.json](assets/sounds.json) lists into `assets/downloads/sounds`, 215 MB, and `prepare-assets -- sounds` cuts loops and single sounds out of them for `assets/library/sounds.pack`. The exhaust, the tyres, the wind around the car and the thud of a step on hard ground are made by the app itself.

The music and the sounds of the story were made for this game too, by `scripts/story/score.py` and `scripts/story/effects.py`, into `assets/downloads/story/sound`. The bamboo in the music is the gamelan of the list, cut into its single notes; strings, basses, the guitar and the gong are calculated. So is the horn of the ferry, and what is electric: tones on the phone, the ringtone, a phone that shakes, the hum of the neon sign. All other sounds are made of recordings of the list: blows, the boot, the shutter and the wheels that touch down of the car park, the blows also of the steps on gravel and in leaves, the fall into the rice of splashes, steps in grass and leaves, the airliner of the waterfall, the lighter of gravel and wind, the zip of the bag and a ticket that is torn off of the latch of the car park and of leaves, banknotes and a folded shirt of leaves, a spoon on a plate and the key of that latch, what is pushed over a table and the ballpoint of the waterfall, a hand that looks for something in a box of the boot of the car park, and the dawn at the harbour of the lagoon, the waves in Crete, the birds of Flores, the rooster and the bamboo rattle.

| Recording | Used for | By |
| --- | --- | --- |
| [Waves on a sandy beach, La Trinité, Martinique](https://archive.org/details/aporee_71030_82837) | surf on sand | Regan Welsh |
| [Waves against rocks, Ajia Rumeli, Crete](https://archive.org/details/aporee_15162_17688) | waves against rocks, splashes of a car | maciej janasik |
| [The Indian Ocean from afar, Quobba, Australia](https://archive.org/details/aporee_53937_61658) | the sea from afar | matthias.feuersenger |
| [Soft waves in a lagoon, Bora-Bora](https://archive.org/details/aporee_54113_61849) | small waves in bays and lakes | matthias.feuersenger |
| [Wind over open land, Tall Grass Prairie, Oklahoma](https://archive.org/details/aporee_38613_44126) | wind | Felix BLUME |
| [Trees in the wind, Sasino, Poland](https://archive.org/details/aporee_18579_21581) | leaves in the wind | maciej janasik |
| [Palm leaves in the wind, Sitra, Bahrain](https://archive.org/details/aporee_33703_38773) | palms in the wind | Chris Weaver |
| [Rain forest in the morning, Abaca, Fiji](https://archive.org/details/aporee_53938_61659) | forests by day | matthias.feuersenger |
| [Insects and birds, Wawomuda, Flores, Indonesia](https://archive.org/details/aporee_33930_39026) | insects by day | carinape |
| [Cicadas at noon, Koh Bulon Lae, Thailand](https://archive.org/details/aporee_16892_19676) | cicadas around noon | carsten stabenow |
| [Ducks and birds in rice paddies, Ubud, Bali](https://archive.org/details/aporee_50167_57241) | rice fields by day | Martin Lauer |
| [A bamboo wind rattle in the paddies, Jatiluwih, Bali](https://archive.org/details/aporee_66135_76456) | bamboo rattles in the fields | Martin Lauer |
| [Water in a channel, Jatiluwih, Bali](https://archive.org/details/aporee_66136_76457) | rivers | Martin Lauer |
| [Frogs and crickets at night, Kemenuh, Bali](https://archive.org/details/aporee_66838_77315) | crickets at night | Martin Lauer |
| [Tree frogs, Ubud, Bali](https://archive.org/details/aporee_20698_24025) | tree frogs at night | dick.valentine.music |
| [Frogs in a pond, Chom Thong, Thailand](https://archive.org/details/aporee_38375_43879) | frogs in the rice at night | golo.foellmer |
| [A tokay gecko, Makassar, Indonesia](https://archive.org/details/aporee_13785_16091) | geckos at night | ini.itu |
| [Siklawica waterfall, Zakopane, Poland](https://archive.org/details/aporee_70170_81768) | waterfalls | alas23/sala |
| [Traffic, Kaohsiung, Taiwan](https://archive.org/details/aporee_18518_21497) | a city from afar | Wu,Tsan-Cheng |
| [Traffic with horns and small engines, Karachi, Pakistan](https://archive.org/details/aporee_33730_38800) | the city | Chris Weaver |
| [Early morning in a village, Shuilin, Taiwan](https://archive.org/details/aporee_30979_50561) | villages | Wu,Tsan-Cheng |
| [A rooster, Berlin, Germany](https://archive.org/details/aporee_66561_76966) | roosters | Peter Stets |
| [Steps on damp sandy gravel, Braunschweig, Germany](https://archive.org/details/aporee_59302_68062) | steps on hard ground, on sand | Peter Cusack |
| [Steps in the grass, Baltimore, Maryland](https://archive.org/details/aporee_61759_71054) | steps on grass | zjiang02 |
| [Steps in dry leaves, Culliford Tree Barrows, Dorset](https://archive.org/details/aporee_30121_34649) | steps below trees | david (divacontemporary) |
| [Stones thrown into water, Currumbin Waters, Australia](https://archive.org/details/aporee_30928_35561) | steps in water | gabrielle.fry21 |
| [A splash at a rock pool, Royal National Park, Australia](https://archive.org/details/aporee_27046_31175) | a big splash | Jeremy Hegge |
| [A car park, Strasbourg, France](https://archive.org/details/aporee_60226_69175) | car doors and bumps | ulrich.lampen |
| [An Opel Astra in a garage, Gorzów Wielkopolski, Poland](https://archive.org/details/aporee_47762_54276) | the starter of the car, its engine stopping, its engine | dymrec |
| [Two men play the gamelan, Bali](https://commons.wikimedia.org/wiki/File:Bali_xylophone.ogg) | the gamelan of temples and halls | thedialogueproject |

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

`assets/town/letters.json` holds the outlines of some letters of Poppins, Caveat Brush and Permanent Marker as triangles, for boards, forms and cards that are built and not printed. `scripts/letters.py` writes it.

## Banknotes

The money of Nirwana is made up: Bank Nirwana, the people on the notes and their names, the signatures, the numbers and every word. `scripts/make-notes.py` draws the seven notes, from 1K to 100K, as the pages `notes-1.jpg` to `notes-7.jpg` in `assets/town`, which are kept in this repository. They copy no real note: only the habits of paper money are the same, a head, a watermark, a thread, fine lines and a colour for every value.

The heads are people from the streets of the game and the views on the backs are places on the island, both photographed by the game itself; these pictures are kept in `assets/town/notes`. The letters are TeX Gyre Heros, Anton and Ruso from `crates/app/fonts`, and Hack from egui. After a change run `cargo run --release --bin prepare-assets -- town`.

## The logo

`scripts/story/logo.py` draws the name of the game in `assets/story/logo` from numbers, after a picture that the user gave: no typeface and no photograph is in it. The walking man is the outline of the player's own character. The pictures are kept in this repository.

## The night club

The club La Selva is modelled on the look of La Favela in Seminyak, after photos of it, but carries nothing of it: its name, signs, film posters, labels, books and music are made up. `scripts/club/drawings.py` and `film.py` draw the pictures in `assets/town/club`, which are kept in this repository, and `music.py` calculates the music.

What else it is made of comes from [Poly Haven](https://polyhaven.com) and is [CC0](https://creativecommons.org/publicdomain/zero/1.0/). `scripts/fetch-assets.py` downloads it with the rest, and `scripts/club/build.py` simplifies it in Blender. Names and labels on the models are painted over when `crates/assets/src/club.rs` packs them. From the lists above it also uses worn_mossy_plasterwall, terracotta_floor_tiles, fern_02, calathea_orbifolia_01, anthurium_botany_01 and pachira_aquatica_01.

| Textures | By |
| --- | --- |
| medieval_red_brick, red_brick_plaster_patch_02, floor_tiles_06, green_rough_planks, roof_slates_02 | Rob Tuytel |
| herringbone_brick_03 | Charlotte Baglioni |
| worn_brick_floor, dark_wooden_planks, damaged_plaster, blue_plaster_weathered, red_plaster_weathered, rusty_painted_metal, marble_mosaic_tiles, mossy_stone_wall, rusty_metal_04 | Amal Kumar |
| old_wooden_floor_02 | Charlotte Baglioni, Jenelle van Heerden |
| weathered_planks | Dario Barresi, Dimitrios Savva |
| wooden_panels, weathered_peeling_timber, rustic_stone_wall, black_painted_planks, worn_plaster_wall | Dimitrios Savva |
| velour_velvet | Rico Cilliers, colormass |
| mossy_cobblestone | Sơn Nguyễn |
| wood_cabinet_worn_long | Dimitrios Savva, Rico Cilliers |

| Models | By |
| --- | --- |
| bar_chair_round_01 | Dairon Sanchez |
| metal_stool_01, round_wooden_table_01, round_wooden_table_02, gothic_coffee_table, wooden_bookshelf_worn, industrial_wall_sconce, ceiling_fan | Ulan Cabanilla |
| painted_wooden_chair_01, mid_century_lounge_chair, hanging_industrial_lamp, industrial_wall_lamp | Kuutti Siitonen |
| dining_chair_02, outdoor_table_chair_set_01, side_table_tall_01, wine_barrel_01, vintage_wooden_drawer_01, wooden_lantern_01, hanging_picture_frame_03, ornate_mirror_01, ceramic_vase_01, ceramic_vase_02, ceramic_vase_04, antique_ceramic_vase_01, wooden_crate_01 | James Ray Cock |
| sofa_02, Sofa_01, ArmChair_01, GreenChair_01, chinese_armchair, chinese_sofa, chinese_stool, painted_wooden_bench, chinese_tea_table, chinese_console_table, chinese_commode, chinese_cabinet, GothicCabinet_01, painted_wooden_cabinet_02, chinese_screen_panels, Chandelier_01, Chandelier_02, Chandelier_03, chinese_chandelier, lantern_chandelier_01 | Kirill Sannikov |
| sofa_03 | Fran Calvente |
| modern_arm_chair_01 | Vibrant Nordic |
| Ottoman_01 | Caspian Fortune |
| BarberShopChair_01 | Fernando Quinn |
| industrial_pipe_lamp | Mateusz Sadek |
| street_lamp_01, street_lamp_02 | Josh Dean |
| vintage_oil_lamp | Monsta3D |
| Lantern_01 | Rajil Jose Macatangay |
| brass_candleholders, horse_head, lion_head, bull_head, brass_goblets, large_castle_door | Tina |
| Television_01 | Gabriel Radić |
| television_02 | Benny Weimer |
| boombox | Thomas Paul Mouilleron |
| filmstrip_projector_8mm | PeterM |
| vintage_grandfather_clock_01 | James Ray Cock, Yann Kervran |
| CashRegister_01 | Joe Seabuhr |
| korean_public_payphone_01 | UM JOORIN |
| vintage_telephone_wall_clock | Adrian C |
| vintage_suitcase | Maximilian Schuster |
| marble_bust_01, brass_pan_01, brass_pot_01, brass_pot_02, brass_vase_01, brass_vase_02, potted_plant_01, potted_plant_02 | Rico Cilliers |
| concrete_cat_statue | Rico Cilliers, Riley Queen |
| fancy_picture_frame_01, fancy_picture_frame_02 | Rico Cilliers, Rob Tuytel |

Its guests dance as nine recordings from Carnegie Mellon University show it: three salsa dances, whose two partners were recorded separately, and three people on their own. See [The player's character](#the-players-character) for where they come from and what their makers ask for. `scripts/fetch-moves.py` downloads them with the others, and `scripts/club/dances.py` cuts them to the beat, into `assets/town/club/dances.bin`.

## Walk-in mini markets and gas stations

The houses are built by `crates/town/src/store.rs` and what belongs to it: `store/room.rs` for a shop, `store/station.rs` for a gas station and `store/letters.rs` for the letters on their boards.

What is printed on them (boards, posters, prices, menus, the cigarette cupboard and the papers) is drawn by `scripts/make-stores.py` from the letters in `scripts/banners`. It writes four pages into `assets/town/stores` and `signs.json` with the outlines of the names, which stand out of the boards up close. Nothing in them comes from anywhere else. After a change run `cargo run --release --bin prepare-assets -- town`.

The three brands are invented: **cicak** and **NYALA 24** for the mini markets, **SULUH** for the gas stations with its shop **kios suluh**.

What stands in them (fridges, shelves, the counter, the ice chest, the coffee corner, pumps, gas bottles, water bottles, engine oil, the cash machine and the bin) was made in the user's own Tripo account. `scripts/props/recipes` says what each was asked for, and `scripts/props/make.py` how a model gets into the game. The ice cream in the chest and the shopping baskets are drawn and built by us.

Nothing uses the first version any more, which was made of five models from [Mint](https://mint.gg), released under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/): Convenience Store Building, Convenience Store Interior, Modern Gas Station, Modern Fuel Pump and Retail Cash Register. What is left of them are `shop`, `interior`, `modern`, `pump` and `register` in `assets/town/stores`, and `scripts/prepare-stores.py`.
