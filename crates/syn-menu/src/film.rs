//! The player of the screens' animations (MAIN.EXE 0x3C558) and the
//! script that runs beside one (0x3BA60).
//!
//! A file is a row of blocks, each with four bytes of length and two of
//! kind. 0xAF12 is the head (frames, width, height); 0xF1FA a frame, made
//! of parts: 7 a picture of what changed, 15 a whole picture, 4 colours.
//! Any other block ends the playing. Only the low word of a length is used.
//!
//! The player draws straight on the shown page, so an animation that
//! starts with changes only goes over whatever was there. It reads every
//! block into the kept page first, which is therefore spoilt from its
//! start for the length of the last block read; the screens copy the shown
//! page over it once an animation is through.
//!
//! The original plays an animation to its end inside one call; here a call
//! is a frame (`Film::frame`), and the wait between frames (`due`) is the
//! caller's.

use crate::page::{Page, HEIGHT, WIDTH};
use crate::Error;

/// A line of a script: at a frame (counted from 1), a command and its
/// number. The scripts of the original end in a line no frame comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub frame: u16,
    pub command: u8,
    pub value: u8,
}

/// The script the screens' own animations are played with (0x5B958): its
/// first line is for frame 0xFFFF, so it does nothing.
pub const NO_SCRIPT: &[Line] = &[Line {
    frame: 0xFFFF,
    command: 0,
    value: 0,
}];

/// What a script asks for on a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    /// 'S' or 's': a sample of the screens' bank (0x38830).
    Sample(u8),
    /// 'M' or 'm': a tune (0x3B8A0).
    Tune(i8),
}

impl Line {
    /// What the screens' player makes of a line (0x3BA60): the others that
    /// a script can have it passes over.
    pub fn cue(self, sound: bool) -> Option<Cue> {
        match self.command {
            b'S' | b's' if sound => Some(Cue::Sample(self.value)),
            b'M' | b'm' => Some(Cue::Tune(self.value as i8)),
            _ => None,
        }
    }
}

/// What a call of `Film::frame` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Played {
    /// A frame was drawn (and, if the pace is not 0, is to be shown), and
    /// whether the screen's colours were set from the page's.
    Frame { colours: bool },
    /// The animation is through.
    Through,
}

pub struct Film {
    data: Vec<u8>,
    at: usize,
    /// 0x5BDD6: frames still to come.
    left: u16,
    /// 0x5BDE4: frames played.
    frame: u16,
    /// 0x5BDD8, 0x5BDDA.
    width: usize,
    height: usize,
    /// 0x55398: the script's line.
    line: usize,
    /// 0x5BE2E: colours were read and not yet looked at; and the part.
    new_colours: bool,
    colours: Vec<u8>,
    /// The call's first two arguments.
    pub stops_on_input: bool,
    pub sets_colours: bool,
    through: bool,
}

impl Film {
    pub fn new(data: Vec<u8>, stops_on_input: bool, sets_colours: bool) -> Film {
        Film {
            data,
            at: 0,
            left: 0,
            frame: 0,
            width: 0,
            height: 0,
            line: 0,
            new_colours: false,
            colours: Vec::new(),
            stops_on_input,
            sets_colours,
            through: false,
        }
    }

    /// 0x5BDE4.
    pub fn frames(&self) -> u16 {
        self.frame
    }

    /// 0x3D07C: the next bytes of the file. (The original does not look at
    /// how many it got; here a file that ends early is an error.)
    fn read(&mut self, n: usize) -> Result<&[u8], Error> {
        let end = self.at + n;
        let bytes = self.data.get(self.at..end).ok_or(Error::Cut)?;
        self.at = end;
        Ok(bytes)
    }

