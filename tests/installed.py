"""Exercise the exact packaged executable from a clean, network-independent tree."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile


def verify(package):
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp)
        app = home / 'Storybook'
        save = home / 'Progress'
        save.mkdir()
        with zipfile.ZipFile(package) as z:
            names = set(z.namelist())
            assert len(names) == len(z.namelist())
            checks = dict(line.split('  ', 1)[::-1] for line in z.read('CHECKSUMS').decode().splitlines())
            assert set(checks) == names - {'CHECKSUMS'}
            for path, digest in checks.items():
                assert hashlib.sha256(z.read(path)).hexdigest() == digest, path
            manifest = json.loads(z.read('manifest.json'))
            assert manifest['id'] == 'io.github.idy.storybook'
            assert manifest['entry'] in names
            assert not any(name.endswith('.gzla') for name in names)
            z.extractall(app)
        program = app / manifest['entry']
        program.chmod(0o755)
        assert (app / 'assets/fonts/GizletSans-Bold.ttf').is_file()
        # The player should work outside the checkout. No user profile or saved
        # progress is touched by the synthetic controls.
        trace = home / 'controls.json'
        env = dict(os.environ, GIZLET_APP_DIR=str(app), GIZLET_SAVE_DIR=str(save),
                   GIZLET_LANG='zh', STORYBOOK_REPLAY=str(trace))

        def play(keys, *args):
            trace.write_text(json.dumps([{'button': k} if isinstance(k, str)
                                         else {'ms': k} for k in keys]), encoding='utf-8')
            raw = subprocess.check_output([str(program), *args], cwd=home, env=env,
                                          timeout=35, stderr=subprocess.STDOUT)
            state = json.loads(raw.decode('utf-8').strip().splitlines()[-1])
            return state

        for ch in (1, 23, 45):
            keys = ['start'] + ['down'] * (ch-1) + ['a', 50, 'x']
            state = play(keys)
            assert state['position']['scene'] == f'c{ch:02}s01', state
            assert state['language'] == 'en', state
        end = play(['a', 4_000_000])
        assert end['position']['finished'] and end['completed'] == ['compass'], end
        fork = play(['right', 'a', 600_000])
        assert fork['position']['waiting'], fork
        second = play(['a', 120_000], '--book', str(app / 'data/tide'))
        assert second['book'] == 'tide' and second['position']['finished'], second
        print(manifest['target'], manifest['version'], len(names), 'files, replay passed')


if __name__ == '__main__':
    verify(Path(sys.argv[1]))
