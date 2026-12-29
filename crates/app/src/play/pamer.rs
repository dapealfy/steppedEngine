//! Pamer, on which the island shows itself: what is on it, and how something new gets there. It
//! begins with an archive of pictures and promotions. After that whoever is around the player
//! posts pictures and short clips of themselves, of the sights, and of crashes, all taken by a
//! second camera between two frames of Play, and others write something below them.

mod archive;
mod words;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::Arc;

use archive::{FIRST, NIGHT, STORIES, Story};
use egui::{ColorImage, Context, Rect, TextureHandle, TextureOptions, pos2, vec2};
use glam::{UVec2, Vec2, uvec2, vec3};
use serde::{Deserialize, Serialize};
use studio_core::{Gpu, Scene};
use studio_play::crowd::{Outing, Shot, Subject};
use studio_play::{Play, pocket::Pocket};
use studio_render::{Camera, PHOTOGRAPH, Renderer, World};

use super::pocket::town;

/// So many pictures that somebody has taken around the player it keeps, besides the archive.
const MOST: usize = 16;
/// How many pictures a clip has, how many of them lie beside each other in its file, and how many
/// a second are shown.
const FRAMES: u32 = 12;
const ACROSS: u32 = 4;
const RATE: f32 = 8.0;
/// How many pictures are unpacked at once.
const LOADS: usize = 3;
/// Seconds after which nobody looks at them any more, once the phone is in his pocket.
const FORGETS: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Party,
    /// Some business pays for it.
    Promo,
    /// A sight or a view.
    Trip,
    Ride,
    Street,
    Crash,
    Incident,
}

/// Where its picture is: in the archive, or in a file with that number.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Photo {
    Archive(usize),
    Camera(u64),
    /// One of those about the first night in the old cinema.
    Night(usize),
}

