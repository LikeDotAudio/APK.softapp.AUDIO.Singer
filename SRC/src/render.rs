// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! The band, rendered offline: the whole song to a buffer, then a WAV. Nothing
//! here has a deadline, so nothing here cuts a corner to meet one.
//!
//! THE VOICE is a formant synthesizer: a glottal pulse through five resonators
//! in series (the vocal tract), noise through a band for the consonants. Every
//! phoneme is only a set of targets the resonators glide to, which is what
//! makes it legato. It is not a recording of anybody: it sounds like a machine
//! singing, which on a test bench is the right thing for it to sound like.
use std::f64::consts::PI;

use crate::compose::{Rng, Song, harmony_lines};
use crate::phoneme::Ph::{self, *};
use crate::phoneme::Syllable;
use crate::settings::Settings;

pub const SAMPLE_RATE: u32 = 32000;
const SR: f64 = SAMPLE_RATE as f64;
const BLOCK: usize = 32;
const TAIL_S: f64 = 1.6;
/// Calibrated by ear's proxy: an /s/ a third of its vowel (speech is about that), measured by the test below.
const NOISE_GAIN: f64 = 0.5;

fn midi_hz(m: f64) -> f64 {
    440.0 * 2f64.powf((m - 69.0) / 12.0)
}

/// The three formants of a sound, and for a diphthong where they end.
fn formants(p: Ph) -> ([f64; 3], Option<[f64; 3]>) {
    match p {
        AA => ([730.0, 1090.0, 2440.0], None),
        AE => ([660.0, 1720.0, 2410.0], None),
        AH => ([640.0, 1190.0, 2390.0], None),
        AO => ([570.0, 840.0, 2410.0], None),
        EH => ([530.0, 1840.0, 2480.0], None),
        ER => ([490.0, 1350.0, 1690.0], None),
        IH => ([390.0, 1990.0, 2550.0], None),
        IY => ([270.0, 2290.0, 3010.0], None),
        UH => ([440.0, 1020.0, 2240.0], None),
        UW => ([300.0, 870.0, 2240.0], None),
        OW => ([450.0, 900.0, 2300.0], Some([350.0, 800.0, 2250.0])),
        AY => ([730.0, 1090.0, 2440.0], Some([300.0, 2200.0, 2800.0])),
        EY => ([480.0, 1900.0, 2500.0], Some([300.0, 2250.0, 2900.0])),
        AW => ([730.0, 1090.0, 2440.0], Some([350.0, 850.0, 2250.0])),
        OY => ([570.0, 840.0, 2410.0], Some([300.0, 2200.0, 2800.0])),
        M => ([250.0, 1100.0, 2200.0], None),
        N => ([250.0, 1700.0, 2600.0], None),
        NG => ([250.0, 2000.0, 2600.0], None),
        L => ([360.0, 1100.0, 2700.0], None),
        R => ([350.0, 1200.0, 1500.0], None),
        W => ([300.0, 650.0, 2200.0], None),
        Y => ([270.0, 2200.0, 3000.0], None),
        F | V => ([300.0, 1000.0, 2300.0], None),
        TH | DH => ([300.0, 1400.0, 2500.0], None),
        S | Z => ([300.0, 1700.0, 2500.0], None),
        SH | ZH => ([300.0, 1800.0, 2500.0], None),
        P | B => ([300.0, 900.0, 2200.0], None),
        T | D => ([300.0, 1700.0, 2600.0], None),
        K | G => ([300.0, 1900.0, 2400.0], None),
        HH => ([500.0, 1500.0, 2500.0], None),
    }
}

/// How a consonant makes its noise: voice level, noise level, noise centre.
fn excitation(p: Ph) -> (f64, f64, f64) {
    match p {
        M | N | NG => (0.55, 0.0, 0.0),
        L | R | W | Y => (0.75, 0.0, 0.0),
        F => (0.0, 0.22, 6000.0),
        V => (0.35, 0.12, 6000.0),
        TH => (0.0, 0.14, 7500.0),
        DH => (0.40, 0.07, 6500.0),
        S => (0.0, 0.42, 7500.0),
        Z => (0.35, 0.25, 7000.0),
        SH => (0.0, 0.42, 3300.0),
        ZH => (0.35, 0.25, 3300.0),
        HH => (0.0, 0.0, 0.0),
        _ => (1.0, 0.0, 0.0),
    }
}

