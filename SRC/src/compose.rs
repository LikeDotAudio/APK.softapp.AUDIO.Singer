// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! The composer: words and a mood in, a score out. Everything is seeded from
//! the words, so THE SAME EVENT ALWAYS SINGS THE SAME TUNE and a person learns
//! it: after a week the oscilloscope's failure is a melody you recognise from
//! the next room. A fault is minor and falls, a recovery is major and rises.
use crate::harmony::Engine;
use crate::phoneme::{self, Syllable};
use crate::settings::Settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scale {
    pub root: i32,
    pub mode: Mode,
}

impl Scale {
    fn steps(self) -> [i32; 7] {
        match self.mode {
            Mode::Major => [0, 2, 4, 5, 7, 9, 11],
            Mode::Minor => [0, 2, 3, 5, 7, 8, 10],
        }
    }

    /// Degree 0 is the root; 7 the octave; negative goes below.
    pub fn midi(self, degree: i32) -> i32 {
        self.root + 12 * degree.div_euclid(7) + self.steps()[degree.rem_euclid(7) as usize]
    }

    /// The degree whose note is nearest `midi` (a raised leading tone finds its natural).
    pub fn degree_of(self, midi: i32) -> i32 {
        let octave = (midi - self.root).div_euclid(12);
        let mut best = 7 * octave;
        for d in (7 * octave - 1)..=(7 * octave + 7) {
            if (self.midi(d) - midi).abs() < (self.midi(best) - midi).abs() {
                best = d;
            }
        }
        best
    }

    pub fn root_midi(self) -> i32 {
        self.root
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    pub degree: i32,
    pub scale: Scale,
}

impl Chord {
    pub fn root_pc(&self) -> i32 {
        self.scale.midi(self.degree).rem_euclid(12)
    }