impl Photo {
    /// What the game itself has of it.
    fn story(self) -> Option<&'static Story> {
        match self {
            Self::Archive(index) => STORIES.get(index),
            Self::Night(index) => NIGHT.get(index),
            Self::Camera(_) => None,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Post {
    photo: Photo,
    /// It is a clip.
    pub moves: bool,
    /// The file, if it is not from the archive, and what the phone shows of it.
    #[serde(skip)]
    file: Arc<[u8]>,
    #[serde(skip)]
    pub image: Option<TextureHandle>,
    pub author: String,
    pub place: String,
    pub kind: Kind,
    pub caption: String,
    /// Who has written what below it, the oldest first, and how many will do so.
    pub comments: Vec<(String, String)>,
    wants: usize,
    /// How many seconds it has been there.
    pub age: f32,
    /// Whoever is on it, among the people in the streets.
    person: Option<usize>,
}

impl Post {
    fn archive(index: usize, age: f32) -> Self {
        let Story { moves, author, place, kind, caption, comments, .. } = STORIES[index];
        let comments: Vec<_> = comments.iter().map(|(who, words)| (who.to_string(), words.to_string())).collect();
        Self {
            photo: Photo::Archive(index), moves, file: Arc::default(), image: None, author: author.into(), place: place.into(), kind,
            caption: caption.into(), wants: comments.len(), comments, age, person: None,
        }
    }

    /// The same, with nothing below it yet.
    fn anew(index: usize) -> Self {
        Self { comments: Vec::new(), ..Self::archive(index, 0.0) }
    }

    fn of(shot: &Shot, moves: bool, scene: &Scene, turn: usize) -> Self {
        let name = |id| scene.buildings.iter().find(|it| it.id == id).map(|it| it.name.clone());
        let near = || town(scene, Vec2::new(shot.eye.x, shot.eye.z));
        let (kind, place, caption) = match shot.subject {
            Subject::Selfie(outing) => {
                let (kind, place) = match outing {
                    Outing::Door(id) | Outing::Party(id) => (Kind::Party, name(id).unwrap_or_else(near)),
                    Outing::Ride => (Kind::Ride, near()),
                    Outing::Street => (Kind::Street, near()),
                };
                (kind, place, words::selfie(outing, turn))
            }
            Subject::Sight(id) => (Kind::Trip, name(id).unwrap_or_else(near), words::sight(turn)),
            Subject::Incident(what, wet) => (Kind::Incident, near(), words::incident(what, wet, turn, shot.person)),
            Subject::Crash => (Kind::Crash, near(), words::crash(turn)),
        };
        Self {
            photo: Photo::Camera(0), moves, file: Arc::default(), image: None, author: words::handle(shot.woman, shot.person), place, kind,
            caption: caption.into(), comments: Vec::new(), wants: words::crowd(kind, turn), age: 0.0, person: Some(shot.person),
        }
    }

    /// Which part of its picture to show at that time. A clip goes forwards and backwards.
    pub fn part(&self, clock: f32) -> Rect {
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        if !self.moves {
            return whole;
        }
        let round = 2 * (FRAMES - 1);
        let step = (clock * RATE) as u32 % round;
        let frame = step.min(round - step);
        let one = vec2(1.0 / ACROSS as f32, ACROSS as f32 / FRAMES as f32);
        let corner = pos2((frame % ACROSS) as f32 * one.x, (frame / ACROSS) as f32 * one.y);
        // Not up to its edge: there the next one begins.
        Rect::from_min_size(corner, one).shrink2(one / PHOTOGRAPH as f32)
    }

    /// Whoever wants to writes something below it, one after the other. Returns whether somebody did.
    fn talk(&mut self, seed: usize) -> bool {
        let so_far = self.comments.len();
        if so_far >= self.wants || self.age < 9.0 * 1.9_f32.powi(so_far as i32) {
            return false;
        }
        let own = self.photo.story().and_then(|it| it.comments.get(so_far));
        let next = own.map(|(who, words)| (who.to_string(), words.to_string())).or_else(|| words::reply(self.kind, seed, &self.author, &self.comments));
        let Some(next) = next else {
            self.wants = so_far;
            return false;
        };
        self.comments.push(next);
        true
    }
}

/// How long ago that was.
pub fn ago(seconds: f32) -> String {
    match (seconds / 60.0) as u32 {
        0 => "just now".into(),
        it @ 1..60 => format!("{it} min"),
        it @ 60..1440 => format!("{} h", it / 60),
        it => format!("{} d", it / 1440),
    }
}

/// All that is kept of it, the newest post first.
#[derive(Default, Serialize, Deserialize)]
struct Timeline {
    posts: Vec<Post>,
    /// The number of the last file, and how often somebody has wanted to post something.
    serial: u64,
    turn: usize,
}

/// Somebody who holds up a phone right now.
struct Filming {
    post: Post,
    shot: Shot,
    /// The pictures that are done, and those that the graphics card still works on.
    done: Vec<Vec<u8>>,
    comes: Vec<Receiver<Vec<u8>>>,
    since: f32,
}

impl Filming {
    fn wants(&self) -> usize {
        if self.post.moves { FRAMES as usize } else { 1 }
    }

    fn taken(&self) -> usize {
        self.done.len() + self.comes.len()
    }

    /// Nobody holds a phone quite still.
    fn camera(&self) -> Camera {
        let (t, shot) = (self.since, &self.shot);
        let sway = 0.012 * shot.eye.distance(shot.target) * vec3((2.3 * t).sin(), 0.7 * (3.1 * t + 1.0).sin(), (1.9 * t + 2.0).sin());
        Camera { fov: shot.fov, ..Camera::looking_at(shot.eye, shot.target + if self.post.moves { sway } else { glam::Vec3::ZERO }) }
    }
}

#[derive(Default)]
pub struct Pamer {
    feed: Timeline,
    /// Where it is kept, if somebody really plays.
    folder: Option<PathBuf>,
    /// Seconds until somebody posts something again, and since the last crash was filmed.
    next: f32,
    calm: f32,
    filming: Option<Filming>,
    /// A post whose file is being written, and pictures that are being unpacked.
    prints: Option<(Post, Receiver<Vec<u8>>)>,
    loads: Vec<(Photo, Receiver<Option<ColorImage>>)>,
    /// Seconds since anybody has looked at it.
    unseen: f32,
    was_at_club: bool,
}

/// Puts the pictures of a clip beside each other, or leaves a single one as it is, and packs that.
fn packed(frames: &[Vec<u8>]) -> Vec<u8> {
    let (side, across) = (PHOTOGRAPH, if frames.len() > 1 { ACROSS } else { 1 });
    let size = uvec2(side * across, side * (frames.len() as u32).div_ceil(across));
    let mut whole = vec![0; 4 * size.element_product() as usize];
    let row = 4 * side as usize;
    for (index, frame) in frames.iter().enumerate() {
        let corner = side * UVec2::new(index as u32 % across, index as u32 / across);
        for (y, line) in frame.chunks_exact(row).enumerate() {
            let at = 4 * ((corner.y + y as u32) * size.x + corner.x) as usize;
            whole[at..at + row].copy_from_slice(line);
        }
    }
    let mut bytes = Vec::new();
    let encoder = jpeg_encoder::Encoder::new(&mut bytes, 86);
    match encoder.encode(&whole, size.x as u16, size.y as u16, jpeg_encoder::ColorType::Rgba) {
        Ok(()) => bytes,
        Err(_) => Vec::new(),
    }
}

fn unpacked(bytes: &[u8]) -> Option<ColorImage> {
    let image = studio_assets::Image::decode(bytes).ok()?;
    Some(ColorImage::from_rgba_unmultiplied([image.width as usize, image.height as usize], bytemuck::cast_slice(&image.pixels)))
}

impl Pamer {
    pub fn posts(&self) -> &[Post] {
        &self.feed.posts
    }

    pub fn open(pocket: &mut Pocket, keeps: bool) -> Self {
        let folder = studio_mcp::support_folder().filter(|_| keeps).map(|it| it.join("pamer"));
        let feed = folder.as_ref().and_then(|it| std::fs::read(it.join("posts.json")).ok()).and_then(|it| serde_json::from_slice(&it).ok());
        let mut app = Self { feed: feed.unwrap_or_default(), folder, next: 6.0, calm: 1000.0, unseen: 1000.0, ..Self::default() };
        let folder = app.folder.as_ref();
        app.feed.posts.retain_mut(|post| match post.photo {
            Photo::Archive(_) | Photo::Night(_) => post.photo.story().is_some(),
            Photo::Camera(id) => {
                let file = folder.and_then(|it| std::fs::read(it.join(format!("post-{id}.jpg"))).ok());
                post.file = file.unwrap_or_default().into();
                !post.file.is_empty()
            }
        });
        if app.feed.posts.is_empty() {
            app.feed.posts = (0..FIRST).map(|it| Post::archive(it, 60.0 * (12 + 47 * it) as f32)).collect();
        }
        app.tell(pocket, true);
        app
    }

    /// Lets the phone know what there is. The order of the second tab only changes with a new post.
    fn tell(&self, pocket: &mut Pocket, anew: bool) {
        pocket.set_pamer(self.counts(), anew.then(|| self.order()));
    }

    fn counts(&self) -> Vec<usize> {
        self.posts().iter().map(|it| it.comments.len()).collect()
    }

    /// What people talk about most comes first, as long as it is new.
    fn order(&self) -> Vec<usize> {
        let mut order: Vec<_> = (0..self.posts().len()).collect();
        let score = |it: &Post| 80.0 * it.comments.len().max(it.wants) as f32 - it.age / 60.0;
        order.sort_by(|a, b| score(&self.posts()[*b]).total_cmp(&score(&self.posts()[*a])));
        order
    }

    /// As it is for somebody who opens it for the first time, with all of its pictures, how many have
    /// written something below each, and the order of the second tab.
    #[cfg(test)]
    pub fn first_seen(ctx: &Context) -> (Self, Vec<usize>, Vec<usize>) {
        let mut app = Self::open(&mut Pocket::new(), false);
        for post in &mut app.feed.posts {
            let Photo::Archive(index) = post.photo else { continue };
            post.image = unpacked(STORIES[index].photo).map(|it| ctx.load_texture("Pamer", it, TextureOptions::LINEAR));
        }
        let (counts, order) = (app.counts(), app.order());
        (app, counts, order)
    }

    fn save(&self) {
        let Some(folder) = &self.folder else { return };
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(folder)?;
            let draft = folder.join("posts.tmp");
            std::fs::write(&draft, serde_json::to_vec(&self.feed)?)?;
            std::fs::rename(draft, folder.join("posts.json"))
        };
        if let Err(problem) = write() {
            eprintln!("Pamer is not kept: {problem}");
        }
    }

    fn publish(&mut self, pocket: &mut Pocket, mut post: Post) {
        if let Photo::Camera(id) = &mut post.photo {
            self.feed.serial += 1;
            *id = self.feed.serial;
            if let Some(folder) = &self.folder {
                let file = folder.join(format!("post-{id}.jpg"));
                if let Err(problem) = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(file, &post.file)) {
                    eprintln!("a picture on Pamer is not kept: {problem}");
                }
            }
        }
        self.feed.posts.insert(0, post);
        let own = |it: &Post| matches!(it.photo, Photo::Camera(_));
        if self.posts().iter().filter(|it| own(it)).count() > MOST && let Some(last) = self.posts().iter().rposition(own) {
            let old = self.feed.posts.remove(last);
            if let (Photo::Camera(id), Some(folder)) = (old.photo, &self.folder) {
                // Whatever stays behind is only never shown.
                let _ = std::fs::remove_file(folder.join(format!("post-{id}.jpg")));
            }
        }
        self.tell(pocket, true);
        self.save();
    }

