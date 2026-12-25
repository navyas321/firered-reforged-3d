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
open(log, "a").write(" ".join(a) + "\n")
assert open(".switch/title.keys").read().count("=") == (2 if "--basenca=game.nca" in a else 1)
assert os.path.exists(".switch/prod.keys") and os.path.exists("game.nca")
os.makedirs("romfs/Data/StreamingAssets", exist_ok=True)
'''


def nsp_bytes(tik, files=None):
    """A real PFS0 container: the ticket, a big and a small program NCA and a .cnmt.nca (what a game file holds)."""
    files = files or [('x.tik', tik), ('big.nca', b'b' * 100), ('small.nca', b's' * 10), ('meta.cnmt.nca', b'm' * 500)]
    names = b''.join(n.encode() + b'\0' for n, _ in files)
    table, off, noff = b'', 0, 0
    for n, data in files:
        table += off.to_bytes(8, 'little') + len(data).to_bytes(8, 'little') + noff.to_bytes(4, 'little') + b'\0' * 4
        off += len(data)
        noff += len(n.encode()) + 1
    return b'PFS0' + len(files).to_bytes(4, 'little') + len(names).to_bytes(4, 'little') + b'\0' * 4 + table + names + b''.join(d for _, d in files)


def setup(tmp_path, update=False, game_tik=None, update_tik=None):
    (tmp_path / 'g.nsp').write_bytes(nsp_bytes(game_tik or ticket()))
    (tmp_path / 'u.nsp').write_bytes(nsp_bytes(update_tik or ticket(rights=(rf.BRILLIANT_DIAMOND | 0x800).to_bytes(8, 'big') + b'\x00' * 8)))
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
    assert len(calls) == 1, 'hactool is run once, for the NCAs: it is never asked to open an NSP'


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


def _rights(title):
    return title.to_bytes(8, 'big') + b'\x00' * 8


@pytest.mark.parametrize('game', [rf.BRILLIANT_DIAMOND, rf.SHINING_PEARL])
def test_either_of_the_two_games_opens_with_its_own_update(tmp_path, game):
    tool = setup(tmp_path, game_tik=ticket(rights=_rights(game)), update_tik=ticket(rights=_rights(game | 0x800)))
    out = tmp_path / 'out'
    out.mkdir()
    dest = rf.unpack(str(tmp_path / 'g.nsp'), str(tmp_path / 'prod.keys'), str(out), str(tmp_path / 'u.nsp'), tool)
    assert os.path.isdir(os.path.join(dest, 'Data', 'StreamingAssets'))


def test_the_other_game_s_update_is_refused(tmp_path):
    tool = setup(tmp_path, game_tik=ticket(rights=_rights(rf.SHINING_PEARL)), update_tik=ticket(rights=_rights(rf.BRILLIANT_DIAMOND | 0x800)))
    out = tmp_path / 'out'
    out.mkdir()
    with pytest.raises(rf.RomfsError, match='its update'):
        rf.unpack(str(tmp_path / 'g.nsp'), str(tmp_path / 'prod.keys'), str(out), str(tmp_path / 'u.nsp'), tool)
    assert not (out / 'work').exists()


def test_a_failing_tool_says_so_without_passing_its_output_on(tmp_path):
    (tmp_path / 'g.nsp').write_bytes(nsp_bytes(ticket()))
    (tmp_path / 'prod.keys').write_text('k')
    (tmp_path / 'bad.py').write_text('import sys; print("key secret"); sys.exit(3)')
    out = tmp_path / 'out'
    out.mkdir()
    with pytest.raises(rf.RomfsError) as e:
        rf.unpack(str(tmp_path / 'g.nsp'), str(tmp_path / 'prod.keys'), str(out), None, [sys.executable, str(tmp_path / 'bad.py')])
    assert 'secret' not in str(e.value) and '3' in str(e.value)


def test_a_game_in_a_folder_with_a_space_and_accented_letters_opens_and_hactool_sees_only_short_ascii_relative_names(tmp_path):
    home = tmp_path / ('Jos\u00e9 D\u00edaz \u00e4\u00f6 Games')      # a user folder with a space and letters outside English
    home.mkdir()
    (home / 'g.nsp').write_bytes(nsp_bytes(ticket()))
    (home / 'u.nsp').write_bytes(nsp_bytes(ticket(rights=(rf.BRILLIANT_DIAMOND | 0x800).to_bytes(8, 'big') + b'\x00' * 8)))
    (home / 'prod.keys').write_text('header_key = 00\n')
    (home / 'fake.py').write_text(FAKE)
    out = home / 'out'
    out.mkdir()
    dest = rf.unpack(str(home / 'g.nsp'), str(home / 'prod.keys'), str(out), str(home / 'u.nsp'), [sys.executable, str(home / 'fake.py')])
    assert os.path.isdir(os.path.join(dest, 'Data', 'StreamingAssets'))
    calls = (out / 'calls.txt').read_text(encoding='utf-8').splitlines()
    assert calls == ['-k .switch/prod.keys -t nca --romfsdir=romfs --basenca=game.nca update.nca']
    for c in calls:
        for arg in c.split(' '):
            assert arg.isascii() and not os.path.isabs(arg) and ':' not in arg, 'hactool was given %r' % arg
    assert not (out / 'work').exists()


def test_the_nsp_is_read_by_the_script_the_program_nca_is_the_big_one_and_the_metadata_is_not_copied(tmp_path):
    (tmp_path / 'g.nsp').write_bytes(nsp_bytes(ticket()))
    folder = tmp_path / 'f'
    folder.mkdir()
    rf.extract_pfs0(str(tmp_path / 'g.nsp'), str(folder))
    assert sorted(os.listdir(folder)) == ['big.nca', 'small.nca', 'x.tik']
    assert (folder / 'big.nca').read_bytes() == b'b' * 100 and (folder / 'small.nca').read_bytes() == b's' * 10
    assert (folder / 'x.tik').read_bytes() == ticket()


def test_a_file_that_is_not_an_nsp_a_cut_short_one_and_an_unreadable_one_are_refused_by_name(tmp_path):
    folder = tmp_path / 'f'
    folder.mkdir()
    (tmp_path / 'bad.nsp').write_bytes(b'x' * 64)
    with pytest.raises(rf.RomfsError, match='not a Switch game file'):
        rf.extract_pfs0(str(tmp_path / 'bad.nsp'), str(folder))
    whole = nsp_bytes(ticket())
    (tmp_path / 'cut.nsp').write_bytes(whole[:-560])
    with pytest.raises(rf.RomfsError, match='incomplete'):
        rf.extract_pfs0(str(tmp_path / 'cut.nsp'), str(folder))
    (tmp_path / 'head.nsp').write_bytes(whole[:30])
    with pytest.raises(rf.RomfsError, match='incomplete'):
        rf.extract_pfs0(str(tmp_path / 'head.nsp'), str(folder))
    with pytest.raises(rf.RomfsError, match="can't be read"):
        rf.extract_pfs0(str(tmp_path / 'gone.nsp'), str(folder))


def test_a_file_name_with_a_path_in_it_is_refused(tmp_path):
    (tmp_path / 'p.nsp').write_bytes(nsp_bytes(b'', files=[('..\\evil.nca', b'e'), ('x.tik', b't')]))
    with pytest.raises(rf.RomfsError, match='a name Setup will not open'):
        rf.extract_pfs0(str(tmp_path / 'p.nsp'), str(tmp_path))
    (tmp_path / 'q.nsp').write_bytes(nsp_bytes(b'', files=[('a/b.nca', b'e')]))
    with pytest.raises(rf.RomfsError, match='a name Setup will not open'):
        rf.extract_pfs0(str(tmp_path / 'q.nsp'), str(tmp_path))


def test_a_header_that_says_pfs0_but_is_damaged_is_refused_by_name_not_read_into_memory(tmp_path):
    folder = tmp_path / 'f'
    folder.mkdir()
    (tmp_path / 'huge.nsp').write_bytes(b'PFS0' + (0xFFFFFFFF).to_bytes(4, 'little') + (16).to_bytes(4, 'little') + b'\0' * 4)
    with pytest.raises(rf.RomfsError, match='damaged'):
        rf.extract_pfs0(str(tmp_path / 'huge.nsp'), str(folder))
    (tmp_path / 'none.nsp').write_bytes(b'PFS0' + b'\0' * 12)
    with pytest.raises(rf.RomfsError, match='damaged'):
        rf.extract_pfs0(str(tmp_path / 'none.nsp'), str(folder))


def test_a_file_name_with_a_drive_or_stream_colon_is_refused(tmp_path):
    for name in ('D:x.nca', 'x.nca:s'):
        (tmp_path / 'c.nsp').write_bytes(nsp_bytes(b'', files=[(name, b'e')]))
        with pytest.raises(rf.RomfsError, match='a name Setup will not open'):
            rf.extract_pfs0(str(tmp_path / 'c.nsp'), str(tmp_path))


def test_a_copy_that_cannot_be_written_is_a_named_error_not_a_traceback(tmp_path):
    (tmp_path / 'g.nsp').write_bytes(nsp_bytes(ticket()))
    with pytest.raises(rf.RomfsError, match='could not be copied into the work folder'):
        rf.extract_pfs0(str(tmp_path / 'g.nsp'), str(tmp_path / 'no-such-folder'))
