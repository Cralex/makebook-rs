//! The music player: plays a book's songs (MIDI files that the builder has
//! retimed to one tick a frame, see "Songs" in `docs/formats.md`).
//!
//! Like Makebook's reader it has 8 voices, steps through the song once a
//! frame (60 times a second), and when all voices are busy a new note takes
//! the place of the oldest. The instruments are its own: a wave and an
//! envelope for each family of 8 General MIDI programs, and drums made of
//! tones and noise. The waves are made by `build.rs`.
//!
//! The GBA shell calls [`Player::frame`] and [`Player::mix`] once a frame,
//! from the vertical blank interrupt, and feeds the mix to the sound
//! hardware at [`RATE`] samples a second: [`SAMPLES`] samples a frame.

use crate::book::Book;

include!(concat!(env!("OUT_DIR"), "/music_tables.rs"));

/// The timer period, in CPU cycles, of one sample.
pub const TIMER_PERIOD: u32 = 924;
/// Samples a second (18,157).
pub const RATE: u32 = 16_777_216 / TIMER_PERIOD;
/// Samples a frame: a frame is 280,896 cycles, exactly 304 samples.
pub const SAMPLES: usize = 304;
/// Notes that can sound at once.
pub const VOICES: usize = 8;

/// A free voice's channel.
const FREE: u8 = 0xFF;
/// The level below which a fading note is stopped.
const SILENT: u32 = 0x100;

/// How a note's loudness goes: `attack` is added to the level (out of
/// 0xFFFF) each frame until it is full; then each frame the level keeps
/// `decay`/65536 of itself down to `sustain`, and after the note ends
/// `release`/65536.
#[derive(Clone, Copy)]
struct Envelope {
    attack: u32,
    decay: u32,
    sustain: u32,
    release: u32,
}

/// The share of the level kept each frame, from thousandths.
const fn keep(per_mille: u32) -> u32 {
    per_mille * 65536 / 1000
}

/// Rising to full level in `frames` frames (1: at once).
const fn rise(frames: u32) -> u32 {
    0xFFFF / frames
}

const fn env(attack: u32, decay: u32, sustain_percent: u32, release: u32) -> Envelope {
    Envelope { attack: rise(attack), decay: keep(decay), sustain: 0xFFFF * sustain_percent / 100, release: keep(release) }
}

#[derive(Clone, Copy)]
struct Instrument {
    wave: usize,
    env: Envelope,
}

/// The instrument for each family of 8 General MIDI programs.
const FAMILIES: [Instrument; 16] = [
    Instrument { wave: PIANO, env: env(1, 985, 0, 800) },     // piano
    Instrument { wave: MALLET, env: env(1, 940, 0, 850) },    // chromatic percussion
    Instrument { wave: ORGAN, env: env(2, 1000, 100, 700) },  // organ
    Instrument { wave: GUITAR, env: env(1, 975, 0, 800) },    // guitar
    Instrument { wave: BASS, env: env(1, 990, 50, 750) },     // bass
    Instrument { wave: SAW, env: env(8, 995, 80, 900) },      // strings
    Instrument { wave: SAW, env: env(10, 995, 80, 900) },     // ensemble
    Instrument { wave: BRASS, env: env(4, 990, 75, 800) },    // brass
    Instrument { wave: REED, env: env(3, 995, 90, 800) },     // reed
    Instrument { wave: FLUTE, env: env(4, 995, 90, 800) },    // pipe
    Instrument { wave: SQUARE, env: env(1, 990, 85, 800) },   // synth lead
    Instrument { wave: TRIANGLE, env: env(20, 1000, 100, 930) }, // synth pad
    Instrument { wave: TRIANGLE, env: env(10, 1000, 100, 930) }, // synth effects
    Instrument { wave: GUITAR, env: env(1, 970, 0, 800) },    // ethnic
    Instrument { wave: MALLET, env: env(1, 900, 0, 800) },    // percussive
    Instrument { wave: SINE, env: env(2, 990, 60, 850) },     // sound effects
];

