//! The samples made audible: one voice, as the original has one (its sound
//! driver plays one sample at a time; a new one cuts the last off).
//!
//! The engine says which sample to start (`World::sound_pass`) and asks how
//! the last one stands; this plays it and answers. A sample is 8-bit
//! unsigned at its own rate (some 5 to 12 thousand a second); it is brought
//! to the device's rate by stepping through it a fraction at a time, with a
//! straight line between two of its values.
//!
//! `Voice` is the part with no device in it: what plays, how far it has
//! got, and the filling of a buffer. With the "sound" feature (on unless
//! turned off) `Audio` opens the default output device through cpal and
//! has it filled from the voice; without it, or with no device, a mission
//! is silent and every sample "plays out" at once.

// Without the "sound" feature nothing is mixed: what only the mixing uses
// is then unused.
#![cfg_attr(not(any(feature = "sound", test)), allow(dead_code))]

use crate::music::Tunes;
use crate::settings::{gain, Settings};
use std::sync::{Arc, Mutex, MutexGuard};
use syn_engine::sound::Playback;
use syn_formats::sound::{Sample, SampleBank};
use syn_formats::xmidi::Timbres;

/// The count of a sample that goes on until it is cut off.
const FOR_EVER: u16 = 0xFFFF;

/// What is playing, shared with the device's own thread.
#[derive(Default)]
pub struct Voice {
    /// The sample and how far into it the playing is, in its own samples.
    now: Option<(Arc<Sample>, f64)>,
    /// How many times it is still to be played again.
    again: u16,
    /// A sample has played to its end since the last was started.
    done: bool,
    /// The sample is one of the interface's (`Gains::interface`).
    interface: bool,
    /// Stopped where it is (the pause key).
    held: bool,
}

impl Voice {
    /// A sample started from its beginning, in place of whatever played.
    pub fn start(&mut self, sample: Arc<Sample>) {
        self.held = false;
        self.done = sample.data.is_empty();
        self.again = sample.repeat.unwrap_or(0);
        self.now = (!sample.data.is_empty()).then_some((sample, 0.0));
    }

    pub fn status(&self) -> Playback {
        match self.done {
            true => Playback::Done,
            false => Playback::Going,
        }
    }

    /// The next frames for a device of `channels` channels at `rate` frames
    /// a second: the sample's value on every channel, from -1 to 1; silence
    /// when nothing plays or once it has played out.
    #[cfg(any(feature = "sound", test))]
    pub fn fill(&mut self, out: &mut [f32], channels: usize, rate: f64) {
        for frame in out.chunks_mut(channels.max(1)) {
            let mut value = 0.0;
            if let Some((sample, at)) = self.now.as_mut().filter(|_| !self.held) {
                let data = &sample.data;
                let i = *at as usize;
                if i < data.len() {
                    // Between this value and the next (the last one holds).
                    let level = |k: usize| (data[k.min(data.len() - 1)] as f32 - 128.0) / 128.0;
                    let part = (*at - i as f64) as f32;
                    value = level(i) + (level(i + 1) - level(i)) * part;
                    *at += sample.rate() / rate;
                }
                if *at as usize >= data.len() {
                    // GAMEDG.DLL 0x10AB7: again, as often as its file says
                    // over the first time; 0xFFFF for ever.
                    match self.again {
                        0 => (self.now, self.done) = (None, true),
                        n => {
                            *at -= data.len() as f64;
                            self.again = if n == FOR_EVER { n } else { n - 1 };
                        }
                    }
                }
            }
            frame.fill(value);
        }
    }
}

/// The samples that are the interface's, not the mission's: the click of a
/// button and the scanner's ring.
pub const INTERFACE: [u8; 2] = [0x15, syn_engine::sound::sample::RING];

/// What each kind of sound is multiplied by (`settings::gain` of its
/// loudness and of the loudness of everything). None of it is the
/// original's, which has no loudness to set; all at 1 is the sound as it
/// was before there were settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gains {
    pub music: f32,
    pub effects: f32,
    pub interface: f32,
}

impl Default for Gains {
    fn default() -> Self {
        Gains {
            music: 1.0,
            effects: 1.0,
            interface: 1.0,
        }
    }
}