    /// The first night in the old cinema is over: those who were there post about it, once.
    pub fn after_the_night(&mut self, pocket: &mut Pocket) {
        for index in (0..NIGHT.len()).rev() {
            if self.posts().iter().any(|it| it.photo == Photo::Night(index)) {
                continue;
            }
            let Story { moves, author, place, kind, caption, comments, .. } = NIGHT[index];
            let post = Post {
                photo: Photo::Night(index), moves, file: Arc::default(), image: None, author: author.into(), place: place.into(), kind,
                caption: caption.into(), comments: Vec::new(), wants: comments.len(), age: 0.0, person: None,
            };
            self.publish(pocket, post);
        }
    }

    /// The next post of the archive, or once all of them have been there, an old promotion again.
    fn an_older_one(&mut self) -> Option<Post> {
        let is = |index: usize| move |it: &Post| it.photo == Photo::Archive(index);
        if let Some(index) = (0..STORIES.len()).find(|&it| !self.posts().iter().any(is(it))) {
            return Some(Post::anew(index));
        }
        let old = self.posts().iter().rposition(|it| it.kind == Kind::Promo)?;
        let Photo::Archive(index) = self.feed.posts.remove(old).photo else { return None };
        Some(Post::anew(index))
    }

    /// Time goes by: others write something below the posts.
    pub fn tick(&mut self, pocket: &mut Pocket, seconds: f32) {
        (self.next, self.calm) = (self.next - seconds, self.calm + seconds);
        let is_seen = pocket.phone.is_out() && pocket.phone.page().is_pamer();
        self.unseen = if is_seen { 0.0 } else { self.unseen + seconds };
        if let Some(filming) = &mut self.filming {
            filming.since += seconds;
        }
        let mut talked = false;
        for post in &mut self.feed.posts {
            post.age += seconds;
            let seed = match post.photo {
                Photo::Archive(index) => index,
                Photo::Night(index) => 60 + index,
                Photo::Camera(id) => 100 + id as usize,
            };
            talked |= post.talk(seed);
        }
        if talked {
            self.tell(pocket, false);
            self.save();
        }
    }

