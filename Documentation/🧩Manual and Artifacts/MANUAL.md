# Manual — Singer

This manual uses ASD-STE100 Simplified Technical English.

## Purpose
The bench sings what happens. A worker listens to the bus and makes short songs about connections, errors, values and trends. This page is its remote control.

![Singer faders at their default positions](../%F0%9F%93%B8Shots/faders-declared.png)

*The page drawing the fader table that the worker declares, at default positions. No worker was running; the values came from the source code.*

![Singer page without a worker](../%F0%9F%93%B8Shots/no-worker.png)

*The page when no worker answers. It waits for the faders.*

## Before you start
* The bus broker and the file store (`Storage-Portal`) must run.
* The `Worker-SINGER` container must run.
* To cast to a speaker, the Chromecast plugin must run.

## Install and start
1. Open a terminal in the APK.audio folder.
2. Run `docker compose -f PODS/POD.workers/Docker/docker-compose.yml up -d --build`.
3. Open the Launch Pad and select **Singer**.
4. Wait for the faders to show.

## Screen
The faders are in groups: Voice, Melody, Harmony, Chords, Background, Output, Sing about and Notify. A selector picks the harmony engine. Other controls choose a speaker, desktop sound, enable and **Sing along**.

## Operate the faders
1. Move a fader. The page sends the new position.
2. Set a level fader to 0 to turn that part off.
3. Select a harmony engine: Choir, Parallel thirds, Barbershop, Open fifths, Jazz or Drone.
4. Set **Gap** to the least time between songs.
5. Set **Severity** to 0 for all messages, 1 for warnings and faults, or 2 for faults only.

## Make the worker sing now
1. Type some words in the text field.
2. Select the sing button.
3. Wait for the song. The bouncing ball follows the words.
4. Select the day button to hear the tune of the day.

**CAUTION:** A chosen speaker stops what it plays when a song is cast to it. No speaker is chosen by default.

## Command line, no bus
1. Open a terminal in the repository folder.
2. Run `cargo run --release --manifest-path SRC/Cargo.toml --bin apk-singer-render -- out.wav "words" fault choir harmony_voices=3`.
3. Play `out.wav`.

## Troubleshooting
| Problem | Cause | Action |
|---|---|---|
| "Waiting for Worker-SINGER" | The worker is not running or has no broker | Start the worker stack and reload. |
| No song after an event | The Gap has not passed, or that subject is at 0 | Check **Gap** and the **Sing about** faders. |
| A song has no sound | The browser blocks audio, or the song is muted | Select the page once, or unmute the card. |
| The file store refuses the song | The `singer` prefix is not allowed | Check the Storage-Portal allow-list. |
| A word sounds wrong | The sounds come from rules | Add the word to `exception` in `phoneme.rs`. |

## Limits
* One song is at most 45 seconds. A job text is at most 400 characters and 256 notes.
* Songs on the file store are removed after 24 hours.
* The voice is a formant synthesizer. It sounds like a machine.
* The worker asks no instrument anything.
