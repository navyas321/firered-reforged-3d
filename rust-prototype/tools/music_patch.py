"""music-as-the-gba: our own patch over the pinned third-party music renderer (gba-audio-tools, core/mp2k/mp2k.c, GPL-3.0-or-later).

The renderer's sequencer and voice maths match FireRed's sound engine; what differed was the last stage, how voices become samples
(design MUSIC-RENDER-REVIEW findings 1 to 5). The patch changes only that stage:

 1. sampled voices are mixed at FireRed's 13379 Hz, each mix sample is cut to 8 bits and held by the converter (a fixed-rate voice
    steps exactly one sample and is never interpolated); the reverb ring is FireRed's 224 x 7 mix samples;
 2. at most 5 sampled voices at once, the new note takes a free one, else a released one, else the lowest-priority held one at or below
    its own priority (the later track loses a tie), else it is dropped (FireRed's ply_note);
 3. squares and noise are generated at the converter's 65536 Hz and filtered down to the output rate by a half-band low-pass;
 4. the wave channel is the staircase of its 4-bit steps (no interpolation between them);
 5. loudness: one fixed gain for every song and effect (`FIRERED_GAIN`, applied to the rendered file with saturation: `with_gain`).

The patch is applied to a COPY of the pinned source (`patch_core`), never to the checkout; the copy's mp2k.c keeps the original notice,
says it was modified, and stays GPL-3.0-or-later like the file it came from. This file is the patch: it ships beside the source Setup
offers (installer/make_payload.py) and is GPL-3.0-or-later too. Every replacement must match exactly once or the patch refuses.
"""
import array
import hashlib
import pathlib
import shutil

FIRERED_GAIN = 2.2  # one number for every song and effect (finding 5)


def region(start, end, new):
    """Replace the text from `start` through `end` (both found exactly once, `end` after `start`) by `new`."""
    return ('region', start, end, new)


def exact(old, new):
    return ('exact', old, None, new)


NOTICE = (
    "/* MODIFIED for FireRed Reforged 3D (music-as-the-gba, tools/music_patch.py): the final mixing stage follows FireRed's own\n"
    " * sound engine (13379 Hz 8-bit sampled mix, 5 sampled voices with priority stealing, squares and noise at 65536 Hz filtered\n"
    " * down, the wave channel as a staircase). The changes are marked MODIFIED. This file stays GPL-3.0-or-later. */\n"
)

SQUARE_PLAIN = (
        "    case V_SQ1:\n    case V_SQ2: {\n"
        "        static const int duty_steps[4] = { 1, 2, 4, 6 };\n"
        "        int steps = duty_steps[c->duty & 3];\n"
        "        c->pos_fp += c->step_fp >> 1;             /* MODIFIED: called twice per output sample (65536 Hz) */\n"
        "        uint32_t idx = (uint32_t)(c->pos_fp >> 32);\n"
        "        if (idx >= 8) {\n"
        "            c->pos_fp -= (uint64_t)(idx & ~7u) << 32;\n"
        "            idx &= 7;\n"
        "        }\n"
        "        /* high = 1-d, low = -d, d = steps/8 (zero DC) */\n"
        "        v = (int)idx < steps ? 32768 - steps * 4096 : -(steps * 4096);\n"
        "        break;\n"
        "    }\n"
)

SQUARE_BLEP = (
    "    case V_SQ1:\n    case V_SQ2: {\n"
    "        static const int duty_steps[4] = { 1, 2, 4, 6 };\n"
    "        int steps = duty_steps[c->duty & 3];\n"
    "        c->pos_fp += c->step_fp >> 1;             /* MODIFIED: called twice per output sample (65536 Hz) */\n"
    "        uint32_t idx = (uint32_t)(c->pos_fp >> 32);\n"
    "        if (idx >= 8) {\n"
    "            c->pos_fp -= (uint64_t)(idx & ~7u) << 32;\n"
    "            idx &= 7;\n"
    "        }\n"
    "        /* MODIFIED: band-limited: the naive square (high = 1-d, low = -d, d = steps/8, zero DC) with a PolyBLEP step added at each\n"
    "         * of its two edges, so the harmonics above half the 65536 Hz stage no longer fold back into the music */\n"
    "        {\n"
    "            double u = (double)c->pos_fp / 34359738368.0;          /* phase in cycles: pos_fp counts 8 entries a cycle */\n"
    "            double dt = (double)(c->step_fp >> 1) / 34359738368.0;\n"
    "            double d = steps / 8.0;\n"
    "            double y = u < d ? 32768.0 - steps * 4096.0 : -(steps * 4096.0);\n"
    "            if (dt < 0.5) y += 16384.0 * (poly_blep(u, dt) - poly_blep(fmod(u + 1.0 - d, 1.0), dt));\n"
    "            v = (int32_t)lrint(y);\n"
    "        }\n"
    "        break;\n"
    "    }\n"
)