    /// Unpacks the pictures while somebody looks at them, and forgets them afterwards.
    fn furnish(&mut self, ctx: &Context) {
        if self.unseen > FORGETS {
            self.loads.clear();
            self.feed.posts.iter_mut().for_each(|it| it.image = None);
            return;
        }
        let posts = &mut self.feed.posts;
        self.loads.retain(|(photo, comes)| match comes.try_recv() {
            Err(TryRecvError::Empty) => true,
            Ok(Some(image)) => {
                if let Some(post) = posts.iter_mut().find(|it| it.photo == *photo) {
                    post.image = Some(ctx.load_texture("Pamer", image, TextureOptions::LINEAR));
                }
                false
            }
            _ => false,
        });
        for post in posts.iter().filter(|it| it.image.is_none()) {
            if self.loads.len() >= LOADS {
                break;
            }
            if self.loads.iter().any(|it| it.0 == post.photo) {
                continue;
            }
            let (send, comes) = channel();
            let (photo, file) = (post.photo, post.file.clone());
            std::thread::spawn(move || {
                let bytes = photo.story().map_or(&file[..], |it| it.photo);
                // Nobody waits for it who has put the phone away.
                let _ = send.send(unpacked(bytes));
            });
            self.loads.push((photo, comes));
        }
    }

