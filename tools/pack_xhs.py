#!/usr/bin/env python3
"""Manually build one offline English read-along for Xiaohongshu.

python3 tools/pack_xhs.py data/verne --check
python3 tools/pack_xhs.py data/verne --output-dir dist/xhs
Requires Python 3.9+, ffmpeg, ffprobe and cwebp. Does not upload.
"""
import argparse
from html.parser import HTMLParser
import io
import os
from pathlib import Path
import sys
import tempfile
import zipfile

from build_web import MIB, files_for, require, local_path


class Entry(HTMLParser):
    def __init__(self, files):
        super().__init__()
        self.files = files

    def handle_starttag(self, tag, attrs):
        props = dict(attrs)
        require(tag not in ('base', 'iframe', 'object', 'embed'), f'Unsupported <{tag}>')
        if tag == 'script':
            require(props.get('src') and not props.get('type'), 'Use external classic scripts only')
        for key, ref in attrs:
            require(not key.startswith('on'), f'Inline handler: {key}')
            if key in ('src', 'href', 'xlink:href', 'poster') and ref and not ref.startswith('#'):
                require(ref.removeprefix('./') in self.files, f'Unlisted or external reference: {ref}')


def archive(files):
    require(0 < len(files) <= 2000, f'Too many entries: {len(files)} > 2000')
    require('index.html' in files, 'Missing root index.html')
    allow = {'.css', '.js', '.webp', '.mp3', '.woff', '.woff2'}
    for name in files:
        require(name == 'index.html' or local_path(name).suffix.lower() in allow, f'Unsupported file: {name}')
    check = Entry(files)
    check.feed(files['index.html'].decode('utf-8'))
    check.close()
    raw = sum(map(len, files.values()))
    require(raw <= 30*MIB, f'Unpacked contents exceed 30 MiB ({raw/MIB:.2f} MiB)')
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, 'w') as z:
        for name, data in sorted(files.items()):
            z.writestr(zipfile.ZipInfo(name), data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    size = stream.tell()
    require(size <= 10*MIB, f'ZIP exceeds 10 MiB ({size/MIB:.2f} MiB). Reduce image scale or bitrate.')
    with zipfile.ZipFile(stream) as z:
        require(z.testzip() is None, 'Archive integrity check failed')
    print(f'{len(files)} files | ZIP {size/MIB:.2f}/10 MiB | unpacked {raw/MIB:.2f}/30 MiB')
    return stream.getvalue()


def build(root, **profile):
    name, files = files_for([root], xhs=True, **profile)
    return name, archive(files)


def main():
    cmd = argparse.ArgumentParser(description=__doc__)
    cmd.add_argument('book', type=Path)
    cmd.add_argument('--output-dir', type=Path, default=Path('dist/xhs'))
    cmd.add_argument('--check', action='store_true', help='Build and verify in memory without saving a ZIP')
    cmd.add_argument('--scale', type=float, default=0.62, help='Image size multiplier in (0,1]')
    cmd.add_argument('--quality', type=int, default=64, help='WebP quality from 1 to 100')
    cmd.add_argument('--bitrate', type=int, default=24, choices=[16, 24, 32], help='MP3 kbps')
    args = cmd.parse_args()
    require(0 < args.scale <= 1 and 1 <= args.quality <= 100, 'Invalid image profile')
    name, data = build(args.book, ratio=args.scale, quality=args.quality, bitrate=args.bitrate)
    if args.check:
        print('Check passed. No ZIP created.')
        return
    dest = args.output_dir / (name + '.zip')
    require(not dest.resolve().is_relative_to(args.book.resolve()), 'Choose an output outside the book')
    dest.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        staged = Path(tmp) / dest.name
        staged.write_bytes(data)
        os.replace(staged, dest)
    print(dest)


if __name__ == '__main__':
    try:
        main()
    except (ValueError, OSError, KeyError, TypeError, zipfile.BadZipFile) as exc:
        sys.exit(f'pack_xhs: {exc}')
