import { test } from 'node:test';
import assert from 'node:assert/strict';
import worker, { LIMITS } from './worker.js';

const KINDS = ['LOOKS WRONG', 'STUCK OR CANNOT GO ON', 'WRONG TEXT OR NUMBER', 'SOUND', 'CONTROLS', 'SOMETHING ELSE'];
const PNG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3]);
const JPEG = Buffer.from([0xff, 0xd8, 0xff, 0xe0, 1, 2, 3]);
const TOKEN = 'made-up-token';

function kv() {
  const held = new Map();
  return {
    held,
    async get(k, type) {
      const v = held.get(k);
      if (!v) return null;
      return type === 'json' ? JSON.parse(v.value) : v.value;
    },
    async getWithMetadata(k) {
      const v = held.get(k);
      return v ? { value: v.value, metadata: v.options.metadata } : { value: null, metadata: null };
    },
    async put(k, value, options = {}) { held.set(k, { value, options }); },
    async delete(k) { held.delete(k); },
  };
}

function hub(answer) {
  const calls = [];
  const fetch = async (url, init) => {
    calls.push({ url, init, body: JSON.parse(init.body) });
    if (answer) return answer(calls.length);
    return new Response(JSON.stringify({ number: calls.length, html_url: `https://github.test/issues/${calls.length}` }), { status: 201 });
  };
  return { calls, fetch };
}

const good = (more = {}) => ({
  v: 1, kind: 'LOOKS WRONG', line: 'a tree in the path', version: '1.4.0', build: 'abc1234', place: 'ROUTE 1',
  report: 'FireRed Reforged 3D: a report of a problem\n\nKind: LOOKS WRONG\n', ...more,
});

function setup(answer) {
  const env = { REPORTS: kv(), GITHUB_TOKEN: TOKEN };
  const gh = hub(answer);
  env.FETCH = gh.fetch;
  return { env, gh };
}

async function send(env, body, ip = '203.0.113.7') {
  const res = await worker.fetch(new Request('https://relay.test/report', {
    method: 'POST', headers: { 'content-type': 'application/json', 'cf-connecting-ip': ip },
    body: typeof body === 'string' ? body : JSON.stringify(body),
  }), env);
  return { status: res.status, body: await res.json() };
}

test('a report opens one issue with the form\'s headings', async () => {
  const { env, gh } = setup();
  const got = await send(env, good());
  assert.equal(got.status, 201);
  assert.deepEqual(got.body, { number: 1, url: 'https://github.test/issues/1' });
  const [call] = gh.calls;
  assert.equal(call.url, 'https://api.github.com/repos/navyas321/firered-reforged-3d/issues');
  assert.equal(call.init.method, 'POST');
  assert.equal(call.init.headers.Authorization, `Bearer ${TOKEN}`);
  assert.ok(call.init.headers['User-Agent']);
  assert.equal(call.body.title, 'LOOKS WRONG: ROUTE 1');
  assert.deepEqual(call.body.labels, ['bug', 'from-the-game']);
  const heads = call.body.body.split('\n').filter((l) => l.startsWith('### '));
  assert.deepEqual(heads, ['### What kind of problem', '### Version', '### Build', '### Where in the game', '### The report', '### Anything to add']);
  assert.match(call.body.body, /a tree in the path/);
});

test('every one of the game\'s six kinds is taken', async () => {
  for (const kind of KINDS) {
    const { env } = setup();
    assert.equal((await send(env, good({ kind }))).status, 201, kind);
  }
});

test('what is not a report answers 400 and opens nothing', async () => {
  const bad = [
    '{not json', '[]', 'null', good({ v: 2 }), good({ kind: 'OTHER' }), good({ kind: 5 }), good({ line: 'x'.repeat(81) }), good({ line: 7 }),
    good({ version: '' }), good({ version: 'x'.repeat(33) }), good({ build: 'x'.repeat(65) }), good({ place: 'x'.repeat(81) }),
    good({ report: '' }), good({ report: 9 }), good({ picture: 5 }), good({ picture: 'not base64 !!' }),
    good({ picture: Buffer.from('GIF89a, not a picture we take').toString('base64') }),
  ];
  for (const body of bad) {
    const { env, gh } = setup();
    const got = await send(env, body);
    assert.equal(got.status, 400, JSON.stringify(body).slice(0, 80));
    assert.equal(typeof got.body.error, 'string');
    assert.equal(gh.calls.length, 0);
    assert.equal(env.REPORTS.held.size, 0);
  }
});

test('too large answers 413', async () => {
  for (const body of [
    good({ report: 'x'.repeat(20001) }),
    good({ picture: Buffer.concat([PNG, Buffer.alloc(400 * 1024)]).toString('base64') }),
    'x'.repeat(LIMITS.body + 1),
  ]) {
    const { env, gh } = setup();
    assert.equal((await send(env, body)).status, 413);
    assert.equal(gh.calls.length, 0);
  }
  const { env } = setup();
  assert.equal((await send(env, good({ report: 'é'.repeat(20000) }))).status, 201);
});

