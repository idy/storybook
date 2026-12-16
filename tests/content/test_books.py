"""Verify the shared assets and timing used by both Storybook renderers.

Run with python3 tests/content/test_books.py after fetching Git LFS objects.
No multimedia tools, display or network required.
"""
import difflib
import json
import math
import re
import struct
import unittest
import zlib
from collections import defaultdict
from pathlib import Path, PurePosixPath

DATA = Path(__file__).resolve().parents[2] / "data"
BOOKS = sorted(p.parent for p in DATA.glob("*/book.json"))
REVERSE = bytes(int(f"{n:08b}"[::-1], 2) for n in range(256))


def read(root, name):
    path = root / name
    if not path.resolve().is_relative_to(root) or "\\" in name or ".." in PurePosixPath(name).parts:
        raise ValueError(f"Not relative to this book: {name}")
    data = path.read_bytes()
    if not data or data.startswith(b"version https://git-lfs.github.com/spec/"):
        raise ValueError(f"Empty asset or missing Git LFS object: {path}")
    return data


def load(root, name):
    return json.loads(read(root, name))


def contents(root):
    book = load(root, "book.json")
    routes = load(root, book["routes"]) if book.get("routes") else {}
    for entry in book["chapters"] + routes.get("endings", []):
        if entry["file"]:
            yield entry, load(root, entry["file"])


def duration_ms(data):
    """Check every Ogg page and use the last PCM granule as the time base."""
    start = 27 + data[26]
    if data[start:start+7] != b"\x01vorbis":
        raise ValueError("Missing Vorbis identification header")
    channels, rate = struct.unpack_from("<BI", data, start + 11)
    if channels != 1 or rate != 24000:
        raise ValueError(f"Unexpected audio format: {channels} channels, {rate} Hz")
    offset = sequence = 0
    while offset < len(data):
        header_end = offset + 27 + data[offset + 26]
        end = header_end + sum(data[offset + 27:header_end])
        page = data[offset:end]
        if page[:5] != b"OggS\0" or int.from_bytes(page[18:22], "little") != sequence:
            raise ValueError(f"Missing Ogg page {sequence}")
        # Ogg uses the same polynomial as zlib with non-reflected bits
        # and no initial/final complement. The checksum field counts as zero.
        raw = (page[:22] + bytes(4) + page[26:]).translate(REVERSE)
        crc = zlib.crc32(raw, 0xFFFFFFFF) ^ 0xFFFFFFFF
        if crc.to_bytes(4, "big").translate(REVERSE) != page[22:26]:
            raise ValueError(f"Bad Ogg checksum on page {sequence}")
        offset = end
        sequence += 1
    if offset != len(data) or not page[5] & 4:
        raise ValueError("Truncated Ogg file")
    return round(int.from_bytes(page[6:14], "little") * 1000 / rate)


def alpha_plane(data):
    """Decode only alpha. RGBA pixels predict each channel independently."""
    if not data.startswith(b"\x89PNG\r\n\x1a\n") or data[24:29] != b"\x08\x06\0\0\0":
        raise ValueError("Expected non-interlaced RGBA8 PNG")
    width, height = struct.unpack_from(">II", data, 16)
    compressed = bytearray()
    cursor = 8
    while cursor < len(data):
        length, kind = struct.unpack_from(">I4s", data, cursor)
        chunk = data[cursor + 4:cursor + 8 + length]
        cursor += length + 12
        if zlib.crc32(chunk) != int.from_bytes(data[cursor-4:cursor], "big"):
            raise ValueError(f"Bad {kind!r} checksum")
        if kind == b"IDAT":
            compressed.extend(chunk[4:])
    stride = width * 4 + 1
    raw = zlib.decompress(compressed)
    if kind != b"IEND" or len(raw) != stride * height:
        raise ValueError("Incomplete PNG")
    up = bytearray(width)
    rows = []
    for pos in range(0, len(raw), stride):
        mode = raw[pos]
        row = bytearray(raw[pos+4:pos+stride:4])
        if mode > 4:
            raise ValueError(f"Unknown filter {mode}")
        if mode:
            left = corner = 0
            for x, above in enumerate(up):
                if mode == 1:
                    prediction = left
                elif mode == 2:
                    prediction = above
                elif mode == 3:
                    prediction = (left + above) // 2
                else:  # PNG Paeth prediction with ties left, above, then corner.
                    a, b = abs(above - corner), abs(left - corner)
                    c = abs(left + above - 2 * corner)
                    prediction = left if a <= b and a <= c else above if b <= c else corner
                row[x] = left = (row[x] + prediction) & 255
                corner = above
        rows.append(row)
        up = row
    return rows


