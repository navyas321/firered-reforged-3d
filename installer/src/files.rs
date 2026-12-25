//! Recognising the player's own game files: the FireRed ROM, Let's Go NSPs and the keys file.
//! Everything here only reads headers or hashes; nothing is copied or uploaded.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// SHA-1 of the unmodified Pokémon FireRed (USA) cartridge dumps the importers accept.
pub const FIRERED_USA_V10: &str = "41cb23d8dccc8ebd7c649cd8fbb58eeace6e2fdc";
pub const FIRERED_USA_REV1: &str = "dd5945db9b930750cb39d00c84da8571feebf417";

#[derive(Clone, Debug)]
pub struct Rom {
    pub path: PathBuf,
    pub name: &'static str,
}

/// Checks that `path` is an unmodified Pokémon FireRed (USA) dump. Errors are plain-language.
pub fn identify_rom(path: &Path) -> Result<Rom, String> {
    identify_rom_counted(path, &std::sync::atomic::AtomicU64::new(0))
}

/// `identify_rom`, with the bytes counted in `come` as they arrive.
pub fn identify_rom_counted(path: &Path, come: &std::sync::atomic::AtomicU64) -> Result<Rom, String> {
    let meta = std::fs::metadata(path).map_err(|_| "This file can't be opened.".to_string())?;
    if meta.len() > 64 << 20 {
        return Err("This file is too big to be a Game Boy Advance game.".into());
    }
    let mut bytes = vec![0u8; meta.len() as usize];
    let got = std::fs::File::open(path)
        .and_then(|mut f| crate::watched::fill(&mut f, &mut bytes, come))
        .map_err(|_| "This file can't be read.".to_string())?;
    bytes.truncate(got);
    let code = bytes.get(0xAC..0xB0).unwrap_or_default();
    let sha = sha1_smol::Sha1::from(&bytes).digest().to_string();
    match (code, sha.as_str()) {
        (_, FIRERED_USA_V10) => Ok(Rom { path: path.into(), name: "Pokémon FireRed (USA)" }),
        (_, FIRERED_USA_REV1) => Ok(Rom { path: path.into(), name: "Pokémon FireRed (USA, Rev 1)" }),
        (b"BPRE", _) => Err("This is FireRed, but a modified copy (a patch or ROM hack). Use an unmodified copy of your cartridge.".into()),
        ([b'B', b'P', b'R', _], _) => Err("This is FireRed from another region. Only the USA version works.".into()),
        ([b'B', b'P', b'G', _], _) => Err("This is LeafGreen. Choose Pokémon FireRed (USA) instead.".into()),
        _ => Err("This isn't a Pokémon FireRed game file.".into()),
    }
}

/// `identify_nsp` and `identify_keys` for a watched read: they read a few pieces of the file, which are not counted.
pub fn identify_nsp_counted(path: &Path, _come: &std::sync::atomic::AtomicU64) -> Result<Nsp, String> {
    identify_nsp(path)
}

pub fn identify_keys_counted(path: &Path, _come: &std::sync::atomic::AtomicU64) -> Result<Keys, String> {
    identify_keys(path)
}

/// The two Let's Go titles (base game title IDs; updates add 0x800).
const PIKACHU: u64 = 0x0100_03F0_03A3_4000;
const EEVEE: u64 = 0x0100_1870_03A3_6000;
/// Brilliant Diamond's and Shining Pearl's titles (tools/letsgo/bdsp_romfs.py GAMES); each update adds 0x800.
const BRILLIANT_DIAMOND: u64 = 0x0100_0000_11D9_0000;
const SHINING_PEARL: u64 = 0x0100_18E0_11D9_2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Game {
    Pikachu,
    Eevee,
    BrilliantDiamond,
    ShiningPearl,
}

impl Game {
    pub fn name(self) -> &'static str {
        match self {
            Game::Pikachu => "Pokémon: Let's Go, Pikachu!",
            Game::Eevee => "Pokémon: Let's Go, Eevee!",
            Game::BrilliantDiamond => "Pokémon Brilliant Diamond",
            Game::ShiningPearl => "Pokémon Shining Pearl",
        }
    }

    /// One of the pair whose Pokémon come from the same files.
    pub fn is_bdsp(self) -> bool {
        matches!(self, Game::BrilliantDiamond | Game::ShiningPearl)
    }
}

