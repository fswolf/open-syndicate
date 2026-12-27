//! What the options overlay sets, and the file it is kept in.
//!
//! None of this is the original's: the game of 1993 has three switches
//! (F1, F2, F5) and a speed, which stay where they were. These are the
//! viewer's own — how loud, and how the 640 x 400 picture is put into a
//! window of today.

use std::path::PathBuf;

/// How big the picture is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scaling {
    /// The largest whole number of times that fits: every pixel the same
    /// size.
    Integer,
    /// As large as fits, the shape kept.
    Fit,
    /// The whole window, whatever its shape.
    Stretch,
}

/// The picture's shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aspect {
    /// 640 x 400 square pixels: 16 to 10.
    Square,
    /// 4 to 3, as a monitor of the time showed it: pixels a fifth taller
    /// than wide.
    Monitor,
}

/// How the pixels in between are made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// The nearest pixel.
    Nearest,
    /// Whole pixels with only their edges blended: even at sizes that are
    /// not whole multiples.
    Sharp,
    /// Every pixel blended with its neighbours.
    Smooth,
    /// Scale2x and Scale3x (EPX): edges rounded by looking at each pixel's
    /// four neighbours, then as `Sharp`.
    Scale2x,
    Scale3x,
}

/// Who shows the mouse's pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointer {
    /// The system, with the game's own shapes: it goes with the mouse
    /// whatever the game is at.
    System,
    /// The game, in its picture, as the original does: on the screens it
    /// moves only when one of their passes draws it.
    Picture,
}

/// The team's agents inside buildings and behind them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hidden {
    /// The map is opened round them.
    Shown,
    /// Only their numbers are seen, as in the original.
    Covered,
}

/// Which game is played, where the files of both are there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Campaign {
    Syndicate,
    Revolt,
}

/// What the game is told in: the languages the original was sold in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    French,
    Italian,
    German,
    Spanish,
}

/// A setting with a fixed list of values, for the file and the overlay.
pub trait Choice: Sized + Copy + PartialEq + 'static {
    /// Every value with its name in the file and its words in the overlay.
    const ALL: &'static [(Self, &'static str, &'static str)];

    fn key(self) -> &'static str {
        Self::ALL.iter().find(|c| c.0 == self).map_or("", |c| c.1)
    }
    fn label(self) -> &'static str {
        Self::ALL.iter().find(|c| c.0 == self).map_or("", |c| c.2)
    }
    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.iter().find(|c| c.1 == key).map(|c| c.0)
    }
    /// The value `by` places on in the list, round and round.
    fn step(self, by: isize) -> Self {
        let n = Self::ALL.len() as isize;
        let at = Self::ALL.iter().position(|c| c.0 == self).unwrap_or(0) as isize;
        Self::ALL[(at + by).rem_euclid(n) as usize].0
    }
}

impl Choice for Scaling {
    const ALL: &'static [(Self, &'static str, &'static str)] = &[
        (Scaling::Integer, "integer", "Whole multiples"),
        (Scaling::Fit, "fit", "Fit the window"),
        (Scaling::Stretch, "stretch", "Stretch"),
    ];
}

impl Choice for Aspect {
    const ALL: &'static [(Self, &'static str, &'static str)] = &[
        (Aspect::Square, "square", "16:10, square pixels"),
        (Aspect::Monitor, "4:3", "4:3, as on a 1993 monitor"),
    ];
}

impl Choice for Pointer {
    const ALL: &'static [(Self, &'static str, &'static str)] = &[
        (Pointer::System, "system", "Smooth"),
        (Pointer::Picture, "picture", "As in 1993"),
    ];
}

impl Choice for Hidden {
    const ALL: &'static [(Self, &'static str, &'static str)] = &[
        (Hidden::Shown, "shown", "See-through buildings"),
        (Hidden::Covered, "covered", "As in 1993"),
    ];
}

impl Choice for Campaign {
    const ALL: &'static [(Self, &'static str, &'static str)] = &[
        (Campaign::Syndicate, "syndicate", "Syndicate"),
        (Campaign::Revolt, "american-revolt", "American Revolt"),
    ];
}

