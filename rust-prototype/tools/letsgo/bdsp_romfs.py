"""Brilliant Diamond: your own .nsp files to an unpacked RomFS, with hactool (BD-14, 0.20.0).

The same way Setup opens Let's Go (installer/src/install.rs): hactool does every container and crypto step; this script only
drives it. Nothing is read by hand but the 16 bytes of the title key and the 16 of the rights id that sit at fixed places in the
NSP's own ticket (what installer/src/files.rs `identify_nsp` reads), because hactool takes title keys only from a title.keys file.

  1. The NSP is a PFS0 container; this script copies its .tik and its .nca files out into <work>/game_nsp (and update_nsp) itself
     (`extract_pfs0`, the same way Setup's Rust copies the Let's Go program NCA, install.rs copy_range). hactool is NEVER given the NSP's
     path: it turns the paths it is given into UTF-16 assuming UTF-8, but Windows hands it the local code page, so a folder with a
     letter outside English (a user name with an accent) made `hactool -t pfs0 <absolute path>` fail (install.rs: "Failed to convert ... to UTF-16").
  2. <work>/.switch/title.keys gets `<rights id> = <title key>` for the game and the update; prod.keys is copied beside it
     (your own keys file; it is copied into a private work folder and removed after, never sent anywhere).
  3. hactool -k .switch/prod.keys -t nca --romfsdir=romfs [--basenca=game.nca update.nca | game.nca]
     run inside the work folder with HOME set to it, so hactool only ever sees short relative paths.
  The program NCA is the largest .nca of the NSP that is not a .cnmt.nca: Setup's own rule for Let's Go (installer/src/files.rs:197-200),
  kept the same so both importers open a game file alike.

usage: python -I tools/letsgo/bdsp_romfs.py <game.nsp> <prod.keys> <out folder> [--update <update.nsp>] [--hactool <path>]
Writes <out folder>/romfs/ (the folder bdsp_import.py takes). Needs the hactool Setup ships (importer/hactool/hactool.exe) or one on PATH.
"""
import os
import shutil
import subprocess
import sys

# the ticket's data block comes after its signature, whose size depends on the signature type (files.rs `ticket_data_offset`)
SIG = {0x10000: 0x200 + 0x3C, 0x10003: 0x200 + 0x3C, 0x10001: 0x100 + 0x3C, 0x10004: 0x100 + 0x3C, 0x10002: 0x3C + 0x40, 0x10005: 0x3C + 0x40}
BRILLIANT_DIAMOND = 0x0100000011D90000     # the games' title ids (installer/src/files.rs); each update is its game's | 0x800
SHINING_PEARL = 0x010018E011D92000
GAMES = (BRILLIANT_DIAMOND, SHINING_PEARL)


class RomfsError(Exception):
    pass


def ticket_keys(tik):
    """(rights id, title key) as 32-digit hex strings from a ticket's bytes; a personalised ticket (tied to one console) is refused."""
    if len(tik) < 8:
        raise RomfsError('the ticket is too short')
    sig = SIG.get(int.from_bytes(tik[0:4], 'little'))
    if sig is None:
        raise RomfsError('an unknown ticket signature type')
    body = tik[4 + sig:4 + sig + 0x180]
    if len(body) < 0x180:
        raise RomfsError('the ticket is too short')
    if body[0x141] != 0:
        raise RomfsError('this game file is tied to one console\'s account (personalized ticket): copy it again with a standard ticket')
    return body[0x160:0x170].hex(), body[0x40:0x50].hex()


def title_id(rights_id_hex):
    return int(rights_id_hex[:16], 16)


def pick_files(folder):
    """(ticket path, program NCA path) of an extracted NSP: its one .tik, and the largest .nca that is not a .cnmt.nca (files.rs:197-200)."""
    names = os.listdir(folder)
    tik = [n for n in names if n.endswith('.tik')]
    ncas = [n for n in names if n.endswith('.nca') and not n.endswith('.cnmt.nca')]
    if len(tik) != 1 or not ncas:
        raise RomfsError('%d tickets and %d content files in this file: not a standard NSP of one title' % (len(tik), len(ncas)))
    biggest = max(ncas, key=lambda n: os.path.getsize(os.path.join(folder, n)))
    return os.path.join(folder, tik[0]), os.path.join(folder, biggest)


