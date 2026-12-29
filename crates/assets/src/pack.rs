//! Files with prepared textures and models: many blocks of bytes, then an index
//! that people can read, and at the very end how long the index is.

use std::fs::{self, File};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// How a pack begins. The number goes up whenever old packs stop making sense.
const START: &[u8] = b"terrain pack 1\n";

#[derive(Serialize, Deserialize)]
struct Index<T> {
    about: T,
    /// Where each block begins, and its length.
    blocks: Vec<[u64; 2]>,
}

pub struct PackWriter {
    path: PathBuf,
    draft: PathBuf,
    file: BufWriter<File>,
    blocks: Vec<[u64; 2]>,
    end: u64,
}

impl PackWriter {
    pub fn create(path: &Path) -> Result<Self, String> {
        let draft = path.with_extension("part");
        let create = || {
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            let mut file = BufWriter::new(File::create(&draft)?);
            file.write_all(START)?;
            Ok(file)
        };
        Ok(Self {
            file: create().map_err(|error| problem(path, error))?,
            path: path.into(),
            draft,
            blocks: Vec::new(),
            end: START.len() as u64,
        })
    }

    /// Adds a block and returns its number.
    pub fn add(&mut self, bytes: &[u8]) -> Result<usize, String> {
        let written = self.file.write_all(bytes);
        written.map_err(|error| problem(&self.path, error))?;
        self.blocks.push([self.end, bytes.len() as u64]);
        self.end += bytes.len() as u64;
        Ok(self.blocks.len() - 1)
    }

    /// Writes the index. Only then does the file appear under its name.
    pub fn finish(mut self, about: impl Serialize) -> Result<(), String> {
        let index = Index {
            about,
            blocks: std::mem::take(&mut self.blocks),
        };
        let index = serde_json::to_vec_pretty(&index).map_err(|error| error.to_string())?;
        let mut write = || {
            self.file.write_all(&index)?;
            self.file.write_all(&(index.len() as u64).to_le_bytes())?;
            self.file.flush()?;
            fs::rename(&self.draft, &self.path)
        };
        write().map_err(|error| problem(&self.path, error))
    }
}

/// An open pack. Its blocks stay on disk until they are asked for.
pub struct Pack<T> {
    pub about: T,
    path: PathBuf,
    file: File,
    blocks: Vec<[u64; 2]>,
}

impl<T: DeserializeOwned> Pack<T> {
    pub fn open(path: &Path) -> Result<Self, String> {
        let broken = || format!("{} is damaged", path.display());
        let mut file = File::open(path).map_err(|error| problem(path, error))?;
        let mut start = [0; START.len()];
        let mut length = [0; 8];
        let mut read = || {
            file.read_exact(&mut start)?;
            let end = file.seek(SeekFrom::End(-8))?;
            file.read_exact(&mut length)?;
            Ok(end)
        };
        let end = read().map_err(|error| problem(path, error))?;
        let length = u64::from_le_bytes(length);
        if start != START || length > end {
            return Err(broken());
        }
        let mut index = vec![0; length as usize];
        let mut read = || {
            file.seek(SeekFrom::Start(end - length))?;
            file.read_exact(&mut index)
        };
        read().map_err(|error| problem(path, error))?;
        let index: Index<T> = serde_json::from_slice(&index).map_err(|_| broken())?;
        let fits =
            |&[from, length]: &[u64; 2]| from.checked_add(length).is_some_and(|it| it <= end);
        if !index.blocks.iter().all(fits) {
            return Err(broken());
        }
        Ok(Self {
            about: index.about,
            path: path.into(),
            file,
            blocks: index.blocks,
        })
    }

    pub fn read(&mut self, block: usize) -> Result<Vec<u8>, String> {
        let length = self.blocks.get(block).map_or(0, |it| it[1]);
        let mut bytes = vec![0; length as usize];
        self.read_part(block, 0, &mut bytes)?;
        Ok(bytes)
    }