impl Choice for Language {
    const ALL: &'static [(Self, &'static str, &'static str)] = &[
        (Language::English, "english", "English"),
        (Language::French, "french", "Français"),
        (Language::Italian, "italian", "Italiano"),
        (Language::German, "german", "Deutsch"),
        (Language::Spanish, "spanish", "Español"),
    ];
}

impl Choice for Filter {
    const ALL: &'static [(Self, &'static str, &'static str)] = &[
        (Filter::Nearest, "nearest", "Nearest"),
        (Filter::Sharp, "sharp", "Sharp"),
        (Filter::Smooth, "smooth", "Smooth"),
        (Filter::Scale2x, "scale2x", "Scale2x"),
        (Filter::Scale3x, "scale3x", "Scale3x"),
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Loudness, 0 to 100: of everything, and of each kind within it.
    pub master: u8,
    pub music: u8,
    /// Weapons, blasts, voices: every sample that is not the interface's.
    pub effects: u8,
    /// The click of a button and the scanner's ring.
    pub interface: u8,
    pub scaling: Scaling,
    pub aspect: Aspect,
    pub filter: Filter,
    pub pointer: Pointer,
    pub hidden: Hidden,
    pub fullscreen: bool,
    pub campaign: Campaign,
    pub language: Language,
    /// Whether the film before the title is played (a key ends it, too).
    pub intro: bool,
    /// Whether things in a mission move between its passes, too (`syn_engine::between`).
    pub smooth: bool,
    /// Whether fires, blasts and shots light the streets (`syn_engine::glow`).
    pub glow: bool,
    /// Whether it is shown what a Persuadertron in hand reaches (`syn_engine::reach`).
    pub reach: bool,
    /// Whether the game's words are in the port's clearer letters (`syn_engine::letters`).
    pub clear_font: bool,
    /// Whether F10 leaves a mission, or the program, there and then, as in the original.
    pub quick_exit: bool,
    /// Whether Discord, if it is there, is told what is played (`discord`).
    pub discord: bool,
    /// How fast a controller's stick moves the pointer, 0 to 100, and whether it is helped to
    /// stay on people and things.
    pub pad_speed: u8,
    pub pad_help: bool,
}

impl Default for Settings {
    /// Everything at full, the window filled, the pointer free.
    fn default() -> Self {
        Settings {
            master: 100,
            music: 100,
            effects: 100,
            interface: 100,
            scaling: Scaling::Stretch,
            aspect: Aspect::Square,
            filter: Filter::Sharp,
            pointer: Pointer::System,
            hidden: Hidden::Shown,
            fullscreen: false,
            campaign: Campaign::Syndicate,
            language: Language::English,
            intro: true,
            smooth: true,
            glow: true,
            reach: true,
            clear_font: true,
            quick_exit: false,
            discord: true,
            pad_speed: 50,
            pad_help: true,
        }
    }
}

/// The settings file's form.
const VERSION: u32 = 2;

/// What a loudness of 0 to 100 multiplies a sound by: its square, so that
/// the lower half of a slider is not all but silent.
pub fn gain(level: u8) -> f32 {
    let l = level.min(100) as f32 / 100.0;
    l * l
}

impl Settings {
    /// The file's text: a `name = value` each line.
    pub fn text(&self) -> String {
        format!(
            "# Open Syndicate: the options overlay's settings.\n\
             version = {VERSION}\nmaster = {}\nmusic = {}\neffects = {}\ninterface = {}\n\
             scaling = {}\naspect = {}\nfilter = {}\npointer = {}\nhidden = {}\nfullscreen = {}\ncampaign = {}\nlanguage = {}\nintro = {}\nsmooth = {}\nglow = {}\nreach = {}\nclear-font = {}\nquick-exit = {}\ndiscord = {}\npad-speed = {}\npad-help = {}\n",
            self.master,
            self.music,
            self.effects,
            self.interface,
            self.scaling.key(),
            self.aspect.key(),
            self.filter.key(),
            self.pointer.key(),
            self.hidden.key(),
            self.fullscreen,
            self.campaign.key(),
            self.language.key(),
            self.intro,
            self.smooth,
            self.glow,
            self.reach,
            self.clear_font,
            self.quick_exit,
            self.discord,
            self.pad_speed,
            self.pad_help
        )
    }