    /// A block's head: its length (the low word) less the head, and its
    /// kind.
    fn head(&mut self) -> Result<(usize, u16), Error> {
        let h = self.read(6)?;
        let length = u16::from_le_bytes([h[0], h[1]]) as usize;
        let kind = u16::from_le_bytes([h[4], h[5]]);
        // The original takes 6 from the length without looking.
        Ok((
            length
                .checked_sub(6)
                .ok_or(Error::OffTheRails("a block shorter than its head"))?,
            kind,
        ))
    }

    /// A block's body, read into the kept page as the original reads it.
    fn body(&mut self, n: usize, page: &mut Page) -> Result<(), Error> {
        let bytes = self.read(n)?.to_vec();
        // The kept page is followed by the colours' part and the colours.
        page.kept
            .put(0, &bytes)
            .ok_or(Error::OffTheRails("a block longer than the kept page"))
    }

    /// One turn of the loop at 0x3C5CC, up to a frame drawn or the end.
    /// `pace` is 0x5BDF8 (a script's 'A' sets it). `said` is given each of
    /// the script's other lines for the frame, and the page as it stands
    /// before the frame's picture.
    pub fn frame(
        &mut self,
        page: &mut Page,
        script: &[Line],
        pace: &mut u32,
        mut said: impl FnMut(Line, &mut Page),
    ) -> Result<Played, Error> {
        loop {
            if self.through {
                return Ok(Played::Through);
            }
            let (length, kind) = self.head()?;
            match kind {
                0xAF12 => {
                    self.body(length, page)?;
                    let word = |i: usize| u16::from_le_bytes([page.kept[i], page.kept[i + 1]]);
                    if length < 6 {
                        return Err(Error::OffTheRails("an animation's head too short"));
                    }
                    (self.left, self.width, self.height) =
                        (word(0), word(2) as usize, word(4) as usize);
                }
                0xF1FA => {
                    self.left = self.left.wrapping_sub(1);
                    self.frame = self.frame.wrapping_add(1);
                    self.script(script, pace, |l| said(l, page));
                    self.parts(page)?;
                    let mut colours = false;
                    if *pace != 0 && self.new_colours {
                        // 0x3C84A.
                        self.new_colours = false;
                        if self.sets_colours {
                            page.colours(&self.colours)?;
                            colours = true;
                        }
                    }
                    if self.left == 0 {
                        self.through = true;
                    }
                    return Ok(Played::Frame { colours });
                }
                _ => self.through = true,
            }
        }
    }

    /// 0x3C6FA: a frame's parts.
    fn parts(&mut self, page: &mut Page) -> Result<(), Error> {
        let n = self.read(2)?;
        let mut parts = u16::from_le_bytes([n[0], n[1]]);
        self.body(8, page)?;
        while parts != 0 {
            parts -= 1;
            let (length, kind) = self.head()?;
            match kind {
                7 => {
                    self.body(length, page)?;
                    changes(page, length, self.width)?;
                }
                4 => {
                    // 0x3C821: into a place of their own, for later.
                    self.colours = self.read(length)?.to_vec();
                    self.new_colours = true;
                }
                15 => {
                    self.body(length, page)?;
                    whole(page, length, self.width, self.height)?;
                }
                _ => self.body(length, page)?,
            }
        }
        Ok(())
    }

    /// 0x3BA60: the script's lines for the frame just counted.
    fn script(&mut self, script: &[Line], pace: &mut u32, mut said: impl FnMut(Line)) {
        // (The original has no end to look for: its scripts end in a line
        // for a frame that never comes.)
        while let Some(l) = script.get(self.line).filter(|l| l.frame == self.frame) {
            match l.command {
                b'A' | b'a' => *pace = l.value as u32,
                _ => said(*l),
            }
            self.line += 1;
        }
    }

    /// The loop's end (0x3C692): with the first argument set, a click or a
    /// key stops the animation after the frame.
    pub fn input(&mut self, click: bool, key: bool) {
        if self.stops_on_input && (click || key) {
            self.through = true;
        }
    }
}

const RAILS: Error = Error::OffTheRails("an animation's picture runs off its page or its block");

