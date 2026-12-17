"""The importer as released (tools/letsgo_released) still makes Pallet Town's and Route 1's files byte for byte as the
release has them. Needs your own Let's Go files (FIRERED_LETSGO_ROMFS) and FireRed's world.json; skipped without them.
Compares sha256 of the files it writes with the release's.

The pins are the files of the importer as it now stands. #776 changed them on purpose and said the pins were stale: C39 (bde93950ae)
seated Route 1's trees on FireRed's ground (route1_0.glb, route1_height.json, scenery.json), and the tree crowns by trunk (0410925578)
changed pallet_0.glb and pallet_height.json and those three again. pallet_1.glb is the 0.10.x file still. #1046's change to the importer
(4c8a592007) and 9d6ca764c7 change no byte. 12-17 (BUG-ddda6afb): Route 1 is levelled to Pallet by the live seam rule (tools/letsgo/seam_blend.py,
sample by sample): route1_0.glb, route1_height.json and scenery.json change; pallet_0.glb, pallet_1.glb and pallet_height.json keep their pins (Pallet is untouched)."""
import hashlib
import os
import subprocess
import sys
import tempfile

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
RELEASED = {
    'pallet_0.glb': 'd03d11459baeb70b8070702a48490dbd0e8e104b132d0f6ccd16a566fce45215',
    'pallet_1.glb': '3f75bfa5e727b91553ec3308ba3277ee7da8631cd402e40b90b3cf5a423ca625',
    'pallet_height.json': 'd3f0b80597d5bd1e5e492d6472cf6caa76fa86577341994a036a23ebb4cb81f1',
    'route1_0.glb': '1ad9c972382cbbe79d9aa325a0d5a09759bb97a038aaf7e3813abec6ffbe3d8b',
    'route1_height.json': '63fd5c16a5b3a68a09aaa49a0df7fea46bd78f4dbd4911107f1928e7b96c473b',
    'scenery.json': '8f3621d87b765f33cb041a8fc2a4bafe58f6516aa504a10ff7168169bdbe2160',
}


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_pallet_town_and_route_1_are_byte_for_byte_the_release():
    out = tempfile.mkdtemp()
    script = os.path.join(HERE, '..', 'letsgo_released', 'import_letsgo_field.py')
    subprocess.run([sys.executable, '-I', script, ROMFS, out], check=True, capture_output=True)
    got = {n: hashlib.sha256(open(os.path.join(out, n), 'rb').read()).hexdigest() for n in RELEASED}
    assert got == RELEASED