BLEP_HELPER = (
    "/* MODIFIED: the PolyBLEP residual of a unit step at phase 0, `t` the phase (cycles) and `dt` the phase step of one sample */\n"
    "static double poly_blep(double t, double dt)\n"
    "{\n"
    "    if (t < dt) { t /= dt; return t + t - t * t - 1.0; }\n"
    "    if (t > 1.0 - dt) { t = (t - 1.0) / dt; return t * t + t + t + 1.0; }\n"
    "    return 0.0;\n"
    "}\n\n"
)

PATCH = [
    exact("/* MP2K player. See mp2k.h. Reference: agbplay (ipatix/agbplay).\n", NOTICE + "/* MP2K player. See mp2k.h. Reference: agbplay (ipatix/agbplay).\n"),
    exact(
        "#define MP2K_HEADROOM_Q16 22938      /* master scale 0.35 in Q16, ~10 voices */\n",
        "#define MP2K_HEADROOM_Q16 22938      /* master scale 0.35 in Q16, ~10 voices */\n"
        "#define MP2K_PCM_VOICES 5            /* MODIFIED: FireRed's maxChans (m4a.c: 5 << SOUND_MODE_MAXCHN_SHIFT) */\n"
        "#define MP2K_MIX_FRAME 224           /* MODIFIED: sampled-mix samples per engine frame at 13379 Hz (m4a_tables.c) */\n"
        "#define MP2K_PSG_FIR 31              /* MODIFIED: taps of the half-band filter that takes squares and noise from 65536 Hz down */\n",
    ),
    exact(
        "    int rev_level;          /* 0..127; intensity = level/128 */\n};\n",
        "    int rev_level;          /* 0..127; intensity = level/128 */\n\n"
        "    /* MODIFIED: FireRed's mixing stages */\n"
        "    uint64_t mix_acc;       /* phase of the 13379 Hz sampled mix against the output clock (Q32) */\n"
        "    int32_t hold_l, hold_r; /* the last sampled-voice mix (after reverb), held between mix samples */\n"
        "    int32_t fir[MP2K_PSG_FIR];    /* half-band low-pass, Q15, symmetric */\n"
        "    int32_t hist_l[MP2K_PSG_FIR], hist_r[MP2K_PSG_FIR];  /* the last 65536 Hz square/noise/wave samples */\n"
        "    int hist_pos;\n};\n",
    ),
    exact(
        "        if (c->fixed && c->pcm_type <= P_ADPCM)\n"
        "            c->step_fp = step_fp_from((double)MP2K_FIXED_RATE, p->cfg.sample_rate);\n"
        "        else if (c->pcm_type >= P_SYN_PWM)\n"
        "            c->step_fp = step_fp_from((double)c->freq / 64.0, p->cfg.sample_rate);\n"
        "        else\n"
        "            c->step_fp = step_fp_from((double)c->freq, p->cfg.sample_rate);\n",
        "        /* MODIFIED: a sampled voice steps in the 13379 Hz mix, as FireRed's: a fixed-rate voice steps exactly one sample */\n"
        "        if (c->fixed && c->pcm_type <= P_ADPCM)\n"
        "            c->step_fp = step_fp_from((double)MP2K_FIXED_RATE, MP2K_FIXED_RATE);\n"
        "        else if (c->pcm_type >= P_SYN_PWM)\n"
        "            c->step_fp = step_fp_from((double)c->freq / 64.0, MP2K_FIXED_RATE);\n"
        "        else\n"
        "            c->step_fp = step_fp_from((double)c->freq, MP2K_FIXED_RATE);\n",
    ),
    region(
        "    if (!c) {\n        for (int i = 0; i < MP2K_MAX_CHANNELS; i++)\n            if (p->chan[i].state == ENV_DEAD) { c = &p->chan[i]; break; }\n    }\n",
        "    if (!c) return;\n    memset(c, 0, sizeof(*c));\n",
        "    if (!c && kind == V_PCM) {\n"
        "        /* MODIFIED: FireRed's five sampled voices (ply_note): a free one, else a released one, else the lowest-priority held one at or\n"
        "         * below this note's priority (the later track loses a tie), else the note is dropped */\n"
        "        int live = 0;\n"
        "        for (int i = 0; i < MP2K_MAX_CHANNELS; i++)\n"
        "            if (p->chan[i].kind == V_PCM && p->chan[i].state != ENV_DEAD) live++;\n"
        "        if (live < MP2K_PCM_VOICES) {\n"
        "            for (int i = 0; i < MP2K_MAX_CHANNELS; i++)\n"
        "                if (p->chan[i].state == ENV_DEAD) { c = &p->chan[i]; break; }\n"
        "        } else {\n"
        "            int best = 256;\n"
        "            for (int i = 0; i < MP2K_MAX_CHANNELS; i++) {\n"
        "                Chan *k = &p->chan[i];\n"
        "                if (k->kind == V_PCM && k->state != ENV_DEAD && k->stop && k->env < best) { best = k->env; c = k; }\n"
        "            }\n"
        "            if (!c) {\n"
        "                Chan *low = NULL;\n"
        "                for (int i = 0; i < MP2K_MAX_CHANNELS; i++) {\n"
        "                    Chan *k = &p->chan[i];\n"
        "                    if (k->kind != V_PCM || k->state == ENV_DEAD) continue;\n"
        "                    if (!low || k->prio < low->prio || (k->prio == low->prio && k->track > low->track)) low = k;\n"
        "                }\n"
        "                if (low && (low->prio < t->prio || (low->prio == t->prio && low->track >= track))) c = low;\n"
        "            }\n"
        "        }\n"
        "    } else if (!c) {\n"
        "        for (int i = 0; i < MP2K_MAX_CHANNELS; i++)\n"
        "            if (p->chan[i].state == ENV_DEAD) { c = &p->chan[i]; break; }\n"
        "        if (!c) {                                     /* steal quietest releasing */\n"
        "            int best = 256;\n"
        "            for (int i = 0; i < MP2K_MAX_CHANNELS; i++) {\n"
        "                Chan *k = &p->chan[i];\n"
        "                if (k->kind == V_PCM && k->stop && k->env < best) { best = k->env; c = k; }\n"
        "            }\n"
        "        }\n"
        "    }\n"
        "    if (!c) return;\n    memset(c, 0, sizeof(*c));\n",
    ),
    region(
        "    uint32_t frame_len = (uint32_t)cfg->sample_rate / 60;\n",
        "    p->rev_level = (rev & 0x80) ? (rev & 0x7F) : 0;\n",
        "    /* MODIFIED: the reverb ring is FireRed's, in 13379 Hz mix samples: 7 engine frames of 224 */\n"
        "    uint32_t frame_len = MP2K_MIX_FRAME;\n"
        "    uint32_t ndma = MP2K_DMA_BUF_LEN / frame_len;\n"
        "    if (ndma < 2) ndma = 2;\n"
        "    p->rev_frames = frame_len * ndma;\n"
        "    p->rev_buf = calloc(p->rev_frames * 2, sizeof(int32_t));\n"
        "    if (!p->rev_buf) { free(p); return NULL; }\n"
        "    p->rev_pos = 0;\n"
        "    p->rev_pos2 = frame_len;\n"
        "    p->rev_level = (rev & 0x80) ? (rev & 0x7F) : 0;\n"
        "    {   /* MODIFIED: half-band low-pass (Blackman-windowed sinc, cut-off a quarter of 65536 Hz), Q15, unit gain at DC */\n"
        "        double w[MP2K_PSG_FIR], sum = 0.0;\n"
        "        const double pi = 3.14159265358979323846;\n"
        "        for (int i = 0; i < MP2K_PSG_FIR; i++) {\n"
        "            int n = i - MP2K_PSG_FIR / 2;\n"
        "            double s = n == 0 ? 0.5 : sin(pi * n / 2.0) / (pi * n);\n"
        "            double win = 0.42 - 0.5 * cos(2.0 * pi * i / (MP2K_PSG_FIR - 1)) + 0.08 * cos(4.0 * pi * i / (MP2K_PSG_FIR - 1));\n"
        "            w[i] = s * win;\n"
        "            sum += w[i];\n"
        "        }\n"
        "        for (int i = 0; i < MP2K_PSG_FIR; i++) p->fir[i] = (int32_t)lround(w[i] / sum * 32768.0);\n"
        "    }\n",
    ),
    exact(
        "/* ---- audio: one sample of one channel, into pcm or cgb bus (Q15) ---- */\n",
        BLEP_HELPER + "/* ---- audio: one sample of one channel, into pcm or cgb bus (Q15) ---- */\n",
    ),
    exact(
        "        *pcm_l += (int32_t)(((int64_t)v * (int32_t)gl) >> 16);\n"
        "        *pcm_r += (int32_t)(((int64_t)v * (int32_t)gr) >> 16);\n",
        "        /* MODIFIED: each voice's product is cut to 8 bits before it is added (m4a_1.s: bic r1, r1, 0xFF0000) */\n"
        "        int32_t ql = (int32_t)(((int64_t)v * (int32_t)gl) >> 16);\n"
        "        int32_t qr = (int32_t)(((int64_t)v * (int32_t)gr) >> 16);\n"
        "        *pcm_l += (ql >> 8) * 256;\n"
        "        *pcm_r += (qr >> 8) * 256;\n",
    ),
    region(
        "    case V_SQ1:\n    case V_SQ2: {\n        static const int duty_steps[4] = { 1, 2, 4, 6 };\n",
        "        v = n0 * 2048 + (((n1 - n0) * 2048 * frac8) >> 8) + c->wave_dc_q15;\n        break;\n    }\n",
        "@@SQUARE@@"
        "    case V_WAVE: {\n"
        "        c->pos_fp += c->step_fp >> 1;             /* MODIFIED: 65536 Hz, and a staircase: no interpolation between 4-bit steps */\n"
        "        uint32_t idx = (uint32_t)(c->pos_fp >> 32);\n"
        "        if (idx >= 32) {\n"
        "            c->pos_fp -= (uint64_t)(idx & ~31u) << 32;\n"
        "            idx &= 31;\n"
        "        }\n"
        "        uint8_t b0 = rd8(p, c->wave_off + idx / 2);\n"
        "        int n0 = (idx & 1) ? (b0 & 0xF) : (b0 >> 4);\n"
        "        v = n0 * 2048 + c->wave_dc_q15;\n"
        "        break;\n"
        "    }\n",
    ),
    exact(
        "    default: {                                    /* V_NOISE */\n        c->pos_fp += c->step_fp;\n",
        "    default: {                                    /* V_NOISE */\n        c->pos_fp += c->step_fp >> 1;             /* MODIFIED: 65536 Hz */\n",
    ),
    exact(
        "    const double frame_len = (double)p->cfg.sample_rate * 280896.0 / 16777216.0;\n    int out = 0;\n",
        "    const double frame_len = (double)p->cfg.sample_rate * 280896.0 / 16777216.0;\n"
        "    /* MODIFIED: the 13379 Hz sampled mix's phase step against the output clock (Q32) */\n"
        "    const uint64_t mix_step = ((uint64_t)MP2K_FIXED_RATE << 32) / (uint64_t)p->cfg.sample_rate;\n"
        "    int out = 0;\n",
    ),
    region(
        "            int32_t pl = 0, pr = 0, gl = 0, gr = 0;\n",
        "            int32_t ri = (int32_t)(((int64_t)(pr + gr) * MP2K_HEADROOM_Q16) >> 16);\n",
        "            /* MODIFIED: the sampled voices are mixed once per 13379 Hz mix sample and held between (FireRed's converter holds each),\n"
        "             * with the master volume and the reverb at that rate too */\n"
        "            p->mix_acc += mix_step;\n"
        "            if (p->mix_acc >> 32) {\n"
        "                p->mix_acc &= 0xFFFFFFFFu;\n"
        "                int32_t pl = 0, pr = 0, dl = 0, dr = 0;\n"
        "                for (int i = 0; i < MP2K_MAX_CHANNELS; i++) {\n"
        "                    Chan *c = &p->chan[i];\n"
        "                    if (c->kind != V_PCM || c->state == ENV_DEAD || c->state == ENV_INIT) continue;\n"
        "                    chan_sample(p, c, &pl, &pr, &dl, &dr);\n"
        "                }\n"
        "                pl = (pl * (MP2K_PCM_MASTER_VOL + 1)) >> 4;\n"
        "                pr = (pr * (MP2K_PCM_MASTER_VOL + 1)) >> 4;\n"
        "\n"
        "                /* MP2K reverb on the PCM bus (agbplay ReverbEffect).\n"
        "                 * rev = sum4 * (level/128) / 4 = sum4 * level >> 9 */\n"
        "                int32_t *rb = p->rev_buf;\n"
        "                int32_t rev = (int32_t)(((int64_t)(rb[2 * p->rev_pos] +\n"
        "                                                   rb[2 * p->rev_pos + 1] +\n"
        "                                                   rb[2 * p->rev_pos2] +\n"
        "                                                   rb[2 * p->rev_pos2 + 1]) *\n"
        "                                         p->rev_level) >> 9);\n"
        "                pl += rev;\n"
        "                pr += rev;\n"
        "                rb[2 * p->rev_pos] = pl;\n"
        "                rb[2 * p->rev_pos + 1] = pr;\n"
        "                if (++p->rev_pos >= p->rev_frames) p->rev_pos = 0;\n"
        "                if (++p->rev_pos2 >= p->rev_frames) p->rev_pos2 = 0;\n"
        "                p->hold_l = pl;\n"
        "                p->hold_r = pr;\n"
        "            }\n"
        "            /* MODIFIED: squares, noise and the wave channel run at 65536 Hz (two steps per output sample) and are filtered down */\n"
        "            for (int sub = 0; sub < 2; sub++) {\n"
        "                int32_t sl = 0, sr = 0, dl = 0, dr = 0;\n"
        "                for (int i = 0; i < MP2K_MAX_CHANNELS; i++) {\n"
        "                    Chan *c = &p->chan[i];\n"
        "                    if (c->kind == V_PCM || c->state == ENV_DEAD || c->state == ENV_INIT) continue;\n"
        "                    chan_sample(p, c, &dl, &dr, &sl, &sr);\n"
        "                }\n"
        "                p->hist_l[p->hist_pos] = sl;\n"
        "                p->hist_r[p->hist_pos] = sr;\n"
        "                p->hist_pos = (p->hist_pos + 1) % MP2K_PSG_FIR;\n"
        "            }\n"
        "            int64_t fl = 0, fr = 0;\n"
        "            for (int k = 0; k < MP2K_PSG_FIR; k++) {\n"
        "                int idx = (p->hist_pos + k) % MP2K_PSG_FIR;\n"
        "                fl += (int64_t)p->fir[k] * p->hist_l[idx];\n"
        "                fr += (int64_t)p->fir[k] * p->hist_r[idx];\n"
        "            }\n"
        "            int32_t gl = (int32_t)(fl >> 15), gr = (int32_t)(fr >> 15);\n"
        "\n"
        "            int32_t li = (int32_t)(((int64_t)(p->hold_l + gl) * MP2K_HEADROOM_Q16) >> 16);\n"
        "            int32_t ri = (int32_t)(((int64_t)(p->hold_r + gr) * MP2K_HEADROOM_Q16) >> 16);\n",
    ),
]


