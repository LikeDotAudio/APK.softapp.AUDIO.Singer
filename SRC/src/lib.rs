// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! The bench sings what happened to it. A background worker: no page need be
//! open. Its page is only a remote control.
//!
//! ```text
//!   the bus (connections, errors, values, trends) + the shell (the window)
//!        ──▶ events::Watcher, trend::Trends
//!        ──▶ held until the Gap fader allows a song ──▶ compose ──▶ render ──▶ WAV
//!        ──▶ PUT on the file store ──▶ incoming/result {url, lyric, notes…}
//!        ──▶ (a chosen Cast speaker)                  ──▶ the OS shell plays it
//!   page ── outgoing/command {"set":{…}} ──▶ faders ──▶ incoming/detail (retained)
//!   page ── outgoing/job {"op":"sing"|"day"|"tell"} ──▶ the same road
//! ```
//!
//! RENDERED, THEN PLAYED. Not real time, by the owner's choice: a song takes a
//! second or so of CPU on its own thread and the bus loop is never held by it.

pub mod compose;
pub mod events;
pub mod harmony;
pub mod phoneme;
pub mod render;
pub mod self_test;
pub mod settings;
pub mod store;
pub mod trend;

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use apkaudio_contracts::{baremetal_io, topics};
use rumqttc::{Client, Event as MqttEvent, MqttOptions, Packet, QoS};
use serde_json::{Value, json};

use compose::{Given, Mood, Song};
/// How many of a batch's lines ride on the song's result (the page lists them);
/// bounded so the result stays well under the client's packet ceiling.
const BATCH_LINES_MAX: usize = 50;
use events::{About, Day, Event, Listen, Reading, Watcher};
use harmony::Engine;
use settings::Settings;

/// The token the bus knows this worker by. The same word as `[singer]`.
pub const MODULE: &str = "singer";
pub const TOOL: &str = "AUDIO.Singer";
pub const CONFIG_INI: &str = include_str!("../config.ini");

/// A Cast upload is a whole WAV in one publish.
const MAX_PACKET: usize = 16 * 1024 * 1024;
/// How long a fresh start waits for its own retained faders before standing the defaults.
const RESTORE_WAIT: Duration = Duration::from_secs(4);
const RECENT_SONGS: usize = 12;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub origin: String,
    pub path: String,
    pub put_timeout_s: u64,
    pub max_job_bytes: usize,
    pub max_text_chars: usize,
    pub max_notes: usize,
    pub max_song_s: f64,
    pub lyric_words: usize,
    pub max_sung_events: usize,
    pub listen: Listen,
    pub trend_min_samples: usize,
    pub trend_min_fit: f64,
    pub settle_s: f64,
}

impl Config {
    pub fn from_ini(text: &str) -> Self {
        let ini = apk_plugin_runner::ini_to_json(text);
        let key = |k: &str| ini.get(MODULE).and_then(|s| s.get(k)).and_then(Value::as_str).map(|v| v.trim().to_string());
        fn num<T: std::str::FromStr>(v: Option<String>, d: T) -> T {
            v.and_then(|v| v.parse().ok()).unwrap_or(d)
        }
        Config {
            origin: key("file_store_origin").unwrap_or_else(|| "http://Storage-Portal".into()),
            path: key("file_store_path").unwrap_or_else(|| "/api/files/singer/".into()),
            put_timeout_s: num(key("put_timeout_s"), 30),
            max_job_bytes: num(key("max_job_bytes"), 262_144),
            max_text_chars: num(key("max_text_chars"), 400),
            max_notes: num(key("max_notes"), 256),
            max_song_s: num(key("max_song_s"), 45.0),
            lyric_words: num(key("lyric_words"), 14),
            max_sung_events: num(key("max_sung_events"), 2),
            listen: Listen::from_section(ini.get(MODULE).unwrap_or(&Value::Null)),
            trend_min_samples: num(key("trend_min_samples"), 6),
            trend_min_fit: num(key("trend_min_fit"), 0.6),
            settle_s: num(key("settle_s"), 120.0),
        }
    }
}