    /// After a frame has gone to the screen: takes the next picture, if there is one to take. Nobody
    /// waits for the graphics card here.
    pub fn after_frame(&mut self, ctx: &Context, gpu: &Gpu, renderer: &mut Renderer, world: World<'_>, play: &mut Play) {
        let phone = &play.pocket.phone;
        let is_read = phone.is_out() && phone.page().is_pamer();
        if self.unseen < FORGETS + 1.0 {
            self.furnish(ctx);
        }
        if play.status().loading || play.is_filmed() || phone.films() {
            self.filming = None;
            return;
        }
        if let Some(filming) = &mut self.filming {
            if filming.taken() < filming.wants() && filming.since * RATE >= filming.taken() as f32 {
                filming.comes.push(renderer.photograph(gpu, world, filming.camera(), play.time));
            }
            let _ = gpu.device.poll(wgpu::PollType::Poll);
            while let Some(first) = filming.comes.first() {
                match first.try_recv() {
                    Ok(pixels) => {
                        filming.done.push(pixels);
                        filming.comes.remove(0);
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.filming = None;
                        return;
                    }
                }
            }
            if filming.done.len() == filming.wants() && let Some(Filming { post, done, .. }) = self.filming.take() {
                let (send, comes) = channel();
                std::thread::spawn(move || send.send(packed(&done)));
                self.prints = Some((post, comes));
            }
            return;
        }
        if is_read {
            // Nothing may move while he looks at it, though something new has come.
            return;
        }
        if let Some((mut post, comes)) = self.prints.take() {
            match comes.try_recv() {
                Ok(file) if !file.is_empty() => {
                    post.file = file.into();
                    self.publish(&mut play.pocket, post);
                }
                Err(TryRecvError::Empty) => self.prints = Some((post, comes)),
                _ => {}
            }
            return;
        }
        let turn = self.feed.turn;
        if self.calm>6.0 && let Some(shot)=play.street_shot() {
            self.calm=0.0;
            self.feed.turn+=1;
            self.film(shot,true,world.scene,turn);
            return;
        }
        // A crash is news, but not every scratch of somebody who drives like that all day.
        let crash = if self.calm > 45.0 { play.onlooker(turn) } else { None };
        if let Some(shot) = crash {
            self.calm = 0.0;
            self.feed.turn += 1;
            self.film(shot, true, world.scene, turn);
            return;
        }
        let inside = play.at_party();
        if inside && !self.was_at_club {
            self.next = self.next.min(2.5);
        }
        self.was_at_club = inside;
        if self.next > 0.0 {
            return;
        }
        self.feed.turn += 1;
        self.next = 35.0 + (turn * 13 % 24) as f32;
        let recent: Vec<_> = self.posts().iter().filter_map(|it| it.person).take(5).collect();
        let shot = match turn % 4 {
            0 | 2 => play.selfie(turn, &recent).or_else(|| play.sight(turn, &recent)),
            1 => play.sight(turn, &recent),
            _ => None,
        };
        if let Some(shot) = shot {
            let moves = matches!(shot.subject, Subject::Selfie(Outing::Party(_))) && turn.is_multiple_of(4);
            self.film(shot, moves, world.scene, turn);
        } else if turn % 2 == 1 && let Some(post) = self.an_older_one() {
            self.publish(&mut play.pocket, post);
        }
    }