fn is_stop(p: Ph) -> Option<(f64, bool)> {
    match p {
        P => Some((1400.0, false)),
        B => Some((1100.0, true)),
        T => Some((4500.0, false)),
        D => Some((3800.0, true)),
        K => Some((2400.0, false)),
        G => Some((2000.0, true)),
        _ => None,
    }
}

fn duration_s(p: Ph) -> f64 {
    if is_stop(p).is_some() {
        0.075
    } else {
        match p {
            F | V | TH | DH | S | Z | SH | ZH => 0.085,
            HH => 0.055,
            _ => 0.07,
        }
    }
}

#[derive(Clone, Copy)]
struct Segment {
    start: f64,
    end: f64,
    sound: Ph,
    /// The vowel of this syllable: a stop or an /h/ wears its shape.
    colour: Ph,
    midi: f64,
    note_start: f64,
}

/// One sung pitch: when, what, and the syllable it carries.
pub struct Sung<'a> {
    pub t0: f64,
    pub t1: f64,
    pub midi: f64,
    pub syllable: Option<&'a Syllable>,
    pub vowel: Ph,
}

/// Lay the sounds on the clock. The vowel lands ON the beat, as a singer does
/// it, so the opening consonants borrow from the time before; the closing ones
/// come out of the note's own end.
fn timeline(line: &[Sung]) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    for sung in line {
        let (onset, coda, vowel): (&[Ph], &[Ph], Ph) = match sung.syllable {
            Some(s) => (&s.onset, &s.coda, s.nucleus),
            None => (&[], &[], sung.vowel),
        };
        let length = sung.t1 - sung.t0;
        // A short note keeps its vowel: consonants shrink before it does.
        let want_coda: f64 = coda.iter().map(|p| duration_s(*p)).sum();
        let coda_s = want_coda.min(length * 0.4);
        let coda_scale = if want_coda > 0.0 { coda_s / want_coda } else { 1.0 };
        let want_onset: f64 = onset.iter().map(|p| duration_s(*p)).sum();
        let onset_s = want_onset.min(length * 0.5).min(0.2);
        let onset_scale = if want_onset > 0.0 { onset_s / want_onset } else { 1.0 };
        let onset_start = (sung.t0 - onset_s).max(0.0);
        // Make room: the note before gives up its tail.
        while let Some(last) = out.last_mut() {
            if last.end > onset_start && last.start >= onset_start {
                out.pop();
            } else {
                if last.end > onset_start {
                    last.end = onset_start;
                }
                break;
            }
        }
        let mut t = onset_start;
        let seg = |sound: Ph, start: f64, end: f64| Segment { start, end, sound, colour: vowel, midi: sung.midi, note_start: sung.t0 };
        for p in onset {
            let d = duration_s(*p) * onset_scale;
            out.push(seg(*p, t, t + d));
            t += d;
        }
        let vowel_end = sung.t1 - coda_s;
        out.push(seg(vowel, t, vowel_end));
        t = vowel_end;
        for p in coda {
            let d = duration_s(*p) * coda_scale;
            out.push(seg(*p, t, t + d));
            t += d;
        }
    }
    out
}

/// A two-pole resonator (Klatt): gain 1 at DC, a peak at `f`.
#[derive(Default, Clone, Copy)]
struct Resonator {
    a: f64,
    b: f64,
    c: f64,
    y1: f64,
    y2: f64,
}

