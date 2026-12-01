//! 0.11.0 W-1, rule WS-2 (one list, one reader): nothing outside the battle director reads an HP number or the words
//! of a line of the log to guess what happened. The two places that did (`battle_cue` in models.rs, the stage's shake
//! in battle_stage.rs) are gone, and none of their kind is allowed back. A search, as scripts_clean.rs does.

use std::fs;

/// The presentation's files: what the stage, the models and the screens draw. The rules (battle.rs, engine.rs), the
/// field's own battle bookkeeping and the director itself are not in it, and neither are the smokes (they only read
/// what the game showed).
const PRESENTATION: &[&str] = &["models.rs", "battle_stage.rs", "battle_screen.rs", "presentation.rs", "music.rs", "ui_parts.rs"];

#[test]
fn nothing_outside_the_director_guesses_a_reaction_from_hp_or_text() {
    let mut found = Vec::new();
    for name in PRESENTATION {
        let path = format!("src/{name}");
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        // Tests inside a file are not the game's reactions.
        let code = text.split("mod tests {").next().unwrap_or(&text);
        for (n, line) in code.lines().enumerate() {
            let t = line.trim_start();
            if t.starts_with("//") {
                continue;
            }
            // The old guesses by name, and each way they read: a battler's HP before and after, the "used" lines, a line's
            // words ("fainted", "used", "Gotcha").
            for bad in [
                "battle_cue", "last_hp", "HIT_AFTER_SECS", "React::", "battle.used", "battle.battle.used", ".used.len()", "next_used", "state.hp",
                "contains(\"fainted\")", "contains(\"used\")", "starts_with(\"Gotcha", "catch_shakes", "log.get(", "battle.log.iter", "battle.battle.log",
            ] {
                if t.contains(bad) {
                    found.push(format!("{path}:{}: {bad}: {}", n + 1, t.trim_end()));
                }
            }
            // An HP number compared to another in the stage, the models or the music: `mons[..].hp <`, `hp.0 <` and the
            // like. (The battle box reads `hp` to draw a number and a bar; it does not compare it.)
            let compares = [".hp <", ".hp >", ".hp ==", ".hp !=", "hp.0 <", "hp.1 <", "hp[0] <", "hp[1] <"].iter().any(|c| t.contains(c));
            if compares && *name != "battle_screen.rs" && *name != "ui_parts.rs" {
                found.push(format!("{path}:{}: an HP compared: {}", n + 1, t.trim_end()));
            }
        }
    }
    assert!(found.is_empty(), "a reaction is guessed from numbers or text outside the director:\n{}", found.join("\n"));
}

/// The director plays the engine's event list: it names the types it reads, and no longer reads the log by line.
#[test]
fn the_director_reads_the_event_list_not_the_log() {
    let text = fs::read_to_string("src/battle_director.rs").unwrap();
    let code = text.split("mod tests {").next().unwrap();
    assert!(code.contains("show_events()") && code.contains("ShowEvent"), "the director reads the events");
    assert!(!code.contains("battle.log.len()"), "the director no longer counts lines of the log");
    assert!(!code.contains("catch_beats") && !code.contains("turn_beats_with"), "the old line-reading beats are gone");
}
