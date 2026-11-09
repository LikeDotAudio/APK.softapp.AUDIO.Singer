// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! Container entry point: the runner's five duties plus the singer's agent.
apk_plugin_runner::main!(kind = "worker", token = "singer", lib = apk_worker_singer, run = [run_agent], manifest = "agent.toml");