/// What a job asks to have sung.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub job_id: String,
    pub text: String,
    pub mood: Mood,
    pub notes: Option<Vec<Given>>,
    pub speaker: bool,
}

pub fn safe_job_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// What a job turned out to be.
#[derive(Debug, Clone, PartialEq)]
pub enum Parsed {
    Sing(Request),
    Day,
    Tell(Event),
}

/// Read one job, or say why not. `op` is `sing`, `day` or `tell`.
pub fn parse_job(payload: &[u8], config: &Config) -> Result<(String, Parsed), (Value, String)> {
    if payload.len() > config.max_job_bytes {
        return Err((Value::Null, format!("the job is {} bytes; this worker takes at most {}", payload.len(), config.max_job_bytes)));
    }
    let job: Value = serde_json::from_slice(payload).map_err(|e| (Value::Null, format!("the job is not JSON: {e}")))?;
    if !job.is_object() {
        return Err((Value::Null, "a job is a JSON object".into()));
    }
    let id_value = job.get("job_id").cloned().unwrap_or(Value::Null);
    let job_id = id_value.as_str().unwrap_or("").to_string();
    if !safe_job_id(&job_id) {
        return Err((id_value, "job_id is letters, digits, - and _, at most 64: it names the file on the store".into()));
    }
    let bad = |why: String| (id_value.clone(), why);
    match job.get("op").and_then(Value::as_str).unwrap_or("") {
        "day" => Ok((job_id, Parsed::Day)),
        "tell" => {
            let line = job.get("line").and_then(Value::as_str).unwrap_or("").trim().to_string();
            if line.is_empty() || line.chars().count() > config.max_text_chars {
                return Err(bad(format!("a tell has a line of 1 to {} characters", config.max_text_chars)));
            }
            let word = job.get("about").and_then(Value::as_str).unwrap_or("");
            let about = About::parse(word).ok_or_else(|| bad(format!("about {word:?} is not connection, error, value, trend or window")))?;
            let mood = match job.get("mood").and_then(Value::as_str) {
                None => Mood::Info,
                Some(w) => Mood::parse(w).ok_or_else(|| bad(format!("mood {w:?} is not info, good, warning or fault")))?,
            };
            let subject = job.get("subject").and_then(Value::as_str).unwrap_or("").to_string();
            Ok((job_id, Parsed::Tell(Event { about, mood, subject, line, series: Vec::new() })))
        }
        "sing" => {
            let text = job.get("text").and_then(Value::as_str).unwrap_or("").trim().to_string();
            if text.is_empty() {
                return Err(bad("there are no words to sing".into()));
            }
            if text.chars().count() > config.max_text_chars {
                return Err(bad(format!("{} characters; this worker sings at most {}", text.chars().count(), config.max_text_chars)));
            }
            let mood = match job.get("mood").and_then(Value::as_str) {
                None => Mood::Info,
                Some(w) => Mood::parse(w).ok_or_else(|| bad(format!("mood {w:?} is not info, good, warning or fault")))?,
            };
            let notes = match job.get("notes") {
                None | Some(Value::Null) => None,
                Some(list) => Some(parse_notes(list, config.max_notes).map_err(bad)?),
            };
            let speaker = job.get("speaker").and_then(Value::as_bool).unwrap_or(false);
            Ok((job_id.clone(), Parsed::Sing(Request { job_id, text, mood, notes, speaker })))
        }
        other => Err(bad(format!("op {other:?} is not one this worker runs (sing, day, tell)"))),
    }
}