#[derive(Clone, Copy)]
struct Voice {
    wave: &'static [i8],
    /// The wave holds `1 << (32 - shift)` samples; the sample is
    /// `wave[phase >> shift]`.
    shift: u32,
    phase: u32,
    step: u32,
    /// The channel playing it, or [`FREE`].
    channel: u8,
    note: u8,
    velocity: u8,
    released: bool,
    attacking: bool,
    level: u32,
    env: Envelope,
    /// When the note started, in frames, to find the oldest.
    started: u32,
    /// Each frame the step keeps `sweep`/65536 of itself, down to `floor`
    /// (0: no sweep). For drums.
    sweep: u32,
    floor: u32,
    /// Sample multiplier for this frame.
    amp: i32,
}

impl Voice {
    const OFF: Voice = Voice {
        wave: &WAVES[SINE],
        shift: 24,
        phase: 0,
        step: 0,
        channel: FREE,
        note: 0,
        velocity: 0,
        released: false,
        attacking: false,
        level: 0,
        env: env(1, 1000, 0, 0),
        started: 0,
        sweep: 0,
        floor: 0,
        amp: 0,
    };

    fn free(&self) -> bool {
        self.channel == FREE
    }
}

#[derive(Clone, Copy)]
struct Channel {
    program: u8,
    volume: u8,
    /// Pitch bend, −8192 to 8191.
    bend: i32,
    /// Semitones at full bend.
    bend_range: u8,
    /// The registered parameter chosen (controllers 101 and 100).
    rpn: u16,
}

impl Channel {
    const START: Channel = Channel { program: 0, volume: 100, bend: 0, bend_range: 2, rpn: 0x3FFF };
}

/// A song's track and where it has got to.
#[derive(Clone, Copy)]
struct Track<'a> {
    data: &'a [u8],
    pos: usize,
    /// Frames until the next event.
    wait: u32,
    status: u8,
    looping: bool,
}

impl Track<'_> {
    fn byte(&mut self) -> Option<u8> {
        let b = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    fn number(&mut self) -> Option<u32> {
        let mut n = 0u32;
        for _ in 0..4 {
            let b = self.byte()?;
            n = (n << 7) | u32::from(b & 0x7F);
            if b < 0x80 {
                return Some(n);
            }
        }
        None
    }

    fn rewind(&mut self) -> Option<()> {
        self.pos = 0;
        self.status = 0;
        self.wait = self.number()?;
        Some(())
    }
}

/// The events of a song: the data of the first `MTrk` chunk of a MIDI file.
pub fn track(midi: &[u8]) -> Option<&[u8]> {
    let be = |at: usize| -> Option<usize> { Some(u32::from_be_bytes(midi.get(at..at + 4)?.try_into().ok()?) as usize) };
    if midi.get(..4)? != b"MThd" {
        return None;
    }
    let mut at = 8 + be(4)?;
    loop {
        let len = be(at + 4)?;
        let data = at + 8;
        if midi.get(at..at + 4)? == b"MTrk" {
            return midi.get(data..data.checked_add(len)?);
        }
        at = data.checked_add(len)?;
    }
}

/// The phase step for a pitch in 1/64 semitones (MIDI note × 64).
fn pitch_step(pitch: i32) -> u32 {
    let p = pitch.clamp(0, 132 * 64 - 1) as u32;
    PITCH[(p % 768) as usize] >> (10 - p / 768)
}

/// The step for noise that changes `sixteenths`/16 times a sample.
const fn noise_step(sixteenths: u32) -> u32 {
    sixteenths << 16
}

pub struct Player<'a> {
    track: Option<Track<'a>>,
    percussion: u8,
    voices: [Voice; VOICES],
    channels: [Channel; 16],
    clock: u32,
    /// The mix is the voices' sum shifted right by this.
    shift: u32,
    ended: bool,
}

