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
import json
import os
import re
import pathlib
import shutil
import struct
import subprocess
import sys
import urllib.request
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
PROTO = ROOT / 'rust-prototype'
sys.path.insert(0, str(PROTO / 'tools' / 'letsgo'))
sys.path.insert(0, str(PROTO / 'tools'))
import game_data  # noqa: E402
import music_patch  # noqa: E402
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
# The decoder of the games' own move sounds: vgmstream-cli and the DLLs it loads, bundled as released, which Setup's effects step runs
# (install.rs names it to the helpers; moves/wwise.py). Without it a made move keeps our sounds. The zip is pinned by SHA-256 and size.
VGMSTREAM = 'https://raw.githubusercontent.com/vgmstream/vgmstream/r2168/'
DECODER = ('https://github.com/vgmstream/vgmstream/releases/download/r2168/vgmstream-win64.zip',
           '692d45070852a35c1fa42726aa3c9de528e44eec925d37d99b1074256b99a229', 4574355)
# The licence texts the notices name: (address, SHA-256, name in licenses). The zip holds only vgmstream's own.
DECODER_TEXTS = [
    (VGMSTREAM + 'COPYING', 'fcc26d35c4c4365e31f21734f846e4ee362ff0b57ba696085605a7b4768d8763', 'vgmstream-COPYING.txt'),
    (VGMSTREAM + 'ext_libs/licenses/ffmpeg-9.0.2.COPYING.LGPLv2.1',
     '246041b6ecf9bc32d718a62c57877c78b5eb397b6467e74ed7ae2626ab189c30', 'ffmpeg-COPYING.LGPLv2.1.txt'),
    (VGMSTREAM + 'ext_libs/licenses/opus-1.6.1-COPYING',
     '01e1167d54a096d123cf6dfbbeb19587278845c6481d2d66d545669846079551', 'opus-COPYING.txt'),
    (VGMSTREAM + 'ext_libs/licenses/libvorbis-1.3.7.COPYING',
     'ec1815db59fcd302846df949d7424876cb2e2dc5ed1606c5fb0b36787b1cf43a', 'libvorbis-COPYING.txt'),
    (VGMSTREAM + 'ext_libs/licenses/libogg-1.3.5.COPYING',
     'd2ab5758336489da61c12cc5bb757da5339c4ae9001f9bb0562b4370249af814', 'libogg-COPYING.txt'),
    (VGMSTREAM + 'ext_libs/licenses/mpg123-1.33.7-COPYING',
     'c22482728a634a8dfdb4ff72a96d4c1ed64cd8f3e79335c401751ac591609366', 'mpg123-COPYING.txt'),
    (VGMSTREAM + 'ext_libs/licenses/celt-0.6.1.COPYING',
     '6913f9754c576d04e2c7452202aeff5910ba9b8dd29ac6949926a6d12f33c0b2', 'celt-0.6.1-COPYING.txt'),
    (VGMSTREAM + 'ext_libs/licenses/celt-0.11.0.COPYING',
     '6913f9754c576d04e2c7452202aeff5910ba9b8dd29ac6949926a6d12f33c0b2', 'celt-0.11.0-COPYING.txt'),
    (VGMSTREAM + 'ext_libs/licenses/speex-1.2.1.COPYING',
     '2654a4264b2bfe298dedc508748d140111840c315cc8eb646a3a68c13fa75b01', 'speex-COPYING.txt'),
]
DECODER_NOTICE = """\
vgmstream r2168                         ISC                 vgmstream-COPYING.txt
                                                            (vgmstream-cli.exe and its libraries, as
                                                            released; setup runs it to read the sounds)
  FFmpeg n9.0.2 (avcodec, avformat,     LGPL-2.1-or-later   ffmpeg-COPYING.LGPLv2.1.txt
  avutil, swresample)
  libopus 1.6.1 (inside FFmpeg)         BSD-3-Clause        opus-COPYING.txt
  libvorbis 1.3.7, libogg 1.3.5         BSD-3-Clause        libvorbis-COPYING.txt, libogg-COPYING.txt
  mpg123 1.33.7                         LGPL-2.1            mpg123-COPYING.txt
  GNU getopt (inside vgmstream-cli.exe) LGPL-2.1-or-later   ffmpeg-COPYING.LGPLv2.1.txt (the same licence)
  CELT 0.6.1 and 0.11.0                 see their files     celt-0.6.1-COPYING.txt, celt-0.11.0-COPYING.txt
  Speex 1.2.1                           BSD (Xiph)          speex-COPYING.txt
The LGPL libraries are separate DLL files; you may replace them with your own builds. Source code:
  vgmstream and getopt  https://github.com/vgmstream/vgmstream/tree/r2168
  FFmpeg                https://github.com/FFmpeg/FFmpeg/tree/n9.0.2
  mpg123                https://sourceforge.net/projects/mpg123/files/mpg123/1.33.7/
"""
GBA_AUDIO = ('https://github.com/mudassarzahid/gba-audio-tools.git', '45e84ba8a5a47b22e56dac7e4e87b1ac605bcb19')
GCC = pathlib.Path(os.environ.get('MINGW_BIN', r'C:\msys64\mingw64\bin')) / 'gcc.exe'
STRIP = GCC.parent / 'strip.exe'

