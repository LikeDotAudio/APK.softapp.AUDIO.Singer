// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! THE HARMONY ENGINES, the page's selector. Each answers two questions: what
//! the singers sing against this lead note, and how the choir voices this chord.
//! An engine is only those two answers, so a new one is one arm in each match
//! and one line in `ALL`; the page lists whatever `ALL` holds.
use crate::compose::{Chord, Scale};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Choir,
    Thirds,
    Barbershop,
    Open,
    Jazz,
    Drone,
}

impl Engine {
    pub const ALL: [Engine; 6] = [Engine::Choir, Engine::Thirds, Engine::Barbershop, Engine::Open, Engine::Jazz, Engine::Drone];

    pub fn id(self) -> &'static str {
        match self {
            Engine::Choir => "choir",
            Engine::Thirds => "thirds",
            Engine::Barbershop => "barbershop",
            Engine::Open => "open",
            Engine::Jazz => "jazz",
            Engine::Drone => "drone",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Engine::Choir => "Choir",
            Engine::Thirds => "Parallel thirds",
            Engine::Barbershop => "Barbershop",
            Engine::Open => "Open fifths",
            Engine::Jazz => "Jazz",
            Engine::Drone => "Drone",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Engine::Choir => "Chord tones under the lead; each part moves as little as it can, the last one takes the root",
            Engine::Thirds => "A third above the tune and a sixth below, in the key: the sound of two friends singing",
            Engine::Barbershop => "Tight four-part stacks around the lead, leaning on the dominant seventh",
            Engine::Open => "The tune with bare fifths and octaves: medieval, hollow, strong",
            Engine::Jazz => "Rootless sevenths and ninths, dropped wide below the lead",
            Engine::Drone => "Everyone holds the key's root and fifth while the tune moves over them",
        }
    }

    pub fn parse(id: &str) -> Option<Engine> {
        Engine::ALL.into_iter().find(|e| e.id() == id)
    }

    /// The parts sung against `lead`, at most `voices`, none on the lead's own
    /// pitch. `previous` is what those parts sang last, for the engines that
    /// care how far a part moves.
    pub fn parts(self, lead: i32, chord: &Chord, scale: &Scale, voices: usize, previous: &[i32]) -> Vec<i32> {
        let mut out = match self {
            Engine::Thirds => {
                let d = scale.degree_of(lead);
                vec![scale.midi(d + 2), scale.midi(d - 5), lead - 12, scale.midi(d + 4)]
            }
            Engine::Choir => {
                let tones = chord.tones(&[0, 2, 4]);
                let mut parts = Vec::new();
                let mut ceiling = lead;
                for part in 0..3 {
                    let wanted = previous.get(part).copied().unwrap_or(lead - 4 - 4 * part as i32);
                    let pick = nearest_below(&tones, wanted, ceiling - 2, lead - 24);
                    parts.push(pick);
                    ceiling = pick;
                }
                parts.push(octave_near(chord.root_pc(), lead - 19));
                parts
            }
            Engine::Barbershop => {
                let mut tones = chord.tones(&[0, 2, 4]);
                // The seventh a barbershop chord leans on, a minor seventh over the root.
                tones.push((chord.root_pc() + 10) % 12);
                let above = next_tone(&tones, lead, 1);
                let below1 = next_tone(&tones, lead, -1);
                let below2 = next_tone(&tones, below1, -1);
                vec![above, below1, below2, octave_near(chord.root_pc(), lead - 14)]
            }
            Engine::Open => vec![lead - 7, lead - 12, lead + 7, lead - 19],
            Engine::Jazz => {
                let tones = chord.tones(&[2, 4, 6, 8]);
                let b1 = next_tone(&tones, lead, -1);
                let b2 = next_tone(&tones, b1, -1);
                let b3 = next_tone(&tones, b2, -1);
                // Drop-2: the second voice from the top falls an octave.
                vec![b2, b3, b1 - 12, octave_near(chord.root_pc(), lead - 22)]
            }
            Engine::Drone => {
                let root = scale.root_midi();
                vec![root, root + 7, root - 12, root + 12]
            }
        };
        out.truncate(voices.min(4));
        out
    }

    /// The choir's chord, as MIDI notes around the middle of the range, moving
    /// as little as it can from what it held before. `rich` is 0..1.
    pub fn voicing(self, chord: &Chord, scale: &Scale, rich: f64, previous: &[i32]) -> Vec<i32> {
        let centre = scale.root_midi() - 5;
        let pcs: Vec<i32> = match self {
            Engine::Open => vec![chord.root_pc(), (chord.root_pc() + 7) % 12],
            Engine::Drone => vec![scale.root_midi().rem_euclid(12), (scale.root_midi() + 7).rem_euclid(12)],
            Engine::Jazz => chord.tones(&[2, 4, 6, 8]),
            Engine::Barbershop => {
                let mut t = chord.tones(&[0, 2, 4]);
                t.push((chord.root_pc() + 10) % 12);
                t
            }
            _ => {
                let stack: &[usize] = if rich < 0.34 { &[0, 2, 4] } else if rich < 0.67 { &[0, 2, 4, 6] } else { &[0, 2, 4, 6, 8] };
                chord.tones(stack)
            }
        };
        let mut notes: Vec<i32> = pcs
            .iter()
            .enumerate()
            .map(|(i, pc)| {
                let anchor = previous.get(i).copied().unwrap_or(centre + 2 + 3 * i as i32);
                octave_near(*pc, anchor)
            })
            .collect();
        notes.sort_unstable();
        notes.dedup();
        notes
    }
}

