//! Original Syndicate (Bullfrog, 1993) DOS data formats.
//! Every decoder is validated against the shipped data: see tests/real_data.rs
//! (run with SYNDICATE_DATA=/path/to/SYNDICAT/DATA).

pub mod anim;
pub mod find;
pub mod fli;
pub mod font;
pub mod game;
pub mod image;
pub mod map;
pub mod rnc;
pub mod sound;
pub mod sprite;
pub mod tiles;
pub mod xmidi;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("format: {0}")]
    Format(String),
    #[error("crc: {0}")]
    Crc(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

/// Read a file from the game's DATA directory, case-insensitively, RNC-unpacked.
pub fn load(dir: &std::path::Path, name: &str) -> Result<Vec<u8>, Error> {
    let want = name.to_ascii_uppercase();
    for e in std::fs::read_dir(dir)?.flatten() {
        if e.file_name().to_string_lossy().to_ascii_uppercase() == want {
            return rnc::maybe_unpack(&std::fs::read(e.path())?);
        }
    }
    Err(Error::Io(std::io::Error::new(
        std::io::ErrorKind::NotFound,
        name.to_string(),
    )))
}

/// A bank's two files: its table (.TAB) and what the table is of (.DAT).
pub fn load_bank(dir: &std::path::Path, name: &str) -> Result<(Vec<u8>, Vec<u8>), Error> {
    let of = |kind: &str| load(dir, &format!("{name}.{kind}"));
    Ok((of("TAB")?, of("DAT")?))
}

/// Locate the original DATA directory: $SYNDICATE_DATA, else near where the
/// program was started or is (`find`).
pub fn data_dir() -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var_os("SYNDICATE_DATA") {
        return Some(p.into());
    }
    find::places().iter().find_map(|p| find::near(p))
}

/// *American Revolt*'s DATA directory: $SYNDICATE_REVOLT_DATA, else near the
/// first game's (`find::revolt`).
pub fn revolt_dir(data: &std::path::Path) -> Option<std::path::PathBuf> {
    match std::env::var_os("SYNDICATE_REVOLT_DATA") {
        Some(p) => Some(p.into()),
        None => find::revolt(data),
    }
}

/// For tests that need the original data: the DATA directory, or `None` after
/// saying on stderr that the test is being skipped. With SYNDICATE_REQUIRE_DATA
/// set, a missing directory panics instead, so a run that is meant to check
/// the real data cannot pass by skipping everything.
pub fn data_dir_for_tests() -> Option<std::path::PathBuf> {
    let dir = data_dir();
    if dir.is_none() {
        let msg = "no game data (set SYNDICATE_DATA or put it in ./syndicate/SYNDICAT/DATA)";
        if std::env::var_os("SYNDICATE_REQUIRE_DATA").is_some() {
            panic!("{msg}");
        }
        eprintln!("{msg}; skipping");
    }
    dir
}
