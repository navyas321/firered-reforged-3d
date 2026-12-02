//! (`--offline`: the build has filled the registry by the time this runs; if a runner's registry lacks another platform's crates
//! this fails with cargo's own message and the flag goes: then the test needs the network.)
//! The licences of every package in Cargo.lock (the whole lock: the Linux-only and the other platforms' crates count too),
//! against the allow-list in `licences-allowed.txt`. `cargo metadata --format-version 1 --locked` (cargo is already there) lists
//! each package's licence expression; a package whose expression has no way to be met with allowed licences fails the test,
//! and so does a package with no licence at all. A new crate with a licence outside the list is a decision, not an accident:
//! read its terms, then add the identifier to the list with its reason, or take the crate out.
use std::collections::BTreeMap;
use std::process::Command;

const ALLOWED: &str = include_str!("../licences-allowed.txt");

/// The identifiers in the list (the first word of each line that is not a comment).
fn allowed_ids() -> Vec<String> {
    ALLOWED.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(|l| l.split_whitespace().next()).map(str::to_owned).collect()
}

/// An SPDX expression is acceptable when one of its OR alternatives has every one of its AND terms allowed (`A WITH exception`
/// counts as `A`; the old `A/B` form of Cargo's own early crates means OR).
fn acceptable(expr: &str, allowed: &[String]) -> bool {
    let spaced = expr.replace('/', " OR ").replace('(', " ( ").replace(')', " ) ");
    let tokens: Vec<&str> = spaced.split_whitespace().collect();
    let mut at = 0;
    or_expr(&tokens, &mut at, allowed) && at == tokens.len()
}

fn or_expr(t: &[&str], at: &mut usize, allowed: &[String]) -> bool {
    let mut ok = and_expr(t, at, allowed);
    while t.get(*at) == Some(&"OR") {
        *at += 1;
        let next = and_expr(t, at, allowed);
        ok = ok || next;
    }
    ok
}

fn and_expr(t: &[&str], at: &mut usize, allowed: &[String]) -> bool {
    let mut ok = term(t, at, allowed);
    while t.get(*at) == Some(&"AND") {
        *at += 1;
        let next = term(t, at, allowed);
        ok = ok && next;
    }
    ok
}

fn term(t: &[&str], at: &mut usize, allowed: &[String]) -> bool {
    match t.get(*at) {
        Some(&"(") => {
            *at += 1;
            let ok = or_expr(t, at, allowed);
            if t.get(*at) == Some(&")") {
                *at += 1;
            }
            ok
        }
        Some(id) => {
            *at += 1;
            if t.get(*at) == Some(&"WITH") {
                *at += 2;
            }
            allowed.iter().any(|a| a == id)
        }
        None => false,
    }
}

#[test]
fn the_expression_rule_reads_or_and_with_and_parentheses() {
    let allowed: Vec<String> = ["MIT", "Apache-2.0", "Zlib"].iter().map(|s| s.to_string()).collect();
    assert!(acceptable("MIT OR Apache-2.0", &allowed));
    assert!(acceptable("MIT/Apache-2.0", &allowed));
    assert!(acceptable("Apache-2.0 OR GPL-2.0-only", &allowed), "one alternative is enough");
    assert!(acceptable("Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT", &allowed));
    assert!(acceptable("Zlib AND (MIT OR Apache-2.0)", &allowed));
    assert!(!acceptable("GPL-3.0-only", &allowed));
    assert!(!acceptable("MIT AND GPL-3.0-only", &allowed), "every AND term is needed");
    assert!(!acceptable("(MIT OR Apache-2.0) AND Unicode-3.0", &allowed));
    assert!(!acceptable("", &allowed));
}

#[test]
fn every_package_in_the_lock_has_an_allowed_licence() {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let out = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--locked", "--offline"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo metadata runs");
    assert!(out.status.success(), "cargo metadata: {}", String::from_utf8_lossy(&out.stderr));
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).expect("cargo metadata prints JSON");
    let allowed = allowed_ids();
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    let mut bad = Vec::new();
    for p in meta["packages"].as_array().expect("packages") {
        // The project's own crates (no registry or git source) are covered by LICENSING.md, not by this list.
        if p["source"].is_null() {
            continue;
        }
        let name = format!("{} {}", p["name"].as_str().unwrap_or("?"), p["version"].as_str().unwrap_or("?"));
        match p["license"].as_str() {
            Some(expr) => {
                *found.entry(expr.to_string()).or_default() += 1;
                if !acceptable(expr, &allowed) {
                    bad.push(format!("{name}: {expr}"));
                }
            }
            None => bad.push(format!("{name}: no licence in its manifest")),
        }
    }
    println!("licences found over the whole lock ({} kinds of expression):", found.len());
    for (expr, n) in &found {
        println!("  {n:4}  {expr}");
    }
    assert!(bad.is_empty(), "packages whose licence is not in rust-prototype/licences-allowed.txt:\n{}", bad.join("\n"));
}
