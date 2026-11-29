"""Offline MP2K rendering of the local ROM's field, battle and victory themes; never opens an audio device."""
import array, hashlib, json, os, pathlib, struct, subprocess, sys, wave
ROOT=pathlib.Path(__file__).resolve().parents[1]
TOOL=ROOT/'reference/gba-audio-tools'
REV='45e84ba8a5a47b22e56dac7e4e87b1ac605bcb19'
def tool_revision():
    # A git checkout (fetch-music-reference.ps1) or the copy bundled into setup, which carries a REVISION file.
    if (TOOL/'REVISION').exists():return (TOOL/'REVISION').read_text().strip()
    return subprocess.check_output(['git','-C',str(TOOL),'rev-parse','HEAD'],text=True).strip()
assert tool_revision()==REV
library=TOOL/'src/gba_audio/_native-local.pyd'
if not library.exists():
    core=TOOL/'core';env=os.environ.copy();env['PATH']='C:/msys64/mingw64/bin;'+env.get('PATH','')
    sources=['extractor/extractor.c','extractor/extractor_mp2k.c','extractor/extractor_webfoot.c','mp2k/mp2k.c','webfoot/webfoot.c']
    subprocess.run(['C:/msys64/mingw64/bin/gcc.exe','-shared','-O2','-DGBA_AUDIO_BUILD_SHARED','-I'+str(core),*[str(core/s) for s in sources],'-o',str(library)],env=env,check=True)
sys.path.insert(0,str(TOOL/'src'))
from gba_audio.native import extract_songs, FMT_MP2K
from gba_audio.wav import render_pak_song
rom=(ROOT.parent/'FireRedLeafGreenRecomp/variants/firered/roms/firered_usa.gba').read_bytes()
assert hashlib.sha1(rom).hexdigest() in ('41cb23d8dccc8ebd7c649cd8fbb58eeace6e2fdc','dd5945db9b930750cb39d00c84da8571feebf417')  # also accept USA Rev 1
SYMBOLS='all_symbols_rev1.tsv' if rom is not None and hashlib.sha1(rom).hexdigest()=='dd5945db9b930750cb39d00c84da8571feebf417' else 'all_symbols.tsv'  # Rev 1 addresses differ
symbols={}
for line in (ROOT.parent/('FireRedLeafGreenRecomp/variants/firered/symbols/'+SYMBOLS)).read_text().splitlines():
    f=line.split('	')
    if len(f)>=6 and not line.startswith('#'):symbols[f[5]]=int(f[0],16)
SONG_TABLE=symbols['gSongTable']-0x08000000  # song table address from symbols, so it works for every revision
out=ROOT/'assets/music';out.mkdir(parents=True,exist_ok=True)
provenance={'renderer':'https://github.com/mudassarzahid/gba-audio-tools','revision':REV,'rom_sha1':hashlib.sha1(rom).hexdigest(),'songs':{}}
# (song id from include/constants/songs.h, file name, symbol, shortest believable render in seconds)
SONGS=[(300,'pallet','mus_pallet',10),(291,'route1','mus_route1',10),
       (298,'battle_wild','mus_vs_wild',10),(297,'battle_trainer','mus_vs_trainer',10),
       (311,'victory_wild','mus_victory_wild',3),(310,'victory_trainer','mus_victory_trainer',3)]
# U1: every song today's maps play, by its number in the song table (never by FireRed's name for it), as
# music.rs MAP_SONGS names them; Pallet Town's and Route 1's are the two above.
MAP_SONGS=[264,273,274,275,280,287,288,289,292,293,294,301,303,304,306,308,309,313,314]
SONGS+=[(n,f'song-{n}',None,10) for n in MAP_SONGS]
for index,name,symbol,shortest in SONGS:
    if symbol is not None:
        pointer=symbols[symbol]
        assert struct.unpack_from('<I',rom,SONG_TABLE+index*8)[0]==pointer
    pak,kind=extract_songs(rom,[index],SONG_TABLE);assert kind==FMT_MP2K
    path=out/(name+'.wav');seconds=render_pak_song(pak,0,str(path),loop_count=1,fade_ms=0,max_seconds=120)
    with wave.open(str(path),'rb') as w:
        assert w.getnchannels()==2 and w.getsampwidth()==2
        pcm=array.array('h',w.readframes(w.getnframes()));peak=max(abs(v) for v in pcm)
        assert seconds>shortest and peak>100
        provenance['songs'][name]={'song_id':index,'seconds':seconds,'sample_rate':w.getframerate(),'peak':peak,'sha256':hashlib.sha256(path.read_bytes()).hexdigest()}
    print(name,round(seconds,2),'seconds; non-silent stereo WAV rendered')
(ROOT/'data/music-provenance.json').write_text(json.dumps(provenance,indent=2))
