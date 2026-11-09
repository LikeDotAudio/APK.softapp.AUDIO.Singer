// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! THE FADERS. This table is the one statement of them: the page draws what the
//! retained `incoming/detail` declares, so a fader added here appears there with
//! no change to the page. Level 0 is off: the harmony, the chords and the
//! background are options by being faders.
use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::harmony::Engine;

pub struct Fader {
    pub key: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub default: f64,
    pub unit: &'static str,
    pub help: &'static str,
}

#[allow(clippy::too_many_arguments)]
const fn f(key: &'static str, label: &'static str, group: &'static str, min: f64, max: f64, step: f64, default: f64, unit: &'static str, help: &'static str) -> Fader {
    Fader { key, label, group, min, max, step, default, unit, help }
}

pub const FADERS: [Fader; 28] = [
    f("voice_level", "Level", "Voice", 0.0, 100.0, 1.0, 85.0, "%", "The lead singer; 0 leaves only the band"),
    f("pitch", "Pitch", "Voice", -12.0, 12.0, 1.0, 0.0, "st", "Moves the whole song, in semitones"),
    f("vibrato", "Vibrato", "Voice", 0.0, 100.0, 1.0, 35.0, "%", "How far held notes waver"),
    f("breath", "Breath", "Voice", 0.0, 100.0, 1.0, 18.0, "%", "Air in the tone"),
    f("size", "Size", "Voice", -100.0, 100.0, 1.0, 0.0, "", "The singer's vocal tract: down is a bigger voice, up a smaller one"),
    f("tempo", "Tempo", "Melody", 60.0, 180.0, 1.0, 104.0, "bpm", "Beats per minute"),
    f("leap", "Leap", "Melody", 0.0, 100.0, 1.0, 40.0, "%", "Steps at the bottom, wide jumps at the top"),
    f("harmony_level", "Level", "Harmony", 0.0, 100.0, 1.0, 55.0, "%", "Singers who sing the words with the lead; 0 is off"),
    f("harmony_voices", "Voices", "Harmony", 1.0, 4.0, 1.0, 2.0, "", "How many of the engine's parts are sung"),
    f("harmony_spread", "Spread", "Harmony", 0.0, 100.0, 1.0, 45.0, "%", "How wide the singers stand, and how unlike they are"),
    f("chord_level", "Level", "Chords", 0.0, 100.0, 1.0, 45.0, "%", "A choir holding the chords on 'ooh'; 0 is off"),
    f("chord_rich", "Richness", "Chords", 0.0, 100.0, 1.0, 25.0, "%", "Triads at the bottom, then sevenths, then ninths"),
    f("chord_pace", "Pace", "Chords", 1.0, 4.0, 1.0, 2.0, "/bar", "Chord changes per two bars"),
    f("bg_level", "Level", "Background", 0.0, 100.0, 1.0, 30.0, "%", "The bed under the song; 0 is off"),
    f("bg_motion", "Motion", "Background", 0.0, 100.0, 1.0, 40.0, "%", "Still pad at the bottom, a moving arpeggio at the top"),
    f("bg_bright", "Brightness", "Background", 0.0, 100.0, 1.0, 35.0, "%", "How open its filter is"),
    f("master", "Master", "Output", 0.0, 100.0, 1.0, 80.0, "%", "The song's final level"),
    f("reverb", "Reverb", "Output", 0.0, 100.0, 1.0, 22.0, "%", "The room"),
    f("gap_s", "Gap", "Notify", 10.0, 900.0, 5.0, 120.0, "s", "The least time between songs; what happens meanwhile is sung together next"),
    f("severity", "Severity", "Notify", 0.0, 2.0, 1.0, 0.0, "", "Of connections and errors: 0 sings what comes back too, 1 warnings and faults, 2 faults only"),
    f("trend_window_min", "Trend span", "Notify", 1.0, 120.0, 1.0, 10.0, "min", "How far back a trend is looked for"),
    f("day_every_h", "Day tune", "Notify", 0.0, 24.0, 1.0, 0.0, "h", "Sing the tune of the day every this many hours; 0 only when asked"),
    f("about_connections", "Connections", "Sing about", 0.0, 1.0, 1.0, 1.0, "", "Things connecting and losing their connection; 0 is off"),
    f("about_errors", "Errors", "Sing about", 0.0, 1.0, 1.0, 1.0, "", "What instruments and apps say went wrong; 0 is off"),
    f("values_every_min", "Values", "Sing about", 0.0, 60.0, 1.0, 15.0, "min", "Sing a reading this often, the tune shaped by its recent history; 0 is off"),
    f("trend_pct", "Trends", "Sing about", 0.0, 100.0, 1.0, 10.0, "%", "Sing a reading that has drifted this far over the window; 0 is off"),
    f("about_window", "Window", "Sing about", 0.0, 1.0, 1.0, 1.0, "", "What is in the window in front; 0 is off"),
    f("intro", "Intro", "Melody", 0.0, 4.0, 1.0, 1.0, "bars", "Bars the band plays before the singer comes in"),
];

/// Every position, the one thing a page moves and a restart keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub values: BTreeMap<&'static str, f64>,
    pub engine: String,
    /// `Speaker/Basement_speaker`, or empty for no speaker.
    pub speaker: String,
    /// The OS shell plays each song aloud.
    pub desktop: bool,
    /// False: the bench watches and counts but does not sing by itself.
    pub enabled: bool,
    /// A bouncing ball over the words, wherever a song plays. On unless turned off.
    pub karaoke: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            values: FADERS.iter().map(|f| (f.key, f.default)).collect(),
            engine: Engine::Choir.id().to_string(),
            speaker: String::new(),
            desktop: true,
            enabled: true,
            karaoke: true,
        }
    }
}

