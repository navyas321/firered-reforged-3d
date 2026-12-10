//! No test stays switched off: a test in `src` marked `#[ignore` must say `slow:` in its reason (it then runs in the slow job);
//! any other ignored test is either made to pass or deleted (0.18.2).
use std::path::Path;

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn an_ignored_test_says_slow() {
    let mut files = Vec::new();
    // The game's code is in src and in the shared package app-base/src (crate split step 2).
    for dir in ["src", "app-base/src"] {
        rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join(dir), &mut files);
    }
    assert!(!files.is_empty());
    let mut bad = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for (n, line) in text.lines().enumerate() {
            if line.contains("#[ignore") && !line.contains("slow:") {
                bad.push(format!("{}:{}: {}", file.display(), n + 1, line.trim()));
            }
        }
    }
    assert!(bad.is_empty(), "an ignored test must have a reason that says `slow:` (or be made to pass, or deleted):\n{}", bad.join("\n"));
}

/// The slow job runs exactly the ignored tests (0.18.2): every `#[ignore = "slow: ..."]` test in `src` is listed in `slow-tests.txt`
/// (which `tools/run-slow-tests.ps1` runs in the nightly job), and every listed test is one. No ignored test escapes both rules.
#[test]
fn the_slow_job_runs_every_slow_test_and_nothing_else() {
    let mut files = Vec::new();
    // The game's code is in src and in the shared package app-base/src (crate split step 2).
    for dir in ["src", "app-base/src"] {
        rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join(dir), &mut files);
    }
    let mut ignored = std::collections::BTreeSet::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        for (n, line) in lines.iter().enumerate() {
            if line.contains("#[ignore") {
                // The test's name: the first `fn name(` after the attribute.
                let name = lines[n..].iter().find_map(|l| l.trim_start().strip_prefix("fn ").or_else(|| l.split(" fn ").nth(1)).map(|r| r.split('(').next().unwrap().trim().to_string()));
                ignored.insert(name.unwrap_or_else(|| panic!("{}:{}: no fn after #[ignore", file.display(), n + 1)));
            }
        }
    }
    let listed_text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("slow-tests.txt")).unwrap();
    let mut listed = std::collections::BTreeSet::new();
    for line in listed_text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut parts = line.split_whitespace();
        let crate_ = parts.next().unwrap();
        let path = parts.next().unwrap_or_else(|| panic!("slow-tests.txt: `{line}` has no test name"));
        assert!(["lib", "bin"].contains(&crate_), "slow-tests.txt: `{line}` must start with lib or bin");
        listed.insert(path.rsplit("::").next().unwrap().to_string());
    }
    assert_eq!(ignored, listed, "the ignored tests in src (left) and the tests slow-tests.txt runs in the slow job (right) must be the same");
}
