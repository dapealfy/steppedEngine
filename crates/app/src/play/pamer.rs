//! Pamer runs locally. The island's photo archive fills the first feed. After that
//! passers-by, riders and guests take their own pictures between frames of Play.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use glam::Vec2;
use serde::{Deserialize, Serialize};
use studio_core::{Gpu, Scene};
use studio_play::crowd::Outing;
use studio_play::phone::{CAPTIONS, Draft, Wish};
use studio_play::{Play, pocket::Pocket};
use studio_render::{Camera, Renderer, World};

use super::pocket::{Album, town};

const MOST: usize = 36;
const SELVA: &str = "La Selva";
const MERAK: &str = "Merak";
const HIGHWAY: &str = "Jalan Tol Nirwana Mandara";
const GARUDA: &str = "Garuda Agung";
const GENTA: &str = "Monumen Genta Agung";

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Party,
    Promo,
    Trip,
    Ride,
    Personal,
}

struct Story {
    photo: &'static [u8],
    author: &'static str,
    place: &'static str,
    caption: &'static str,
    kind: Kind,
    likes: usize,
    reply: &'static str,
}

macro_rules! story {
    ($image:literal, $author:expr, $place:expr, $kind:ident, $likes:literal, $caption:literal, $reply:literal) => {
        Story {
            photo: include_bytes!(concat!("../../../../assets/pamer/", $image, ".jpg")),
            author: $author, place: $place, kind: Kind::$kind, likes: $likes, caption: $caption, reply: $reply,
        }
    };
}

// In feed order. These are photographs from the game's own island, taken at
// street and dance-floor height with terrain-studio --play --also.
const STORIES: &[Story] = &[
    story!("friends", "ayuning", SELVA, Party, 86, "We said one dance. That was an hour ago.", "Still here by the speakers!"),
    story!("lotus", "nadia.sol", GARUDA, Trip, 438, "Look up. Then look up a little higher.", "You got both in one shot!"),
    story!("merak", "merak.club", MERAK, Promo, 295, "Follow the peacock. Guest list opens at sunset.", "Save a spot for two."),
    story!("drive", "dimas.go", HIGHWAY, Ride, 141, "Passenger seat today. Finally got the mountain in frame.", "Best stretch of the highway."),
    story!("crowd", "laselva", SELVA, Promo, 367, "Salsa tonight. Come solo, leave with a dance partner.", "Who wants the first dance?"),
    story!("monument", "putri.lens", GENTA, Trip, 214, "Found a gap in the trees on my morning walk.", "The mountain peeking out!"),
    story!("bridge", "made.after", SELVA, Party, 72, "Just got in. Meet me on the red bridge.", "Coming through the gate now."),
    story!("cocktails", "sari.nights", SELVA, Party, 98, "He remembered my order from last week.", "Mine too. How does he do it?"),
    story!("front", "laselva", SELVA, Promo, 119, "Through the arch and over the pond. See you tonight.", "I know that door."),
    story!("curve", "raka.rolls", HIGHWAY, Ride, 51, "One more bend and we're at the coast.", "Windows down all the way."),
    story!("lounge", "lia.late", SELVA, Party, 82, "Found the quiet room under the umbrellas.", "I'll bring the drinks."),
    story!("dancing", "nia.sun", SELVA, Party, 128, "The shoes lasted about ten minutes.", "Worth every blister."),
    story!("garuda", "bima.walks", GARUDA, Trip, 94, "First glimpse from the steps. Worth the climb.", "Wait until you get closer."),
    story!("disco", "laselva", SELVA, Promo, 232, "Tonight's set is all requests. Leave yours below.", "Something we can dance to!"),
];

#[derive(Serialize, Deserialize)]
enum Photo {
    Archive(usize),
    Camera(u64),
}

#[derive(Serialize, Deserialize)]
pub struct Post {
    photo: Photo,
    #[serde(skip)]
    pub image: Option<TextureHandle>,
    pub author: String,
    pub place: String,
    pub kind: Kind,
    pub caption: String,
    pub likes: usize,
    pub liked: bool,
    pub comments: Vec<(String, String)>,
    pub age: f32,
    person: Option<usize>,
}