/// One member of a PFS0 container (an NSP file).
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub offset: u64,
    pub size: u64,
}

/// A recognised Let's Go NSP: which game, base or update, its title key and its Program NCA.
#[derive(Clone, Debug)]
pub struct Nsp {
    pub path: PathBuf,
    pub game: Game,
    pub update: bool,
    pub rights_id: [u8; 16],
    pub title_key: [u8; 16],
    pub program: Entry,
    /// Title version (e.g. 131072), from the NSP's cnmt.xml or the usual `[v131072]` file-name tag.
    pub version: Option<u32>,
}

/// The Let's Go update setup was tested with: 1.0.2, title version 131072.
pub const TESTED_UPDATE: u32 = 131072;

/// Let's Go's display version for a title version (1.0.x = x * 65536).
pub fn display_version(v: u32) -> String {
    format!("1.0.{}", v / 65536)
}

impl Nsp {
    pub fn describe(&self) -> String {
        if self.update {
            match self.version {
                Some(v) => format!("Update {} (v{v}) for {}", display_version(v), self.game.name()),
                None => format!("Update for {} (version unknown)", self.game.name()),
            }
        } else {
            format!("{} (game)", self.game.name())
        }
    }
    /// A note when this update isn't the tested one (it may still work).
    pub fn version_note(&self) -> Option<String> {
        if !self.update || self.version == Some(TESTED_UPDATE) {
            return None;
        }
        Some(format!(
            "Setup was tested with update {} (v{TESTED_UPDATE}). Other versions may still work.",
            display_version(TESTED_UPDATE)
        ))
    }
}

/// Title version from a cnmt.xml (`<Version>131072</Version>`).
fn xml_version(xml: &str) -> Option<u32> {
    let start = xml.find("<Version>")? + "<Version>".len();
    let end = xml[start..].find("</Version>")? + start;
    xml[start..end].trim().parse().ok()
}

/// Title version from the usual dump file-name tag, e.g. `...[v131072].nsp`.
fn name_version(path: &Path) -> Option<u32> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    let start = name.rfind("[v")? + 2;
    let end = name[start..].find(']')? + start;
    name[start..end].parse().ok()
}

pub fn pfs0_entries(file: &mut File) -> Result<Vec<Entry>, String> {
    let mut head = [0u8; 16];
    file.seek(SeekFrom::Start(0)).and_then(|_| file.read_exact(&mut head)).map_err(|_| bad_nsp())?;
    if &head[0..4] != b"PFS0" {
        return Err(bad_nsp());
    }
    let count = u32::from_le_bytes(head[4..8].try_into().unwrap()) as usize;
    let strings = u32::from_le_bytes(head[8..12].try_into().unwrap()) as usize;
    if count == 0 || count > 4096 || strings > 1 << 20 {
        return Err(bad_nsp());
    }
    let mut table = vec![0u8; count * 24 + strings];
    file.read_exact(&mut table).map_err(|_| bad_nsp())?;
    let (entries, names) = table.split_at(count * 24);
    let base = 16 + table.len() as u64;
    let mut out = Vec::with_capacity(count);
    for e in entries.chunks_exact(24) {
        let offset = u64::from_le_bytes(e[0..8].try_into().unwrap());
        let size = u64::from_le_bytes(e[8..16].try_into().unwrap());
        let name_at = u32::from_le_bytes(e[16..20].try_into().unwrap()) as usize;
        let tail = names.get(name_at..).ok_or_else(bad_nsp)?;
        let end = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
        let name = String::from_utf8_lossy(&tail[..end]).into_owned();
        out.push(Entry { name, offset: base + offset, size });
    }
    Ok(out)
}

fn bad_nsp() -> String {
    "This isn't a Switch game file (.nsp), or it is damaged.".into()
}

/// Offset of the signed ticket data after its signature block, by signature type.
fn ticket_data_offset(sig_type: u32) -> Option<usize> {
    let sig = match sig_type {
        0x10000 | 0x10003 => 0x200 + 0x3C,
        0x10001 | 0x10004 => 0x100 + 0x3C,
        0x10002 | 0x10005 => 0x3C + 0x40,
        _ => return None,
    };
    Some(4 + sig)
}