    /// Fills `bytes` with what lies so many bytes into a block.
    pub fn read_part(&mut self, block: usize, offset: u64, bytes: &mut [u8]) -> Result<(), String> {
        let &[from, length] = self
            .blocks
            .get(block)
            .ok_or_else(|| format!("{} has no block {block}", self.path.display()))?;
        if offset.checked_add(bytes.len() as u64).is_none_or(|end| end > length) {
            return Err(format!("block {block} of {} is shorter than that", self.path.display()));
        }
        let mut read = || {
            self.file.seek(SeekFrom::Start(from + offset))?;
            self.file.read_exact(bytes)
        };
        read().map_err(|error| problem(&self.path, error))
    }

    /// Opens a block by itself, for whoever reads it little by little.
    pub fn part(&self, block: usize) -> Result<Part, String> {
        let &[from, length] = self.blocks.get(block).ok_or_else(|| format!("{} has no block {block}", self.path.display()))?;
        let open = || {
            let mut file = File::open(&self.path)?;
            file.seek(SeekFrom::Start(from))?;
            Ok(file)
        };
        Ok(Part { file: open().map_err(|error| problem(&self.path, error))?, from, length, at: 0 })
    }
}

/// A block of a pack, which can be read like a file of its own.
pub struct Part {
    file: File,
    from: u64,
    length: u64,
    at: u64,
}

impl Part {
    /// In bytes.
    pub fn length(&self) -> u64 {
        self.length
    }
}

impl Read for Part {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        let left = self.length.saturating_sub(self.at).min(bytes.len() as u64) as usize;
        let count = self.file.read(&mut bytes[..left])?;
        self.at += count as u64;
        Ok(count)
    }
}

impl Seek for Part {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let place = match to {
            SeekFrom::Start(it) => Some(it),
            SeekFrom::End(it) => self.length.checked_add_signed(it),
            SeekFrom::Current(it) => self.at.checked_add_signed(it),
        };
        self.at = place.ok_or(std::io::ErrorKind::InvalidInput)?;
        self.file.seek(SeekFrom::Start(self.from + self.at))?;
        Ok(self.at)
    }
}

fn problem(path: &Path, error: std::io::Error) -> String {
    format!("{}: {error}", path.display())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_come_back_and_damage_is_noticed() {
        let name = format!("terrain-studio-pack-{}", std::process::id());
        let path = std::env::temp_dir().join(name).join("test.pack");
        let mut writer = PackWriter::create(&path).unwrap();
        writer.add(b"first").unwrap();
        assert_eq!(writer.add(&[7; 1000]), Ok(1));
        assert!(!path.exists(), "nobody sees it half-written");
        writer.finish(["anything"]).unwrap();

        let mut pack: Pack<Vec<String>> = Pack::open(&path).unwrap();
        assert_eq!(pack.about, ["anything"]);
        assert_eq!(pack.read(0).unwrap(), b"first");
        assert_eq!(pack.read(1).unwrap(), [7; 1000]);
        assert!(pack.read(2).is_err());
        let mut part = [0; 3];
        pack.read_part(0, 2, &mut part).unwrap();
        assert_eq!(&part, b"rst");
        assert!(pack.read_part(0, 3, &mut part).is_err(), "it must not run into the next block");
        let (mut own, mut rest) = (pack.part(0).unwrap(), Vec::new());
        own.seek(SeekFrom::End(-3)).unwrap();
        own.read_to_end(&mut rest).unwrap();
        assert_eq!((rest.as_slice(), own.length()), (&b"rst"[..], 5));
        assert!(own.seek(SeekFrom::Current(-6)).is_err());

        let whole = fs::read(&path).unwrap();
        for bad in [&whole[..whole.len() - 9], &whole[1..], b"terrain pack 1\n"] {
            fs::write(&path, bad).unwrap();
            assert!(Pack::<Vec<String>>::open(&path).is_err());
        }
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
