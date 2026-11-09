// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! The worker's self test. All `Depth::Own`: the decisive check renders a real
//! song through every harmony engine and reads its pitch back out of the audio,
//! so a pass means this image can actually sing, in tune.
use apkaudio_contracts::self_test::{Check, Depth, Report};

use crate::compose::{Mood, compose};
use crate::harmony::Engine;
use crate::settings::Settings;
use crate::{CONFIG_INI, MODULE, render};

pub fn self_test(depth: Depth) -> Report {
    let mut report = Report::new(MODULE, depth);
    report.record(Check::from_result("landing_spots_build", Depth::Own, "job, result, command, detail and the watched families are legal topics", landing_spots()));
    report.record(Check::from_result("config_section_still_names_this_module", Depth::Own, "config.ini declares this module under the name the bus knows it by", config_declares_module()));
    report.record(Check::from_result("every_engine_renders_a_song", Depth::Own, "each harmony engine renders a song that is neither silent nor clipped", every_engine()));
    report.record(Check::from_result("the_singer_is_in_tune", Depth::Own, "a held A3 comes back within 25 cents of 220 Hz", in_tune()));
    report
}

fn landing_spots() -> Result<(), String> {
    use apkaudio_contracts::{baremetal_io, self_test as st};
    baremetal_io::module_job(MODULE).map_err(|e| format!("{e:?}"))?;
    baremetal_io::module_result(MODULE).map_err(|e| format!("{e:?}"))?;
    baremetal_io::module_outgoing(MODULE, "command").map_err(|e| format!("{e:?}"))?;
    baremetal_io::module_incoming(MODULE, "detail").map_err(|e| format!("{e:?}"))?;
    st::run_topic(MODULE).map_err(|e| format!("{e:?}"))?;
    crate::events::subscriptions(&crate::Config::from_ini(CONFIG_INI).listen)?;
    Ok(())
}

fn config_declares_module() -> Result<(), String> {
    let wanted = format!("[{MODULE}]");
    if CONFIG_INI.lines().any(|l| l.trim() == wanted) { Ok(()) } else { Err(format!("config.ini does not declare {wanted}")) }
}

fn every_engine() -> Result<(), String> {
    let mut s = Settings::default();
    let song = compose("the bench can sing", Mood::Good, &s, None, 45.0);
    for engine in Engine::ALL {
        s.engine = engine.id().to_string();
        let (left, _) = render::render(&song, &s);
        let peak = left.iter().fold(0f32, |m, x| m.max(x.abs()));
        if !(0.05..=1.0).contains(&peak) {
            return Err(format!("{} peaked at {peak}", engine.id()));
        }
    }
    Ok(())
}

fn in_tune() -> Result<(), String> {
    let singer = render::Singer { tract: 1.0, vibrato: 0.0, breath: 0.0, detune_cents: 0.0, attack: 0.01, seed: 7, target_rms: 0.15 };
    let x = render::sing(&[render::Sung { t0: 0.1, t1: 1.1, midi: 57.0, syllable: None, vowel: crate::phoneme::Ph::AH }], singer, 1.2);
    let rate = f64::from(render::SAMPLE_RATE);
    let part = &x[(0.4 * rate) as usize..(1.0 * rate) as usize];
    let lag = (rate / 220.0).round() as usize;
    let corr = |l: usize| part.iter().zip(&part[l..]).map(|(a, b)| f64::from(*a) * f64::from(*b)).sum::<f64>();
    let best = ((lag - 8)..=(lag + 8)).max_by(|a, b| corr(*a).total_cmp(&corr(*b))).ok_or("no lag")?;
    let hz = rate / best as f64;
    let cents = 1200.0 * (hz / 220.0).log2();
    if cents.abs() < 25.0 { Ok(()) } else { Err(format!("{hz:.1} Hz is {cents:.0} cents off")) }
}

pub fn self_test_json(depth_word: &str) -> String {
    apkaudio_contracts::self_test::run_as_json(MODULE, depth_word, self_test)
}

#[cfg(test)]
mod tests {
    use super::*;
    use apkaudio_contracts::self_test::Verdict;

    #[test]
    fn the_self_test_passes_against_this_build() {
        let report = self_test(Depth::Own);
        assert_eq!(report.verdict(), Verdict::Pass, "{}", report.headline());
    }
}