GAME_EXE = 'FireRed Native 3D Prototype.exe'
INSTALLED_EXE = 'FireRed Reforged 3D.exe'
# Folders that only ever hold files made from the player's own games: never packed.
PRIVATE_ASSETS = {'battle', 'music', 'letsgo', 'letsgo_effects', 'models'}
# The only asset folders a release carries (an allowlist, so nothing else slips in).
SHIPPED_ASSETS = {'shaders', 'textures'}
DEFAULT_CONFIG = ('[Prototype]\nbattle_slice=1\nsource_textures=1\nmusic=0\nfree_movement=1\nthird_person=1\n'
                  'diagonal_movement=1\ncamera_rotation=1\nsmooth_movement=1\n')
MAGIC = b'FR3DPAY1'
TARGET = 'x86_64-pc-windows-gnu'
# MinGW runtime DLLs shipped next to the game, and the MSYS2 packages they come from.
MINGW_RUNTIME = ('mingw-w64-x86_64-libgcc', 'mingw-w64-x86_64-libstdc++', 'mingw-w64-x86_64-libwinpthread')
GBA_AUDIO_SOURCES = ['extractor/extractor.c', 'extractor/extractor_mp2k.c', 'extractor/extractor_webfoot.c',
                     'mp2k/mp2k.c', 'webfoot/webfoot.c']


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


def shrink(exe):
    """Drop the symbol table from a staged program (most of the game exe's size; players never use
    it). Same result as Cargo's strip = "symbols", done here so builds don't recompile everything."""
    before = exe.stat().st_size
    run(STRIP, '--strip-all', exe)
    log(f'{exe.name}: {before / (1 << 20):.1f} MB -> {exe.stat().st_size / (1 << 20):.1f} MB without symbols')


def stage_game(version):
    game = STAGE / 'game'
    exe = OUTPUT / GAME_EXE
    if not exe.exists():
        raise SystemExit(f'{exe} is missing: run rust-prototype/tools/build.ps1 -Release first')
    game.mkdir(parents=True)
    shutil.copy2(exe, game / INSTALLED_EXE)
    shrink(game / INSTALLED_EXE)
    for dll in OUTPUT.glob('*.dll'):
        shutil.copy2(dll, game / dll.name)
    (game / 'data').mkdir()
    for f in (OUTPUT / 'data').glob('*.json'):
        shutil.copy2(f, game / 'data' / f.name)
    # The files the game cannot start without (E-1d, D-370: every battle is the engine's, on battle_all.json;
    # S-3: Oak's welcome, on intro.json; S-6: the shops, on shops.json).
    lost = [n for n in ('world.json', 'battle_all.json', 'intro.json', 'shops.json') if not (game / 'data' / n).is_file()]
    if lost:
        raise SystemExit(f'make_payload: output/data lacks {lost}: the game cannot start without them')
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


def stage_decoder(stage):
    """importer/vgmstream: the program and its DLLs out of the pinned zip. False when none is carried."""
    if DECODER is None:
        return False
    url, digest, size = DECODER
    path = fetch(url, digest)
    if path.stat().st_size != size:
        raise SystemExit(f'make_payload: {url} is {path.stat().st_size} bytes, not {size}')
    with zipfile.ZipFile(path) as z:
        names = [n for n in z.namelist() if '/' not in n and n.lower().endswith(('.exe', '.dll'))]
        if 'vgmstream-cli.exe' not in names:
            raise SystemExit('make_payload: the decoder zip holds no vgmstream-cli.exe')
        out = stage / 'importer' / 'vgmstream'
        out.mkdir(parents=True)
        for name in names:
            (out / name).write_bytes(z.read(name))
    return True


