//! How a client finds the app and proves that it may talk to it.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The app's own folder.
pub fn support_folder() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(home.join("Library/Application Support/Terrain Studio"))
}

/// Kept in a file that only the user can read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Connection {
    pub port: u16,
    /// Every request has to show it. It stays the same when the app restarts.
    pub token: String,
}

impl Connection {
    pub fn read(folder: &Path) -> io::Result<Self> {
        let text = fs::read_to_string(file(folder))?;
        Ok(serde_json::from_str(&text)?)
    }

    /// Announces a new port. The token stays the one from last time.
    pub(crate) fn announce(folder: &Path, port: u16) -> io::Result<Self> {
        let token = match Self::read(folder) {
            Ok(Self { token, .. }) if token.len() == 64 => token,
            _ => new_token()?,
        };
        let connection = Self { port, token };
        fs::create_dir_all(folder)?;
        // A new file each time, so that nobody who could read the old one can
        // still read this one.
        let draft = folder.join("mcp.part");
        let _ = fs::remove_file(&draft);
        let mut options = OpenOptions::new();
        let mut open = options
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&draft)?;
        open.write_all(serde_json::to_string_pretty(&connection)?.as_bytes())?;
        fs::rename(&draft, file(folder))?;
        Ok(connection)
    }

    /// Whether a request shows the right token. It takes the same time for every
    /// wrong one, which gives nothing away.
    pub(crate) fn admits(&self, shown: &str) -> bool {
        let (shown, token) = (shown.as_bytes(), self.token.as_bytes());
        let difference = shown.iter().zip(token).fold(0, |sum, (a, b)| sum | (a ^ b));
        shown.len() == token.len() && difference == 0
    }
}

fn file(folder: &Path) -> PathBuf {
    folder.join("mcp.json")
}

fn new_token() -> io::Result<String> {
    let mut bytes = [0; 32];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}
