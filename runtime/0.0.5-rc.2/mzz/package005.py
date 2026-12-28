"""Build the incremental Mzz package for the pinned 0.0.3 installation."""
import argparse
import hashlib
import json
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parent
BASE = '516ab4598a7ffec2cd3be7a88606a6dc07d7fd79845cc230afef5a9852207405'


def digest(data):
    return hashlib.sha256(data).hexdigest()


def build(renderer, archive, reference=False):
    data = renderer.read_bytes()
    if data[:2] != b'MZ' or digest(data) == BASE:
        raise ValueError('expected rebuilt PE')
    manifest = json.loads((ROOT/'VI Mzz Engine 005.json').read_text('utf8'))
    if reference and manifest['sha256'] != digest(data):
        raise ValueError('release digest mismatch')
    manifest['sha256'] = digest(data)
    if not reference:
        manifest['build_id'] = 'local-' + manifest['sha256'][:16]
    files = {'bin/larp.exe':data, 'VI Mzz Engine.json':(json.dumps(manifest, indent=2, ensure_ascii=False)+'\n').encode(),
             'LICENSE':(ROOT.parent/'LICENSE').read_bytes(),
             'mzz/TRIAL.md':(ROOT/'TRIAL.md').read_bytes(),
             'mzz/series-s-005.ini':(ROOT/'series-s-005.ini').read_bytes()}
    with ZipFile(archive,'x',ZIP_DEFLATED) as z:
        for name, blob in files.items():
            z.writestr(name,blob)
    with ZipFile(archive) as z:
        if z.testzip() or any(z.read(k)!=v for k,v in files.items()):
            raise ValueError('invalid package')


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('renderer',type=Path)
    p.add_argument('archive',type=Path)
    p.add_argument('--reference', action='store_true')
    a = p.parse_args()
    build(a.renderer,a.archive,a.reference)
