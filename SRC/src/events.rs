// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! What happened on the bench, read off the bus. The singer sings about:
//!
//!   connections  a device's state word going alive ↔ dead; a plugin dropping off
//!   errors       a red flag with its reason, an instrument's own SCPI error
//!                queue, the log's `error` level, a self-test failing
//!   values       a measurement, by number and unit (`trend.rs` keeps them)
//!   trends       a measurement drifting (`trend.rs`)
//!   the window   what the OS shell says is in the window in front (a `tell` job)
//!
//! A RETAINED COPY IS THE PAST. It arrives when this agent connects and says how
//! things stand, so it only sets the baseline; a song is sung for a CHANGE from
//! that baseline, and the broker marks a live publish not-retained for a
//! subscriber already listening. So a restart never sings the whole week back.
use std::collections::HashMap;

use apkaudio_contracts::{baremetal_io, tokens, topics};
use serde_json::Value;

use crate::compose::Mood;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    Connection,
    Error,
    Value,
    Trend,
    Window,
}

impl About {
    pub fn parse(word: &str) -> Option<About> {
        match word {
            "connection" => Some(About::Connection),
            "error" => Some(About::Error),
            "value" => Some(About::Value),
            "trend" => Some(About::Trend),
            "window" => Some(About::Window),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub about: About,
    pub mood: Mood,
    /// A name a person can sing: `DMM 34401A`.
    pub subject: String,
    /// The whole line: `the DMM 34401A failed`.
    pub line: String,
    /// A reading's recent history, when the tune should follow it.
    pub series: Vec<f64>,
}

impl Event {
    pub fn new(about: About, mood: Mood, subject: String, verb: &str) -> Self {
        let line = format!("the {subject} {verb}");
        Event { about, mood, subject, line, series: Vec::new() }
    }

    /// 0 recoveries and news, 1 warnings, 2 faults: compared with the Severity fader.
    pub fn rank(&self) -> u8 {
        match self.mood {
            Mood::Info | Mood::Good => 0,
            Mood::Warning => 1,
            Mood::Fault => 2,
        }
    }
}

/// One measurement, on its way to `trend.rs`.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// `visa/DMM/34401A/DevttyUSB0/meter_reading/value`
    pub key: String,
    pub subject: String,
    pub unit: &'static str,
    pub value: f64,
}

/// The config.ini words this module reads.
#[derive(Debug, Clone, PartialEq)]
pub struct Listen {
    pub state_leaves: Vec<String>,
    pub connection_skip: Vec<String>,
    pub value_leaves: Vec<String>,
    /// Reading leaves that carry the instrument's own error queue answer
    /// (`-113,"Undefined header"`): each model's GUI names its query.
    pub error_leaves: Vec<String>,
}

fn list(v: Option<&str>) -> Vec<String> {
    v.unwrap_or("").split(',').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect()
}

impl Listen {
    pub fn from_section(section: &Value) -> Listen {
        let key = |k: &str| section.get(k).and_then(Value::as_str);
        Listen { state_leaves: list(key("state_leaves")), connection_skip: list(key("connection_skip")), value_leaves: list(key("value_leaves")), error_leaves: list(key("error_leaves")) }
    }

    fn is_value_leaf(&self, leaf: &str) -> bool {
        self.value_leaves.iter().any(|pattern| match pattern.strip_suffix('*') {
            Some(prefix) => leaf.starts_with(prefix),
            None => leaf == pattern,
        })
    }
}

/// The topics to subscribe to. Whole families, so a device or a plugin added
/// tomorrow sings without this list knowing it. Depth-bounded `+`s rather than
/// `Device/#`: that family carries thousands of messages a second and this
/// wants a few leaves of it.
pub fn subscriptions(listen: &Listen) -> Result<Vec<String>, String> {
    let e = |e: topics::TopicError| format!("{e:?}");
    let family = |t: String| t.rsplit_once('/').map(|(head, _)| format!("{head}/#")).unwrap_or(t);
    let any_module = |t: String| t.replace("/singer/", "/+/");
    let device = format!("{}/System/Protocols/+/Device", topics::ROOT);
    let mut out = vec![
        family(topics::capture("RedFlag", "any").map_err(e)?),
        any_module(baremetal_io::module_incoming(crate::MODULE, "state").map_err(e)?.0),
        any_module(baremetal_io::module_incoming(crate::MODULE, "selftest_report").map_err(e)?.0),
        format!("{}/System/Log/+/error", topics::ROOT),
        // Every open problem on the bench (ROAD-3695): the SDK's retained
        // ProblemRecords, whoever raised them — the shell, a softapp, a plugin.
        format!("{}/System/Problems/#", topics::ROOT),
        format!("{device}/+/+/+/Reading/#"),
    ];
    for leaf in &listen.state_leaves {
        for depth in ["+", "+/+", "+/+/+"] {
            out.push(format!("{device}/{depth}/{leaf}"));
        }
    }
    Ok(out)
}

/// A device id as words: the protocol and the serial are not what a person
/// calls it. `visa/DMM/34401A/DevttyUSB0` → `DMM 34401A`.
pub fn spoken_name(device: &str) -> String {
    let parts: Vec<&str> = device.split(['/', ':']).filter(|p| !p.is_empty()).collect();
    let body: &[&str] = if parts.len() > 2 { &parts[1..] } else { &parts };
    let kept: Vec<&str> = body.iter().copied().filter(|p| !unspeakable(p)).collect();
    let name = if kept.is_empty() { parts.first().copied().unwrap_or("device").to_string() } else { kept.join(" ") };
    name.replace('_', " ")
}

/// An address, a serial, a bus path: nothing a singer should spell out.
fn unspeakable(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    if lower.starts_with("dev") && token.len() > 3 && !lower.starts_with("device") {
        return true;
    }
    let hex = token.chars().all(|c| c.is_ascii_hexdigit() || c == '-' || c == '_');
    let digits = token.chars().filter(char::is_ascii_digit).count();
    (hex && token.len() >= 8) || digits >= 7 || token.contains('.')
}

/// The first few words of a message, as something singable. A quoted span
/// (`'*RST'`, `":MEAS:VOLT?"`) is a command or a path, not words: it is
/// dropped whole, and an apostrophe only counts inside a word (`isn't`), so
/// `slow '*RST' on visa/Power` never comes out as `slow ' rst' on visa power`.
fn gist(text: &str, words: usize) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut quote: Option<char> = None;
    let mut prev = ' ';
    for c in text.chars() {
        match quote {
            Some(q) if c == q => {
                quote = None;
                plain.push(' ');
            }
            Some(_) => {}
            // An opening quote stands after a space or at the start; one inside a word is an apostrophe.
            None if (c == '\'' || c == '"') && !prev.is_ascii_alphanumeric() => quote = Some(c),
            None => plain.push(c),
        }
        prev = c;
    }
    // An unclosed quote was not a quote after all: fall back to the whole text.
    let source = if quote.is_some() { text } else { plain.as_str() };
    source
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '\''))
        .map(|w| w.trim_matches('\''))
        .filter(|w| !w.is_empty())
        .take(words)
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// An instrument's error text out of `-113,"Undefined header"`, however wrapped.
/// `+0,"No error"` is the queue saying it is empty: not an error at all.
pub fn scpi_error(text: &str) -> Option<String> {
    let start = text.find(['+', '-'])?;
    let (code, rest) = text[start..].split_once(',')?;
    let number: i64 = code.trim().parse().ok()?;
    if number == 0 {
        return None;
    }
    let said = rest.split('"').nth(1).unwrap_or(rest);
    let words = gist(said, 6);
    (!words.is_empty()).then_some(words)
}