def decoder_notice(lic):
    """The decoder's rows of THIRD-PARTY-NOTICES with its licence texts put beside them; nothing when none is carried."""
    if DECODER is None:
        return ''
    for url, digest, name in DECODER_TEXTS:
        shutil.copy2(fetch(url, digest), lic / name)
    return DECODER_NOTICE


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


def letsgo_files():
    """Every file of the Let's Go import that travels in Setup: the repository's own files in tools/letsgo (git's list,
    so a data file a script reads from beside itself, such as the fine-tune table model_tuning.json, cannot be left
    out by a name or a pattern), but not the Blender preview scripts (render_*), which are not part of the import.
    0.7.6 copied only *.py and Setup's import ran without the table (BL-3135)."""
    out = subprocess.run(['git', '-C', str(PROTO), 'ls-files', '--', 'tools/letsgo'], capture_output=True, text=True, check=True).stdout
    # ... and the move modules, which keep their folder (moves/).
    # ... and the world stage's two folders (world/, layers/ with its rows), but not their tests or the made-up example world.
    def travels(path):
        if '/' not in path or path.startswith('moves/'):
            return True
        parts = path.split('/')
        return parts[0] in ('world', 'layers') and 'example' not in parts and not parts[-1].startswith(('test_', 'conftest'))

    files = [PROTO / line for line in out.splitlines() if line and travels(line[len('tools/letsgo/'):])]
    files = [f for f in files if not f.name.startswith('render_')]
    if not any(f.name == 'import_all.py' for f in files):
        raise SystemExit('make_payload: git lists no tools/letsgo/import_all.py: run from the repository')
    return sorted(files)


def staged_name(f):
    """Where one of letsgo_files() stands under the staged tools/letsgo: its own name, or its folder's and its name."""
    return f.relative_to(PROTO / 'tools' / 'letsgo').as_posix()


def firered_stages():
    """The FireRed import's scripts, read from Setup's own list (installer/src/install.rs FIRERED_STAGES), so a script Setup runs is
    always packed. 0.19.2 packed a hand-kept list of three and Setup failed on import_item_icons.py for every player."""
    text = (ROOT / 'installer' / 'src' / 'install.rs').read_text(encoding='utf-8')
    m = re.search(r'FIRERED_STAGES: \[&str; \d+\] = \[([^\]]*)\]', text)
    names = re.findall(r'"([^"]+\.py)"', m.group(1)) if m else []
    if not names:
        raise SystemExit('make_payload: no FIRERED_STAGES in installer/src/install.rs')
    return tuple(names)


# The importers that sit beside tools/letsgo, and music_patch.py, which the two music importers import.
TOP_IMPORTERS = [*firered_stages(), 'music_patch.py']


# The room importer's tables, which lie in rust-prototype itself. room-plans-released.json (the released rooms as they
# shipped, RC-24) was missing from 0.10.5's package: its import of the Let's Go models failed for every player.
# tile-colours.json: FireRed's colour of each metatile, for the made pieces (tools/make_tile_colours.py; the player's PC has no decomp to read them from).
ROOM_DATA = ('rooms.json', 'room-kinds.json', 'room-plans.json', 'room-plans-released.json', 'tile-colours.json')
# Every table Setup stages from rust-prototype itself (tools/test_payload_importers.py holds the importers to it).
# The Master Trainers' table (0.25.0): our own, checked in and compiled into the game (kind, class, level, moves, place, cell: numbers and
# constants, no Let's Go text); the masters importer reads it to keep the cells already placed.
# own-scenes.json: the game's own people and things, which the layers stand on their zones (layers/own_people.py).
PROTO_DATA = ('people-models.json', 'master-trainers.json', 'own-scenes.json') + ROOM_DATA
# The game's made data the importers read from beside them (rust-prototype/data in the staged folder).
IMPORTER_DATA = ('world.json', 'core.json', 'field.json')


def letsgo_released_files():
    """The importer as released (tools/letsgo_released), which tools/letsgo/import_letsgo_field.py runs for the maps
    already released: git's list of its files. Without it Setup's scenery import fails on every player's PC."""
    out = subprocess.run(['git', '-C', str(PROTO), 'ls-files', '--', 'tools/letsgo_released'], capture_output=True, text=True, check=True).stdout
    files = [PROTO / line for line in out.splitlines() if line]
    if not any(f.name == 'import_letsgo_field.py' for f in files):
        raise SystemExit('make_payload: git lists no tools/letsgo_released/import_letsgo_field.py: run from the repository')
    return sorted(files)