test('the report cannot close its fence; the line and place reach nobody', async () => {
  const { env, gh } = setup();
  await send(env, good({
    report: 'one\n```\n@someone #1\n`````\n<img src=x>\n',
    line: '@someone see #12 `x` ![p](http://e.test/a.png)',
    place: '@other #3\nPALLET',
  }));
  const { title, body } = gh.calls[0].body;
  assert.ok(!/[@#][A-Za-z0-9]/.test(title), title);
  assert.ok(!title.includes('\n'));
  const fence = body.match(/### The report\n\n(`{6,})text\n/);
  assert.ok(fence, 'a fence longer than any run of backticks in the report');
  assert.ok(body.includes(`<img src=x>\n${fence[1]}\n`));
  const outside = body.slice(0, body.indexOf(fence[0])) + body.slice(body.indexOf(`\n${fence[1]}\n`) + fence[1].length + 2);
  assert.ok(!/@[A-Za-z]|#\d/.test(outside), outside);
  // the line stands in a code span longer than its own backticks
  assert.match(outside, /``@\u200bsomeone see #\u200b12 `x` !\[p\]\(http:\/\/e\.test\/a\.png\)``/);
});

test('a picture is kept under a random name and served with its type', async () => {
  for (const [bytes, type, end] of [[PNG, 'image/png', 'png'], [JPEG, 'image/jpeg', 'jpg']]) {
    const { env, gh } = setup();
    assert.equal((await send(env, good({ picture: bytes.toString('base64') }))).status, 201);
    const url = gh.calls[0].body.body.match(/!\[picture\]\((https:\/\/relay\.test\/p\/[0-9a-f]{32}\.\w+)\)/)[1];
    assert.ok(url.endsWith(end));
    const res = await worker.fetch(new Request(url), env);
    assert.equal(res.status, 200);
    assert.equal(res.headers.get('content-type'), type);
    assert.equal(res.headers.get('x-content-type-options'), 'nosniff');
    assert.deepEqual(Buffer.from(await res.arrayBuffer()), bytes);
  }
  const { env } = setup();
  for (const path of ['/p/' + '0'.repeat(32) + '.png', '/p/../x', '/p/day:2026-01-01', '/report', '/']) {
    assert.equal((await worker.fetch(new Request('https://relay.test' + path), env)).status, 404, path);
  }
});

test('the same report twice in a day answers with the first one\'s number', async () => {
  const { env, gh } = setup();
  const first = await send(env, good());
  const again = await send(env, good());
  assert.deepEqual(again, first);
  assert.equal(gh.calls.length, 1);
  assert.equal((await send(env, good({ line: 'another' }))).body.number, 2);
});

test('five an hour for one address', async () => {
  const { env } = setup();
  for (let i = 0; i < 5; i++) assert.equal((await send(env, good({ line: `n${i}` }))).status, 201);
  assert.equal((await send(env, good({ line: 'n5' }))).status, 429);
  assert.equal((await send(env, good({ line: 'n0' }))).status, 201, 'a report already filed still answers');
  assert.equal((await send(env, good({ line: 'n5' }), '198.51.100.9')).status, 201);
});

test('two hundred a day in all, and the address is kept only as a hash', async () => {
  const { env } = setup();
  for (let i = 0; i < 200; i++) assert.equal((await send(env, good({ line: `n${i}` }), `10.0.${i}.1`)).status, 201, String(i));
  assert.equal((await send(env, good({ line: 'last' }), '10.9.9.9')).status, 429);
  for (const [k, v] of env.REPORTS.held) {
    assert.ok(!k.includes('10.0.') && !String(v.value).includes('10.0.'), k);
    assert.ok(v.options.expirationTtl > 0, `${k} expires`);
  }
});

test('GitHub saying no, or not answering, is 502 and leaves no picture and no double', async () => {
  for (const answer of [() => new Response('{"message":"bad"}', { status: 403 }), () => { throw new Error('down'); }, () => new Response('html', { status: 201 })]) {
    const { env } = setup(answer);
    const got = await send(env, good({ picture: PNG.toString('base64') }));
    assert.equal(got.status, 502);
    assert.ok(!JSON.stringify(got.body).includes(TOKEN));
    assert.deepEqual([...env.REPORTS.held.keys()].filter((k) => k.startsWith('pic:') || k.startsWith('same:')), []);
  }
});

test('with no key or no store it is off', async () => {
  for (const env of [{ REPORTS: kv() }, { GITHUB_TOKEN: TOKEN }, {}]) assert.equal((await send(env, good())).status, 503);
});

test('a store that fails answers, and says nothing of itself', async () => {
  const { env, gh } = setup();
  env.REPORTS.put = async () => { throw new Error('quota'); };
  const got = await send(env, good());
  assert.equal(got.status, 503);
  assert.equal(gh.calls.length, 0);
});

test('a picture is at most 400 KB, kept 30 days', async () => {
  const { env } = setup();
  const full = Buffer.concat([PNG, Buffer.alloc(400 * 1024 - PNG.length)]);
  assert.equal((await send(env, good({ picture: full.toString('base64') }))).status, 201);
  const [kept] = [...env.REPORTS.held].filter(([k]) => k.startsWith('pic:'));
  assert.equal(kept[1].options.expirationTtl, 30 * 86400);
});

test('a picture the store does not take leaves the issue without it', async () => {
  const { env, gh } = setup();
  const put = env.REPORTS.put;
  env.REPORTS.put = async (k, ...rest) => { if (k.startsWith('pic:')) throw new Error('full'); return put(k, ...rest); };
  assert.equal((await send(env, good({ picture: PNG.toString('base64') }))).status, 201);
  assert.ok(!gh.calls[0].body.body.includes('![picture]'));
});

test('a field far over its limit is refused by its length, before its letters are counted', async (t) => {
  for (const [name, status] of [['line', 400], ['place', 400], ['report', 413]]) {
    const { env } = setup();
    assert.equal((await send(env, good({ [name]: 'x'.repeat(2 * LIMITS[name] + 1) }))).status, status, name);
  }
  const source = await import('node:fs/promises').then((fs) => fs.readFile(new URL('./worker.js', import.meta.url), 'utf8'));
  assert.ok(source.indexOf('value.length > 2 * max') > 0 && source.indexOf('value.length > 2 * max') < source.indexOf('length(value) > max'));
});

test('the double check hashes the picture\'s bytes', async () => {
  const { env, gh } = setup();
  // the same bytes written two ways in base64 (the unused bits of the last letter) are the same report
  const one = await send(env, good({ picture: Buffer.concat([PNG, Buffer.from([1, 2])]).toString('base64') }));
  const written = Buffer.concat([PNG, Buffer.from([1, 2])]).toString('base64');
  assert.ok(written.endsWith('='), written);
  const at = written.indexOf('=') - 1;
  const abc = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
  const other = written.slice(0, at) + abc[abc.indexOf(written[at]) + 1] + written.slice(at + 1);
  assert.deepEqual(Buffer.from(other, 'base64'), Buffer.from(written, 'base64'));
  assert.deepEqual(await send(env, good({ picture: other })), one);
  assert.equal(gh.calls.length, 1);
});

test('an IPv6 sender is counted by the first four groups', async () => {
  const { env } = setup();
  const ips = ['2001:db8:1:2::1', '2001:db8:1:2:aaaa::', '2001:0db8:0001:0002:1:2:3:4', '2001:db8:1:2:0:0:0:9', '2001:DB8:1:2::7'];
  for (const [i, ip] of ips.entries()) assert.equal((await send(env, good({ line: `n${i}` }), ip)).status, 201, ip);
  assert.equal((await send(env, good({ line: 'n5' }), '2001:db8:1:2:ffff::1')).status, 429);
  assert.equal((await send(env, good({ line: 'n5' }), '2001:db8:1:3::1')).status, 201);
  for (let i = 0; i < 6; i++) assert.equal((await send(env, good({ line: `m${i}` }), `::ffff:198.51.100.${i}`)).status, 201, 'a v4 sender keeps its own count');
});

test('no web page can file: an Origin header, or no JSON content type, is refused', async () => {
  const post = (env, headers) => worker.fetch(new Request('https://relay.test/report', { method: 'POST', headers, body: JSON.stringify(good()) }), env);
  for (const headers of [
    { 'content-type': 'application/json', origin: 'https://evil.test' }, { 'content-type': 'application/json', origin: 'null' },
    { 'content-type': 'text/plain' }, { 'content-type': 'application/x-www-form-urlencoded' }, { 'content-type': 'application/jsonx' },
  ]) {
    const { env, gh } = setup();
    assert.equal((await post(env, headers)).status, 400, JSON.stringify(headers));
    assert.equal(gh.calls.length, 0);
  }
  const { env } = setup();
  assert.equal((await post(env, { 'content-type': 'Application/JSON; charset=utf-8' })).status, 201);
});

test('GitHub is given 8 seconds, less than the game waits', async (t) => {
  const seen = t.mock.method(AbortSignal, 'timeout');
  const { env } = setup();
  await send(env, good());
  assert.deepEqual(seen.mock.calls.map((c) => c.arguments[0]), [8000]);
});

test('nothing is written to the console', async (t) => {
  const seen = ['log', 'info', 'warn', 'error', 'debug'].map((n) => t.mock.method(console, n, () => {}));
  const { env } = setup(() => { throw new Error('down'); });
  await send(env, good());
  await send(env, '{');
  for (const m of seen) assert.equal(m.mock.callCount(), 0);
});