/// The value out of `{"value": …}`, or the payload itself.
fn payload_value(payload: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(payload).ok()?.trim();
    if text.is_empty() {
        return None;
    }
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(m)) => match m.get("value")? {
            Value::String(s) => Some(s.clone()),
            other => Some(other.to_string()),
        },
        Ok(Value::String(s)) => Some(s),
        Ok(other) => Some(other.to_string()),
        Err(_) => Some(text.to_string()),
    }
}

/// `9.9E37` is how an instrument says overload; it is not a measurement.
const OVERLOAD: f64 = 9e36;

fn unit_of(leaf: &str) -> &'static str {
    let l = leaf.to_ascii_lowercase();
    if l.contains("volt") {
        "volts"
    } else if l.contains("curr") {
        "amps"
    } else if l.contains("power") {
        "watts"
    } else if l.contains("resist") {
        "ohms"
    } else if l.contains("freq") {
        "hertz"
    } else {
        ""
    }
}

/// A measurement in this topic, or nothing. Retained ones count too: where a
/// reading stood before a restart is still where its trend starts.
pub fn reading(topic: &str, payload: &[u8], listen: &Listen) -> Option<Reading> {
    let (head, leaf) = topic.split_once("/Reading/")?;
    if !listen.is_value_leaf(leaf) {
        return None;
    }
    let (_, device) = head.split_once("/System/Protocols/")?;
    let device = device.replacen("/Device/", "/", 1);
    let value: f64 = payload_value(payload)?.trim().parse().ok()?;
    if !value.is_finite() || value.abs() >= OVERLOAD {
        return None;
    }
    Some(Reading { key: format!("{device}/{leaf}"), subject: spoken_name(&device), unit: unit_of(leaf), value })
}

/// Keeps what each source last said, and answers what changed.
#[derive(Default)]
pub struct Watcher {
    flags: HashMap<i64, bool>,
    device_words: HashMap<String, String>,
    states: HashMap<String, String>,
    verdicts: HashMap<String, String>,
    errors: HashMap<String, String>,
    /// Problem topic → the name it was sung under, for "is fine again".
    problems: HashMap<String, String>,
}

impl Watcher {
    pub fn take(&mut self, topic: &str, payload: &[u8], retained: bool, listen: &Listen) -> Option<Event> {
        let segments: Vec<&str> = topic.split('/').collect();
        match segments.as_slice() {
            [_, "System", "Captures", "RedFlag", ..] => self.red_flag(payload, retained),
            [_, "System", "Log", source, "error"] => log_error(source, payload, retained),
            [_, "System", "Problems", source, _key] => self.problem(topic, source, payload, retained),
            [_, "System", "Protocols", module, "incoming", "state"] => self.plugin_state(module, payload, retained),
            [_, "System", "Protocols", module, "incoming", "selftest_report"] => self.selftest(module, payload, retained),
            [_, "System", "Protocols", protocol, "Device", rest @ ..] if rest.len() >= 2 => {
                let leaf = rest[rest.len() - 1];
                if rest.len() >= 3 && rest[rest.len() - 2] == "Reading" && listen.error_leaves.iter().any(|l| l == leaf) {
                    return self.instrument_error(protocol, &rest[..rest.len() - 2], payload, retained);
                }
                if listen.state_leaves.iter().any(|l| l == leaf) && !listen.connection_skip.iter().any(|p| p == protocol) {
                    return self.device_state(protocol, &rest[..rest.len() - 1], payload, retained);
                }
                None
            }
            _ => None,
        }
    }