impl Post {
    pub fn replies(&self) -> [&'static str; 3] {
        match self.kind {
            Kind::Party => ["On my way!", "Save me a dance.", "How late are you staying?"],
            Kind::Promo => ["Count me in.", "Who's playing tonight?", "See you at the door!"],
            Kind::Ride => ["Ride safe!", "I know that road.", "Take me along next time."],
            _ => ["Love this shot.", "Take me there!", "What a view."],
        }
    }

    fn archive(index: usize, age: f32) -> Self {
        let story = &STORIES[index];
        let who = ["dewi", "agung.k", "aldi", "eka", "lila"][index % 5];
        Self {
            photo: Photo::Archive(index), image: None, author: story.author.into(), place: story.place.into(),
            kind: story.kind, caption: story.caption.into(), likes: story.likes, liked: false,
            comments: vec![(who.into(), story.reply.into())], age, person: None,
        }
    }

    fn load(&mut self, ctx: &Context, bytes: &[u8]) -> Option<()> {
        let image = studio_assets::Image::decode(bytes).ok()?;
        let pixels = ColorImage::from_rgba_unmultiplied([image.width as usize, image.height as usize], bytemuck::cast_slice(&image.pixels));
        self.image = Some(ctx.load_texture("Pamer", pixels, TextureOptions::LINEAR));
        Some(())
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Timeline {
    posts: Vec<Post>,
    serial: u64,
    turn: usize,
}

#[derive(Default)]
pub struct Pamer {
    feed: Timeline,
    folder: Option<PathBuf>,
    next: f32,
    pending: Option<(Post, Receiver<Vec<u8>>)>,
    was_at_club: bool,
}

impl Pamer {
    pub fn posts(&self) -> &[Post] {
        &self.feed.posts
    }

    pub fn open(ctx: &Context, pocket: &mut Pocket, keeps: bool) -> Self {
        let folder = studio_mcp::support_folder().filter(|_| keeps).map(|it| it.join("pamer"));
        let feed = folder.as_ref().and_then(|it| std::fs::read(it.join("feed.json")).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        let mut app = Self { feed, folder, next: 6.0, ..Self::default() };
        app.feed.posts.truncate(MOST);
        app.feed.posts.retain_mut(|post| {
            match post.photo {
                Photo::Archive(i) => STORIES.get(i).and_then(|it| post.load(ctx, it.photo)),
                Photo::Camera(id) => app.folder.as_ref().and_then(|dir| std::fs::read(dir.join(format!("{id}.jpg"))).ok())
                    .and_then(|bytes| post.load(ctx, &bytes)),
            }.is_some()
        });
        for (i, story) in STORIES.iter().enumerate() {
            if !app.feed.posts.iter().any(|it| matches!(it.photo, Photo::Archive(id) if id == i)) {
                let mut post = Post::archive(i, (i * 210 + 70) as f32);
                if post.load(ctx, story.photo).is_some() {
                    app.feed.posts.push(post);
                }
            }
        }
        app.index(pocket);
        app
    }

    fn index(&self, pocket: &mut Pocket) {
        let mut order: Vec<_> = (0..self.posts().len()).collect();
        order.sort_by_key(|&i| {
            let post = &self.posts()[i];
            std::cmp::Reverse(post.likes + post.comments.len() * 8 + 160usize.saturating_sub(post.age as usize / 3))
        });
        pocket.set_pamer(order, self.posts().iter().map(|it| it.comments.len()).collect());
    }

    fn save(&self) {
        let Some(dir) = &self.folder else { return };
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(dir)?;
            let file = dir.join("feed.tmp");
            std::fs::write(&file, serde_json::to_vec(&self.feed)?)?;
            std::fs::rename(file, dir.join("feed.json"))
        };
        if let Err(error) = write() {
            eprintln!("Pamer could not save the feed: {error}");
        }
    }

    fn publish(&mut self, ctx: &Context, pocket: &mut Pocket, mut post: Post, pixels: &ColorImage) {
        self.feed.serial += 1;
        let id = self.feed.serial;
        post.photo = Photo::Camera(id);
        post.image = Some(ctx.load_texture("Pamer", pixels.clone(), TextureOptions::LINEAR));
        if let Some(dir) = &self.folder {
            let path = dir.join(format!("{id}.jpg"));
            let mut bytes = Vec::new();
            let encoded = jpeg_encoder::Encoder::new(&mut bytes, 88).encode(bytemuck::cast_slice(&pixels.pixels),
                pixels.size[0] as u16, pixels.size[1] as u16, jpeg_encoder::ColorType::Rgba);
            if encoded.is_err() || std::fs::create_dir_all(dir).and_then(|_| std::fs::write(path, bytes)).is_err() {
                eprintln!("Pamer could not save photo {id}");
            }
        }
        self.feed.posts.insert(0, post);
        // Keep the island archive and prefer retiring old NPC selfies to Rafael's posts.
        let old = if self.posts().len() > MOST {
            let last = self.posts().iter().rposition(|it| it.person.is_some())
                .or_else(|| self.posts().iter().rposition(|it| matches!(it.photo, Photo::Camera(_))));
            last.map(|i| self.feed.posts.remove(i))
        } else { None };
        self.index(pocket);
        self.save();
        if let Some(Post { photo: Photo::Camera(id), .. }) = old && let Some(dir) = &self.folder {
            let _ = std::fs::remove_file(dir.join(format!("{id}.jpg")));
        }
    }

    pub fn act(&mut self, ctx: &Context, pocket: &mut Pocket, album: &Album, wish: Wish) {
        let draft = pocket.phone.draft.trim();
        match wish {
            Wish::Like(i) => {
                let Some(post) = self.feed.posts.get_mut(i) else { return };
                post.liked = !post.liked;
            }
            Wish::Send(Draft::Comment(i), quick) => {
                let Some(post) = self.feed.posts.get_mut(i) else { return };
                let words = quick.map_or(draft, |it| post.replies()[it]);
                if post.comments.last().is_some_and(|(who, text)| who == "rafael.p" && text == words) {
                    return;
                }
                post.comments.push(("rafael.p".into(), words.into()));
                if post.comments.len() > 32 { post.comments.remove(0); }
                // Keep Explore in place while returning to the tile he opened.
                pocket.set_pamer(pocket.facts().explore.clone(), self.posts().iter().map(|it| it.comments.len()).collect());
            }
            Wish::Send(Draft::Caption(i), quick) => {
                let Some(image) = album.images.get(i) else { return };
                let caption = quick.map_or(draft, |it| CAPTIONS[it]).to_owned();
                let post = Post { author: "rafael.p".into(), place: "Nirwana".into(), kind: Kind::Personal, caption,
                    photo: Photo::Camera(0), image: None, likes: 0, liked: false, comments: vec![], age: 0.0, person: None };
                return self.publish(ctx, pocket, post, image);
            }
            _ => return,
        }
        self.save();
    }

    pub fn tick(&mut self, pocket: &mut Pocket, seconds: f32) {
        self.next -= seconds;
        let mut changed = false;
        for post in &mut self.feed.posts {
            let before = post.age;
            post.age += seconds;
            for (i, delay) in [8.0, 24.0, 55.0, 120.0, 300.0].into_iter().enumerate() {
                if before < delay && post.age >= delay {
                    post.likes += 1 + (self.feed.turn + i * 3) % 7;
                    if i == 1 || i == 3 {
                        let words = post.replies()[(self.feed.turn + i) % 3];
                        post.comments.push((if i == 1 { "lina.k" } else { "gilang" }.into(), words.into()));
                    }
                    changed = true;
                }
            }
        }
        if changed {
            pocket.set_pamer(pocket.facts().explore.clone(), self.posts().iter().map(|it| it.comments.len()).collect());
            self.save();
        }
    }

    /// Called after the main frame is submitted. No second render unless a
    /// particular NPC has a picture to take, no waiting for GPU readback.
    pub fn after_frame(&mut self, ctx: &Context, gpu: &Gpu, renderer: &mut Renderer, world: World<'_>, play: &mut Play) {
        let phone = &play.pocket.phone;
        if phone.is_out() && phone.page().is_pamer() {
            // Do not move a post under the cursor, even if a photo just arrived.
            return;
        }
        if let Some((post, pixels)) = self.pending.take() {
            let _ = gpu.device.poll(wgpu::PollType::Poll);
            match pixels.try_recv() {
                Ok(bytes) => {
                    let image = ColorImage::from_rgba_unmultiplied([384, 384], &bytes);
                    self.publish(ctx, &mut play.pocket, post, &image);
                }
                Err(TryRecvError::Empty) => self.pending = Some((post, pixels)),
                Err(TryRecvError::Disconnected) => self.next = 5.0,
            }
            return;
        }
        if play.status().loading || play.story().is_some_and(|it| it.leads()) || phone.films() {
            return;
        }
        let inside = play.at_party();
        if inside && !self.was_at_club {
            self.next = self.next.min(2.5);
        }
        self.was_at_club = inside;
        if self.next > 0.0 { return; }
        let turn = self.feed.turn;
        self.feed.turn += 1;
        self.next = 35.0 + (turn * 13 % 24) as f32;
        let recent: Vec<_> = self.posts().iter().filter_map(|it| it.person).take(5).collect();
        if (inside || turn % 3 != 2) && let Some(shot) = play.selfie(turn, &recent) {
            let post = from_guest(&shot, world.scene, turn);
            let camera = Camera { fov: 1.28, ..Camera::looking_at(shot.eye, shot.target) };
            self.pending = Some((post, renderer.photograph(gpu, world, camera, play.time)));
        } else {
            // Rotate venue campaigns and the island's travel features between
            // live shots. Keep each photo and its conversation together.
            let promo = (turn / 3).is_multiple_of(2);
            let next = self.posts().iter().rposition(|it| matches!(it.photo, Photo::Archive(_)) && (it.kind == Kind::Promo) == promo);
            if let Some(index) = next {
                let post = self.feed.posts.remove(index);
                self.feed.posts.insert(0, post);
                self.index(&mut play.pocket);
                self.save();
            }
        }
    }
}

fn from_guest(shot: &studio_play::crowd::Selfie, scene: &Scene, turn: usize) -> Post {
    let (kind, place, words) = match shot.outing {
        Outing::Door(id) | Outing::Party(id) => {
            let place = scene.buildings.iter().find(|it| it.id == id).map_or_else(|| "Night club".into(), |it| it.name.clone());
            let words = if matches!(shot.outing, Outing::Door(_)) {
                ["Made it to the door!", "I'm outside. Where are you?", "Look who finally showed up.", "Meet me out front."]
            } else {
                ["Just got here and I've already lost my friends.", "I can feel the bass in my shoes.", "One more song. I mean it this time.", "Everyone made it out tonight!"]
            };
            (Kind::Party, place, words)
        }
        Outing::Ride => (Kind::Ride, town(scene, Vec2::new(shot.eye.x, shot.eye.z)),
            ["Two wheels and a full tank.", "Taking the long way home.", "Love this little bike.", "Just me and the road today."]),
        Outing::Street => (Kind::Trip, town(scene, Vec2::new(shot.eye.x, shot.eye.z)),
            ["Took a wrong turn. Keeping it.", "Anyone nearby for coffee?", "Taking the scenic route.", "Walked all the way here."]),
    };
    let names = if shot.woman { ["putu", "sinta", "ayu", "lila", "inta", "dewi"] } else { ["adi", "ari", "eka", "bayu", "rio", "rama"] };
    let author = format!("{}.{}", names[shot.person % names.len()], shot.person + 11);
    Post { photo: Photo::Camera(0), image: None, author, place, kind, caption: words[turn % words.len()].into(),
        likes: 0, liked: false, age: 0.0, comments: Vec::new(), person: Some(shot.person) }
}
