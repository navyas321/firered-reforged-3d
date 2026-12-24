"""Setup's payload and the decoder of the games' own move sounds, against a made-up zip: nothing is downloaded here.
Run from rust-prototype: python -m pytest tools/test_payload_decoder.py"""
import pathlib
import sys
import zipfile

import pytest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / 'installer'))
import make_payload  # noqa: E402


def made_zip(tmp_path, names):
    path = tmp_path / 'made-up.zip'
    with zipfile.ZipFile(path, 'w') as z:
        for name in names:
            z.writestr(name, b'made up ' + name.encode())
    return path


def test_with_no_decoder_named_nothing_is_fetched_staged_or_listed(tmp_path, monkeypatch):
    monkeypatch.setattr(make_payload, 'DECODER', None)
    monkeypatch.setattr(make_payload, 'fetch', lambda *a: pytest.fail('fetched'))
    assert make_payload.stage_decoder(tmp_path / 'stage') is False
    assert make_payload.decoder_notice(tmp_path) == ''
    assert list(tmp_path.iterdir()) == []


def test_the_program_and_its_libraries_are_staged_and_nothing_else_of_the_zip(tmp_path, monkeypatch):
    path = made_zip(tmp_path, ['vgmstream-cli.exe', 'one.dll', 'two.dll', 'README.md', 'doc/USAGE.md'])
    monkeypatch.setattr(make_payload, 'DECODER', ('https://example.invalid/made-up.zip', 'x', path.stat().st_size))
    monkeypatch.setattr(make_payload, 'fetch', lambda url, digest: path)
    assert make_payload.stage_decoder(tmp_path / 'stage') is True
    out = tmp_path / 'stage' / 'importer' / 'vgmstream'
    assert sorted(f.name for f in out.iterdir()) == ['one.dll', 'two.dll', 'vgmstream-cli.exe']
    assert (out / 'one.dll').read_bytes() == b'made up one.dll'


def test_a_zip_without_the_program_stops_the_build(tmp_path, monkeypatch):
    path = made_zip(tmp_path, ['one.dll'])
    monkeypatch.setattr(make_payload, 'DECODER', ('https://example.invalid/made-up.zip', 'x', path.stat().st_size))
    monkeypatch.setattr(make_payload, 'fetch', lambda url, digest: path)
    with pytest.raises(SystemExit):
        make_payload.stage_decoder(tmp_path / 'stage')


def test_the_libraries_licence_texts_travel_and_the_notices_name_them(tmp_path, monkeypatch):
    text = tmp_path / 'COPYING'
    text.write_text('made up')
    monkeypatch.setattr(make_payload, 'DECODER', ('https://example.invalid/made-up.zip', 'x', 1))
    monkeypatch.setattr(make_payload, 'DECODER_TEXTS', [('https://example.invalid/COPYING', 'y', 'vgmstream-COPYING.txt')])
    monkeypatch.setattr(make_payload, 'fetch', lambda url, digest: text)
    lic = tmp_path / 'licenses'
    lic.mkdir()
    row = make_payload.decoder_notice(lic)
    assert (lic / 'vgmstream-COPYING.txt').read_text() == 'made up'
    for word in ('vgmstream', 'FFmpeg', 'libopus', 'libvorbis', 'mpg123', 'getopt', 'LGPL'):
        assert word in row


def test_a_zip_of_another_size_is_not_used(tmp_path, monkeypatch):
    path = made_zip(tmp_path, ['vgmstream-cli.exe'])
    monkeypatch.setattr(make_payload, 'DECODER', ('https://example.invalid/made-up.zip', 'x', path.stat().st_size + 1))
    monkeypatch.setattr(make_payload, 'fetch', lambda url, digest: path)
    with pytest.raises(SystemExit):
        make_payload.stage_decoder(tmp_path / 'stage')
    assert not (tmp_path / 'stage').exists()


def test_every_licence_the_notices_name_is_fetched():
    names = [name for _, _, name in make_payload.DECODER_TEXTS]
    assert len(names) == len(set(names))
    named = {word.strip(',') for word in make_payload.DECODER_NOTICE.split() if word.strip(',').endswith('.txt')}
    assert named == set(names)
