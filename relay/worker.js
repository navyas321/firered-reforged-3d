// The game's problem reports become issues (RP, report-relay). The game holds no GitHub key: it posts here, and this Worker holds it.
// Takes input from strangers: every field is checked, nothing is logged, the sender's address is kept only as a keyed hash that expires.
import { Buffer } from 'node:buffer';

const REPO = 'navyas321/firered-reforged-3d';
const KINDS = ['LOOKS WRONG', 'STUCK OR CANNOT GO ON', 'WRONG TEXT OR NUMBER', 'SOUND', 'CONTROLS', 'SOMETHING ELSE'];
const HOUR = 3600;
const DAY = 86400;

export const LIMITS = {
  body: 1024 * 1024, // the whole request: the largest report and picture are well under it
  picture: 400 * 1024, // decoded; the free store is small and so is the free processor time
  report: 20000, // letters
  line: 80,
  version: 32,
  build: 64,
  place: 80,
  perAddressHour: 5,
  perDay: 200,
  pictureKept: 30 * DAY,
  githubWait: 8000, // the game waits 15 s: a slow success must not make it send again
};

class Refusal extends Error {
  constructor(status, message) {
    super(message);
    this.status = status;
  }
}

const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });
const length = (text) => [...text].length;

async function readCapped(request) {
  if (Number(request.headers.get('content-length')) > LIMITS.body) throw new Refusal(413, 'too large');
  if (!request.body) throw new Refusal(400, 'not a report');
  const parts = [];
  let size = 0;
  for await (const part of request.body) {
    size += part.length;
    if (size > LIMITS.body) throw new Refusal(413, 'too large');
    parts.push(part);
  }
  return Buffer.concat(parts).toString('utf8');
}

function field(data, name, { max, empty = true }) {
  const value = data[name];
  if (typeof value !== 'string' || (!empty && value.trim() === '')) throw new Refusal(400, `not a report: ${name}`);
  const status = name === 'report' ? 413 : 400;
  if (value.length > 2 * max) throw new Refusal(status, `${name} is too long`); // no letter is more than two units: not counted
  if (length(value) > max) throw new Refusal(status, `${name} is too long`);
  return value;
}

function picture(value) {
  if (value === undefined || value === null || value === '') return null;
  if (typeof value !== 'string') throw new Refusal(400, 'not a report: picture');
  if (value.length > Math.ceil(LIMITS.picture / 3) * 4) throw new Refusal(413, 'the picture is too large');
  if (value.length % 4 !== 0 || !/^[A-Za-z0-9+/]+={0,2}$/.test(value)) throw new Refusal(400, 'not a report: picture');
  const bytes = Buffer.from(value, 'base64');
  if (bytes.length > LIMITS.picture) throw new Refusal(413, 'the picture is too large');
  if (bytes.subarray(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]))) return { bytes, type: 'image/png', end: 'png' };
  if (bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff) return { bytes, type: 'image/jpeg', end: 'jpg' };
  throw new Refusal(400, 'not a report: the picture is no PNG or JPEG');
}

function check(text) {
  let data;
  try {
    data = JSON.parse(text);
  } catch {
    throw new Refusal(400, 'not a report');
  }
  if (!data || typeof data !== 'object' || Array.isArray(data) || data.v !== 1 || !KINDS.includes(data.kind)) throw new Refusal(400, 'not a report');
  return {
    kind: data.kind,
    line: field(data, 'line', { max: LIMITS.line }),
    version: field(data, 'version', { max: LIMITS.version, empty: false }),
    build: field(data, 'build', { max: LIMITS.build }),
    place: field(data, 'place', { max: LIMITS.place }),
    report: field(data, 'report', { max: LIMITS.report, empty: false }),
    picture: picture(data.picture),
  };
}