def stage_import_tools():
    repo = STAGE / 'importer' / 'repo'
    tools = repo / 'rust-prototype' / 'tools'
    (tools / 'letsgo').mkdir(parents=True)
    for name in TOP_IMPORTERS:
        shutil.copy2(PROTO / 'tools' / name, tools / name)
    wanted = letsgo_files()
    for f in wanted:
        (tools / 'letsgo' / staged_name(f)).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(f, tools / 'letsgo' / staged_name(f))
    (tools / 'letsgo_released').mkdir(parents=True)
    for f in letsgo_released_files():
        shutil.copy2(f, tools / 'letsgo_released' / f.name)
    # The staged folder holds every one of them (BL-3135): a Setup whose import lacks a file it reads is not made.
    staged = {f.relative_to(tools / 'letsgo').as_posix() for f in (tools / 'letsgo').rglob('*') if f.is_file()}
    lost = sorted(staged_name(f) for f in wanted if staged_name(f) not in staged)
    if lost:
        raise SystemExit(f'make_payload: the import tools lack {lost}')
    log(f'import tools: {len(wanted)} files of tools/letsgo, the data files among them: '
        + ', '.join(f.name for f in wanted if f.suffix != '.py'))
    # The people importer takes who is drawn by which Let's Go pack from the people table (BL-3109, PM-2).
    shutil.copy2(PROTO / 'people-models.json', repo / 'rust-prototype' / 'people-models.json')
    shutil.copy2(PROTO / 'master-trainers.json', repo / 'rust-prototype' / 'master-trainers.json')
    shutil.copy2(PROTO / 'own-scenes.json', repo / 'rust-prototype' / 'own-scenes.json')
    # The room importer reads the rooms built and the kind table (design 0.9.0 C-1, FA-5).
    for name in ROOM_DATA:
        shutil.copy2(PROTO / name, repo / 'rust-prototype' / name)
    data = repo / 'rust-prototype' / 'data'
    data.mkdir(parents=True)
    # The world stage lays FireRed's maps and field events on Let's Go's zones; the Pokemon importer takes its kinds from core.json.
    for name in IMPORTER_DATA:
        shutil.copy2(game_data.data_file(name, PROTO), data / name)
    # The project's own symbol tables (BL-2990), made from pret's public symbol map by tools/make_symbols.py.
    symbols = data / 'symbols'
    symbols.mkdir(parents=True)
    for name in ('firered.tsv', 'firered_rev1.tsv'):
        shutil.copy2(PROTO / 'data' / 'symbols' / name, symbols / name)

    ref = gba_audio_checkout()
    audio = repo / 'rust-prototype' / 'reference' / 'gba-audio-tools'
    shutil.copytree(ref / 'src' / 'gba_audio', audio / 'src' / 'gba_audio',
                    ignore=shutil.ignore_patterns('_native*', '__pycache__'))
    # music-as-the-gba: the pinned renderer with FireRed's own mixing stage. The patched copy is what is built, and what travels with the binary
    # (GPL-3.0-or-later, as the file it came from), with the patch itself beside it.
    music_patch.patch_core(ref / 'core', audio / 'core')
    shutil.copy2(PROTO / 'tools' / 'music_patch.py', audio / 'music_patch.py')
    shutil.copy2(ref / 'LICENSE', audio / 'LICENSE')
    (audio / 'REVISION').write_text(GBA_AUDIO[1] + '\n', encoding='ascii')
    core = audio / 'core'
    sources = GBA_AUDIO_SOURCES
    env = dict(os.environ, PATH=str(GCC.parent) + os.pathsep + os.environ.get('PATH', ''))
    run(GCC, '-shared', '-O2', '-static-libgcc', '-DGBA_AUDIO_BUILD_SHARED', '-I' + str(core),
        *[core / s for s in sources], '-o', audio / 'src' / 'gba_audio' / '_native-local.pyd', env=env)
    (audio / 'src' / 'gba_audio' / '_native-local.pyd.patch').write_text(music_patch.patch_id(), encoding='ascii')

    hac = STAGE / 'importer' / 'hactool'
    hac.mkdir(parents=True)
    with zipfile.ZipFile(fetch(*HACTOOL)) as z:
        (hac / 'hactool.exe').write_bytes(z.read('hactool.exe'))
    shutil.copy2(fetch(*HACTOOL_LICENSE), hac / 'LICENSE')
    stage_decoder(STAGE)
    log('import tools staged')


