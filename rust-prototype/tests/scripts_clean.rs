//! Every PowerShell script in the repository holds no control byte but tab, CR and LF (#104's read). A stray byte
//! is usually an escape eaten on the way into a file ("\b" became a backspace in Setup's test, so the test looked
//! for a file name that cannot exist); Windows PowerShell 5.1 then reads the script without any error.

#[test]
fn no_powershell_script_holds_a_control_byte() {
    let out = std::process::Command::new("git")
        .args(["-C", "..", "ls-files", "-z", "--", "*.ps1"])
        .output()
        .expect("git lists the repository's files");
    assert!(out.status.success(), "git ls-files failed");
    let files: Vec<String> = out.stdout.split(|&b| b == 0).filter(|f| !f.is_empty()).map(|f| String::from_utf8_lossy(f).into_owned()).collect();
    assert!(files.iter().any(|f| f.ends_with("test-setup.ps1")), "the listing holds Setup's test: {files:?}");
    let mut found = Vec::new();
    for f in &files {
        let bytes = std::fs::read(std::path::Path::new("..").join(f)).unwrap_or_default();
        for (line, text) in bytes.split(|&b| b == b'\n').enumerate() {
            if let Some(&b) = text.iter().find(|&&b| b < 0x20 && b != b'\t' && b != b'\r') {
                found.push(format!("{f}:{}: byte 0x{b:02x}", line + 1));
            }
        }
    }
    assert!(found.is_empty(), "control bytes in PowerShell scripts: {found:?}");
}
