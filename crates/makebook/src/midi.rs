//! MIDI conversion for GBA book songs, as Makebook 4.92b does it.
//!
//! Makebook turns each MIDI file into a format 0, single-track file whose
//! delta times count 1/60 s frames (division 30 at the default tempo), keeping
//! only the events the reader's music engine plays. A song in a book is one
//! byte, the percussion channel, followed by that file.
//!
//! [`convert`] is a faithful port, quirks included, so that books come out
//! the same as Makebook's. The quirks are described in `docs/formats.md`
//! ("Songs"). [`Conversion::Fixed`] converts without them.

use crate::Error;

/// Most tracks Makebook can hold.
const MAX_TRACKS: usize = 48;
/// Size of the output header (`MThd` chunk and `MTrk` chunk header).
const HEADER_LEN: usize = 22;
/// Controllers that are kept: portamento time, data entry, volume, their
/// LSBs, and the registered parameter number.
const KEPT_CONTROLLERS: [u8; 7] = [5, 6, 7, 37, 38, 100, 101];

/// How to convert.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Conversion {
    /// As Makebook does, quirks included, so books come out the same.
    #[default]
    Makebook,
    /// Without Makebook's bugs: tempo events read whole, System Exclusive
    /// skipped by its length, no 32-bit overflow, delta times written in
    /// full, the first event on time, tracks without an end event accepted,
    /// SMPTE time divisions, the drum channel guessed from channel messages
    /// only, and times counted in the GBA's real frames (59.73 a second,
    /// where Makebook counts 60).
    Fixed,
}

/// The GBA's frame rate as a fraction: 16,777,216 Hz over 280,896 cycles.
const GBA_CLOCK: u128 = 16_777_216;
const FRAME_CYCLES: u128 = 280_896;

/// A converted song.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
    /// Percussion channel (0-based): 9, or 15 if channel 16 is used without
    /// a program change while channel 10 isn't.
    pub percussion: u8,
    /// The converted MIDI file.
    pub midi: Vec<u8>,
}

impl Song {
    /// The song as stored in a book: the percussion channel, then the file.
    pub fn record(&self) -> Vec<u8> {
        let mut r = Vec::with_capacity(1 + self.midi.len());
        r.push(self.percussion);
        r.extend(&self.midi);
        r
    }
}

struct Track {
    /// Start of the track data in the file. Makebook's System Exclusive
    /// handling moves it (see `sysex`).
    start: usize,
    len: usize,
    pos: usize,
    /// Ticks until the next event; decremented once per tick.
    delay: u32,
    active: bool,
    /// Running status: high nibble and channel.
    kind: u8,
    channel: u8,
}

struct Converter<'a> {
    file: &'a [u8],
    tracks: Vec<Track>,
    out: Vec<u8>,
    /// Makebook's output buffer is twice the file's size; single bytes past
    /// it are dropped (delta times and the end are written regardless).
    capacity: usize,
    division: u32,
    tempo: u32,
    /// Ticks since the last written event.
    ticks: u32,
    /// Frames ×256 not yet written.
    frames: u32,
    last_status: u8,
    /// Per channel: bit 0 = used, bit 1 = has a program change.
    channel_use: [u8; 16],
    /// Per channel and note: sounding.
    sounding: Vec<bool>,
    fixed: bool,
    /// For a fixed conversion of an SMPTE file: ticks a second.
    smpte_rate: u32,
}

type Step = Result<(), Error>;

fn truncated() -> Error {
    Error::Format("MIDI file ends in the middle of a track".into())
}