/// Reads the NSP's ticket and file table. Never returns or logs anything but what the UI shows.
pub fn identify_nsp(path: &Path) -> Result<Nsp, String> {
    let mut file = File::open(path).map_err(|_| "This file can't be opened.".to_string())?;
    let entries = pfs0_entries(&mut file)?;
    let ticket = entries
        .iter()
        .find(|e| e.name.ends_with(".tik"))
        .ok_or("This game file has no ticket, so it can't be opened. Copy it from your Switch again as a standard NSP.")?;
    if ticket.size > 0x1000 {
        return Err(bad_nsp());
    }
    let mut tik = vec![0u8; ticket.size as usize];
    file.seek(SeekFrom::Start(ticket.offset))
        .and_then(|_| file.read_exact(&mut tik))
        .map_err(|_| bad_nsp())?;
    let sig_type = u32::from_le_bytes(tik.get(0..4).ok_or_else(bad_nsp)?.try_into().unwrap());
    let data = ticket_data_offset(sig_type).ok_or_else(bad_nsp)?;
    let body = tik.get(data..data + 0x180).ok_or_else(bad_nsp)?;
    if body[0x141] != 0 {
        return Err("This game file is tied to one console's account (personalized ticket). Copy it from your Switch again with a standard ticket.".into());
    }
    let title_key: [u8; 16] = body[0x40..0x50].try_into().unwrap();
    let rights_id: [u8; 16] = body[0x160..0x170].try_into().unwrap();
    let title_id = u64::from_be_bytes(rights_id[0..8].try_into().unwrap());
    let (game, update) = match title_id {
        PIKACHU => (Game::Pikachu, false),
        EEVEE => (Game::Eevee, false),
        t if t == PIKACHU | 0x800 => (Game::Pikachu, true),
        t if t == EEVEE | 0x800 => (Game::Eevee, true),
        BRILLIANT_DIAMOND => (Game::BrilliantDiamond, false),
        t if t == BRILLIANT_DIAMOND | 0x800 => (Game::BrilliantDiamond, true),
        SHINING_PEARL => (Game::ShiningPearl, false),
        t if t == SHINING_PEARL | 0x800 => (Game::ShiningPearl, true),
        _ => return Err("This is a Switch game, but not Pokémon: Let's Go, Pikachu!, Let's Go, Eevee!, Brilliant Diamond or Shining Pearl".into()),
    };
    let program = entries
        .iter()
        .filter(|e| e.name.ends_with(".nca") && !e.name.ends_with(".cnmt.nca"))
        .max_by_key(|e| e.size)
        .cloned()
        .ok_or_else(bad_nsp)?;
    let xml = entries.iter().find(|e| e.name.ends_with(".cnmt.xml") && e.size < 1 << 16).and_then(|e| {
        let mut buf = vec![0u8; e.size as usize];
        file.seek(SeekFrom::Start(e.offset)).and_then(|_| file.read_exact(&mut buf)).ok()?;
        xml_version(&String::from_utf8_lossy(&buf))
    });
    let version = xml.or_else(|| name_version(path));
    Ok(Nsp { path: path.into(), game, update, rights_id, title_key, program, version })
}

/// What the keys file looks like (counts only; key values are never kept or shown).
#[derive(Clone, Debug)]
#[allow(dead_code)] // count: shown in tests and logs only
pub struct Keys {
    pub path: PathBuf,
    pub count: usize,
}

