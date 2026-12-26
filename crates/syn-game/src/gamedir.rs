//! Where the original's files are: the folder given, one the program finds by
//! itself (`syn_formats::data_dir`), the one chosen last time — or the player
//! is asked for it.

use rfd::{FileDialog, MessageDialog, MessageLevel};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};
use syn_formats::find;
use syn_shell::settings::Settings;

/// `None` if the player would not say.
pub fn find(given: Option<OsString>) -> Option<PathBuf> {
    if let Some(dir) = given.map(PathBuf::from) {
        return Some(find::within(&dir).unwrap_or(dir));
    }
    syn_formats::data_dir()
        .or_else(|| find::within(&chosen()?))
        .or_else(ask)
}

/// The file the folder chosen is kept in, beside the settings.
fn note() -> Option<PathBuf> {
    Some(Settings::path()?.with_file_name("game-folder.txt"))
}

fn chosen() -> Option<PathBuf> {
    let dir = std::fs::read_to_string(note()?).ok()?;
    (!dir.trim().is_empty()).then(|| dir.trim().into())
}

fn keep(dir: &Path) -> std::io::Result<()> {
    let Some(file) = note() else { return Ok(()) };
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(file, dir.display().to_string())
}

fn ask() -> Option<PathBuf> {
    eprintln!("the game's files were not found: asking for their folder (or give it: open-syndicate FOLDER)");
    loop {
        let dir = FileDialog::new()
            .set_title("Where is Syndicate? Choose the folder your copy of the game is in")
            .pick_folder()?;
        if let Some(data) = find::within(&dir) {
            if let Err(e) = keep(&data) {
                eprintln!("the folder is not remembered: {e}");
            }
            return Some(data);
        }
        let words = format!(
            "Syndicate's files are not in {} (a folder DATA with HSPR-0.DAT, HBLK01.DAT and the rest).",
            dir.display()
        );
        say("Not Syndicate", &words);
    }
}

/// A box with something to say.
pub fn say(title: &str, words: &str) {
    MessageDialog::new()
        .set_level(MessageLevel::Warning)
        .set_title(title)
        .set_description(words)
        .show();
}