def apply(src, blep=True):
    """The patched text of mp2k.c; refuses when any anchor is not found exactly once (the pinned source changed)."""
    t = src
    for kind, a, b, new in PATCH:
        new = new.replace('@@SQUARE@@', SQUARE_BLEP if blep else SQUARE_PLAIN)
        if not blep and BLEP_HELPER in new:
            new = new.replace(BLEP_HELPER, '')
        if t.count(a) != 1:
            raise ValueError('music patch: anchor found %d times: %r' % (t.count(a), a[:70]))
        if kind == 'exact':
            t = t.replace(a, new)
        else:
            i = t.index(a)
            j = t.find(b, i)
            if j < 0 or t.count(b) != 1:
                raise ValueError('music patch: region end not found exactly once: %r' % b[:70])
            t = t[:i] + new + t[j + len(b):]
    return t


def patch_id():
    """A stamp of this patch: a library built from another one is stale."""
    h = hashlib.sha256()
    for kind, a, b, new in PATCH:
        h.update(repr((kind, a, b, new)).encode('utf-8'))
    h.update(SQUARE_BLEP.encode('utf-8'))
    h.update(repr(FIRERED_GAIN).encode())
    return h.hexdigest()[:16]


def patch_core(core, out, blep=True):
    """Copy the pinned `core` folder to `out` and patch the copy's mp2k.c; returns `out`."""
    core, out = pathlib.Path(core), pathlib.Path(out)
    if out.exists():
        shutil.rmtree(out)
    shutil.copytree(core, out)
    path = out / 'mp2k' / 'mp2k.c'
    path.write_text(apply(path.read_text(encoding='utf-8'), blep), encoding='utf-8', newline='\n')
    return out


def with_gain(pcm):
    """The rendered 16-bit stereo `pcm` (bytes) at FireRed's full-scale mix: one fixed gain, saturating (finding 5)."""
    a = array.array('h', pcm)
    for i, v in enumerate(a):
        x = int(round(v * FIRERED_GAIN))
        a[i] = 32767 if x > 32767 else -32768 if x < -32768 else x
    return a.tobytes()
