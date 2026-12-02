"""The importer as released (tools/letsgo_released) still makes Pallet Town's and Route 1's files byte for byte as the
release has them. Needs your own Let's Go files (FIRERED_LETSGO_ROMFS) and FireRed's world.json; skipped without them.
Compares sha256 of the files it writes with the release's."""
import hashlib
import os
import subprocess
import sys
import tempfile

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
RELEASED = {
    'pallet_0.glb': 'a72e59efc138ad1cd59e024b917c40e9e750943b3d2a6fec00a677d72b94eb36',
    'pallet_1.glb': '3f75bfa5e727b91553ec3308ba3277ee7da8631cd402e40b90b3cf5a423ca625',
    'pallet_height.json': 'cb371bb7b623dfa356abfb90c788156e5c6355a594c150e5a66bc7eea9c82839',
    'route1_0.glb': 'b9c549c0197132bf5a09679930798bbf8e0d85d2cd6a19c4732681855de43a1b',
    'route1_height.json': '5b0d894d9699b6506bf85b1d8eb62c654e2150693f955bc6ba6f259142dc348b',
    'scenery.json': '8ea3ff199b3cc468e17ddd998b0bcad0b08e239fb0aee379f7652e36f45e4c22',
}


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_pallet_town_and_route_1_are_byte_for_byte_the_release():
    out = tempfile.mkdtemp()
    script = os.path.join(HERE, '..', 'letsgo_released', 'import_letsgo_field.py')
    subprocess.run([sys.executable, '-I', script, ROMFS, out], check=True, capture_output=True)
    got = {n: hashlib.sha256(open(os.path.join(out, n), 'rb').read()).hexdigest() for n in RELEASED}
    assert got == RELEASED
