"""The machine lock for Python tools (LG-19): the same file and format as tools/pc-lock.ps1.

    from pc_lock import pc_lock
    with pc_lock('heavy', 'import_all.py'):
        ...the heavy work...

Two slots: 'heavy' (one at a time: an import, a smoke set, a Setup test) and 'build' (two compiles at a time, or
FR3D_BUILD_SLOTS = 1 to 8, each in its own build folder; it may run beside a heavy job). A job takes its slot and waits while another live process holds the same slot; a holder
whose process has died, or whose process id now belongs to a different process, frees it. The file is
$FR3D_PC_LOCK if set, else pc-heavy.lock in the PARENT folder of the repository root. It is only ever read or
written through an exclusive handle (Windows: share mode none), so two starters cannot both win and nobody sees
half a write. The lock is skipped on CI (env GITHUB_ACTIONS). A job started by a holder (env FR3D_PC_LOCK_HELD
names the holder's process id) shares its slot instead of waiting for it, so a locked PowerShell parent does not
deadlock its Python child. Standard library only.
"""
import contextlib
import json
import os
import re
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SLOTS = ('heavy', 'build')


def slot_count(slot, text=None):
    """How many holders a slot admits: build 2, or FR3D_BUILD_SLOTS (1 to 8); heavy 1, or FR3D_HEAVY_SLOTS (1 or 2)."""
    build = slot == 'build'
    t = (os.environ.get('FR3D_BUILD_SLOTS' if build else 'FR3D_HEAVY_SLOTS') if text is None else text) or ''
    t = t.strip()
    if re.fullmatch('[0-9]{1,3}', t) and 1 <= int(t) <= (8 if build else 2):
        return int(t)
    return 2 if build else 1


def build_folder():
    """The build folder of a job (CARGO_TARGET_DIR, else TGT) as one comparable text; '' when it names none."""
    f = os.environ.get('CARGO_TARGET_DIR') or os.environ.get('TGT') or ''
    return f.replace('\\', '/').rstrip('/').lower()


def lock_path():
    if os.environ.get('FR3D_PC_LOCK'):
        return os.environ['FR3D_PC_LOCK']
    # <clone>/rust-prototype/tools/pc_lock.py: the repository root is two folders up, its parent holds every clone.
    proto = os.path.dirname(HERE)
    if os.path.basename(HERE) == 'tools' and os.path.basename(proto) == 'rust-prototype':
        return os.path.join(os.path.dirname(os.path.dirname(proto)), 'pc-heavy.lock')
    return os.path.join(proto, 'pc-heavy.lock')


