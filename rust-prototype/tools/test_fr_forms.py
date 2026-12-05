"""src/fr_forms.rs against the pinned FireRed source: the Unown chamber letter table, the personality formula and the CASTFORM /
FORECAST numbers. The source is read from reference/pokefirered when it is there; CI without it checks the file's own shape only."""
import re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RS = (ROOT / 'src' / 'fr_forms.rs').read_text(encoding='utf-8')
REF = Path(__import__('os').environ.get('FIRERED_REF') or ROOT / 'reference' / 'pokefirered')

def rust_slots():
    body = RS.split('LETTER_SLOTS: [[u8; 12]; 7] = [', 1)[1].split('];', 1)[0]
    return [[int(n) for n in row.split(',') if n.strip()] for row in re.findall(r'\[([^\[\]]+)\]', body)]

def main():
    slots = rust_slots()
    assert len(slots) == 7 and all(len(r) == 12 for r in slots), 'seven chambers of twelve slots'
    chambers = re.findall(r'"(seven_island_tanoby_ruins_\w+_chamber)"', RS)
    assert chambers[:7] == ['seven_island_tanoby_ruins_' + n + '_chamber' for n in
                            ('monean', 'liptoo', 'weepth', 'dilford', 'scufib', 'rixy', 'viapois')], chambers
    assert 'FORMS: u8 = 28' in RS or 'FORMS: usize = 28' in RS
    assert '0x0300_0000) >> 18' in RS
    if not (REF / 'src' / 'wild_encounter.c').exists():
        print('reference/pokefirered absent: shape checks only')
        return 0
    wild = (REF / 'src' / 'wild_encounter.c').read_text(encoding='utf-8')
    block = wild.split('sUnownLetterSlots[][LAND_WILD_COUNT] = {', 1)[1].split('};', 1)[0]
    block = re.sub(r'//[^\n]*', '', block)
    ref = [[int(n) for n in row.split(',') if n.strip()] for row in re.findall(r'\{([^{}]+)\}', block)]
    assert ref == slots, 'LETTER_SLOTS differs from sUnownLetterSlots'
    hdr = (REF / 'include' / 'pokemon.h').read_text(encoding='utf-8')
    assert '0x03000000) >> 18' in hdr and '0x00030000) >> 12' in hdr and '0x00000300) >> 6' in hdr
    assert 'NUM_UNOWN_FORMS 28' in hdr
    assert 'Random() << 16) | Random()' in wild
    ab = (REF / 'include' / 'constants' / 'abilities.h').read_text(encoding='utf-8')
    for name, n in (('FORECAST', 59), ('CLOUD_NINE', 13), ('AIR_LOCK', 77)):
        assert re.search(r'#define ABILITY_%s\s+%d\b' % (name, n), ab), name
    print('fr_forms matches the pinned source')
    return 0

if __name__ == '__main__':
    sys.exit(main())