    /// From a file's text. A line that says nothing known, or gives a value
    /// that is none, leaves its setting as it is by default; each such line
    /// is handed back.
    pub fn from_text(text: &str) -> (Settings, Vec<String>) {
        let mut s = Settings::default();
        let mut bad = Vec::new();
        let mut version = 1;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let known = line.split_once('=').and_then(|(name, value)| {
                let value = value.trim();
                let level = || value.parse::<u8>().ok().filter(|&v| v <= 100);
                match name.trim() {
                    "version" => version = value.parse().ok()?,
                    "master" => s.master = level()?,
                    "music" => s.music = level()?,
                    "effects" => s.effects = level()?,
                    "interface" => s.interface = level()?,
                    "scaling" => s.scaling = Scaling::from_key(value)?,
                    "aspect" => s.aspect = Aspect::from_key(value)?,
                    "filter" => s.filter = Filter::from_key(value)?,
                    "hidden" => s.hidden = Hidden::from_key(value)?,
                    "pointer" => s.pointer = Pointer::from_key(value)?,
                    "fullscreen" => s.fullscreen = value.parse().ok()?,
                    "campaign" => s.campaign = Campaign::from_key(value)?,
                    "language" => s.language = Language::from_key(value)?,
                    "intro" => s.intro = value.parse().ok()?,
                    "smooth" => s.smooth = value.parse().ok()?,
                    "glow" => s.glow = value.parse().ok()?,
                    "reach" => s.reach = value.parse().ok()?,
                    "clear-font" => s.clear_font = value.parse().ok()?,
                    "quick-exit" => s.quick_exit = value.parse().ok()?,
                    "discord" => s.discord = value.parse().ok()?,
                    "pad-speed" => s.pad_speed = level()?,
                    "pad-help" => s.pad_help = value.parse().ok()?,
                    _ => return None,
                }
                Some(())
            });
            if known.is_none() {
                bad.push(line.to_string());
            }
        }
        // The first files had every setting written out, chosen or not: what
        // was the default then and is not now was not chosen.
        if version == 1 {
            let d = Settings::default();
            if s.scaling == Scaling::Integer {
                s.scaling = d.scaling;
            }
            if s.filter == Filter::Nearest {
                s.filter = d.filter;
            }
        }
        (s, bad)
    }

    /// Where the file is: OPEN_SYNDICATE_SETTINGS if set, else
    /// open-syndicate/settings.conf under XDG_CONFIG_HOME or ~/.config
    /// (%APPDATA% on Windows).
    pub fn path() -> Option<PathBuf> {
        if let Some(p) = var("OPEN_SYNDICATE_SETTINGS") {
            return Some(p.into());
        }
        Some(ours("XDG_CONFIG_HOME", ".config")?.join("settings.conf"))
    }

    /// The settings of the file, or the defaults where there is none; what
    /// was wrong with it is said on the standard error.
    pub fn load() -> Settings {
        let Some(path) = Settings::path() else {
            return Settings::default();
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let (s, bad) = Settings::from_text(&text);
                for line in bad {
                    eprintln!("{}: not understood: {line}", path.display());
                }
                s
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::default(),
            Err(e) => {
                eprintln!("{}: {e}", path.display());
                Settings::default()
            }
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Settings::path() else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.text())
    }
}

/// What was typed last to play with others: the player's name, and the address joined.
/// In a file of its own beside the settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Typed {
    pub name: String,
    pub address: String,
}

impl Typed {
    fn path() -> Option<PathBuf> {
        Some(Settings::path()?.with_file_name("multiplayer.conf"))
    }