    fn red_flag(&mut self, payload: &[u8], retained: bool) -> Option<Event> {
        let doc: Value = serde_json::from_slice(payload).ok()?;
        let id = doc.get("id")?.as_i64()?;
        let closed = doc.get("closed").is_some_and(|c| !c.is_null()) || doc.get("status").and_then(Value::as_str) == Some("closed");
        let before = self.flags.insert(id, closed);
        if retained {
            return None;
        }
        let name = spoken_name(doc.get("device")?.as_str()?);
        // The instrument's own words, when the ticket quotes them.
        // `why` is the plugin's sentence; only two parts of it are singable: the
        // instrument's own SCPI words after `says:`, or that it is not answering.
        // Glued on bare they read "failed undefined header", so each gets its clause.
        let why = doc.get("why").and_then(Value::as_str).unwrap_or("");
        let said = why.split_once("says:").and_then(|(_, w)| scpi_error(w));
        let because = match said {
            Some(s) => format!(", it says {s}"),
            None if why.contains("not answering") => ", it is not answering".to_string(),
            None => String::new(),
        };
        match (before, closed) {
            // A ticket that already stands open has only been counted again.
            (Some(false), false) | (Some(true), true) | (None, true) => None,
            (Some(false), true) => Some(Event::new(About::Error, Mood::Good, name, "is fine again")),
            (_, false) => {
                let kind = doc.get("kind").and_then(Value::as_str).unwrap_or("");
                let (mood, verb) = match kind {
                    "slow" => (Mood::Warning, "is running slow".to_string()),
                    "refused" => (Mood::Fault, format!("refused a command{because}")),
                    "timeout" | "timed_out" | "timedout" => (Mood::Fault, format!("timed out{because}")),
                    "failed" => (Mood::Fault, format!("failed{because}")),
                    _ => (Mood::Warning, "has a problem".to_string()),
                };
                Some(Event::new(About::Error, mood, name, &verb))
            }
        }
    }

    /// A ProblemRecord raised (sung once, in the catalogue's title), raised
    /// again (counted, not sung), or cleared by its tombstone (sung as fine
    /// again). What the broker held on connect is the baseline, never sung.
    fn problem(&mut self, topic: &str, source: &str, payload: &[u8], retained: bool) -> Option<Event> {
        if payload.iter().all(u8::is_ascii_whitespace) {
            let name = self.problems.remove(topic)?;
            return (!retained).then(|| Event::new(About::Error, Mood::Good, name, "is fine again"));
        }
        let doc: Value = serde_json::from_slice(payload).ok()?;
        let code = doc.get("code")?.as_str()?;
        let subject = doc.get("subject").and_then(Value::as_str).filter(|s| !s.is_empty() && s.len() <= 40);
        let name = subject.map_or_else(|| source.replace(['_', '-'], " "), |s| spoken_name(s));
        let before = self.problems.insert(topic.to_string(), name.clone());
        if retained || before.is_some() {
            return None;
        }
        let p = apkaudio_contracts::problems::problem(code);
        let title = p.title.trim_end_matches('.').to_lowercase();
        let mood = if p.retry { Mood::Warning } else { Mood::Fault };
        Some(Event::new(About::Error, mood, name, &format!("has a problem: {title}")))
    }

    fn instrument_error(&mut self, protocol: &str, path: &[&str], payload: &[u8], retained: bool) -> Option<Event> {
        let device = format!("{protocol}/{}", path.join("/"));
        let said = scpi_error(&payload_value(payload)?).unwrap_or_default();
        let before = self.errors.insert(device.clone(), said.clone());
        if retained || said.is_empty() || before.as_deref() == Some(said.as_str()) {
            return None;
        }
        Some(Event::new(About::Error, Mood::Fault, spoken_name(&device), &format!("says {said}")))
    }

    fn device_state(&mut self, protocol: &str, path: &[&str], payload: &[u8], retained: bool) -> Option<Event> {
        let device = format!("{protocol}/{}", path.join("/"));
        let word = payload_value(payload)?.trim().to_lowercase();
        if word.is_empty() {
            return None;
        }
        let before = self.device_words.insert(device.clone(), word.clone());
        if retained {
            return None;
        }
        let tone = |w: &str| tokens::state_tone(w);
        let name = spoken_name(&device);
        match before.as_deref().map(tone) {
            Some("dead") if tone(&word) == "good" => Some(Event::new(About::Connection, Mood::Good, name, "connected")),
            None if tone(&word) == "good" => Some(Event::new(About::Connection, Mood::Good, name, "connected")),
            Some(was) if was != "dead" && tone(&word) == "dead" => Some(Event::new(About::Connection, Mood::Fault, name, "lost its connection")),
            _ => None,
        }
    }

    fn plugin_state(&mut self, module: &str, payload: &[u8], retained: bool) -> Option<Event> {
        if module == crate::MODULE {
            return None;
        }
        let word = std::str::from_utf8(payload).ok()?.trim().trim_matches('"').to_string();
        if word.is_empty() {
            return None;
        }
        let before = self.states.insert(module.to_string(), word.clone());
        if retained {
            return None;
        }
        let was = before?;
        let down = |w: &str| w == "unavailable";
        match (down(&was), down(&word)) {
            (false, true) => Some(Event::new(About::Connection, Mood::Warning, format!("{module} plugin"), "went away")),
            (true, false) => Some(Event::new(About::Connection, Mood::Good, format!("{module} plugin"), "came back")),
            _ => None,
        }
    }

    fn selftest(&mut self, module: &str, payload: &[u8], retained: bool) -> Option<Event> {
        let doc: Value = serde_json::from_slice(payload).ok()?;
        let verdict = doc.get("verdict")?.as_str()?.to_string();
        let before = self.verdicts.insert(module.to_string(), verdict.clone());
        if retained || before.as_deref() == Some(verdict.as_str()) {
            return None;
        }
        match (before.as_deref(), verdict.as_str()) {
            (Some("fail"), "pass") => Some(Event::new(About::Error, Mood::Good, format!("{module} self test"), "passed again")),
            (_, "fail") => Some(Event::new(About::Error, Mood::Fault, format!("{module} self test"), "failed")),
            _ => None,
        }
    }
}

