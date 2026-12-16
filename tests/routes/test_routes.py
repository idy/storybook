"""Replay Verne's editorial fixtures against the actual published book data.

For each ending, verne.json maps a checkpoint ID to its zero-based option
index in the source (before filtering). Unmentioned prompts use the last,
unconditional choice. These indices deliberately survive a language change.
"""
import json
from pathlib import Path
import re
import unittest


HERE = Path(__file__).resolve().parent
BOOK = HERE.parents[1] / "data" / "verne"


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def vorbis_ms(path):
    """Read the sample count from the last page of a single-stream Vorbis file."""
    data = path.read_bytes()
    start = 27 + data[26]
    if data[:4] != b"OggS" or data[start:start + 7] != b"\x01vorbis":
        raise ValueError(f"Expected Ogg Vorbis: {path}")
    rate = int.from_bytes(data[start + 12:start + 16], "little")
    offset = 0
    while offset < len(data):
        if data[offset:offset + 4] != b"OggS":
            raise ValueError(f"Invalid Ogg page in {path} at {offset}")
        page = offset
        segments = data[offset + 26]
        offset += 27 + segments
        offset += sum(data[page + 27:offset])
    if offset != len(data) or not data[page + 5] & 4:
        raise ValueError(f"Truncated Ogg: {path}")
    samples = int.from_bytes(data[page + 6:page + 14], "little")
    return round(1000 * samples / rate)