class BookContent(unittest.TestCase):
    def test_editions_and_inventory(self):
        self.assertTrue({"tide", "verne"}.issubset(root.name for root in BOOKS))
        self.assertIn(DATA / (DATA / "default.txt").read_text().strip(), BOOKS)
        for root in BOOKS:
            book = load(root, "book.json")
            art = load(root, book["art"])
            with self.subTest(book=root.name):
                self.assertEqual(book["id"], root.name)
                self.assertEqual(book["version"], 1)
                self.assertIn(book["poster"], art["actors"])
                self.assertIn(book["cover"], art["backgrounds"])
                self.assertEqual(len(set(book["languages"])), len(book["languages"]))
                if root.name in ("verne", "tide"):
                    self.assertEqual(set(book["languages"]), {"zh", "en", "ja"})
                if root.name == "verne":
                    self.assertEqual(len(book["chapters"]), 45)
                    self.assertEqual(len(art["actors"]), 31)
                names = set()
                ids = set()
                for entry, chapter in contents(root):
                    if entry in book["chapters"]:
                        self.assertEqual(chapter["id"], entry["id"])
                    self.assertNotIn(entry["id"], names)
                    names.add(entry["id"])
                    self.assertIn(entry["bg"], art["backgrounds"])
                    self.assertTrue(chapter["scenes"])
                    for lang in book["languages"]:
                        self.assertTrue(entry["title"][lang].strip())
                    prev = 0
                    for scene in chapter["scenes"]:
                        self.assertNotIn(scene["id"], ids)
                        ids.add(scene["id"])
                        self.assertIn(scene["passage"], [max(1, prev), prev+1])
                        prev = scene["passage"]

    def test_atlases_and_keyframes(self):
        for root in BOOKS:
            art = load(root, load(root, "book.json")["art"])
            for name, actor in art["actors"].items():
                with self.subTest(book=root.name, actor=name):
                    alpha = alpha_plane(read(root, actor["sheet"]))
                    height, width = len(alpha), len(alpha[0])
                    self.assertGreater(actor["scale"], 0)
                    self.assertTrue(any(0 in row for row in alpha))
                    rig = load(root, actor["rig"])
                    parts = rig["parts"]
                    self.assertTrue(parts)
                    self.assertEqual(len(rig["layers"]), len(parts))
                    for i, (x, y, w, h) in enumerate(parts):
                        self.assertTrue(0 <= x < x+w <= width and 0 <= y < y+h <= height, i)
                        self.assertTrue(any(any(row[x:x+w]) for row in alpha[y:y+h]), f"Empty part {i}")
                        for u, v, a, b in parts[:i]:
                            self.assertTrue(x+w <= u or u+a <= x or y+h <= v or v+b <= y,
                                            f"Overlapping rectangles at part {i}")
                    faces = set(rig.get("faces", {}).values())
                    self.assertTrue(faces.issubset(range(len(parts))))
                    self.assertIn("idle", rig["actions"])
                    for action, tracks in rig["actions"].items():
                        self.assertEqual(len(tracks), len(parts), action)
                        visible = set()
                        for i, track in enumerate(tracks):
                            last = -1
                            # A short track holds its first and last poses outside
                            # the encoded interval. An empty track is hidden.
                            for key in track:
                                t, x, y, angle, sx, sy, opacity = key
                                self.assertTrue(all(math.isfinite(v) for v in key))
                                self.assertTrue(0 <= t <= 1 and last < t, (action, i, t))
                                self.assertTrue(0 <= opacity <= 1)
                                if opacity >= .001 and abs(sx * sy) >= .00001:
                                    visible.add(i)
                                last = t
                        self.assertTrue(visible - faces, f"No body in {action}")
                        self.assertTrue(faces.issubset(visible), f"Missing face track in {action}")

    def test_scene_references(self):
        for root in BOOKS:
            book = load(root, "book.json")
            art = load(root, book["art"])
            rigs = {name: load(root, a["rig"]) for name, a in art["actors"].items()}
            for name, path in art["backgrounds"].items():
                with self.subTest(book=root.name, background=name):
                    data = read(root, path)
                    self.assertTrue(data.startswith(b"\xff\xd8") and data.endswith(b"\xff\xd9"))
            for name, path in art["props"].items():
                with self.subTest(book=root.name, prop=name):
                    alpha = alpha_plane(read(root, path))
                    self.assertTrue(any(any(row) for row in alpha))
                    self.assertTrue(any(0 in row for row in alpha))
            for _, chapter in contents(root):
                for scene in chapter["scenes"]:
                    with self.subTest(book=root.name, scene=scene["id"]):
                        self.assertIn(scene["bg"], art["backgrounds"])
                        self.assertIn(scene["speaker"], book["speakers"])
                        if scene.get("prop"):
                            self.assertIn(scene["prop"], art["props"])
                        cast = scene["cast"]
                        self.assertEqual(len({a["side"] for a in cast}), len(cast))
                        self.assertEqual(len({a["id"] for a in cast}), len(cast))
                        self.assertIn(scene["focus"], ["", "*"] + [a["id"] for a in cast])
                        for role in cast:
                            self.assertIn(role["side"], ("left", "right"))
                            self.assertIn(role["action"], rigs[role["id"]]["actions"])
                            self.assertGreaterEqual(role["at_ms"], 0)
                            self.assertGreater(role["duration_ms"], 0)
                        tr = scene["transition"]
                        self.assertIn(tr["type"], ("fade", "shadow", "cut"))
                        self.assertEqual(tr["ms"] == 0, tr["type"] == "cut")
                        self.assertGreaterEqual(tr["ms"], 0)
                        for fx in scene.get("sfx", []):
                            self.assertIn(fx["id"], book["sounds"])
                            self.assertTrue(0 <= fx["volume"] <= 1)
                            for voice in scene["voice"].values():
                                self.assertTrue(0 <= fx["at_ms"] < voice["end_ms"] - voice["start_ms"])

    def test_subtitles_match_audio(self):
        for root in BOOKS:
            book = load(root, "book.json")
            ends = defaultdict(int)
            for _, chapter in contents(root):
                for scene in chapter["scenes"]:
                    self.assertEqual(set(scene["voice"]), set(book["languages"]))
                    for lang in book["languages"]:
                        with self.subTest(book=root.name, scene=scene["id"], language=lang):
                            voice = scene["voice"][lang]
                            name = voice["file"]
                            start, end = voice["start_ms"], voice["end_ms"]
                            self.assertEqual(start, ends[name], f"Discontinuous slice in {name}")
                            self.assertGreater(end, start)
                            ends[name] = end
                            text = scene["text"][lang]
                            self.assertTrue(voice["words"])
                            previous_char = previous_ms = 0
                            words = []
                            for i, j, onset, release in voice["words"]:
                                self.assertTrue(previous_char <= i < j <= len(text), (i, j))
                                self.assertTrue(previous_ms <= onset < release <= end-start,
                                                (onset, release))
                                previous_char, previous_ms = j, release
                                words.append(text[i:j])
                            self.assertEqual(re.sub(r"\W", "", "".join(words)), re.sub(r"\W", "", text))
                            if lang == "en":
                                self.assertEqual(words, re.findall(r"[\w]+(?:['’\-]\w+)*", text))
                            if lang == "zh":
                                self.assertTrue(all(len(w) == 1 for w in words))
            sounds = set(book["sounds"].values())
            self.assertFalse(sounds.intersection(ends))
            self.assertEqual(set(ends) | sounds,
                             {x.relative_to(root).as_posix() for x in root.rglob("*.ogg")})
            for name in sorted(set(ends) | sounds):
                with self.subTest(book=root.name, file=name):
                    length = duration_ms(read(root, name))
                    self.assertGreater(length, 0)
                    if name in ends:
                        self.assertLessEqual(abs(ends[name] - length), 1)

    def test_verne_recording_scripts(self):
        root = DATA / "verne"
        scripts = load(root, "readings.json")
        lines = {s["id"]: s for entry, c in contents(root) if entry["file"].startswith("chapters/")
                 for s in c["scenes"]}
        self.assertEqual(len(scripts), 145)
        self.assertEqual([key for record in scripts for key in record["scenes"]], list(lines))
        for record in scripts:
            with self.subTest(clip=record["id"]):
                group = [lines[key] for key in record["scenes"]]
                self.assertTrue(group)
                self.assertEqual(set(record["spoken"]), {"zh", "en", "ja"})
                for lang, spoken in record["spoken"].items():
                    for line in group:
                        self.assertEqual(line["voice"][lang]["file"], f"audio/{lang}/{record['id']}.ogg")
                    caption = (" " if lang == "en" else "").join(line["text"][lang] for line in group)
                    if lang != "ja":
                        self.assertEqual(caption, spoken)
                        continue
                    # Japanese can mark dialogue boundaries, add pauses or
                    # spell words in katakana to steer the voice synthesizer.
                    def normalise(text):
                        return "".join(chr(ord(c)-96) if "ァ" <= c <= "ヶ" else c
                                       for c in text if c not in "「」、")

                    source, reading = normalise(caption), normalise(spoken)
                    for kind, i, j, u, v in difflib.SequenceMatcher(None, source, reading).get_opcodes():
                        if kind != "equal":
                            self.assertRegex(source[i:j], r"^[\u3400-\u9fff]+$")
                            self.assertRegex(reading[u:v], r"^[\u3040-\u309fー]+$")


if __name__ == "__main__":
    unittest.main()