fn parse_notes(list: &Value, max: usize) -> Result<Vec<Given>, String> {
    let list = list.as_array().ok_or("notes is a list of {midi, beats}")?;
    if list.is_empty() || list.len() > max {
        return Err(format!("notes holds {}; this worker takes 1 to {max}", list.len()));
    }
    list.iter()
        .map(|n| {
            let midi = n.get("midi").and_then(Value::as_i64).ok_or("a note has a whole-number midi")?;
            if !(24..=96).contains(&midi) {
                return Err(format!("midi {midi} is outside what a voice can sing (24-96)"));
            }
            let beats = n.get("beats").and_then(Value::as_f64).unwrap_or(1.0);
            if !(0.0625..=32.0).contains(&beats) {
                return Err(format!("{beats} beats is not between 0.0625 and 32"));
            }
            Ok(Given { midi: midi as i32, beats })
        })
        .collect()
}

fn now_s() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// The score as a page draws it.
pub fn score_json(song: &Song) -> Value {
    json!({
        "key": song.key_name(),
        "tempo": song.tempo,
        "beats": song.total_beats,
        "notes": song.notes.iter().map(|n| {
            let syllable = song.syllables.get(n.syllable).filter(|_| !n.held);
            let word = syllable.and_then(|s| s.word.clone());
            let text = syllable.map_or("", |s| s.text.as_str());
            json!({"midi": n.midi, "start": n.start, "beats": n.beats, "word": word, "text": text, "word_start": word.is_some()})
        }).collect::<Vec<_>>(),
        "chords": song.chords.iter().map(|c| json!({"start": c.start, "beats": c.beats, "degree": c.chord.degree})).collect::<Vec<_>>(),
    })
}

/// Compose and render: the one road every song takes, job or event.
pub fn make_song(text: &str, mood: Mood, notes: Option<&[Given]>, shape: Option<&[f64]>, s: &Settings, config: &Config) -> (Song, Vec<u8>) {
    let song = compose::compose_shaped(text, mood, s, notes, shape, config.max_song_s);
    let wav = render::render_wav(&song, s);
    (song, wav)
}

/// `incoming/detail`, retained: where every fader stands, what the faders are,
/// which harmony engines there are, what the day has held and the last songs.
pub fn detail_doc(s: &Settings, day: &Day, recent: &[Value], waiting: usize) -> Value {
    json!({
        "tool": TOOL,
        "faders": settings::fader_table(),
        "engines": Engine::ALL.map(|e| json!({"id": e.id(), "label": e.label(), "help": e.help()})),
        "positions": s.positions(),
        "day": day.to_json(),
        "recent": recent,
        "waiting": waiting,
        "at": now_s(),
    })
}

/// What the render thread is handed. The bus loop only ever queues.
pub enum Work {
    Job(Vec<u8>),
    Command(Vec<u8>),
    Happened(Event),
    Measured(Reading),
    Restore(Vec<u8>),
    Stored(String),
}

struct Topics {
    result: String,
    result_retain: bool,
    detail: String,
    detail_retain: bool,
}

/// The render thread: holds the faders and the waiting events, sings when it may.
struct Singer {
    client: Client,
    topics: Topics,
    config: Config,
    settings: Settings,
    day: Day,
    waiting: Vec<Event>,
    trends: trend::Trends,
    recent: Vec<Value>,
    last_song: Option<Instant>,
    last_day: Instant,
    last_tick: Instant,
    started: Instant,
    restored: bool,
    /// A song uploaded to the Cast plugin, waiting for it to say it is stored.
    casting: HashMap<String, String>,
    serial: u64,
}

impl Singer {
    fn publish_detail(&self) {
        let doc = detail_doc(&self.settings, &self.day, &self.recent, self.waiting.len());
        apk_plugin_runner::loopback::published(self.client.try_publish(self.topics.detail.clone(), QoS::AtLeastOnce, self.topics.detail_retain, doc.to_string()).is_ok());
    }

    fn answer(&self, doc: Value) {
        apk_plugin_runner::loopback::published(self.client.try_publish(self.topics.result.clone(), QoS::AtLeastOnce, self.topics.result_retain, doc.to_string()).is_ok());
    }

