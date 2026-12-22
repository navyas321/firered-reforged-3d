"""Offline rendering of FireRed's sound effects and fanfares, and unpacking of its 388 cries, from the
player's own file; never opens an audio device (W-3, SOUND-effects-fanfares-cries.md Z1, SOUND-cries.md C1).

Effects and fanfares: every entry of FireRed's song table that is not on the music player (player 0) is
rendered by the same offline renderer import_music.py uses, one file per entry, named by its number in the
song table (never by FireRed's name): assets/music/sound/se-<number>.wav, 32,768 Hz stereo 16-bit.
Cries: each of the 388 samples in gCryTable is stored delta-packed (64 samples in 33 bytes, each step a
4-bit index into a table of 16); this unpacks them to assets/music/sound/cry-<number>.wav, mono 16-bit at the
sample's own rate. Nothing is shipped and nothing is invented: a sound that cannot be made is listed in
data/rom-check-sound.json (untracked: it holds the file's hash and the hashes of what was made from it) and is silent in the game."""
import argparse, array, hashlib, json, os, pathlib, struct, subprocess, sys, tempfile, wave
ROOT=pathlib.Path(__file__).resolve().parents[1]
TOOL=ROOT/'reference/gba-audio-tools'
REV='45e84ba8a5a47b22e56dac7e4e87b1ac605bcb19'
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parent));import music_patch  # music-as-the-gba
SONG_COUNT=347   # entries of gSongTable (FireRed's own, include/constants/songs.h)
CRY_COUNT=388    # entries of gCryTable, one per cry sample
# gDeltaEncodingTable (src/m4a_tables.c): the 16 steps a 4-bit index stands for.
DELTAS=(0,1,4,9,16,25,36,49,-64,-49,-36,-25,-16,-9,-4,-1)
CAP_SECONDS=120  # the longest entry is 51 s
TAIL_FLOOR=4     # a sample this small or smaller is silence
TAIL_FRAMES=256  # the cut keeps this many frames after the last audible one
CHUNK=256        # frames rendered at a time
REPEAT_MIN=2048  # an effect whose second pass is this many frames longer than its first (62 ms) loops (WS-8)
FADE=512         # frames (16 ms) at a repeat's end that are blended so it joins without a click (as import_music.py)

def end_frame(Renderer,pak,loops,cap):
    """The exact frame a song stops after `loops` full passes (no fade), or None for one that does not end within `cap` frames: found by
    chunks, then frame by frame through the last chunk (import_music.py's rule)."""
    r=Renderer(pak,0,loop_count=loops,fade_ms=0);frames=0
    while not r.ended and frames<cap:
        r.render(CHUNK);frames+=CHUNK
    ended=bool(r.ended);r.close()
    if not ended:return None
    r=Renderer(pak,0,loop_count=loops,fade_ms=0);done=0
    while done<frames-CHUNK:
        r.render(CHUNK);done+=CHUNK
    while True:
        r.render(1)
        if r.ended:break
        done+=1
    r.close()
    return done

def join_repeat(pcm,once,twice):
    """`pcm` is a song rendered twice through (`twice` frames, stereo 16-bit; the first pass ends at `once`). The notes keep their own phase across the
    repeat, so jumping from the second pass's end to the first pass's end would click: the second pass's last FADE frames are blended into the first
    pass's last frames, and the jump lands on the sample that always came next. Returns the changed samples."""
    a=array.array('h',pcm)
    for i in range(FADE):
        t=(i+1)/FADE
        for c in (0,1):
            at,of=2*(twice-FADE+i)+c,2*(once-FADE+i)+c
            a[at]=round(a[at]*(1-t)+a[of]*t)
    return a.tobytes()

def unpack_cry(rom,wave_offset):
    """The samples (signed 8-bit values) of one delta-packed wave, as the game's own decoder makes them
    (SoundMainRAM_Unk2, m4a_1.s): a 16-byte header (type, status, frequency x 1024, loop start, size), then blocks
    of 33 bytes for 64 samples: the first sample, then 32 bytes of steps (the first byte's low nibble only, each
    later byte high nibble first), each added to the sample before it, wrapping at 8 bits. Returns
    (values, frequency in Hz, size) or raises ValueError."""
    kind,status,freq,loop_start,size=struct.unpack_from('<HHIII',rom,wave_offset)
    if kind!=1 or status!=0 or not 16<=size<=200000 or not 1000<=freq//1024<=48000:
        raise ValueError(f'not a delta-packed wave (type {kind}, status {status}, size {size})')
    blocks=(size+63)//64
    end=wave_offset+16+blocks*33
    if end>len(rom):
        raise ValueError('the wave runs past the end of the file')
    out=[]
    for b in range(blocks):
        at=wave_offset+16+b*33
        s=rom[at]
        s-=256 if s>127 else 0
        block=[s]
        s=((s+DELTAS[rom[at+1]&15]+128)&255)-128
        block.append(s)
        for k in range(2,33):
            n=rom[at+k]
            s=((s+DELTAS[n>>4]+128)&255)-128
            block.append(s)
            s=((s+DELTAS[n&15]+128)&255)-128
            block.append(s)
        out+=block
    return out[:size],freq//1024,size

