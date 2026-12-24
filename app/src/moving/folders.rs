//! The folders under the former name, and where they go.

use super::FORMER;
use crate::guard::IDENTIFIER;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// The journals and the door for a second start: of no use to another version.
const LEFT_BEHIND: [&str; 3] = ["journal", "native-journal", "instance"];

pub struct Folders {
    /// From and to, the folder of data last: it is the sign that something is left to move.
    pub moved: Vec<(PathBuf, PathBuf)>,
    pub cache: Option<PathBuf>,
}

impl Folders {
    pub fn of_this_person() -> Option<Self> {
        let data = dirs::data_dir()?;
        let settings = dirs::config_dir().filter(|settings| *settings != data);
        let pair = |parent: PathBuf| (parent.join(FORMER), parent.join(IDENTIFIER));
        let moved = settings.into_iter().chain([data]).map(pair).collect();
        Some(Self { moved, cache: dirs::cache_dir().map(|dir| dir.join(FORMER)) })
    }

    pub fn are_left(&self) -> bool {
        self.moved.last().is_some_and(|(from, _)| from.is_dir())
    }

    pub fn carry(&self) -> io::Result<()> {
        self.moved.iter().try_for_each(|(from, to)| carry_inside(from, to))
    }

    pub fn delete(&self) {
        let former = self.cache.iter().chain(self.moved.iter().map(|(from, _)| from));
        for folder in former {
            if let Err(error) = fs::remove_dir_all(folder)
                && error.kind() != io::ErrorKind::NotFound
            {
                log::warn!("a former folder could not be deleted: {}", error.kind());
                return;
            }
        }
    }
}

/// Each thing in the folder goes over whole, by its name alone: the journal has already made the folder it goes to.
fn carry_inside(from: &Path, to: &Path) -> io::Result<()> {
    if !from.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let stays = LEFT_BEHIND.iter().any(|name| entry.file_name() == *name);
        if !stays && !target.try_exists()? {
            fs::rename(entry.path(), target)?;
        }
    }
    Ok(())
}