impl Converter<'_> {
    fn put(&mut self, b: u8) {
        if self.fixed || self.out.len() < self.capacity {
            self.out.push(b);
        }
    }

    /// Read the next byte of a track, advancing if `advance`.
    fn read(&mut self, t: usize, advance: bool) -> Result<u8, Error> {
        let tr = &mut self.tracks[t];
        if tr.pos >= tr.len {
            return Err(truncated());
        }
        let b = *self.file.get(tr.start + tr.pos).ok_or_else(truncated)?;
        if advance {
            tr.pos += 1;
        }
        Ok(b)
    }

    fn varlen(&mut self, t: usize) -> Result<u32, Error> {
        if self.read(t, false)? == 0 {
            self.tracks[t].pos += 1;
            return Ok(0);
        }
        let mut v = 0u32;
        loop {
            let b = self.read(t, true)?;
            v = (v << 7).wrapping_add(u32::from(b & 0x7F));
            if b < 0x80 {
                return Ok(v);
            }
        }
    }

    /// Write the time since the last event, in frames. Makebook leaves out
    /// every zero 7-bit group except the last, so a delta of 128 is written
    /// as `81` alone; the tempo is the one in force when the event is
    /// written.
    fn delta(&mut self) {
        if self.fixed {
            // Frames ×256, from the ticks' length in seconds.
            let ticks = u128::from(self.ticks);
            let (num, den) = if self.smpte_rate != 0 {
                (ticks, u128::from(self.smpte_rate))
            } else {
                (ticks * u128::from(self.tempo), u128::from(self.division) * 1_000_000)
            };
            let n = num * GBA_CLOCK * 256 / (den * FRAME_CYCLES);
            let total = u128::from(self.frames) + n;
            let d = (total >> 8) as u32;
            self.frames = (total & 0xFF) as u32;
            let mut groups = [0u8; 5];
            let mut k = groups.len();
            let mut v = d;
            loop {
                k -= 1;
                groups[k] = (v & 0x7F) as u8 | if k == 4 { 0 } else { 0x80 };
                v >>= 7;
                if v == 0 {
                    break;
                }
            }
            self.out.extend(&groups[k..]);
            self.ticks = 0;
            return;
        }
        let n = (self.tempo / 16).wrapping_mul(self.ticks).wrapping_mul(30);
        self.frames = self.frames.wrapping_add(n / self.division.wrapping_mul(122));
        let d = self.frames >> 8;
        for shift in [21, 14, 7] {
            let g = (d >> shift) as u8 & 0x7F;
            if g != 0 {
                self.out.push(g | 0x80);
            }
        }
        self.out.push(d as u8 & 0x7F);
        self.frames = self.frames.wrapping_sub(d << 8);
        self.ticks = 0;
    }

    fn event(&mut self, status: u8, data: &[u8]) {
        self.delta();
        if self.last_status != status {
            self.put(status);
            self.last_status = status;
        }
        for &b in data {
            self.put(b);
        }
    }

    fn note(&mut self, t: usize) -> usize {
        usize::from(self.tracks[t].channel) * 256
    }

    /// Handle the events of track `t` that are due now.
    fn process(&mut self, t: usize) -> Step {
        if self.ended(t) {
            return Ok(());
        }
        let mut b = self.read(t, false)?;
        loop {
            // A fixed conversion skips a data byte with no running status
            // (status 0 below).
            let stray = self.fixed && b & 0x80 == 0 && self.tracks[t].kind < 8;
            let status = if stray {
                self.tracks[t].pos += 1;
                0
            } else if b & 0x80 != 0 {
                if b != 0xFF && !(self.fixed && b >= 0xF0) {
                    self.tracks[t].kind = b >> 4;
                    self.tracks[t].channel = b & 0x0F;
                    self.channel_use[usize::from(b & 0x0F)] |= 1;
                }
                self.tracks[t].pos += 1;
                b
            } else {
                (self.tracks[t].kind << 4).wrapping_add(self.tracks[t].channel)
            };
            match status & 0xF0 {
                0x80 => {
                    let (n, v) = (self.read(t, true)?, self.read(t, true)?);
                    let i = self.note(t) + usize::from(n);
                    if self.sounding[i] {
                        self.event(status, &[n, v]);
                        self.sounding[i] = false;
                    }
                }
                0x90 => {
                    let (n, v) = (self.read(t, true)?, self.read(t, true)?);
                    let i = self.note(t) + usize::from(n);
                    if self.sounding[i] != (v != 0) {
                        self.event(status, &[n, v]);
                        self.sounding[i] = v != 0;
                    }
                }
                0xA0 => self.tracks[t].pos += 2,
                0xB0 => {
                    let (c, v) = (self.read(t, true)?, self.read(t, true)?);
                    if KEPT_CONTROLLERS.contains(&c) {
                        self.event(status, &[c, v]);
                    }
                }
                0xC0 => {
                    let p = self.read(t, true)?;
                    self.channel_use[usize::from(self.tracks[t].channel)] |= 2;
                    self.event(status, &[p]);
                }
                0xD0 => self.tracks[t].pos += 1,
                0xE0 => {
                    let (l, h) = (self.read(t, true)?, self.read(t, true)?);
                    self.event(status, &[l, h]);
                }
                _ if status == 0 => {}
                // Makebook picks the system message by the byte it read: a data
                // byte under a running status of F0–FE matches none of them,
                // so it is left to be read as the next delta time.
                _ if b & 0x80 == 0 => {}
                _ => match status {
                    0xF0 | 0xF7 if self.fixed => {
                        let len = self.varlen(t)? as usize;
                        self.tracks[t].pos += len;
                    }
                    0xF0 => self.sysex(t)?,
                    0xF1 | 0xF3 => self.tracks[t].pos += 1,
                    0xF2 => self.tracks[t].pos += 2,
                    0xFF => self.meta(t)?,
                    _ => {}
                },
            }
            if self.ended(t) {
                return Ok(());
            }
            if self.tracks[t].active {
                self.tracks[t].delay = self.varlen(t)?;
            }
            let tr = &mut self.tracks[t];
            if tr.delay != 0 {
                if tr.active {
                    tr.delay -= 1;
                }
                return Ok(());
            }
            if !tr.active || self.ended(t) {
                return Ok(());
            }
            b = self.read(t, false)?;
        }
    }

    /// In a fixed conversion, a track that runs out without an end event
    /// ends there.
    fn ended(&mut self, t: usize) -> bool {
        let tr = &mut self.tracks[t];
        if self.fixed && tr.active && tr.pos >= tr.len {
            tr.active = false;
        }
        !tr.active
    }

    /// Makebook skips System Exclusive data from the start of the track,
    /// not from the current position: it drops one byte from the track's
    /// start, and if that byte is below 0x80, more up to and including the
    /// next byte of 0x80 or more. The track's position is unchanged, so
    /// reading continues that many bytes further on.
    fn sysex(&mut self, t: usize) -> Step {
        let tr = &mut self.tracks[t];
        let at = |i: usize| self.file.get(i).copied().ok_or_else(truncated);
        let first = at(tr.start)?;
        tr.start += 1;
        if first & 0x80 == 0 {
            loop {
                let b = at(tr.start)?;
                tr.start += 1;
                if b & 0x80 != 0 {
                    break;
                }
            }
        }
        Ok(())
    }

    /// Meta events: end of track and tempo are used, the rest skipped. For
    /// the tempo Makebook reads the first of its three bytes three times.
    fn meta(&mut self, t: usize) -> Step {
        let kind = self.read(t, true)?;
        let len = self.varlen(t)?;
        let end = self.tracks[t].pos.wrapping_add(len as usize);
        match kind {
            0x2F => self.tracks[t].active = false,
            0x51 if self.fixed => {
                if len == 3 {
                    let (a, b, c) = (self.read(t, true)?, self.read(t, true)?, self.read(t, true)?);
                    self.tempo = u32::from(a) << 16 | u32::from(b) << 8 | u32::from(c);
                    self.tempo = self.tempo.max(1);
                }
            }
            0x51 => {
                let b = u32::from(self.read(t, false)?);
                self.tempo = b << 16 | b << 8 | b;
            }
            _ => {}
        }
        if self.tracks[t].active {
            self.tracks[t].pos = end;
        }
        Ok(())
    }
}