impl Settings {
    pub fn get(&self, key: &str) -> f64 {
        self.values.get(key).copied().unwrap_or(0.0)
    }

    /// A 0..1 reading of a percent fader.
    pub fn frac(&self, key: &str) -> f64 {
        self.get(key) / 100.0
    }

    pub fn harmony(&self) -> Engine {
        Engine::parse(&self.engine).unwrap_or(Engine::Choir)
    }

    /// Take a `set` document. A fader outside its travel is clamped, as a hand
    /// on a real one is; a name nobody declared is refused whole, so a typo
    /// says so instead of doing nothing.
    pub fn apply(&mut self, set: &Value) -> Result<(), String> {
        let Some(map) = set.as_object() else { return Err("`set` is a JSON object".into()) };
        let mut next = self.clone();
        for (key, value) in map {
            match key.as_str() {
                "harmony_engine" => {
                    let id = value.as_str().unwrap_or("");
                    if Engine::parse(id).is_none() {
                        return Err(format!("harmony engine {id:?} is not one of {}", Engine::ALL.map(|e| e.id()).join(", ")));
                    }
                    next.engine = id.to_string();
                }
                "speaker" => {
                    let s = value.as_str().ok_or("speaker is a string")?;
                    if !s.is_empty() && !valid_speaker(s) {
                        return Err(format!("speaker {s:?} is not <category>/<device>"));
                    }
                    next.speaker = s.to_string();
                }
                "desktop" => next.desktop = value.as_bool().ok_or("desktop is true or false")?,
                "enabled" => next.enabled = value.as_bool().ok_or("enabled is true or false")?,
                "karaoke" => next.karaoke = value.as_bool().ok_or("karaoke is true or false")?,
                _ => {
                    let Some(fader) = FADERS.iter().find(|f| f.key == key) else {
                        return Err(format!("no fader is called {key:?}"));
                    };
                    let v = value.as_f64().ok_or_else(|| format!("{key} is a number"))?;
                    next.values.insert(fader.key, v.clamp(fader.min, fader.max));
                }
            }
        }
        *self = next;
        Ok(())
    }

    /// Where every fader stands, as `apply` takes it back.
    pub fn positions(&self) -> Value {
        let mut out = serde_json::Map::new();
        for (k, v) in &self.values {
            out.insert((*k).to_string(), json!(v));
        }
        out.insert("harmony_engine".into(), json!(self.engine));
        out.insert("speaker".into(), json!(self.speaker));
        out.insert("desktop".into(), json!(self.desktop));
        out.insert("enabled".into(), json!(self.enabled));
        out.insert("karaoke".into(), json!(self.karaoke));
        Value::Object(out)
    }

    /// Restore from a retained document: whatever no longer applies is dropped
    /// one key at a time, so an older set never costs the rest of the positions.
    pub fn restore(&mut self, positions: &Value) {
        if let Some(map) = positions.as_object() {
            for (k, v) in map {
                let _ = self.apply(&json!({ k.as_str(): v }));
            }
        }
    }
}

/// Two segments of a device topic: nothing that could widen the topic it lands on.
pub fn valid_speaker(s: &str) -> bool {
    let mut parts = s.split('/');
    let good = |p: Option<&str>| p.is_some_and(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c)));
    good(parts.next()) && good(parts.next()) && parts.next().is_none()
}

/// The table the page draws.
pub fn fader_table() -> Value {
    Value::Array(
        FADERS
            .iter()
            .map(|f| json!({"key": f.key, "label": f.label, "group": f.group, "min": f.min, "max": f.max,
                            "step": f.step, "default": f.default, "unit": f.unit, "help": f.help}))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fader_past_its_travel_stops_at_the_end() {
        let mut s = Settings::default();
        s.apply(&json!({"voice_level": 900})).unwrap();
        assert_eq!(s.get("voice_level"), 100.0);
    }

    #[test]
    fn a_bad_name_changes_nothing_at_all() {
        let mut s = Settings::default();
        let before = s.clone();
        assert!(s.apply(&json!({"voice_level": 1, "vioce": 2})).is_err());
        assert_eq!(s, before);
        assert!(s.apply(&json!({"harmony_engine": "polka"})).is_err());
    }

    #[test]
    fn positions_round_trip_through_a_restore() {
        let mut s = Settings::default();
        s.apply(&json!({"pitch": -3, "harmony_engine": "jazz", "speaker": "Speaker/Basement_speaker", "desktop": false})).unwrap();
        let mut back = Settings::default();
        back.restore(&s.positions());
        assert_eq!(back, s);
    }

    #[test]
    fn karaoke_is_on_by_default_and_an_older_saved_set_leaves_it_on() {
        assert!(Settings::default().karaoke);
        let mut s = Settings::default();
        s.restore(&json!({"voice_level": 10}));
        assert!(s.karaoke);
        s.apply(&json!({"karaoke": false})).unwrap();
        let mut back = Settings::default();
        back.restore(&s.positions());
        assert!(!back.karaoke);
    }

    #[test]
    fn a_speaker_cannot_widen_its_topic() {
        for bad in ["Speaker", "a/b/c", "+/x", "Speaker/#", "a/"] {
            assert!(!valid_speaker(bad), "{bad}");
        }
        assert!(valid_speaker("Speaker/Basement_speaker"));
    }

    #[test]
    fn keys_are_unique_and_defaults_are_inside_their_travel() {
        for (i, f) in FADERS.iter().enumerate() {
            assert!(f.default >= f.min && f.default <= f.max, "{}", f.key);
            assert!(FADERS.iter().skip(i + 1).all(|o| o.key != f.key), "{}", f.key);
        }
    }
}