/// The red-flag book logs every ticket it opens or bumps as a LogLine on
/// `System/Log/red-flags/error`; the ticket itself is the RedFlag capture slot,
/// which `red_flag` already sings. The log copy is the same event said again.
const RED_FLAG_LOG_SOURCE: &str = "red-flags";

fn log_error(source: &str, payload: &[u8], retained: bool) -> Option<Event> {
    if retained || source == RED_FLAG_LOG_SOURCE {
        return None;
    }
    let text = std::str::from_utf8(payload).ok()?;
    // A reporter's raise twin ("problem <code> — …" with that code) is the
    // problem record said again: the Problems family sings it, once.
    if let Ok(Value::Object(m)) = serde_json::from_str::<Value>(text) {
        let msg = m.get("message").and_then(Value::as_str).unwrap_or("");
        if m.get("code").and_then(Value::as_str).is_some_and(|c| msg.starts_with(&format!("problem {c}"))) {
            return None;
        }
    }
    let (message, subject) = match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(m)) => (
            ["message", "msg", "text", "error"].iter().find_map(|k| m.get(*k)?.as_str().map(str::to_string)).unwrap_or_default(),
            // A LogLine about a device names it; sing the device, not the reporter.
            m.get("subject").and_then(Value::as_str).filter(|s| !s.is_empty() && s.len() <= 80).map(spoken_name),
        ),
        _ => (text.to_string(), None),
    };
    let words = gist(&message, 6);
    if words.is_empty() {
        return None;
    }
    let name = subject.unwrap_or_else(|| source.replace(['_', '-'], " "));
    Some(Event::new(About::Error, Mood::Fault, name, &format!("logged {words}")))
}

/// What the bench has been through since the last tune of the day.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Day {
    pub faults: u64,
    pub warnings: u64,
    pub recoveries: u64,
    pub worst: HashMap<String, u64>,
    /// The last few trends, in their own words.
    pub trends: Vec<String>,
}

impl Day {
    pub fn count(&mut self, e: &Event) {
        match e.about {
            About::Trend => {
                self.trends.retain(|t| t != &e.line);
                self.trends.push(e.line.clone());
                if self.trends.len() > 2 {
                    self.trends.remove(0);
                }
            }
            About::Value | About::Window => {}
            About::Connection | About::Error => match e.mood {
                Mood::Fault => {
                    self.faults += 1;
                    *self.worst.entry(e.subject.clone()).or_insert(0) += 1;
                }
                Mood::Warning => self.warnings += 1,
                Mood::Good | Mood::Info => self.recoveries += 1,
            },
        }
    }

    pub fn to_json(&self) -> Value {
        serde_json::json!({"faults": self.faults, "warnings": self.warnings, "recoveries": self.recoveries, "worst": self.worst, "trends": self.trends})
    }

    pub fn from_json(v: &Value) -> Day {
        let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
        let worst = v
            .get("worst")
            .and_then(Value::as_object)
            .map(|m| m.iter().filter_map(|(k, c)| Some((k.clone(), c.as_u64()?))).collect())
            .unwrap_or_default();
        let trends = v.get("trends").and_then(Value::as_array).map(|a| a.iter().filter_map(|t| t.as_str().map(str::to_string)).collect()).unwrap_or_default();
        Day { faults: n("faults"), warnings: n("warnings"), recoveries: n("recoveries"), worst, trends }
    }

    /// The tune of the day: its words and its mood.
    pub fn lyric(&self) -> (String, Mood) {
        if self.faults + self.warnings + self.recoveries == 0 && self.trends.is_empty() {
            return ("today the bench was quiet and all is well".to_string(), Mood::Good);
        }
        let mut lines = Vec::new();
        if self.faults > 0 {
            lines.push(format!("{} {}", self.faults, plural(self.faults, "fault")));
        }
        if self.warnings > 0 {
            lines.push(format!("{} {}", self.warnings, plural(self.warnings, "warning")));
        }
        if self.recoveries > 0 {
            lines.push(format!("{} {} came back", self.recoveries, plural(self.recoveries, "thing")));
        }
        let mut lyric = if lines.is_empty() { "today".to_string() } else { format!("today the bench had {}", lines.join(" and ")) };
        // Ties go to the alphabet, so the same day always sings the same song.
        let mut names: Vec<(&String, &u64)> = self.worst.iter().collect();
        names.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        if let Some((name, _)) = names.first() {
            lyric.push_str(&format!(" the {name} failed the most"));
        }
        for trend in &self.trends {
            lyric.push(' ');
            lyric.push_str(trend);
        }
        let mood = if self.faults > 0 { Mood::Fault } else if self.warnings > 0 { Mood::Warning } else { Mood::Good };
        (lyric, mood)
    }
}

fn plural(n: u64, word: &str) -> String {
    if n == 1 { word.to_string() } else { format!("{word}s") }
}

/// What a batch of events sings: the worst first, by name, then a count.
/// The series of the event it opens with is the one the tune can follow.
pub fn batch_lyric(events: &[Event], named: usize) -> Option<(String, Mood, Vec<f64>)> {
    let mut sorted: Vec<&Event> = events.iter().collect();
    sorted.sort_by_key(|e| std::cmp::Reverse(e.rank()));
    let worst = sorted.first()?;
    let mut lines: Vec<String> = Vec::new();
    for e in &sorted {
        if lines.len() < named.max(1) && !lines.contains(&e.line) {
            lines.push(e.line.clone());
        }
    }
    let mut lyric = lines.join(" and ");
    let distinct = {
        let mut all: Vec<&String> = events.iter().map(|e| &e.line).collect();
        all.sort();
        all.dedup();
        all.len()
    };
    let rest = distinct.saturating_sub(lines.len());
    if rest > 0 {
        lyric.push_str(&format!(" and {rest} more"));
    }
    Some((lyric, worst.mood, worst.series.clone()))
}

