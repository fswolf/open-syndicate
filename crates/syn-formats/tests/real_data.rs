//! Validation against the original DOS data. Skips (with a message) when
//! SYNDICATE_DATA is unset, so CI without game files still passes.

use std::path::{Path, PathBuf};
use syn_formats::*;

fn data_dir() -> Option<PathBuf> {
    syn_formats::data_dir_for_tests()
}

fn names(dir: &PathBuf, prefix: &str, suffix: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_ascii_uppercase())
        .filter(|n| n.starts_with(prefix) && n.ends_with(suffix))
        .collect();
    v.sort();
    v
}

#[test]
fn every_rnc_file_unpacks_with_matching_crcs() {
    let Some(dir) = data_dir() else { return };
    let mut n = 0;
    for e in std::fs::read_dir(&dir).unwrap().flatten() {
        let d = std::fs::read(e.path()).unwrap();
        if rnc::is_rnc(&d) {
            rnc::unpack(&d).unwrap_or_else(|err| panic!("{:?}: {err}", e.file_name()));
            n += 1;
        }
    }
    // GOG's copy has a SOUND-0 of another day, its two files not packed.
    let packed = rnc::is_rnc(&std::fs::read(dir.join("SOUND-0.DAT")).unwrap());
    let ships = if packed { 145 } else { 143 };
    assert_eq!(n, ships, "the packed files of the base game");
}