impl Resonator {
    fn tune(&mut self, f: f64, bw: f64) {
        let f = f.min(SR * 0.45);
        let r = (-PI * bw / SR).exp();
        self.c = -r * r;
        self.b = 2.0 * r * (2.0 * PI * f / SR).cos();
        self.a = 1.0 - self.b - self.c;
    }
    fn tick(&mut self, x: f64) -> f64 {
        let y = self.a * x + self.b * self.y1 + self.c * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// Who is singing a line.
#[derive(Clone, Copy)]
pub struct Singer {
    /// Formant scale: 1 is the table, below is a bigger tract.
    pub tract: f64,
    pub vibrato: f64,
    pub breath: f64,
    pub detune_cents: f64,
    /// How quickly the voice speaks, in seconds; a choir swells.
    pub attack: f64,
    pub seed: u64,
    pub target_rms: f64,
}

/// One singer, one line, the whole song long.
pub fn sing(line: &[Sung], singer: Singer, seconds: f64) -> Vec<f32> {
    let n = (seconds * SR) as usize;
    let mut out = vec![0f32; n];
    let segments = timeline(line);
    if segments.is_empty() {
        return out;
    }
    let mut rng = Rng::new(singer.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut tract = [Resonator::default(); 5];
    let mut hiss = Resonator::default();
    let mut f = {
        let (a, _) = formants(segments[0].colour);
        [a[0], a[1], a[2]]
    };
    let (mut voice_amp, mut noise_amp, mut breath_gate) = (0.0f64, 0.0f64, 0.0f64);
    let (mut noise_centre, mut pitch) = (5000.0f64, segments[0].midi);
    let mut phase = 0.0f64;
    let (mut last_pulse, mut dc_x, mut dc_y) = (0.0f64, 0.0f64, 0.0f64);
    let mut wander = 0.0f64;
    let vibrato_rate = 5.3 + rng.bipolar() * 0.4;
    let mut vibrato_phase = rng.bipolar() * PI;
    let (mut targets_voice, mut targets_noise, mut targets_breath) = (0.0, 0.0, 0.0);
    let mut note_age = 0.0;
    let mut note_midi = segments[0].midi;

    let amp_rise = (-1.0 / (singer.attack.max(0.002) * SR)).exp();
    let noise_rise = (-1.0 / (0.003 * SR)).exp();
    let glide = (-(BLOCK as f64) / (0.018 * SR)).exp();
    let glide_pitch = (-1.0 / (0.035 * SR)).exp();

    let mut index = 0;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f64 / SR;
        if i % BLOCK == 0 {
            while index + 1 < segments.len() && segments[index].end <= t {
                index += 1;
            }
            let seg = segments[index];
            let inside = t >= seg.start && t < seg.end;
            let p = if seg.end > seg.start { (t - seg.start) / (seg.end - seg.start) } else { 0.0 };
            (targets_voice, targets_noise, targets_breath) = (0.0, 0.0, 0.0);
            let mut shape = seg.sound;
            if inside {
                if let Some((centre, voiced)) = is_stop(seg.sound) {
                    // Closed, then the release: the burst is the last quarter.
                    shape = seg.colour;
                    targets_voice = if voiced && p < 0.75 { 0.12 } else { 0.0 };
                    if p >= 0.75 {
                        targets_noise = if voiced { 0.25 } else { 0.42 };
                        noise_centre = centre;
                    }
                } else if seg.sound == HH {
                    shape = seg.colour;
                    targets_breath = 0.6;
                } else {
                    let (v, nz, centre) = excitation(seg.sound);
                    targets_voice = v;
                    targets_noise = nz;
                    if nz > 0.0 {
                        noise_centre = centre;
                    }
                }
                note_midi = seg.midi;
                note_age = t - seg.note_start;
            }
            let (from, to) = formants(shape);
            let wanted = match to {
                Some(end) if p > 0.45 => {
                    let k = ((p - 0.45) / 0.55).min(1.0);
                    [from[0] + (end[0] - from[0]) * k, from[1] + (end[1] - from[1]) * k, from[2] + (end[2] - from[2]) * k]
                }
                _ => from,
            };
            for (cur, want) in f.iter_mut().zip(wanted) {
                *cur = want * singer.tract + (*cur - want * singer.tract) * glide;
            }
            // Sopranos open the jaw: the first formant is never below the note.
            let hz_now = midi_hz(pitch);
            tract[0].tune(f[0].max(hz_now * 1.05), 90.0);
            tract[1].tune(f[1], 110.0);
            tract[2].tune(f[2], 170.0);
            tract[3].tune(3500.0 * singer.tract, 250.0);
            tract[4].tune(4500.0 * singer.tract, 300.0);
            hiss.tune(noise_centre, noise_centre * 0.45);
            wander = wander * 0.995 + rng.bipolar() * 0.05;
        }
        voice_amp = targets_voice + (voice_amp - targets_voice) * amp_rise;
        noise_amp = targets_noise + (noise_amp - targets_noise) * noise_rise;
        breath_gate = targets_breath + (breath_gate - targets_breath) * noise_rise;
        pitch = note_midi + (pitch - note_midi) * glide_pitch;

        // Vibrato arrives once a note has been held a moment, as a singer's does.
        let held = ((note_age - 0.18) / 0.3).clamp(0.0, 1.0);
        vibrato_phase += 2.0 * PI * vibrato_rate / SR;
        let cents = singer.vibrato * 70.0 * held * vibrato_phase.sin() + wander * 6.0 + singer.detune_cents;
        let hz = midi_hz(pitch + cents / 100.0);
        phase += hz / SR;
        if phase >= 1.0 {
            phase -= 1.0;
        }
        // The Rosenberg pulse, opening then closing; what radiates is its slope.
        const OPEN: f64 = 0.42;
        const CLOSE: f64 = 0.16;
        let pulse = if phase < OPEN {
            0.5 * (1.0 - (PI * phase / OPEN).cos())
        } else if phase < OPEN + CLOSE {
            (PI * 0.5 * (phase - OPEN) / CLOSE).cos()
        } else {
            0.0
        };
        let slope = (pulse - last_pulse) * (SR / hz) * 0.05;
        last_pulse = pulse;
        let noise = rng.bipolar();
        let air = noise * (singer.breath * (0.25 + pulse) * voice_amp * 0.7 + breath_gate * 0.5);
        let mut x = slope * voice_amp + air;
        for r in tract.iter_mut().rev() {
            x = r.tick(x);
        }
        let y = x + hiss.tick(noise) * noise_amp * NOISE_GAIN;
        // DC out: the resonators' unity at 0 Hz would otherwise keep the pulse's offset.
        dc_y = y - dc_x + 0.995 * dc_y;
        dc_x = y;
        *sample = dc_y as f32;
    }
    level_to(&mut out, singer.target_rms);
    out
}

fn level_to(buffer: &mut [f32], target_rms: f64) {
    let sum: f64 = buffer.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
    let active = buffer.iter().filter(|s| s.abs() > 1e-5).count().max(1);
    let rms = (sum / active as f64).sqrt();
    if rms > 1e-9 {
        let gain = (target_rms / rms) as f32;
        for s in buffer.iter_mut() {
            *s *= gain;
        }
    }
}

/// The bed: a filtered pad on the chord's root and fifth, and, with Motion up, a
/// plucked arpeggio walking the chord in eighths.
fn background(song: &Song, s: &Settings, seconds: f64) -> Vec<f32> {
    let n = (seconds * SR) as usize;
    let mut out = vec![0f32; n];
    let beat = song.beat_s();
    let motion = s.frac("bg_motion");
    let bright = s.frac("bg_bright");
    let cutoff = 250.0 + bright * bright * 3500.0;
    let alpha = 1.0 - (-2.0 * PI * cutoff / SR).exp();
    let (mut low1, mut low2) = (0.0f64, 0.0f64);
    let mut phases = [0.0f64; 4];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f64 / SR;
        let at = t / beat;
        let Some(span) = song.chords.iter().find(|c| at >= c.start && at < c.start + c.beats).or(song.chords.last()) else { break };
        let root = crate::harmony::octave_near(span.chord.root_pc(), song.scale.root - 12);
        let fifth = root + 7;
        let freqs = [midi_hz(f64::from(root)), midi_hz(f64::from(root) + 0.07), midi_hz(f64::from(fifth)), midi_hz(f64::from(fifth) - 0.06)];
        let mut x = 0.0;
        for (p, hz) in phases.iter_mut().zip(freqs) {
            *p = (*p + hz / SR).fract();
            x += *p * 2.0 - 1.0;
        }
        // Each chord swells in and out, so the changes breathe.
        let into = (at - span.start) * beat;
        let left = (span.start + span.beats - at) * beat;
        let swell = (into / 0.25).min(1.0) * (left / 0.25).min(1.0);
        let pad = x * 0.2 * swell * (1.0 - motion * 0.45);
        low1 += alpha * (pad - low1);
        low2 += alpha * (low1 - low2);
        *sample = low2 as f32;
    }
    if motion > 0.02 {
        // Eighths of the chord's tones, up and over, decaying like a plucked string.
        let tail = (0.12 + motion * 0.25) * SR;
        let mut k = 0usize;
        let mut at = 0.0;
        while at < song.total_beats {
            let span = song.chords.iter().find(|c| at >= c.start && at < c.start + c.beats);
            if let Some(span) = span {
                let tones = span.chord.tones(&[0, 2, 4, 0]);
                let pc = tones[k % tones.len()];
                let midi = crate::harmony::octave_near(pc, song.scale.root) + if k % tones.len() == 3 { 12 } else { 0 };
                let hz = midi_hz(f64::from(midi));
                let start = (at * beat * SR) as usize;
                let stop = (start + (tail * 4.0) as usize).min(n);
                let accent = if k.is_multiple_of(4) { 1.0 } else { 0.7 };
                for (offset, slot) in out[start..stop].iter_mut().enumerate() {
                    let age = offset as f64;
                    let env = (-age / tail).exp() * (age / 40.0).min(1.0);
                    let w = 2.0 * PI * hz * age / SR;
                    let tone = w.sin() + (0.2 + bright * 0.5) * (2.0 * w).sin() + bright * 0.25 * (3.0 * w).sin();
                    *slot += (tone * env * 0.16 * motion.sqrt() * accent) as f32;
                }
            }
            at += 0.5;
            k += 1;
        }
    }
    level_to(&mut out, 0.1);
    out
}

/// A small room: four damped combs into two allpasses, a channel apart.
fn reverb(input: &[f32], side: usize) -> Vec<f32> {
    let base = [951usize, 1187, 1315, 1399];
    let mut combs: Vec<(Vec<f64>, usize, f64)> = base.iter().map(|d| (vec![0.0; d + side], 0, 0.0)).collect();
    let mut allpass: Vec<(Vec<f64>, usize)> = [160usize, 54].iter().map(|d| (vec![0.0; d + side / 3], 0)).collect();
    let mut out = vec![0f32; input.len()];
    for (x, o) in input.iter().zip(out.iter_mut()) {
        let mut y = 0.0;
        for (buf, pos, damp) in combs.iter_mut() {
            let v = buf[*pos];
            *damp = v * 0.72 + *damp * 0.28;
            buf[*pos] = f64::from(*x) + *damp * 0.8;
            *pos = (*pos + 1) % buf.len();
            y += v;
        }
        y *= 0.25;
        for (buf, pos) in allpass.iter_mut() {
            let v = buf[*pos];
            let w = y + v * 0.5;
            buf[*pos] = w;
            *pos = (*pos + 1) % buf.len();
            y = v - w * 0.5;
        }
        *o = y as f32;
    }
    out
}

struct Mix {
    left: Vec<f32>,
    right: Vec<f32>,
}

impl Mix {
    fn add(&mut self, track: &[f32], level: f64, pan: f64) {
        let angle = (pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
        let (l, r) = ((level * angle.cos()) as f32, (level * angle.sin()) as f32);
        for (i, x) in track.iter().enumerate() {
            self.left[i] += x * l;
            self.right[i] += x * r;
        }
    }
}

/// The lead's line, re-pitched for a part: same words, same clock.
fn lines_of<'a>(song: &'a Song, pitches: Option<&[i32]>, late_s: f64) -> Vec<Sung<'a>> {
    let beat = song.beat_s();
    song.notes
        .iter()
        .enumerate()
        .map(|(i, n)| Sung {
            t0: n.start * beat + late_s,
            t1: (n.start + n.beats) * beat + late_s,
            midi: f64::from(pitches.map_or(n.midi, |p| p[i])),
            syllable: if n.held { None } else { song.syllables.get(n.syllable) },
            vowel: song.syllables.get(n.syllable).map_or(AH, |s| s.nucleus),
        })
        .collect()
}

