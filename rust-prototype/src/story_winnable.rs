//! "Can this team win" (D-1154): for each leg P02 to P15, the team the leg's made start holds fights, in the battle code alone (no window, no
//! director, no keys: `field_screen::headless_trainer_fight`), every trainer of the maps the leg's beats walk that the start has not beaten,
//! pressing the move the story smoke's walker would press (`story_smoke::best_move`). A team that loses names the leg, the trainer and who beat it.
//! The team is made whole before each fight (the walker heals at a Center between fights), so a loss is a team that cannot win, not one worn down.
#[cfg(test)]
mod tests {
    use super::super::persistence::Session;
    use super::super::story_route::route;
    use super::super::story_smoke::{chain, Act};
    use firered_native_prototype::{actors, field, intro::Intro, Game, World};

    /// The maps an act walks to or stands on (the maps a trainer can meet the player on).
    fn map_of(act: &Act) -> Option<&'static str> {
        match act {
            Act::Go(m, _) | Act::Sprint(m, _) | Act::Sail(m, _) | Act::Talk(m, _) | Act::Meet(m, _) | Act::Clear(m, _) | Act::Push(m) => Some(m),
            Act::Unlock(_, _, m, _) => Some(m),
            _ => None,
        }
    }

    /// Every trainer a script's labelled stretch fights (the `trainerbattle` commands in the bytes from the label to the next label: a mode
    /// FireRed has, and a trainer the game has), not only a first command a spotting trainer starts with.
    fn trainers_of(scripts: &field::Data, session: &Session, label: &str) -> Vec<u16> {
        let Ok(start) = scripts.label(label) else { return Vec::new() };
        let end = scripts.labels.values().copied().filter(|a| *a > start).min().unwrap_or(scripts.bytes.len() as u32);
        let mut found = Vec::new();
        for p in start as usize..(end as usize).min(scripts.bytes.len()).saturating_sub(4) {
            let is_battle = scripts.handlers.get(scripts.bytes[p] as usize).is_some_and(|h| h.strip_prefix("ScrCmd_").unwrap_or(h) == "trainerbattle");
            let mode = scripts.bytes[p + 1];
            let t = u16::from(scripts.bytes[p + 2]) | (u16::from(scripts.bytes[p + 3]) << 8);
            if is_battle && mode <= 9 && session.data.trainers.contains_key(&t.to_string()) && !found.contains(&t) {
                found.push(t);
            }
        }
        found
    }

    #[test]
    fn every_leg_s_team_beats_the_trainers_on_its_way() {
        let (world, intro) = (World::load(&firered_native_prototype::game_data("world.json")).unwrap(), Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap());
        let file = route();
        let chain = chain();
        let names: Vec<&str> = chain.iter().map(|b| b.name).collect();
        let spans = file.spans(&names).unwrap_or_else(|e| panic!("{e}"));
        let (actor_data, scripts) = (actors::Data::source(), field::Data::source());
        let dir = std::env::temp_dir().join(format!("fr3d-winnable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (mut lost, mut report, mut fights) = (Vec::new(), Vec::new(), Vec::<String>::new());
        for span in &spans {
            let leg = &file.legs[span.leg];
            let n: u32 = match leg.id.strip_prefix('P').and_then(|d| d.parse().ok()) {
                Some(n) if (2..=15).contains(&n) => n,
                _ => continue,
            };
            let _ = n;
            // The leg's made start: the seed of the leg's id over the fast team, as the play test makes it.
            let out = dir.join(format!("{}.json", leg.id));
            let spec = format!("{}/playtest-route.json#{}", firered_native_prototype::PROJECT_ROOT, leg.id);
            let args: Vec<String> = ["--make-state", spec.as_str(), "--out", out.to_str().unwrap(), "--team", "fast"].iter().map(|s| s.to_string()).collect();
            assert_eq!(super::super::state_maker::run(&args, &world, &intro), Some(0), "{}: the state could not be made", leg.id);
            let mut game = Game::new(&world, "pallet");
            let mut session = Session::open(out.clone(), true, &mut game, &world);
            assert!(session.error.is_empty(), "{}: {}", leg.id, session.error);
            // The trainers of the maps the leg's beats go to, in the order the beats name them, once each, not yet beaten and not hidden.
            let mut maps: Vec<&str> = Vec::new();
            for beat in &chain[span.first..=span.last] {
                for m in beat.acts.iter().filter_map(map_of) {
                    if !maps.contains(&m) {
                        maps.push(m);
                    }
                }
            }
            let mut trainers: Vec<(u16, String)> = Vec::new();
            for map in &maps {
                let Some(m) = actor_data.maps.get(*map) else { continue };
                // The scripts a map's people and its coordinate triggers run (a scene's Rockets fight from a coord event's script:
                // trainerbattle_no_intro, not the first command), each one's whole labelled stretch scanned for every `trainerbattle`.
                let mut labels: Vec<&str> = Vec::new();
                for o in &m.objects {
                    if o.flag == 0 || !session.state.events.flag_get(o.flag) {
                        labels.push(o.script.as_str());
                    }
                }
                for c in &m.coords {
                    if c.variable == 0 || session.state.events.var_get(c.variable).is_ok_and(|v| v == c.value) {
                        labels.push(c.script.as_str());
                    }
                }
                for label in labels {
                    for t in trainers_of(&scripts, &session, label) {
                        if session.state.events.flag_get(0x500 + t) || trainers.iter().any(|(x, _)| *x == t) {
                            continue;
                        }
                        trainers.push((t, (*map).to_string()));
                    }
                }
            }
            let team = session.state.party.clone();
            let mut won = 0;
            for (t, map) in &trainers {
                session.state.party = team.clone();
                let key = session.data.trainers.get(&t.to_string()).map_or_else(|| format!("#{t}"), |x| x.key.clone());
                match super::super::field_screen::headless_trainer_fight(&mut session, *t) {
                    Ok(f) if f.won => {
                        won += 1;
                        fights.push(format!("{} {key} on {map}: WON", leg.id));
                    }
                    Ok(f) => {
                        lost.push(format!("{}: {key} on {map}: {}", leg.id, f.why));
                        fights.push(format!("{} {key} on {map}: LOST ({})", leg.id, f.why));
                    }
                    Err(e) => {
                        lost.push(format!("{}: {key} on {map}: the battle could not start: {e}", leg.id));
                        fights.push(format!("{} {key} on {map}: COULD NOT START ({e})", leg.id));
                    }
                }
            }
            let lead = team.first().map_or(0, |m| m.level);
            report.push(format!("{} lead L{lead}: {won} of {} fights won on {} maps", leg.id, trainers.len(), maps.len()));
        }
        let _ = std::fs::remove_dir_all(&dir);
        println!("{}", report.join("\n"));
        // The verdict goes to a file as well, since a passing test prints nothing: one line per leg, then every forced fight with its result.
        // FR3D_WINNABLE_REPORT names the file; without it the file is fr3d-winnable-report.txt in the temp folder.
        let verdict = if lost.is_empty() { "VERDICT: every leg's team wins every fight on its way" } else { "VERDICT: a team loses a fight on its leg" };
        let path = std::env::var_os("FR3D_WINNABLE_REPORT").map_or_else(|| std::env::temp_dir().join("fr3d-winnable-report.txt"), std::path::PathBuf::from);
        std::fs::write(&path, format!("{}\n\n{}\n\n{verdict}\n", report.join("\n"), fights.join("\n"))).unwrap_or_else(|e| panic!("the report {} could not be written: {e}", path.display()));
        assert!(lost.is_empty(), "teams that lose a fight on their leg:\n{}\n{}", lost.join("\n"), report.join("\n"));
    }
}