#[test]
fn palettes_are_6bit_vga() {
    let Some(dir) = data_dir() else { return };
    for n in [
        "HPALETTE.DAT",
        "HPAL01.DAT",
        "HPAL02.DAT",
        "HPAL03.DAT",
        "HPAL04.DAT",
        "HPAL05.DAT",
        "MSELECT.PAL",
    ] {
        image::Palette::from_vga6(&load(&dir, n).unwrap()).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
}

#[test]
fn planar_sprite_banks_are_exactly_packed() {
    let Some(dir) = data_dir() else { return };
    for base in ["HSPR-0", "HPOINTER"] {
        let tab = load(&dir, &format!("{base}.TAB")).unwrap();
        let dat = load(&dir, &format!("{base}.DAT")).unwrap();
        let bank = sprite::SpriteBank::new(&tab, dat, sprite::Encoding::Planar8).unwrap();
        let mut end = 0usize;
        for i in 0..bank.len() {
            let e = bank.entries[i];
            bank.get(i)
                .unwrap_or_else(|err| panic!("{base}[{i}]: {err}"));
            end = end.max(e.offset as usize + e.width as usize * e.height as usize * 5 / 8);
        }
        assert_eq!(end, bank.data.len(), "{base}: last sprite ends at DAT end");
    }
}

#[test]
fn rle_sprite_banks_are_exactly_packed() {
    let Some(dir) = data_dir() else { return };
    for base in ["MSPR-0", "MFNT-0"] {
        let tab = load(&dir, &format!("{base}.TAB")).unwrap();
        let dat = load(&dir, &format!("{base}.DAT")).unwrap();
        let bank = sprite::SpriteBank::new(&tab, dat, sprite::Encoding::Rle).unwrap();
        for i in 1..bank.len() {
            let e = bank.entries[i];
            if e.width == 0 {
                continue;
            }
            let (_, used) = image::decode_rle(
                &bank.data[e.offset as usize..],
                e.width as usize,
                e.height as usize,
            )
            .unwrap_or_else(|err| panic!("{base}[{i}]: {err}"));
            // Each sprite's encoded length must reach exactly the next sprite. Empty
            // entries (TAB offset 0) still occupy a 2-byte placeholder in the DAT stream,
            // exactly like entry 0 (real data starts at offset 2).
            let mut gap = 0;
            for n in &bank.entries[i + 1..] {
                if n.width == 0 {
                    gap += 2;
                    continue;
                }
                assert_eq!(
                    e.offset as usize + used + gap,
                    n.offset as usize,
                    "{base}[{i}] length"
                );
                break;
            }
        }
    }
}

#[test]
fn tileset_parses() {
    let Some(dir) = data_dir() else { return };
    let ts = tiles::TileSet::parse(&load(&dir, "HBLK01.DAT").unwrap()).unwrap();
    assert_eq!(ts.tiles.len(), 256);
}

#[test]
fn all_maps_parse() {
    let Some(dir) = data_dir() else { return };
    let ns = names(&dir, "MAP", ".DAT");
    assert_eq!(ns.len(), 59);
    for n in ns {
        let m = map::Map::parse(&load(&dir, &n).unwrap()).unwrap_or_else(|e| panic!("{n}: {e}"));
        assert_eq!((m.size_x, m.size_y, m.size_z), (128, 96, 12), "{n}");
    }
}

#[test]
fn all_anims_play_to_the_end() {
    let Some(dir) = data_dir() else { return };
    let mut count = 0;
    for e in std::fs::read_dir(&dir).unwrap().flatten() {
        let d = rnc::maybe_unpack(&std::fs::read(e.path()).unwrap()).unwrap();
        if !fli::is_anim(&d) {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        let a = fli::Anim::parse(&d).unwrap_or_else(|err| panic!("{name}: {err}"));
        let mut pl = fli::Player::new(a.width, a.height);
        for (i, f) in a.frames.iter().enumerate() {
            pl.apply(f)
                .unwrap_or_else(|err| panic!("{name} frame {i}: {err}"));
        }
        count += 1;
    }
    assert_eq!(count, 25, "24 menu animations + INTRO.DAT");
}

fn missions(dir: &PathBuf) -> Vec<(String, game::Mission)> {
    names(dir, "GAME", ".DAT")
        .into_iter()
        .map(|n| {
            let m = game::Mission::parse(&load(dir, &n).unwrap())
                .unwrap_or_else(|e| panic!("{n}: {e}"));
            (n, m)
        })
        .collect()
}

#[test]
fn game_grid_lists_every_live_thing() {
    let Some(dir) = data_dir() else { return };
    let ms = missions(&dir);
    assert_eq!(ms.len(), 60);
    let (mut live, mut stale) = (0, 0);
    for (n, m) in &ms {
        let mut seen = std::collections::HashSet::new();
        for y in 0..game::MAP_ROWS {
            for x in 0..game::GRID_DIM {
                let mut prev = 0u16;
                for r in m.cell(x, y).unwrap_or_else(|e| panic!("{n}: {e}")) {
                    let t = m.get(r);
                    let (tx, ty, _) = t.pos.tile();
                    assert_eq!(
                        (tx as usize, ty as usize),
                        (x, y),
                        "{n} {r:?} listed on the wrong tile"
                    );
                    assert!(t.is_live(), "{n} {r:?} listed but not live");
                    assert_eq!(t.prev, prev, "{n} {r:?} back link");
                    assert!(seen.insert(r), "{n} {r:?} listed twice");
                    prev = game::Mission::pointer_of(r);
                }
            }
        }
        let all: std::collections::HashSet<_> = m.live().into_iter().collect();
        assert_eq!(seen, all, "{n}: grid lists and live records differ");
        live += all.len();
        for y in game::MAP_ROWS..game::GRID_DIM {
            stale += (0..game::GRID_DIM)
                .filter(|&x| m.grid[y * game::GRID_DIM + x] != 0)
                .count();
        }
    }
    assert_eq!((live, stale), (16_653, 84));
}

#[test]
fn game_held_things() {
    let Some(dir) = data_dir() else { return };
    let (mut riders, mut carried, mut owned) = (0, 0, 0);
    for (n, m) in missions(&dir) {
        for p in m
            .people
            .iter()
            .filter(|p| p.is_live() && p.location() == game::LOC_HELD)
        {
            let car = game::resolve(u16::from_le_bytes([p.raw[0x24], p.raw[0x25]]))
                .unwrap_or_else(|| panic!("{n} rider {}", p.index));
            assert_eq!(car.table, game::Table::Cars, "{n} rider {}", p.index);
            let c = m.get(car).pos;
            assert_eq!(
                (c.x, c.y),
                (p.pos.x, p.pos.y),
                "{n} rider {} not at its car",
                p.index
            );
            riders += 1;
        }
        for w in m
            .weapons
            .iter()
            .filter(|w| w.is_live() && w.location() == game::LOC_HELD)
        {
            carried += 1;
            if let Some(o) = game::resolve(u16::from_le_bytes([w.raw[0x1E], w.raw[0x1F]])) {
                let op = m.get(o).pos;
                owned +=
                    (o.table == game::Table::People && (op.x, op.y) == (w.pos.x, w.pos.y)) as usize;
            }
        }
    }
    println!("riders {riders}, carried weapons {carried}, of which +28 is a person at the same position: {owned}");
    assert_eq!(riders, 112);
    assert_eq!(carried, 2110);
}

#[test]
fn game_people_fields() {
    let Some(dir) = data_dir() else { return };
    for (n, m) in missions(&dir) {
        for p in m.people.iter().filter(|p| p.is_live()) {
            assert!(
                [1u8, 2, 4, 8, 16].contains(&p.raw[0x1C]),
                "{n} person {} kind {}",
                p.index,
                p.raw[0x1C]
            );
            let w = u16::from_le_bytes([p.raw[0x3A], p.raw[0x3B]]);
            if w != 0 {
                let r = game::resolve(w)
                    .unwrap_or_else(|| panic!("{n} person {} weapon ptr {w}", p.index));
                assert_eq!(r.table, game::Table::Weapons, "{n} person {}", p.index);
            }
        }
        for i in 0..8 {
            assert_eq!(
                m.people[i].ped_kind(),
                Some(game::PedKind::Agent),
                "{n} slot {i}"
            );
        }
    }
}

#[test]
fn game_scenarios_and_objectives() {
    let Some(dir) = data_dir() else { return };
    let maps: Vec<u16> = names(&dir, "MAP", ".DAT")
        .iter()
        .map(|s| s[3..5].parse().unwrap())
        .collect();
    let mut kinds = std::collections::BTreeMap::new();
    let mut steps = std::collections::BTreeMap::new();
    for (n, m) in missions(&dir) {
        assert!(
            maps.contains(&m.map_info.map),
            "{n} uses missing MAP{:02}",
            m.map_info.map
        );
        // Only chains the game can reach are checked: unreferenced slots in
        // GAME04/05/06/11/93 hold stray 12-byte structs.
        for p in m.people.iter().filter(|p| p.is_live()) {
            for start in [p.scenario_next(), p.scenario_loop()].into_iter().flatten() {
                let chain = m
                    .scenario_chain(start)
                    .unwrap_or_else(|e| panic!("{n} person {}: {e}", p.index));
                *steps.entry("steps").or_insert(0) += chain.len();
                *steps.entry("chains").or_insert(0) += 1;
                for i in chain {
                    assert_ne!(
                        m.scenarios[i].b[3], 0,
                        "{n} person {} reachable step {i} has type 0",
                        p.index
                    );
                }
            }
        }
        for o in &m.objectives {
            let want = match o.kind {
                1..=3 => Some(game::Table::People),
                5 => Some(game::Table::Weapons),
                14 | 15 => Some(game::Table::Cars),
                _ => None,
            };
            assert_eq!(
                o.target.map(|r| r.table),
                want,
                "{n} objective kind {}",
                o.kind
            );
            *kinds.entry(o.kind).or_insert(0) += 1;
        }
    }
    let got: Vec<(u16, i32)> = kinds.into_iter().collect();
    assert_eq!((steps["chains"], steps["steps"]), (980, 2571));
    assert_eq!(
        got,
        vec![
            (1, 25),
            (2, 22),
            (3, 5),
            (5, 4),
            (10, 1),
            (11, 12),
            (14, 8),
            (15, 3),
            (16, 30)
        ]
    );
}

fn anim_set(dir: &Path) -> (anim::AnimSet, sprite::SpriteBank) {
    let bank = sprite::SpriteBank::new(
        &load(dir, "HSPR-0.TAB").unwrap(),
        load(dir, "HSPR-0.DAT").unwrap(),
        sprite::Encoding::Planar8,
    )
    .unwrap();
    let set = anim::AnimSet::parse(
        &load(dir, "HSTA-0.ANI").unwrap(),
        &load(dir, "HFRA-0.ANI").unwrap(),
        &load(dir, "HELE-0.ANI").unwrap(),
        bank.len(),
    )
    .unwrap();
    (set, bank)
}

#[test]
fn anim_tables_link_and_loop() {
    let Some(dir) = data_dir() else { return };
    let (set, bank) = anim_set(&dir);
    assert_eq!(
        (set.anims.len(), set.frames.len(), set.elements.len()),
        (1970, 8948, 10486)
    );
    let mut used = 0;
    let mut frames = std::collections::BTreeSet::new();
    for a in 0..set.anims.len() as u16 {
        let fs = set.frames_of(a).unwrap_or_else(|e| panic!("anim {a}: {e}"));
        if !fs.is_empty() {
            used += 1;
            frames.extend(fs);
        }
    }
    assert_eq!(used, 873);
    for f in &frames {
        set.compose(*f, &bank)
            .unwrap_or_else(|e| panic!("frame {f}: {e}"));
    }
}

#[test]
fn people_current_frame_is_on_current_anim() {
    let Some(dir) = data_dir() else { return };
    let (set, _) = anim_set(&dir);
    let mut n = 0;
    for (name, m) in missions(&dir) {
        for p in m.people.iter().filter(|p| p.is_live()) {
            let fs = set
                .frames_of(p.current_anim())
                .unwrap_or_else(|e| panic!("{name} person {}: {e}", p.index));
            assert!(fs.contains(&p.current_frame()), "{name} person {}", p.index);
            n += 1;
        }
    }
    assert_eq!(n, 8311);
}

/// The three banks of sampled sounds: every sample is a Creative Voice File
/// of one plain 8-bit sound block; the menus' bank has two with a repeat.
#[test]
fn sound_banks_parse() {
    let Some(dir) = data_dir() else { return };
    // Records, samples with any sound in them, bytes of sound, repeats.
    // GOG's copy has more in SOUND-0 than the CD's.
    let gog = !rnc::is_rnc(&std::fs::read(dir.join("SOUND-0.DAT")).unwrap());
    let (sounding, bytes) = if gog {
        (28, 214_969)
    } else {
        (20, 203_851usize)
    };
    let want = [
        ("SOUND-0", 29, sounding, bytes, 0),
        ("SOUND-1", 14, 13, 443_245, 2),
        ("GSOUND-0", 29, 28, 236_667, 0),
    ];
    for (name, records, sounding, bytes, repeats) in want {
        let bank = syn_formats::sound::SampleBank::new(
            &load(&dir, &format!("{name}.TAB")).unwrap(),
            load(&dir, &format!("{name}.DAT")).unwrap(),
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(bank.len(), records, "{name}");
        let samples: Vec<_> = (1..bank.len())
            .map(|n| {
                bank.sample(n)
                    .unwrap()
                    .unwrap_or_else(|e| panic!("{name} {n}: {e}"))
            })
            .collect();
        let got = (
            samples.iter().filter(|s| !s.data.is_empty()).count(),
            samples.iter().map(|s| s.data.len()).sum::<usize>(),
            samples.iter().filter(|s| s.repeat.is_some()).count(),
        );
        assert_eq!(got, (sounding, bytes, repeats), "{name}");
        // A sample with no sound in it has rank 0, which is never played.
        // (GSOUND-0 has rank 0 on eight short samples too.)
        for (n, s) in samples.iter().enumerate() {
            if s.data.is_empty() {
                assert_eq!(bank.entries[n + 1].rank, 0, "{name} {}", n + 1);
            }
        }
    }
}

#[test]
fn music_files_parse() {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return;
    };
    use syn_formats::xmidi::{sequences, Timbres};
    let all = sequences(&syn_formats::load(&dir, "SYNGAME.XMI").unwrap()).unwrap();
    // Counted by a reading of the file's chunks apart from this one.
    let sizes: Vec<_> = all
        .iter()
        .map(|s| (s.timbres.len(), s.events.len()))
        .collect();
    assert_eq!(
        sizes,
        [(7, 1724), (6, 1252), (14, 10386), (4, 222), (7, 722)]
    );
    assert_eq!(all[0].timbres[..3], [(41, 0), (115, 0), (32, 0)]);
    // One of them is a drum: note 38 of the rhythm bank.
    assert!(all[2].timbres.contains(&(38, 127)));
    // The two timbre files are one: a list of 162 entries, two bytes of
    // 0xFF, and 162 timbres of 14 bytes.
    let ad = syn_formats::load(&dir, "SAMPLE.AD").unwrap();
    assert_eq!(ad, syn_formats::load(&dir, "SAMPLE.OPL").unwrap());
    assert_eq!(ad.len(), 162 * 6 + 2 + 162 * 14);
    let timbres = Timbres::new(ad);
    assert_eq!(timbres.find(0, 41).unwrap().map(<[u8]>::len), Some(14));
    assert_eq!(timbres.find(126, 41).unwrap(), None);
}
