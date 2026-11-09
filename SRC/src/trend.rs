// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! VALUES AND TRENDS. Every measurement off the bus lands here, in a rolling
//! window per reading. A straight line is fitted through the window: when it
//! fits well and has moved far enough, that is a trend, and it sings once per
//! window. A value song picks the reading that moved last. Either way the tune
//! is given the reading's own history as its contour: the melody is the curve.
use std::collections::HashMap;

use crate::compose::Mood;
use crate::events::{About, Event, Reading};

/// A window holds at most this many samples, thinned evenly: the fit and the
/// tune want the shape, not every reading of a meter on READ ALWAYS.
const MAX_SAMPLES: usize = 64;
/// The contour a tune is handed.
const SHAPE_POINTS: usize = 24;

#[derive(Debug, Default)]
struct Series {
    subject: String,
    unit: &'static str,
    samples: Vec<(f64, f64)>,
    trend_sung_at: Option<f64>,
    changed_at: f64,
    value_sung: Option<f64>,
}

#[derive(Debug, Default)]
pub struct Trends {
    series: HashMap<String, Series>,
    last_value_song: f64,
}

/// The fit of a line through `(t, v)`: (change over the span, R²).
fn fit(samples: &[(f64, f64)]) -> Option<(f64, f64)> {
    let n = samples.len() as f64;
    if samples.len() < 2 {
        return None;
    }
    let mean_t = samples.iter().map(|s| s.0).sum::<f64>() / n;
    let mean_v = samples.iter().map(|s| s.1).sum::<f64>() / n;
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for (t, v) in samples {
        xx += (t - mean_t) * (t - mean_t);
        xy += (t - mean_t) * (v - mean_v);
        yy += (v - mean_v) * (v - mean_v);
    }
    if xx <= 0.0 || yy <= 0.0 {
        return None;
    }
    let slope = xy / xx;
    let span = samples[samples.len() - 1].0 - samples[0].0;
    Some((slope * span, (xy * xy) / (xx * yy)))
}

/// A number the way a singer says it: `12 point 5`, `3 point 2 milli`.
pub fn spoken_value(value: f64) -> String {
    let sign = if value < 0.0 { "minus " } else { "" };
    let v = value.abs();
    let (scaled, prefix) = match v {
        0.0 => (0.0, ""),
        v if v >= 1e6 => (v / 1e6, " mega"),
        v if v >= 1e3 => (v / 1e3, " kilo"),
        v if v >= 1.0 => (v, ""),
        v if v >= 1e-3 => (v * 1e3, " milli"),
        v if v >= 1e-6 => (v * 1e6, " micro"),
        v => (v * 1e9, " nano"),
    };
    // Three significant figures: a song cannot carry six digits of a DMM.
    let decimals = if scaled >= 100.0 { 0 } else if scaled >= 10.0 { 1 } else { 2 };
    let text = format!("{scaled:.decimals$}");
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_string() } else { text };
    let said = match text.split_once('.') {
        Some((whole, part)) => format!("{whole} point {part}"),
        None => text,
    };
    format!("{sign}{said}{prefix}")
}

fn with_unit(value: f64, unit: &str) -> String {
    let said = spoken_value(value);
    if unit.is_empty() { said } else { format!("{said} {unit}") }
}

fn shape(samples: &[(f64, f64)]) -> Vec<f64> {
    if samples.len() <= SHAPE_POINTS {
        return samples.iter().map(|s| s.1).collect();
    }
    (0..SHAPE_POINTS).map(|i| samples[i * (samples.len() - 1) / (SHAPE_POINTS - 1)].1).collect()
}

