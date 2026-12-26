//! The files every mission is run and drawn from. The original loads most
//! of them again for each mission (the list at 0x53F08); they do not
//! change, so here they are read once.

use std::path::{Path, PathBuf};
use syn_engine::{letters, panel, Edition};
use syn_formats::{
    anim::AnimSet,
    font::PanelFont,
    image::Palette,
    load,
    sound::SampleBank,
    sprite::{Encoding, SpriteBank},
    tiles::TileSet,
    Error,
};

pub struct Files {
    pub dir: PathBuf,
    /// Which game's they are.
    pub edition: Edition,
    pub tiles: TileSet,
    pub anims: AnimSet,
    pub sprites: SpriteBank,
    /// The mouse pointers (HPOINTER).
    pub pointers: SpriteBank,
    /// The letters of the panel's line of words (HREQ.DAT).
    pub font: PanelFont,
    /// The same drawn anew (`syn_engine::letters`): the port's own.
    pub clear_font: PanelFont,
    /// COL01.DAT: each tile's surface.
    pub kinds: Vec<u8>,
    /// A mission's samples (SOUND-0 or SOUND-D), or why there are none.
    pub samples: Result<SampleBank, String>,
}

impl Files {
    /// The files of *Syndicate* in a DATA directory.
    pub fn load(dir: &Path) -> Result<Files, Error> {
        Files::load_of(dir, Edition::Syndicate)
    }

    /// Those of either game.
    pub fn load_of(dir: &Path, edition: Edition) -> Result<Files, Error> {
        let bank = |name: &str| SpriteBank::load(dir, name, Encoding::Planar8);
        let sprites = bank(edition.pictures())?;
        let samples = SampleBank::load(dir, edition.samples()).map_err(|e| e.to_string());
        let font = PanelFont::new(load(dir, "HREQ.DAT")?)?;
        Ok(Files {
            dir: dir.to_path_buf(),
            edition,
            tiles: TileSet::parse(&load(dir, "HBLK01.DAT")?)?,
            anims: AnimSet::parse(
                &load(dir, "HSTA-0.ANI")?,
                &load(dir, "HFRA-0.ANI")?,
                &load(dir, "HELE-0.ANI")?,
                sprites.len(),
            )?,
            sprites,
            pointers: bank("HPOINTER")?,
            clear_font: letters::panel(&font),
            font,
            kinds: load(dir, "COL01.DAT")?,
            samples,
        })
    }

    /// What the panel is drawn with; `clear`: with the port's own letters.
    pub fn art(&self, clear: bool) -> panel::Art<'_> {
        panel::Art {
            anims: &self.anims,
            bank: &self.sprites,
            font: if clear { &self.clear_font } else { &self.font },
        }
    }

    /// The colours of a mission (0x251AD): data/hpal%02d.dat by the table
    /// at 0x54170, which for the numbers below 50 is the remainder by 5,
    /// plus 1. For 50 the table's next byte is a 0, and there is no
    /// HPAL00.DAT: nothing is read and the colours stay the last mission's
    /// (`None`) — in a program just started HPAL01.DAT's, which it starts
    /// with (0x54DC0).
    pub fn colours(&self, mission: u16) -> Result<Option<Palette>, Error> {
        let number = Files::colours_of(mission);
        number.map(|n| self.palette(n)).transpose()
    }

    pub fn colours_of(mission: u16) -> Option<u16> {
        (mission < 50).then_some(mission % 5 + 1)
    }

    /// A network game's: always the first (AR 0x25A7F).
    pub const NETWORK_COLOURS: u16 = 1;

    /// A number made of every file that what happens in a mission is read from, unpacked:
    /// the missions, the maps, the tiles' surfaces, the animations. Two who
    /// have the same can play together.
    pub fn digest(&self) -> u64 {
        let mut h = 0xCBF2_9CE4_8422_2325u64;
        let missions = (1..=50).chain(90..=99).map(|n| format!("GAME{n:02}.DAT"));
        let maps = (0..100).map(|n| format!("MAP{n:02}.DAT"));
        let others = ["COL01.DAT", "HSTA-0.ANI", "HFRA-0.ANI", "HELE-0.ANI"];
        for name in missions.chain(maps).chain(others.map(String::from)) {
            // (One that is not there counts as an empty one.)
            let data = load(&self.dir, &name).unwrap_or_default();
            let words = data.chunks(8).map(|c| {
                let mut w = [0; 8];
                w[..c.len()].copy_from_slice(c);
                u64::from_le_bytes(w)
            });
            for w in words.chain([data.len() as u64]) {
                h = (h ^ w).wrapping_mul(0x0000_0100_0000_01B3);
                h ^= h >> 29;
            }
        }
        h
    }

    pub fn palette(&self, n: u16) -> Result<Palette, Error> {
        Palette::from_vga6(&load(&self.dir, &format!("HPAL{n:02}.DAT"))?)
    }
}
