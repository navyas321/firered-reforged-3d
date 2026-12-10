//! The owner's rule of 12-07 (design/CLOSED-FOR-NOW-GONE-2026-12-07.md): no player ever sees "Sorry, this is closed for now."
//! Every place that line stood in for is built or answered as FireRed answers when the thing is absent, and the list
//! (`own_words::CLOSED_FOR_NOW`) and its line are deleted. This test keeps them deleted: no line of the game's code, outside a `//` comment line,
//! holds the words, and neither the list's name (`CLOSED_FOR_NOW`), its line's name (`CLOSED_FOR_NOW_LINE`) nor `closed_line(` is back.

use std::path::Path;

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    // Every entry is read or the test stops naming it: a folder skipped would hide its files.
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display())) {
        let entry = entry.unwrap_or_else(|e| panic!("cannot read an entry of {}: {e}", dir.display()));
        let path = entry.path();
        let kind = entry.file_type().unwrap_or_else(|e| panic!("cannot tell what {} is: {e}", path.display()));
        if kind.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_line_of_the_game_says_closed_for_now() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src = root.join("src");
    let mut files = Vec::new();
    // The game's code is in src and in the shared package app-base/src (crate split step 2 moves modules there).
    rust_files(&src, &mut files);
    rust_files(&root.join("app-base/src"), &mut files);
    // The walk reached the game's two crates (the library and the game): a wrong folder would read nothing and pass.
    for root in ["lib.rs", "main.rs"] {
        assert!(files.iter().any(|f| f.strip_prefix(&src).is_ok_and(|r| r == Path::new(root))), "src/{root} was not read");
    }
    let mut found = Vec::new();
    for file in files {
        for (n, line) in std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("cannot read {}: {e}", file.display())).lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            let lower = line.to_lowercase();
            if lower.contains("closed for now") || lower.contains("closed_for_now") || lower.contains("closed_line(") {
                found.push(format!("{}:{}: {}", file.strip_prefix(root).unwrap().display(), n + 1, code));
            }
        }
    }
    assert!(found.is_empty(), "the closed-for-now list or its line is back:\n{}", found.join("\n"));
}