impl Default for Player<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> Player<'a> {
    pub const fn new() -> Self {
        Player {
            track: None,
            percussion: 9,
            voices: [Voice::OFF; VOICES],
            channels: [Channel::START; 16],
            clock: 0,
            shift: 9,
            ended: false,
        }
    }

    /// Play song `n` of `book` from the start, over and over if `looping`.
    /// A song that isn't there stops the music.
    pub fn play_song(&mut self, book: &Book<'a>, n: u32, looping: bool) {
        match book.song(n) {
            Some((percussion, midi)) => self.play(midi, percussion, looping),
            None => self.stop(),
        }
    }

    /// Play a MIDI file, as the builder stores it, with `percussion` the
    /// drum channel (0-based).
    pub fn play(&mut self, midi: &'a [u8], percussion: u8, looping: bool) {
        self.stop();
        self.channels = [Channel::START; 16];
        self.percussion = percussion;
        let Some(data) = track(midi) else { return };
        let mut t = Track { data, pos: 0, wait: 0, status: 0, looping };
        if t.rewind().is_some() {
            self.track = Some(t);
        }
    }

    /// Stop the song; sounding notes fade quickly.
    pub fn stop(&mut self) {
        self.track = None;
        self.ended = false;
        for v in self.voices.iter_mut().filter(|v| !v.free()) {
            v.released = true;
            v.attacking = false;
            v.env.release = keep(600);
        }
    }

    /// Loudness: 0 loud, 1 normal, 2 quiet.
    pub fn set_volume(&mut self, level: u8) {
        self.shift = 8 + u32::from(level.min(2));
    }

    /// Whether a song is playing.
    pub fn playing(&self) -> bool {
        self.track.is_some()
    }

    /// Whether a song that doesn't loop has come to its end since this was
    /// last asked.
    pub fn take_ended(&mut self) -> bool {
        core::mem::take(&mut self.ended)
    }

    /// One frame: the song's events that are due, and the notes' envelopes.
    pub fn frame(&mut self) {
        self.clock = self.clock.wrapping_add(1);
        if let Some(mut t) = self.track.take() {
            if self.advance(&mut t) {
                self.track = Some(t);
            } else {
                self.release_all();
                self.ended = !t.looping;
            }
        }
        for v in self.voices.iter_mut().filter(|v| !v.free()) {
            if v.attacking {
                v.level += v.env.attack;
                if v.level >= 0xFFFF {
                    v.level = 0xFFFF;
                    v.attacking = false;
                }
            } else if v.released {
                v.level = (v.level * v.env.release) >> 16;
            } else if v.level > v.env.sustain {
                v.level = ((v.level * v.env.decay) >> 16).max(v.env.sustain);
            }
            if !v.attacking && v.level < SILENT {
                *v = Voice::OFF;
                continue;
            }
            if v.sweep != 0 {
                v.step = (((u64::from(v.step) * u64::from(v.sweep)) >> 16) as u32).max(v.floor);
            }
            let volume = u32::from(self.channels[usize::from(v.channel & 15)].volume);
            v.amp = (((v.level >> 8) * u32::from(v.velocity) * volume) >> 14) as i32;
        }
    }

    /// Mix the sounding notes into a frame of samples.
    #[cfg_attr(target_arch = "arm", instruction_set(arm::a32), unsafe(link_section = ".iwram.mix"))]
    #[inline(never)]
    pub fn mix(&mut self, out: &mut [i8; SAMPLES]) {
        let mut acc = [0i32; SAMPLES];
        for v in self.voices.iter_mut() {
            if v.free() || v.amp == 0 {
                continue;
            }
            debug_assert_eq!(v.wave.len(), 1 << (32 - v.shift));
            let (wave, shift, step, amp) = (v.wave.as_ptr(), v.shift, v.step, v.amp);
            let mut phase = v.phase;
            let mut i = 0;
            while i < SAMPLES {
                // SAFETY: `phase >> shift` is below the wave's length (see
                // `Voice::shift`).
                acc[i] += i32::from(unsafe { *wave.add((phase >> shift) as usize) }) * amp;
                phase = phase.wrapping_add(step);
                i += 1;
            }
            v.phase = phase;
        }
        // Written out: on the GBA this is ARM code, and the Thumb library
        // code for iterators and `clamp` wouldn't be inlined into it.
        let shift = self.shift;
        let mut i = 0;
        while i < SAMPLES {
            let v = acc[i] >> shift;
            out[i] = if v > 127 {
                127
            } else if v < -128 {
                -128
            } else {
                v as i8
            };
            i += 1;
        }
    }

    fn release_all(&mut self) {
        for v in self.voices.iter_mut().filter(|v| !v.free()) {
            v.released = true;
            v.attacking = false;
        }
    }

    /// The events due this frame. False when the song is over.
    fn advance(&mut self, t: &mut Track<'a>) -> bool {
        let mut rewound = false;
        let mut events = 0;
        while t.wait == 0 {
            events += 1;
            if events > 2000 {
                return false;
            }
            let next = self.event(t).and_then(|()| t.number());
            match next {
                Some(wait) => t.wait = wait,
                None if t.looping && !rewound => {
                    // Start again, but not twice in a frame (a song with
                    // no length).
                    rewound = true;
                    self.release_all();
                    self.channels = [Channel::START; 16];
                    if t.rewind().is_none() {
                        return false;
                    }
                }
                None => return false,
            }
        }
        t.wait -= 1;
        true
    }

    /// One event. None at the end of the track.
    fn event(&mut self, t: &mut Track<'a>) -> Option<()> {
        let b = t.byte()?;
        let status = if b >= 0x80 {
            if b < 0xF0 {
                t.status = b;
            }
            b
        } else {
            t.pos -= 1;
            t.status
        };
        let ch = status & 15;
        match status >> 4 {
            0x8 => {
                let (note, _) = (t.byte()?, t.byte()?);
                self.note_off(ch, note);
            }
            0x9 => {
                let (note, velocity) = (t.byte()?, t.byte()?);
                if velocity == 0 {
                    self.note_off(ch, note);
                } else {
                    self.note_on(ch, note & 0x7F, velocity & 0x7F);
                }
            }
            0xA => {
                t.byte()?;
                t.byte()?;
            }
            0xB => {
                let (c, value) = (t.byte()?, t.byte()?);
                self.controller(ch, c, value & 0x7F);
            }
            0xC => self.channels[usize::from(ch)].program = t.byte()? & 0x7F,
            0xD => {
                t.byte()?;
            }
            0xE => {
                let (lo, hi) = (t.byte()?, t.byte()?);
                self.channels[usize::from(ch)].bend = (i32::from(hi & 0x7F) << 7 | i32::from(lo & 0x7F)) - 8192;
                self.bend(ch);
            }
            _ if status == 0xFF => {
                let kind = t.byte()?;
                let len = t.number()? as usize;
                if kind == 0x2F {
                    return None;
                }
                t.pos = t.pos.checked_add(len)?;
            }
            _ if status == 0xF0 || status == 0xF7 => {
                let len = t.number()? as usize;
                t.pos = t.pos.checked_add(len)?;
            }
            _ => return None,
        }
        Some(())
    }

    fn controller(&mut self, ch: u8, c: u8, value: u8) {
        let channel = &mut self.channels[usize::from(ch)];
        match c {
            7 => channel.volume = value,
            101 => channel.rpn = channel.rpn & 0x7F | u16::from(value) << 7,
            100 => channel.rpn = channel.rpn & 0x3F80 | u16::from(value),
            6 if channel.rpn == 0 => {
                channel.bend_range = value.min(24);
                self.bend(ch);
            }
            _ => {}
        }
    }

    /// The step of a note on a melodic channel, with its bend.
    fn note_step(&self, ch: u8, note: u8) -> u32 {
        let c = &self.channels[usize::from(ch)];
        pitch_step(i32::from(note) * 64 + c.bend * i32::from(c.bend_range) * 64 / 8192)
    }

    fn bend(&mut self, ch: u8) {
        if ch == self.percussion {
            return;
        }
        for i in 0..VOICES {
            let v = self.voices[i];
            if v.channel == ch {
                self.voices[i].step = self.note_step(ch, v.note);
            }
        }
    }

    /// The voice for a new note: the same note if it is still sounding, a
    /// free voice, the quietest fading one, or else the oldest.
    fn voice_for(&self, ch: u8, note: u8) -> usize {
        let v = &self.voices;
        let find = |f: &dyn Fn(&Voice) -> bool| v.iter().position(f);
        find(&|x| x.channel == ch && x.note == note)
            .or_else(|| find(&|x| x.free()))
            .or_else(|| (0..VOICES).filter(|&i| v[i].released).min_by_key(|&i| v[i].level))
            .unwrap_or_else(|| (0..VOICES).max_by_key(|&i| self.clock.wrapping_sub(v[i].started)).unwrap_or(0))
    }

    fn note_on(&mut self, ch: u8, note: u8, velocity: u8) {
        let i = self.voice_for(ch, note);
        let was_free = self.voices[i].free();
        let mut v = Voice { channel: ch, note, velocity, started: self.clock, ..Voice::OFF };
        if !was_free {
            v.phase = self.voices[i].phase;
        }
        if ch == self.percussion {
            drum(&mut v, note);
        } else {
            let inst = FAMILIES[usize::from(self.channels[usize::from(ch)].program >> 3)];
            v.wave = &WAVES[inst.wave];
            v.env = inst.env;
            v.step = self.note_step(ch, note);
        }
        if v.env.attack >= 0xFFFF {
            v.level = 0xFFFF;
        } else {
            v.attacking = true;
            v.level = 0;
        }
        self.voices[i] = v;
    }

    fn note_off(&mut self, ch: u8, note: u8) {
        if ch == self.percussion {
            return; // Drums ring out.
        }
        for v in self.voices.iter_mut() {
            if v.channel == ch && v.note == note {
                v.released = true;
                v.attacking = false;
            }
        }
    }
}

