"""Builds dist/FireRed-Reforged-3D-Setup.exe: the setup program with the game and the import tools
appended to it (see installer/src/payload.rs for the format).

Run after:
  rust-prototype/tools/build.ps1 -Release        (the game, in rust-prototype/output)
  cargo build --release   (in installer/)        (the setup program)

Everything downloaded is pinned by SHA-256. Nothing from the player's own games is ever packed:
only the base assets (shaders, textures) are taken from the game output.

Usage: python installer/make_payload.py [--version X.Y.Z]
"""
import hashlib
import os
import pathlib
import shutil
import struct
import subprocess
import sys
import urllib.request
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
PROTO = ROOT / 'rust-prototype'
INST = ROOT / 'installer'
CACHE = INST / '.cache'
STAGE = CACHE / 'stage'
DIST = ROOT / 'dist'
OUTPUT = PROTO / 'output'

PYTHON = ('https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip',
          '4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3')
HACTOOL = ('https://github.com/SciresM/hactool/releases/download/1.4.0/hactool-1.4.0-win.zip',
           '36e9a221c8a7949c86ada9388eb703c90663aedfe9f65b6032429614c5e1abe8')
HACTOOL_LICENSE = ('https://raw.githubusercontent.com/SciresM/hactool/1.4.0/LICENSE',
                   'bde8a8c9f1fdcecaec2dd6f4733ed939a5ff2317a72126668e61ecae049eb5ab')
GBA_AUDIO = ('https://github.com/mudassarzahid/gba-audio-tools.git', '45e84ba8a5a47b22e56dac7e4e87b1ac605bcb19')
GCC = pathlib.Path(os.environ.get('MINGW_BIN', r'C:\msys64\mingw64\bin')) / 'gcc.exe'

GAME_EXE = 'FireRed Native 3D Prototype.exe'
INSTALLED_EXE = 'FireRed Reforged 3D.exe'
# Folders that only ever hold files made from the player's own games: never packed.
PRIVATE_ASSETS = {'battle', 'music', 'letsgo', 'models'}
# The only asset folders a release carries (an allowlist, so nothing else slips in).
SHIPPED_ASSETS = {'shaders', 'textures'}
DEFAULT_CONFIG = ('[Prototype]\nbattle_slice=1\nsource_textures=1\nmusic=0\nfree_movement=1\nthird_person=1\n'
                  'diagonal_movement=1\ncamera_rotation=1\nsmooth_movement=1\n')
MAGIC = b'FR3DPAY1'


def log(*a):
    print(*a, flush=True)