fn be32(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn be16(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(d.get(at..at + 2)?.try_into().ok()?))
}

/// Convert a standard MIDI file as Makebook does.
pub fn convert(file: &[u8]) -> Result<Song, Error> {
    convert_with(file, Conversion::Makebook)
}

/// Convert a standard MIDI file, as Makebook does or without its bugs.
pub fn convert_with(file: &[u8], how: Conversion) -> Result<Song, Error> {
    let fixed = how == Conversion::Fixed;
    let bad = |what: &str| Error::Format(format!("not a usable MIDI file: {what}"));
    if file.get(..4) != Some(b"MThd") {
        return Err(bad("no MThd header"));
    }
    let header_len = be32(file, 4).ok_or_else(|| bad("short header"))? as usize;
    let format = be16(file, 8).ok_or_else(|| bad("short header"))?;
    if format > 2 {
        return Err(bad("unknown format"));
    }
    let mut chunks = be16(file, 10).ok_or_else(|| bad("short header"))?;
    if format == 2 && chunks != 0 {
        chunks = 1;
    }
    let division = u32::from(be16(file, 12).ok_or_else(|| bad("short header"))?);
    let mut smpte_rate = 0;
    if division & 0x8000 != 0 {
        if !fixed {
            // Makebook keeps a stale division in this case.
            return Err(Error::Unsupported("MIDI files with SMPTE time division (without fixes)".into()));
        }
        // Frames a second (as a negative byte; 29 means 29.97) times ticks
        // a frame.
        let fps = (-i32::from((division >> 8) as u8 as i8)).max(1) as u32;
        smpte_rate = fps * (division & 0xFF).max(1);
    }
    if division == 0 {
        return Err(bad("division of 0"));
    }
    let mut c = Converter {
        file,
        tracks: Vec::new(),
        out: Vec::new(),
        capacity: 2 * file.len(),
        division,
        tempo: 500_000,
        ticks: 0,
        frames: 0,
        last_status: 0,
        channel_use: [0; 16],
        sounding: vec![false; 16 * 256],
        fixed,
        smpte_rate,
    };
    if fixed {
        // The first tick is tick 0: the loop counts it before it is due.
        c.ticks = u32::MAX;
    }
    let mut p = 8usize.wrapping_add(header_len);
    for _ in 0..chunks {
        let tag = file.get(p..p + 4).ok_or_else(|| bad("missing track"))?;
        let len = be32(file, p + 4).ok_or_else(|| bad("missing track"))? as usize;
        let start = p + 8;
        if tag == b"MTrk" {
            if c.tracks.len() == MAX_TRACKS {
                return Err(Error::Unsupported(format!("MIDI files with more than {MAX_TRACKS} tracks")));
            }
            c.tracks.push(Track { start, len, pos: 0, delay: 0, active: true, kind: 0, channel: 0 });
            let t = c.tracks.len() - 1;
            c.tracks[t].delay = c.varlen(t)?;
        }
        p = start.wrapping_add(len);
    }
    if c.tracks.is_empty() {
        return Err(bad("no tracks"));
    }
    for b in [b"MThd" as &[u8], &[0, 0, 0, 6, 0, 0, 0, 1, 0, 30], b"MTrk", &[0; 4]] {
        for &x in b {
            c.put(x);
        }
    }

    while c.tracks.iter().any(|t| t.active) {
        c.ticks = c.ticks.wrapping_add(1);
        for t in 0..c.tracks.len() {
            if c.tracks[t].active {
                let due = c.tracks[t].delay == 0;
                c.tracks[t].delay = c.tracks[t].delay.wrapping_sub(1);
                if due {
                    c.process(t)?;
                }
            }
        }
    }
    c.out.extend([0x00, 0xFF, 0x2F, 0x00]);
    let track_len = (c.out.len() - HEADER_LEN) as u32;
    c.out[18..22].copy_from_slice(&track_len.to_be_bytes());

    let mut percussion = 9;
    if fixed {
        if c.channel_use[15] == 1 && c.channel_use[9] != 1 {
            percussion = 15;
        }
        return Ok(Song { percussion, midi: c.out });
    }
    if c.channel_use[15] == 1 {
        percussion = 15;
    }
    if c.channel_use[9] == 1 {
        percussion = 9;
    }
    Ok(Song { percussion, midi: c.out })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn smf(format: u16, division: u16, tracks: &[&[u8]]) -> Vec<u8> {
        let mut f = b"MThd\0\0\0\x06".to_vec();
        f.extend(format.to_be_bytes());
        f.extend((tracks.len() as u16).to_be_bytes());
        f.extend(division.to_be_bytes());
        for t in tracks {
            f.extend(b"MTrk");
            f.extend((t.len() as u32).to_be_bytes());
            f.extend(*t);
        }
        f
    }

    fn body(song: &Song) -> &[u8] {
        &song.midi[HEADER_LEN..]
    }

    #[test]
    fn retimes_to_frames_and_filters() {
        // 120 bpm, 480 ticks a beat: a beat is 30 frames.
        let t: &[u8] = &[
            0x00, 0xC0, 0x05, // program
            0x00, 0xB0, 0x0A, 0x40, // pan: dropped
            0x00, 0x90, 60, 100, // note on
            0x83, 0x60, 0x80, 60, 0, // note off a beat later
            0x00, 0xFF, 0x2F, 0x00,
        ];
        let s = convert(&smf(0, 480, &[t])).unwrap();
        assert_eq!(&s.midi[..14], b"MThd\0\0\0\x06\0\0\0\x01\0\x1e");
        // The first event is a tick late (Makebook counts from tick 1).
        assert_eq!(body(&s), &[0, 0xC0, 5, 0, 0x90, 60, 100, 30, 0x80, 60, 0, 0, 0xFF, 0x2F, 0][..]);
        assert_eq!(s.percussion, 9);
        assert_eq!(u32::from_be_bytes(s.midi[18..22].try_into().unwrap()) as usize, s.midi.len() - HEADER_LEN);
    }

    #[test]
    fn merges_tracks_and_drops_repeated_notes() {
        let a: &[u8] = &[0x00, 0x90, 60, 100, 0x00, 0xFF, 0x2F, 0x00];
        let b: &[u8] = &[0x00, 0x90, 60, 90, 0x00, 0x91, 62, 90, 0x00, 0xFF, 0x2F, 0x00];
        let s = convert(&smf(1, 480, &[a, b])).unwrap();
        // The second note on for 60 on channel 1 is dropped.
        assert_eq!(body(&s), &[0, 0x90, 60, 100, 0, 0x91, 62, 90, 0, 0xFF, 0x2F, 0][..]);
    }

    #[test]
    fn copies_makebooks_varlen_and_tempo_quirks() {
        // Tempo 0x0F4240 (1 s a beat) is read as 0x0F0F0F; at division 1, a
        // tick is then 0x0F0F0F/16·30/122 = 15,167 / 256 frames.
        let t: &[u8] = &[0x00, 0xFF, 0x51, 0x03, 0x0F, 0x42, 0x40, 0x00, 0x90, 60, 1, 0x01, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00];
        let s = convert(&smf(0, 1, &[t])).unwrap();
        // First event after 1 tick: 59 frames; then another 59 (with the
        // remainder carried).
        assert_eq!(body(&s)[..4], [59, 0x90, 60, 1]);
        assert_eq!(body(&s)[4..8], [59, 0x80, 60, 0]);
        // 255 ticks at 30 a beat: 255·31250·30/3660 = 65,317 → 255 frames,
        // after a first event 1 frame late.
        let t: &[u8] = &[0x00, 0x90, 60, 1, 0x81, 0x7F, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00];
        let s = convert(&smf(0, 30, &[t])).unwrap();
        assert_eq!(body(&s)[..6], [1, 0x90, 60, 1, 0x81, 0x7F]);
        // 547 ticks at 1 a beat are 16,419 frames (0x4023): the zero middle
        // group is left out, giving `81 23`.
        let t: &[u8] = &[0x00, 0x90, 60, 1, 0x84, 0x23, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00];
        let s = convert(&smf(0, 1, &[t])).unwrap();
        assert_eq!(body(&s)[..6], [30, 0x90, 60, 1, 0x81, 0x23]);
        // The tick product wraps at 32 bits: 4,600 ticks at 30 a beat
        // (76.7 s) come out as 0.3 s.
        let t: &[u8] = &[0x00, 0x90, 60, 1, 0xA3, 0x78, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00];
        let s = convert(&smf(0, 30, &[t])).unwrap();
        let expect = (31_250u32.wrapping_mul(4_600).wrapping_mul(30) / 3_660) >> 8;
        assert_eq!(body(&s)[4..5], [expect as u8]);
    }

    #[test]
    fn copies_makebooks_sysex_quirks() {
        // F0 skips from the track's start (00 C0), so reading goes on two
        // bytes later, at 7F: a delay of 127 ticks. The data bytes 09 and 01
        // under the running status F0 are no events, so they are read as
        // delays too: 127 + 9 + 1 = 137 ticks (137 frames at 30 a beat).
        let t: &[u8] = &[
            0x00, 0xC0, 0x13, //
            0x00, 0xF0, 0x05, 0x7E, 0x7F, 0x09, 0x01, 0xF7, //
            0x00, 0x90, 0x43, 0x64, //
            0x00, 0xFF, 0x2F, 0x00,
        ];
        let s = convert(&smf(0, 30, &[t])).unwrap();
        assert_eq!(body(&s)[..8], [1, 0xC0, 0x13, 0x81, 0x09, 0x90, 0x43, 0x64]);
    }

    #[test]
    fn guesses_percussion_channel() {
        let t: &[u8] = &[0x00, 0x9F, 40, 100, 0x00, 0xFF, 0x2F, 0x00];
        assert_eq!(convert(&smf(0, 96, &[t])).unwrap().percussion, 15);
        let t: &[u8] = &[0x00, 0xCF, 1, 0x00, 0x9F, 40, 100, 0x00, 0xFF, 0x2F, 0x00];
        assert_eq!(convert(&smf(0, 96, &[t])).unwrap().percussion, 9);
    }

    fn fixed(f: &[u8]) -> Song {
        convert_with(f, Conversion::Fixed).unwrap()
    }

    /// Frames for `ticks` at `tempo` µs a beat and `division` ticks a
    /// beat, in GBA frames (59.73 a second), rounded down.
    fn gba_frames(ticks: u64, tempo: u64, division: u64) -> u64 {
        ticks * tempo * 16_777_216 / (division * 1_000_000 * 280_896)
    }

    #[test]
    fn fixed_reads_tempo_whole_and_times_in_gba_frames() {
        // 1 s a beat at 1 tick a beat; the first event on time.
        let t: &[u8] = &[0x00, 0xFF, 0x51, 0x03, 0x0F, 0x42, 0x40, 0x00, 0x90, 60, 1, 0x01, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00];
        let s = fixed(&smf(0, 1, &[t]));
        assert_eq!(body(&s)[..4], [0, 0x90, 60, 1]);
        assert_eq!(body(&s)[4], gba_frames(1, 1_000_000, 1) as u8); // 59
        // 4,600 ticks at 30 a beat don't wrap: 76.7 s, 4,580 frames, as a
        // full two-byte delta time.
        let t: &[u8] = &[0x00, 0x90, 60, 1, 0xA3, 0x78, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00];
        let s = fixed(&smf(0, 30, &[t]));
        let f = gba_frames(4_600, 500_000, 30);
        assert_eq!(body(&s)[4..6], [0x80 | (f >> 7) as u8, (f & 0x7F) as u8]);
        // 550 beats (16,425 frames) need three groups, the middle one zero.
        let t: &[u8] = &[0x00, 0x90, 60, 1, 0x84, 0x26, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00];
        let s = fixed(&smf(0, 1, &[t]));
        let f = gba_frames(550, 500_000, 1);
        assert!(f >= 1 << 14);
        assert_eq!(body(&s)[4..7], [0x80 | (f >> 14) as u8, 0x80 | (f >> 7 & 0x7F) as u8, (f & 0x7F) as u8]);
    }

    #[test]
    fn fixed_skips_sysex_by_its_length() {
        let t: &[u8] = &[
            0x00, 0xC0, 0x13, //
            0x00, 0xF0, 0x05, 0x7E, 0x7F, 0x09, 0x01, 0xF7, //
            0x00, 0x90, 0x43, 0x64, //
            0x1E, 0x43, 0x00, // running status after the SysEx
            0x00, 0xFF, 0x2F, 0x00,
        ];
        let s = fixed(&smf(0, 30, &[t]));
        // Half a second is 29.86 GBA frames.
        assert_eq!(body(&s)[..10], [0, 0xC0, 0x13, 0, 0x90, 0x43, 0x64, 29, 0x43, 0]);
    }

    #[test]
    fn fixed_accepts_tracks_without_an_end_and_smpte_time() {
        let t: &[u8] = &[0x00, 0x90, 60, 100, 0x60, 0x80, 60, 0];
        let s = fixed(&smf(0, 96, &[t]));
        assert_eq!(body(&s)[..4], [0, 0x90, 60, 100]);
        assert!(body(&s).ends_with(&[0, 0xFF, 0x2F, 0]));
        // 25 frames a second, 40 ticks a frame: 1,000 ticks a second.
        let t: &[u8] = &[0x00, 0x90, 60, 100, 0x87, 0x68, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00];
        let s = fixed(&smf(0, 0xE728, &[t]));
        assert_eq!(body(&s)[4], 59, "1 s is 59 frames");
        assert!(convert(&smf(0, 0xE728, &[t])).is_err(), "Makebook's conversion doesn't take it");
    }

    #[test]
    fn fixed_guesses_drums_from_channel_messages() {
        // A SysEx status (F9 has low nibble 9) doesn't count as channel 10.
        let t: &[u8] = &[0x00, 0x9F, 40, 100, 0x00, 0xF0, 0x01, 0xF7, 0x00, 0xFF, 0x2F, 0x00];
        assert_eq!(fixed(&smf(0, 96, &[t])).percussion, 15);
    }

    #[test]
    fn rejects_bad_files() {
        assert!(convert(b"RIFF").is_err());
        let t: &[u8] = &[0x00, 0x90, 60]; // ends inside an event
        assert!(convert(&smf(0, 96, &[t])).is_err());
    }
}
