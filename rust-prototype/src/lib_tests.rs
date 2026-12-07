//! `mod tests` of `lib.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
    use super::*;
    #[test]
    fn money_is_the_sign_and_the_grouped_number() {
        assert_eq!(thousands(1240), "1,240");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000_000), "1,000,000");
        assert_eq!((money(0), money(3608), money(999_999)), ("\u{e000}0".to_string(), "\u{e000}3,608".to_string(), "\u{e000}999,999".to_string()));
        // FireRed's character in a data text, a JSON escape or the character, is the sign; nothing else changes.
        assert_eq!(made("It cost \\u00a5500! \u{a5}1,000 \\u00e9"), "It cost \\ue000500! \u{e000}1,000 \\u00e9");
    }
    fn world() -> World {
        World::load(std::path::Path::new("data/world.json")).unwrap()
    }
    /// S-2, setmetatile: the cell's metatile and collision change, its elevation stays; outside the map, nothing.
    #[test]
    fn set_metatile_changes_the_cell_and_keeps_its_elevation() {
        let mut w = world();
        let m = w.maps.iter_mut().find(|m| m.id == "viridian_mart").unwrap();
        let p = Cell(1, 3);
        let before = m.cell(p);
        m.set_metatile(p, 0x2a5, true);
        assert_eq!((m.cell(p) & 0xf000, m.cell(p) & 0x3ff), (before & 0xf000, 0x2a5));
        assert!(!m.terrain_walkable(p));
        m.set_metatile(p, 0x2a5, false);
        assert!(m.terrain_walkable(p));
        m.set_metatile(Cell(-1, 99), 1, true);
    }
    /// 0.19.0 (Seafoam): every second layout carries FireRed's own LAYOUT_ number (the importer's `id`), `set_layout` swaps the cells by
    /// it and refuses a number the map has no layout for; the Seafoam 1F's two holes are fall warps (MB_FALL_WARP).
    #[test]
    fn second_layouts_swap_by_their_number_and_the_seafoam_holes_are_fall_warps() {
        let mut w = world();
        let with: Vec<usize> = (0..w.maps.len()).filter(|&i| !w.maps[i].alt_layouts.is_empty()).collect();
        assert!(!with.is_empty(), "the Seafoam Islands' stopped currents are second layouts");
        for i in with {
            let m = &mut w.maps[i];
            assert!(m.alt_layouts.iter().all(|a| a.id != 0), "{}: a second layout without its number (import the world again)", m.id);
            let alt = m.alt_layouts[0].clone();
            assert!(m.set_layout(alt.id), "{}", m.id);
            assert_eq!((&m.cells, &m.behaviors), (&alt.cells, &alt.behaviors), "{}", m.id);
            assert!(!m.set_layout(0), "{}: no layout is number 0", m.id);
        }
        let one = w.maps.iter().find(|m| m.id == "seafoam_islands_1f").unwrap();
        for hole in [Cell(21, 8), Cell(30, 8)] {
            assert_eq!(one.behavior(hole), MB_FALL_WARP, "{hole:?}");
        }
    }
    /// S-1 (BL-3017; SO-1, SO-7): world.json keeps every object with its flag; Free play places only those without
    /// one, exactly the ones it placed before; the script runner's objects are the world's, by local id.
    #[test]
    fn free_play_places_only_objects_without_a_flag() {
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("data/world.json").unwrap()).unwrap();
        let w = world();
        let runner = crate::actors::Data::source();
        let mut flagged = 0;
        for (m, r) in w.maps.iter().zip(raw["maps"].as_array().unwrap()) {
            let all = r["npcs"].as_array().unwrap();
            let id = |n: &serde_json::Value| n["local_id"].as_u64().unwrap();
            let free: Vec<u64> = all.iter().filter(|n| n["flag"] == "0").map(id).collect();
            assert_eq!(m.npcs.iter().map(|n| u64::from(n.local_id)).collect::<Vec<_>>(), free, "{}", m.id);
            flagged += all.len() - free.len();
            // (FireRed's objects: the game's own people, which have conditions of their own, are not in the world's file.)
            let ids: Vec<u64> = runner.maps[&m.id].objects.iter().filter(|o| o.when.is_empty()).map(|o| u64::from(o.local_id)).collect();
            assert_eq!(ids, all.iter().map(id).collect::<Vec<_>>(), "{}", m.id);
        }
        assert!(flagged > 100, "{flagged}");
    }
    /// BattleSetup_GetTerrainId (design BATTLE-B0 section 1): the tile first (tall grass, sand or shallow water),
    /// then the map's type (a cave is CAVE whatever its floor, its water POND; indoor is BUILDING), then deep water
    /// WATER, other surfable water POND, a mountain top MOUNTAIN, else PLAIN. An import without map types reads
    /// indoor maps as BUILDING and the rest as routes.
    #[test]
    fn battle_ground_follows_firered() {
        let mut m = Map::test_grid(4, 1, |_| false);
        let at = |m: &mut Map, behavior: u16, map_type: &str| {
            m.behaviors[0] = behavior;
            m.map_type = map_type.into();
            m.battle_ground(Cell(0, 0))
        };
        assert_eq!(at(&mut m, 0x02, "MAP_TYPE_ROUTE"), ground::GRASS);
        assert_eq!(at(&mut m, 0x02, "MAP_TYPE_UNDERGROUND"), ground::GRASS);
        assert_eq!(at(&mut m, 0x21, "MAP_TYPE_CITY"), ground::SAND);
        assert_eq!(at(&mut m, 0x17, "MAP_TYPE_ROUTE"), ground::SAND);
        assert_eq!(at(&mut m, 0x00, "MAP_TYPE_UNDERGROUND"), ground::CAVE);
        assert_eq!(at(&mut m, 0x12, "MAP_TYPE_UNDERGROUND"), ground::POND);
        assert_eq!(at(&mut m, 0x0B, "MAP_TYPE_UNDERGROUND"), ground::BUILDING);
        assert_eq!(at(&mut m, 0x12, "MAP_TYPE_INDOOR"), ground::BUILDING);
        assert_eq!(at(&mut m, 0x12, "MAP_TYPE_ROUTE"), ground::WATER);
        assert_eq!(at(&mut m, 0x15, "MAP_TYPE_TOWN"), ground::WATER);
        assert_eq!(at(&mut m, 0x10, "MAP_TYPE_ROUTE"), ground::POND);
        assert_eq!(at(&mut m, 0x0C, "MAP_TYPE_ROUTE"), ground::MOUNTAIN);
        assert_eq!(at(&mut m, 0x00, "MAP_TYPE_TOWN"), ground::PLAIN);
        // An older import: no map type.
        m.indoor = true;
        assert_eq!(at(&mut m, 0x00, ""), ground::BUILDING);
        m.indoor = false;
        assert_eq!(at(&mut m, 0x00, ""), ground::PLAIN);
    }
    /// The ways-through audit, data part (BL-2859 section 6, step W1): every one of FireRed's ways through
    /// on all 180 maps leads to a map that exists, onto a tile in it where the player can stand (after the
    /// door-threshold step `arrive` takes), and, where FireRed has a way back, it is there. A way through
    /// indoors has its marker (the test below, BL-3015). 591 ways through today.
    #[test]
    fn every_way_through_leads_somewhere_you_can_stand() {
        let w = world();
        let ids: std::collections::HashSet<&str> = w.maps.iter().map(|m| m.id.as_str()).collect();
        let (mut ways, mut one_way, mut problems) = (0, Vec::new(), Vec::new());
        for m in &w.maps {
            for warp in &m.warps {
                ways += 1;
                let here = format!("{} {:?} -> {} {:?}", m.id, warp.at, warp.map, warp.to);
                if !ids.contains(warp.map.as_str()) {
                    problems.push(format!("{here}: no such map"));
                    continue;
                }
                // Where `arrive` puts the player: the arrival tile, or one step off a door threshold.
                let mut g = Game::new(&w, &m.id);
                g.position = warp.at;
                g.arrive(&w);
                let dest = w.map(&g.map);
                if !dest.in_bounds(g.position) {
                    problems.push(format!("{here}: arrives outside the map at {:?}", g.position));
                } else if !dest.terrain_walkable(g.position) && !dest.warps.iter().any(|x| x.at == g.position) {
                    problems.push(format!("{here}: arrives on a tile nobody can stand on, {:?}", g.position));
                }
                if !dest.warps.iter().any(|x| x.map == m.id) {
                    one_way.push(here);
                }
            }
        }
        assert!(problems.is_empty(), "{} of {ways} ways through:
{}", problems.len(), problems.join("
"));
        eprintln!("audit: {ways} ways through, {} one-way: {one_way:?}", one_way.len());
        assert!(ways > 400, "{ways} ways through");
        // The only ways through with no way back in the data are into the elevators (Celadon's store, the Rocket Hideout, Silph Co.,
        // the Trainer Tower): FireRed picks their way out by floor while the game runs; the Lost Cave's rooms, a maze whose warps lead
        // on to rooms that do not lead back; and the holes of the Dotted Hole's B2F to B4F, which land on its 1F's ladder. Any other
        // is a way back gone missing.
        let lost: Vec<&String> = one_way
            .iter()
            .filter(|w| !w.contains("_elevator ") && !w.starts_with("lost_cave_") && !(w.starts_with("dotted_hole_b") && w.contains("-> dotted_hole_1f ")))
            .collect();
        assert!(lost.is_empty(), "no way back:
{lost:?}");
    }

    /// BL-3015: every way through inside a building has a marker of its kind; none outdoors.
    #[test]
    fn every_indoor_way_through_has_a_marker() {
        let w = world();
        let mut ways = 0;
        for m in w.maps.iter().filter(|m| m.indoor) {
            let marks = markers(m);
            assert_eq!(marks.len(), m.warps.len(), "{}", m.id);
            for (warp, (at, _)) in m.warps.iter().zip(&marks) {
                assert_eq!(warp.at, *at, "{}", m.id);
            }
            ways += marks.len();
        }
        assert!(ways > 300, "{ways} indoor ways through");
        let at = |map: &str, c: Cell| markers(w.map(map)).into_iter().find(|(a, _)| *a == c).map(|(_, m)| m);
        // Red's house: both halves of the front mat point out (south); the stairs go up, and down again.
        assert_eq!(at("home", Cell(4, 8)), Some(Marker::Exit(Cell(0, 1))));
        assert_eq!(at("home", Cell(5, 8)), Some(Marker::Exit(Cell(0, 1))));
        assert_eq!(at("home", Cell(10, 2)), Some(Marker::Stairs { up: true }));
        assert_eq!(at("bedroom", Cell(10, 2)), Some(Marker::Stairs { up: false }));
        // A gate's side exits point east and west.
        assert_eq!(at("route11_gate_1f", Cell(11, 6)), Some(Marker::Exit(Cell(1, 0))));
        assert_eq!(at("route11_gate_1f", Cell(1, 6)), Some(Marker::Exit(Cell(-1, 0))));
        assert!(markers(w.map("pallet")).is_empty(), "outdoors: doors are on the buildings");
    }

    /// BL-3056 (V-2a): every way out of every room has exactly one doormat: each warp cell is under one mat,
    /// a wide exit is one mat reaching the wall, and stairs get their own.
    #[test]
    fn every_way_out_has_exactly_one_mat() {
        let w = world();
        let (mut ways, mut wide) = (0, 0);
        for m in w.maps.iter().filter(|m| m.indoor) {
            let mats = mats(m);
            for warp in &m.warps {
                let under = mats.iter().filter(|mat| mat.cells.contains(&warp.at)).count();
                assert_eq!(under, 1, "{} {:?}: under {under} mats", m.id, warp.at);
            }
            let cells: usize = mats.iter().map(|mat| mat.cells.len()).sum();
            assert_eq!(cells, m.warps.len(), "{}: a cell twice", m.id);
            ways += mats.len();
            wide += mats.iter().filter(|mat| mat.cells.len() > 1).count();
        }
        assert!(ways > 250 && wide > 50, "{ways} mats, {wide} wide");
        let home = mats(w.map("home"));
        let front = home.iter().find(|mat| mat.cells.contains(&Cell(4, 8))).unwrap();
        assert_eq!((front.cells.len(), front.out), (2, Some(Cell(0, 1))), "Red's house: one mat across the door, reaching south");
        assert!(front.cells.contains(&Cell(5, 8)));
        let stairs = home.iter().find(|mat| mat.cells.contains(&Cell(10, 2))).unwrap();
        assert_eq!((stairs.cells.len(), stairs.out), (1, None), "the stairs: a mat of their own");
        assert!(mats(w.map("pallet")).is_empty());
    }
    // BL-2861 T6 (D-41): services go by what the person is, and the person behind a counter is talked
    // to across it, with the story scripts off.
    /// A on any person runs that person's own script: the one step from the press to the script's label, for every person of every map
    /// that has a script and is no service (a nurse, Mom, a clerk have their own tests above). Nothing is named: the lesson of Viridian's old
    /// man, a gym guide and every other person's script are started by this one rule (`Game::interact_at`).
    #[test]
    fn a_on_a_person_runs_that_person_s_own_script() {
        let w = world();
        let mut checked = 0;
        for m in &w.maps {
            for n in m.npcs.iter().filter(|n| !n.script.is_empty() && m.service(n).is_none() && n.graphics != "OBJ_EVENT_GFX_MOM") {
                // The first person at a cell answers; two at one cell are not a case for this rule.
                if m.npcs.iter().filter(|o| o.at == n.at).count() != 1 {
                    continue;
                }
                let mut g = Game::new(&w, &m.id);
                g.field_scripts = true;
                g.interact_at(&w, n.at);
                assert_eq!(g.pending_script.as_ref().map(|s| s.0.as_str()), Some(n.script.as_str()), "{} {}", m.name, n.name);
                checked += 1;
            }
        }
        assert!(checked > 100, "{checked} people checked");
    }

    #[test]
    fn nurses_mom_and_shop_clerks_serve_and_are_reached_across_counters() {
        let w = world();
        let find = |map: &str, gfx: &str| {
            let m = w.map(map);
            (m, m.npcs.iter().find(|n| n.graphics == gfx).unwrap_or_else(|| panic!("{map} {gfx}")))
        };
        let (m, n) = find("viridian_center", "OBJ_EVENT_GFX_NURSE");
        assert_eq!(m.service(n), Some(Service::Heal));
        let (m, n) = find("home", "OBJ_EVENT_GFX_MOM");
        assert_eq!(m.service(n), Some(Service::Heal));
        let mut g = Game::new(&w, "home");
        g.position = n.at.offset(Cell(0, 1));
        g.facing = Cell(0, -1);
        g.interact(&w);
        assert_eq!(g.pending_script.as_ref().map(|s| s.0.as_str()), Some("PalletTown_PlayersHouse_1F_EventScript_MomHeal"));
        for map in ["viridian_mart", "pewter_mart", "cerulean_mart", "celadon_dept_store_2f"] {
            let (m, n) = find(map, "OBJ_EVENT_GFX_CLERK");
            assert_eq!(m.service(n), Some(Service::Balls), "{map}");
        }
        // Route 1's clerk hands a Potion out in the open: no counter, no service.
        let m = w.map("route1");
        let n = m.npcs.iter().find(|n| n.script == "Route1_EventScript_MartClerk").unwrap();
        assert_eq!(m.service(n), None);
        // Shoppers in a Mart are not clerks.
        let m = w.map("viridian_mart");
        assert!(m.npcs.iter().filter(|n| n.graphics != "OBJ_EVENT_GFX_CLERK").all(|n| m.service(n).is_none()));
        // Facing the counter: the nurse behind it runs her script, the clerk tops up.
        let mut g = Game::new(&w, "viridian_center");
        g.position = Cell(7, 4);
        g.facing = Cell(0, -1);
        g.interact(&w);
        assert_eq!(g.pending_script.as_ref().map(|s| s.0.as_str()), Some("ViridianCity_PokemonCenter_1F_EventScript_Nurse"));
        let mut g = Game::new(&w, "viridian_mart");
        g.position = Cell(4, 3);
        g.facing = Cell(-1, 0);
        g.interact(&w);
        assert_eq!(g.pending_clerk.as_deref(), Some("Clerk"));
        assert!(g.dialogue.is_none() && g.pending_script.is_none());
        // Facing a Pokemon Center's PC boots it up (BL-3011); facing a wall does not.
        let mut g = Game::new(&w, "viridian_center");
        g.position = Cell(11, 2);
        g.facing = Cell(0, -1);
        g.interact(&w);
        assert!(g.pending_pc && g.dialogue.is_none());
        // With the story's scripts, A on it starts FireRed's EventScript_PC instead.
        let mut g = Game::new(&w, "viridian_center");
        (g.position, g.facing, g.field_scripts) = (Cell(11, 2), Cell(0, -1), true);
        g.interact(&w);
        assert_eq!(g.pending_script.as_ref().map(|s| s.0.as_str()), Some("EventScript_PC"));
        assert!(!g.pending_pc);
        let mut g = Game::new(&w, "viridian_center");
        g.position = Cell(9, 2);
        g.facing = Cell(0, -1);
        g.interact(&w);
        assert!(!g.pending_pc);
    }
    // BL-2926: every whiteout wakes the player on a walkable tile of a map the game has; the list is
    // the decompilation's 20 heal locations, and anything unknown (or not imported yet) is home.
    #[test]
    fn whiteout_always_wakes_somewhere_walkable() {
        let w = world();
        assert_eq!(w.respawns.len(), 20);
        assert_eq!(w.respawns[0].map.as_deref(), Some("home"));
        for index in 0..=25u16 {
            let (map, cell) = w.respawn(index);
            assert!(w.map(&map).walkable(cell), "respawn {index}: {map} {cell:?}");
        }
        assert_eq!(w.respawn(2), ("viridian_center".into(), Cell(7, 4)));
        assert_eq!(w.respawn(8), ("fuchsia_center".into(), Cell(7, 4)), "Fuchsia was missing from the old list");
        assert_eq!(w.respawn(99).0, "home");
    }
    fn complete(g: &mut Game, w: &World, d: Cell, run: bool) {
        g.facing = d;
        g.tick(
            w,
            Input {
                direction: Some(d),
                run,
                interact: false,
            },
        );
        for _ in 0..40 {
            if !g.busy() {
                break;
            }
            g.tick(w, Input::default());
        }
    }
    #[test]
    fn dimensions_and_doors() {
        let w = world();
        assert_eq!(
            (w.map("pallet").width(), w.map("pallet").height()),
            (24, 20)
        );
        assert_eq!(
            (w.map("route1").width(), w.map("route1").height()),
            (24, 40)
        );
        assert_eq!(w.map("pallet").warps[0].at, Cell(6, 7));
        assert_eq!(w.map("home").width(), 13);
    }
    #[test]
    fn turning_does_not_move() {
        let w = world();
        let mut g = Game::new(&w, "pallet");
        g.tick(
            &w,
            Input {
                direction: Some(EAST),
                ..Default::default()
            },
        );
        assert_eq!(g.position, Cell(10, 10));
        assert!(g.motion.is_none());
        assert_eq!(g.facing, EAST);
    }
    #[test]
    fn completes_without_renderer() {
        let w = world();
        let mut g = Game::new(&w, "pallet");
        let p = g.position;
        complete(&mut g, &w, EAST, false);
        assert_eq!(g.position, p.offset(EAST));
    }
    #[test]
    fn source_walk_and_run_durations() {
        let w = world();
        for (run, ticks) in [(false, 16), (true, 8)] {
            let mut g = Game::new(&w, "pallet");
            g.facing = EAST;
            g.tick(
                &w,
                Input {
                    direction: Some(EAST),
                    run,
                    interact: false,
                },
            );
            assert_eq!(g.motion.unwrap().duration, ticks);
        }
    }
    #[test]
    fn running_restrictions() {
        let w = world();
        let mut g = Game::new(&w, "home");
        g.facing = NORTH;
        g.tick(
            &w,
            Input {
                direction: Some(NORTH),
                run: true,
                interact: false,
            },
        );
        assert_eq!(g.motion.unwrap().duration, 16);
        let mut g = Game::new(&w, "pallet");
        g.running_shoes = false;
        g.facing = EAST;
        g.tick(
            &w,
            Input {
                direction: Some(EAST),
                run: true,
                interact: false,
            },
        );
        assert_eq!(g.motion.unwrap().duration, 16);
    }
    #[test]
    fn elevation_rules() {
        let w = world();
        assert_eq!(
            collision(&w, "pallet", Cell(10, 10), 4, EAST),
            Collision::Elevation
        );
        assert_eq!(
            collision(&w, "pallet", Cell(10, 10), 0, EAST),
            Collision::None
        );
    }
    #[test]
    fn route_round_trip() {
        let w = world();
        let mut g = Game::new(&w, "pallet");
        g.position = Cell(12, 0);
        complete(&mut g, &w, NORTH, false);
        assert_eq!((&*g.map, g.position), ("route1", Cell(12, 39)));
        complete(&mut g, &w, SOUTH, false);
        assert_eq!((&*g.map, g.position), ("pallet", Cell(12, 0)));
    }
    #[test]
    fn house_round_trip() {
        let w = world();
        let mut g = Game::new(&w, "pallet");
        g.position = Cell(6, 8);
        complete(&mut g, &w, NORTH, false);
        assert_eq!((&*g.map, g.position), ("home", Cell(4, 7)));
        complete(&mut g, &w, SOUTH, false);
        assert_eq!((&*g.map, g.position), ("pallet", Cell(6, 8)));
    }
    #[test]
    fn bedroom_stair_landing_steps_onto_the_room_floor() {
        let w = world();
        let mut g = Game::new(&w, "home");
        g.position = Cell(10, 3);
        complete(&mut g, &w, NORTH, false);
        assert_eq!((&*g.map, g.position), ("bedroom", Cell(10, 3)));
    }
    #[test]
    fn bedroom_down_stair_warp_can_be_entered_from_the_room_floor() {
        let w = world();
        assert_eq!(
            collision(&w, "bedroom", Cell(10, 3), 0, NORTH),
            Collision::None
        );
        let mut g = Game::new(&w, "bedroom");
        g.position = Cell(10, 3);
        complete(&mut g, &w, NORTH, false);
        assert_eq!((&*g.map, g.position), ("home", Cell(10, 2)));
    }
    #[test]
    fn source_ledges() {
        let w = world();
        let m = w.map("route1");
        let mut count = 0;
        for y in 1..m.height() - 2 {
            for x in 1..m.width() - 1 {
                let p = Cell(x as i32, y as i32);
                if m.behavior(p) == 0x3b
                    && m.walkable(p.offset(NORTH))
                    && m.walkable(p.offset(SOUTH))
                {
                    let mut g = Game::new(&w, "route1");
                    g.position = p.offset(NORTH);
                    complete(&mut g, &w, SOUTH, false);
                    assert_eq!(g.position, p.offset(SOUTH));
                    assert_ne!(
                        collision(&w, "route1", g.position, 3, NORTH),
                        Collision::Ledge
                    );
                    count += 1;
                }
            }
        }
        assert!(count > 0);
    }
    #[test]
    fn one_potion_and_dialogue_lock() {
        let w = world();
        let mut g = Game::new(&w, "route1");
        g.position = Cell(6, 29);
        g.facing = NORTH;
        g.interact(&w);
        assert!(g.dialogue.is_some());
        g.tick(
            &w,
            Input {
                direction: Some(EAST),
                ..Default::default()
            },
        );
        assert!(g.motion.is_none());
        while g.dialogue.is_some() {
            g.interact(&w);
        }
        assert_eq!(g.inventory["ITEM_POTION"], 1);
        g.interact(&w);
        while g.dialogue.is_some() {
            g.interact(&w);
        }
        assert_eq!(g.inventory["ITEM_POTION"], 1);
    }
    #[test]
    fn bounded_world() {
        let w = world();
        // Route 1 connects to Viridian City to the north
        assert_eq!(w.destination("route1", Cell(12, -1)).unwrap().0, "viridian");
        // Viridian City connects to Route 2 to the north and Route 22 to the west
        assert_eq!(w.destination("viridian", Cell(21, -1)).unwrap().0, "route2");
        assert_eq!(
            w.destination("viridian", Cell(-1, 26)).unwrap().0,
            "route22"
        );
        // Route 2 connects to Pewter City to the north
        assert_eq!(w.destination("route2", Cell(15, -1)).unwrap().0, "pewter");
        // West of Route 1 has no map connection
        assert!(w.destination("route1", Cell(-1, 20)).is_none());
        // Pallet Town has no map to the west; its south edge is Route 21 North since 0.19.0
        assert!(w.destination("pallet", Cell(-1, 10)).is_none());
        assert_eq!(w.destination("pallet", Cell(12, 20)).unwrap().0, "route21_north");
    }
    #[test]
    fn collision_is_independent_of_art() {
        let w = world();
        let mut m = w.map("pallet").clone();
        m.props.clear();
        assert!(!m.terrain_walkable(Cell(5, 5)));
    }
    #[test]
    fn missing_connection_rejected() {
        let mut w = world();
        w.maps[0].connections[0].map = "missing".into();
        assert!(w.validate().is_err());
    }
    /// 0.19.0 (stretches 6 and 7): the maps tools/import_world.py names for Saffron City, Silph Co., Routes 19 to 21, the Seafoam
    /// Islands, Cinnabar Island with its Lab and the Pokemon Mansion. The Cable Club floors of the two Centers and Route 19's house
    /// nothing links to are left out, as every earlier Center's and Route 6's are.
    const STRETCH_6_7_MAPS: [&str; 44] = [
        "saffron",
        "saffron_connection",
        "saffron_copycat_1f",
        "saffron_copycat_2f",
        "saffron_dojo",
        "saffron_gym",
        "saffron_house",
        "saffron_mart",
        "saffron_mr_psychic",
        "saffron_center",
        "saffron_fan_club",
        "silph_co_1f",
        "silph_co_2f",
        "silph_co_3f",
        "silph_co_4f",
        "silph_co_5f",
        "silph_co_6f",
        "silph_co_7f",
        "silph_co_8f",
        "silph_co_9f",
        "silph_co_10f",
        "silph_co_11f",
        "silph_co_elevator",
        "route19",
        "route20",
        "route21_north",
        "route21_south",
        "seafoam_islands_1f",
        "seafoam_islands_b1f",
        "seafoam_islands_b2f",
        "seafoam_islands_b3f",
        "seafoam_islands_b4f",
        "cinnabar_island",
        "cinnabar_gym",
        "cinnabar_mart",
        "cinnabar_center",
        "cinnabar_lab_entrance",
        "cinnabar_lab_experiment_room",
        "cinnabar_lab_lounge",
        "cinnabar_lab_research_room",
        "pokemon_mansion_1f",
        "pokemon_mansion_2f",
        "pokemon_mansion_3f",
        "pokemon_mansion_b1f",
    ];
    #[test]
    fn the_maps_of_stretches_6_and_7_are_in_the_world() {
        let w = world();
        for id in STRETCH_6_7_MAPS {
            assert!(w.maps.iter().any(|m| m.id == id), "{id} is not in the world");
        }
        for id in ["saffron_center_2f", "cinnabar_center_2f", "route19_unused_house"] {
            assert!(!w.maps.iter().any(|m| m.id == id), "{id} is left out");
        }
    }
    /// The roads are joined edge to edge as FireRed's headers join them (offsets from map.json): Pallet Town's south edge is Route 21
    /// North, Fuchsia City's is Route 19, Route 19 goes on west to Route 20 and Route 20 to Cinnabar Island, which Route 21 South
    /// reaches from Pallet; the four roads of Saffron City meet its stand-in map. Walked as a player walks it, both ways.
    #[test]
    fn the_sea_roads_and_the_roads_to_saffron_are_joined_edge_to_edge() {
        let w = world();
        let edges = [
            ("pallet", "down", "route21_north", 0),
            ("route21_north", "up", "pallet", 0),
            ("route21_north", "down", "route21_south", 0),
            ("route21_south", "up", "route21_north", 0),
            ("route21_south", "down", "cinnabar_island", 0),
            ("cinnabar_island", "up", "route21_south", 0),
            ("cinnabar_island", "right", "route20", 0),
            ("route20", "left", "cinnabar_island", 0),
            ("route20", "right", "route19", -40),
            ("route19", "left", "route20", 40),
            ("route19", "up", "fuchsia", -12),
            ("fuchsia", "down", "route19", 12),
            ("route5", "down", "saffron_connection", 0),
            ("route7", "right", "saffron_connection", -10),
            ("route8", "left", "saffron_connection", -10),
            ("saffron_connection", "up", "route5", 0),
            ("saffron_connection", "left", "route7", 10),
            ("saffron_connection", "right", "route8", 10),
        ];
        for (from, direction, to, offset) in edges {
            let c = w.map(from).connections.iter().find(|c| c.direction == direction).unwrap_or_else(|| panic!("{from} has no {direction} edge"));
            assert_eq!((c.map.as_str(), c.offset), (to, offset), "{from} {direction}");
        }
        // FireRed's Saffron City lists the four roads but they join the map made for them, so the city has no edge of its own.
        assert!(w.map("saffron").connections.is_empty());
        // Route 6 and the stand-in map are 12 cells off each other in FireRed's own headers: no edge either way.
        assert!(w.map("route6").connections.iter().all(|c| c.direction != "up") && w.map("saffron_connection").connections.iter().all(|c| c.direction != "down"));
        for (from, at, direction, to, landing) in [
            ("pallet", Cell(8, 19), SOUTH, "route21_north", Cell(8, 0)),
            ("fuchsia", Cell(20, 39), SOUTH, "route19", Cell(8, 0)),
            ("route21_south", Cell(3, 49), SOUTH, "cinnabar_island", Cell(3, 0)),
            ("cinnabar_island", Cell(23, 1), EAST, "route20", Cell(0, 1)),
            ("route20", Cell(119, 4), EAST, "route19", Cell(0, 44)),
        ] {
            let mut g = Game::new(&w, from);
            g.position = at;
            g.elevation = w.map(from).elevation(at);
            complete(&mut g, &w, direction, false);
            assert_eq!((g.map.as_str(), g.position), (to, landing), "{from} to {to}");
            complete(&mut g, &w, Cell(-direction.0, -direction.1), false);
            assert_eq!((g.map.as_str(), g.position), (from, at), "{to} back to {from}");
        }
    }
    /// A door is walked in and out of: Saffron City's Center and Silph Co.'s front door (FireRed's warps 6 and 0 of the city).
    #[test]
    fn the_doors_of_saffron_city_are_walked_in_and_out() {
        let w = world();
        for (at, inside, room) in [(Cell(24, 39), "saffron_center", Cell(7, 7)), (Cell(33, 31), "silph_co_1f", Cell(8, 19))] {
            let mut g = Game::new(&w, "saffron");
            g.position = at;
            g.elevation = w.map("saffron").elevation(at);
            complete(&mut g, &w, NORTH, false);
            assert_eq!((g.map.as_str(), g.position), (inside, room), "in at {at:?}");
            complete(&mut g, &w, SOUTH, false);
            assert_eq!((g.map.as_str(), g.position), ("saffron", at), "out of {inside}");
        }
    }
    /// Every warp of the new maps has its way back: the cell it lands on warps to the map it came from. FireRed's two ways that do not:
    /// the doors of the Silph Co. lift (a dynamic warp, set by the way in) and the two holes of Seafoam B3F (they land on B2F's
    /// own cells, which lead up to B1F). The gates' two warps each into Saffron City are in, and Saffron's 15 warps and its Gym's
    /// 33 pads are all there.
    #[test]
    fn every_warp_of_the_new_maps_has_its_way_back() {
        let w = world();
        for id in STRETCH_6_7_MAPS {
            for warp in &w.map(id).warps {
                if warp.map == "silph_co_elevator" || (id == "seafoam_islands_b3f" && warp.map == "seafoam_islands_b2f") {
                    continue;
                }
                let back = w.map(&warp.map).warps.iter().find(|x| x.at == warp.to);
                assert_eq!(back.map(|x| x.map.as_str()), Some(id), "{id} -> {} {:?}", warp.map, warp.to);
            }
        }
        let has_all = |id: &str, n: usize| (0..n).all(|i| w.map(id).warps.iter().any(|x| x.source_index == i));
        for (id, n) in [("saffron", 15), ("saffron_gym", 33), ("silph_co_3f", 10), ("seafoam_islands_b1f", 11), ("pokemon_mansion_1f", 10), ("cinnabar_island", 5)] {
            assert!(has_all(id, n), "{id}: FireRed's {n} warps");
        }
        for gate in ["route5_gate_south", "route6_gate_north", "route7_gate_east", "route8_gate_west"] {
            assert!(w.map(gate).warps.iter().filter(|x| x.map == "saffron").count() >= 2, "{gate} warps into Saffron City");
        }
        assert_eq!(w.map("silph_co_elevator").dynamic_warps, vec![Cell(2, 5)]);
        assert!(w.map("silph_co_1f").warps.iter().any(|x| x.map == "silph_co_2f"));
    }
    /// FireRed's `setmaplayoutindex`: the Seafoam Islands' B3F and B4F keep the layout their currents stopped leave beside the first,
    /// the same size, with fewer current tiles (behaviours 0x50 to 0x53). The Trainer Tower's eight floors keep the two layouts
    /// trainer_tower.c's sFloorLayouts gives each of them besides the first (SetCurrentMapLayout: doubles and knockout, the same size and
    /// tilesets); no other map has a second layout (Seven Island's house of the e-Reader trainer is left out: no e-Reader).
    #[test]
    fn the_seafoam_floors_and_the_trainer_tower_keep_their_second_layouts() {
        let w = world();
        let currents = |behaviors: &[u16]| behaviors.iter().filter(|&&b| (0x50..=0x53).contains(&b)).count();
        let mut tower = 0;
        for m in &w.maps {
            let switches = ["seafoam_islands_b3f", "seafoam_islands_b4f"].contains(&m.id.as_str());
            let floor = (1..=8).any(|n| m.id == format!("trainer_tower_{n}f"));
            let names: Vec<&str> = m.alt_layouts.iter().map(|a| a.name.as_str()).collect();
            let expected: &[&str] = if switches {
                &["current_stopped"]
            } else if floor {
                &["doubles", "knockout"]
            } else {
                &[]
            };
            assert_eq!(names, expected, "{}", m.id);
            tower += usize::from(floor) * (1 + m.alt_layouts.len());
            for alt in &m.alt_layouts {
                assert_eq!((alt.tiles.len(), alt.cells.len(), alt.behaviors.len(), alt.encounter_types.len()), (m.tiles.len(), m.cells.len(), m.behaviors.len(), m.encounter_types.len()), "{}", m.id);
                assert_ne!(alt.cells, m.cells, "{}", m.id);
                if switches {
                    assert!(currents(&alt.behaviors) < currents(&m.behaviors), "{}: the stopped layout has fewer currents", m.id);
                }
            }
        }
        assert_eq!(tower, 24, "the Tower's 8 floors with 3 layouts each");
    }
    /// Saffron City and Cinnabar Island are places a whiteout wakes in and FLY lands on (heal_locations.json: the Center's 7,4 and the
    /// city's own 24,39 and 14,12).
    #[test]
    fn saffron_and_cinnabar_are_heal_locations() {
        let w = world();
        for (center, town, at) in [("saffron_center", "saffron", Cell(24, 39)), ("cinnabar_center", "cinnabar_island", Cell(14, 12))] {
            let r = w.respawns.iter().find(|r| r.map.as_deref() == Some(center)).unwrap_or_else(|| panic!("no heal location in {center}"));
            assert_eq!((r.x, r.y, r.fly_map.as_deref(), Cell(r.fly_x, r.fly_y)), (7, 4, Some(town), at), "{center}");
        }
    }
    /// 0.19.0 (the first Sevii visit): the maps tools/import_world.py names for One, Two and Three Island with their buildings and
    /// harbours, Kindle Road, Treasure Beach, Cape Brink, Bond Bridge, the Berry Forest, Three Isle Port and every floor of Mt. Ember.
    /// The Centers' 2F is left out, as in every Center; Three Isle Port's Dunsparce Tunnel is the Rockets' story, a later visit.
    const SEVII_1_3_MAPS: [&str; 40] = [
        "one_island",
        "one_island_harbor",
        "one_island_house1",
        "one_island_house2",
        "kindle_road",
        "kindle_road_ember_spa",
        "one_island_center",
        "treasure_beach",
        "two_island",
        "two_island_harbor",
        "two_island_house",
        "two_island_game_corner",
        "two_island_center",
        "cape_brink",
        "cape_brink_house",
        "three_island",
        "three_island_harbor",
        "three_island_house1",
        "three_island_house2",
        "three_island_house3",
        "three_island_house4",
        "three_island_house5",
        "three_island_mart",
        "three_island_center",
        "berry_forest",
        "bond_bridge",
        "three_isle_port",
        "mt_ember_exterior",
        "mt_ember_ruby_path_1f",
        "mt_ember_ruby_path_b1f",
        "mt_ember_ruby_path_b1f_stairs",
        "mt_ember_ruby_path_b2f",
        "mt_ember_ruby_path_b2f_stairs",
        "mt_ember_ruby_path_b3f",
        "mt_ember_ruby_path_b4f",
        "mt_ember_ruby_path_b5f",
        "mt_ember_summit",
        "mt_ember_summit_path_1f",
        "mt_ember_summit_path_2f",
        "mt_ember_summit_path_3f",
    ];
    #[test]
    fn the_maps_of_the_first_sevii_visit_are_in_the_world() {
        let w = world();
        for id in SEVII_1_3_MAPS {
            assert!(w.maps.iter().any(|m| m.id == id), "{id} is not in the world");
        }
        for id in ["one_island_center_2f", "two_island_center_2f", "three_island_center_2f", "three_island_dunsparce_tunnel"] {
            assert!(!w.maps.iter().any(|m| m.id == id), "{id} is left out");
        }
        // The harbours are the same room (LAYOUT_ISLAND_HARBOR), the houses the same layout, with their own people.
        assert_eq!(w.map("one_island_harbor").tiles, w.map("three_island_harbor").tiles);
        assert!(w.map("mt_ember_exterior").warps.iter().any(|x| x.map == "kindle_road") && w.map("kindle_road").warps.iter().any(|x| x.map == "mt_ember_exterior"));
    }
    /// The islands' roads are joined edge to edge as FireRed's headers join them (offsets from map.json), and the ways across are walked
    /// both ways: Kindle Road at One Island's east edge, Cape Brink north of Two Island, Three Isle Port south of Three Island and Bond
    /// Bridge to its west. Treasure Beach's edge is open sea at One Island's south edge: the edge is joined, nobody walks it.
    #[test]
    fn the_islands_and_their_roads_are_joined_edge_to_edge() {
        let w = world();
        let edges = [
            ("one_island", "down", "treasure_beach", 0),
            ("treasure_beach", "up", "one_island", 0),
            ("one_island", "right", "kindle_road", -120),
            ("kindle_road", "left", "one_island", 120),
            ("two_island", "up", "cape_brink", 24),
            ("cape_brink", "down", "two_island", -24),
            ("three_island", "down", "three_isle_port", 0),
            ("three_isle_port", "up", "three_island", 0),
            ("three_island", "left", "bond_bridge", 0),
            ("bond_bridge", "right", "three_island", 0),
        ];
        for (from, direction, to, offset) in edges {
            let c = w.map(from).connections.iter().find(|c| c.direction == direction).unwrap_or_else(|| panic!("{from} has no {direction} edge"));
            assert_eq!((c.map.as_str(), c.offset), (to, offset), "{from} {direction}");
        }
        for (from, at, direction, to, landing) in [
            ("one_island", Cell(23, 12), EAST, "kindle_road", Cell(0, 132)),
            ("two_island", Cell(36, 0), NORTH, "cape_brink", Cell(12, 39)),
            ("three_island", Cell(10, 39), SOUTH, "three_isle_port", Cell(10, 0)),
            ("three_island", Cell(0, 7), WEST, "bond_bridge", Cell(95, 7)),
        ] {
            let mut g = Game::new(&w, from);
            g.position = at;
            g.elevation = w.map(from).elevation(at);
            complete(&mut g, &w, direction, false);
            assert_eq!((g.map.as_str(), g.position), (to, landing), "{from} to {to}");
            complete(&mut g, &w, Cell(-direction.0, -direction.1), false);
            assert_eq!((g.map.as_str(), g.position), (from, at), "{to} back to {from}");
        }
    }
    /// Every warp of the first Sevii visit's maps has its way back (the cell it lands on warps to the map it came from), and the
    /// towns' doors are all there: One Island's four, Two Island's four and Three Island's seven, Mt. Ember's six outside.
    #[test]
    fn every_warp_of_the_sevii_maps_has_its_way_back() {
        let w = world();
        for id in SEVII_1_3_MAPS {
            for warp in &w.map(id).warps {
                let back = w.map(&warp.map).warps.iter().find(|x| x.at == warp.to);
                assert_eq!(back.map(|x| x.map.as_str()), Some(id), "{id} -> {} {:?}", warp.map, warp.to);
            }
        }
        let has_all = |id: &str, n: usize| (0..n).all(|i| w.map(id).warps.iter().any(|x| x.source_index == i));
        // Mt. Ember's outside has FireRed's six, Three Island's seven, Two and One Island's four, Three Isle Port's third (its two
        // tunnel warps are not in).
        for (id, n) in [("one_island", 4), ("two_island", 4), ("three_island", 7), ("mt_ember_exterior", 6), ("kindle_road", 3), ("mt_ember_ruby_path_b3f", 3)] {
            assert!(has_all(id, n), "{id}: FireRed's {n} warps");
        }
        assert!(w.map("three_isle_port").warps.iter().any(|x| x.map == "three_island_harbor" && x.source_index == 2));
        // The doorway's lane cells beside it warp too (doors.rs), and are not FireRed's own.
        assert_eq!(w.map("three_isle_port").warps.iter().filter(|x| x.source_index != LANE).count(), 1);
        // No map of the visit has a second layout.
        assert!(SEVII_1_3_MAPS.iter().all(|id| w.map(id).alt_layouts.is_empty()));
    }
    /// One, Two and Three Island are places a whiteout wakes in and FLY lands on (heal_locations.json: One Island's Center 5,4, the others'
    /// 7,4, and the towns' own 14,6, 21,8 and 14,28).
    #[test]
    fn the_three_islands_are_heal_locations() {
        let w = world();
        for (center, town, wake, at) in [
            ("one_island_center", "one_island", Cell(5, 4), Cell(14, 6)),
            ("two_island_center", "two_island", Cell(7, 4), Cell(21, 8)),
            ("three_island_center", "three_island", Cell(7, 4), Cell(14, 28)),
        ] {
            let r = w.respawns.iter().find(|r| r.map.as_deref() == Some(center)).unwrap_or_else(|| panic!("no heal location in {center}"));
            assert_eq!((Cell(r.x, r.y), r.fly_map.as_deref(), Cell(r.fly_x, r.fly_y)), (wake, Some(town), at), "{center}");
        }
    }
    /// 0.21.0 (stretch 8): the maps tools/import_world.py names for Route 23, Victory Road, the Indigo Plateau with its Center, the
    /// Elite Four's rooms, the Champion's room and the Hall of Fame. Route 22, its gate and the Viridian Gym were in already; Route 23's
    /// house nothing links to is left out, as every unused house and every Center's Cable Club floor is.
    const STRETCH_8_MAPS: [&str; 13] = [
        "route23",
        "victory_road_1f",
        "victory_road_2f",
        "victory_road_3f",
        "indigo_plateau",
        "indigo_center",
        "indigo_center_2f",
        "league_lorelei",
        "league_bruno",
        "league_agatha",
        "league_lance",
        "league_champion",
        "hall_of_fame",
    ];
    #[test]
    fn the_maps_of_stretch_8_are_in_the_world() {
        let w = world();
        for id in STRETCH_8_MAPS {
            assert!(w.maps.iter().any(|m| m.id == id), "{id} is not in the world");
        }
        assert!(!w.maps.iter().any(|m| m.id == "route23_unused_house"), "Route 23's unused house is left out");
        assert!(w.maps.iter().any(|m| m.id == "viridian_gym"), "the Viridian Gym was in already");
    }
    /// The road to the League is joined edge to edge as FireRed's headers join it: Route 22's north edge is Route 23, whose north edge
    /// is the Indigo Plateau (the offsets are all 0).
    #[test]
    fn route_22_goes_on_to_route_23_and_the_indigo_plateau() {
        let w = world();
        for (from, direction, to) in [("route22", "up", "route23"), ("route23", "down", "route22"), ("route23", "up", "indigo_plateau"), ("indigo_plateau", "down", "route23")] {
            let c = w.map(from).connections.iter().find(|c| c.direction == direction).unwrap_or_else(|| panic!("{from} has no {direction} edge"));
            assert_eq!((c.map.as_str(), c.offset), (to, 0), "{from} {direction}");
        }
        assert_eq!(w.destination("route22", Cell(8, -1)).unwrap().0, "route23");
        assert_eq!(w.destination("route23", Cell(8, 160)).unwrap().0, "route22");
        assert_eq!(w.destination("route23", Cell(8, -1)).unwrap().0, "indigo_plateau");
        assert_eq!(w.destination("indigo_plateau", Cell(8, 20)).unwrap().0, "route23");
    }
    /// Every warp of the new maps has its way back: the cell it lands on warps to the map it came from (FireRed's own warps here are all
    /// paired), and the warps of Route 23 (4), Victory Road's floors (2, 9 and 5) and the Center (3) are all there.
    #[test]
    fn every_warp_of_stretch_8_has_its_way_back() {
        let w = world();
        for id in STRETCH_8_MAPS {
            for warp in &w.map(id).warps {
                let back = w.map(&warp.map).warps.iter().find(|x| x.at == warp.to);
                assert_eq!(back.map(|x| x.map.as_str()), Some(id), "{id} -> {} {:?}", warp.map, warp.to);
            }
        }
        let has_all = |id: &str, n: usize| (0..n).all(|i| w.map(id).warps.iter().any(|x| x.source_index == i));
        for (id, n) in [("route23", 4), ("victory_road_1f", 2), ("victory_road_2f", 9), ("victory_road_3f", 5), ("indigo_center", 3)] {
            assert!(has_all(id, n), "{id}: FireRed's {n} warps");
        }
        // The League's rooms are one corridor: the Center's door at the top, then the four, the Champion and the Hall of Fame.
        let mut at = "indigo_center".to_string();
        for next in ["league_lorelei", "league_bruno", "league_agatha", "league_lance", "league_champion", "hall_of_fame"] {
            assert!(w.map(&at).warps.iter().any(|x| x.map == next), "{at} leads to {next}");
            at = next.to_string();
        }
    }
    /// The Indigo Plateau is a place a whiteout wakes in and FLY lands on (heal_locations.json: the Center's 13,12 and the plateau's 11,7).
    #[test]
    fn the_indigo_plateau_is_a_heal_location() {
        let w = world();
        let r = w.respawns.iter().find(|r| r.map.as_deref() == Some("indigo_center")).expect("no heal location in indigo_center");
        assert_eq!((r.x, r.y, r.fly_map.as_deref(), Cell(r.fly_x, r.fly_y)), (13, 12, Some("indigo_plateau"), Cell(11, 7)));
        assert!(w.map("indigo_center").walkable(Cell(13, 12)));
    }
    /// 0.23.0 (the Sevii Islands, islands 4 to 7): the maps tools/import_world.py names for Four, Five, Six and Seven Island with their
    /// buildings and harbours, the Icefall Cave, Five Isle Meadow, the Rocket Warehouse, Memorial Pillar, the Water Labyrinth, Resort
    /// Gorgeous, the Lost Cave, the Dotted Hole, Ruin Valley, Pattern Bush, Green Path, Outcast Island, Water Path, the Altering Cave,
    /// Tanoby Ruins and its chambers, Sevault Canyon, the Canyon Entrance and the Trainer Tower with its lobby and floors. The Centers' 2F
    /// is left out, as in every Center; Seven Island's unused house has no warp and nothing leads to it.
    const SEVII_4_7_MAPS: [&str; 87] = [
        "four_island",
        "four_island_harbor",
        "four_island_house1",
        "four_island_house2",
        "four_island_lorelei_house",
        "four_island_mart",
        "four_island_center",
        "four_island_day_care",
        "icefall_cave_entrance",
        "icefall_cave_1f",
        "icefall_cave_b1f",
        "icefall_cave_back",
        "five_island",
        "five_island_harbor",
        "five_island_house1",
        "five_island_house2",
        "five_island_center",
        "five_isle_meadow",
        "memorial_pillar",
        "water_labyrinth",
        "resort_gorgeous",
        "resort_gorgeous_house",
        "rocket_warehouse",
        "lost_cave_entrance",
        "lost_cave_room1",
        "lost_cave_room2",
        "lost_cave_room3",
        "lost_cave_room4",
        "lost_cave_room5",
        "lost_cave_room6",
        "lost_cave_room7",
        "lost_cave_room8",
        "lost_cave_room9",
        "lost_cave_room10",
        "lost_cave_room11",
        "lost_cave_room12",
        "lost_cave_room13",
        "lost_cave_room14",
        "six_island",
        "six_island_harbor",
        "six_island_house",
        "six_island_mart",
        "six_island_center",
        "dotted_hole_1f",
        "dotted_hole_b1f",
        "dotted_hole_b2f",
        "dotted_hole_b3f",
        "dotted_hole_b4f",
        "dotted_hole_sapphire_room",
        "ruin_valley",
        "pattern_bush",
        "green_path",
        "outcast_island",
        "water_path",
        "water_path_house1",
        "water_path_house2",
        "altering_cave",
        "seven_island",
        "seven_island_harbor",
        "seven_island_house_room1",
        "seven_island_house_room2",
        "seven_island_mart",
        "seven_island_center",
        "sevault_canyon_entrance",
        "sevault_canyon",
        "sevault_canyon_house",
        "tanoby_key",
        "tanoby_ruins",
        "tanoby_ruins_monean_chamber",
        "tanoby_ruins_liptoo_chamber",
        "tanoby_ruins_weepth_chamber",
        "tanoby_ruins_dilford_chamber",
        "tanoby_ruins_scufib_chamber",
        "tanoby_ruins_rixy_chamber",
        "tanoby_ruins_viapois_chamber",
        "seven_island_trainer_tower",
        "trainer_tower_lobby",
        "trainer_tower_1f",
        "trainer_tower_2f",
        "trainer_tower_3f",
        "trainer_tower_4f",
        "trainer_tower_5f",
        "trainer_tower_6f",
        "trainer_tower_7f",
        "trainer_tower_8f",
        "trainer_tower_elevator",
        "trainer_tower_roof",
    ];
    #[test]
    fn the_maps_of_the_sevii_islands_four_to_seven_are_in_the_world() {
        let w = world();
        for id in SEVII_4_7_MAPS {
            assert!(w.maps.iter().any(|m| m.id == id), "{id} is not in the world");
        }
        for id in ["four_island_center_2f", "five_island_center_2f", "six_island_center_2f", "seven_island_center_2f"] {
            assert!(!w.maps.iter().any(|m| m.id == id), "{id} is left out");
        }
        assert!(!w.maps.iter().any(|m| m.source == "SevenIsland_UnusedHouse"), "the unused house is left out");
        // The harbours are the same room (LAYOUT_ISLAND_HARBOR); the Trainer Tower's lobby leads to its first floor, its outside and its lift.
        assert_eq!(w.map("four_island_harbor").tiles, w.map("seven_island_harbor").tiles);
        let lobby: Vec<&str> = w.map("trainer_tower_lobby").warps.iter().map(|x| x.map.as_str()).collect();
        assert_eq!(lobby, ["trainer_tower_1f", "seven_island_trainer_tower", "trainer_tower_elevator"]);
        assert_eq!(w.map("trainer_tower_elevator").dynamic_warps, vec![Cell(2, 5)]);
    }
    /// The islands' roads are joined edge to edge as FireRed's headers join them (offsets from map.json): Five Island, its Meadow, Memorial
    /// Pillar, the Water Labyrinth and Resort Gorgeous; Six Island, Green Path, Outcast Island, Ruin Valley and Water Path (whose west
    /// edge joins three maps); Seven Island, the Trainer Tower's outside, the Canyon Entrance, Sevault Canyon and Tanoby Ruins.
    #[test]
    fn the_sevii_roads_are_joined_edge_to_edge() {
        let w = world();
        let edges = [
            ("five_island", "up", "water_labyrinth", -48),
            ("water_labyrinth", "down", "five_island", 48),
            ("five_island", "right", "five_isle_meadow", 0),
            ("five_isle_meadow", "left", "five_island", 0),
            ("five_isle_meadow", "right", "memorial_pillar", 20),
            ("memorial_pillar", "left", "five_isle_meadow", -20),
            ("water_labyrinth", "up", "resort_gorgeous", 48),
            ("resort_gorgeous", "down", "water_labyrinth", -48),
            ("six_island", "right", "water_path", -40),
            ("ruin_valley", "right", "water_path", -80),
            ("green_path", "right", "water_path", 0),
            ("water_path", "left", "green_path", 0),
            ("water_path", "left", "six_island", 40),
            ("water_path", "left", "ruin_valley", 80),
            ("green_path", "up", "outcast_island", 0),
            ("outcast_island", "down", "green_path", 0),
            ("seven_island", "up", "seven_island_trainer_tower", -48),
            ("seven_island_trainer_tower", "down", "seven_island", 48),
            ("seven_island", "down", "sevault_canyon_entrance", 0),
            ("sevault_canyon_entrance", "up", "seven_island", 0),
            ("sevault_canyon_entrance", "right", "sevault_canyon", 20),
            ("sevault_canyon", "left", "sevault_canyon_entrance", -20),
            ("sevault_canyon", "down", "tanoby_ruins", -48),
            ("tanoby_ruins", "up", "sevault_canyon", 48),
        ];
        for (from, direction, to, offset) in edges {
            let c = w.map(from).connections.iter().find(|c| c.direction == direction && c.map == to).unwrap_or_else(|| panic!("{from} has no {direction} edge to {to}"));
            assert_eq!(c.offset, offset, "{from} {direction} to {to}");
        }
        // Four Island has no road: its ways in and out are its doors, the Icefall Cave's and the harbour's.
        assert!(w.map("four_island").connections.is_empty());
    }
    /// 0.24.0 (Navel Rock and Birth Island): the maps tools/import_world.py names for Navel Rock's outside, harbour, first floor, basement,
    /// fork, summit and base, the four floors of the summit path and the eleven of the base path, and Birth Island's outside and harbour.
    const NAVEL_ROCK_AND_BIRTH_ISLAND_MAPS: [&str; 24] = [
        "navel_rock_exterior",
        "navel_rock_harbor",
        "navel_rock_1f",
        "navel_rock_b1f",
        "navel_rock_fork",
        "navel_rock_summit",
        "navel_rock_base",
        "navel_rock_summit_path_2f",
        "navel_rock_summit_path_3f",
        "navel_rock_summit_path_4f",
        "navel_rock_summit_path_5f",
        "navel_rock_base_path_b1f",
        "navel_rock_base_path_b2f",
        "navel_rock_base_path_b3f",
        "navel_rock_base_path_b4f",
        "navel_rock_base_path_b5f",
        "navel_rock_base_path_b6f",
        "navel_rock_base_path_b7f",
        "navel_rock_base_path_b8f",
        "navel_rock_base_path_b9f",
        "navel_rock_base_path_b10f",
        "navel_rock_base_path_b11f",
        "birth_island_exterior",
        "birth_island_harbor",
    ];
    #[test]
    fn navel_rock_and_birth_island_are_in_the_world_with_their_ways_back() {
        let w = world();
        for id in NAVEL_ROCK_AND_BIRTH_ISLAND_MAPS {
            let m = w.maps.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("{id} is not in the world"));
            assert!(!m.warps.is_empty(), "{id} has a way out");
            for warp in &m.warps {
                let back = w.map(&warp.map).warps.iter().find(|x| x.at == warp.to);
                assert_eq!(back.map(|x| x.map.as_str()), Some(id), "{id} -> {} {:?}", warp.map, warp.to);
            }
        }
        // The rock is a stack: the summit path climbs 2F to 5F and the base path falls B1F to B11F, the base path's last floor ends at the base.
        let exits = |id: &str| w.map(id).warps.iter().map(|x| x.map.clone()).collect::<Vec<_>>();
        assert!(exits("navel_rock_summit_path_2f").contains(&"navel_rock_summit_path_3f".to_string()) || exits("navel_rock_summit_path_3f").contains(&"navel_rock_summit_path_2f".to_string()));
        assert!(exits("navel_rock_base_path_b11f").contains(&"navel_rock_base".to_string()));
        assert!(exits("navel_rock_fork").contains(&"navel_rock_summit_path_2f".to_string()) || exits("navel_rock_fork").contains(&"navel_rock_base_path_b1f".to_string()));
    }
    /// Every warp of the Sevii maps of islands 4 to 7 has its way back (the cell it lands on warps to the map it came from), except the
    /// Lost Cave's maze, the holes of the Dotted Hole's B2F to B4F (they land on its 1F's ladder) and the Trainer Tower's lift (a dynamic
    /// warp, set by the way in); the towns' doors, Tanoby Ruins' seven chambers and Pattern Bush's six ways are all there.
    #[test]
    fn every_warp_of_the_sevii_four_to_seven_maps_has_its_way_back() {
        let w = world();
        for id in SEVII_4_7_MAPS {
            if id.starts_with("lost_cave_") {
                continue;
            }
            for warp in &w.map(id).warps {
                if warp.map == "trainer_tower_elevator" || (id.starts_with("dotted_hole_b") && warp.map == "dotted_hole_1f" && id != "dotted_hole_b1f") {
                    continue;
                }
                let back = w.map(&warp.map).warps.iter().find(|x| x.at == warp.to);
                assert_eq!(back.map(|x| x.map.as_str()), Some(id), "{id} -> {} {:?}", warp.map, warp.to);
            }
        }
        let has_all = |id: &str, n: usize| (0..n).all(|i| w.map(id).warps.iter().any(|x| x.source_index == i));
        for (id, n) in [("four_island", 8), ("five_island", 4), ("six_island", 4), ("seven_island", 4), ("tanoby_ruins", 7), ("pattern_bush", 6), ("green_path", 4), ("trainer_tower_lobby", 3)] {
            assert!(has_all(id, n), "{id}: FireRed's {n} warps");
        }
    }
    /// Four, Five, Six and Seven Island are places a whiteout wakes in and FLY lands on (heal_locations.json: the Centers' 7,4 and the towns'
    /// own 18,21, 18,7, 11,12 and 12,4).
    #[test]
    fn the_four_outer_islands_are_heal_locations() {
        let w = world();
        for (center, town, at) in [
            ("four_island_center", "four_island", Cell(18, 21)),
            ("five_island_center", "five_island", Cell(18, 7)),
            ("six_island_center", "six_island", Cell(11, 12)),
            ("seven_island_center", "seven_island", Cell(12, 4)),
        ] {
            let r = w.respawns.iter().find(|r| r.map.as_deref() == Some(center)).unwrap_or_else(|| panic!("no heal location in {center}"));
            assert_eq!((r.x, r.y, r.fly_map.as_deref(), Cell(r.fly_x, r.fly_y)), (7, 4, Some(town), at), "{center}");
        }
    }
    fn open_world() -> World {
        let mut w = world();
        for m in &mut w.maps {
            m.cells.fill(0x3000);
            m.behaviors.fill(0);
            m.npcs.clear();
            m.warps.clear();
        }
        w
    }
    #[test]
    fn diagonal_speed_and_original_mode() {
        let w = open_world();
        for d in [Cell(1, 1), Cell(1, -1), Cell(-1, 1), Cell(-1, -1)] {
            for (run, duration) in [(false, 23), (true, 11)] {
                let mut g = Game::new(&w, "pallet");
                g.allow_diagonal = true;
                g.facing = d;
                g.tick(
                    &w,
                    Input {
                        direction: Some(d),
                        run,
                        interact: false,
                    },
                );
                assert_eq!(g.motion.as_ref().unwrap().duration, duration);
                let origin = g.position;
                while g.busy() {
                    g.tick(&w, Input::default());
                }
                assert_eq!(g.position, origin.offset(d));
            }
        }
        let mut g = Game::new(&w, "pallet");
        complete(&mut g, &w, Cell(1, -1), false);
        assert_eq!(g.position, Cell(10, 10));
    }
    #[test]
    fn diagonal_cannot_cut_corners_or_bypass_elevation() {
        for q in [Cell(11, 10), Cell(10, 9), Cell(11, 9)] {
            let mut w = open_world();
            let m = &mut w.maps[0];
            let i = m.index(q);
            m.cells[i] |= 0x400;
            let mut g = Game::new(&w, "pallet");
            g.allow_diagonal = true;
            complete(&mut g, &w, Cell(1, -1), false);
            assert_eq!(g.position, Cell(10, 10));
        }
        let mut w = open_world();
        let m = &mut w.maps[0];
        let i = m.index(Cell(11, 9));
        m.cells[i] = 0x4000;
        assert_eq!(
            collision(&w, "pallet", Cell(10, 10), 3, Cell(1, -1)),
            Collision::Elevation
        );
    }
    #[test]
    fn diagonal_npc_interaction_and_dialogue_lock() {
        let mut w = open_world();
        let mut npc = world().map("pallet").npcs[0].clone();
        npc.at = Cell(11, 9);
        npc.elevation = 3;
        w.maps[0].npcs.push(npc);
        assert_eq!(
            collision(&w, "pallet", Cell(10, 10), 3, Cell(1, -1)),
            Collision::Npc
        );
        let mut g = Game::new(&w, "pallet");
        g.allow_diagonal = true;
        g.facing = Cell(1, -1);
        g.interact(&w);
        assert!(g.dialogue.is_some());
        g.tick(
            &w,
            Input {
                direction: Some(Cell(-1, 1)),
                ..Default::default()
            },
        );
        assert!(!g.busy());
        g.cancel_dialogue();
        let i = w.maps[0].index(Cell(11, 10));
        w.maps[0].cells[i] |= 0x400;
        g.interact(&w);
        assert!(g.dialogue.is_none());
        // A side NPC also stops diagonal passage.
        w.maps[0].cells[i] = 0x3000;
        w.maps[0].npcs[0].at = Cell(11, 10);
        assert_eq!(
            collision(&w, "pallet", Cell(10, 10), 3, Cell(1, -1)),
            Collision::Npc
        );
    }
    #[test]
    fn diagonal_preserves_cardinal_events_and_map_connections() {
        let mut w = open_world();
        let i = w.maps[0].index(Cell(10, 11));
        w.maps[0].behaviors[i] = 0x3b;
        assert_eq!(
            collision(&w, "pallet", Cell(10, 10), 3, Cell(1, 1)),
            Collision::Impassable
        );
        w.maps[0].behaviors[i] = 0;
        w.maps[0].warps.push(Warp {
            at: Cell(11, 11),
            map: "home".into(),
            to: Cell(4, 7),
            source_index: 0,
        });
        let mut g = Game::new(&w, "pallet");
        g.allow_diagonal = true;
        complete(&mut g, &w, Cell(1, 1), false);
        assert_eq!(g.map, "pallet");
        assert_eq!(g.position, Cell(10, 10));
        complete(&mut g, &w, EAST, false);
        complete(&mut g, &w, SOUTH, false);
        assert_eq!(g.map, "home");
        let w = open_world();
        let mut g = Game::new(&w, "pallet");
        g.allow_diagonal = true;
        g.position = Cell(12, 0);
        complete(&mut g, &w, Cell(1, -1), false);
        assert_eq!((g.map.as_str(), g.position), ("route1", Cell(13, 39)));
    }
    #[test]
    fn camera_intent_supports_diagonals_and_cancels_opposites() {
        assert_eq!(camera_direction(1, -1, 0., true), Some(Cell(1, -1)));
        assert_eq!(
            camera_direction(0, -1, std::f32::consts::FRAC_PI_2, true),
            Some(WEST)
        );
        assert_eq!(
            camera_direction(0, -1, std::f32::consts::FRAC_PI_4, true),
            Some(Cell(-1, -1))
        );
        assert_eq!(camera_direction(0, 0, 1., true), None);
        let d = camera_direction(1, -1, 0., false).unwrap();
        assert!([NORTH, SOUTH, EAST, WEST].contains(&d));
    }

    /// R-5: the Rocket Hideout's spinner floor from the data. RED comes down B1F's stairs and, pressing only the four keys through
    /// the game's own step (Game::tick: the spin, the slide over plain floor, the stopping tiles, the walls), finds the way down
    /// on B2F and then on B3F. The tile counts are the data's (B2F 42 arrows and 12 stops, B3F 16 and 6).
    #[test]
    fn the_hideouts_spinners_are_solved_from_the_data() {
        let world = world();
        let count = |id: &str| {
            let m = world.map(id);
            let arrows = m.behaviors.iter().filter(|b| (0x54..=0x57).contains(*b)).count();
            (arrows, m.behaviors.iter().filter(|b| **b == MB_STOP_SPINNING).count())
        };
        assert_eq!((count("rocket_hideout_b2f"), count("rocket_hideout_b3f")), ((42, 12), (16, 6)));
        // One key press, settled: the step, and every step the spinner floor adds, until he is his own again.
        fn press(world: &World, game: &Game, d: Cell) -> Option<Game> {
            let mut g = game.clone();
            g.facing = d;
            g.continuous = true;
            g.tick(world, Input { direction: Some(d), run: false, interact: false });
            let mut ticks = 0;
            while g.motion.is_some() || g.spin.is_some() {
                g.tick(world, Input::default());
                ticks += 1;
                assert!(ticks < 4000, "the spinner floor never lets him go from {:?} {:?}", game.map, game.position);
            }
            (g.map != game.map || g.position != game.position).then_some(g)
        }
        // The shortest run of key presses from `start` to a way onto `goal`; the other ways on are not taken.
        fn solve(world: &World, start: &Game, goal: &str) -> (Game, Vec<Cell>) {
            let mut seen: HashMap<(String, Cell), ()> = HashMap::new();
            seen.insert((start.map.clone(), start.position), ());
            let mut queue = std::collections::VecDeque::from([(start.clone(), Vec::<Cell>::new())]);
            while let Some((game, path)) = queue.pop_front() {
                for d in [NORTH, SOUTH, EAST, WEST] {
                    let Some(next) = press(world, &game, d) else { continue };
                    let mut path = path.clone();
                    path.push(d);
                    if next.map == goal {
                        return (next, path);
                    }
                    if next.map == game.map && seen.insert((next.map.clone(), next.position), ()).is_none() {
                        queue.push_back((next, path));
                    }
                }
            }
            panic!("no way from {} {:?} to {goal} in {} places", start.map, start.position, seen.len());
        }
        let mut game = Game::new(&world, "rocket_hideout_b1f");
        game.position = world.map("rocket_hideout_b1f").warps.iter().find(|w| w.map == "rocket_hideout_b2f").unwrap().at;
        game.arrive(&world);
        assert_eq!(game.map, "rocket_hideout_b2f");
        // B2F's way down to B3F stands a few cells from where B1F's stairs come out (FireRed's own layout: the arrows guard the
        // rooms to the west and south, not this stairway), so this solve needs no slide; the named slides below are the proof of the floor.
        let (b3f, path) = solve(&world, &game, "rocket_hideout_b3f");
        eprintln!("B2F: {} presses", path.len());
        let (b4f, path) = solve(&world, &b3f, "rocket_hideout_b4f");
        eprintln!("B3F: {} presses", path.len());
        assert_eq!(b4f.map, "rocket_hideout_b4f");

        // Named slides, worked out from the data and FireRed's rule (field_player_avatar.c): the key pressed on `from` steps on the
        // arrow, which carries him the way it points, over plain floor, on to the next arrow (`second`, if there is one), until a
        // stopping tile (0x58) holds him. (map, from cell, key, first arrow and its behaviour, second arrow, the stopping cell.)
        let cases: [(&str, Cell, Cell, (Cell, u16), Option<(Cell, u16)>, Cell); 5] = [
            // One west arrow: east onto it, back west over (2, 4), held at the stop (1, 4).
            ("rocket_hideout_b2f", Cell(2, 4), EAST, (Cell(3, 4), 0x55), None, Cell(1, 4)),
            // The chain of two (both west arrows): from (6, 4) east onto (7, 4), west over plain floor, on over (3, 4), held at (1, 4).
            ("rocket_hideout_b2f", Cell(6, 4), EAST, (Cell(7, 4), 0x55), Some((Cell(3, 4), 0x55)), Cell(1, 4)),
            // The chain that turns: south onto (12, 5) (a south arrow), and (12, 7) (an east arrow) turns him to the stop (13, 7).
            ("rocket_hideout_b2f", Cell(12, 4), SOUTH, (Cell(12, 5), 0x57), Some((Cell(12, 7), 0x54)), Cell(13, 7)),
            // B3F: south onto (6, 9), an east arrow, over (7, 9), held at (8, 9).
            ("rocket_hideout_b3f", Cell(6, 8), SOUTH, (Cell(6, 9), 0x54), None, Cell(8, 9)),
            // B3F's chain: south onto (4, 15) (east), over (5, 15), north at (6, 15) (a north arrow), east again at (6, 13), held at (10, 13).
            ("rocket_hideout_b3f", Cell(4, 14), SOUTH, (Cell(4, 15), 0x54), Some((Cell(6, 15), 0x56)), Cell(10, 13)),
        ];
        for (map, from, key, (arrow, behavior), second, stop) in cases {
            let m = world.map(map);
            assert_eq!(m.behavior(arrow), behavior, "{map} {arrow:?}");
            if let Some((cell, b)) = second {
                assert_eq!(m.behavior(cell), b, "{map} {cell:?}");
            }
            assert_eq!(m.behavior(stop), MB_STOP_SPINNING, "{map} {stop:?}");
            assert_eq!(from.offset(key), arrow, "{map}: the key from {from:?} steps on the arrow");
            let mut g = Game::new(&world, map);
            g.position = from;
            g.elevation = m.elevation(from);
            let g = press(&world, &g, key).unwrap_or_else(|| panic!("{map} {from:?} {key:?} did not move"));
            assert_eq!((g.map.as_str(), g.position), (map, stop), "{map}: {key:?} from {from:?}");
            assert!(!g.spinning());
        }
    }

    /// R-4: the lifts, one mechanism, through the scripts of FireRed. From a floor of the store the way into the lift remembers the
    /// floor; the lift's script (the specials of lift.rs and `setdynamicwarp`) sends the doors to the floor chosen; the doors
    /// take him there. The Hideout's lift does nothing before the LIFT KEY's script has set its flag, then takes him to B4F.
    #[test]
    fn the_stores_lift_and_the_hideouts_lift_ride_the_one_mechanism() {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let world = world();
        let (field, core, actors) = (FieldData::source(), crate::core::Data::source(), crate::actors::Data::source());
        let mut state = crate::core::State::new(&core, 1, 2);
        // A script as the field runs it: the lift's specials and `setdynamicwarp` as the field answers them, the list answered by `row`.
        // Returns how many lists were asked.
        let run = |game: &mut Game, state: &mut crate::core::State, label: &str, row: u16| -> usize {
            let mut vm = Vm::start(&field, label).unwrap();
            let mut asked = 0;
            for _ in 0..4096 {
                match vm.run(&field, &core, state, 64).unwrap_or_else(|e| panic!("{label}: {e}")) {
                    Step::End => return asked,
                    Step::Budget => {}
                    Step::Host(Host::Choice(_)) => {
                        asked += 1;
                        state.events.var_set(crate::choice_list::VAR_RESULT, row).unwrap();
                    }
                    Step::Host(Host::DynamicWarp { map, x, y }) => {
                        game.dynamic_warp = Some((actors.map_id(map).unwrap().to_string(), Cell(i32::from(x), i32::from(y))));
                    }
                    Step::Host(Host::Special { name, destination }) => {
                        let map = game.dynamic_warp.as_ref().map(|(m, _)| m.as_str());
                        crate::lift::special(&name, destination, map, state).unwrap();
                    }
                    Step::Host(_) => {}
                }
            }
            panic!("{label} did not end")
        };
        // Into the lift from `floor`'s door.
        let enter = |floor: &str, lift: &str| -> Game {
            let mut game = Game::new(&world, floor);
            let door = world.map(floor).warps.iter().find(|w| w.map == lift).unwrap_or_else(|| panic!("{floor} has no way into {lift}")).at;
            game.position = door;
            game.arrive(&world);
            assert_eq!(game.map, lift);
            assert_eq!(game.dynamic_warp, Some((floor.to_string(), door)), "the way in remembers the floor it was taken from");
            game
        };
        // Out through the lift's doors.
        let leave = |game: &mut Game| {
            let door = world.map(&game.map).dynamic_warps[0];
            game.position = door;
            game.arrive(&world);
        };

        // The store: from 4F up to 5F (row 0), then back down to 1F (row 4).
        let store = "celadon_dept_store_elevator";
        let mut game = enter("celadon_dept_store_4f", store);
        assert!(world.map(store).warps.is_empty() && world.map(store).dynamic_warps.len() == 2, "the lift's two doors are dynamic warps");
        assert_eq!(run(&mut game, &mut state, "CeladonCity_DepartmentStore_Elevator_EventScript_FloorSelect", 0), 1);
        assert_eq!(game.dynamic_warp.as_ref().map(|(m, _)| m.as_str()), Some("celadon_dept_store_5f"));
        assert_eq!(state.events.var_get(crate::lift::VAR_ELEVATOR_FLOOR).unwrap(), 8);
        leave(&mut game);
        assert_eq!(game.map, "celadon_dept_store_5f");
        let mut game = enter("celadon_dept_store_5f", store);
        assert_eq!(run(&mut game, &mut state, "CeladonCity_DepartmentStore_Elevator_EventScript_FloorSelect", 4), 1);
        leave(&mut game);
        assert_eq!(game.map, "celadon_dept_store_1f");

        // The Hideout: shut without the key (no list, the doors stay as the way in set them), open with it.
        let hideout = "rocket_hideout_elevator";
        let mut game = enter("rocket_hideout_b2f", hideout);
        let before = game.dynamic_warp.clone();
        assert_eq!(run(&mut game, &mut state, "RocketHideout_Elevator_EventScript_FloorSelect", 2), 0, "no key: no list");
        assert_eq!(game.dynamic_warp, before);
        assert!(!state.events.flag_get(crate::lift::FLAG_CAN_USE_ROCKET_HIDEOUT_LIFT));
        run(&mut game, &mut state, "RocketHideout_B4F_EventScript_LiftKey", 0);
        assert!(state.events.flag_get(crate::lift::FLAG_CAN_USE_ROCKET_HIDEOUT_LIFT), "the LIFT KEY's script sets its flag");
        state.events.flag_clear(0x02); // FLAG_TEMP_2 is a map's: the lift asks the floor again on a new visit
        assert_eq!(run(&mut game, &mut state, "RocketHideout_Elevator_EventScript_FloorSelect", 2), 1);
        leave(&mut game);
        assert_eq!(game.map, "rocket_hideout_b4f");

        // Silph Co. (0.19.0): the list's rows run 11F (row 0) to 1F (row 10); the cursor opens on the row of the floor the player came
        // from (InitElevatorFloorSelectMenuPos: 3F is scroll 4 and cursor 4 = row 8); 3F up to 11F, then down to 1F, then 1F again (no ride).
        let silph = "silph_co_elevator";
        let mut game = enter("silph_co_3f", silph);
        assert_eq!(crate::lift::menu_row(game.dynamic_warp.as_ref().map(|(m, _)| m.as_str())), 8);
        assert_eq!(run(&mut game, &mut state, "SilphCo_Elevator_EventScript_FloorSelect", 0), 1);
        assert_eq!(state.events.var_get(crate::lift::VAR_ELEVATOR_FLOOR).unwrap(), 14, "11F is floor 14 of the name table");
        leave(&mut game);
        assert_eq!((game.map.as_str(), game.position), ("silph_co_11f", Cell(13, 4)), "SilphCo_Elevator_EventScript_To11F's setdynamicwarp (13, 3), whose door the player steps out of to the south");
        state.events.flag_clear(0x02);
        let mut game = enter("silph_co_11f", silph);
        assert_eq!(run(&mut game, &mut state, "SilphCo_Elevator_EventScript_FloorSelect", 10), 1);
        assert_eq!(state.events.var_get(crate::lift::VAR_ELEVATOR_FLOOR).unwrap(), 4);
        leave(&mut game);
        assert_eq!((game.map.as_str(), game.position), ("silph_co_1f", Cell(22, 4)));
        state.events.flag_clear(0x02);
        let mut game = enter("silph_co_1f", silph);
        assert_eq!(run(&mut game, &mut state, "SilphCo_Elevator_EventScript_FloorSelect", 10), 1);
        leave(&mut game);
        assert_eq!(game.map, "silph_co_1f", "the floor he is on takes him back to it");
    }

    /// 0.19.0 (silphco_doors.inc): a Silph Co. door stays shut until the CARD KEY has been taken from 5F's item ball (the door script's
    /// own test is the key's hide flag), then the player's reading of the door says it is open, sets the floor's door flag and opens the
    /// barrier (setmetatile on the door's cells); read again it only says it is open.
    #[test]
    fn a_silph_door_opens_once_the_card_key_is_taken() {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let mut state = crate::core::State::new(&core, 1, 2);
        // Runs a script to its end as the field would, the lines and the metatiles it asks for collected.
        let run = |state: &mut crate::core::State, label: &str| -> Vec<(u16, u16)> {
            let mut vm = Vm::start(&field, label).unwrap();
            let mut tiles = Vec::new();
            for _ in 0..4096 {
                match vm.run(&field, &core, state, 64).unwrap_or_else(|e| panic!("{label}: {e}")) {
                    Step::End => return tiles,
                    Step::Budget => {}
                    Step::Host(Host::SetMetatile { x, y, .. }) => tiles.push((x, y)),
                    Step::Host(Host::Special { name, destination }) => {
                        // The door's flag is set by FireRed's SetHiddenItemFlag (the flag in VAR_0x8004), in the one place the field uses.
                        crate::field::item_special(&name, destination, &mut Default::default(), &core, state);
                    }
                    Step::Host(_) => {}
                }
            }
            panic!("{label} did not end")
        };
        let door = crate::own_scenes::term("FLAG_SILPH_2F_DOOR_1").unwrap().0 as u16;
        let tiles = run(&mut state, "SilphCo_2F_EventScript_Door1");
        assert!(tiles.is_empty() && !state.events.flag_get(door), "without the CARD KEY the door stays shut");
        // Taking the ball removes its object, and the field sets the object's hide flag (map.json: FLAG_HIDE_SILPH_CO_5F_CARD_KEY).
        state.events.flag_set(crate::own_scenes::term("FLAG_HIDE_SILPH_CO_5F_CARD_KEY").unwrap().0 as u16);
        let tiles = run(&mut state, "SilphCo_2F_EventScript_Door1");
        assert!(state.events.flag_get(door), "with the CARD KEY the door's flag is set");
        for cell in [(5, 8), (6, 8), (5, 9), (6, 9), (6, 10)] {
            assert!(tiles.contains(&cell), "EventScript_Open2FDoor1 sets the metatile at {cell:?}: {tiles:?}");
        }
        let tiles = run(&mut state, "SilphCo_2F_EventScript_Door1");
        assert!(tiles.is_empty(), "an open door is only said to be open");
    }

    /// 0.19.0 (PowerPlant/scripts.inc EventScript_Zapdos, E7): talking to ZAPDOS makes the level 50 wild battle and `special
    /// StartLegendaryBattle` starts it as a scripted wild battle; the bird is only marked fought (FLAG_FOUGHT_ZAPDOS) once the battle
    /// has been left without a win or a run, as the script says.
    #[test]
    fn zapdos_is_a_level_50_scripted_wild_battle() {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let mut state = crate::core::State::new(&core, 1, 2);
        let mut vm = Vm::start(&field, "PowerPlant_EventScript_Zapdos").unwrap();
        let mut battle = false;
        for _ in 0..4096 {
            match vm.run(&field, &core, &mut state, 64).unwrap() {
                // `special StartLegendaryBattle` is what starts it (PowerPlant/scripts.inc), the field's answer being the battle `setwildbattle` made.
                Step::Host(Host::Special { name, .. }) if name == "StartLegendaryBattle" => {
                    battle = true;
                    break;
                }
                Step::End => break,
                _ => {}
            }
        }
        assert!(battle, "StartLegendaryBattle starts the battle");
        let zapdos = *core.ids.get("SPECIES_ZAPDOS").unwrap();
        assert_eq!(vm.wild.map(|(species, level, _)| (species, level)), Some((zapdos, 50)));
        assert!(!state.events.flag_get(FLAG_FOUGHT_ZAPDOS), "not fought before the battle is over");
    }

    /// 0.24.0 (CeruleanCave_B1F/scripts.inc EventScript_Mewtwo, both presets: MEWTWO is on FireRed's own cartridge): runs the script (or
    /// another of the map's) with the battle ending as `outcome` (B_OUTCOME_*): the legendary battle it starts, the objects it removes
    /// and the flags it leaves, through the runner.
    struct MewtwoRun {
        state: crate::core::State,
        battle: Option<(u16, u32)>,
        removed: usize,
        shown: Vec<u32>,
    }
    fn mewtwo_run(label: &str, outcome: u16, setup: impl FnOnce(&mut crate::core::State)) -> MewtwoRun {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let mut state = crate::core::State::new(&core, 1, 2);
        setup(&mut state);
        let mut vm = Vm::start(&field, label).unwrap();
        let mut run = MewtwoRun { state: crate::core::State::new(&core, 1, 2), battle: None, removed: 0, shown: Vec::new() };
        for _ in 0..4096 {
            match vm.run(&field, &core, &mut state, 64).unwrap() {
                Step::End => break,
                Step::Host(Host::DoWildBattle) => run.battle = vm.wild.map(|(species, level, _)| (species, u32::from(level))),
                Step::Host(Host::Special { name, .. }) if name == "StartLegendaryBattle" => run.battle = vm.wild.map(|(species, level, _)| (species, u32::from(level))),
                Step::Host(Host::Special { name, destination }) => {
                    let value = if name == "GetBattleOutcome" { outcome } else { 0 };
                    state.events.var_set(destination.unwrap_or(0x800d), value).unwrap();
                }
                Step::Host(Host::Object { command, .. }) if command == "removeobject" => run.removed += 1,
                Step::Host(Host::Message(a)) => run.shown.push(a),
                _ => {}
            }
        }
        run.state = state;
        run
    }
    // FireRed's own flags (include/constants/flags.h): game-flags.json holds only the game's added ones.
    const FLAG_HIDE_CERULEAN_CAVE_GUARD: u16 = 0x05C;
    const FLAG_HIDE_MEWTWO: u16 = 0x081;
    const FLAG_FOUGHT_MEWTWO: u16 = 0x2BC;
    const FLAG_FOUGHT_ZAPDOS: u16 = 0x2BF;
    const FLAG_SYS_SPECIAL_WILD_BATTLE: u16 = 0x807;
    const B_OUTCOME_WON: u16 = 1;
    const B_OUTCOME_LOST: u16 = 2;
    const B_OUTCOME_RAN: u16 = 4;
    const B_OUTCOME_PLAYER_TELEPORTED: u16 = 5;
    const B_OUTCOME_CAUGHT: u16 = 7;

    /// MEWTWO is a level 70 legendary battle (StartLegendaryBattle: the blur and MUS_VS_MEWTWO), and the script ends as FireRed's does
    /// for each way the battle can end: caught or lost leaves FLAG_FOUGHT_MEWTWO set and (caught) the map's OnResume removes it; beaten
    /// sets it and removes it; run from (or teleported away) it flies off and is NOT marked fought, so it is back on the next entry.
    #[test]
    fn mewtwo_is_a_level_70_legendary_battle_and_leaves_as_firered_does() {
        let core = crate::core::Data::source();
        let mewtwo = core.ids["SPECIES_MEWTWO"];
        let fought = FLAG_FOUGHT_MEWTWO;
        let script = "CeruleanCave_B1F_EventScript_Mewtwo";
        let field = crate::field::Data::source();
        for (name, outcome, flagged, removed) in [("caught", B_OUTCOME_CAUGHT, true, 0), ("beaten", B_OUTCOME_WON, true, 1), ("lost", B_OUTCOME_LOST, true, 0), ("run", B_OUTCOME_RAN, false, 1), ("teleported", B_OUTCOME_PLAYER_TELEPORTED, false, 1)] {
            let r = mewtwo_run(script, outcome, |_| {});
            assert_eq!(r.battle, Some((mewtwo, 70)), "{name}: the legendary battle with MEWTWO at level 70");
            assert_eq!((r.state.events.flag_get(fought), r.removed), (flagged, removed), "{name}");
            assert_eq!(r.shown.contains(&field.labels["Text_MonFlewAway"]), !flagged, "{name}: it flies away only when run from");
            assert!(!r.state.events.flag_get(FLAG_SYS_SPECIAL_WILD_BATTLE), "{name}: cleared after the battle");
        }
        // The map's OnResume (FLAG_SYS_SPECIAL_WILD_BATTLE set): only a catch removes MEWTWO.
        let special = FLAG_SYS_SPECIAL_WILD_BATTLE;
        for (outcome, removed) in [(B_OUTCOME_CAUGHT, 1), (B_OUTCOME_WON, 0), (B_OUTCOME_RAN, 0)] {
            let r = mewtwo_run("CeruleanCave_B1F_EventScript_TryRemoveMewtwo", outcome, |s| {
                s.events.flag_set(special);
            });
            assert_eq!(r.removed, removed, "OnResume after outcome {outcome}");
        }
        // The entry script (OnTransition): MEWTWO is shown (its hide flag cleared) until it has been fought; gone for good after (D-134).
        let hide = FLAG_HIDE_MEWTWO;
        let fresh = mewtwo_run("CeruleanCave_B1F_OnTransition", 0, |s| {
            s.events.flag_set(hide);
        });
        assert!(!fresh.state.events.flag_get(hide), "not fought yet: MEWTWO is there");
        let after = mewtwo_run("CeruleanCave_B1F_OnTransition", 0, |s| {
            s.events.flag_set(hide);
            s.events.flag_set(fought);
        });
        assert!(after.state.events.flag_get(hide), "fought: MEWTWO stays gone");
    }

    /// Cerulean Cave as FireRed has it: the 1F, 2F and B1F are joined by FireRed's own warps (each way back paired), the guard stands on the
    /// only cell that reaches the door in Cerulean City until FLAG_HIDE_CERULEAN_CAVE_GUARD is set (FireRed's own flag; the Sevii story
    /// sets it with FLAG_SYS_CAN_LINK_WITH_RS), MEWTWO waits on the B1F, and the cave's items, hidden item and wild tables are all there.
    #[test]
    fn cerulean_cave_is_in_the_game_with_its_guard_items_and_wild_tables() {
        let w = world();
        for id in ["cerulean_cave_1f", "cerulean_cave_2f", "cerulean_cave_b1f"] {
            for warp in &w.map(id).warps {
                let back = w.map(&warp.map).warps.iter().find(|x| x.at == warp.to);
                assert_eq!(back.map(|x| x.map.as_str()), Some(id), "{id} -> {} {:?}", warp.map, warp.to);
            }
        }
        let door = w.map("cerulean").warps.iter().find(|x| x.map == "cerulean_cave_1f").expect("Cerulean City's cave door");
        let actors = crate::actors::Data::source();
        let guard = actors.maps["cerulean"].objects.iter().find(|o| o.script == "CeruleanCity_EventScript_CeruleanCaveGuard").expect("the guard");
        assert_eq!(guard.flag, FLAG_HIDE_CERULEAN_CAVE_GUARD, "he is there until FireRed's own flag hides him");
        assert_eq!(guard.at, door.at.offset(Cell(0, 1)), "he stands in front of the door");
        let city = w.map("cerulean");
        let open: Vec<Cell> = [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)].into_iter().map(|d| door.at.offset(d)).filter(|c| city.terrain_walkable(*c)).collect();
        assert_eq!(open, [guard.at], "the guard's cell is the only way to the door");
        // The items: the balls by script, the hidden Ultra Ball of the 1F.
        let balls = |id: &str| actors.maps[id].objects.iter().filter(|o| o.script.contains("_EventScript_Item")).map(|o| o.script.rsplit("_EventScript_").next().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(balls("cerulean_cave_1f"), ["ItemNugget", "ItemFullRestore", "ItemMaxElixir"]);
        assert_eq!(balls("cerulean_cave_2f"), ["ItemPPUp", "ItemUltraBall", "ItemFullRestore"]);
        assert_eq!(balls("cerulean_cave_b1f"), ["ItemUltraBall", "ItemMaxRevive"]);
        assert_eq!(actors.maps["cerulean_cave_1f"].hidden.iter().map(|h| h.item.as_str()).collect::<Vec<_>>(), ["ITEM_ULTRA_BALL"]);
        // MEWTWO stands on the B1F, hidden by FLAG_HIDE_MEWTWO, with its script.
        let mewtwo = actors.maps["cerulean_cave_b1f"].objects.iter().find(|o| o.script == "CeruleanCave_B1F_EventScript_Mewtwo").expect("MEWTWO");
        assert_eq!((mewtwo.at, mewtwo.flag), (Cell(7, 12), FLAG_HIDE_MEWTWO));
        // The wild tables: land, water, rock smash and fishing on the floors FireRed gives them.
        let wild = crate::encounter::Data::source();
        for (id, water) in [("cerulean_cave_1f", true), ("cerulean_cave_2f", false), ("cerulean_cave_b1f", true)] {
            let e = &wild.encounters[id];
            assert!(e.land.is_some() && e.rock_smash.is_some(), "{id}: land and rock smash");
            assert_eq!((e.water.is_some(), e.fishing.is_some()), (water, water), "{id}: water and fishing where FireRed gives them");
        }
    }