    fn film(&mut self, shot: Shot, moves: bool, scene: &Scene, turn: usize) {
        let mut post = Post::of(&shot, moves, scene, turn);
        // Walk the pool until we find the least recently used caption.
        for offset in 1..=16 {
            if !self.posts().iter().take(12).any(|p|p.caption==post.caption) {break;}
            let next=Post::of(&shot,moves,scene,turn+offset);
            let since=|text:&str|self.posts().iter().position(|p|p.caption==text).unwrap_or(usize::MAX);
            if since(&next.caption)>since(&post.caption) {post.caption=next.caption;}
        }
        self.filming = Some(Filming { post, shot, done: Vec::new(), comes: Vec::new(), since: 0.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_of_the_archive_can_be_shown() {
        for story in STORIES.iter().chain(NIGHT) {
            let image = unpacked(story.photo).expect(story.caption);
            let [wide, high] = image.resolution().map(|it| it as u32);
            if story.moves {
                assert_eq!([wide, high], [ACROSS * PHOTOGRAPH, FRAMES / ACROSS * PHOTOGRAPH], "{}", story.caption);
            } else {
                assert_eq!(wide, high, "{}", story.caption);
            }
        }
        assert!(STORIES[..FIRST].iter().any(|it| it.moves) && STORIES.len() > FIRST);
    }

    #[test]
    fn a_clip_goes_there_and_back() {
        let mut post = Post::archive(0, 0.0);
        assert_eq!(post.part(3.0).size(), vec2(1.0, 1.0));
        post.moves = true;
        let at = |frame: u32| post.part((frame as f32 + 0.5) / RATE);
        assert_eq!(at(0), at(2 * (FRAMES - 1)));
        assert_eq!(at(3), at(2 * (FRAMES - 1) - 3));
        assert!((0..40).all(|it| Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)).contains_rect(at(it))));
        assert_ne!(at(0), at(1));
    }

    #[test]
    fn pictures_are_packed_beside_each_other() {
        let frame = |it: u8| [20 * it, 0, 200 - 10 * it, 255].repeat((PHOTOGRAPH * PHOTOGRAPH) as usize);
        let frames: Vec<_> = (0..FRAMES as u8).map(frame).collect();
        let image = unpacked(&packed(&frames)).unwrap();
        let mut post = Post::archive(0, 0.0);
        post.moves = true;
        for index in 0..FRAMES {
            let middle = post.part((index as f32 + 0.5) / RATE).center();
            let at = (middle.y * image.resolution()[1] as f32) as usize * image.resolution()[0] + (middle.x * image.resolution()[0] as f32) as usize;
            assert!(image.pixels()[at].r().abs_diff(20 * index as u8) < 8, "{index}");
        }
    }

    #[test]
    fn others_write_something_below_a_new_post() {
        let mut post = Post::anew(0);
        for _ in 0..3000 {
            post.age += 0.5;
            post.talk(1);
        }
        let own: Vec<_> = STORIES[0].comments.iter().map(|it| (it.0.to_string(), it.1.to_string())).collect();
        assert_eq!(post.comments, own);
        post = Post { photo: Photo::Camera(4), comments: Vec::new(), wants: 6, age: 0.0, ..post };
        for _ in 0..3000 {
            post.age += 0.5;
            post.talk(104);
        }
        assert_eq!(post.comments.len(), 6);
    }
}
