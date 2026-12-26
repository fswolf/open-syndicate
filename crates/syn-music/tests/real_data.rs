//! The music driver against the game's own files (SYNDICATE_DATA).

use syn_formats::xmidi::{self, Timbres};
use syn_music::Music;

fn files() -> Option<(Vec<u8>, Timbres)> {
    let dir = syn_formats::data_dir_for_tests()?;
    let xmi = syn_formats::load(&dir, "SYNGAME.XMI").unwrap();
    let timbres = Timbres::new(syn_formats::load(&dir, "SAMPLE.AD").unwrap());
    Some((xmi, timbres))
}

/// A mission's music started and tune `n` called for.
fn started(n: i8) -> Option<(Music, Vec<(u8, u8)>)> {
    let (xmi, timbres) = files()?;
    let mut chip = Vec::new();
    let mut music = Music::new(&xmi, &timbres, &mut chip).unwrap();
    assert_eq!(chip.len(), 0xF5);
    chip.clear();
    music.play(n, &mut chip);
    Some((music, chip))
}

#[test]
fn tune_0_starts_as_in_the_original() {
    let Some((mut music, mut chip)) = started(0) else {
        return;
    };
    // What DOSBox's capture of the card has from the mission's first note
    // on (re/dromatch.py compares all of it): the first voice's registers,
    // then the note. The reset leaves 0xE3 at 0, so the capture, which
    // keeps only writes that change a register, does not have that one.
    music.serve(&mut chip);
    let first = [
        (0x20, 0x32),
        (0x23, 0x21),
        (0x40, 0x1A),
        (0x43, 0x09),
        (0x60, 0x84),
        (0x63, 0x84),
        (0x80, 0x29),
        (0x83, 0x44),
        (0xE3, 0x00),
        (0xE0, 0x02),
        (0xC0, 0x06),
        (0xA0, 0x8B),
        (0xB0, 0x26),
    ];
    assert_eq!(chip[..13], first);
    // The capture's next notes start 2049, 4766, 6899 and 9574
    // thousandths of a second after the first: 246, 572, 828 and 1149
    // services of 120 a second.
    let mut starts = vec![0];
    for step in 1..=1200 {
        chip.clear();
        music.serve(&mut chip);
        let key_down = |w: &(u8, u8)| (0xB0..=0xB8).contains(&w.0) && w.1 & 0x20 != 0;
        if chip.iter().any(key_down) {
            starts.push(step);
        }
    }
    assert_eq!(starts[..5], [0, 246, 572, 828, 1149]);
    assert_eq!(music.stopped, None);
}

#[test]
fn every_tune_plays_within_what_is_ported() {
    // Twenty minutes of each: nothing the port lacks is met, and the tunes
    // of a mission's end are over when their events are — tune 3 has 864
    // steps of waits in it, tune 4 has 696, and the first events come with
    // the first service.
    for (tune, ends) in [
        (0, None),
        (1, None),
        (2, None),
        (3, Some(865)),
        (4, Some(697)),
    ] {
        let Some((mut music, mut chip)) = started(tune) else {
            return;
        };
        let mut ended = None;
        for step in 1..=144_000 {
            music.serve(&mut chip);
            if ended.is_none() && !music.playing() {
                ended = Some(step);
            }
        }
        assert_eq!(music.stopped, None, "tune {tune}");
        assert_eq!(ended, ends, "tune {tune}");
        assert!(chip
            .iter()
            .any(|w| w.0 >= 0xB0 && w.0 <= 0xB8 && w.1 & 0x20 != 0));
    }
}

#[test]
fn the_sequences_ask_only_for_timbres_the_file_has() {
    let Some((xmi, timbres)) = files() else {
        return;
    };
    let all = xmidi::sequences(&xmi).unwrap();
    let mut asked = 0;
    for s in &all {
        for &(patch, bank) in &s.timbres {
            let t = timbres.find(bank, patch).unwrap().expect("in the file");
            assert_eq!((t.len(), &t[..2]), (14, &[14u8, 0][..]));
            asked += 1;
        }
    }
    assert_eq!((all.len(), asked), (5, 38));
}