def sha256(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for chunk in iter(lambda: f.read(1 << 20), b''):
            h.update(chunk)
    return h.hexdigest()


def fetch(url, digest):
    """Downloads once into the cache and refuses anything whose SHA-256 doesn't match the pin."""
    CACHE.mkdir(parents=True, exist_ok=True)
    path = CACHE / url.rsplit('/', 1)[1]
    if not path.exists() or sha256(path) != digest:
        log('download', url)
        tmp = path.with_suffix(path.suffix + '.part')
        with urllib.request.urlopen(url, timeout=120) as r, open(tmp, 'wb') as f:
            shutil.copyfileobj(r, f)
        got = sha256(tmp)
        if got != digest:
            tmp.unlink()
            raise SystemExit(f'SHA-256 mismatch for {url}: {got}')
        os.replace(tmp, path)
    return path


def run(*cmd, **kw):
    log('>', ' '.join(str(c) for c in cmd))
    subprocess.run([str(c) for c in cmd], check=True, **kw)


def stage_game(version):
    game = STAGE / 'game'
    exe = OUTPUT / GAME_EXE
    if not exe.exists():
        raise SystemExit(f'{exe} is missing: run rust-prototype/tools/build.ps1 -Release first')
    game.mkdir(parents=True)
    shutil.copy2(exe, game / INSTALLED_EXE)
    for dll in OUTPUT.glob('*.dll'):
        shutil.copy2(dll, game / dll.name)
    (game / 'data').mkdir()
    for f in (OUTPUT / 'data').glob('*.json'):
        shutil.copy2(f, game / 'data' / f.name)
    for name in sorted(SHIPPED_ASSETS):
        if not (OUTPUT / 'assets' / name).is_dir():
            raise SystemExit(f'output/assets/{name} is missing')
        shutil.copytree(OUTPUT / 'assets' / name, game / 'assets' / name)
    shutil.copy2(INST / 'assets' / 'icon.ico', game / 'FireRed Reforged 3D.ico')
    (game / 'config.ini').write_text(DEFAULT_CONFIG, encoding='utf-8')
    for private in PRIVATE_ASSETS:
        assert not (game / 'assets' / private).exists()
    assert {p.name for p in (game / 'assets').iterdir()} == SHIPPED_ASSETS
    log('game staged')


def stage_python():
    py = STAGE / 'importer' / 'python'
    with zipfile.ZipFile(fetch(*PYTHON)) as z:
        z.extractall(py)
    pth = next(py.glob('python3*._pth'))
    zip_name = next(py.glob('python3*.zip')).name
    # The embedded Python only searches what this file lists (script folders are not added).
    pth.write_text('\n'.join([zip_name, '.', r'Lib\site-packages',
                              r'..\repo\rust-prototype\tools\letsgo', r'..\repo\rust-prototype\tools']) + '\n',
                   encoding='ascii')
    run(sys.executable, '-m', 'pip', 'install', '--disable-pip-version-check', '--no-compile',
        '--require-hashes', '--only-binary=:all:', '--no-deps',
        '--platform', 'win_amd64', '--python-version', '3.12', '--implementation', 'cp',
        '--target', py / 'Lib' / 'site-packages', '-r', INST / 'requirements.txt')
    log('python staged')


def gba_audio_checkout():
    ref = PROTO / 'reference' / 'gba-audio-tools'
    url, rev = GBA_AUDIO
    if not ref.exists():
        run('git', 'clone', '--no-checkout', url, ref)
    head = subprocess.run(['git', '-C', str(ref), 'rev-parse', 'HEAD'], capture_output=True, text=True).stdout.strip()
    if head != rev:
        run('git', '-C', ref, 'fetch', 'origin', rev)
    # Always check out: a fresh --no-checkout clone has the right HEAD but no files yet.
    run('git', '-C', ref, 'checkout', '--detach', '--force', rev)
    if not (ref / 'src' / 'gba_audio').is_dir():
        raise SystemExit(f'gba-audio-tools checkout at {rev} has no src/gba_audio')
    return ref


def stage_import_tools():
    repo = STAGE / 'importer' / 'repo'
    tools = repo / 'rust-prototype' / 'tools'
    (tools / 'letsgo').mkdir(parents=True)
    for name in ('import_battle_art.py', 'import_music.py'):
        shutil.copy2(PROTO / 'tools' / name, tools / name)
    for f in (PROTO / 'tools' / 'letsgo').glob('*.py'):
        if not f.name.startswith('render_'):  # Blender preview scripts, not part of the import
            shutil.copy2(f, tools / 'letsgo' / f.name)
    data = repo / 'rust-prototype' / 'data'
    data.mkdir(parents=True)
    shutil.copy2(PROTO / 'data' / 'world.json', data / 'world.json')
    symbols = repo / 'FireRedLeafGreenRecomp' / 'variants' / 'firered' / 'symbols'
    symbols.mkdir(parents=True)
    for name in ('all_symbols.tsv', 'all_symbols_rev1.tsv'):
        shutil.copy2(ROOT / 'FireRedLeafGreenRecomp' / 'variants' / 'firered' / 'symbols' / name, symbols / name)

    ref = gba_audio_checkout()
    audio = repo / 'rust-prototype' / 'reference' / 'gba-audio-tools'
    shutil.copytree(ref / 'src' / 'gba_audio', audio / 'src' / 'gba_audio',
                    ignore=shutil.ignore_patterns('_native*', '__pycache__'))
    shutil.copytree(ref / 'core', audio / 'core')  # GPL source travels with the binary built from it
    shutil.copy2(ref / 'LICENSE', audio / 'LICENSE')
    (audio / 'REVISION').write_text(GBA_AUDIO[1] + '\n', encoding='ascii')
    core = ref / 'core'
    sources = ['extractor/extractor.c', 'extractor/extractor_mp2k.c', 'extractor/extractor_webfoot.c',
               'mp2k/mp2k.c', 'webfoot/webfoot.c']
    env = dict(os.environ, PATH=str(GCC.parent) + os.pathsep + os.environ.get('PATH', ''))
    run(GCC, '-shared', '-O2', '-static-libgcc', '-DGBA_AUDIO_BUILD_SHARED', '-I' + str(core),
        *[core / s for s in sources], '-o', audio / 'src' / 'gba_audio' / '_native-local.pyd', env=env)

    hac = STAGE / 'importer' / 'hactool'
    hac.mkdir(parents=True)
    with zipfile.ZipFile(fetch(*HACTOOL)) as z:
        (hac / 'hactool.exe').write_bytes(z.read('hactool.exe'))
    shutil.copy2(fetch(*HACTOOL_LICENSE), hac / 'LICENSE')
    log('import tools staged')


def write_notices():
    """Licences and notices travel WITH the game (game/licenses), so players keep them after the
    import tools' temporary folder is gone; the GPL audio library's full source is included."""
    lic = STAGE / 'game' / 'licenses'
    lic.mkdir(parents=True)
    py = STAGE / 'importer' / 'python'
    shutil.copy2(py / 'LICENSE.txt', lic / 'python-LICENSE.txt')
    for info in (py / 'Lib' / 'site-packages').glob('*.dist-info'):
        for f in list(info.glob('LICENSE*')) + list(info.glob('licenses/*')) + list(info.glob('COPYING*')):
            if f.is_file():
                shutil.copy2(f, lic / f"{info.name.split('-')[0]}-{f.name}")
    shutil.copy2(STAGE / 'importer' / 'hactool' / 'LICENSE', lic / 'hactool-LICENSE.txt')
    audio = STAGE / 'importer' / 'repo' / 'rust-prototype' / 'reference' / 'gba-audio-tools'
    src = lic / 'gba-audio-tools-source'
    shutil.copytree(audio, src, ignore=shutil.ignore_patterns('_native*', '__pycache__'))
    text = f"""FireRed Reforged 3D - third-party components

The game and its setup use these components. Their licence texts are in this folder.

Python 3.12 (embedded, used by setup)   PSF License         python-LICENSE.txt
numpy, pillow, lz4, texture2ddecoder    see their files     numpy-*, pillow-*, lz4-*, texture2ddecoder-*
gba-audio-tools {GBA_AUDIO[1][:12]}       GPL-3.0-or-later    gba-audio-tools-source/ (full source of the
                                                            library setup runs to record the music)
hactool 1.4.0                           ISC                 hactool-LICENSE.txt

Setup runs these tools only on files the player chooses. No game files are included.
"""
    (lic / 'THIRD-PARTY-NOTICES.txt').write_text(text, encoding='utf-8')


def pack(version):
    (STAGE / 'version.txt').write_text(version + '\n', encoding='ascii')
    payload = CACHE / 'payload.zip'
    with zipfile.ZipFile(payload, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for path in sorted(STAGE.rglob('*')):
            if path.is_file():
                z.write(path, path.relative_to(STAGE).as_posix())
    setup = INST / 'target' / 'release' / 'firered-setup.exe'
    if not setup.exists():
        raise SystemExit(f'{setup} is missing: run cargo build --release in installer/ first')
    DIST.mkdir(exist_ok=True)
    out = DIST / 'FireRed-Reforged-3D-Setup.exe'
    data = payload.read_bytes()
    with open(out, 'wb') as f:
        f.write(setup.read_bytes())
        f.write(data)
        f.write(struct.pack('<Q', len(data)))
        f.write(MAGIC)
    log(f'{out.name}: {out.stat().st_size / (1 << 20):.1f} MB, sha256 {sha256(out)}')
    return out


def main():
    version = (ROOT / 'VERSION').read_text(encoding='ascii').strip()
    if '--version' in sys.argv:
        version = sys.argv[sys.argv.index('--version') + 1].lstrip('v')
    if STAGE.exists():
        shutil.rmtree(STAGE)
    STAGE.mkdir(parents=True)
    stage_game(version)
    stage_python()
    stage_import_tools()
    write_notices()
    pack(version)


if __name__ == '__main__':
    main()
