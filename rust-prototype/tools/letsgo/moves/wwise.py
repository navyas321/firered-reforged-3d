"""Which waves a move's sound events play, read from the game's own Wwise banks, and the waves made into WAV files by a decoder
program the player's Setup brings. Read: an event, its actions, and what a play action names: a Sound object, or a switch
container, played as with no switch set (its default's sounds). An event that plays anything else is not read and its step stays
without."""
import os
import struct
import subprocess
import tempfile

EVENT, ACTION, SOUND = 4, 3, 2
SWITCH = 6
PLAY = 0x0403


def short_id(name):
    """Wwise's id of a name: 32-bit FNV-1 of it in lower case."""
    h = 2166136261
    for c in name.lower().encode():
        h = ((h * 16777619) & 0xffffffff) ^ c
    return h


def chunks(data):
    i = 0
    while i + 8 <= len(data):
        size = struct.unpack_from('<I', data, i + 4)[0]
        yield data[i:i + 4], data[i + 8:i + 8 + size]
        i += 8 + size


class Banks:
    """The objects and the built-in waves of some banks. `loose(wave id)` gives a wave's own file where the game has one, else
    None; the file is whole where the bank holds only its start."""

    def __init__(self, banks, loose=None):
        self.objects, self.media, self.loose = {}, {}, loose or (lambda wid: None)
        for data in banks:
            found = dict(chunks(data))
            listed = found.get(b'HIRC')
            if listed:
                i = 4
                for _ in range(struct.unpack_from('<I', listed)[0]):
                    kind, size, oid = struct.unpack_from('<BII', listed, i)
                    self.objects[oid] = (kind, listed[i + 9:i + 5 + size])
                    i += 5 + size
            index = found.get(b'DIDX', b'')
            for at in range(0, len(index), 12):
                wid, off, size = struct.unpack_from('<III', index, at)
                self.media[wid] = found[b'DATA'][off:off + size]

    def _of(self, oid, kind):
        found = self.objects.get(oid)
        return found[1] if found and found[0] == kind else None

    def _unset(self, target):
        """The sounds a switch container plays while the game sets no switch: its default's; None when it does not read so."""
        data = self._of(target, SWITCH)
        for at in range(5, len(data or b'') - 8):
            count = struct.unpack_from('<I', data, at)[0]
            if not 1 <= count <= 16 or at + 8 + 4 * count > len(data):
                continue
            children = struct.unpack_from('<%dI' % count, data, at + 4)
            if not all(self._of(k, SOUND) for k in children):
                continue
            default, i = struct.unpack_from('<I', data, at - 5)[0], at + 8 + 4 * count
            for _ in range(struct.unpack_from('<I', data, i - 4)[0]):
                if i + 8 > len(data):
                    break
                value, n = struct.unpack_from('<II', data, i)
                if n > count or i + 8 + 4 * n > len(data):
                    break
                items = struct.unpack_from('<%dI' % n, data, i + 8)
                if value == default and set(items) <= set(children):
                    return [self._of(k, SOUND) for k in items]
                i += 8 + 4 * n
        return None

    def waves(self, event):
        """The waves the event plays at once, or None when it does not read."""
        body = self._of(short_id(event), EVENT)
        if not body:
            return None
        out = []
        for k in range(body[0]):
            action = self._of(struct.unpack_from('<I', body, 1 + 4 * k)[0], ACTION)
            if action is None:
                return None
            kind, target = struct.unpack_from('<HI', action)
            if kind != PLAY:
                continue
            sound = self._of(target, SOUND)
            sounds = [sound] if sound is not None else self._unset(target)
            if not sounds:
                return None
            out += [struct.unpack_from('<I', s, 5)[0] for s in sounds]
        return out or None

    def voice(self, event):
        """The wave a Pokemon's voice event plays: it plays a switch container, and the wave most of its sounds hold is the cry
        itself (a reading: MELTAN's three hold two waves, two of them one). None when the event does not read so."""
        body = self._of(short_id(event), EVENT)
        action = body and self._of(struct.unpack_from('<I', body, 1)[0], ACTION)
        if not action:
            return None
        target = self.objects.get(struct.unpack_from('<HI', action)[1])
        if not target or target[0] != SWITCH:
            return None
        data = target[1]
        for at in range(len(data) - 8):
            count = struct.unpack_from('<I', data, at)[0]
            if not 1 <= count <= 16 or at + 4 + 4 * count > len(data):
                continue
            sounds = [self._of(k, SOUND) for k in struct.unpack_from('<%dI' % count, data, at + 4)]
            if all(sounds):
                held = [struct.unpack_from('<I', s, 5)[0] for s in sounds]
                return max(held, key=held.count)
        return None

    def wave(self, wid):
        return self.loose(wid) or self.media.get(wid)


def decoder(command):
    """The decoder program as `decode(wave bytes, path of the WAV to write)`, run as `<command> -o <wav> <wem>`; False when it
    did not make the file."""
    def decode(data, out):
        with tempfile.TemporaryDirectory() as folder:
            source = os.path.join(folder, 'wave.wem')
            with open(source, 'wb') as f:
                f.write(data)
            done = subprocess.run(list(command) + ['-o', out, source], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                  creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
        if done.returncode == 0 and os.path.isfile(out):
            return True
        if os.path.exists(out):
            os.remove(out)
        return False
    return decode


def give_waves(move, banks, decode, out_dir, game):
    """Gives each sound step of `move` the WAV files of its event ('waves', paths under `out_dir`), writing those not there yet
    as made/sounds/<game>-<wave>.wav. A step whose event does not read, or a wave that does not decode, gets none."""
    os.makedirs(os.path.join(out_dir, 'made', 'sounds'), exist_ok=True)
    for step in move['steps']:
        if step['do'] != 'sound':
            continue
        files = []
        for wid in banks.waves(step['cue']) or ():
            rel = 'made/sounds/%s-%d.wav' % (game, wid)
            path = os.path.join(out_dir, rel)
            data = None if os.path.isfile(path) else banks.wave(wid)
            if not os.path.isfile(path) and (data is None or not decode(data, path)):
                files = []
                break
            files.append(rel)
        if files:
            step['waves'] = files


DECODER = 'FR3D_VGMSTREAM'      # Setup's environment names its decoder program here


def program():
    """The decoder program Setup brought, or None."""
    exe = os.environ.get(DECODER)
    return exe if exe and os.path.isfile(exe) else None


def of_game(folder, whose=None):
    """(Banks, decoder) of a game's sound folder (its banks and its loose <wave id>.wem files, at any depth), or None where Setup
    brought no decoder or the folder holds no bank: the moves then keep our sounds, and with `whose` given that is said."""
    exe = program()
    if not exe:
        if whose:
            print("moves: no decoder for %s sounds: those moves play this game's sounds" % whose)
        return None
    banks, waves = [], {}
    for where, _, names in os.walk(folder):
        for name in sorted(names):
            stem, kind = os.path.splitext(name)
            path = os.path.join(where, name)
            if kind == '.bnk':
                with open(path, 'rb') as f:
                    banks.append(f.read())
            elif kind == '.wem' and stem.isdigit():
                waves[int(stem)] = path

    def loose(wid):
        if wid not in waves:
            return None
        with open(waves[wid], 'rb') as f:
            return f.read()
    if not banks and whose:
        print("moves: no sound bank of %s in these files: those moves play this game's sounds" % whose)
    return (Banks(banks, loose), decoder([exe])) if banks else None
