//! Finding the original's files in the many ways a copy of it can lie about.

use std::path::{Path, PathBuf};

/// Files the DATA directory of *Syndicate* has. The data disk, *American
/// Revolt*, has a DATA of its own with most of the same names, but not the
/// first of these.
const NEEDED: [&str; 3] = ["HSPR-0.DAT", "HBLK01.DAT", "GAME01.DAT"];
/// And those of the data disk's.
const REVOLT: [&str; 4] = ["HSPR-0-D.DAT", "MSPR-0-D.DAT", "HBLK01.DAT", "GAME01.DAT"];
/// Those of the program in front of both games on their one CD (SYND.EXE), which asks for the
/// one to be played.
const FRONT: [&str; 2] = ["SELECT.DAT", "LIGHT.DAT"];
/// How far below a folder is looked, and in how many folders at the most.
const DEEP: usize = 4;
const MANY: usize = 2000;

fn upper(p: &Path) -> String {
    p.file_name()
        .map_or(String::new(), |n| n.to_string_lossy().to_ascii_uppercase())
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    all.sort();
    all
}

fn has(dir: &Path, needed: &[&str]) -> bool {
    let names: Vec<_> = entries(dir).iter().map(|p| upper(p)).collect();
    needed.iter().all(|n| names.iter().any(|m| m == n))
}

/// Is it *American Revolt*'s?
pub fn is_revolt(dir: &Path) -> bool {
    has(dir, &REVOLT)
}

/// The DATA directory: a folder itself or the nearest below it.
pub fn within(dir: &Path) -> Option<PathBuf> {
    below(dir, &NEEDED)
}

fn below(dir: &Path, needed: &[&str]) -> Option<PathBuf> {
    let (mut level, mut left) = (vec![dir.to_path_buf()], MANY);
    for _ in 0..=DEEP {
        level.truncate(left);
        left -= level.len();
        if let Some(found) = level.iter().find(|d| has(d, needed)) {
            return Some(found.clone());
        }
        level = level.iter().flat_map(|d| entries(d)).collect();
        level.retain(|p| p.is_dir());
    }
    None
}

/// The same for a folder the program happens to be in: it is not all
/// searched, only what in it is called DATA or something like the game.
pub fn near(dir: &Path) -> Option<PathBuf> {
    about(dir, &NEEDED)
}

fn about(dir: &Path, needed: &[&str]) -> Option<PathBuf> {
    if has(dir, needed) {
        return Some(dir.to_path_buf());
    }
    let likely = |p: &&PathBuf| {
        let name = upper(p);
        let named = name.starts_with("DATA") || name.starts_with("SYND") || name.contains("REVOLT");
        p.is_dir() && named
    };
    entries(dir)
        .iter()
        .filter(likely)
        .find_map(|p| below(p, needed))
}

/// *American Revolt*'s DATA directory: about the first game's, up to three
/// folders above it (in GOG's copy it is `DATADISK/DATA` beside the first
/// game's own folder), or where the program itself looks.
pub fn revolt(data: &Path) -> Option<PathBuf> {
    beside(data, &REVOLT)
}

/// The DATA directory of the program in front of both games: in GOG's copy it is `DATA`
/// beside their two folders.
pub fn front(data: &Path) -> Option<PathBuf> {
    beside(data, &FRONT)
}

fn beside(data: &Path, needed: &[&str]) -> Option<PathBuf> {
    let from = std::fs::canonicalize(data).unwrap_or(data.to_path_buf());
    let above = from.ancestors().take(4).map(Path::to_path_buf);
    above.chain(places()).find_map(|p| about(&p, needed))
}

/// The folders to look near, in order: where the program was started and two
/// above (cargo runs tests from a crate's own), and those the program is in.
pub fn places() -> Vec<PathBuf> {
    let here = std::env::current_dir().ok();
    let exe = std::env::current_exe().ok();
    let up = |p: &Option<PathBuf>, skip: usize, n: usize| -> Vec<PathBuf> {
        let all = p.iter().flat_map(|p| p.ancestors());
        all.skip(skip).take(n).map(Path::to_path_buf).collect()
    };
    // On a Mac the program is three folders down in its .app.
    [up(&here, 0, 3), up(&exe, 1, 4)].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let id = std::process::id();
            Folder(std::env::temp_dir().join(format!("open-syndicate-{name}-{id}")))
        }
        fn put(&self, dir: &str, names: &[&str]) {
            std::fs::create_dir_all(self.0.join(dir)).unwrap();
            for n in names {
                std::fs::write(self.0.join(dir).join(n), b"").unwrap();
            }
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    #[test]
    fn the_games_files_are_found_and_not_the_data_disks() {
        let f = Folder::new("find");
        // As on the CD and in GOG's: the data disk's, which comes first by name.
        f.put("syndicate-gog/DATADISK/DATA", &REVOLT);
        f.put("syndicate-gog/DATA", &["FONT.DAT"]);
        assert_eq!((near(&f.0), within(&f.0)), (None, None));
        f.put("syndicate-gog/SYNDICAT/DATA", &NEEDED);
        let data = f.0.join("syndicate-gog/SYNDICAT/DATA");
        assert_eq!(near(&f.0), Some(data.clone()));
        for from in [
            "",
            "syndicate-gog",
            "syndicate-gog/SYNDICAT",
            "syndicate-gog/SYNDICAT/DATA",
        ] {
            assert_eq!(within(&f.0.join(from)), Some(data.clone()), "{from}");
        }
        // The data disk's from there, and from an older copy beside it.
        let disk = std::fs::canonicalize(f.0.join("syndicate-gog/DATADISK/DATA")).unwrap();
        assert_eq!(revolt(&data), Some(disk.clone()));
        // And the files of the program in front of both.
        f.put("syndicate-gog/DATA", &FRONT);
        let first = std::fs::canonicalize(f.0.join("syndicate-gog/DATA")).unwrap();
        assert_eq!(front(&data), Some(first.clone()));
        f.put("syndicate/SYNDICAT/DATA", &NEEDED);
        assert_eq!(revolt(&f.0.join("syndicate/SYNDICAT/DATA")), Some(disk));
        assert_eq!(front(&f.0.join("syndicate/SYNDICAT/DATA")), Some(first));
    }

    #[test]
    fn small_letters_do_and_other_folders_are_left_alone() {
        let f = Folder::new("near");
        let small = NEEDED.map(str::to_ascii_lowercase);
        let small: Vec<_> = small.iter().map(String::as_str).collect();
        f.put("games/old/data", &small);
        // Found when it is pointed at, not when it is only somewhere about.
        assert_eq!(near(&f.0), None);
        assert_eq!(within(&f.0), Some(f.0.join("games/old/data")));
        f.put("data", &small);
        assert_eq!(near(&f.0), Some(f.0.join("data")));
        assert_eq!(near(&f.0.join("data")), Some(f.0.join("data")));
    }
}