def toolchain_root(proto_tools, root, shared=None):
    """The folder holding `cargo` (with `bin`) and `rustup`: the checkout's own tools when it has the toolchain, else FR3D_TOOLS, else the
    shared checkout beside a worktree (<root's parent>/src/rust-prototype/tools), else None (cargo from the PATH, its own home). A fresh
    worktree has empty cargo and rustup folders, which found no crates and failed the payload (2026-12-07)."""
    def has(t):
        return (pathlib.Path(t) / 'cargo' / 'bin').is_dir() and (pathlib.Path(t) / 'rustup').is_dir()
    for t in (proto_tools, shared if shared is not None else os.environ.get('FR3D_TOOLS'), pathlib.Path(root).parent / 'src' / 'rust-prototype' / 'tools'):
        if t and has(t):
            return pathlib.Path(t)
    return None


def cargo_env():
    tools = toolchain_root(PROTO / 'tools', ROOT)
    env = dict(os.environ)
    if tools is None:
        env['PATH'] = os.pathsep.join([str(GCC.parent), env.get('PATH', '')])
        return env
    env.update(RUSTUP_HOME=str(tools / 'rustup'), CARGO_HOME=str(tools / 'cargo'))
    env['PATH'] = os.pathsep.join([str(tools / 'cargo' / 'bin'), str(GCC.parent), env.get('PATH', '')])
    return env


def cargo_out(workspace, *args):
    return subprocess.run(['cargo', *args], cwd=workspace, env=cargo_env(), check=True,
                          capture_output=True, text=True, encoding='utf-8').stdout


def shipped_crates(workspace, package):
    """(name, version) of every crate linked into `package`: normal dependencies for Windows only
    (no build scripts' or tests' dependencies), from the locked dependency graph."""
    tree = cargo_out(workspace, 'tree', '--frozen', '-p', package, '-e', 'normal', '--target', TARGET,
                     '--prefix', 'none', '--format', '{p}')
    found = set()
    for line in tree.splitlines():
        m = re.match(r'(\S+) v(\S+)', line.strip())
        if m:
            found.add((m.group(1), m.group(2)))
    return found


LICENCE_NAME = re.compile(r'(?i)^(licen[cs]e|copying|notice|copyright|ofl|unlicense|authors)([-_.][\w.-]*)?$')


def licence_files(pkg_dir):
    """Licence-like files in a crate (up to three folders deep: bundled fonts carry their own)."""
    out = []
    for root, dirs, files in os.walk(pkg_dir):
        depth = pathlib.Path(root).relative_to(pkg_dir).parts
        dirs[:] = [d for d in dirs if d not in ('target', '.git', 'tests', 'benches', 'examples')] if len(depth) < 3 else []
        in_licences_dir = any(re.match(r'(?i)^licen[cs]es?$', part) for part in depth)
        for f in sorted(files):
            if pathlib.Path(f).suffix.lower() in ('.rs', '.toml', '.json', '.yml', '.yaml', '.sh', '.py'):
                continue
            if LICENCE_NAME.match(f) or in_licences_dir:
                out.append(pathlib.Path(root) / f)
    return out


