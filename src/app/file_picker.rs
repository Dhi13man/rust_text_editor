use std::io;
use std::path::{Path, PathBuf};

use crate::inputs::key::Key;

/// Folder browser behind the open prompt
pub(super) struct FilePicker {
    dir: PathBuf,
    /// Name and "is a folder", folders first
    entries: Vec<(String, bool)>,
    selected: usize,
}

pub(super) enum Picked {
    Browsing,
    Cancelled,
    File(String),
}

impl FilePicker {
    /// Lists `path`, taken from the working directory. A blank path lists the working directory.
    pub(super) fn open(path: &str) -> io::Result<Self> {
        let path = if path.trim().is_empty() { "." } else { path };
        Self::list(Path::new(path).canonicalize()?)
    }

    fn list(dir: PathBuf) -> io::Result<Self> {
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            // Paths are passed on as `String`, so names that are not UTF-8 are left out.
            if let Ok(name) = entry.file_name().into_string() {
                entries.push((name, entry.path().is_dir()));
            }
        }
        entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        Ok(Self {
            dir,
            entries,
            selected: 0,
        })
    }

    pub(super) fn dir(&self) -> &Path {
        &self.dir
    }

    pub(super) fn entries(&self) -> &[(String, bool)] {
        &self.entries
    }

    pub(super) fn selected(&self) -> usize {
        self.selected
    }

    /// Moves through the list and the folders. A folder that cannot be listed leaves the view as it is.
    pub(super) fn handle(&mut self, key: Key) -> io::Result<Picked> {
        match key {
            Key::Esc => return Ok(Picked::Cancelled),
            Key::Up => self.selected = self.selected.saturating_sub(1),
            Key::Down if self.selected + 1 < self.entries.len() => self.selected += 1,
            Key::Left | Key::Backspace => {
                if let Some(parent) = self.dir.parent() {
                    *self = Self::list(parent.to_path_buf())?;
                }
            }
            Key::Enter | Key::Right => {
                if let Some((name, is_dir)) = self.entries.get(self.selected) {
                    let path = self.dir.join(name);
                    if *is_dir {
                        *self = Self::list(path)?;
                    } else if key == Key::Enter {
                        return Ok(Picked::File(relative(path)?));
                    }
                }
            }
            _ => {}
        }
        Ok(Picked::Browsing)
    }
}

/// Spells a file the way it is usually typed, so it is not opened into a second buffer.
fn relative(path: PathBuf) -> io::Result<String> {
    let cwd = std::env::current_dir()?;
    let path = path.strip_prefix(&cwd).unwrap_or(&path);
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "path is not UTF-8"))
}
