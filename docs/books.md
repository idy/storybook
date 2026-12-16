# Writing a Storybook

Start from [The Tide Bell](../data/tide/). A book has a root and a stable, unique ID. Use relative paths inside that root. Add the directory beside the other books under `data/`. The native shelf discovers siblings with a `book.json`. Pass the chosen directories to the web builder and exactly one to the mini-tool builder.

## Book and chapter

`book.json` declares version 1, the book ID, languages, title, author, cover background, poster actor, speaker names, sound library, art index, chapter list and optional routes file. Localized strings are maps keyed by `zh`, `en` and `ja` for the supplied editions. Each chapter lists a stable ID, file, localized title and place, background, and an optional reference link. No content depends on the reference link.

Chapter files contain an ID and a sequence of scenes. Keep every scene ID unique across the book and its ending chapters. Adjacent scenes with the same positive passage number belong to one selectable passage. A scene has one spoken line. All times are integer milliseconds except for normalized pose keys.

* `bg` names the backdrop. `cast` holds zero, one or two actor placements with id, side (left or right), action, mood, at_ms and duration_ms. `focus` names the featured actor or * for an ensemble. Empty stages are allowed. An actor can carry a prop. The separate `prop` field is a story illustration on the free side of the stage.
* `transition` is the change into the scene. Use cut with zero duration or fade/shadow with a positive ms. Keep transition time separate from the recorded line. Actors return to their idle track outside a gesture.
* `effect` selects a stage effect such as steam, waves, sparkle or rain. `sfx` lists one-shot sound IDs with onset at_ms and volume. Use the sound library paths for Ogg files.
* `text` gives the printed line. `speaker` refers to the book's speaker table. Language-specific `voice` entries give a local Ogg Vorbis file and a [start_ms, end_ms) slice. Several scenes can share a recording. In each `words` tuple, the first two numbers are half-open Unicode code point offsets in the printed line and the last two are half-open millisecond offsets **from the start of the slice**. Leave punctuation and silent gaps unmarked. Time contractions and hyphenated words as a unit and keep Japanese readings independent of the browser's tokenization.
* For a short line keep the actual spoken input in `spoken`. The main Verne narration uses [readings.json](../data/verne/readings.json) to retain the spoken text of each shared passage. Use explicit synthesis languages. Pronounce ambiguous Japanese dates and names with kana and keep the reader's text in the original spelling. Recheck timing after changing audio.

## Art

The stage is 1280×720. Atlas pixels belong to the original sheet. An actor definition in `art/index.json` links a sheet to a rig and sets scale and horizontal flip. A rig lists painter-ordered `parts` as source x, y, width and height. Every action has one transform track per part. A track is hidden if empty, constant with one key, or linearly interpolated between keys. Each key is [normalized time, centre x, centre y, rotation in degrees, scale x, scale y, opacity]. Coordinates refer to the face anchor, after composing the source joint pivots. The renderer applies the character's orientation and stage placement last. The optional `faces` table chooses one overlay for expression, blinking or speech.

## Branches and endings

Story follows all chapters without gates. Adventure evaluates an optional entry in `routes.json` after the current line. Each entry has an `after` scene, localized prompt, optional illustrated prop and ordered options. An option appears when **all** its required flags are present. Confirming records the pre-choice state, sets its flags and follows either the named end, the destination scene, or the next scene. Include an unconditional continuation last. Keep multiple eligible options visible together. Backtracking restores the flags from that checkpoint.

The default ending uses the last regular scene. Each other ending has an ID, localized title, background and a separate chapter file. Finishing a route records it in the gallery and stops autoplay. See the [Verne route fixtures](../tests/routes/verne.json) for replayable zero-based option indexes. Add a walk for every new ending, test missing prerequisites and check that two eligible hidden routes can appear at the same fork.
