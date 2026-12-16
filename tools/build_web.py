#!/usr/bin/env python3
"""Build a self-contained static reader for the named book directories."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import html
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import sys
import tempfile

PROJECT = Path(__file__).resolve().parents[1]
ENGINE = PROJECT / 'engine'
MIB = 1024 * 1024
IMAGE = {'.jpg', '.jpeg', '.webp', '.png'}
SOUND = {'.mp3', '.m4a', '.ogg', '.wav', '.flac'}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def identifier(value):
    require(isinstance(value, str) and re.fullmatch(r'[\w-]+', value), f'Invalid book id: {value}')
    return value


def local_path(name):
    require(isinstance(name, str) and name and not name.startswith('/')
            and all(part and not part.startswith('.') for part in name.split('/'))
            and not any(ch in name for ch in '\\:\x00?#%'),
            f'Expected a relative path inside one book: {name!r}')
    return PurePosixPath(name)


def read_file(root, name):
    path = root / local_path(name)
    require(path.is_file() and path.resolve().is_relative_to(root),
            f'Missing or outside this book: {name}')
    with path.open('rb') as handle:
        header = handle.read(64)
        require(header, f'Empty file: {name}')
        require(not header.startswith(b'version https://git-lfs.github.com/spec/'),
                f'Fetch Git LFS objects first: {name}')
    return path


def read_json(root, name):
    def unique(items):
        obj = {}
        for key, val in items:
            require(key not in obj, f'Duplicate key in {name}: {key}')
            obj[key] = val
        return obj
    require(local_path(name).suffix == '.json', f'Expected JSON file: {name}')
    return json.loads(read_file(root, name).read_text('utf-8'), object_pairs_hook=unique)


def run(args):
    try:
        cmd = subprocess.run(args, capture_output=True)
    except FileNotFoundError as exc:
        raise ValueError(f'Install {args[0]} and add it to PATH') from exc
    require(cmd.returncode == 0, cmd.stderr.decode('utf-8', errors='replace') or f'{args[0]} failed')
    return cmd.stdout


def dimensions(path):
    raw = run(['ffprobe', '-v', 'error', '-protocol_whitelist', 'file',
               '-select_streams', 'v:0', '-show_entries', 'stream=width,height',
               '-of', 'csv=p=0', path])
    width, height = map(int, raw.strip().split(b','))
    require(width > 0 and height > 0, f'Invalid image dimensions: {path.name}')
    return width, height


def media(root, outputs, source, kind, prefix, xhs, mp3):
    path = read_file(root, source)
    require(path.suffix.lower() in (IMAGE if kind == 'image' else SOUND),
            f'Unsupported {kind}: {source}')
    name = local_path(source)
    if xhs and kind == 'image':
        name = name.with_suffix('.webp')
    if (mp3 or xhs) and kind == 'audio':
        name = name.with_suffix('.mp3')
    output = str(PurePosixPath('assets', prefix, name))
    if output in outputs:
        require(outputs[output] == path, f'Media path collision: {source}')
    outputs[output] = path
    return './' + output


def pack_book(root, outputs, *, xhs=False, mp3=False):
    """Resolve references in a single book. Never walk the source directory."""
    root = root.resolve()
    book = read_json(root, 'book.json')
    book_id = identifier(book['id'])
    require(book['version'] == 1, f'Unsupported book version: {book_id}')
    languages = book['languages']
    require(languages and len(set(languages)) == len(languages), f'Invalid languages in {book_id}')
    if xhs:
        require('en' in languages, f'{book_id} has no English edition')
        book['languages'] = ['en']

    def img(name):
        return media(root, outputs, name, 'image', book_id, xhs, mp3)

    def audio(name):
        return media(root, outputs, name, 'audio', book_id, xhs, mp3)

    def localized(obj, field):
        if xhs and isinstance(obj.get(field), dict):
            obj[field] = {'en': obj[field]['en']}

    for field in ('title', 'author'):
        localized(book, field)
    for key in book.get('speakers', {}):
        localized(book['speakers'], key)

    art = read_json(root, book['art'])
    book['art'] = art
    for group in ['backgrounds', 'props']:
        art[group] = {k: img(v) for k, v in art.get(group, {}).items()}
    for actor in art['actors'].values():
        localized(actor, 'name')
        if xhs:
            actor['original_size'] = dimensions(read_file(root, actor['sheet']))
        actor['sheet'] = img(actor['sheet'])
        actor['rig'] = read_json(root, actor['rig'])

    book['sounds'] = {key: audio(value) for key, value in book.get('sounds', {}).items()}
    routes = read_json(root, book['routes']) if book.get('routes') else {}
    book['routes'] = routes
    for gate in routes.get('choices', []):
        localized(gate, 'prompt')
        for option in gate['options']:
            localized(option, 'label')
    require(book['chapters'], f'Empty book: {book_id}')
    for chapter in book['chapters'] + routes.get('endings', []):
        for field in ('title', 'place'):
            localized(chapter, field)
        if xhs:
            chapter.pop('source', None)
        name = chapter.pop('file', '')
        if not name and chapter['id'] == routes.get('default_end'):
            continue
        scenes = read_json(root, name)['scenes']
        require(scenes, f'Empty chapter: {name}')
        chapter['scenes'] = scenes
        for line in scenes:
            line.pop('spoken', None)  # synthesis script, never part of a reader bundle
            localized(line, 'text')
            localized(line, 'voice')
            for lang in book['languages']:
                voice = line['voice'][lang]
                voice['file'] = audio(voice['file'])
                require(voice['end_ms'] > voice['start_ms'] >= 0,
                        f'Invalid audio slice in {name}: {line["id"]}/{lang}')
    return book


def reencode(item, work, *, xhs=False, mp3=False, ratio=0.62, quality=64, bitrate=24):
    name, path = item
    if xhs and path.suffix.lower() in IMAGE:
        w, h = dimensions(path)
        return name, run(['cwebp', '-quiet', '-m', '4', '-q', str(quality), '-alpha_q', '90',
                          '-resize', str(max(1, round(w*ratio))), str(max(1, round(h*ratio))),
                          path, '-o', '-'])
    if (mp3 or xhs) and path.suffix.lower() in SOUND:
        # Emit to a seekable file so the MP3 records delay and padding.
        tmp = work / name
        tmp.parent.mkdir(parents=True, exist_ok=True)
        run(['ffmpeg', '-nostdin', '-v', 'error', '-y', '-protocol_whitelist', 'file',
             '-i', path, '-map', '0:a:0', '-map_metadata', '-1', '-ar', '22050' if xhs else '24000',
             '-ac', '1', '-c:a', 'libmp3lame', '-b:a', f'{bitrate if xhs else 48}k', tmp])
        return name, tmp.read_bytes()
    return name, path.read_bytes()


def files_for(roots, *, xhs=False, mp3=False, gizlet=False, ratio=0.62, quality=64, bitrate=24):
    require(roots, 'Specify a book directory')
    require(not xhs or len(roots) == 1, 'Xiaohongshu takes a single book')
    outputs = {}
    books = [pack_book(p, outputs, xhs=xhs, mp3=mp3) for p in roots]
    require(len({b['id'].casefold() for b in books}) == len(books), 'Duplicate book id')
    require(len(set(s.casefold() for s in outputs)) == len(outputs), 'Duplicate media path')
    template = (ENGINE / 'index.html').read_text('utf-8')
    platform = 'gizlet' if gizlet else 'xhs' if xhs else 'web'
    script = '<script type="module" src="./platform.js"></script>' if gizlet else '<script src="./platform.js"></script>'
    title = books[0]['title'][books[0]['languages'][0]]
    template = template.replace('@@TITLE@@', html.escape(title)).replace('@@PLATFORM@@', script)
    template = template.replace('@@FRAME@@', (ENGINE / 'frame.svg').read_text('utf-8'))
    template = template.replace('@@MODE@@', platform)
    notices = {p: (PROJECT / p).read_bytes() for p in ('LICENSE', 'ASSETS.md') if (PROJECT / p).is_file()}
    credits = [notices['LICENSE'].decode('utf-8')]
    if xhs:
        credits.insert(0, 'Shadow Theatre · ' + title + '\n' + books[0]['author']['en'] +
                       '\nIllustrations use OpenAI image generation. Voices use Forge and Doubao Seed TTS 2.0. Timing uses Qwen3 ForcedAligner. Sound effects are procedurally generated.')
    elif 'ASSETS.md' in notices:
        credits.insert(0, notices['ASSETS.md'].decode('utf-8'))
    template = template.replace('@@CREDITS@@', html.escape('\n\n'.join(credits)))
    result = {'index.html': template.encode('utf-8')}
    if not xhs:
        result.update(notices)
    for name in ['style.css', 'score.js', 'stage.js', 'reader.js']:
        result[name] = (ENGINE / name).read_bytes()
    result['platform.js'] = ((PROJECT / 'xhs' / 'platform.js') if xhs
                             else (ENGINE / f'{platform}.js')).read_bytes()
    # Classic scripts can load local data without fetch, XHR or modules.
    data = json.dumps(books, ensure_ascii=False, allow_nan=False, separators=(',', ':'))
    result['books.js'] = ('window.storyBooks=JSON.parse(' + json.dumps(data, ensure_ascii=False)
                          .replace('\u2028', '\\u2028').replace('\u2029', '\\u2029') + ');\n').encode('utf-8')
    with tempfile.TemporaryDirectory() as d, ThreadPoolExecutor(max_workers=4) as pool:
        def convert(item):
            return reencode(item, Path(d), xhs=xhs, mp3=mp3, ratio=ratio, quality=quality, bitrate=bitrate)
        for key, raw in pool.map(convert, outputs.items()):
            require(raw, f'Empty output: {key}')
            result[key] = raw
    return books[0]['id'], result


def write_web(roots, dest, *, mp3=False, gizlet=False):
    dest = dest.resolve()
    for folder in roots + [ENGINE, PROJECT / 'data']:
        require(not dest.is_relative_to(folder.resolve()) and not folder.resolve().is_relative_to(dest),
                'Use a separate web output folder')
    if dest.exists() and any(dest.iterdir()):
        entry = dest / 'index.html'
        require(entry.is_file() and 'Storybook Reader v1' in entry.read_text('utf-8'),
                f'Refusing to overwrite unrelated files in {dest}')
    _, files = files_for(roots, mp3=mp3, gizlet=gizlet)
    dest.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        output = Path(tmp) / 'web'
        for name, raw in files.items():
            target = output / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(raw)
        if dest.exists():
            os.replace(dest, Path(tmp) / 'old')
        try:
            os.replace(output, dest)
        except OSError:
            if (Path(tmp) / 'old').exists():
                os.replace(Path(tmp) / 'old', dest)
            raise
    print(f'Built {len(roots)} book(s), {len(files)} files in {dest}')


def main():
    cmd = argparse.ArgumentParser(description=__doc__)
    cmd.add_argument('books', type=Path, nargs='*', help='Book directory or directories (defaults to data/default.txt)')
    cmd.add_argument('--output', type=Path, default=Path('dist/web'))
    cmd.add_argument('--mp3', action='store_true', help='Transcode audio for platforms without Ogg support')
    cmd.add_argument('--gizlet', action='store_true', help='Use the gizlet.io /sdk/input/1.js bridge')
    args = cmd.parse_args()
    books = args.books or [PROJECT / 'data' / identifier((PROJECT / 'data/default.txt').read_text('utf-8').strip())]
    write_web(books, args.output, mp3=args.mp3, gizlet=args.gizlet)


if __name__ == '__main__':
    try:
        main()
    except (ValueError, KeyError, TypeError, OSError) as exc:
        sys.exit(f'build_web: {exc}')
