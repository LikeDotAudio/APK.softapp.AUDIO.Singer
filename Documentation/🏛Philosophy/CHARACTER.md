# Character — AUDIO.Singer

This is the most playful code in the group, and it is strict about the play. It wants you to hear the bench without being annoyed by it.

## What it cares about
* Manners. The Gap holds events so that a song is not a racket. A batch names the worst and counts the rest.
* The past stays quiet. `A RETAINED COPY IS THE PAST.` (`SRC/src/events.rs:12`).
* A tune you can learn. `THE SAME EVENT ALWAYS SINGS THE SAME TUNE` (`SRC/src/compose.rs:4`).
* The sound is what it is. `it sounds like a machine singing` (`SRC/src/render.rs:9`).

## Its voice
The module header states a choice in capitals: `RENDERED, THEN PLAYED.` (`SRC/src/lib.rs:16`).
The ball comment is as blunt: `THE AUDIO IS THE CLOCK.` (`js/karaoke.js:6`).

## Scars
The owner is quoted in the code: `it sang an error of 42 problems... but i have no idea what failed` (`js/overlay.js:14`). The card now shows the words, and has a list for the rest.
A style rule uses `:where` so the host can place the card (`js/overlay.js:23`). ROAD-3700 is the item behind it.

## Odd choices
* The faders are declared by the worker, not written into the page.
* Level 0 is the off switch. There is one selector only.
* The faders survive a rebuild without a volume, because the worker reads its own retained `detail` back (`SRC/src/lib.rs:54`).
