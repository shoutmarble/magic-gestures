//! JSON manifest + WAV files in the app's data dir.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::stroke::Stroke;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub id: u64,
    pub name: String,
    pub strokes: Vec<Stroke>,
    pub audio_file: Option<String>,
}

#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    pub entries: Vec<Entry>, // newest first
    next_n: u64, // monotonic "Magic N" counter; not reused after in-session deletes
}

impl Store {
    pub fn load(dir: PathBuf) -> Store {
        let manifest = dir.join("entries.json");
        let entries: Vec<Entry> = match fs::read(&manifest) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|_| {
                let _ = fs::rename(&manifest, dir.join("entries.json.bad"));
                Vec::new()
            }),
            Err(_) => Vec::new(),
        };
        let next_n = max_name_suffix(&entries);
        Store { dir, entries, next_n }
    }

    pub fn add(&mut self, strokes: Vec<Stroke>, audio: Option<Vec<u8>>) -> io::Result<u64> {
        fs::create_dir_all(&self.dir)?;
        let id = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
        let audio_file = match audio {
            Some(bytes) => {
                let f = format!("{id}.wav");
                fs::write(self.dir.join(&f), bytes)?;
                Some(f)
            }
            None => None,
        };
        let entry = Entry { id, name: self.next_name(), strokes, audio_file };
        self.entries.insert(0, entry);
        self.save_manifest()?;
        Ok(id)
    }

    pub fn delete(&mut self, id: u64) -> io::Result<()> {
        if let Some(pos) = self.entries.iter().position(|e| e.id == id) {
            let e = self.entries.remove(pos);
            if let Some(f) = e.audio_file {
                let _ = fs::remove_file(self.dir.join(f));
            }
            self.save_manifest()?;
        }
        Ok(())
    }

    pub fn get(&self, id: u64) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn audio_path(&self, entry: &Entry) -> Option<PathBuf> {
        entry.audio_file.as_ref().map(|f| self.dir.join(f))
    }

    fn next_name(&mut self) -> String {
        self.next_n += 1;
        format!("Magic {}", self.next_n)
    }

    fn save_manifest(&self) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        fs::write(self.dir.join("entries.json"), serde_json::to_vec_pretty(&self.entries).unwrap())
    }
}

fn max_name_suffix(entries: &[Entry]) -> u64 {
    entries.iter().filter_map(|e| e.name.strip_prefix("Magic "))
        .filter_map(|s| s.parse::<u64>().ok()).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stroke::{Point, Stroke};

    fn stroke() -> Stroke {
        Stroke { points: vec![Point { x: 0.1, y: 0.1, t_ms: 0 }, Point { x: 0.2, y: 0.2, t_ms: 100 }] }
    }

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mg-store-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn add_and_reload() {
        let dir = tmpdir("add");
        let mut s = Store::load(dir.clone());
        let id = s.add(vec![stroke()], Some(b"RIFFfake".to_vec())).unwrap();
        assert_eq!(s.entries[0].name, "Magic 1");
        assert_eq!(s.entries[0].audio_file, Some(format!("{id}.wav")));
        assert!(dir.join(format!("{id}.wav")).exists());

        let s2 = Store::load(dir.clone());
        assert_eq!(s2.entries.len(), 1);
        assert_eq!(s2.entries[0].strokes, vec![stroke()]);
        assert_eq!(s2.audio_path(&s2.entries[0]).unwrap(), dir.join(format!("{id}.wav")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_increment_past_deletes() {
        let dir = tmpdir("names");
        let mut s = Store::load(dir.clone());
        let _ = s.add(vec![stroke()], None).unwrap();
        let id2 = s.add(vec![stroke()], None).unwrap();
        s.delete(id2).unwrap();
        let _ = s.add(vec![stroke()], None).unwrap();
        assert_eq!(s.entries[0].name, "Magic 3"); // max suffix + 1, not len + 1
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_removes_wav() {
        let dir = tmpdir("delete");
        let mut s = Store::load(dir.clone());
        let id = s.add(vec![stroke()], Some(vec![1, 2, 3])).unwrap();
        s.delete(id).unwrap();
        assert!(s.entries.is_empty());
        assert!(!dir.join(format!("{id}.wav")).exists());
        let s2 = Store::load(dir.clone());
        assert!(s2.entries.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_manifest_is_backed_up() {
        let dir = tmpdir("corrupt");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("entries.json"), b"not json!!").unwrap();
        let s = Store::load(dir.clone());
        assert!(s.entries.is_empty());
        assert!(dir.join("entries.json.bad").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