pub fn identify_keys(path: &Path) -> Result<Keys, String> {
    let meta = std::fs::metadata(path).map_err(|_| "This file can't be opened.".to_string())?;
    if meta.len() > 1 << 20 {
        return Err("This doesn't look like a keys file (prod.keys).".into());
    }
    let text = std::fs::read_to_string(path).map_err(|_| "This doesn't look like a keys file (prod.keys).".to_string())?;
    let names: Vec<&str> = text
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim(), v.trim()))
        .filter(|(_, v)| !v.is_empty() && v.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|(k, _)| k)
        .collect();
    // Numbered keys only (titlekek_00, master_key_0a...): `titlekek_source` alone doesn't count.
    let has = |prefix: &str| {
        names.iter().any(|k| k.strip_prefix(prefix).is_some_and(|n| n.len() == 2 && n.chars().all(|c| c.is_ascii_hexdigit())))
    };
    if !names.contains(&"header_key") || !has("titlekek_") || !has("master_key_") {
        return Err("This doesn't look like a complete keys file (prod.keys).".into());
    }
    Ok(Keys { path: path.into(), count: names.len() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// A file on a dead drive holds whoever opens it. The window hands every reading of a player's file to another thread (a watched read, or the job's),
    /// so the window's own source calls none of the readers itself.
    #[test]
    fn the_window_opens_no_game_file_on_its_own_thread() {
        let window = include_str!("ui.rs");
        for call in ["identify_rom(", "identify_rom_counted(", "identify_nsp(", "identify_nsp_counted(", "identify_keys(", "identify_keys_counted(",
                     "with_remembered(", "choices::ready", "fingerprint(", "File::open", "fs::read("] {
            assert!(!window.contains(call), "ui.rs reads a player's file on the window's thread: {call}");
        }
    }

    fn temp(dir: &crate::testdir::TestDir, name: &str, bytes: &[u8]) -> PathBuf {
        let path = dir.path().join(name);
        File::create(&path).unwrap().write_all(bytes).unwrap();
        path
    }

    /// A minimal NSP: one ticket and two NCAs, the larger being the Program NCA.
    fn nsp(title_id: u64, key_type: u8) -> Vec<u8> {
        let mut tik = vec![0u8; 0x2C0];
        tik[0..4].copy_from_slice(&0x10004u32.to_le_bytes());
        let data = 4 + 0x13C;
        tik[data + 0x40..data + 0x50].copy_from_slice(&[0xAB; 16]);
        tik[data + 0x141] = key_type;
        tik[data + 0x160..data + 0x168].copy_from_slice(&title_id.to_be_bytes());
        let files: [(&str, Vec<u8>); 3] =
            [("a.tik", tik), ("small.nca", vec![1; 10]), ("big.nca", vec![2; 100])];
        let mut names = Vec::new();
        let mut table = Vec::new();
        let mut offset = 0u64;
        for (name, data) in &files {
            table.extend_from_slice(&offset.to_le_bytes());
            table.extend_from_slice(&(data.len() as u64).to_le_bytes());
            table.extend_from_slice(&(names.len() as u32).to_le_bytes());
            table.extend_from_slice(&0u32.to_le_bytes());
            names.extend_from_slice(name.as_bytes());
            names.push(0);
            offset += data.len() as u64;
        }
        let mut out = b"PFS0".to_vec();
        out.extend_from_slice(&(files.len() as u32).to_le_bytes());
        out.extend_from_slice(&(names.len() as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend(table);
        out.extend(names);
        for (_, data) in files {
            out.extend(data);
        }
        out
    }

    #[test]
    fn recognises_brilliant_diamond_and_its_update() {
        let d = crate::testdir::TestDir::new("files-bd");
        let base = identify_nsp(&temp(&d, "bd.nsp", &nsp(BRILLIANT_DIAMOND, 0))).unwrap();
        assert_eq!((base.game, base.update, base.game.name()), (Game::BrilliantDiamond, false, "Pokémon Brilliant Diamond"));
        let update = identify_nsp(&temp(&d, "bd-upd.nsp", &nsp(BRILLIANT_DIAMOND | 0x800, 0))).unwrap();
        assert_eq!((update.game, update.update), (Game::BrilliantDiamond, true));
    }

    #[test]
    fn recognises_shining_pearl_and_its_update() {
        let d = crate::testdir::TestDir::new("files-sp");
        let base = identify_nsp(&temp(&d, "sp.nsp", &nsp(SHINING_PEARL, 0))).unwrap();
        assert_eq!((base.game, base.update, base.game.name()), (Game::ShiningPearl, false, "Pokémon Shining Pearl"));
        let update = identify_nsp(&temp(&d, "sp-upd.nsp", &nsp(SHINING_PEARL | 0x800, 0))).unwrap();
        assert_eq!((update.game, update.update), (Game::ShiningPearl, true));
        assert!(Game::ShiningPearl.is_bdsp() && Game::BrilliantDiamond.is_bdsp() && !Game::Eevee.is_bdsp());
    }

    #[test]
    fn recognises_lets_go_base_and_update_and_picks_the_program_nca() {
        let d = crate::testdir::TestDir::new("files");
        let base = identify_nsp(&temp(&d, "eevee.nsp", &nsp(EEVEE, 0))).unwrap();
        assert_eq!((base.game, base.update, base.program.name.as_str()), (Game::Eevee, false, "big.nca"));
        assert_eq!(base.title_key, [0xAB; 16]);
        let update = identify_nsp(&temp(&d, "pika-upd.nsp", &nsp(PIKACHU | 0x800, 0))).unwrap();
        assert_eq!((update.game, update.update), (Game::Pikachu, true));
        // Pikachu works the same way and every message names the game that was detected.
        let pikachu = identify_nsp(&temp(&d, "pikachu.nsp", &nsp(PIKACHU, 0))).unwrap();
        assert_eq!(pikachu.describe(), "Pokémon: Let's Go, Pikachu! (game)");
        assert_eq!(base.describe(), "Pokémon: Let's Go, Eevee! (game)");
        assert!(identify_nsp(&temp(&d, "other.nsp", &nsp(0x0100_0000_0000_1000, 0))).is_err());
        assert!(identify_nsp(&temp(&d, "personal.nsp", &nsp(EEVEE, 1))).unwrap_err().contains("personalized"));
        assert!(identify_nsp(&temp(&d, "junk.nsp", b"not an nsp at all")).is_err());
    }

    #[test]
    fn update_version_comes_from_the_file_name_tag_and_is_named() {
        let d = crate::testdir::TestDir::new("files");
        let tagged = identify_nsp(&temp(&d, "Eevee update [0100187003A36800][US][v131072].nsp", &nsp(EEVEE | 0x800, 0))).unwrap();
        assert_eq!(tagged.version, Some(131072));
        assert_eq!(tagged.describe(), "Update 1.0.2 (v131072) for Pokémon: Let's Go, Eevee!");
        assert_eq!(tagged.version_note(), None);
        let older = identify_nsp(&temp(&d, "Eevee update [v65536].nsp", &nsp(EEVEE | 0x800, 0))).unwrap();
        assert_eq!(older.describe(), "Update 1.0.1 (v65536) for Pokémon: Let's Go, Eevee!");
        assert!(older.version_note().unwrap().contains("1.0.2 (v131072)"));
        let unknown = identify_nsp(&temp(&d, "upd.nsp", &nsp(EEVEE | 0x800, 0))).unwrap();
        assert!(unknown.describe().contains("version unknown") && unknown.version_note().is_some());
        assert_eq!(xml_version("<ContentMeta><Version>131072</Version></ContentMeta>"), Some(131072));
    }

    #[test]
    fn recognises_firered_and_explains_other_roms() {
        let d = crate::testdir::TestDir::new("files");
        let mut rom = vec![0u8; 0x200];
        rom[0xAC..0xB0].copy_from_slice(b"BPRE");
        assert!(identify_rom(&temp(&d, "hack.gba", &rom)).unwrap_err().contains("modified"));
        rom[0xAC..0xB0].copy_from_slice(b"BPRJ");
        assert!(identify_rom(&temp(&d, "jp.gba", &rom)).unwrap_err().contains("another region"));
        rom[0xAC..0xB0].copy_from_slice(b"BPGE");
        assert!(identify_rom(&temp(&d, "lg.gba", &rom)).unwrap_err().contains("LeafGreen"));
        assert!(identify_rom(&temp(&d, "x.gba", b"hello")).unwrap_err().contains("isn't"));
    }

    #[test]
    fn keys_file_needs_header_titlekek_and_master_keys() {
        let d = crate::testdir::TestDir::new("files");
        let good = "header_key = 00112233\ntitlekek_00 = aabb\nmaster_key_00 = ccdd\n";
        assert_eq!(identify_keys(&temp(&d, "prod.keys", good.as_bytes())).unwrap().count, 3);
        assert!(identify_keys(&temp(&d, "bad.keys", b"header_key = 00\n")).is_err());
        let sources_only = "header_key = 00112233\ntitlekek_source = aabb\nmaster_key_source = ccdd\n";
        assert!(identify_keys(&temp(&d, "sources.keys", sources_only.as_bytes())).is_err());
        assert!(identify_keys(&temp(&d, "text.keys", b"hello world")).is_err());
    }
}