def _iso(epoch):
    ms = int(round(epoch * 1000))
    return time.strftime('%Y-%m-%dT%H:%M:%S', time.gmtime(ms // 1000)) + '.%03dZ' % (ms % 1000)


def _parse_iso(text):
    base, _, rest = text.rstrip('Z').partition('.')
    import calendar
    return calendar.timegm(time.strptime(base, '%Y-%m-%dT%H:%M:%S')) + (int(rest[:3].ljust(3, '0')) / 1000.0 if rest else 0.0)


if os.name == 'nt':
    import ctypes
    from ctypes import wintypes
    import msvcrt

    _k32 = ctypes.WinDLL('kernel32', use_last_error=True)
    _k32.CreateFileW.restype = wintypes.HANDLE
    _k32.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, wintypes.LPVOID,
                                 wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE]
    _k32.OpenProcess.restype = wintypes.HANDLE
    _k32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    _k32.GetExitCodeProcess.argtypes = [wintypes.HANDLE, ctypes.POINTER(wintypes.DWORD)]
    _k32.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
    _k32.CloseHandle.argtypes = [wintypes.HANDLE]
    _INVALID = wintypes.HANDLE(-1).value

    def _open_exclusive(path):
        """The file, opened with share mode none: nobody else (this tool or the PowerShell one) has it open."""
        GENERIC_RW = 0xC0000000
        OPEN_ALWAYS = 4
        h = _k32.CreateFileW(path, GENERIC_RW, 0, None, OPEN_ALWAYS, 0x80, None)
        if h is None or h == _INVALID:
            err = ctypes.get_last_error()
            if err in (32, 33, 5):  # sharing violation, lock violation, access denied: someone has it right now
                return None
            raise OSError(err, 'could not open %s' % path)
        return msvcrt.open_osfhandle(h, os.O_RDWR | os.O_BINARY)

    def process_start(pid):
        """The process's start time as text, 'unknown' when it runs but will not say, None when it is not running."""
        h = _k32.OpenProcess(0x1000, False, pid)  # PROCESS_QUERY_LIMITED_INFORMATION
        if not h:
            return 'unknown' if ctypes.get_last_error() == 5 else None
        try:
            code = wintypes.DWORD()
            if _k32.GetExitCodeProcess(h, ctypes.byref(code)) and code.value != 259:  # STILL_ACTIVE
                return None
            c, e, k, u = (wintypes.FILETIME() for _ in range(4))
            if not _k32.GetProcessTimes(h, ctypes.byref(c), ctypes.byref(e), ctypes.byref(k), ctypes.byref(u)):
                return 'unknown'
            ticks = (c.dwHighDateTime << 32) | c.dwLowDateTime
            return _iso(ticks / 1e7 - 11644473600)
        finally:
            _k32.CloseHandle(h)
else:
    import fcntl

    def _open_exclusive(path):
        fd = os.open(path, os.O_RDWR | os.O_CREAT, 0o666)
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError:
            os.close(fd)
            return None
        return fd

    def process_start(pid):
        try:
            os.kill(pid, 0)
        except ProcessLookupError:
            return None
        except PermissionError:
            return 'unknown'
        try:
            with open('/proc/%d/stat' % pid) as f:
                ticks = int(f.read().rsplit(')', 1)[1].split()[19])
            with open('/proc/uptime') as f:
                up = float(f.read().split()[0])
            return _iso(time.time() - up + ticks / os.sysconf('SC_CLK_TCK'))
        except (OSError, ValueError, IndexError):
            return 'unknown'


def _open_file(path):
    folder = os.path.dirname(os.path.abspath(path))
    os.makedirs(folder, exist_ok=True)
    end = time.time() + 30
    while True:
        fd = _open_exclusive(path)
        if fd is not None:
            return fd
        if time.time() > end:
            raise TimeoutError('pc_lock: could not open %s for 30 s' % path)
        time.sleep(0.015 + (os.getpid() % 7) * 0.008)


def _read(fd):
    os.lseek(fd, 0, 0)
    chunks = []
    while True:
        b = os.read(fd, 65536)
        if not b:
            break
        chunks.append(b)
    text = b''.join(chunks).decode('utf-8', 'replace').lstrip('﻿')
    try:
        doc, _ = json.JSONDecoder().raw_decode(text)
    except ValueError:
        return []
    entries = doc.get('entries') if isinstance(doc, dict) else None
    return [e for e in (entries or []) if isinstance(e, dict) and e.get('slot') and e.get('pid') is not None]


def _write(fd, entries):
    data = json.dumps({'entries': entries}, indent=2).encode('utf-8')
    os.lseek(fd, 0, 0)
    os.write(fd, data)
    os.ftruncate(fd, len(data))
    os.fsync(fd)


def alive(entry):
    """Is the entry's holder still the process that took the slot?"""
    now = process_start(int(entry['pid']))
    if now is None:
        return False
    started = str(entry.get('started') or '')
    if now == 'unknown' or not started or started == 'unknown':
        return True
    try:
        return abs(_parse_iso(now) - _parse_iso(started)) <= 2
    except ValueError:
        return True


class Handle:
    def __init__(self, slot, owned, path, prev_held=None):
        self.slot, self.owned, self.path, self.prev_held = slot, owned, path, prev_held


def enter(slot='heavy', job=None, timeout_minutes=180.0, poll=1.5, report_seconds=60, out=None):
    """Takes the slot, waiting while a live process holds it. Returns a Handle for exit_lock()."""
    if slot not in SLOTS:
        raise ValueError('slot must be one of %s' % (SLOTS,))
    prev = os.environ.get('FR3D_PC_LOCK_HELD')
    if os.environ.get('GITHUB_ACTIONS'):
        return Handle(slot, False, None, prev)
    out = out or sys.stderr
    path = lock_path()
    me = os.getpid()
    owners = {me}
    if prev and prev.isdigit():
        owners.add(int(prev))
    job = job or 'pid %d' % me
    folder = build_folder() if slot == 'build' else ''
    began = time.time()
    next_say = began
    while True:
        holder = None
        shared = False
        fd = _open_file(path)
        try:
            entries = _read(fd)
            live = [e for e in entries if alive(e)]
            same = [e for e in live if e['slot'] == slot]
            if any(int(e['pid']) in owners for e in same):
                shared = True
            elif len(same) < slot_count(slot) and not (folder and any(e.get('folder') == folder for e in same)):
                entry = {'slot': slot, 'pid': me, 'job': job, 'started': process_start(me) or 'unknown', 'taken': _iso(time.time())}
                if folder:
                    entry['folder'] = folder
                live.append(entry)
                _write(fd, live)
            else:
                holder = next((e for e in same if folder and e.get('folder') == folder), same[0])
                if len(live) != len(entries):
                    _write(fd, live)
        finally:
            os.close(fd)
        if shared:
            return Handle(slot, False, path, prev)
        if holder is None:
            break
        now = time.time()
        if now - began > timeout_minutes * 60:
            raise TimeoutError('pc_lock: waited %d min for the %s slot, still held by pid %s (%s) since %s'
                               % (int((now - began) / 60), slot, holder['pid'], holder.get('job'), holder.get('taken')))
        if now >= next_say:
            print('pc-lock: waiting for the %s slot: held by pid %s (%s) since %s; waited %d s (%s)'
                  % (slot, holder['pid'], holder.get('job'), holder.get('taken'), int(now - began), job), file=out, flush=True)
            next_say = now + report_seconds
        time.sleep(poll)
    os.environ['FR3D_PC_LOCK_HELD'] = str(me)
    waited = int(time.time() - began)
    if waited >= 1:
        print('pc-lock: took the %s slot after waiting %d s (%s)' % (slot, waited, job), file=out, flush=True)
    return Handle(slot, True, path, prev)


def exit_lock(handle):
    """Gives the slot back. Safe to call twice."""
    if not handle.owned:
        return
    handle.owned = False
    if handle.path:
        me = os.getpid()
        fd = _open_file(handle.path)
        try:
            keep = [e for e in _read(fd) if not (e['slot'] == handle.slot and int(e['pid']) == me) and alive(e)]
            _write(fd, keep)
        finally:
            os.close(fd)
    if handle.prev_held is None:
        os.environ.pop('FR3D_PC_LOCK_HELD', None)
    else:
        os.environ['FR3D_PC_LOCK_HELD'] = handle.prev_held


@contextlib.contextmanager
def pc_lock(slot='heavy', job=None, timeout_minutes=180.0, **kw):
    h = enter(slot, job, timeout_minutes, **kw)
    try:
        yield h
    finally:
        exit_lock(h)