impl Gains {
    pub fn of(s: &Settings) -> Gains {
        let master = gain(s.master);
        Gains {
            music: master * gain(s.music),
            effects: master * gain(s.effects),
            interface: master * gain(s.interface),
        }
    }

    fn sample(&self, interface: bool) -> f32 {
        match interface {
            true => self.interface,
            false => self.effects,
        }
    }
}

/// What the device is filled from: the sample's voice and, on top of it,
/// the music — and a second voice of the options overlay's, to let a
/// loudness be heard as it is set, which the game knows nothing of.
#[derive(Default)]
pub struct Mixer {
    pub voice: Voice,
    pub tunes: Option<Tunes>,
    pub gains: Gains,
    preview: Voice,
    /// Room for the second voice's frames.
    scratch: Vec<f32>,
}

impl Mixer {
    #[cfg(any(feature = "sound", test))]
    pub fn fill(&mut self, out: &mut [f32], channels: usize, rate: f64) {
        self.voice.fill(out, channels, rate);
        let level = self.gains.sample(self.voice.interface);
        out.iter_mut().for_each(|v| *v *= level);
        if self.preview.now.is_some() {
            self.scratch.resize(out.len(), 0.0);
            self.preview.fill(&mut self.scratch, channels, rate);
            let level = self.gains.sample(self.preview.interface);
            let both = out.iter_mut().zip(&self.scratch);
            both.for_each(|(o, &v)| *o += v * level);
        }
        if let Some(t) = &mut self.tunes {
            t.mix(out, channels, self.gains.music);
        }
        out.iter_mut().for_each(|v| *v = v.clamp(-1.0, 1.0));
    }

    /// Everything stopped and forgotten but the loudness.
    fn clear(&mut self) {
        *self = Mixer {
            gains: self.gains,
            ..Mixer::default()
        };
    }
}

/// A bank's samples, ready to be played.
#[derive(Clone, Default)]
pub struct Samples(Vec<Option<Arc<Sample>>>);

impl Samples {
    pub fn new(bank: &SampleBank) -> Samples {
        let sample = |n| bank.sample(n).and_then(Result::ok).map(Arc::new);
        Samples((0..bank.len()).map(sample).collect())
    }

    fn get(&self, n: u8) -> Option<&Arc<Sample>> {
        self.0.get(n as usize)?.as_ref()
    }
}

/// The mission's samples and music and the device they are played on, if
/// there is one.
pub struct Audio {
    samples: Samples,
    /// The samples of the screens between missions (SOUND-1), which the
    /// original loads in the mission's samples' place while it is there.
    screens: Samples,
    mixer: Arc<Mutex<Mixer>>,
    /// The device's frames a second.
    rate: Option<u32>,
    /// SYNGAME.XMI and the timbres' file, or why there is no music.
    music: MusicFiles,
    /// Kept so that the device goes on playing.
    #[cfg(feature = "sound")]
    _stream: Option<cpal::Stream>,
    /// Why there is no sound, if there is none.
    pub silent: Option<String>,
}

/// A program's tunes and the instruments they are played with, or why there
/// is no music.
pub type MusicFiles = Result<(Vec<u8>, Timbres), String>;

/// The tunes of `xmi` with the instruments both programs name ("DATA/SAMPLE."
/// with the driver's "AD").
pub fn music_files(dir: &std::path::Path, xmi: &str) -> MusicFiles {
    let read = |name| syn_formats::load(dir, name).map_err(|e| e.to_string());
    Ok((read(xmi)?, Timbres::new(read("SAMPLE.AD")?)))
}

impl Audio {
    /// The bank's samples read, the music's files kept for `begin`, and the
    /// default output device opened.
    pub fn new(bank: &SampleBank, music: MusicFiles) -> Audio {
        let mixer = Arc::new(Mutex::new(Mixer::default()));
        #[cfg(feature = "sound")]
        let (stream, rate, silent) = match open(mixer.clone()) {
            Ok((s, rate)) => (Some(s), Some(rate), None),
            Err(e) => (None, None, Some(e)),
        };
        #[cfg(not(feature = "sound"))]
        let (rate, silent) = (
            None,
            Some("built without the \"sound\" feature".to_string()),
        );
        Audio {
            samples: Samples::new(bank),
            screens: Samples::default(),
            mixer,
            rate,
            music,
            #[cfg(feature = "sound")]
            _stream: stream,
            silent,
        }
    }