impl Trends {
    pub fn push(&mut self, r: Reading, now: f64, window_s: f64) {
        // The clock starts with the first reading: a fresh start does not open on a number.
        if self.last_value_song == 0.0 {
            self.last_value_song = now;
        }
        let series = self.series.entry(r.key).or_default();
        series.subject = r.subject;
        series.unit = r.unit;
        if series.samples.last().is_none_or(|s| s.1 != r.value) {
            series.changed_at = now;
        }
        series.samples.push((now, r.value));
        series.samples.retain(|s| now - s.0 <= window_s);
        if series.samples.len() > MAX_SAMPLES {
            // Every other one, oldest half: keep the recent detail.
            let half = series.samples.len() / 2;
            let mut i = 0;
            series.samples.retain(|_| {
                i += 1;
                i > half || i % 2 == 0
            });
        }
    }

    /// Readings that have drifted. Each sings once per window, and the drift
    /// must span a third of it: three quick samples are not a trend.
    pub fn trends(&mut self, percent: f64, window_s: f64, min_samples: usize, min_fit: f64, now: f64) -> Vec<Event> {
        if percent <= 0.0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut keys: Vec<&String> = self.series.keys().collect();
        keys.sort();
        let keys: Vec<String> = keys.into_iter().cloned().collect();
        for key in keys {
            let Some(s) = self.series.get_mut(&key) else { continue };
            if s.samples.len() < min_samples || s.trend_sung_at.is_some_and(|t| now - t < window_s) {
                continue;
            }
            let span = s.samples[s.samples.len() - 1].0 - s.samples[0].0;
            if span < window_s / 3.0 {
                continue;
            }
            let Some((change, r2)) = fit(&s.samples) else { continue };
            let mean = s.samples.iter().map(|x| x.1.abs()).sum::<f64>() / s.samples.len() as f64;
            if r2 < min_fit || mean <= 0.0 || change.abs() / mean * 100.0 < percent {
                continue;
            }
            let last = s.samples[s.samples.len() - 1].1;
            let direction = if change > 0.0 { "rising" } else { "falling" };
            let mut event = Event::new(About::Trend, Mood::Info, s.subject.clone(), &format!("is {direction} to {}", with_unit(last, s.unit)));
            event.series = shape(&s.samples);
            s.trend_sung_at = Some(now);
            out.push(event);
        }
        out
    }

    /// The value song, when one is due: the reading that changed most recently
    /// and has moved since it was last sung. An unmoving bench sings no numbers.
    pub fn value_due(&mut self, every_s: f64, now: f64) -> Option<Event> {
        if every_s <= 0.0 || now - self.last_value_song < every_s {
            return None;
        }
        let mut candidates: Vec<(&String, &Series)> = self
            .series
            .iter()
            .filter(|(_, s)| s.samples.last().is_some_and(|last| s.value_sung != Some(last.1)))
            .collect();
        candidates.sort_by(|a, b| b.1.changed_at.total_cmp(&a.1.changed_at).then(a.0.cmp(b.0)));
        let key = candidates.first()?.0.clone();
        let s = self.series.get_mut(&key)?;
        let last = s.samples.last()?.1;
        s.value_sung = Some(last);
        self.last_value_song = now;
        let mut event = Event::new(About::Value, Mood::Info, s.subject.clone(), &format!("reads {}", with_unit(last, s.unit)));
        event.series = shape(&s.samples);
        Some(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: f64 = 600.0;

    fn reading(v: f64) -> Reading {
        Reading { key: "visa/DMM/x/value".into(), subject: "DMM 34401A".into(), unit: "volts", value: v }
    }

    fn fed(values: impl Iterator<Item = f64>) -> (Trends, f64) {
        let mut t = Trends::default();
        let mut now = 1000.0;
        for v in values {
            t.push(reading(v), now, WINDOW);
            now += 20.0;
        }
        (t, now)
    }

    #[test]
    fn a_steady_rise_is_a_rising_trend_and_sings_once() {
        let (mut t, now) = fed((0..20).map(|i| 10.0 + f64::from(i) * 0.2));
        let e = t.trends(10.0, WINDOW, 6, 0.6, now);
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].about, About::Trend);
        assert_eq!(e[0].line, "the DMM 34401A is rising to 13 point 8 volts");
        assert!(e[0].series.first() < e[0].series.last(), "the tune is handed the curve");
        assert!(t.trends(10.0, WINDOW, 6, 0.6, now + 1.0).is_empty(), "once per window");
    }

