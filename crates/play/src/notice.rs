//! What comes up at the edge of the screen by itself while his phone stays where it is: somebody
//! writes or calls, or RydeGo has work for him.

use crate::phone::App;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    /// Somebody has written, or an app has something to say.
    Text,
    /// Somebody needs him. He can take it or leave it.
    Order,
    Call,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub about: About,
    /// Who it comes from, and whether that is a person or an app.
    pub from: String,
    pub person: bool,
    /// The app that it comes with. Without one it is an ordinary message or call.
    pub app: Option<App>,
    /// What it is about, if that is worth a line of its own.
    pub title: String,
    pub text: String,
    /// What he gets for it.
    pub rusos: Option<i64>,
    /// He can answer it, and not only read it.
    pub asks: bool,
    /// Seconds since it came, and until it goes again by itself.
    pub since: f32,
    pub left: f32,
}

impl Notice {
    /// Somebody writes, or somebody whom he knows from an app.
    pub fn from(name: &str, app: Option<App>, text: String, left: f32) -> Self {
        let from = name.to_owned();
        Self { about: About::Text, from, person: true, app, title: String::new(), text, rusos: None, asks: false, since: 0.0, left }
    }

    /// An app has something to say.
    pub fn of(app: App, text: String, left: f32) -> Self {
        Self { person: false, ..Self::from(app.title(), Some(app), text, left) }
    }

    /// He calls somebody, or they call him.
    pub fn call(name: &str, text: &str, left: f32) -> Self {
        Self { about: About::Call, ..Self::from(name, None, text.to_owned(), left) }
    }

    /// The same one as another, although its words may have changed.
    pub fn is(&self, other: &Self) -> bool {
        self.about == other.about && self.from == other.from && (self.about != About::Text || self.text == other.text)
    }
}