fn tract_of(s: &Settings) -> f64 {
    2f64.powf(s.get("size") / 100.0 * 0.35)
}

/// The whole song as a stereo buffer, peak-normalized to the master fader.
pub fn render(song: &Song, s: &Settings) -> (Vec<f32>, Vec<f32>) {
    let seconds = song.seconds() + TAIL_S;
    let n = (seconds * SR) as usize;
    let mut mix = Mix { left: vec![0.0; n], right: vec![0.0; n] };
    let mut send = vec![0f32; n];
    let mut add = |mix: &mut Mix, track: &[f32], level: f64, pan: f64, wet: f64| {
        mix.add(track, level, pan);
        for (o, x) in send.iter_mut().zip(track) {
            *o += x * (level * wet) as f32;
        }
    };
    let beat = song.beat_s();
    let tract = tract_of(s);
    let spread = s.frac("harmony_spread");
    let (vibrato, breath) = (s.frac("vibrato"), s.frac("breath"));

    let voice_level = s.frac("voice_level");
    if voice_level > 0.0 && !song.notes.is_empty() {
        let lead = Singer { tract, vibrato, breath, detune_cents: 0.0, attack: 0.012, seed: 1, target_rms: 0.16 };
        add(&mut mix, &sing(&lines_of(song, None, 0.0), lead, seconds), voice_level, 0.0, 1.0);
    }

    let harmony_level = s.frac("harmony_level");
    if harmony_level > 0.0 && !song.notes.is_empty() {
        let voices = s.get("harmony_voices").round() as usize;
        for (k, pitches) in harmony_lines(song, s.harmony(), voices).iter().enumerate() {
            // Alternate sides, the further parts wider; each a touch late and unlike.
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let pan = side * spread * (0.45 + 0.2 * (k / 2) as f64);
            let late = 0.004 + 0.012 * spread * (k as f64 + 1.0) / 2.0;
            let singer = Singer {
                tract: tract * (1.0 + side * 0.035 * spread * (k as f64 + 1.0)),
                vibrato: vibrato * 0.8,
                breath: breath * 1.1,
                detune_cents: side * 5.0 * spread,
                attack: 0.018,
                seed: 11 + k as u64,
                target_rms: 0.12,
            };
            add(&mut mix, &sing(&lines_of(song, Some(pitches), late), singer, seconds), harmony_level, pan, 1.2);
        }
    }

    let chord_level = s.frac("chord_level");
    if chord_level > 0.0 {
        let rich = s.frac("chord_rich");
        let engine = s.harmony();
        let mut held: Vec<i32> = Vec::new();
        let mut voicings: Vec<Vec<i32>> = Vec::with_capacity(song.chords.len());
        for span in &song.chords {
            held = engine.voicing(&span.chord, &song.scale, rich, &held);
            voicings.push(held.clone());
        }
        let parts = voicings.iter().map(Vec::len).max().unwrap_or(0);
        for k in 0..parts {
            let line: Vec<Sung> = song
                .chords
                .iter()
                .zip(&voicings)
                .filter_map(|(span, v)| {
                    let midi = v.get(k).or(v.last())?;
                    Some(Sung { t0: span.start * beat, t1: (span.start + span.beats) * beat, midi: f64::from(*midi), syllable: None, vowel: UW })
                })
                .collect();
            let side = (k as f64 - (parts as f64 - 1.0) / 2.0) / (parts as f64).max(1.0);
            let singer = Singer { tract: tract * (1.0 + side * 0.03), vibrato: vibrato * 0.35, breath: (breath + 0.12).min(1.0), detune_cents: side * 6.0, attack: 0.09, seed: 31 + k as u64, target_rms: 0.09 };
            add(&mut mix, &sing(&line, singer, seconds), chord_level, side * 1.1, 1.6);
        }
    }

    let bg_level = s.frac("bg_level");
    if bg_level > 0.0 {
        add(&mut mix, &background(song, s, seconds), bg_level, 0.0, 0.5);
    }

    let wet = s.frac("reverb");
    if wet > 0.0 {
        let (l, r) = (reverb(&send, 0), reverb(&send, 23));
        for i in 0..n {
            mix.left[i] += l[i] * wet as f32 * 1.4;
            mix.right[i] += r[i] * wet as f32 * 1.4;
        }
    }

    // Peak-normalize: however the faders stand the song reaches the master
    // level and cannot clip. Master 0 is silence, by the same arithmetic.
    let peak = mix.left.iter().chain(&mix.right).fold(0f32, |m, x| m.max(x.abs()));
    if peak > 1e-6 {
        let gain = (s.frac("master") as f32) * 0.97 / peak;
        let fade = (0.08 * SR) as usize;
        for i in 0..n {
            let end = if n - i < fade { (n - i) as f32 / fade as f32 } else { 1.0 };
            mix.left[i] *= gain * end;
            mix.right[i] *= gain * end;
        }
    }
    (mix.left, mix.right)
}