// One line of a stranger's text: no control or direction characters, and a break after @ and # so that nobody is called and no issue is linked.
const plain = (text) => text.replace(/[\r\n\t\u2028\u2029]+/g, ' ').replace(/[\p{Cc}\p{Cf}]/gu, '').trim().replace(/[@#]/g, '$&\u200b');
const longestTicks = (text) => Math.max(0, ...(text.match(/`+/g) ?? []).map((run) => run.length));

// In a code span nothing is read as markdown, HTML or a link.
function span(text) {
  const inner = plain(text);
  if (!inner) return '_No response_';
  const ticks = '`'.repeat(longestTicks(inner) + 1);
  const pad = inner.startsWith('`') || inner.endsWith('`') ? ' ' : '';
  return `${ticks}${pad}${inner}${pad}${ticks}`;
}

export function issue(r, pictureUrl) {
  const report = r.report.replace(/\r\n?/g, '\n').replace(/[^\P{Cc}\n\t]/gu, '').replace(/\n+$/, '');
  const fence = '`'.repeat(Math.max(3, longestTicks(report) + 1));
  const more = [span(r.line)];
  if (pictureUrl) more.push(`![picture](${pictureUrl})`);
  const body = [
    ['What kind of problem', r.kind],
    ['Version', span(r.version)],
    ['Build', span(r.build)],
    ['Where in the game', span(r.place)],
    ['The report', `${fence}text\n${report}\n${fence}`],
    ['Anything to add', more.join('\n\n')],
  ].map(([head, value]) => `### ${head}\n\n${value}`).join('\n\n');
  // a title is not markdown: a web address in it does nothing, and @ and # are broken as above
  return { title: `${r.kind}: ${plain(r.place) || 'no place'}`, body: `${body}\n`, labels: ['bug', 'from-the-game'] };
}

// data: text, or bytes
async function hex(secret, data) {
  const enc = new TextEncoder();
  const key = await crypto.subtle.importKey('raw', enc.encode(secret), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  return Buffer.from(await crypto.subtle.sign('HMAC', key, typeof data === 'string' ? enc.encode(data) : data)).toString('hex');
}

// Whom the hourly limit counts: an IPv6 sender holds a whole /64, so its first four groups; an IPv4 one (also written as IPv6) itself.
function sender(address) {
  if (!address.includes(':')) return address;
  if (address.includes('.')) return address.slice(address.lastIndexOf(':') + 1);
  const [head, tail = ''] = address.toLowerCase().split('::');
  const left = head ? head.split(':') : [];
  const right = tail ? tail.split(':') : [];
  const groups = address.includes('::') ? [...left, ...Array(Math.max(0, 8 - left.length - right.length)).fill('0'), ...right] : left;
  return groups.slice(0, 4).map((g) => g.replace(/^0+(?=.)/, '')).join(':');
}

async function file(request, env) {
  if (!env.GITHUB_TOKEN || !env.REPORTS) throw new Refusal(503, 'off');
  // A web page cannot send this: its browser names it in Origin, and a JSON content type makes it ask first (which gets a 404 here).
  const media = (request.headers.get('content-type') ?? '').split(';')[0].trim().toLowerCase();
  if (request.headers.has('origin') || media !== 'application/json') throw new Refusal(400, 'not a report');
  const r = check(await readCapped(request));
  const kv = env.REPORTS;
  const pictured = r.picture ? await hex(env.GITHUB_TOKEN, r.picture.bytes) : null;
  const same = 'same:' + (await hex(env.GITHUB_TOKEN, JSON.stringify([r.kind, r.line, r.version, r.build, r.place, r.report, pictured])));
  const before = await kv.get(same, 'json');
  if (before) return json(201, before);

  // KV counts are not exact (two requests at the same instant read the same number): they hold back a flood, they are no lock.
  const now = new Date().toISOString();
  const who = `ip:${await hex(env.GITHUB_TOKEN, sender(request.headers.get('cf-connecting-ip') ?? 'none'))}:${now.slice(0, 13)}`;
  const day = `day:${now.slice(0, 10)}`;
  const [mine, all] = await Promise.all([kv.get(who), kv.get(day)]);
  if (Number(mine) >= LIMITS.perAddressHour || Number(all) >= LIMITS.perDay) throw new Refusal(429, 'too many');
  await kv.put(who, String(Number(mine) + 1), { expirationTtl: 2 * HOUR });
  await kv.put(day, String(Number(all) + 1), { expirationTtl: 2 * DAY });

  let name = null;
  if (r.picture) {
    name = `${Buffer.from(crypto.getRandomValues(new Uint8Array(16))).toString('hex')}.${r.picture.end}`;
    try {
      await kv.put(`pic:${name}`, r.picture.bytes, { expirationTtl: LIMITS.pictureKept, metadata: { type: r.picture.type } });
    } catch {
      name = null; // a full store: the report is worth more than its picture
    }
  }
  let made;
  try {
    const res = await (env.FETCH ?? fetch)(`https://api.github.com/repos/${REPO}/issues`, {
      method: 'POST',
      headers: {
        Accept: 'application/vnd.github+json',
        Authorization: `Bearer ${env.GITHUB_TOKEN}`,
        'Content-Type': 'application/json',
        'User-Agent': 'firered-reforged-3d-relay',
        'X-GitHub-Api-Version': '2022-11-28',
      },
      body: JSON.stringify(issue(r, name && `${new URL(request.url).origin}/p/${name}`)),
      signal: AbortSignal.timeout(LIMITS.githubWait),
    });
    const got = res.status === 201 ? await res.json() : null;
    if (Number.isInteger(got?.number) && typeof got.html_url === 'string') made = { number: got.number, url: got.html_url };
  } catch {
    // GitHub down or not answering: the 502 below says so
  }
  if (!made) {
    if (name) await kv.delete(`pic:${name}`);
    throw new Refusal(502, 'GitHub did not take it');
  }
  // the issue stands: a store that fails now must not make the game send it again
  await kv.put(same, JSON.stringify(made), { expirationTtl: DAY }).catch(() => {});
  return json(201, made);
}

async function serve(env, name) {
  const got = env.REPORTS && (await env.REPORTS.getWithMetadata(`pic:${name}`, 'arrayBuffer'));
  if (!got?.value) return json(404, { error: 'not found' });
  return new Response(got.value, {
    headers: {
      'content-type': got.metadata?.type === 'image/jpeg' ? 'image/jpeg' : 'image/png',
      'x-content-type-options': 'nosniff',
      'content-security-policy': "default-src 'none'",
      'cache-control': 'public, max-age=86400',
    },
  });
}

export default {
  async fetch(request, env) {
    try {
      const { pathname } = new URL(request.url);
      const shown = pathname.match(/^\/p\/([0-9a-f]{32}\.(?:png|jpg))$/);
      if (request.method === 'GET' && shown) return await serve(env, shown[1]);
      if (request.method === 'POST' && pathname === '/report') return await file(request, env);
      return json(404, { error: 'not found' });
    } catch (e) {
      // no detail of a failure goes out, and nothing is logged
      return e instanceof Refusal ? json(e.status, { error: e.message }) : json(503, { error: 'off' });
    }
  },
};
