#!/usr/bin/env python3
"""Assemble one portable GZL from a native executable or the hosted web build."""
import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / 'dist'


def checked(path):
    if path.is_symlink() or not path.is_file():
        raise ValueError(f'Expected regular file: {path}')
    b = path.read_bytes()
    if not b or b.startswith(b'version https://git-lfs.github.com/spec/'):
        raise ValueError(f'Empty file or Git LFS pointer: {path}')
    return b


def tree(root, prefix):
    if not root.is_dir():
        raise FileNotFoundError(root)
    for p in sorted(root.rglob('*')):
        if p.is_symlink():
            raise ValueError(f'Symlink in distribution: {p}')
        if p.is_file() and not any(part.startswith('.') or part=='__pycache__' for part in p.relative_to(root).parts):
            yield prefix+p.relative_to(root).as_posix(), p


def build(target, artifact):
    spec = tomllib.loads((ROOT / 'gizlet.toml').read_text('utf-8'))
    pkg, = [p for p in spec['packages'] if p['target'] == target]
    meta = {k: spec[k] for k in ('id','name','names','version','kind','platform','category',
                                   'subcategories','description','descriptions','color','runtime')}
    meta.update(pkg, schema=3, icon='icon.png')
    web = target=='wasm32-unknown-emscripten'
    files = {'icon.png': ROOT / spec['icon']}
    if web:
        files.update(tree(artifact,''))
    else:
        files[pkg['entry']] = artifact
        files.update(tree(ROOT/'assets', 'assets/'))
        files.update(tree(ROOT/'data', 'data/'))
        files['ASSETS.md'] = ROOT/'ASSETS.md'
        files['LICENSE'] = ROOT/'LICENSE'
    files.update(tree(ROOT/'licenses','licenses/'))
    if pkg['entry'] not in files or {'manifest.json','CHECKSUMS'}.intersection(files):
        raise ValueError('Missing entry or reserved package file')
    if len(set(k.casefold() for k in files))!=len(files):
        raise ValueError('Ambiguous file name')
    DIST.mkdir(exist_ok=True)
    output = DIST / "{id}-{version}-{target}-{tier}.gzl".format(**meta)
    checks = []
    with tempfile.TemporaryDirectory(dir=DIST) as scratch:
        stage = Path(scratch) / 'game.gzl'
        with zipfile.ZipFile(stage,'w',allowZip64=False) as z:
            def add(key, data):
                slot = zipfile.ZipInfo(key)
                slot.create_system = 3
                slot.external_attr = (0o100755 if not web and key == pkg['entry'] else 0o100644) << 16
                z.writestr(slot,data,compress_type=zipfile.ZIP_DEFLATED,compresslevel=6)
                checks.append(hashlib.sha256(data).hexdigest()+'  '+key+'\n')
            add('manifest.json',(json.dumps(meta, ensure_ascii=False,indent=2)+'\n').encode())
            for name, path in sorted(files.items()):
                add(name,checked(path))
            add('CHECKSUMS',''.join(sorted(checks,key=lambda s:s[66:])).encode())
        with zipfile.ZipFile(stage) as z:
            assert len(z.namelist())==len(files)+2
            for line in z.read('CHECKSUMS').decode('utf-8').splitlines():
                sha, name = line.split('  ',1)
                if hashlib.sha256(z.read(name)).hexdigest()!=sha:
                    raise ValueError(name)
        os.replace(stage,output)
    print(output)


if __name__=='__main__':
    build(sys.argv[1],Path(sys.argv[2]))
