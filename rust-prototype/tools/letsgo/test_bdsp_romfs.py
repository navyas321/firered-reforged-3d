"""bdsp_romfs.py on made-up files: a ticket built in the test and a stand-in for hactool (a small script that records what it was
asked and writes what hactool would). The real hactool and the owner's files are the rule-19 step."""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_romfs as rf

RIGHTS = rf.BRILLIANT_DIAMOND.to_bytes(8, 'big') + b'\x00' * 8
KEY = bytes(range(16))


def ticket(rights=RIGHTS, personalised=False, sig_type=0x10004):
    t = bytearray(4 + rf.SIG[sig_type] + 0x180)
    t[0:4] = sig_type.to_bytes(4, 'little')
    d = 4 + rf.SIG[sig_type]
    t[d + 0x40:d + 0x50] = KEY
    t[d + 0x141] = 1 if personalised else 0
    t[d + 0x160:d + 0x170] = rights
    return bytes(t)


FAKE = r'''
import os, sys
a = sys.argv[1:]
log = os.path.join(os.environ["HOME"], "..", "calls.txt")
open(log, "a").write(" ".join(x for x in a if not x.endswith(".nsp")) + "\n")
if "pfs0" in a:
    d = [x for x in a if x.startswith("--pfs0dir=")][0].split("=", 1)[1]
    os.makedirs(d, exist_ok=True)
    nsp = a[-1]
    open(os.path.join(d, "x.tik"), "wb").write(open(nsp + ".tik", "rb").read())
    open(os.path.join(d, "big.nca"), "wb").write(b"b" * 100)
    open(os.path.join(d, "small.nca"), "wb").write(b"s" * 10)
    open(os.path.join(d, "meta.cnmt.nca"), "wb").write(b"m" * 500)
else:
    assert open(".switch/title.keys").read().count("=") == (2 if "--basenca=game.nca" in a else 1)
    assert os.path.exists(".switch/prod.keys") and os.path.exists("game.nca")
    os.makedirs("romfs/Data/StreamingAssets", exist_ok=True)
'''


def setup(tmp_path, update=False, game_tik=None, update_tik=None):
    (tmp_path / 'g.nsp').write_bytes(b'x')
    (tmp_path / 'g.nsp.tik').write_bytes(game_tik or ticket())
    (tmp_path / 'u.nsp').write_bytes(b'x')
    (tmp_path / 'u.nsp.tik').write_bytes(update_tik or ticket(rights=(rf.BRILLIANT_DIAMOND | 0x800).to_bytes(8, 'big') + b'\x00' * 8))
    (tmp_path / 'prod.keys').write_text('header_key = 00\n')
    (tmp_path / 'fake.py').write_text(FAKE)
    return [sys.executable, str(tmp_path / 'fake.py')]


def test_a_ticket_gives_the_rights_id_and_the_title_key_at_their_fixed_places():
    rights, key = rf.ticket_keys(ticket())
    assert rights == RIGHTS.hex() and key == KEY.hex() and rf.title_id(rights) == rf.BRILLIANT_DIAMOND
    assert rf.ticket_keys(ticket(sig_type=0x10001))[1] == KEY.hex()
    with pytest.raises(rf.RomfsError, match='personalized'):
        rf.ticket_keys(ticket(personalised=True))
    with pytest.raises(rf.RomfsError):
        rf.ticket_keys(b'\x01\x02\x03\x04' + b'\x00' * 8)


def test_the_program_is_the_largest_nca_that_is_not_the_metadata(tmp_path):
    for n, size in (('a.nca', 10), ('b.nca', 100), ('c.cnmt.nca', 1000), ('t.tik', 5)):
        (tmp_path / n).write_bytes(b'x' * size)
    tik, program = rf.pick_files(str(tmp_path))
    assert os.path.basename(tik) == 't.tik' and os.path.basename(program) == 'b.nca'


def test_the_game_and_its_update_open_into_a_romfs_and_no_keys_stay_behind(tmp_path):
    tool = setup(tmp_path)
    out = tmp_path / 'out'
    out.mkdir()
    # HOME is the work folder, so the fake's log goes one level up: into out
    dest = rf.unpack(str(tmp_path / 'g.nsp'), str(tmp_path / 'prod.keys'), str(out), str(tmp_path / 'u.nsp'), tool)
    assert os.path.isdir(os.path.join(dest, 'Data', 'StreamingAssets'))
    assert not os.path.exists(out / 'work'), 'the keys copy and the title keys are removed'
    calls = (out / 'calls.txt').read_text().splitlines()
    assert calls[-1] == '-k .switch/prod.keys -t nca --romfsdir=romfs --basenca=game.nca update.nca'
    assert calls[0].startswith('-t pfs0 --pfs0dir=game_nsp')


def test_a_game_alone_opens_without_a_base_nca(tmp_path):
    tool = setup(tmp_path)
    out = tmp_path / 'out'
    out.mkdir()
    rf.unpack(str(tmp_path / 'g.nsp'), str(tmp_path / 'prod.keys'), str(out), None, tool)
    assert (out / 'calls.txt').read_text().splitlines()[-1] == '-k .switch/prod.keys -t nca --romfsdir=romfs game.nca'


def test_another_game_is_refused_by_name_and_leaves_nothing(tmp_path):
    tool = setup(tmp_path, game_tik=ticket(rights=(0x0100000011D92000).to_bytes(8, 'big') + b'\x00' * 8))
    out = tmp_path / 'out'
    out.mkdir()
    with pytest.raises(rf.RomfsError, match='not Pokemon Brilliant Diamond'):
        rf.unpack(str(tmp_path / 'g.nsp'), str(tmp_path / 'prod.keys'), str(out), None, tool)
    assert not (out / 'work').exists() and not (out / 'romfs').exists()


def test_a_failing_tool_says_so_without_passing_its_output_on(tmp_path):
    (tmp_path / 'g.nsp').write_bytes(b'x')
    (tmp_path / 'prod.keys').write_text('k')
    (tmp_path / 'bad.py').write_text('import sys; print("key secret"); sys.exit(3)')
    out = tmp_path / 'out'
    out.mkdir()
    with pytest.raises(rf.RomfsError) as e:
        rf.unpack(str(tmp_path / 'g.nsp'), str(tmp_path / 'prod.keys'), str(out), None, [sys.executable, str(tmp_path / 'bad.py')])
    assert 'secret' not in str(e.value) and '3' in str(e.value)