    #[test]
    fn a_fall_falls() {
        let (mut t, now) = fed((0..20).map(|i| 20.0 - f64::from(i)));
        assert!(t.trends(10.0, WINDOW, 6, 0.6, now)[0].line.contains("falling"));
    }

    #[test]
    fn noise_a_flat_line_and_a_small_drift_are_not_trends() {
        let (mut noisy, now) = fed((0..20).map(|i| if i % 2 == 0 { 9.0 } else { 11.0 }));
        assert!(noisy.trends(10.0, WINDOW, 6, 0.6, now).is_empty());
        let (mut flat, now) = fed((0..20).map(|_| 5.0));
        assert!(flat.trends(10.0, WINDOW, 6, 0.6, now).is_empty());
        let (mut small, now) = fed((0..20).map(|i| 100.0 + f64::from(i) * 0.01));
        assert!(small.trends(10.0, WINDOW, 6, 0.6, now).is_empty());
    }

    #[test]
    fn too_few_samples_or_too_short_a_span_are_not_trends() {
        let (mut few, now) = fed((0..3).map(f64::from));
        assert!(few.trends(1.0, WINDOW, 6, 0.6, now).is_empty());
        let mut quick = Trends::default();
        for i in 0..10 {
            quick.push(reading(f64::from(i)), 1000.0 + f64::from(i), WINDOW);
        }
        assert!(quick.trends(1.0, WINDOW, 6, 0.6, 1010.0).is_empty());
    }

    #[test]
    fn the_fader_at_zero_turns_trends_off() {
        let (mut t, now) = fed((0..20).map(f64::from));
        assert!(t.trends(0.0, WINDOW, 6, 0.6, now).is_empty());
    }

    #[test]
    fn a_window_stays_bounded() {
        let (t, _) = fed((0..5000).map(f64::from));
        assert!(t.series.values().all(|s| s.samples.len() <= MAX_SAMPLES));
    }

    #[test]
    fn a_value_sings_on_time_and_only_when_it_moved() {
        let (mut t, now) = fed((0..3).map(|i| 1.5 + f64::from(i)));
        let e = t.value_due(900.0, now + 900.0).unwrap();
        assert_eq!(e.about, About::Value);
        assert_eq!(e.line, "the DMM 34401A reads 3 point 5 volts");
        assert!(t.value_due(900.0, now + 901.0).is_none(), "not due yet");
        assert!(t.value_due(900.0, now + 1800.0).is_none(), "due, but nothing has moved");
        t.push(reading(9.0), now + 1801.0, WINDOW);
        assert!(t.value_due(900.0, now + 1802.0).unwrap().line.contains("reads 9 volts"));
        assert!(t.value_due(0.0, now + 90000.0).is_none(), "0 is off");
    }

    #[test]
    fn a_fresh_start_does_not_open_on_a_number() {
        let (mut t, now) = fed((0..3).map(f64::from));
        assert!(t.value_due(900.0, now).is_none());
    }

    #[test]
    fn numbers_are_said_the_way_people_say_them() {
        assert_eq!(spoken_value(12.5), "12 point 5");
        assert_eq!(spoken_value(0.0032), "3 point 2 milli");
        assert_eq!(spoken_value(-3.0), "minus 3");
        assert_eq!(spoken_value(0.0), "0");
        assert_eq!(spoken_value(1000.0), "1 kilo");
        assert_eq!(spoken_value(2_500_000.0), "2 point 5 mega");
        assert_eq!(spoken_value(0.000_000_05), "50 nano");
        assert_eq!(spoken_value(123.456), "123");
    }
}