    /// Sing, store, tell everyone, and hand it to the chosen speaker.
    #[allow(clippy::too_many_arguments)]
    fn perform(&mut self, id: &str, text: &str, mood: Mood, notes: Option<&[Given]>, shape: Option<&[f64]>, source: &str, to_speaker: bool) -> Result<Value, String> {
        let started = Instant::now();
        let (song, wav) = make_song(text, mood, notes, shape, &self.settings, &self.config);
        let filename = format!("{id}.wav");
        let url = format!("{}{filename}", self.config.path);
        store::put(&self.config.origin, &url, &wav, Duration::from_secs(self.config.put_timeout_s)).map_err(|e| format!("the WAV could not be stored: {e}"))?;
        let result = json!({
            "filename": filename, "url": url, "lyric": text, "mood": mood.word(), "source": source,
            "seconds": (song.seconds() * 100.0).round() / 100.0, "sample_rate": render::SAMPLE_RATE,
            "engine": self.settings.engine, "score": score_json(&song),
            "desktop": self.settings.desktop, "karaoke": self.settings.karaoke, "speaker": if to_speaker { self.settings.speaker.clone() } else { String::new() },
            "render_ms": started.elapsed().as_millis() as u64, "at": now_s(),
        });
        self.recent.insert(0, json!({"lyric": text, "mood": mood.word(), "source": source, "url": url, "at": now_s(), "seconds": result["seconds"]}));
        self.recent.truncate(RECENT_SONGS);
        if to_speaker && !self.settings.speaker.is_empty() {
            self.cast(&filename, wav);
        }
        println!("🎶 [{MODULE}] {source} {id}: {mood:?} \"{text}\" in {} ({} s, rendered in {} ms)", song.key_name(), result["seconds"], result["render_ms"]);
        Ok(result)
    }

    /// Up to the Cast plugin's media store over the bus; `Media/Stored/<name>`
    /// sets it playing. The plugin holds what it serves on the LAN.
    fn cast(&mut self, filename: &str, wav: Vec<u8>) {
        let root = cast_root();
        self.casting.insert(filename.to_string(), self.settings.speaker.clone());
        apk_plugin_runner::loopback::published(self.client.try_publish(format!("{root}/Media/Upload/{filename}"), QoS::AtLeastOnce, false, wav).is_ok());
    }

    fn stored(&mut self, filename: &str) {
        if let Some(speaker) = self.casting.remove(filename) {
            let topic = format!("{}/Device/{speaker}/Control/Cast", cast_root());
            apk_plugin_runner::loopback::published(self.client.try_publish(topic, QoS::AtLeastOnce, false, format!("apkmedia:{filename}")).is_ok());
        }
    }

    fn job(&mut self, payload: &[u8]) {
        let started = Instant::now();
        apk_plugin_runner::loopback::packet_received();
        let reply = |job_id: Value, op: &str, out: Result<Value, String>| {
            let (ok, result, error) = match out {
                Ok(r) => (true, r, Value::Null),
                Err(e) => (false, Value::Null, json!(e)),
            };
            json!({"job_id": job_id, "tool": TOOL, "op": op, "ok": ok, "result": result, "error": error, "elapsed_ms": started.elapsed().as_millis() as u64})
        };
        let doc = match parse_job(payload, &self.config) {
            Err((id, why)) => reply(id, "sing", Err(why)),
            Ok((id, Parsed::Sing(r))) => {
                let out = self.perform(&id, &r.text, r.mood, r.notes.as_deref(), None, "job", r.speaker);
                reply(json!(id), "sing", out)
            }
            Ok((id, Parsed::Day)) => {
                let out = self.tune_of_the_day(&id);
                reply(json!(id), "day", out)
            }
            Ok((id, Parsed::Tell(event))) => {
                let about = event.about;
                self.happened(event);
                reply(json!(id), "tell", Ok(json!({"queued": self.wants(about), "waiting": self.waiting.len()})))
            }
        };
        self.answer(doc);
        self.publish_detail();
    }