    /// (With no file yet the name is the one this machine's user goes by.)
    pub fn load() -> Typed {
        let text = Typed::path().and_then(|p| std::fs::read_to_string(p).ok());
        let of = |what: &str| {
            let mut lines = text.as_deref().unwrap_or("").lines();
            lines.find_map(|l| {
                let (name, value) = l.split_once('=')?;
                (name.trim() == what).then(|| value.trim().to_string())
            })
        };
        let user = || {
            let name = var("USER").or_else(|| var("USERNAME"))?;
            let mut letters = name.to_str()?.chars();
            let first = letters.next()?.to_uppercase();
            Some(first.chain(letters).take(16).collect())
        };
        Typed {
            name: of("name").or_else(user).unwrap_or_default(),
            address: of("address").unwrap_or_default(),
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Typed::path() else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = format!("name = {}\naddress = {}\n", self.name, self.address);
        std::fs::write(path, text)
    }
}

/// Where saved games are kept: OPEN_SYNDICATE_SAVES if set, else
/// open-syndicate/saves under XDG_DATA_HOME or ~/.local/share (%APPDATA% on
/// Windows).
pub fn saves_dir() -> Option<PathBuf> {
    match var("OPEN_SYNDICATE_SAVES") {
        Some(dir) => Some(dir.into()),
        None => Some(ours("XDG_DATA_HOME", ".local/share")?.join("saves")),
    }
}

/// What the environment has under a name, if it is anything.
fn var(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name).filter(|v| !v.is_empty())
}

/// This program's directory where the user's files of a kind are; on Windows
/// all of them are in the one place it has for that.
fn ours(kind: &str, at_home: &str) -> Option<PathBuf> {
    let dir = match var(kind) {
        Some(dir) => PathBuf::from(dir),
        None if cfg!(windows) => PathBuf::from(var("APPDATA")?),
        None => PathBuf::from(var("HOME")?).join(at_home),
    };
    Some(dir.join("open-syndicate"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_says_what_was_set() {
        let s = Settings {
            master: 80,
            music: 0,
            effects: 55,
            interface: 100,
            scaling: Scaling::Fit,
            aspect: Aspect::Monitor,
            filter: Filter::Scale3x,
            pointer: Pointer::Picture,
            hidden: Hidden::Covered,
            fullscreen: true,
            campaign: Campaign::Revolt,
            language: Language::Italian,
            intro: false,
            smooth: false,
            glow: false,
            reach: false,
            clear_font: false,
            quick_exit: true,
            discord: false,
            pad_speed: 85,
            pad_help: false,
        };
        assert_eq!(Settings::from_text(&s.text()), (s, vec![]));
        let d = Settings::default();
        assert_eq!(Settings::from_text(&d.text()), (d, vec![]));
    }

    #[test]
    fn what_is_not_understood_is_left_at_its_default_and_said() {
        let text = "music = 30\nmaster = 101\nfilter = xbr\n\n# a note\nvolume = 3\nnonsense\n aspect=4:3 \n";
        let (s, bad) = Settings::from_text(text);
        let expect = Settings {
            music: 30,
            aspect: Aspect::Monitor,
            ..Settings::default()
        };
        assert_eq!(s, expect);
        assert_eq!(
            bad,
            ["master = 101", "filter = xbr", "volume = 3", "nonsense"]
        );
    }

    #[test]
    fn an_old_files_defaults_are_todays() {
        let old = "scaling = integer\nfilter = nearest\nmusic = 40\n";
        let expect = Settings {
            music: 40,
            ..Settings::default()
        };
        assert_eq!(Settings::from_text(old), (expect, vec![]));
        // What was chosen then stays, and so does the same said now.
        assert_eq!(Settings::from_text("scaling = fit").0.scaling, Scaling::Fit);
        let now = Settings::from_text(&format!("version = 2\n{old}")).0;
        assert_eq!(
            (now.scaling, now.filter),
            (Scaling::Integer, Filter::Nearest)
        );
    }

    #[test]
    fn choices_go_round() {
        assert_eq!(Filter::Nearest.step(1), Filter::Sharp);
        assert_eq!(Filter::Nearest.step(-1), Filter::Scale3x);
        assert_eq!(Scaling::Stretch.step(1), Scaling::Integer);
        assert_eq!(Aspect::Square.step(2), Aspect::Square);
        assert_eq!(Filter::Scale2x.label(), "Scale2x");
    }

    #[test]
    fn loudness_is_squared() {
        assert_eq!(gain(0), 0.0);
        assert_eq!(gain(50), 0.25);
        assert_eq!(gain(100), 1.0);
        assert_eq!(gain(200), 1.0);
    }
}
