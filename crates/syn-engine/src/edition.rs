//! Which of the two games is on: *Syndicate*, or *American Revolt*, its data
//! disk — a MAIN.EXE of its own (553,529 bytes against 518,713), built from
//! the same source some months on. Most of its routines are the first one's
//! byte for byte; where one is not, the port asks here, and the comment
//! names the address in the data disk's program as `AR 0x…`.
//!
//! What it changes in a mission: the pistol (type 2) has become the air raid
//! (`airraid`), the access card (types 0xD to 0xF) the clone shield; some
//! slips of the first program are put right; the police and the other
//! syndicates' agents do a few things otherwise.

use crate::tables::Kinds;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Edition {
    #[default]
    Syndicate,
    Revolt,
}

/// The types that have another meaning in *American Revolt*.
pub const AIR_RAID: u8 = 0x02;
pub const CLONE_SHIELD: u8 = 0x0D;

impl Edition {
    /// `revolt`'s other way round.
    pub fn of(revolt: bool) -> Edition {
        match revolt {
            true => Edition::Revolt,
            false => Edition::Syndicate,
        }
    }

    /// Whose files a DATA directory has.
    pub fn in_dir(dir: &std::path::Path) -> Edition {
        match syn_formats::find::is_revolt(dir) {
            true => Edition::Revolt,
            false => Edition::Syndicate,
        }
    }

    /// The files a mission's pictures and its samples are in: the data disk's
    /// have a D in their names, what else it has bears the first game's.
    pub fn pictures(self) -> &'static str {
        match self {
            Edition::Syndicate => "HSPR-0",
            Edition::Revolt => "HSPR-0-D",
        }
    }

    pub fn samples(self) -> &'static str {
        match self {
            Edition::Syndicate => "SOUND-0",
            Edition::Revolt => "SOUND-D",
        }
    }

    pub fn revolt(self) -> bool {
        self == Edition::Revolt
    }

    /// The tables by weapon type.
    pub fn kinds(self) -> &'static Kinds {
        match self {
            Edition::Syndicate => &crate::tables::KINDS,
            Edition::Revolt => &crate::tables::REVOLT_KINDS,
        }
    }

    /// Does a weapon of this type shoot (0x3A0D0)? `None` beyond the table.
    pub(crate) fn shoots(self, kind: u8) -> Option<bool> {
        self.kinds().shoots.get(kind as usize).map(|&s| s != 0)
    }
}
