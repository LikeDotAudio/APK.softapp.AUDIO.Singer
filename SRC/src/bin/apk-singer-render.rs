// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! The song on the command line, no bus: hear a change without a rebuild.
//!     apk-singer-render out.wav "the oscilloscope failed" [fault|warning|good|info] [engine] [key=value ...]
use apk_worker_singer::{compose, harmony::Engine, render, settings::Settings};
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: apk-singer-render out.wav \"words\" [fault|warning|good|info] [engine] [key=value ...]");
        std::process::exit(2);
    }
    let mood = compose::Mood::parse(args.get(2).map_or("info", String::as_str)).unwrap_or(compose::Mood::Info);
    let mut s = Settings::default();
    if let Some(e) = args.get(3) {
        if Engine::parse(e).is_none() {
            eprintln!("engines: {}", Engine::ALL.map(|e| e.id()).join(", "));
            std::process::exit(2);
        }
        s.engine = e.clone();
    }
    for kv in args.iter().skip(4) {
        if let Some((k, v)) = kv.split_once('=') {
            s.apply(&serde_json::json!({k: v.parse::<f64>().unwrap_or(0.0)})).expect("a fader in the table");
        }
    }
    let song = compose::compose(&args[1], mood, &s, None, 45.0);
    let wav = render::render_wav(&song, &s);
    std::fs::write(&args[0], &wav).expect("the WAV is written");
    println!("{} — {:.1} s, {} notes, key {}, {} bytes", args[0], song.seconds(), song.notes.len(), song.key_name(), wav.len());
}
