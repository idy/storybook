"""Offline packager failure modes and book isolation. No release artifacts."""
from pathlib import Path
import io
import json
import sys
import tempfile
import unittest
import zipfile
import random

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
from build_web import pack_book, write_web  # noqa: E402
from pack_xhs import archive  # noqa: E402


class OfflinePackage(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.tmp = Path(work.name).resolve()
        self.entry = {'index.html': b'<title>Offline</title><script src="./main.js"></script>', 'main.js': b'1'}
        for title in ('one', 'two'):
            source = self.tmp / title
            source.mkdir()
            for lang in ('zh', 'en'):
                (source / f'{lang}.ogg').write_bytes(f'{title}-{lang}'.encode())
            (source / 'backdrop.jpg').write_bytes(b'backdrop')
            manifest = {
                'version': 1, 'id': title, 'title': {'zh': '故事', 'en': title}, 'languages': ['zh', 'en'],
                'chapters': [{'id': 'chapter', 'file': 'story.json', 'source': 'https://example.org/'}],
                'author': {'en': 'Storybook'}, 'art': 'art.json'
            }
            self.write(source / 'art.json', {'backgrounds': {'sky': 'backdrop.jpg'}, 'actors': {}})
            self.write(source / 'book.json', manifest)
            self.write(source / 'story.json', {'scenes': [{
                'id':'one', 'text':{'en':'Read', 'zh':'读'},
                'voice':{lang: {'start_ms':0, 'end_ms':1000, 'file':lang+'.ogg'} for lang in ('zh', 'en')},
            }]})
        self.book = self.tmp / 'one'

    @staticmethod
    def write(file, payload):
        file.write_text(json.dumps(payload), encoding='utf-8')

    def test_select_only_requested_book(self):
        for title in ('one', 'two'):
            outputs = {}
            book = pack_book(self.tmp / title, outputs, xhs=True)
            self.assertEqual(book['languages'], ['en'])
            self.assertNotIn('source', book['chapters'][0])
            self.assertEqual(set(outputs), {f'assets/{title}/backdrop.webp', f'assets/{title}/en.mp3'})
            self.assertEqual(outputs[f'assets/{title}/en.mp3'].read_bytes(), f'{title}-en'.encode())

    def test_missing_or_out_of_tree_file(self):
        (self.book / 'en.ogg').unlink()
        with self.assertRaisesRegex(ValueError, 'en.ogg'):
            pack_book(self.book, {}, xhs=True)
        (self.book / 'en.ogg').symlink_to(self.tmp / 'two/en.ogg')
        with self.assertRaisesRegex(ValueError, 'outside'):
            pack_book(self.book, {}, xhs=True)
        self.write(self.book / 'art.json', {'backgrounds':{'sky':'../two/backdrop.jpg'}})
        with self.assertRaisesRegex(ValueError, 'relative path'):
            pack_book(self.book, {}, xhs=True)

    def test_missing_lfs_blob(self):
        (self.book / 'backdrop.jpg').write_bytes(b'version https://git-lfs.github.com/spec/v1')
        with self.assertRaisesRegex(ValueError, 'LFS'):
            pack_book(self.book, {}, xhs=True)

    def test_exact_entries_are_reproducible(self):
        raw = archive(self.entry)
        self.assertEqual(raw, archive(self.entry))
        with zipfile.ZipFile(io.BytesIO(raw)) as package:
            self.assertEqual(set(package.namelist()), set(self.entry))

    def test_rejects_bad_html_and_assets(self):
        for name in ('/asset.js', '../song.mp3', 'more.html', 'song.ogg', 'bad.wasm'):
            with self.assertRaises(ValueError):
                archive({**self.entry, name:b'1'})
        for tag in (b'<script>1</script>', b'<button onclick="x()">', b'<img src="https://example.org/a.jpg">'):
            with self.assertRaises(ValueError):
                archive({'index.html':tag})

    def test_limits(self):
        with self.assertRaisesRegex(ValueError, '2000'):
            archive({**self.entry, **{f'{n}.js':b'1' for n in range(1999)}})
        with self.assertRaisesRegex(ValueError, '30 MiB'):
            archive({**self.entry, 'big.js':b'x'*(30*1024*1024)})
        with self.assertRaisesRegex(ValueError, '10 MiB'):
            archive({**self.entry, 'huge.webp':random.Random(0).randbytes(10*1024*1024)})

    def test_refuses_unsafe_publication_folder(self):
        with self.assertRaisesRegex(ValueError, 'separate'):
            write_web([self.book], self.book)
        output = self.tmp / 'work'
        output.mkdir()
        (output / 'keep').write_text('other output')
        with self.assertRaisesRegex(ValueError, 'unrelated'):
            write_web([self.book], output)
        self.assertEqual((output / 'keep').read_text(),'other output')


if __name__ == '__main__':
    unittest.main()