class VerneRoutes(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.book = read(BOOK / "book.json")
        cls.data = read(BOOK / cls.book["routes"])
        cls.art = read(BOOK / cls.book["art"])
        cls.paths = read(HERE / "verne.json")
        cls.choices = {g["after"]: g for g in cls.data["choices"]}
        cls.scenes = [
            line["id"]
            for chapter in cls.book["chapters"]
            for line in read(BOOK / chapter["file"])["scenes"]
        ]
        cls.ending_ids = [item["id"] for item in cls.data["endings"]]

    def localized(self, fields):
        self.assertEqual(set(fields), {"zh", "en", "ja"})
        for text in fields.values():
            self.assertTrue(text.strip())

    def walk(self, picks, interactive=True):
        state = set()
        prompts = {}
        visited = []
        seq = 0
        while seq < len(self.scenes):
            at = self.scenes[seq]
            visited.append(at)
            seq += 1
            if not interactive or at not in self.choices:
                continue
            options = self.choices[at]["options"]
            valid = [i for i, option in enumerate(options) if state.issuperset(option["requires"])]
            prompts[at] = (state.copy(), valid)
            selection = picks.get(at, len(options) - 1)
            self.assertIn(selection, valid, at)
            option = options[selection]
            state.update(option["set"])
            if option["end"]:
                return option["end"], visited, prompts
            if option["to"]:
                target = self.scenes.index(option["to"])
                self.assertGreaterEqual(target, seq, at)
                seq = target
        return self.data["default_end"], visited, prompts

    def test_original(self):
        end, seen, prompts = self.walk(self.paths["soup"], interactive=False)
        self.assertEqual(end, "compass")
        self.assertEqual(seen, self.scenes)
        self.assertEqual(len(seen), 514)
        self.assertFalse(prompts)

    def test_content_and_targets(self):
        self.assertEqual(len(self.choices), len(self.data["choices"]))
        self.assertEqual(len(self.ending_ids), 12)
        self.assertEqual(set(self.ending_ids), set(self.paths))
        self.assertEqual(len(set(self.scenes)), len(self.scenes))
        for after, choice in self.choices.items():
            with self.subTest(scene=after):
                self.assertIn(after, self.scenes)
                self.localized(choice["prompt"])
                if choice["prop"]:
                    self.assertIn(choice["prop"], self.art["props"])
                options = choice["options"]
                self.assertGreaterEqual(len(options), 2)
                self.assertFalse(any(options[-1][k] for k in ("requires", "set", "end", "to")))
                for option in options:
                    self.localized(option["label"])
                    self.assertFalse(option["end"] and option["to"])
                    if option["end"]:
                        self.assertIn(option["end"], self.ending_ids)
                        self.assertNotEqual(option["end"], self.data["default_end"])
                    if option["to"]:
                        self.assertGreater(self.scenes.index(option["to"]), self.scenes.index(after))

    def test_paths_and_missing_clues(self):
        for expected, picks in self.paths.items():
            with self.subTest(ending=expected):
                end, seen, prompts = self.walk(picks)
                self.assertEqual(end, expected)
                self.assertTrue(set(picks).issubset(prompts))
                if not picks:
                    continue
                last = seen[-1]
                for omitted in set(picks) - {last}:
                    # Skip one prerequisite. Take the default at any later
                    # dependent prompts instead of invoking a hidden action.
                    active = {}
                    for checkpoint in self.scenes:
                        if checkpoint not in picks or checkpoint in (last, omitted):
                            continue
                        available = self.walk(active)[2].get(checkpoint)
                        if available and picks[checkpoint] in available[1]:
                            active[checkpoint] = picks[checkpoint]
                    visible = self.walk(active)[2][last][1]
                    self.assertNotIn(picks[last], visible, omitted)

    def test_hidden_routes_coexist(self):
        for a, b, gate in [("library-below", "centre", "c40s09"),
                           ("fourth-case", "blank-map", "c45s03")]:
            before = {**self.paths[a], **self.paths[b]}
            del before[gate]
            default, _, prompts = self.walk(before)
            self.assertEqual(default, "compass")
            self.assertEqual(prompts[gate][1], [0, 1, 2])
            for ending in [a, b]:
                picks = {**before, gate: self.paths[ending][gate]}
                self.assertEqual(self.walk(picks)[0], ending)

    def test_fossil_changes_route_but_rejoins(self):
        direct = self.walk({})
        inspected = self.walk({"c19s02": 0})
        shown = self.walk({"c19s02": 0, "c19s08": 0})
        for end, scenes, _ in (direct, inspected, shown):
            self.assertEqual(end, "compass")
            self.assertIn("c23s08", scenes)
        self.assertNotIn(0, direct[2]["c19s08"][1])
        self.assertIn("c20s07", direct[1])
        self.assertIn("c20s07", inspected[1])
        self.assertNotIn("c20s07", shown[1])
        self.assertIn("hasFossil", shown[2]["c21s10"][0])
        self.assertNotIn("hasFossil", inspected[2]["c21s10"][0])

    def test_finales_have_playable_audio_and_timing(self):
        ids = set(self.scenes)
        for ending in self.data["endings"]:
            key = ending["id"]
            self.localized(ending["title"])
            self.assertIn(ending["bg"], self.art["backgrounds"])
            if key == self.data["default_end"]:
                self.assertFalse(ending["file"])
                continue
            scenes = read(BOOK / ending["file"])["scenes"]
            self.assertTrue(scenes)
            prior = {}
            for scene in scenes:
                self.assertNotIn(scene["id"], ids)
                ids.add(scene["id"])
                self.localized(scene["text"])
                self.localized(scene["spoken"])
                self.assertIn(scene["bg"], self.art["backgrounds"])
                if scene["prop"]:
                    self.assertIn(scene["prop"], self.art["props"])
                for actor in scene["cast"]:
                    rig = read(BOOK / self.art["actors"][actor["id"]]["rig"])
                    self.assertIn(actor["action"], rig["actions"])
                for event in scene["sfx"]:
                    self.assertIn(event["id"], self.book["sounds"])
                self.assertEqual(set(scene["voice"]), {"zh", "en", "ja"})
                for lang, clip in scene["voice"].items():
                    with self.subTest(scene=scene["id"], lang=lang):
                        self.assertEqual(clip["file"], f"audio/{lang}/end-{key}.ogg")
                        self.assertEqual(clip["start_ms"], prior.get(lang, 0))
                        prior[lang] = clip["end_ms"]
                        text = scene["text"][lang]
                        chars, ms, covered = 0, 0, []
                        for i, j, onset, release in clip["words"]:
                            self.assertTrue(chars <= i < j <= len(text))
                            self.assertTrue(ms <= onset < release <= clip["end_ms"] - clip["start_ms"])
                            chars, ms = j, release
                            covered.append(text[i:j])
                        self.assertEqual(re.sub(r"\W", "", "".join(covered)), re.sub(r"\W", "", text))
                        if lang == "en":
                            self.assertEqual(covered, re.findall(r"[\w]+(?:['’\-]\w+)*", text))
                        elif lang == "zh":
                            self.assertTrue(all(len(token) == 1 for token in covered))
            for lang, total in prior.items():
                path = BOOK / scenes[-1]["voice"][lang]["file"]
                self.assertLessEqual(abs(vorbis_ms(path) - total), 1, path)


if __name__ == "__main__":
    unittest.main()