/// Set up a voice for a drum (General MIDI percussion key).
fn drum(v: &mut Voice, key: u8) {
    // (noise: step in 16ths, or a tone: wave and starting note), the share
    // kept each frame of the level, and the pitch sweep.
    enum Sound {
        Noise(u32),
        Tone(usize, i32),
    }
    let (sound, decay, sweep, floor_note) = match key {
        35 | 36 => (Sound::Tone(SINE, 47), 820, 880, 29),             // bass drums
        37 => (Sound::Noise(16), 400, 0, 0),                          // side stick
        38 | 40 => (Sound::Noise(11), 750, 0, 0),                     // snares
        39 => (Sound::Noise(8), 700, 0, 0),                           // clap
        41 | 43 | 45 | 47 | 48 | 50 => (Sound::Tone(SINE, i32::from(key)), 880, 970, i32::from(key) - 7), // toms
        42 | 44 => (Sound::Noise(16), 500, 0, 0),                     // closed and pedal hi-hats
        46 => (Sound::Noise(16), 880, 0, 0),                          // open hi-hat
        49 | 52 | 55 | 57 => (Sound::Noise(16), 950, 0, 0),           // cymbals
        51 | 53 | 59 => (Sound::Noise(14), 920, 0, 0),                // rides
        54 => (Sound::Noise(16), 800, 0, 0),                          // tambourine
        56 => (Sound::Tone(SQUARE, 73), 800, 0, 0),                   // cowbell
        _ => (Sound::Noise(10), 800, 0, 0),
    };
    match sound {
        Sound::Noise(s) => {
            v.wave = &NOISE;
            v.shift = 20;
            v.step = noise_step(s);
        }
        Sound::Tone(wave, note) => {
            v.wave = &WAVES[wave];
            v.shift = 24;
            v.step = pitch_step(note * 64);
            if sweep != 0 {
                v.sweep = keep(sweep);
                v.floor = pitch_step(floor_note * 64);
            }
        }
    }
    v.env = Envelope { attack: 0xFFFF, decay: keep(decay), sustain: 0, release: keep(decay) };
}