/// 16-bit stereo PCM: a format every browser and every Cast device plays.
pub fn wav(left: &[f32], right: &[f32]) -> Vec<u8> {
    let frames = left.len().min(right.len());
    let data = (frames * 4) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for i in 0..frames {
        for x in [left[i], right[i]] {
            out.extend_from_slice(&((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
    }
    out
}

pub fn render_wav(song: &Song, s: &Settings) -> Vec<u8> {
    let (l, r) = render(song, s);
    wav(&l, &r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compose::{Mood, compose};
    use crate::harmony::Engine;
    use serde_json::json;

    fn settings(set: serde_json::Value) -> Settings {
        let mut s = Settings::default();
        s.apply(&set).unwrap();
        s
    }

    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|s| f64::from(*s) * f64::from(*s)).sum::<f64>() / x.len().max(1) as f64).sqrt()
    }

    fn singer() -> Singer {
        Singer { tract: 1.0, vibrato: 0.0, breath: 0.0, detune_cents: 0.0, attack: 0.01, seed: 7, target_rms: 0.15 }
    }

    fn held(vowel: Ph, midi: f64) -> Vec<f32> {
        sing(&[Sung { t0: 0.1, t1: 1.1, midi, syllable: None, vowel }], singer(), 1.3)
    }

    /// The pitch of a stretch of audio by autocorrelation, in Hz.
    fn pitch_of(x: &[f32]) -> f64 {
        let (lo, hi) = ((SR / 800.0) as usize, (SR / 60.0) as usize);
        let mut best = (0, f64::MIN);
        for lag in lo..hi {
            let c: f64 = x.iter().zip(&x[lag..]).map(|(a, b)| f64::from(*a) * f64::from(*b)).sum::<f64>() / (x.len() - lag) as f64;
            if c > best.1 * 1.02 {
                best = (lag, c);
            }
        }
        SR / best.0 as f64
    }

    /// Power near one frequency (Goertzel).
    fn power_at(x: &[f32], hz: f64) -> f64 {
        let w = 2.0 * PI * hz / SR;
        let (mut a, mut b) = (0.0f64, 0.0f64);
        for s in x {
            let y = f64::from(*s) + 2.0 * w.cos() * a - b;
            b = a;
            a = y;
        }
        a * a + b * b - 2.0 * w.cos() * a * b
    }

    fn band(x: &[f32], lo: f64, hi: f64) -> f64 {
        let steps = 40;
        (0..steps).map(|i| power_at(x, lo + (hi - lo) * i as f64 / steps as f64)).sum()
    }

    #[test]
    fn a_held_note_sings_at_its_own_pitch() {
        for (midi, want) in [(57.0, 220.0), (60.0, 261.63), (64.0, 329.63)] {
            let x = held(AH, midi);
            let got = pitch_of(&x[(0.4 * SR) as usize..(1.0 * SR) as usize]);
            let cents = 1200.0 * (got / want).log2();
            assert!(cents.abs() < 25.0, "midi {midi}: {got} Hz is {cents} cents off {want}");
        }
    }

    #[test]
    fn the_vowels_have_their_formants() {
        // /i/ has its energy high (F2≈2300), /a/ low (F1≈730, F2≈1090).
        let ee = held(IY, 57.0);
        let ah = held(AA, 57.0);
        let ratio = |x: &[f32]| band(x, 2000.0, 2600.0) / band(x, 600.0, 1200.0);
        assert!(ratio(&ee) > ratio(&ah) * 5.0, "ee {} ah {}", ratio(&ee), ratio(&ah));
    }

    #[test]
    fn an_s_is_noise_up_high_and_a_vowel_is_not() {
        let syl = Syllable { onset: vec![S], nucleus: AH, coda: vec![], word: None, text: String::new() };
        let x = sing(&[Sung { t0: 0.3, t1: 0.9, midi: 57.0, syllable: Some(&syl), vowel: AH }], singer(), 1.0);
        let s_part = &x[(0.23 * SR) as usize..(0.29 * SR) as usize];
        let vowel = &x[(0.5 * SR) as usize..(0.56 * SR) as usize];
        let top = |y: &[f32]| band(y, 5500.0, 9000.0) / band(y, 200.0, 1500.0);
        assert!(top(s_part) > top(vowel) * 20.0, "s {} vowel {}", top(s_part), top(vowel));
    }

    #[test]
    fn the_consonants_sit_under_the_vowel_and_are_still_there() {
        for (sound, lo, hi) in [(S, 0.2, 0.5), (SH, 0.1, 0.35), (F, 0.06, 0.3), (T, 0.03, 0.3), (M, 0.1, 0.5)] {
            let syl = Syllable { onset: vec![sound], nucleus: AH, coda: vec![], word: None, text: String::new() };
            let x = sing(&[Sung { t0: 0.3, t1: 0.9, midi: 57.0, syllable: Some(&syl), vowel: AH }], singer(), 1.0);
            let d = duration_s(sound);
            let consonant = &x[((0.3 - d + d * 0.1) * SR) as usize..((0.3 - d * 0.02) * SR) as usize];
            let vowel = &x[(0.5 * SR) as usize..(0.7 * SR) as usize];
            let ratio = rms(consonant) / rms(vowel);
            assert!((lo..=hi).contains(&ratio), "{sound:?}: {ratio:.3} of the vowel");
        }
    }

    #[test]
    fn the_vibrato_fader_moves_the_pitch() {
        let line = |v: f64| sing(&[Sung { t0: 0.1, t1: 2.1, midi: 60.0, syllable: None, vowel: AH }], Singer { vibrato: v, ..singer() }, 2.2);
        assert_ne!(line(0.0), line(1.0));
    }

    #[test]
    fn a_full_render_is_loud_enough_never_clips_and_follows_the_master() {
        let song = compose("the oscilloscope failed", Mood::Fault, &Settings::default(), None, 45.0);
        for engine in Engine::ALL {
            let (l, r) = render(&song, &settings(json!({"harmony_engine": engine.id(), "harmony_voices": 4, "chord_rich": 100, "master": 100})));
            let peak = l.iter().chain(&r).fold(0f32, |m, x| m.max(x.abs()));
            assert!(peak <= 1.0 && peak > 0.9, "{} peak {peak}", engine.id());
            assert!(rms(&l) > 0.03, "{} rms {}", engine.id(), rms(&l));
            assert!(l.iter().all(|x| x.is_finite()));
        }
        let (quiet, quiet_r) = render(&song, &settings(json!({"master": 20})));
        let peak = quiet.iter().chain(&quiet_r).fold(0f32, |m, x| m.max(x.abs()));
        assert!((peak - 0.194).abs() < 0.03, "{peak}");
        let (silent, _) = render(&song, &settings(json!({"master": 0})));
        assert!(silent.iter().all(|x| *x == 0.0));
    }

    #[test]
    fn each_layer_is_an_option_and_each_is_really_in_the_mix() {
        let song = compose("the power came back", Mood::Good, &Settings::default(), None, 45.0);
        let only = |key: &str| {
            let mut set = json!({"voice_level": 0, "harmony_level": 0, "chord_level": 0, "bg_level": 0, "reverb": 0, "master": 100});
            set[key] = json!(100);
            render(&song, &settings(set)).0
        };
        let tracks = [only("voice_level"), only("harmony_level"), only("chord_level"), only("bg_level")];
        for t in &tracks {
            assert!(rms(t) > 0.02, "a layer alone is silent");
        }
        for (i, a) in tracks.iter().enumerate() {
            for b in tracks.iter().skip(i + 1) {
                assert_ne!(a, b);
            }
        }
        let none = render(&song, &settings(json!({"voice_level": 0, "harmony_level": 0, "chord_level": 0, "bg_level": 0, "reverb": 0}))).0;
        assert!(none.iter().all(|x| *x == 0.0), "every layer at 0 is silence");
    }

    #[test]
    fn the_harmony_engines_really_sound_different() {
        let song = compose("the power came back", Mood::Good, &Settings::default(), None, 45.0);
        let mut seen: Vec<Vec<f32>> = Vec::new();
        for e in Engine::ALL {
            let (l, _) = render(&song, &settings(json!({"harmony_engine": e.id(), "voice_level": 0, "chord_level": 0, "bg_level": 0, "harmony_level": 100, "reverb": 0, "harmony_voices": 3})));
            assert!(seen.iter().all(|o| *o != l), "{} sounds like another engine", e.id());
            seen.push(l);
        }
    }

    #[test]
    fn the_same_song_renders_the_same_bytes() {
        let song = compose("hello world", Mood::Info, &Settings::default(), None, 45.0);
        assert_eq!(render_wav(&song, &Settings::default()), render_wav(&song, &Settings::default()));
    }

    #[test]
    fn the_wav_header_says_what_the_data_is() {
        let w = wav(&[0.0, 0.5], &[0.0, -0.5]);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes([w[24], w[25], w[26], w[27]]), SAMPLE_RATE);
        assert_eq!(u16::from_le_bytes([w[22], w[23]]), 2);
        assert_eq!(u32::from_le_bytes([w[40], w[41], w[42], w[43]]), 8);
        assert_eq!(w.len(), 44 + 8);
    }

    #[test]
    fn a_silent_song_renders_without_a_singer() {
        let song = compose("", Mood::Info, &Settings::default(), None, 45.0);
        let (l, r) = render(&song, &Settings::default());
        assert_eq!(l.len(), r.len());
        assert!(rms(&l) > 0.0, "the band still plays");
    }
}