    fn tune_of_the_day(&mut self, id: &str) -> Result<Value, String> {
        let (lyric, mood) = self.day.lyric();
        let out = self.perform(id, &lyric, mood, None, None, "day", true)?;
        self.day = Day::default();
        self.last_day = Instant::now();
        Ok(out)
    }

    fn command(&mut self, payload: &[u8]) {
        let Ok(doc) = serde_json::from_slice::<Value>(payload) else {
            eprintln!("⚠️ [{MODULE}] a command that is not JSON");
            return;
        };
        if let Some(Err(why)) = doc.get("set").map(|set| self.settings.apply(set)) {
            eprintln!("⚠️ [{MODULE}] {why}");
        }
        self.restored = true;
        self.publish_detail();
    }

    fn restore(&mut self, payload: &[u8]) {
        if self.restored {
            return;
        }
        if let Ok(doc) = serde_json::from_slice::<Value>(payload) {
            if let Some(p) = doc.get("positions") {
                self.settings.restore(p);
            }
            if let Some(d) = doc.get("day") {
                self.day = Day::from_json(d);
            }
            if let Some(r) = doc.get("recent").and_then(Value::as_array) {
                self.recent = r.clone();
            }
        }
        self.restored = true;
        self.publish_detail();
    }

    /// Whether the "Sing about" faders want this subject at all.
    fn wants(&self, about: About) -> bool {
        match about {
            About::Connection => self.settings.get("about_connections") > 0.0,
            About::Error => self.settings.get("about_errors") > 0.0,
            About::Value => self.settings.get("values_every_min") > 0.0,
            About::Trend => self.settings.get("trend_pct") > 0.0,
            About::Window => self.settings.get("about_window") > 0.0,
        }
    }

    fn happened(&mut self, mut event: Event) {
        self.day.count(&event);
        // Severity sorts connections and errors; the other subjects have their own faders.
        let severe_enough = !matches!(event.about, About::Connection | About::Error) || f64::from(event.rank()) >= self.settings.get("severity");
        if self.settings.enabled && self.wants(event.about) && severe_enough {
            event.line = event.line.split_whitespace().take(self.config.lyric_words).collect::<Vec<_>>().join(" ");
            self.waiting.push(event);
        }
    }

    /// Readings thread through here: trends and value songs are looked for on the tick.
    fn measured(&mut self, reading: Reading) {
        let window = self.settings.get("trend_window_min") * 60.0;
        self.trends.push(reading, now_s(), window);
    }

    fn look_at_readings(&mut self) {
        let now = now_s();
        let window = self.settings.get("trend_window_min") * 60.0;
        for event in self.trends.trends(self.settings.get("trend_pct"), window, self.config.trend_min_samples, self.config.trend_min_fit, now) {
            self.happened(event);
        }
        if let Some(event) = self.trends.value_due(self.settings.get("values_every_min") * 60.0, now) {
            self.happened(event);
        }
    }

    fn fresh_id(&mut self, kind: &str) -> String {
        self.serial += 1;
        format!("{kind}-{}-{}", now_s() as u64, self.serial)
    }

    /// Every second: is a song due?
    fn tick(&mut self) {
        self.look_at_readings();
        if !self.restored && self.started.elapsed() >= RESTORE_WAIT {
            self.restored = true;
            self.publish_detail();
        }
        let hours = self.settings.get("day_every_h");
        if self.settings.enabled && hours > 0.0 && self.last_day.elapsed().as_secs_f64() >= hours * 3600.0 {
            let id = self.fresh_id("day");
            match self.tune_of_the_day(&id) {
                Ok(result) => self.answer(json!({"job_id": id, "tool": TOOL, "op": "day", "ok": true, "result": result, "error": null, "elapsed_ms": 0})),
                Err(e) => {
                    eprintln!("⚠️ [{MODULE}] tune of the day: {e}");
                    self.last_day = Instant::now();
                }
            }
            self.publish_detail();
        }
        let gap = Duration::from_secs_f64(self.settings.get("gap_s"));
        let due = self.last_song.is_none_or(|t| t.elapsed() >= gap);
        if self.waiting.is_empty() || !due {
            return;
        }
        let events = std::mem::take(&mut self.waiting);
        let Some((lyric, mood, series)) = events::batch_lyric(&events, self.config.max_sung_events) else { return };
        let lines = events::batch_lines(&events, BATCH_LINES_MAX);
        let id = self.fresh_id("song");
        self.last_song = Some(Instant::now());
        match self.perform(&id, &lyric, mood, None, (!series.is_empty()).then_some(series.as_slice()), "event", true) {
            Ok(mut result) => {
                result["lines"] = json!(lines);
                self.answer(json!({"job_id": id, "tool": TOOL, "op": "event", "ok": true, "result": result, "error": null, "elapsed_ms": 0}));
            }
            Err(e) => eprintln!("⚠️ [{MODULE}] {e}"),
        }
        self.publish_detail();
    }