def rust_notices(lic):
    """One file naming every Rust crate in the game and in setup, with each distinct licence text
    once and the crates it covers."""
    programs = {'game': shipped_crates(PROTO, 'firered-native-prototype'), 'setup': shipped_crates(INST, 'firered-setup')}
    meta = {}
    for ws in (PROTO, INST):
        data = json.loads(cargo_out(ws, 'metadata', '--frozen', '--format-version', '1', '--filter-platform', TARGET))
        for pkg in data['packages']:
            meta[(pkg['name'], pkg['version'])] = pkg
    rows, texts, missing = [], {}, []
    crates = sorted(set().union(*programs.values()))
    for key in crates:
        pkg = meta.get(key)
        if pkg is None or pkg.get('source') is None:
            continue  # this project's own crates
        used_in = ', '.join(p for p, c in programs.items() if key in c)
        rows.append(f"{key[0]} {key[1]}  |  {pkg.get('license') or 'see licence file'}  |  {used_in}  |  {pkg.get('repository') or ''}")
        files = licence_files(pathlib.Path(pkg['manifest_path']).parent)
        if not files:
            missing.append(f"{key[0]} {key[1]} ({pkg.get('license') or 'no licence stated'}; authors: {', '.join(pkg.get('authors') or []) or 'not stated'})")
        for f in files:
            text = f.read_text(encoding='utf-8', errors='replace').strip()
            digest = hashlib.sha1(' '.join(text.split()).encode('utf-8')).hexdigest()
            texts.setdefault(digest, (text, []))[1].append(f"{key[0]} {key[1]} ({f.name})")
    apache = next((t for t, _ in texts.values() if 'Apache License' in t and 'Version 2.0' in t and len(t) > 9000), '')
    out = ['FireRed Reforged 3D - Rust components', '',
           'The game (FireRed Reforged 3D.exe) and setup (Setup.exe) are built from these Rust crates.',
           'Each line: crate and version | licence | program | source. The licence texts follow, each',
           'printed once with the crates it belongs to.', '']
    out += rows
    if missing:
        out += ['', 'These crates publish no licence file; their stated licence applies with the standard text',
                'below (the MIT text with the authors named here as the copyright holders):', ''] + missing
        out += ['', '==== Standard MIT licence text ====', MIT_TEXT]
        if apache:
            out += ['', '==== Standard Apache-2.0 licence text ====', apache]
    for i, (text, users) in enumerate(texts.values(), 1):
        out += ['', f'==== Licence text {i}, used by: {"; ".join(users)} ====', text]
    (lic / 'rust-crates.txt').write_text('\n'.join(out) + '\n', encoding='utf-8')
    log(f'licence notices: {len(rows)} crates, {len(texts)} distinct licence texts, {len(missing)} without a file')
    return len(rows)


def mingw_notices(lic):
    """Licence texts and exact package versions of the MinGW runtime DLLs that ship with the game."""
    root = GCC.parent.parent  # .../mingw64
    pacman = root.parent / 'usr' / 'bin' / 'pacman.exe'
    versions = subprocess.run([pacman, '-Q', *MINGW_RUNTIME], check=True, capture_output=True, text=True).stdout
    dest = lic / 'mingw-runtime'
    for pkg in MINGW_RUNTIME:
        short = pkg.removeprefix('mingw-w64-x86_64-')
        shutil.copytree(root / 'share' / 'licenses' / short, dest / short)
    (dest / 'README.txt').write_text(
        'libgcc_s_seh-1.dll, libstdc++-6.dll and libwinpthread-1.dll ship next to the game. They come from\n'
        'these MSYS2 MinGW-w64 packages, unmodified:\n\n' + versions +
        '\nlibgcc and libstdc++ are GPL-3.0 with the GCC Runtime Library Exception (COPYING3 and\n'
        'COPYING.RUNTIME in their folders); libwinpthread is under the licence in its folder.\n'
        'Sources: https://github.com/msys2/MINGW-packages and https://gcc.gnu.org / https://www.mingw-w64.org\n',
        encoding='utf-8')