/// Every distinct line in a batch, worst first, at most `max`: what "and N more"
/// stands for, so the page can show what actually failed (owner 2026-11-11:
/// "it sang an error of 42 problems... but i have no idea what failed").
pub fn batch_lines(events: &[Event], max: usize) -> Vec<String> {
    let mut sorted: Vec<&Event> = events.iter().collect();
    sorted.sort_by_key(|e| std::cmp::Reverse(e.rank()));
    let mut lines: Vec<String> = Vec::new();
    for e in sorted {
        if lines.len() >= max {
            break;
        }
        if !lines.contains(&e.line) {
            lines.push(e.line.clone());
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLAG: &str = "APK.audio/System/Captures/RedFlag/visa-DMM-34401A-DevttyUSB0";
    const STATE: &str = "APK.audio/System/Protocols/visa/incoming/state";
    const TEST: &str = "APK.audio/System/Protocols/visa/incoming/selftest_report";
    const DEVICE: &str = "APK.audio/System/Protocols/visa/Device/DMM/34401A/DevttyUSB0/status";
    const ERROR: &str = "APK.audio/System/Protocols/visa/Device/DMM/34401A/DevttyUSB0/Reading/Read_Error";
    const VALUE: &str = "APK.audio/System/Protocols/visa/Device/DMM/34401A/DevttyUSB0/Reading/meter_reading/value";

    fn listen() -> Listen {
        Listen {
            state_leaves: vec!["status".into(), "state".into(), "presence".into()],
            connection_skip: vec!["wifi".into()],
            value_leaves: vec!["meter_reading/value".into(), "MEASure_*".into()],
            error_leaves: vec!["Read_Error".into(), "Error".into(), "Get_Error".into(), "Get_Error_Queue".into()],
        }
    }

    fn flag(id: i64, kind: &str, closed: Option<f64>) -> Vec<u8> {
        serde_json::json!({"id": id, "device": "visa/DMM/34401A/DevttyUSB0", "kind": kind, "closed": closed}).to_string().into_bytes()
    }

    fn take(w: &mut Watcher, t: &str, p: &[u8], retained: bool) -> Option<Event> {
        w.take(t, p, retained, &listen())
    }

    #[test]
    fn subscriptions_are_bounded_families() {
        let subs = subscriptions(&listen()).unwrap();
        for want in [
            "APK.audio/System/Captures/RedFlag/#",
            "APK.audio/System/Protocols/+/incoming/state",
            "APK.audio/System/Protocols/+/incoming/selftest_report",
            "APK.audio/System/Log/+/error",
            "APK.audio/System/Problems/#",
            "APK.audio/System/Protocols/+/Device/+/+/+/Reading/#",
            "APK.audio/System/Protocols/+/Device/+/+/+/status",
            "APK.audio/System/Protocols/+/Device/+/presence",
        ] {
            assert!(subs.iter().any(|s| s == want), "{want} not in {subs:?}");
        }
        assert!(!subs.iter().any(|s| s.ends_with("/Device/#")), "the firehose is not for this");
    }

    #[test]
    fn device_ids_become_what_a_person_calls_them() {
        assert_eq!(spoken_name("visa/DMM/34401A/DevttyUSB0"), "DMM 34401A");
        assert_eq!(spoken_name("visa/Oscilloscope/54641D/Dev76"), "Oscilloscope 54641D");
        assert_eq!(spoken_name("playstation/B41F4D477C99"), "playstation");
        assert_eq!(spoken_name("chromecast/Speaker/Basement_speaker"), "Speaker Basement speaker");
    }

    #[test]
    fn the_past_on_connect_sings_nothing_but_sets_the_baseline() {
        let mut w = Watcher::default();
        assert_eq!(take(&mut w, FLAG, &flag(1, "failed", None), true), None);
        assert_eq!(take(&mut w, STATE, b"unavailable", true), None);
        assert_eq!(take(&mut w, TEST, br#"{"verdict":"fail"}"#, true), None);
        assert_eq!(take(&mut w, DEVICE, b"offline", true), None);
        assert_eq!(take(&mut w, ERROR, br#"{"value":"-113,\"Undefined header\""}"#, true), None);
        // The same words live: still nothing has changed.
        assert_eq!(take(&mut w, STATE, b"unavailable", false), None);
        assert_eq!(take(&mut w, TEST, br#"{"verdict":"fail"}"#, false), None);
        assert_eq!(take(&mut w, DEVICE, b"offline", false), None);
        assert_eq!(take(&mut w, ERROR, br#"{"value":"-113,\"Undefined header\""}"#, false), None);
    }

    #[test]
    fn a_device_connecting_and_losing_it_each_sing() {
        let mut w = Watcher::default();
        take(&mut w, DEVICE, b"online", true);
        let lost = take(&mut w, DEVICE, b"offline", false).unwrap();
        assert_eq!((lost.about, lost.mood, lost.line.as_str()), (About::Connection, Mood::Fault, "the DMM 34401A lost its connection"));
        let back = take(&mut w, DEVICE, br#"{"value":"online"}"#, false).unwrap();
        assert_eq!((back.mood, back.line.as_str()), (Mood::Good, "the DMM 34401A connected"));
        assert_eq!(take(&mut w, DEVICE, b"online", false), None, "still connected is not news");
    }

    #[test]
    fn a_device_never_heard_of_connecting_is_news() {
        let mut w = Watcher::default();
        assert_eq!(take(&mut w, DEVICE, b"online", false).unwrap().mood, Mood::Good);
    }

    #[test]
    fn a_phone_walking_past_is_not_news() {
        let mut w = Watcher::default();
        assert_eq!(take(&mut w, "APK.audio/System/Protocols/wifi/Device/ab/cd/status", b"online", false), None);
    }

    #[test]
    fn a_new_red_flag_sings_once_with_the_instruments_words_and_its_closing_once() {
        let mut w = Watcher::default();
        let doc = serde_json::json!({"id": 5, "device": "visa/DMM/34401A/Dev0", "kind": "failed", "closed": null,
                                      "why": "read error 15 — instrument says: -113,\"Undefined header\""});
        let e = take(&mut w, FLAG, doc.to_string().as_bytes(), false).unwrap();
        assert_eq!(e.mood, Mood::Fault);
        assert_eq!(e.line, "the DMM 34401A failed, it says undefined header");
        assert_eq!(take(&mut w, FLAG, doc.to_string().as_bytes(), false), None, "counted again is not news");
        let ok = take(&mut w, FLAG, &flag(5, "failed", Some(9.0)), false).unwrap();
        assert_eq!(ok.mood, Mood::Good);
    }

    // Real payloads, copied off the bench's broker 2026-11-11 (ROAD-3715).
    const LCR_FLAG: &str = r#"{"id":956,"opened":1794451545.3175511,"last":1794451815.739563,"closed":null,"device":"visa/LCR/4263A/Dev711","resource":"TCPIP::44.44.44.222::gpib7,11::INSTR","command":"INP?","kind":"failed","code":"visa_command_failed","why":"read error 15 \u2014 instrument says: -113,\"Undefined header\" | -420,\"Query UNTERMINATED\"","elapsed_ms":5267,"worst_ms":5478,"limit_ms":1500,"count":12,"status":"open","note":null}"#;
    const POWER_FLAG: &str = r#"{"id":952,"opened":1794449110.9807522,"last":1794449110.9807522,"closed":null,"device":"visa/Power/66104A/Dev730-5","resource":"TCPIP::44.44.44.222::gpib7,30,5::INSTR","command":"*TST?","kind":"failed","code":"visa_command_failed","why":"write error 15 \u2014 :SYSTem:ERRor? did not answer either (write error 15) \u2014 the instrument is not answering","elapsed_ms":30351,"worst_ms":30351,"limit_ms":10000,"count":1,"status":"open","note":null}"#;
    const SLOW_FLAG: &str = r#"{"id":590,"opened":1794027623.782049,"last":1794448873.563335,"closed":null,"device":"visa/DMM/34401A/DevttyUSB0","resource":"ASRL/dev/ttyUSB0::INSTR","command":"*TST?","kind":"slow","code":"visa_command_slow","why":"took 16211 ms, over the 10000 ms a bulk transfer may take","elapsed_ms":16211,"worst_ms":16515,"limit_ms":10000,"count":11,"status":"open","note":null}"#;

    #[test]
    fn red_flag_family_real_payloads_sing_whole_sentences() {
        let flag = "APK.audio/System/Captures/RedFlag/x";
        let mut w = Watcher::default();
        assert_eq!(take(&mut w, flag, LCR_FLAG.as_bytes(), false).unwrap().line, "the LCR 4263A failed, it says undefined header");
        assert_eq!(take(&mut w, flag, POWER_FLAG.as_bytes(), false).unwrap().line, "the Power 66104A failed, it is not answering");
        let slow = take(&mut w, flag, SLOW_FLAG.as_bytes(), false).unwrap();
        assert_eq!((slow.line.as_str(), slow.mood), ("the DMM 34401A is running slow", Mood::Warning));
    }

    #[test]
    fn red_flag_log_twin_is_not_sung_again() {
        // What red_flags.py `_log_error` publishes for the slow *RST ticket the Singer sang as
        // "the red flags logged slow ' rst' on visa power".
        let t = "APK.audio/System/Log/red-flags/error";
        let line = r#"{"schemaVersion":1,"ts":"2026-11-11T22:41:13.000Z","source":"red-flags","level":"error","message":"slow '*RST' on visa/Power/66104A/Dev730-5 (3\u00d7) \u2014 took 3386 ms, over the 1500 ms an ordinary command may take","code":"visa_command_slow","subject":"visa/Power/66104A/Dev730-5","detail":"{}"}"#;
        let mut w = Watcher::default();
        assert_eq!(take(&mut w, t, line.as_bytes(), false), None);
    }

    #[test]
    fn a_log_line_about_a_device_sings_the_device_and_drops_quoted_commands() {
        let t = "APK.audio/System/Log/visa/error";
        let line = r#"{"schemaVersion":1,"ts":"2026-11-11T22:41:13.000Z","source":"visa","level":"error","message":"write ':MEAS:VOLT?' refused: bus busy","subject":"visa/DMM/34401A/DevttyUSB0"}"#;
        let mut w = Watcher::default();
        assert_eq!(take(&mut w, t, line.as_bytes(), false).unwrap().line, "the DMM 34401A logged write refused bus busy");
    }

    #[test]
    fn every_models_error_query_leaf_sings_the_instruments_words() {
        // Leaf names off the bench's broker 2026-11-11: the 6060B says Error, the 54641D Get_Error,
        // the 33220A/4263A Get_Error_Queue, the 34401A/66xxxA Read_Error. Only Read_Error used to sing.
        let mut w = Watcher::default();
        for (dev, leaf) in [("Load/6060B/Dev722", "Error"), ("Oscilloscope/54641D/Dev716", "Get_Error"),
                            ("LCR/4263A/Dev711", "Get_Error_Queue"), ("DMM/34401A/DevttyUSB0", "Read_Error")] {
            let t = format!("APK.audio/System/Protocols/visa/Device/{dev}/Reading/{leaf}");
            let quiet = r#"{"origin":"visa","schemaVersion":1.0,"ts":"2026-11-12T01:45:26.254Z","value":"+0,\"No error\""}"#;
            assert_eq!(take(&mut w, &t, quiet.as_bytes(), false), None, "{leaf}: an empty queue says nothing");
            let said = r#"{"origin":"visa","schemaVersion":1.0,"ts":"2026-11-12T01:45:26.254Z","value":"-113,\"Undefined header\""}"#;
            let e = take(&mut w, &t, said.as_bytes(), false).unwrap_or_else(|| panic!("{leaf} sang nothing"));
            assert!(e.line.ends_with("says undefined header"), "{leaf}: {}", e.line);
        }
    }

    #[test]
    fn gist_keeps_apostrophes_inside_words_only() {
        assert_eq!(gist("slow '*RST' on visa/Power", 6), "slow on visa power");
        assert_eq!(gist("it isn't answering", 6), "it isn't answering");
        assert_eq!(gist("the 'unclosed quote stays", 6), "the unclosed quote stays");
        assert_eq!(gist("say \"*IDN?\" then", 6), "say then");
    }

    #[test]
    fn slow_is_a_warning() {
        let mut w = Watcher::default();
        assert_eq!(take(&mut w, FLAG, &flag(6, "slow", None), false).unwrap().mood, Mood::Warning);
    }

    #[test]
    fn an_instrument_says_its_own_error_once_and_an_empty_queue_says_nothing() {
        let mut w = Watcher::default();
        assert_eq!(take(&mut w, ERROR, br#"{"value":"+0,\"No error\""}"#, false), None);
        let e = take(&mut w, ERROR, br#"{"value":"-222,\"Data out of range\""}"#, false).unwrap();
        assert_eq!(e.about, About::Error);
        assert_eq!(e.line, "the DMM 34401A says data out of range");
        assert_eq!(take(&mut w, ERROR, br#"{"value":"-222,\"Data out of range\""}"#, false), None);
        assert_eq!(take(&mut w, ERROR, br#"{"value":"+0,\"No error\""}"#, false), None);
        assert!(take(&mut w, ERROR, br#"{"value":"-222,\"Data out of range\""}"#, false).is_some(), "it came back");
    }

    #[test]
    fn scpi_errors_read_however_they_are_wrapped() {
        assert_eq!(scpi_error("+0,\"No error\""), None);
        assert_eq!(scpi_error(" -113,\"Undefined header\" | -420,\"Query UNTERMINATED\"").as_deref(), Some("undefined header"));
        assert_eq!(scpi_error("no comma"), None);
        assert_eq!(scpi_error("oops, -x"), None);
    }

    #[test]
    fn the_log_sings_its_error_level_live_only() {
        let t = "APK.audio/System/Log/web_osapi/error";
        let mut w = Watcher::default();
        assert_eq!(take(&mut w, t, br#"{"message":"disk full"}"#, true), None);
        assert_eq!(take(&mut w, t, br#"{"message":"disk full"}"#, false).unwrap().line, "the web osapi logged disk full");
        assert_eq!(take(&mut w, t, b"plain words here", false).unwrap().line, "the web osapi logged plain words here");
    }

    #[test]
    fn a_problem_sings_once_in_the_catalogues_words_and_its_clearing_once() {
        let t = "APK.audio/System/Problems/visa/timeout-1a2b3c4d";
        let rec = |n: u64| serde_json::json!({"schemaVersion": 1, "code": "timeout", "source": "visa", "key": "timeout-1a2b3c4d",
            "raised_at": "2026-11-11T14:00:00.000Z", "last_at": "2026-11-11T14:00:00.000Z", "count": n,
            "subject": "visa/DMM/34401A/DevttyUSB0"}).to_string().into_bytes();
        let mut w = Watcher::default();
        let held = "APK.audio/System/Problems/os-shell/fetch_failed";
        assert_eq!(take(&mut w, held, br#"{"code":"fetch_failed","source":"os-shell","key":"fetch_failed","last_at":"2026-11-11T13:00:00Z","count":1}"#, true), None);
        let e = take(&mut w, t, &rec(1), false).expect("a new problem is news");
        assert_eq!(e.line, "the DMM 34401A has a problem: no answer in time");
        assert_eq!(take(&mut w, t, &rec(2), false), None, "raised again is counted, not sung");
        let ok = take(&mut w, t, b"", false).expect("its clearing is news");
        assert_eq!((ok.line.as_str(), ok.mood), ("the DMM 34401A is fine again", Mood::Good));
        assert_eq!(take(&mut w, t, b"", false), None, "a tombstone for nothing held is not news");
        assert_eq!(take(&mut w, held, b"", true), None, "a retained clearing on connect is the baseline");
    }

    #[test]
    fn a_reporters_raise_twin_on_the_log_is_not_sung_twice() {
        let t = "APK.audio/System/Log/visa/error";
        let mut w = Watcher::default();
        assert_eq!(take(&mut w, t, r#"{"message":"problem timeout — HP 34401A","code":"timeout"}"#.as_bytes(), false), None);
        assert!(take(&mut w, t, br#"{"message":"500 on /api/x: boom","code":"http_server_error"}"#, false).is_some());
    }

    #[test]
    fn a_plugin_going_and_coming_sings_each_change() {
        let mut w = Watcher::default();
        take(&mut w, STATE, b"available", true);
        assert_eq!(take(&mut w, STATE, b"unavailable", false).unwrap().line, "the visa plugin went away");
        assert_eq!(take(&mut w, STATE, b"available", false).unwrap().line, "the visa plugin came back");
        assert_eq!(take(&mut w, STATE, b"partial", false), None);
    }

    #[test]
    fn a_plugin_first_heard_live_has_no_change_to_sing() {
        let mut w = Watcher::default();
        assert_eq!(take(&mut w, STATE, b"unavailable", false), None);
    }

    #[test]
    fn the_singers_own_will_is_not_news() {
        let mut w = Watcher::default();
        let own = "APK.audio/System/Protocols/singer/incoming/state";
        take(&mut w, own, b"available", true);
        assert_eq!(take(&mut w, own, b"unavailable", false), None);
    }

    #[test]
    fn a_self_test_sings_when_its_verdict_changes() {
        let mut w = Watcher::default();
        take(&mut w, TEST, br#"{"verdict":"pass"}"#, true);
        assert_eq!(take(&mut w, TEST, br#"{"verdict":"pass"}"#, false), None);
        assert_eq!(take(&mut w, TEST, br#"{"verdict":"fail"}"#, false).unwrap().mood, Mood::Fault);
        assert_eq!(take(&mut w, TEST, br#"{"verdict":"pass"}"#, false).unwrap().mood, Mood::Good);
    }

    #[test]
    fn a_measurement_reads_with_its_name_and_unit() {
        let r = reading(VALUE, br#"{"origin":"visa:34401A","value":"+1.25E+00"}"#, &listen()).unwrap();
        assert_eq!(r.value, 1.25);
        assert_eq!(r.subject, "DMM 34401A");
        assert_eq!(r.key, "visa/DMM/34401A/DevttyUSB0/meter_reading/value");
        let v = reading("APK.audio/System/Protocols/visa/Device/DMM/34401A/Dev0/Reading/MEASure_Voltage_DC", br#"{"value":"3.3"}"#, &listen()).unwrap();
        assert_eq!(v.unit, "volts");
    }

    #[test]
    fn a_setting_or_an_overload_is_not_a_measurement() {
        assert_eq!(reading("APK.audio/System/Protocols/visa/Device/DMM/34401A/Dev0/Reading/Get_Voltage_Range", br#"{"value":"10"}"#, &listen()), None);
        assert_eq!(reading(VALUE, br#"{"value":"+9.90000000E+37"}"#, &listen()), None, "overload");
        assert_eq!(reading(VALUE, br#"{"value":"not a number"}"#, &listen()), None);
        assert_eq!(reading(DEVICE, b"online", &listen()), None);
    }

    #[test]
    fn rubbish_on_the_bus_is_ignored() {
        let mut w = Watcher::default();
        for p in [&b""[..], b"not json", b"[]", b"{}", &[0xff, 0xfe]] {
            assert_eq!(take(&mut w, FLAG, p, false), None);
            assert_eq!(take(&mut w, TEST, p, false), None);
            assert_eq!(take(&mut w, ERROR, p, false), None);
            assert_eq!(reading(VALUE, p, &listen()), None);
        }
        assert_eq!(take(&mut w, "APK.audio/something/else", b"x", false), None);
    }

    fn ev(m: Mood, s: &str) -> Event {
        Event::new(About::Error, m, s.to_string(), "failed")
    }

    #[test]
    fn a_batch_sings_the_worst_first_and_counts_the_rest() {
        let (lyric, mood, _) = batch_lyric(&[ev(Mood::Good, "load"), ev(Mood::Fault, "scope"), ev(Mood::Fault, "dmm"), ev(Mood::Warning, "psu")], 2).unwrap();
        assert_eq!(mood, Mood::Fault);
        assert_eq!(lyric, "the scope failed and the dmm failed and 2 more");
        assert!(batch_lyric(&[], 2).is_none());
    }

    #[test]
    fn the_same_thing_ten_times_is_one_line_not_eight_more() {
        let many: Vec<Event> = (0..10).map(|_| ev(Mood::Fault, "scope")).collect();
        assert_eq!(batch_lyric(&many, 2).unwrap().0, "the scope failed");
    }

    #[test]
    fn the_tune_of_the_day_reports_the_day() {
        let quiet = Day::default().lyric();
        assert_eq!(quiet.1, Mood::Good);
        assert!(quiet.0.contains("quiet"));
        let mut day = Day::default();
        day.count(&ev(Mood::Fault, "scope"));
        day.count(&ev(Mood::Fault, "scope"));
        day.count(&ev(Mood::Fault, "dmm"));
        day.count(&ev(Mood::Warning, "psu"));
        let mut t = ev(Mood::Info, "load");
        t.about = About::Trend;
        t.line = "the load is rising".into();
        day.count(&t);
        let (lyric, mood) = day.lyric();
        assert_eq!(mood, Mood::Fault);
        assert_eq!(lyric, "today the bench had 3 faults and 1 warning the scope failed the most the load is rising");
        assert_eq!(Day::from_json(&day.to_json()), day);
    }

    #[test]
    fn batch_lines_lists_every_distinct_line_worst_first() {
        let ev = |line: &str, mood: Mood| Event { about: About::Error, mood, subject: String::new(), line: line.into(), series: Vec::new() };
        let events = vec![ev("the dmm failed", Mood::Warning), ev("the scope failed", Mood::Fault), ev("the dmm failed", Mood::Warning), ev("the psu failed", Mood::Info)];
        assert_eq!(batch_lines(&events, 50), vec!["the scope failed", "the dmm failed", "the psu failed"]);
        assert_eq!(batch_lines(&events, 1), vec!["the scope failed"]);
    }
}
