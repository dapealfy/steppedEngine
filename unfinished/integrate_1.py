# Portraits, imports and the census, in the assets and render crates.
def sub(path, pairs):
    text = open(path).read()
    for old, new in pairs:
        assert text.count(old) == 1, (path, text.count(old), old[:90])
        text = text.replace(old, new)
    open(path, "w").write(text)

sub("crates/assets/src/lib.rs", [("mod image;\n", "mod image;\npub mod import;\n")])
sub("crates/assets/src/library.rs", [
 ("/// What the pack says about itself. The first block holds all corners, the\n/// second all indices. Then come two for each texture, its colours and its\n/// normals, and two for each sheet.\n", "/// Pixels along each side of a portrait, which shows an asset in the interface.\npub const PORTRAIT: u32 = 128;\n\n/// What the pack says about itself. The first block holds all corners, the\n/// second all indices. Then come two for each texture, its colours and its\n/// normals, two for each sheet, and one for each portrait.\n"),
 ("    pub sheets: Stack,\n    pub forms: Vec<Form>,\n}", "    pub sheets: Stack,\n    pub forms: Vec<Form>,\n    /// The assets in the order of their portraits.\n    pub portraits: Vec<String>,\n}"),
 ("    /// Where compressed pictures are kept, because making them takes long.\n    cache: PathBuf,\n", "    /// Where compressed pictures are kept, because making them takes long.\n    cache: Option<PathBuf>,\n"),
 ("    pub fn new(cache: &Path) -> Self {", "    pub fn new(cache: Option<&Path>) -> Self {"),
 ("            cache: cache.into(),\n", "            cache: cache.map(PathBuf::from),\n"),
 ("        let mut sheets = Vec::new();\n        let small", "        let mut sheets = Vec::new();\n        let mut portraits: Vec<(String, Image)> = Vec::new();\n        let small"),
 ("            let view = far.then(|| {", "            if !portraits.iter().any(|(known, _)| known == asset) {\n                let portrait = sheet::portrait(&details[0], &small, PORTRAIT as usize);\n                portraits.push((asset.clone(), portrait));\n            }\n            let view = far.then(|| {"),
 ("        forget(&self.cache, &used);\n        pack.finish(ModelIndex {", "        for (_, portrait) in &portraits {\n            pack.add(bytemuck::cast_slice(&portrait.pixels))?;\n        }\n        if let Some(cache) = &self.cache {\n            forget(cache, &used);\n        }\n        pack.finish(ModelIndex {\n            portraits: portraits.into_iter().map(|(asset, _)| asset).collect(),"),
 ("    cache: &Path,\n    levels: &[Image],", "    cache: &Option<PathBuf>,\n    levels: &[Image],"),
 ("    let mut hasher = DefaultHasher::new();\n    hasher.write_u8(format as u8);", "    let make = || levels.iter().flat_map(|it| compress(it, format)).collect();\n    let Some(cache) = cache else {\n        return Ok(make());\n    };\n    let mut hasher = DefaultHasher::new();\n    hasher.write_u8(format as u8);"),
 ("    let blocks: Vec<u8> = levels.iter().flat_map(|it| compress(it, format)).collect();\n", "    let blocks: Vec<u8> = make();\n"),
 ("    let mut baker = Baker::new(cache);\n", "    let mut baker = Baker::new(Some(cache));\n"),
])
sub("crates/assets/src/sheet.rs", [
 ("fn picture(\n", '''/// A small picture of something for the interface, lit from the upper left.
pub fn portrait(mesh: &Mesh, textures: &[Image], side: usize) -> Image {
    let (low, high) = mesh.bounds();
    let centre = 0.5 * (low + high);
    let places = mesh.corners.iter();
    let radius = places.fold(1e-3_f32, |far, it| far.max(it.position.distance(centre)));
    let from = vec3(0.55, 0.35, 0.75).normalize();
    let [mut colours, normals] = picture(mesh, textures, (centre, radius), from, side);
    let sun = vec3(-0.5, 0.65, 0.6).normalize();
    for (pixel, normal) in colours.pixels.iter_mut().zip(&normals.pixels) {
        let [x, y] = [normal[0], normal[1]].map(|part| f32::from(part) / 127.5 - 1.0);
        let normal = vec3(x, y, (1.0 - x * x - y * y).max(0.0).sqrt());
        let light = 0.9 + 2.2 * normal.dot(sun).max(0.0);
        for channel in &mut pixel[..3] {
            *channel = srgb(linear(*channel) * light);
        }
    }
    colours
}

fn picture(
'''),
 ("use crate::Image;\nuse crate::image::linear;\n", "use crate::image::{linear, srgb};\nuse crate::Image;\n"),
])
sub("crates/render/src/plants.rs", [
 ("/// Models on the GPU: those of the library, and those of the project.\nstruct Models {\n    forms: Vec<Form>,\n", "/// A small picture of an asset for the interface.\npub struct Portrait {\n    pub asset: String,\n    /// Pixels along each side, and four bytes for each of them.\n    pub side: u32,\n    pub pixels: Vec<u8>,\n}\n\n/// Models on the GPU: those of the library, and those of the project.\nstruct Models {\n    forms: Vec<Form>,\n    portraits: Vec<Portrait>,\n"),
 ("struct Shown {\n    data: PlantingData,", "struct Shown {\n    id: Id,\n    data: PlantingData,"),
 ("    Atlas, Gpu, Group, HeightField, MaskBy, Object,", "    Atlas, Gpu, Group, HeightField, Id, MaskBy, Object,"),
 ("            self.shown.push(Shown {\n                data,", "            self.shown.push(Shown {\n                id: planting.id,\n                data,"),
 ("    /// Takes the models of the library, and those of a project from their own files.\n    pub fn load(&mut self, gpu: &Gpu, library: &Path, project: &[PathBuf]) -> Result<(), String> {\n        let path = library.join(library::FILE);\n        let paths = std::iter::once(&path).chain(project);\n        let packs = paths.map(|path| Pack::open(path)).collect::<Result<Vec<_>, _>>()?;\n",
  "    /// A picture of every asset.\n    pub fn portraits(&self) -> &[Portrait] {\n        &self.models.portraits\n    }\n\n    /// Takes the models of the library, and those of a project from their own\n    /// files. The latter come with what the project calls them.\n    pub fn load(\n        &mut self,\n        gpu: &Gpu,\n        library: &Path,\n        project: &[(String, PathBuf)],\n    ) -> Result<(), String> {\n        let mut packs: Vec<Pack<ModelIndex>> = vec![Pack::open(&library.join(library::FILE))?];\n        for (key, path) in project {\n            let mut pack: Pack<ModelIndex> = Pack::open(path)?;\n            for form in &mut pack.about.forms {\n                form.asset.clone_from(key);\n            }\n            for portrait in &mut pack.about.portraits {\n                portrait.clone_from(key);\n            }\n            packs.push(pack);\n        }\n"),
 ("        Self::new(gpu, Vec::new(), &[0; 64], &[0; 6], [texture(), texture(), texture(), texture()])", "        let textures = [texture(), texture(), texture(), texture()];\n        Self::new(gpu, (Vec::new(), Vec::new()), &[0; 64], &[0; 6], textures)"),
 ("        let (mut layer, mut sheet) = (0, 0);\n", "        let (mut layer, mut sheet) = (0, 0);\n        let mut portraits = Vec::new();\n"),
 ("            layer += about.textures.layers;\n", "            for asset in about.portraits {\n                portraits.push(Portrait {\n                    asset,\n                    side: library::PORTRAIT,\n                    pixels: pack.read(block)?,\n                });\n                block += 1;\n            }\n            layer += about.textures.layers;\n"),
 ("        Ok(Self::new(gpu, forms, &corners, &indices, stacks))", "        let side = library::PORTRAIT as usize;\n        if portraits.iter().any(|it| it.pixels.len() != side * side * 4) {\n            return Err(\"the models were prepared by another version of the app\".into());\n        }\n        Ok(Self::new(gpu, (forms, portraits), &corners, &indices, stacks))"),
 ("        gpu: &Gpu,\n        forms: Vec<Form>,\n        corners: &[u8],", "        gpu: &Gpu,\n        (forms, portraits): (Vec<Form>, Vec<Portrait>),\n        corners: &[u8],"),
 ("            forms,\n            square,\n", "            forms,\n            portraits,\n            square,\n"),
 ("            counters: storage(\"counters\", 4 + LISTS, 4),\n", "            counters: buffer(\n                device,\n                \"counters\",\n                ((4 + LISTS) * 4) as u64,\n                Usage::STORAGE | Usage::COPY_DST | Usage::COPY_SRC,\n            ),\n"),
 ("    cover: wgpu::ComputePipeline,\n    arrange", "    cover: wgpu::ComputePipeline,\n    census: wgpu::ComputePipeline,\n    arrange"),
 ("            cover: pipeline(&grow, \"cover\", Some(&cover_layout)),\n", "            cover: pipeline(&grow, \"cover\", Some(&cover_layout)),\n            census: pipeline(&grow, \"census\", Some(&grow_layout)),\n"),
 ("    /// The bind group for drawing. Every pipeline in a pass expects it.\n", '''    /// About how many of each planting there are in the whole world, at
    /// several hundred thousand places looked up. Expects the frame to know
    /// the world.
    pub fn census(&mut self, gpu: &Gpu, world: &World<'_>) -> Vec<(Id, u64)> {
        self.follow(gpu, world);
        self.prepare_groups(gpu, world.terrain);
        let growth = self.growth(world, [[Vec4::W; 6]; VIEWS], 1.0);
        gpu.queue
            .write_buffer(&self.buffers.growth, 0, bytemuck::bytes_of(&growth));
        let size = (self.shown.len().max(1) * 4) as u64;
        let copy = buffer(
            &gpu.device,
            "census",
            size,
            wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        );
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.clear_buffer(&self.buffers.counters, 0, None);
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.grow.census);
        pass.set_bind_group(0, &self.grow.frame, &[]);
        pass.set_bind_group(1, &self.maps, &[]);
        pass.set_bind_group(2, &self.rules, &[]);
        pass.dispatch_workgroups(CENSUS / 8, CENSUS / 8, 1);
        drop(pass);
        encoder.copy_buffer_to_buffer(&self.buffers.counters, 16, &copy, 0, size);
        encoder.map_buffer_on_submit(&copy, wgpu::MapMode::Read, .., |result| {
            result.expect("a new buffer can be mapped");
        });
        gpu.queue.submit([encoder.finish()]);
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU finishes");
        let bytes = copy.get_mapped_range(..).expect("it was mapped above");
        let sums: Vec<u32> = bytemuck::pod_collect_to_vec(&bytes);
        let squares = (world.scene.size / self.shown.first().map_or(1.0, |_| 1.0)).powi(2);
        let count = |(shown, sum): (&Shown, u32)| {
            let share = f64::from(sum) / 1000.0 / f64::from(CENSUS).powi(2);
            let cells = f64::from(squares) / f64::from(shown.data.cell).powi(2);
            (shown.id, (share * cells).round() as u64)
        };
        self.shown.iter().zip(sums).map(count).collect()
    }

    /// The bind group for drawing. Every pipeline in a pass expects it.
'''),
 ("const COVER: u32 = 1024;\n", "const COVER: u32 = 1024;\n/// Places along each side of the world that the census looks at. Matches grow.wgsl.\nconst CENSUS: u32 = 512;\n"),
])
text = open("crates/render/src/plants.rs").read()
start = text.index("        let maps = self.shown.iter().find(|it| it.data.painted != u32::MAX);")
end = text.index("        let queue = &gpu.queue;\n        queue.write_buffer(&self.buffers.growth")
body = text[start:end]
text = text[:start] + "        let growth = self.growth(world, sides, pixels);\n" + text[end:]
body = body.replace("        let growth = Growth {", "        Growth {").rstrip()
assert body.endswith("};")
body = body[:-1]
text = text.replace("    /// Brings the buffers up to date with the scene.\n", "    /// The numbers that growing needs besides the rules.\n    fn growth(&self, world: &World<'_>, sides: [[Vec4; 6]; VIEWS], pixels: f32) -> Growth {\n" + body + "\n    }\n\n    /// Brings the buffers up to date with the scene.\n", 1)
text = text.replace("        let squares = (world.scene.size / self.shown.first().map_or(1.0, |_| 1.0)).powi(2);\n", "        let squares = world.scene.size.powi(2);\n")
open("crates/render/src/plants.rs", "w").write(text)
text = open("crates/render/src/shaders/grow.wgsl").read()
text = text.replace("// How much of the ground lies below trees, for the whole world.", '''// Finds out how much of the world suits each planting, in thousandths of the
// places that it looks at.
@compute @workgroup_size(8, 8)
fn census(@builtin(global_invocation_id) id: vec3u) {
    const PLACES = 512.0;
    let p = ((vec2f(id.xy) + 0.5) / PLACES - 0.5) * 2.0 * frame.half_size;
    let uv = (p + frame.half_size + 0.5 * frame.spacing) / (2.0 * frame.half_size + frame.spacing);
    let height = height_sample(vec2i(round((p + frame.half_size) / frame.spacing)));
    let water = textureLoad(lakes, vec2i(uv * vec2f(textureDimensions(lakes))), 0).r;
    if height < water - 0.1 {
        return;
    }
    for (var i = 0u; i < growth.plantings; i++) {
        if height >= plantings[i].lowest {
            atomicAdd(&counters.lists[i], u32(accepted(i, p, height, uv) * 1000.0));
        }
    }
}

// How much of the ground lies below trees, for the whole world.''', 1)
open("crates/render/src/shaders/grow.wgsl", "w").write(text)
sub("crates/render/src/lib.rs", [
 ("pub use plants::turn;\n", "pub use plants::{Portrait, turn};\n"),
 ("    pub fn load(&mut self, gpu: &Gpu, library: &Path, project: &[PathBuf]) -> Result<(), String> {\n", "    pub fn load(\n        &mut self,\n        gpu: &Gpu,\n        library: &Path,\n        project: &[(String, PathBuf)],\n    ) -> Result<(), String> {\n"),
 ("    /// The forms of every plant, rock and model that was loaded.\n", "    /// A picture of every asset, for the interface.\n    pub fn portraits(&self) -> &[Portrait] {\n        self.plants.portraits()\n    }\n\n    /// About how many there are of each planting that is shown, in the whole world.\n    pub fn census(&mut self, gpu: &Gpu, world: World<'_>) -> Vec<(Id, u64)> {\n        // All that growing has to know of the frame. The next picture replaces it.\n        let uniforms = FrameUniforms {\n            half_size: world.heights.size() * 0.5,\n            spacing: world.terrain.spacing(),\n            ..bytemuck::Zeroable::zeroed()\n        };\n        gpu.queue\n            .write_buffer(&self.frame, 0, bytemuck::bytes_of(&uniforms));\n        self.plants.census(gpu, &world)\n    }\n\n    /// The forms of every plant, rock and model that was loaded.\n"),
 ("use studio_core::{Gpu, HeightField, Pool, Scene, Terrain, read_texture};", "use studio_core::{Gpu, HeightField, Id, Pool, Scene, Terrain, read_texture};"),
])
print("assets and render are integrated")