    fn mixer(&self) -> MutexGuard<'_, Mixer> {
        self.mixer.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Nothing playing, and the music driver started afresh, as MAIN.EXE
    /// starts it once, with the program (0x2797B). Says whether there is
    /// music (there is none without a device, as there is none in the
    /// original without a card), or why not.
    pub fn begin(&self) -> Result<(), String> {
        self.begin_with(&self.music)
    }

    /// The same with another program's tunes.
    pub fn begin_with(&self, music: &MusicFiles) -> Result<(), String> {
        let mut mixer = self.mixer();
        mixer.clear();
        let rate = self.rate.ok_or("no device")?;
        let (xmi, timbres) = music.as_ref().map_err(Clone::clone)?;
        mixer.tunes = Some(Tunes::new(xmi, timbres, rate).map_err(|e| e.to_string())?);
        Ok(())
    }

    /// The tune the engine calls for (`Sounds::tune`; 0x3B8A0), and whether
    /// it is being played (0x3BA10).
    pub fn tune(&self, n: i8) -> bool {
        match &mut self.mixer().tunes {
            Some(t) => t.play(n),
            None => false,
        }
    }

    /// Why the music was stopped by the port itself, if it was.
    pub fn music_stopped(&self) -> Option<String> {
        let mixer = self.mixer();
        let stopped = mixer.tunes.as_ref()?.stopped();
        stopped.map(|e| e.to_string())
    }

    /// Sample `n` started. With no device it has played out at once.
    pub fn start(&self, n: u8) {
        self.start_from(&self.samples, n, INTERFACE.contains(&n));
    }

    /// Sample `n` of a bank started on the one voice.
    pub fn start_from(&self, bank: &Samples, n: u8, interface: bool) {
        let Some(sample) = bank.get(n) else {
            return;
        };
        let voice = &mut self.mixer().voice;
        voice.start(sample.clone());
        voice.interface = interface;
        if self.silent.is_some() {
            (voice.now, voice.done) = (None, true);
        }
    }

    /// The samples of a mission: another game's.
    pub fn mission_bank(&mut self, bank: &SampleBank) {
        self.samples = Samples::new(bank);
    }

    /// The samples of the screens between missions.
    pub fn screens_bank(&mut self, bank: &SampleBank) {
        self.screens = Samples::new(bank);
    }

    /// Sample `n` of the screens between missions started (0x38830), on
    /// the same one voice. All of them count as the interface's.
    pub fn start_screens(&self, n: u8) {
        self.start_from(&self.screens, n, true);
    }

    /// How the sample last started stands.
    pub fn status(&self) -> Playback {
        self.mixer().voice.status()
    }

    /// The pause key: the sample and the tune stopped where they are
    /// (0x38890, 0x3B990), or going on (0x388C0, 0x3B9D0).
    pub fn hold(&self, held: bool) {
        let mut mixer = self.mixer();
        mixer.voice.held = held;
        if let Some(t) = &mut mixer.tunes {
            t.hold(held);
        }
    }

    /// The sample playing stopped (0x38A40); the music is let be.
    pub fn silence(&self) {
        self.mixer().voice = Voice::default();
    }

    /// Nothing playing and no music driver (a mission left).
    pub fn stop(&self) {
        self.mixer().clear();
    }

    /// How loud each kind of sound is from now on.
    pub fn set_gains(&self, gains: Gains) {
        self.mixer().gains = gains;
    }

    /// Sample `n` on the overlay's own voice: heard, and nothing to the
    /// game (whose sample goes on playing, and whose "has it played out"
    /// is not touched).
    pub fn preview(&self, n: u8) {
        if let (Some(sample), None) = (self.samples.get(n), &self.silent) {
            let mut mixer = self.mixer();
            mixer.preview.start(sample.clone());
            mixer.preview.interface = INTERFACE.contains(&n);
        }
    }
}

