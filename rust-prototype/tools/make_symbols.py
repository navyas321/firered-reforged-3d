"""The project's own FireRed symbol tables (BL-2990 step 1): name, address and size for every symbol of
pret/pokefirered's public symbol map, for USA rev 0 and rev 1. Setup's importers read these to find data
in the player's own game file; nothing else of the decomp is used.

    python tools/make_symbols.py [master.tsv rev1-master.tsv]

Reads the lossless master lists (addr size region kind mode name) made from pret's .sym files and writes
data/symbols/firered.tsv and firered_rev1.tsv (addr size name), each headed by its source and that
source's SHA-256, so a later run can be checked against the same input.
"""
import hashlib
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OLD = ROOT.parent / 'FireRedLeafGreenRecomp/variants/firered/symbols'
SOURCES = [pathlib.Path(a) for a in sys.argv[1:3]] or [OLD / 'all_symbols.tsv', OLD / 'all_symbols_rev1.tsv']
OUT = ROOT / 'data/symbols'
OUT.mkdir(parents=True, exist_ok=True)
for src, name in zip(SOURCES, ['firered.tsv', 'firered_rev1.tsv']):
    data = src.read_bytes()
    rows = []
    for line in data.decode('utf-8').splitlines():
        f = line.split('\t')
        if line.startswith('#') or len(f) < 6:
            continue
        rows.append(f'{f[0]}\t{f[1]}\t{f[5]}')
    head = [
        f'# FireRed symbols ({"USA rev 1" if "rev1" in name else "USA rev 0"}): addr\tsize\tname, from pret/pokefirered\'s public symbol map.',
        f'# Made by tools/make_symbols.py from {src.name} (sha256 {hashlib.sha256(data).hexdigest()}).',
    ]
    (OUT / name).write_text('\n'.join(head + rows) + '\n', encoding='utf-8', newline='\n')
    print(name, len(rows), 'symbols')