/// What is left of a block from `at` (the block lies at the kept page's
/// start).
fn take(page: &Page, length: usize, at: &mut usize, n: usize) -> Result<Vec<u8>, Error> {
    let end = *at + n;
    if end > length {
        return Err(RAILS);
    }
    let bytes = page.kept[*at..end].to_vec();
    *at = end;
    Ok(bytes)
}

fn put(page: &mut Page, at: usize, bytes: &[u8]) -> Result<(), Error> {
    page.shown.put(at, bytes).ok_or(RAILS)
}

/// 0x3C8EB, part 7: the lines that changed.
fn changes(page: &mut Page, length: usize, width: usize) -> Result<(), Error> {
    let mut at = 0;
    let word = |page: &Page, at: &mut usize| {
        take(page, length, at, 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    };
    let mut lines = word(page, &mut at)?;
    let mut to = 0usize;
    loop {
        let mut op = word(page, &mut at)?;
        let mut line = to;
        while op & 0x8000 != 0 {
            if op & 0x4000 != 0 {
                // Lines passed over.
                to += (op as i16).unsigned_abs() as usize * width;
                op = word(page, &mut at)?;
                line = to;
            } else {
                // The line's last byte. The original then takes this same
                // word for the number of pieces that follow.
                put(page, (to + width).checked_sub(1).ok_or(RAILS)?, &[op as u8])?;
                break;
            }
        }
        for _ in 0..op {
            let head = take(page, length, &mut at, 2)?;
            to += head[0] as usize;
            let count = head[1] as i8;
            if count > 0 {
                let bytes = take(page, length, &mut at, 2 * count as usize)?;
                put(page, to, &bytes)?;
                to += bytes.len();
            } else {
                // One word, -count times — and 256 times for a count of 0.
                let pair = take(page, length, &mut at, 2)?;
                let times = if count == 0 {
                    256
                } else {
                    -(count as i32) as usize
                };
                for _ in 0..times {
                    put(page, to, &pair)?;
                    to += 2;
                }
            }
        }
        to = line + width;
        lines = lines.wrapping_sub(1);
        if lines == 0 {
            return Ok(());
        }
    }
}

/// 0x3C9C4, part 15: every line, in runs.
fn whole(page: &mut Page, length: usize, width: usize, height: usize) -> Result<(), Error> {
    let (mut at, mut to) = (0, 0);
    let mut lines = height as u16;
    loop {
        at += 1;
        let mut left = width as u16;
        loop {
            let count = take(page, length, &mut at, 1)?[0] as i8;
            if count > 0 {
                // One byte, count times.
                left = left.wrapping_sub(count as u16);
                let byte = take(page, length, &mut at, 1)?[0];
                put(page, to, &vec![byte; count as usize])?;
                to += count as usize;
            } else {
                // -count bytes as they are — 256 of them for a count of 0.
                left = left.wrapping_add(0xFF00 | count as u8 as u16);
                let n = if count == 0 {
                    256
                } else {
                    -(count as i32) as usize
                };
                let bytes = take(page, length, &mut at, n)?;
                put(page, to, &bytes)?;
                to += n;
            }
            if left == 0 {
                break;
            }
        }
        lines = lines.wrapping_sub(1);
        if lines == 0 {
            return Ok(());
        }
    }
}

/// 0x3CA52: whether a frame's time is over. `last` and `now` are the time
/// of day as the original reads it from DOS, in hundredths of a second
/// within the minute (0 to 5999); `last` is moved on when the time is
/// over. The time has to have moved at all, and by `pace` hundredths.
pub fn due(last: &mut u16, now: u16, pace: u32) -> bool {
    if pace == 0 {
        return true;
    }
    let mut gone = now.wrapping_sub(*last) as i16;
    if gone == 0 {
        return false;
    }
    if gone < 0 {
        gone = gone.wrapping_add(0x1770);
    }
    if (gone as u16 as u32) < pace {
        return false;
    }
    *last = now;
    true
}

const _: () = assert!(WIDTH * HEIGHT == 64000);

#[cfg(test)]
mod tests {
    use super::*;

    fn block(kind: u16, body: &[u8]) -> Vec<u8> {
        let mut b = ((body.len() + 6) as u32).to_le_bytes().to_vec();
        b.extend(kind.to_le_bytes());
        b.extend(body);
        b
    }

    /// A frame of parts: its head has 2 bytes of count and 8 more.
    fn frame(parts: &[Vec<u8>]) -> Vec<u8> {
        let mut body = (parts.len() as u16).to_le_bytes().to_vec();
        body.extend([0; 8]);
        let mut b = block(0xF1FA, &body);
        b.extend(parts.concat());
        b
    }

    fn head(frames: u16, w: u16, h: u16) -> Vec<u8> {
        block(
            0xAF12,
            &[frames.to_le_bytes(), w.to_le_bytes(), h.to_le_bytes()].concat(),
        )
    }

    fn page() -> Page {
        Page::blank()
    }

    #[test]
    fn a_whole_picture_and_then_its_changes() {
        // 4 x 2. Line 1: 3 of 7, then 1 byte as it is (9). Line 2: 4 as
        // they are. Each line starts with a byte that is passed over.
        let first = block(15, &[0, 3, 7, 0xFF, 9, 0, 0xFC, 1, 2, 3, 4]);
        // Changes, 1 line after passing over 1: 0xFFFF passes a line; one
        // piece: over 1, then the word (5, 6) twice — off the line's end,
        // which nothing stops.
        let second = block(7, &[1, 0, 0xFF, 0xFF, 1, 0, 1, 0xFE, 5, 6]);
        let file = [
            head(2, 4, 2),
            frame(&[first]),
            frame(&[second]),
            block(0xF1FA, &[]),
        ]
        .concat();
        let mut film = Film::new(file, false, false);
        let mut p = page();
        let mut pace = 5;
        let none = Played::Frame { colours: false };
        assert_eq!(
            film.frame(&mut p, NO_SCRIPT, &mut pace, |_, _| ()).unwrap(),
            none
        );
        assert_eq!(p.shown[..8], [7, 7, 7, 9, 1, 2, 3, 4]);
        // The block is left at the kept page's start.
        assert_eq!(p.kept[..11], [0, 3, 7, 0xFF, 9, 0, 0xFC, 1, 2, 3, 4]);
        assert_eq!(
            film.frame(&mut p, NO_SCRIPT, &mut pace, |_, _| ()).unwrap(),
            none
        );
        assert_eq!(p.shown[..10], [7, 7, 7, 9, 1, 5, 6, 5, 6, 0]);
        // Two frames were promised: the third is not played.
        assert_eq!(
            film.frame(&mut p, NO_SCRIPT, &mut pace, |_, _| ()).unwrap(),
            Played::Through
        );
    }

    #[test]
    fn colours_are_set_only_when_asked_and_shown() {
        // One piece: pass over 2 colours, then 1 colour.
        let colours = block(4, &[1, 0, 2, 1, 10, 20, 30]);
        let file = [head(1, 4, 2), frame(&[colours])].concat();
        let mut p = page();
        let mut pace = 5;
        let mut film = Film::new(file.clone(), false, false);
        assert_eq!(
            film.frame(&mut p, NO_SCRIPT, &mut pace, |_, _| ()).unwrap(),
            Played::Frame { colours: false }
        );
        assert_eq!(p.palette[2], [0, 0, 0]);
        let mut film = Film::new(file, false, true);
        assert_eq!(
            film.frame(&mut p, NO_SCRIPT, &mut pace, |_, _| ()).unwrap(),
            Played::Frame { colours: true }
        );
        assert_eq!(p.palette[2], [10, 20, 30]);
        assert_eq!(
            film.frame(&mut p, NO_SCRIPT, &mut pace, |_, _| ()).unwrap(),
            Played::Through
        );
    }

    #[test]
    fn a_script_gives_cues_and_sets_the_pace() {
        let file = [head(3, 4, 2), frame(&[]), frame(&[]), frame(&[])].concat();
        let line = |frame, command, value| Line {
            frame,
            command,
            value,
        };
        let script = [
            line(1, b'S', 4),
            line(1, b'a', 9),
            line(1, b'x', 1),
            line(3, b'M', 0xFF),
            line(0xFFFF, 0, 0),
        ];
        let mut film = Film::new(file.clone(), false, false);
        let (mut p, mut pace) = (page(), 5);
        let cues = |f: &mut Film, p: &mut Page, pace: &mut u32, sound| {
            let mut cues = Vec::new();
            f.frame(p, &script, pace, |l, _| cues.extend(l.cue(sound)))
                .unwrap();
            cues
        };
        assert_eq!(cues(&mut film, &mut p, &mut pace, true), [Cue::Sample(4)]);
        assert_eq!(pace, 9);
        assert_eq!(cues(&mut film, &mut p, &mut pace, true), []);
        assert_eq!(cues(&mut film, &mut p, &mut pace, true), [Cue::Tune(-1)]);
        // Without sound the samples are not asked for; the tunes are.
        let mut film = Film::new(file, false, false);
        assert_eq!(cues(&mut film, &mut p, &mut pace, false), []);
    }

    #[test]
    fn input_stops_only_an_animation_that_may_be_stopped() {
        let file = [head(3, 4, 2), frame(&[]), frame(&[]), frame(&[])].concat();
        let (mut p, mut pace) = (page(), 5);
        let mut film = Film::new(file.clone(), false, true);
        film.frame(&mut p, NO_SCRIPT, &mut pace, |_, _| ()).unwrap();
        film.input(true, true);
        assert_ne!(
            film.frame(&mut p, NO_SCRIPT, &mut pace, |_, _| ()).unwrap(),
            Played::Through
        );
        let mut film = Film::new(file, true, true);
        film.frame(&mut p, NO_SCRIPT, &mut pace, |_, _| ()).unwrap();
        film.input(false, false);
        assert_ne!(
            film.frame(&mut p, NO_SCRIPT, &mut pace, |_, _| ()).unwrap(),
            Played::Through
        );
        film.input(false, true);
        assert_eq!(
            film.frame(&mut p, NO_SCRIPT, &mut pace, |_, _| ()).unwrap(),
            Played::Through
        );
    }

    #[test]
    fn a_picture_off_its_page_stops_the_playing() {
        // A whole picture of 2 lines given 320 x 201 lines' worth of runs
        // would need more than the block has.
        let file = [head(1, 4, 2), frame(&[block(15, &[0, 4, 7])])].concat();
        let (mut p, mut pace) = (page(), 5);
        assert!(Film::new(file, false, false)
            .frame(&mut p, NO_SCRIPT, &mut pace, |_, _| ())
            .is_err());
        let cut = [head(1, 4, 2), vec![9, 0, 0]].concat();
        assert!(Film::new(cut, false, false)
            .frame(&mut p, NO_SCRIPT, &mut pace, |_, _| ())
            .is_err());
    }

    #[test]
    fn a_frames_time() {
        // 5 hundredths at a pace of 5; the same hundredth never counts.
        let mut last = 100;
        assert!(!due(&mut last, 100, 5));
        assert!(!due(&mut last, 104, 5));
        assert!(due(&mut last, 105, 5));
        assert_eq!(last, 105);
        // Over the minute's end: 5990 to 3 is 13 gone.
        let mut last = 5990;
        assert!(!due(&mut last, 5994, 5));
        assert!(due(&mut last, 3, 5));
        assert_eq!(last, 3);
        // A pace of 0 does not wait.
        assert!(due(&mut last, 3, 0));
    }
}