def write_wav(path,channels,rate,pcm):
    with wave.open(str(path),'wb') as w:
        w.setnchannels(channels);w.setsampwidth(2);w.setframerate(rate);w.writeframes(pcm)

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument('--rom',default=str(ROOT/'rom/firered_usa.gba'),help="the player's FireRed file (Setup copies it to rom/)")
    ap.add_argument('--out',default=str(ROOT/'assets/music/sound'))
    ap.add_argument('--provenance',default=str(ROOT/'data/rom-check-sound.json'),help="what is learned from the player's own file (BL-3157): untracked, named rom-check-*")
    args=ap.parse_args()
    rom=pathlib.Path(args.rom).read_bytes()
    sha=hashlib.sha1(rom).hexdigest()
    assert sha in ('41cb23d8dccc8ebd7c649cd8fbb58eeace6e2fdc','dd5945db9b930750cb39d00c84da8571feebf417'),'not FireRed (USA)'
    symbols_file='firered_rev1.tsv' if sha=='dd5945db9b930750cb39d00c84da8571feebf417' else 'firered.tsv'
    symbols={}
    for line in (ROOT/'data/symbols'/symbols_file).read_text().splitlines():
        f=line.split('\t')
        if len(f)>=3 and not line.startswith('#'):symbols[f[-1]]=int(f[0],16)
    song_table=symbols['gSongTable']-0x08000000
    cry_table=symbols['gCryTable']-0x08000000
    out=pathlib.Path(args.out);out.mkdir(parents=True,exist_ok=True)
    for old in (*out.glob('*.wav'),*out.glob('*.loop.json')):old.unlink()
    provenance={'renderer':'https://github.com/mudassarzahid/gba-audio-tools','revision':REV,'rom_sha1':sha,'effects':{},'cries':{},'failed':[]}

    # ---- cries: no renderer needed
    for n in range(CRY_COUNT):
        typ,key,_a,_b,ptr,attack,decay,sustain,release=struct.unpack_from('<BBBBIBBBB',rom,cry_table+n*12)
        try:
            if (typ,key,attack,decay,sustain,release)!=(0x20,60,255,0,255,0) or not 0x08000000<=ptr<0x08000000+len(rom):
                raise ValueError(f'unexpected cry tone ({typ:#x}, key {key})')
            values,rate,size=unpack_cry(rom,ptr-0x08000000)
            if max(abs(v) for v in values)<2:raise ValueError('silent')
            pcm=array.array('h',[v*256 for v in values]).tobytes()
            path=out/f'cry-{n}.wav';write_wav(path,1,rate,pcm)
            provenance['cries'][str(n)]={'samples':size,'rate':rate,'peak':max(abs(v) for v in values)*256,'sha256':hashlib.sha256(path.read_bytes()).hexdigest()}
        except (ValueError,struct.error) as e:
            provenance['failed'].append({'kind':'cry','number':n,'why':str(e)})
            print(f'cry {n}: {e}',file=sys.stderr)

    # ---- effects and fanfares: the renderer, as import_music.py uses it
    assert (TOOL/'REVISION').read_text().strip()==REV if (TOOL/'REVISION').exists() else subprocess.check_output(['git','-C',str(TOOL),'rev-parse','HEAD'],text=True).strip()==REV
    library=TOOL/'src/gba_audio/_native-local.pyd';stamp=library.with_name('_native-local.pyd.patch')
    # music-as-the-gba: the library is the pinned renderer with FireRed's own mixing stage (tools/music_patch.py), built from a patched COPY of the source. A library
    # built from another patch (or none) is rebuilt when a compiler is here; Setup's own payload carries one built and stamped by installer/make_payload.py.
    _stale=library.exists() and (not stamp.exists() or stamp.read_text().strip()!=music_patch.patch_id())
    if not library.exists() or (_stale and os.path.exists('C:/msys64/mingw64/bin/gcc.exe')):
        with tempfile.TemporaryDirectory(prefix='gba-audio-core-') as work:  # the copy goes when the build ends (temp-leftovers)
            core=music_patch.patch_core(TOOL/'core',pathlib.Path(work)/'core');env=os.environ.copy();env['PATH']='C:/msys64/mingw64/bin;'+env.get('PATH','')
            sources=['extractor/extractor.c','extractor/extractor_mp2k.c','extractor/extractor_webfoot.c','mp2k/mp2k.c','webfoot/webfoot.c']
            subprocess.run(['C:/msys64/mingw64/bin/gcc.exe','-shared','-O2','-DGBA_AUDIO_BUILD_SHARED','-I'+str(core),*[str(core/s) for s in sources],'-o',str(library)],env=env,check=True)
            stamp.write_text(music_patch.patch_id())
    sys.path.insert(0,str(TOOL/'src'))
    from gba_audio.native import extract_songs, FMT_MP2K, Mp2kRenderer, MP2K_SAMPLE_RATE
    cap=CAP_SECONDS*MP2K_SAMPLE_RATE
    for number in range(1,SONG_COUNT):
        header,player,_p=struct.unpack_from('<IHH',rom,song_table+number*8)
        if player==0:continue  # the music player: a song, made by import_music.py
        try:
            if not 0x08000000<=header<0x08000000+len(rom) or player>3:
                raise ValueError('not a song')
            pak,kind=extract_songs(rom,[number],song_table);assert kind==FMT_MP2K
            r=Mp2kRenderer(pak,0,loop_count=1,fade_ms=0);chunks=[];frames=0
            while not r.ended and frames<cap:
                chunks.append(r.render(256));frames+=256
            ended=bool(r.ended);r.close()
            if not ended:raise ValueError('does not end')
            pcm=b''.join(chunks)
            # WS-8: a song whose track holds a loop (a GOTO) is written with its loop points, as a theme is (import_music.py): rendered twice through,
            # the repeat marked in se-<number>.loop.json, and the game plays it until it is stopped. Told by a second pass that runs longer.
            repeat=None
            second=0;r2=Mp2kRenderer(pak,0,loop_count=2,fade_ms=0)
            while not r2.ended and second<cap:
                r2.render(CHUNK);second+=CHUNK
            r2.close()
            if second-frames>=REPEAT_MIN and second<cap:
                once,twice=end_frame(Mp2kRenderer,pak,1,cap),end_frame(Mp2kRenderer,pak,2,cap)
                if once is not None and twice is not None and twice-once>=REPEAT_MIN:
                    r3=Mp2kRenderer(pak,0,loop_count=2,fade_ms=0);parts=[];done=0
                    while done<twice:
                        n=min(CHUNK,twice-done);parts.append(r3.render(n));done+=n
                    r3.close()
                    pcm=join_repeat(b''.join(parts),once,twice);frames=twice;repeat=(once,twice)
            a=array.array('h',pcm);peak=max((max(a),-min(a))) if len(a) else 0
            if peak>=32767:raise ValueError('clipped')
            # A song's data may run on past its last note (the Poke Flute's is 51 s of which 7.1 s sound): what
            # follows the last audible frame, but a short tail, is silence and is cut.
            loud=next((i for i in range(len(a)-1,-1,-1) if abs(a[i])>TAIL_FLOOR),None)
            if loud is not None and repeat is None:
                keep=min(frames,loud//2+1+TAIL_FRAMES)
                pcm=pcm[:keep*4];frames=keep
            pcm=music_patch.with_gain(pcm)  # the same one gain as the songs, so effects keep their balance
            a=array.array('h',pcm);peak=max((max(a),-min(a))) if len(a) else 0
            path=out/f'se-{number}.wav';write_wav(path,2,MP2K_SAMPLE_RATE,pcm)
            if repeat is not None:
                path.with_suffix('.loop.json').write_text(json.dumps({'repeat_start':repeat[0],'repeat_end':repeat[1],'sample_rate':MP2K_SAMPLE_RATE}))
            provenance['effects'][str(number)]={'player':player,'seconds':round(frames/MP2K_SAMPLE_RATE,3),'peak':peak,'silent':peak<100,'repeat':repeat,'sha256':hashlib.sha256(path.read_bytes()).hexdigest()}
        except (ValueError,AssertionError,struct.error) as e:
            provenance['failed'].append({'kind':'effect','number':number,'why':str(e)})
            print(f'sound {number}: {e}',file=sys.stderr)
    fx=provenance['effects'];silent=[n for n,v in fx.items() if v['silent']]
    provenance['counts']={'effects_and_fanfares':len(fx),'silent_in_the_original':silent,'looping':[n for n,v in fx.items() if v['repeat']],'cries':len(provenance['cries']),'failed':len(provenance['failed'])}
    pathlib.Path(args.provenance).write_text(json.dumps(provenance,indent=1))
    print(f"sounds: {len(fx)} effects and fanfares rendered ({len(silent)} silent in the original), {len(provenance['cries'])} of {CRY_COUNT} cries unpacked, {len(provenance['failed'])} failed")

if __name__=='__main__':
    main()