/// The MIDI note of pitch class `pc` closest to `near`.
pub fn octave_near(pc: i32, near: i32) -> i32 {
    let base = near - (near - pc).rem_euclid(12);
    if near - base > 6 { base + 12 } else { base }
}

fn nearest_below(pcs: &[i32], wanted: i32, ceiling: i32, floor: i32) -> i32 {
    let mut best = None;
    for m in floor..=ceiling {
        if pcs.contains(&m.rem_euclid(12)) && best.is_none_or(|b: i32| (m - wanted).abs() <= (b - wanted).abs()) {
            best = Some(m);
        }
    }
    best.unwrap_or(ceiling)
}

fn next_tone(pcs: &[i32], from: i32, direction: i32) -> i32 {
    let mut m = from + direction;
    for _ in 0..24 {
        if pcs.contains(&m.rem_euclid(12)) {
            return m;
        }
        m += direction;
    }
    from + direction * 12
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compose::{Chord, Mode, Scale};

    fn c_major() -> (Scale, Chord) {
        let s = Scale { root: 60, mode: Mode::Major };
        let c = Chord { degree: 0, scale: s };
        (s, c)
    }

    #[test]
    fn every_engine_gives_the_voices_asked_for_and_never_the_lead() {
        let (s, c) = c_major();
        for e in Engine::ALL {
            for lead in [60, 62, 64, 67, 72] {
                for n in 1..=4 {
                    let parts = e.parts(lead, &c, &s, n, &[]);
                    assert_eq!(parts.len(), n, "{}", e.id());
                    if e != Engine::Drone {
                        assert!(parts.iter().all(|p| *p != lead), "{} doubled lead {lead}: {parts:?}", e.id());
                    }
                    assert!(parts.iter().all(|p| (20..=96).contains(p)), "{} out of a voice: {parts:?}", e.id());
                }
            }
        }
    }

    #[test]
    fn thirds_stay_in_the_key() {
        let (s, c) = c_major();
        let major = [0, 2, 4, 5, 7, 9, 11];
        for lead in [60, 62, 64, 65, 67, 69, 71] {
            for p in Engine::Thirds.parts(lead, &c, &s, 2, &[]) {
                assert!(major.contains(&p.rem_euclid(12)), "{p}");
            }
        }
        assert_eq!(Engine::Thirds.parts(60, &c, &s, 1, &[]), vec![64], "C takes the E above");
    }

    #[test]
    fn the_choir_sings_chord_tones_below_the_lead() {
        let (s, c) = c_major();
        for p in Engine::Choir.parts(67, &c, &s, 3, &[]) {
            assert!([0, 4, 7].contains(&p.rem_euclid(12)), "{p}");
            assert!(p < 67);
        }
    }

    #[test]
    fn open_fifths_are_strictly_parallel() {
        let (s, c) = c_major();
        assert_eq!(Engine::Open.parts(65, &c, &s, 2, &[]), vec![58, 53]);
    }

    #[test]
    fn the_drone_does_not_move_when_the_tune_does() {
        let (s, c) = c_major();
        assert_eq!(Engine::Drone.parts(60, &c, &s, 2, &[]), Engine::Drone.parts(71, &c, &s, 2, &[]));
    }

    #[test]
    fn richness_grows_the_chord_and_the_choir_moves_little() {
        let (s, c) = c_major();
        let triad = Engine::Choir.voicing(&c, &s, 0.0, &[]);
        let rich = Engine::Choir.voicing(&c, &s, 1.0, &[]);
        assert_eq!(triad.len(), 3);
        assert_eq!(rich.len(), 5);
        let next = Engine::Choir.voicing(&Chord { degree: 3, scale: s }, &s, 0.0, &triad);
        let moved: i32 = next.iter().zip(&triad).map(|(a, b)| (a - b).abs()).sum();
        assert!(moved <= 15, "{triad:?} → {next:?}");
    }

    #[test]
    fn an_octave_is_found_either_side() {
        assert_eq!(octave_near(0, 61), 60);
        assert_eq!(octave_near(0, 71), 72);
        assert_eq!(octave_near(7, 60), 55);
    }

    #[test]
    fn every_engine_parses_from_its_own_id() {
        for e in Engine::ALL {
            assert_eq!(Engine::parse(e.id()), Some(e));
        }
        assert_eq!(Engine::parse("polka"), None);
    }
}