def extract_pfs0(nsp, folder):
    """Copies the .tik and the .nca files (not the .cnmt.nca metadata, which nothing here reads) out of an NSP, a PFS0 container, into `folder`.
    Reads the container itself so that hactool never sees the NSP's path. A file that is not a PFS0, is cut short, or names a path is refused by name."""
    try:
        f = open(nsp, 'rb')
    except OSError:
        raise RomfsError('a game file can\'t be read: is it on a drive that\'s still connected?')
    with f:
        head = f.read(16)
        if len(head) < 16 or head[:4] != b'PFS0':
            raise RomfsError('this is not a Switch game file (.nsp)')
        count = int.from_bytes(head[4:8], 'little')
        strsize = int.from_bytes(head[8:12], 'little')
        if count == 0 or count > 4096 or strsize > 1 << 20:      # the limits installer/src/files.rs pfs0_entries holds
            raise RomfsError('this is not a Switch game file (.nsp), or it is damaged')
        table = f.read(24 * count)
        names = f.read(strsize)
        if len(table) < 24 * count or len(names) < strsize:
            raise RomfsError('this game file is incomplete: copy it from your Switch again')
        data = 16 + 24 * count + strsize
        for i in range(count):
            off, size, noff = int.from_bytes(table[24 * i:24 * i + 8], 'little'), int.from_bytes(table[24 * i + 8:24 * i + 16], 'little'), int.from_bytes(table[24 * i + 16:24 * i + 20], 'little')
            end = names.find(b'\0', noff)
            name = names[noff:end if end >= 0 else len(names)].decode('utf-8', 'replace')
            if not name or '/' in name or '\\' in name or ':' in name or name in ('.', '..'):
                raise RomfsError('this game file holds a file with a name Setup will not open')
            if not (name.endswith('.tik') or (name.endswith('.nca') and not name.endswith('.cnmt.nca'))):
                continue
            try:
                f.seek(data + off)
                left = size
                with open(os.path.join(folder, name), 'wb') as out:
                    while left > 0:
                        chunk = f.read(min(left, 4 << 20))
                        if not chunk:
                            raise RomfsError('this game file is incomplete: copy it from your Switch again')
                        out.write(chunk)
                        left -= len(chunk)
            except OSError:
                raise RomfsError('a game file could not be copied into the work folder: is there enough free space, and is the drive still connected?')


def hactool_args(has_update):
    """The arguments of the last step, run inside the work folder (the Let's Go ones, install.rs)."""
    args = ['-k', '.switch/prod.keys', '-t', 'nca', '--romfsdir=romfs']
    return args + (['--basenca=game.nca', 'update.nca'] if has_update else ['game.nca'])


def run(cmd, cwd, env):
    r = subprocess.run(cmd, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors='replace')
    if r.returncode != 0:
        # hactool echoes key lines: nothing of its output is passed on
        raise RomfsError('hactool failed (exit %d)' % r.returncode)


def remove_tree(path):
    """Deletes a folder this script made, if it is there; a folder that cannot be deleted raises (the keys copy must never stay)."""
    if os.path.isdir(path):
        shutil.rmtree(path)


def unpack(game, keys, out, update=None, hactool='hactool', games=GAMES):
    """Opens the game (and its update) into <out>/romfs. Returns that folder. Raises RomfsError with a plain sentence."""
    tool = hactool if isinstance(hactool, list) else [hactool]
    work = os.path.join(out, 'work')
    remove_tree(work)
    os.makedirs(os.path.join(work, '.switch'))
    env = dict(os.environ, HOME=work, USERPROFILE=work)
    ids, opened = [], None
    try:
        for label, nsp in (('game', game), ('update', update)):
            if nsp is None:
                continue
            folder = os.path.join(work, label + '_nsp')
            os.makedirs(folder)
            extract_pfs0(nsp, folder)
            tik, program = pick_files(folder)
            with open(tik, 'rb') as f:
                rights, key = ticket_keys(f.read())
            title = title_id(rights)
            if label == 'game' and title in games:
                opened = title
            elif label == 'game' or title != opened | 0x800:
                raise RomfsError('this is not Pokemon Brilliant Diamond or Shining Pearl%s' % (' (its update)' if label == 'update' else ''))
            ids.append((rights, key))
            shutil.move(program, os.path.join(work, label + '.nca'))
        with open(os.path.join(work, '.switch', 'title.keys'), 'w') as f:
            for rights, key in ids:
                f.write('%s = %s\n' % (rights, key))
        shutil.copyfile(keys, os.path.join(work, '.switch', 'prod.keys'))
        run(tool + hactool_args(update is not None), work, env)
        romfs = os.path.join(work, 'romfs')
        if not os.path.isdir(os.path.join(romfs, 'Data')):
            raise RomfsError('the game opened but holds no Data folder: check that the keys file comes from a Switch at least as new as the game and its update')
        dest = os.path.join(out, 'romfs')
        remove_tree(dest)
        shutil.move(romfs, dest)
        return dest
    finally:
        remove_tree(work)    # the keys copy and the title keys never stay


def main(argv):
    args, hac, upd, i = [], 'hactool', None, 0
    while i < len(argv):
        if argv[i] == '--update':
            upd, i = argv[i + 1], i + 2
        elif argv[i] == '--hactool':
            hac, i = argv[i + 1], i + 2
        else:
            args.append(argv[i])
            i += 1
    if len(args) != 3:
        print(__doc__)
        return 2
    try:
        print('romfs: ' + unpack(args[0], args[1], args[2], upd, hac))
    except RomfsError as e:
        print('bdsp_romfs: ' + str(e))
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
