"""Which songs the scripts of the decompilation ask for (playbgm, savebgm, fadenewbgm), on ANY map, and which of them Setup's music
group renders (import_music.py).  The list comes from the scripts and the song table, never typed:

    python tools/script_songs.py          prints every asked song, who asks, and whether it is rendered

reference/pokefirered is the decompilation (the pinned commit); import_music.py is read as text (it needs a ROM to run).
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference' / 'pokefirered'
ASKS = re.compile(r'^\s*(playbgm|savebgm|fadenewbgm)\s+(MUS_[A-Z0-9_]+)', re.M)


def song_numbers():
    """MUS_* name -> number (include/constants/songs.h)."""
    out = {}
    for m in re.finditer(r'^#define\s+(MUS_[A-Z0-9_]+)\s+(\d+)', (REF / 'include/constants/songs.h').read_text(encoding='utf-8'), re.M):
        out[m.group(1)] = int(m.group(2))
    return out


def asked():
    """song number -> {'name': MUS_x, 'asks': sorted places (map folder, or the shared scripts file)}."""
    numbers = song_numbers()
    found = {}
    files = [(d.name, d / 'scripts.inc') for d in sorted((REF / 'data/maps').iterdir()) if d.is_dir()]
    files += [(f.name, f) for f in sorted((REF / 'data/scripts').glob('*.inc'))]
    for place, path in files:
        if not path.exists():
            continue
        for m in ASKS.finditer(path.read_text(encoding='utf-8', errors='replace')):
            name = m.group(2)
            if name == 'MUS_DUMMY':
                continue
            n = numbers[name]
            found.setdefault(n, {'name': name, 'asks': set()})['asks'].add(place)
    return {n: {'name': v['name'], 'asks': sorted(v['asks'])} for n, v in sorted(found.items())}


def rendered():
    """The song numbers import_music.py renders: its SONGS rows and every MAP_SONGS list (read as text)."""
    text = (ROOT / 'tools/import_music.py').read_text(encoding='utf-8')
    numbers = {int(n) for n in re.findall(r"^\s*\(?\(?(\d+),'[a-z_0-9-]+'", text, re.M)}
    numbers |= {int(n) for n in re.findall(r"\((\d+),'[a-z_0-9-]+',", text)}
    for m in re.finditer(r'^MAP_SONGS\s*\+?=\s*\[([0-9,\s]*)\]', text, re.M):
        numbers |= {int(n) for n in m.group(1).replace('\n', ' ').split(',') if n.strip()}
    return numbers


def report():
    got = rendered()
    rows = []
    for n, v in asked().items():
        rows.append((n, v['name'], n in got, v['asks']))
    return rows


if __name__ == '__main__':
    for n, name, ok, asks in report():
        print(f"{n:4d} {name:34s} {'rendered' if ok else 'NOT RENDERED'}  {', '.join(asks)}")
    sys.exit(0)