    fn run(mut self, work: Receiver<Work>) {
        loop {
            match work.recv_timeout(Duration::from_secs(1)) {
                Ok(Work::Job(p)) => self.job(&p),
                Ok(Work::Command(p)) => self.command(&p),
                Ok(Work::Happened(e)) => self.happened(e),
                Ok(Work::Measured(r)) => {
                    self.measured(r);
                    // Readings arrive faster than a second: the tick stays on its own clock.
                    if self.last_tick.elapsed() < Duration::from_secs(1) {
                        continue;
                    }
                }
                Ok(Work::Restore(p)) => self.restore(&p),
                Ok(Work::Stored(name)) => self.stored(&name),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.last_tick = Instant::now();
            self.tick();
        }
    }
}

fn cast_root() -> String {
    format!("{}/System/Protocols/chromecast", topics::ROOT)
}

/// The agent. Blocking; the runner starts it on its own thread and exits the
/// process if it ever returns, so Docker restarts the container. THE LOOP ONLY
/// QUEUES: a render takes seconds, and the broker's keep-alive waits for nobody.
pub fn run_agent(host: &str, port: u16) {
    let (job_topic, _) = baremetal_io::module_job(MODULE).expect("singer is a legal module token");
    let (command_topic, _) = baremetal_io::module_outgoing(MODULE, "command").expect("command is a legal leaf");
    let (result, result_retain) = baremetal_io::module_result(MODULE).expect("result is a legal leaf");
    let (detail, detail_retain) = baremetal_io::module_incoming(MODULE, "detail").expect("detail is a legal leaf");
    let (state_topic, state_retain) = baremetal_io::module_incoming(MODULE, "state").expect("state is a legal leaf");
    let config = Config::from_ini(CONFIG_INI);
    let listen = config.listen.clone();
    let config_settle = config.settle_s;
    let watching = events::subscriptions(&listen).expect("the watched families are legal topics");
    let stored_prefix = format!("{}/Media/Stored/", cast_root());

    let mut options = MqttOptions::new(format!("apk-worker-{MODULE}-{}", std::process::id()), host, port);
    options.set_keep_alive(Duration::from_secs(30));
    options.set_max_packet_size(MAX_PACKET, MAX_PACKET);
    if let Some((username, password)) = apkaudio_contracts::broker_auth::credentials() {
        options.set_credentials(username, password);
    }
    let (client, mut connection) = Client::new(options, 256);

    let (to_singer, work): (Sender<Work>, Receiver<Work>) = mpsc::channel();
    let singer = Singer {
        client: client.clone(),
        topics: Topics { result, result_retain, detail: detail.clone(), detail_retain },
        config,
        settings: Settings::default(),
        day: Day::default(),
        waiting: Vec::new(),
        trends: trend::Trends::default(),
        recent: Vec::new(),
        last_song: None,
        last_day: Instant::now(),
        last_tick: Instant::now(),
        started: Instant::now(),
        restored: false,
        casting: HashMap::new(),
        serial: 0,
    };
    thread::Builder::new().name("singer-render".into()).spawn(move || singer.run(work)).expect("the render thread starts");

    let mut watcher = Watcher::default();
    let settle = Duration::from_secs_f64(config_settle);
    let started = Instant::now();
    println!("🎶 [{MODULE}] watching {watching:?}; jobs on {job_topic}, faders on {command_topic}");
    for event in connection.iter() {
        apk_plugin_runner::tick();
        match event {
            // Every reconnect subscribes again: rumqttc does not keep them.
            Ok(MqttEvent::Incoming(Packet::ConnAck(_))) => {
                for topic in [&job_topic, &command_topic, &detail].into_iter().chain(&watching) {
                    let _ = client.try_subscribe(topic.clone(), QoS::AtLeastOnce);
                }
                let _ = client.try_subscribe(format!("{stored_prefix}#"), QoS::AtLeastOnce);
                // The runner's last will stays retained once it has fired; this word clears it,
                // so a page can believe what state says.
                let _ = client.try_publish(state_topic.clone(), QoS::AtLeastOnce, state_retain, "listening");
            }
            Ok(MqttEvent::Incoming(Packet::Publish(p))) => {
                let bytes = p.payload.to_vec();
                let queued = if p.topic == job_topic {
                    // A retained job would run at every reconnect; the contract says none is.
                    (!p.retain).then_some(Work::Job(bytes))
                } else if p.topic == command_topic {
                    (!p.retain).then_some(Work::Command(bytes))
                } else if p.topic == detail {
                    // Only the copy that stood before this start: the rest are our own echo.
                    p.retain.then_some(Work::Restore(bytes))
                } else if let Some(name) = p.topic.strip_prefix(&stored_prefix) {
                    Some(Work::Stored(name.to_string()))
                } else if let Some(reading) = events::reading(&p.topic, &bytes, &listen) {
                    Some(Work::Measured(reading))
                } else {
                    // Settling, everything is the past: see settle_s in config.ini.
                    let past = p.retain || started.elapsed() < settle;
                    watcher.take(&p.topic, &bytes, past, &listen).map(Work::Happened)
                };
                if let Some(work) = queued {
                    let _ = to_singer.send(work);
                }
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("⚠️ [{MODULE}] broker session: {e}; retrying");
                thread::sleep(Duration::from_secs(2));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config::from_ini(CONFIG_INI)
    }

    #[test]
    fn the_compiled_in_manifest_parses_and_reads_every_config_key() {
        let manifest = apkaudio_contracts::embedded_manifest!().expect("agent.toml parses");
        assert_eq!(manifest.name, MODULE);
        assert_eq!(manifest.kind, "worker");
        assert_eq!(manifest.telemetry_port, 8242);
        let ini = apk_plugin_runner::ini_to_json(CONFIG_INI);
        let keys: Vec<&str> = ini[MODULE].as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(manifest.unread_config_keys(keys), Some(0), "a [singer] key nothing reads");
    }

    #[test]
    fn the_config_reads_what_the_file_says() {
        let c = config();
        assert_eq!(c.path, "/api/files/singer/");
        assert_eq!(c.max_text_chars, 400);
        assert_eq!(c.listen.state_leaves, ["status", "state", "presence"]);
        assert!(c.listen.connection_skip.iter().any(|p| p == "wifi"));
        assert!(!c.listen.value_leaves.is_empty());
        assert!(c.settle_s > 0.0);
        for chatty in ["nic", "trunk_sim"] {
            assert!(c.listen.connection_skip.iter().any(|p| p == chatty), "{chatty}");
        }
    }

    #[test]
    fn a_good_job_reads_with_its_tune() {
        let (id, r) = parse_job(br#"{"job_id":"a-1","op":"sing","text":"hello","mood":"good","notes":[{"midi":60,"beats":2}],"speaker":true}"#, &config()).unwrap();
        assert_eq!(id, "a-1");
        let Parsed::Sing(r) = r else { panic!("a sing job") };
        assert_eq!(r.mood, Mood::Good);
        assert!(r.speaker);
        assert_eq!(r.notes.unwrap(), vec![Given { midi: 60, beats: 2.0 }]);
        assert_eq!(parse_job(br#"{"job_id":"d","op":"day"}"#, &config()).unwrap().1, Parsed::Day);
        let (_, told) = parse_job(br#"{"job_id":"t","op":"tell","about":"window","line":"the scope window shows 3 volts"}"#, &config()).unwrap();
        let Parsed::Tell(e) = told else { panic!("a tell job") };
        assert_eq!((e.about, e.line.as_str()), (About::Window, "the scope window shows 3 volts"));
    }

    #[test]
    fn every_bad_job_says_why_and_keeps_its_id_when_it_had_one() {
        let c = config();
        for (job, has_id) in [
            (&br#"not json"#[..], false),
            (br#"[]"#, false),
            (br#"{"op":"sing","text":"x"}"#, false),
            (br#"{"job_id":"../../etc","op":"sing","text":"x"}"#, true),
            (br#"{"job_id":"a","op":"dance"}"#, true),
            (br#"{"job_id":"a","op":"sing"}"#, true),
            (br#"{"job_id":"a","op":"sing","text":"   "}"#, true),
            (br#"{"job_id":"a","op":"sing","text":"x","mood":"sad"}"#, true),
            (br#"{"job_id":"a","op":"tell","about":"window"}"#, true),
            (br#"{"job_id":"a","op":"tell","about":"gossip","line":"x"}"#, true),
            (br#"{"job_id":"a","op":"sing","text":"x","notes":[]}"#, true),
            (br#"{"job_id":"a","op":"sing","text":"x","notes":[{"midi":200}]}"#, true),
            (br#"{"job_id":"a","op":"sing","text":"x","notes":[{"midi":60,"beats":0}]}"#, true),
        ] {
            let (id, why) = parse_job(job, &c).unwrap_err();
            assert!(!why.is_empty());
            assert_eq!(!id.is_null(), has_id, "{}", String::from_utf8_lossy(job));
        }
    }

    #[test]
    fn too_many_words_and_too_many_bytes_are_refused() {
        let c = config();
        let long = json!({"job_id": "a", "op": "sing", "text": "x".repeat(c.max_text_chars + 1)});
        assert!(parse_job(long.to_string().as_bytes(), &c).is_err());
        assert!(parse_job(&vec![b' '; c.max_job_bytes + 1], &c).is_err());
    }

    #[test]
    fn the_detail_document_is_everything_a_page_needs() {
        let doc = detail_doc(&Settings::default(), &Day::default(), &[], 0);
        assert_eq!(doc["faders"].as_array().unwrap().len(), settings::FADERS.len());
        assert_eq!(doc["engines"].as_array().unwrap().len(), Engine::ALL.len());
        assert_eq!(doc["positions"]["voice_level"], 85.0);
        // A page reads it over the websocket; rumqttc readers set max_packet (see the rumqttc note).
        assert!(doc.to_string().len() < 64_000, "{}", doc.to_string().len());
    }

    #[test]
    fn a_score_names_each_word_once_on_its_first_syllable() {
        let (song, wav) = make_song("the oscilloscope failed", Mood::Fault, None, None, &Settings::default(), &config());
        let score = score_json(&song);
        let words: Vec<&str> = score["notes"].as_array().unwrap().iter().filter_map(|n| n["word"].as_str()).collect();
        assert_eq!(words, ["the", "oscilloscope", "failed"]);
        let sung: String = score["notes"].as_array().unwrap().iter().map(|n| n["text"].as_str().unwrap()).collect();
        assert_eq!(sung, "theoscilloscopefailed", "the ball's syllables spell the words");
        assert!(wav.len() > 44);
    }

    #[test]
    fn the_id_that_names_a_file_cannot_climb_out_of_its_folder() {
        for bad in ["", "../x", "a/b", "a b", "a.wav"] {
            assert!(!safe_job_id(bad), "{bad}");
        }
        assert!(safe_job_id("song-179-1"));
    }
}