    /// Pitch classes of the stack: 0 root, 2 third, 4 fifth, 6 seventh, 8 ninth.
    /// In a minor key the chord on the fifth takes its raised third, or it is
    /// not a dominant and the cadence does not land.
    pub fn tones(&self, stack: &[usize]) -> Vec<i32> {
        stack
            .iter()
            .map(|i| {
                let mut m = self.scale.midi(self.degree + *i as i32);
                if self.scale.mode == Mode::Minor && self.degree.rem_euclid(7) == 4 && *i == 2 {
                    m += 1;
                }
                m.rem_euclid(12)
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Info,
    Good,
    Warning,
    Fault,
}

impl Mood {
    pub fn parse(word: &str) -> Option<Mood> {
        match word {
            "info" => Some(Mood::Info),
            "good" => Some(Mood::Good),
            "warning" => Some(Mood::Warning),
            "fault" => Some(Mood::Fault),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Mood::Info => "info",
            Mood::Good => "good",
            Mood::Warning => "warning",
            Mood::Fault => "fault",
        }
    }

    fn mode(self) -> Mode {
        match self {
            Mood::Info | Mood::Good => Mode::Major,
            Mood::Warning | Mood::Fault => Mode::Minor,
        }
    }

    fn progression(self) -> [i32; 4] {
        match self {
            Mood::Good => [0, 4, 5, 3],
            Mood::Info => [0, 5, 3, 4],
            Mood::Warning => [0, 5, 2, 6],
            Mood::Fault => [0, 3, 4, 0],
        }
    }

    /// Where the tune is heading at `p` (0..1), in scale degrees over the root.
    fn contour(self, p: f64) -> f64 {
        match self {
            Mood::Fault => 8.0 - 7.0 * p,
            Mood::Good => 2.0 + 6.0 * p,
            Mood::Warning => 3.0 + 4.0 * (p * std::f64::consts::PI).sin(),
            Mood::Info => 2.0 + 5.0 * (p * std::f64::consts::PI).sin(),
        }
    }

    fn last_degree(self) -> i32 {
        match self {
            Mood::Fault => 0,
            Mood::Good => 7,
            Mood::Warning => 4,
            Mood::Info => 2,
        }
    }

    /// The chord the song ends on: home, or the open question a warning leaves.
    fn last_chord(self) -> i32 {
        if self == Mood::Warning { 4 } else { 0 }
    }
}

/// A note a job asked for (`{"midi": 60, "beats": 1}`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Given {
    pub midi: i32,
    pub beats: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub midi: i32,
    pub start: f64,
    pub beats: f64,
    /// The syllable it sings, by index. A note past the words holds the last vowel.
    pub syllable: usize,
    pub held: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub start: f64,
    pub beats: f64,
    pub chord: Chord,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Song {
    pub lyric: String,
    pub mood: Mood,
    pub scale: Scale,
    pub tempo: f64,
    pub syllables: Vec<Syllable>,
    pub notes: Vec<Note>,
    pub chords: Vec<Span>,
    pub total_beats: f64,
}

const NOTE_NAMES: [&str; 12] = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];

impl Song {
    pub fn beat_s(&self) -> f64 {
        60.0 / self.tempo
    }

    pub fn seconds(&self) -> f64 {
        self.total_beats * self.beat_s()
    }

    pub fn key_name(&self) -> String {
        let m = if self.scale.mode == Mode::Major { "major" } else { "minor" };
        format!("{} {m}", NOTE_NAMES[self.scale.root.rem_euclid(12) as usize])
    }
}

/// A small seeded generator: the same words give the same song on every machine.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n.max(1)
    }
    /// -1.0 .. 1.0
    pub fn bipolar(&mut self) -> f64 {
        (self.next_u64() as f64 / u64::MAX as f64) * 2.0 - 1.0
    }
}

fn seed_of(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8423_2325, |h: u64, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

const RHYTHMS: [&[f64]; 5] = [
    &[1.0, 1.0, 1.0, 1.0],
    &[0.5, 0.5, 1.0, 0.5, 0.5, 1.0],
    &[1.5, 0.5, 1.0, 1.0],
    &[0.5, 0.5, 0.5, 0.5, 1.0, 1.0],
    &[1.0, 0.5, 0.5, 1.0, 1.0],
];

fn chord_degrees(chord_degree: i32) -> [i32; 3] {
    [chord_degree, chord_degree + 2, chord_degree + 4]
}

/// The score for these words. `given` sets them to a tune a job supplied.
pub fn compose(text: &str, mood: Mood, s: &Settings, given: Option<&[Given]>, max_s: f64) -> Song {
    compose_shaped(text, mood, s, given, None, max_s)
}

/// The same, with a reading's recent history as the tune's contour: the melody
/// IS the curve, so a rising value rises and a dip dips.
pub fn compose_shaped(text: &str, mood: Mood, s: &Settings, given: Option<&[Given]>, shape: Option<&[f64]>, max_s: f64) -> Song {
    let seed = seed_of(text);
    let mut rng = Rng::new(seed);
    let tempo = s.get("tempo");
    let beat_s = 60.0 / tempo;
    let max_beats = max_s / beat_s;
    let pitch = s.get("pitch") as i32;
    let syllables = phoneme::syllables(text, 64);
    let intro = s.get("intro").round() * 4.0;
    let chord_beats = 8.0 / s.get("chord_pace").max(1.0);

    let (scale, mut notes) = match given {
        Some(tune) => given_tune(tune, syllables.len(), pitch, intro, mood),
        None => composed_tune(&mut rng, syllables.len(), mood, s, pitch, intro, chord_beats, shape),
    };
    notes.retain(|n| n.start < max_beats - 2.0);

    // Whole bars, and two beats for the band to finish in: it is a notification.
    let sung_end = notes.iter().map(|n| n.start + n.beats).fold(intro, f64::max);
    let total_beats = ((sung_end / 4.0).ceil() * 4.0 + 2.0).min(max_beats.max(4.0));

    let progression = mood.progression();
    let mut chords = Vec::new();
    let mut at = 0.0;
    let mut i = 0;
    while at < total_beats {
        let beats = chord_beats.min(total_beats - at);
        let degree = if at + beats >= total_beats - 2.0 { mood.last_chord() } else { progression[i % 4] };
        let degree = match given {
            Some(_) if at + beats < total_beats - 2.0 => best_fit(&notes, at, beats, scale).unwrap_or(degree),
            _ => degree,
        };
        chords.push(Span { start: at, beats, chord: Chord { degree, scale } });
        at += beats;
        i += 1;
    }
    Song { lyric: text.to_string(), mood, scale, tempo, syllables, notes, chords, total_beats }
}

/// The curve at `p` (0..1), scaled onto the singer's range of degrees.
fn series_degree(series: &[f64], p: f64) -> Option<f64> {
    if series.len() < 2 {
        return None;
    }
    let (lo, hi) = series.iter().fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
    if hi <= lo {
        return None;
    }
    let x = p.clamp(0.0, 1.0) * (series.len() - 1) as f64;
    let (i, k) = (x.floor() as usize, x.fract());
    let v = series[i] + (series[(i + 1).min(series.len() - 1)] - series[i]) * k;
    Some((v - lo) / (hi - lo) * 9.0)
}

#[allow(clippy::too_many_arguments)]
fn composed_tune(rng: &mut Rng, syllables: usize, mood: Mood, s: &Settings, pitch: i32, intro: f64, chord_beats: f64, shape: Option<&[f64]>) -> (Scale, Vec<Note>) {
    // Each set of words has its own key, so two events differ before a word lands.
    let root = 50 + rng.below(8) as i32 + pitch;
    let scale = Scale { root, mode: mood.mode() };
    let progression = mood.progression();
    let max_leap = 1 + (s.frac("leap") * 4.0).round() as i32;
    let rhythm = RHYTHMS[rng.below(RHYTHMS.len() as u64) as usize];

    let mut notes = Vec::with_capacity(syllables);
    let mut t = intro;
    let contour = |p: f64| shape.and_then(|c| series_degree(c, p));
    let mut degree = contour(0.0).unwrap_or_else(|| mood.contour(0.0)).round() as i32;
    for i in 0..syllables {
        let last = i + 1 == syllables;
        let p = if syllables > 1 { i as f64 / (syllables - 1) as f64 } else { 1.0 };
        let target = contour(p).unwrap_or_else(|| mood.contour(p) + rng.bipolar());
        let delta = (target.round() as i32 - degree).clamp(-max_leap, max_leap);
        degree = (degree + delta).clamp(-3, 10);
        // On a strong beat the tune sits on a tone of the chord under it.
        let offset_in_bar = (t - intro).rem_euclid(4.0);
        if offset_in_bar.fract() == 0.0 && (offset_in_bar as u32).is_multiple_of(2) {
            let chord = progression[((t / chord_beats) as usize) % 4];
            degree = nearest_chord_degree(degree, chord);
        }
        if last {
            degree = contour(1.0).map_or(mood.last_degree(), |d| d.round() as i32);
        }

        let mut beats = rhythm[i % rhythm.len()];
        if last {
            // The last syllable holds: to the end of its bar, and at least two beats.
            let to_bar = 4.0 - (t - intro).rem_euclid(4.0);
            beats = if to_bar >= 2.0 { to_bar } else { to_bar + 4.0 };
        }
        notes.push(Note { midi: scale.midi(degree), start: t, beats, syllable: i, held: false });
        t += beats;
    }
    (scale, notes)
}

fn nearest_chord_degree(degree: i32, chord: i32) -> i32 {
    let mut best = degree;
    let mut distance = i32::MAX;
    for d in (degree - 3)..=(degree + 3) {
        let is_tone = chord_degrees(chord).iter().any(|c| (d - c).rem_euclid(7) == 0);
        if is_tone && (d - degree).abs() < distance {
            best = d;
            distance = (d - degree).abs();
        }
    }
    best
}

/// One syllable per note. Fewer notes than syllables: the tune repeats. More:
/// the extras hold the last vowel. The key is what the notes suggest.
fn given_tune(tune: &[Given], syllables: usize, pitch: i32, intro: f64, mood: Mood) -> (Scale, Vec<Note>) {
    let last = tune.last().map_or(60, |g| g.midi) + pitch;
    let root = last - 12 * ((last - 50).div_euclid(12));
    let mode = if tune.iter().any(|g| (g.midi + pitch - root).rem_euclid(12) == 3) { Mode::Minor } else { mood.mode() };
    let scale = Scale { root, mode };
    let count = tune.len().max(syllables);
    let mut notes = Vec::with_capacity(count);
    let mut t = intro;
    if !tune.is_empty() {
        for i in 0..count {
            let g = tune[i % tune.len()];
            let beats = g.beats.max(0.125);
            let syllable = i.min(syllables.saturating_sub(1));
            notes.push(Note { midi: g.midi + pitch, start: t, beats, syllable, held: i >= syllables });
            t += beats;
        }
    }
    (scale, notes)
}

/// The chord of the key that holds most of these notes, weighted by length.
fn best_fit(notes: &[Note], at: f64, beats: f64, scale: Scale) -> Option<i32> {
    let mut best = None;
    let mut most = 0.0;
    for degree in [0, 3, 4, 5, 1] {
        let tones = Chord { degree, scale }.tones(&[0, 2, 4]);
        let score: f64 = notes
            .iter()
            .filter(|n| n.start < at + beats && n.start + n.beats > at && tones.contains(&n.midi.rem_euclid(12)))
            .map(|n| n.beats)
            .sum();
        if score > most {
            most = score;
            best = Some(degree);
        }
    }
    best
}

/// The harmony parts of a song: one line per singer, one pitch per lead note.
pub fn harmony_lines(song: &Song, engine: Engine, voices: usize) -> Vec<Vec<i32>> {
    let mut lines = vec![Vec::with_capacity(song.notes.len()); voices];
    let mut previous: Vec<i32> = Vec::new();
    for note in &song.notes {
        let chord = song
            .chords
            .iter()
            .find(|c| note.start >= c.start && note.start < c.start + c.beats)
            .map_or(Chord { degree: 0, scale: song.scale }, |c| c.chord);
        let parts = engine.parts(note.midi, &chord, &song.scale, voices, &previous);
        for (line, part) in lines.iter_mut().zip(&parts) {
            line.push(*part);
        }
        previous = parts;
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(text: &str, mood: Mood) -> Song {
        compose(text, mood, &Settings::default(), None, 45.0)
    }

    #[test]
    fn the_same_event_sings_the_same_tune() {
        assert_eq!(song("the oscilloscope failed", Mood::Fault), song("the oscilloscope failed", Mood::Fault));
    }

    #[test]
    fn different_events_sing_different_tunes() {
        let a = song("the oscilloscope failed", Mood::Fault);
        let b = song("the generator timed out", Mood::Fault);
        let pitches = |s: &Song| s.notes.iter().map(|n| n.midi).collect::<Vec<_>>();
        assert_ne!(pitches(&a), pitches(&b));
    }

    #[test]
    fn every_syllable_gets_one_note_in_time_order() {
        let s = song("the power supply came back and all is well", Mood::Good);
        assert_eq!(s.notes.len(), s.syllables.len());
        for w in s.notes.windows(2) {
            assert!(w[1].start >= w[0].start + w[0].beats - 1e-9);
        }
    }

    #[test]
    fn a_fault_is_minor_and_falls_home_a_recovery_is_major_and_rises() {
        let bad = song("the load failed and the router went away", Mood::Fault);
        assert_eq!(bad.scale.mode, Mode::Minor);
        assert_eq!(bad.notes.last().unwrap().midi, bad.scale.root);
        assert!(bad.notes[0].midi > bad.notes.last().unwrap().midi);
        let good = song("the load came back and the router is fine", Mood::Good);
        assert_eq!(good.scale.mode, Mode::Major);
        assert!(good.notes[0].midi < good.notes.last().unwrap().midi);
    }

    #[test]
    fn the_notes_stay_in_a_singers_range() {
        for text in ["a", "the oscilloscope failed", "one two three four five six seven eight nine ten"] {
            for mood in [Mood::Info, Mood::Good, Mood::Warning, Mood::Fault] {
                for n in song(text, mood).notes {
                    assert!((40..=80).contains(&n.midi), "{text}: {}", n.midi);
                }
            }
        }
    }

    #[test]
    fn the_pitch_fader_moves_the_whole_song() {
        let mut up = Settings::default();
        up.apply(&serde_json::json!({"pitch": 5})).unwrap();
        let a = compose("hello world", Mood::Info, &Settings::default(), None, 45.0);
        let b = compose("hello world", Mood::Info, &up, None, 45.0);
        assert_eq!(b.scale.root, a.scale.root + 5);
        assert!(a.notes.iter().zip(&b.notes).all(|(x, y)| y.midi == x.midi + 5));
    }

    #[test]
    fn a_given_tune_is_sung_note_for_note() {
        let tune = [Given { midi: 60, beats: 1.0 }, Given { midi: 62, beats: 2.0 }, Given { midi: 64, beats: 1.0 }];
        let s = compose("hello", Mood::Info, &Settings::default(), Some(&tune), 45.0);
        assert_eq!(s.notes.iter().map(|n| n.midi).collect::<Vec<_>>(), vec![60, 62, 64]);
        assert_eq!(s.notes[1].beats, 2.0);
        assert_eq!(s.syllables.len(), 2);
        assert!(s.notes[2].held, "the note past the words holds the last vowel");
    }

    #[test]
    fn a_rising_reading_sings_a_rising_tune_and_a_falling_one_falls() {
        let words = "the DMM voltage is rising to one point five volts";
        let up: Vec<f64> = (0..20).map(f64::from).collect();
        let down: Vec<f64> = up.iter().rev().copied().collect();
        let tune = |c: &[f64]| compose_shaped(words, Mood::Info, &Settings::default(), None, Some(c), 45.0);
        let (a, b) = (tune(&up), tune(&down));
        assert!(a.notes.last().unwrap().midi - a.notes[0].midi >= 7, "{:?}", a.notes.iter().map(|n| n.midi).collect::<Vec<_>>());
        assert!(b.notes[0].midi - b.notes.last().unwrap().midi >= 7);
    }

    #[test]
    fn a_flat_reading_has_no_shape_to_give() {
        let flat = [3.0; 8];
        let a = compose_shaped("hello world", Mood::Info, &Settings::default(), None, Some(&flat), 45.0);
        assert_eq!(a, compose("hello world", Mood::Info, &Settings::default(), None, 45.0));
    }

    #[test]
    fn a_long_song_is_cut_at_the_limit() {
        let words = "one two three four five six seven eight nine ten ".repeat(6);
        let s = compose(&words, Mood::Info, &Settings::default(), None, 12.0);
        assert!(s.seconds() <= 12.0 + 1e-6, "{}", s.seconds());
    }

    #[test]
    fn empty_words_still_make_a_valid_song() {
        let s = song("", Mood::Info);
        assert!(s.notes.is_empty());
        assert!(s.total_beats > 0.0);
    }

    #[test]
    fn every_chord_span_covers_the_song_without_a_hole() {
        let s = song("the oscilloscope failed", Mood::Fault);
        assert_eq!(s.chords[0].start, 0.0);
        for w in s.chords.windows(2) {
            assert!((w[0].start + w[0].beats - w[1].start).abs() < 1e-9);
        }
        let last = s.chords.last().unwrap();
        assert!((last.start + last.beats - s.total_beats).abs() < 1e-9);
    }
}