MIT_TEXT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the
following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial
portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT
LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO
EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE
USE OR OTHER DEALINGS IN THE SOFTWARE."""


SHOWDOWN = PROTO / 'reference' / 'pokemon-showdown'


def showdown_revision():
    """The pinned Pokemon Showdown commit Modern's tables are made from (tools/fetch-modern.ps1's $revision)."""
    for line in (PROTO / 'tools' / 'fetch-modern.ps1').read_text(encoding='utf-8').splitlines():
        if line.strip().startswith('$revision ='):
            return line.split("'")[1]
    raise SystemExit('make_payload: no $revision in tools/fetch-modern.ps1')


def showdown_notice(lic):
    """Modern's tables (data/modern.json, made at build time from Pokemon Showdown's data, MIT) ship with the game, so
    Showdown's notice travels with them, copied from its LICENSE at the pinned commit (the planning session's ruling
    before 0.8.0's tag). A payload that stages data/modern.json without it is not made. Returns the notices' row."""
    if not (STAGE / 'game' / 'data' / 'modern.json').exists():
        return ''
    src = SHOWDOWN / 'LICENSE'
    if not src.is_file():
        raise SystemExit(f'make_payload: data/modern.json is staged but {src} is missing (tools/fetch-modern.ps1 fetches it)')
    shutil.copy2(src, lic / 'pokemon-showdown-LICENSE.txt')
    return (f"Pokemon Showdown {showdown_revision()[:12]}         MIT                 pokemon-showdown-LICENSE.txt (Modern's\n"
            "                                                            numbers in data/modern.json are made\n"
            "                                                            from its data)\n")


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
    # The menus' font, embedded in the game (BL-2961 U-3): SIL Open Font License 1.1.
    shutil.copy2(ROOT / 'rust-prototype' / 'fonts' / 'OFL.txt', lic / 'Poppins-OFL.txt')
    # The project's own licence and the part-by-part map (BL-2986).
    shutil.copy2(ROOT / 'LICENSE', lic / 'FireRed-Reforged-3D-LICENSE.txt')
    shutil.copy2(ROOT / 'LICENSING.md', lic / 'FireRed-Reforged-3D-LICENSING.md')
    audio = STAGE / 'importer' / 'repo' / 'rust-prototype' / 'reference' / 'gba-audio-tools'
    src = lic / 'gba-audio-tools-source'
    shutil.copytree(audio, src, ignore=shutil.ignore_patterns('_native*', '__pycache__'))
    gcc_version = subprocess.run([GCC, '-dumpfullversion'], check=True, capture_output=True, text=True).stdout.strip()
    (src / 'BUILD.txt').write_text(
        'Setup records the music with a native library built from the "core" folder here, with MinGW-w64\n'
        f'GCC {gcc_version} (MSYS2), from the folder that holds "core":\n\n'
        '  gcc -shared -O2 -static-libgcc -DGBA_AUDIO_BUILD_SHARED -Icore '
        + ' '.join('core/' + s for s in GBA_AUDIO_SOURCES) + ' -o src/gba_audio/_native-local.pyd\n',
        encoding='utf-8')
    crates = rust_notices(lic)
    showdown = showdown_notice(lic)
    mingw_notices(lic)
    decoder = decoder_notice(lic)
    text = f"""FireRed Reforged 3D - third-party components

The game and its setup use these components. Their licence texts are in this folder.

Python 3.12 (embedded, used by setup)   PSF License         python-LICENSE.txt
numpy, pillow, lz4, texture2ddecoder    see their files     numpy-*, pillow-*, lz4-*, texture2ddecoder-*
UnityPy, astc-encoder-py, brotli, attrs MIT                 unitypy-*, astc_encoder_py-*, brotli-*, attrs-*
fsspec                                  BSD-3-Clause        fsspec-*
archspec                                Apache-2.0 or MIT   archspec-*
gba-audio-tools {GBA_AUDIO[1][:12]}       GPL-3.0-or-later    gba-audio-tools-source/ (full source of the
                                                            library setup runs to record the music)
hactool 1.4.0                           ISC                 hactool-LICENSE.txt
{decoder}{showdown}{crates} Rust crates (Bevy, egui, ...)     MIT / Apache-2.0 /  rust-crates.txt (every crate in the game
                                        Zlib / BSD / ...    and in setup, with its licence text)
MinGW-w64 runtime DLLs                  GPL-3.0 + GCC       mingw-runtime/ (versions and texts)
                                        Runtime Exception,
                                        and the winpthreads licence

Setup runs these tools only on files the player chooses. No game files are included.
"""
    (lic / 'THIRD-PARTY-NOTICES.txt').write_text(text, encoding='utf-8')


def made():
    """When the commit being packed was made (unix seconds): `--made N`, else git's own answer. Setup offers
    itself as an update to an install made from an earlier commit, whatever the version numbers say (D-234)."""
    if '--made' in sys.argv:
        return int(sys.argv[sys.argv.index('--made') + 1])
    out = subprocess.run(['git', '-C', str(ROOT), 'log', '-1', '--format=%ct'], capture_output=True, text=True)
    if out.returncode or not out.stdout.strip().isdigit():
        raise SystemExit('git could not say when this commit was made; pass --made <unix seconds>')
    return int(out.stdout.strip())


def pack(version):
    (STAGE / 'version.txt').write_text(version + '\n', encoding='ascii')
    (STAGE / 'made.txt').write_text(f'{made()}\n', encoding='ascii')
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
    program = CACHE / 'firered-setup.exe'
    shutil.copy2(setup, program)
    shrink(program)
    data = payload.read_bytes()
    with open(out, 'wb') as f:
        f.write(program.read_bytes())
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