/// The default output device, filled from the mixer in whatever format and
/// at whatever rate it asks for: the stream and the rate.
#[cfg(feature = "sound")]
fn open(voice: Arc<Mutex<Mixer>>) -> Result<(cpal::Stream, u32), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample};
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no sound output device")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let (channels, rate) = (config.channels() as usize, config.sample_rate().0 as f64);
    fn build<T: SizedSample + FromSample<f32>>(
        device: &cpal::Device,
        config: &cpal::StreamConfig,
        voice: Arc<Mutex<Mixer>>,
        channels: usize,
        rate: f64,
    ) -> Result<cpal::Stream, cpal::BuildStreamError> {
        let mut mixed: Vec<f32> = Vec::new();
        device.build_output_stream(
            config,
            move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
                mixed.resize(out.len(), 0.0);
                voice
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .fill(&mut mixed, channels, rate);
                for (o, &m) in out.iter_mut().zip(&mixed) {
                    *o = T::from_sample(m);
                }
            },
            |e| eprintln!("sound: {e}"),
            None,
        )
    }
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, &config, voice, channels, rate),
        SampleFormat::I16 => build::<i16>(&device, &config, voice, channels, rate),
        SampleFormat::U16 => build::<u16>(&device, &config, voice, channels, rate),
        SampleFormat::I32 => build::<i32>(&device, &config, voice, channels, rate),
        SampleFormat::U8 => build::<u8>(&device, &config, voice, channels, rate),
        other => return Err(format!("sound: no way to fill samples of format {other:?}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, rate as u32))
}

impl syn_mission::Sound for Audio {
    fn status(&mut self) -> Playback {
        Audio::status(self)
    }
    fn start(&mut self, sample: u8) {
        Audio::start(self, sample)
    }
    fn tune(&mut self, tune: i8) -> bool {
        Audio::tune(self, tune)
    }
    fn hold(&mut self, held: bool) {
        Audio::hold(self, held)
    }
    fn silence(&mut self) {
        Audio::silence(self)
    }
    fn music_lost(&mut self) -> Option<String> {
        self.music_stopped()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(time_constant: u8, data: &[u8]) -> Arc<Sample> {
        Arc::new(Sample {
            time_constant,
            data: data.to_vec(),
            repeat: None,
        })
    }

    #[test]
    fn a_sample_at_its_own_rate() {
        // Time constant 156: 10,000 a second. A device at the same rate
        // gets the values as they are, on both channels; then silence.
        let mut v = Voice::default();
        assert_eq!(v.status(), Playback::Going);
        v.start(sample(156, &[128, 192, 64, 255]));
        let mut out = [9.0f32; 12];
        v.fill(&mut out[..6], 2, 10_000.0);
        assert_eq!(out[..6], [0.0, 0.0, 0.5, 0.5, -0.5, -0.5]);
        // Not played out until its last value has gone.
        assert_eq!(v.status(), Playback::Going);
        v.fill(&mut out[6..], 2, 10_000.0);
        assert_eq!(out[6..8], [127.0 / 128.0; 2]);
        assert_eq!(out[8..], [0.0; 4]);
        assert_eq!(v.status(), Playback::Done);
        // It stays played out until another is started.
        v.fill(&mut out, 2, 10_000.0);
        assert_eq!((out, v.status()), ([0.0; 12], Playback::Done));
        v.start(sample(156, &[128]));
        assert_eq!(v.status(), Playback::Going);
    }

    #[test]
    fn a_sample_that_repeats() {
        // Twice over the first time: three times 0.5, -0.5, and done.
        let told = |repeat| {
            let mut s = Arc::unwrap_or_clone(sample(156, &[192, 64]));
            s.repeat = repeat;
            let mut v = Voice::default();
            v.start(Arc::new(s));
            let mut out = [9.0f32; 8];
            v.fill(&mut out, 1, 10_000.0);
            (out, v.status())
        };
        let (a, b) = (0.5, -0.5);
        assert_eq!(told(None).0, [a, b, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let twice = ([a, b, a, b, a, b, 0.0, 0.0], Playback::Done);
        assert_eq!(told(Some(2)), twice);
        let for_ever = ([a, b, a, b, a, b, a, b], Playback::Going);
        assert_eq!(told(Some(0xFFFF)), for_ever);
        // Another cuts it off, and is played once.
        let mut v = Voice::default();
        let mut s = Arc::unwrap_or_clone(sample(156, &[192, 64]));
        s.repeat = Some(99);
        v.start(Arc::new(s));
        v.start(sample(156, &[192]));
        let mut out = [9.0f32; 3];
        v.fill(&mut out, 1, 10_000.0);
        assert_eq!(out, [a, 0.0, 0.0]);
    }

    #[test]
    fn a_sample_at_twice_and_half_the_rate() {
        // A device twice as fast: every value and the one half way to the
        // next (the last holds).
        let mut v = Voice::default();
        v.start(sample(156, &[128, 192, 64]));
        let mut out = [9.0f32; 8];
        v.fill(&mut out, 1, 20_000.0);
        assert_eq!(out, [0.0, 0.25, 0.5, 0.0, -0.5, -0.5, 0.0, 0.0]);
        assert_eq!(v.status(), Playback::Done);
        // A device half as fast: every second value.
        v.start(sample(156, &[128, 192, 64, 0, 255]));
        let mut out = [9.0f32; 4];
        v.fill(&mut out, 1, 5_000.0);
        assert_eq!(out, [0.0, -0.5, 127.0 / 128.0, 0.0]);
        assert_eq!(v.status(), Playback::Done);
    }

    #[test]
    fn a_new_sample_cuts_the_last_off() {
        let mut v = Voice::default();
        v.start(sample(156, &[255; 100]));
        let mut out = [0.0f32; 2];
        v.fill(&mut out, 1, 10_000.0);
        v.start(sample(156, &[0, 0]));
        v.fill(&mut out, 1, 10_000.0);
        assert_eq!((out, v.status()), ([-1.0, -1.0], Playback::Done));
        // A sample with nothing in it has played out as it starts.
        v.start(sample(156, &[]));
        assert_eq!(v.status(), Playback::Done);
    }
}

#[cfg(test)]
mod mixer_tests {
    use super::*;

    /// A sample of one value, 64 above the middle: half of full.
    fn half(len: usize) -> Arc<Sample> {
        Arc::new(Sample {
            time_constant: 156,
            data: vec![192; len],
            repeat: None,
        })
    }

    #[test]
    fn each_kind_of_sound_has_its_loudness() {
        let s = Settings {
            master: 50,
            effects: 100,
            interface: 50,
            music: 0,
            ..Settings::default()
        };
        // A loudness is squared: a half is a quarter.
        let gains = Gains::of(&s);
        assert_eq!(
            gains,
            Gains {
                music: 0.0,
                effects: 0.25,
                interface: 0.0625
            }
        );
        let mut m = Mixer {
            gains,
            ..Mixer::default()
        };
        let mut out = [9.0f32; 4];
        m.voice.start(half(100));
        m.fill(&mut out, 2, 10_000.0);
        assert_eq!(out, [0.125; 4]);
        m.voice.interface = true;
        m.fill(&mut out, 2, 10_000.0);
        assert_eq!(out, [0.03125; 4]);
        // The overlay's voice is added, and leaves the game's alone.
        m.preview.start(half(1));
        m.fill(&mut out[..2], 2, 10_000.0);
        assert_eq!(out[..2], [0.03125 + 0.125; 2]);
        assert_eq!(m.voice.status(), Playback::Going);
        // Clearing keeps the loudness.
        m.clear();
        assert_eq!(m.gains, gains);
        assert!(m.voice.now.is_none());
    }

    #[test]
    fn what_is_too_loud_is_cut_at_full() {
        let mut m = Mixer::default();
        let loud = Sample {
            time_constant: 156,
            data: vec![255; 8],
            repeat: None,
        };
        m.voice.start(Arc::new(loud.clone()));
        m.preview.start(Arc::new(loud));
        let mut out = [0.0f32; 2];
        m.fill(&mut out, 1, 10_000.0);
        assert_eq!(out, [1.0, 1.0]);
    }
}
