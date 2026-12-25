"""The release's downloads ask again when a server is busy or the line drops (12-25: one 503 for a licence text of a few KB stopped a release
build), and stop at once on a file that is not there or not the pinned one. A made-up server on this PC.
usage: python -m pytest tools/test_payload_fetch.py
"""
import hashlib
import http.server
import pathlib
import sys
import threading
import urllib.error

import pytest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'installer'))
import make_payload  # noqa: E402

BODY = b'the licence text'
PIN = hashlib.sha256(BODY).hexdigest()


@pytest.fixture
def server(tmp_path, monkeypatch):
    """server.answers: what each ask in turn gets (a status, or 'short': the connection drops with half the body sent); then the file."""
    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            self.server.asked += 1
            answer = self.server.answers.pop(0) if self.server.answers else 200
            self.send_response(200 if answer == 'short' else answer)
            self.send_header('Content-Length', str(len(BODY)))
            self.end_headers()
            self.wfile.write(BODY[:4] if answer == 'short' else BODY)

        def log_message(self, *a):
            pass

    s = http.server.HTTPServer(('127.0.0.1', 0), Handler)
    s.asked, s.answers, s.url = 0, [], 'http://127.0.0.1:%d/COPYING' % s.server_port
    threading.Thread(target=s.serve_forever, daemon=True).start()
    monkeypatch.setattr(make_payload, 'CACHE', tmp_path / 'cache')
    monkeypatch.setattr(make_payload, 'WAITS', (0, 0, 0, 0, 0))
    monkeypatch.setenv('no_proxy', '127.0.0.1')
    yield s
    s.shutdown()
    s.server_close()


def test_a_busy_server_is_asked_again(server):
    server.answers = [503, 503]
    assert make_payload.fetch(server.url, PIN).read_bytes() == BODY and server.asked == 3


def test_a_dropped_connection_and_429_are_asked_again(server):
    server.answers = ['short', 429]
    assert make_payload.fetch(server.url, PIN).read_bytes() == BODY and server.asked == 3


def test_five_more_asks_and_no_more(server):
    server.answers = [503] * 20
    with pytest.raises(urllib.error.HTTPError):
        make_payload.fetch(server.url, PIN)
    assert server.asked == 6


def test_a_file_that_is_not_there_stops_at_once(server):
    server.answers = [404]
    with pytest.raises(urllib.error.HTTPError):
        make_payload.fetch(server.url, PIN)
    assert server.asked == 1


def test_a_wrong_digest_stops_at_once(server):
    with pytest.raises(SystemExit):
        make_payload.fetch(server.url, '0' * 64)
    assert server.asked == 1
