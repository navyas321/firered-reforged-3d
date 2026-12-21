//! MA-W (D-374, BL-3149; design BATTLE-modern-added-moves.md MM-11, MM-13 and section 4): the moves later games
//! added reach the game. Each has a number in the game's tables (saves hold it), its name and a line for the
//! screens, and every kind numbered 1 to 386 learns by the newest games' level-up list it has (D-1277) under MODERN BATTLES. Every row comes
//! from Modern's shipped table (data/modern.json, made by tools/import_modern.py from the pinned source); nothing of
//! another game's text is shipped: the lines below are written for this game.
//!
//! The gate stays the engine's (engine::claims, E-1c): a move here is only offered or used once the engine claims it
//! under the save's rules; until then it is owed, as an unopened FireRed move is.
use crate::battle::modern_table;
use std::collections::HashMap;

/// FireRed's last move (MOVE_PSYCHO_BOOST): every added move is numbered above it.
pub const FIRERED_LAST: u16 = 354;

/// The number rule (MA-W point 1): an added move's number in the game's tables is the move's own number in the shipped
/// table (`num`: the simulator's national move number, the same in every later game). Every move FireRed lacks has one
/// above FireRed's 354, and no two moves share one, so a move's number never depends on which other rows the table
/// holds: a row added later takes its own number and moves no other. Saves hold these numbers. None for a row whose
/// number breaks the rule (the import is then wrong; `add_to` stops on it).
pub fn number(row: &serde_json::Value) -> Option<u16> {
    let n = row["num"].as_u64()?;
    (n > u64::from(FIRERED_LAST) && n < u64::from(u16::MAX)).then_some(n as u16)
}

/// The added moves' lines for the Summary's MOVES page and REMEMBER MOVES (MM-11): one line each in FireRed's short
/// style, written for this game (no game's text), at most FireRed's longest line (78 characters). Let's Go's added
/// moves, then the rest of the added moves (the newest level-up lists' and Brilliant Diamond's): every added move has one.
pub const DESCRIPTIONS: &[(&str, &str)] = &[
    ("MOVE_AIR_SLASH", "The foe is struck with a blade of air. It may make the foe flinch."),
    ("MOVE_AQUA_JET", "The user lunges at the foe at high speed. It is sure to strike first."),
    ("MOVE_BUG_BUZZ", "The user buzzes to make a damaging sound wave. It may lower SP. DEF."),
    ("MOVE_CELEBRATE", "The POKéMON is delighted and celebrates with its TRAINER."),
    ("MOVE_CLEAR_SMOG", "The foe is hit with a clear smog that undoes all of its stat changes."),
    ("MOVE_DARK_PULSE", "The user lets out a wave of dark thoughts. It may make the foe flinch."),
    ("MOVE_DAZZLING_GLEAM", "The user flashes a strong, dazzling light to damage the foe."),
    ("MOVE_DRAGON_PULSE", "The foe is hit by a shock wave sent from the user's open mouth."),
    ("MOVE_DRAGON_TAIL", "Strikes last and knocks the foe away, forcing it out of the battle."),
    ("MOVE_DRILL_RUN", "The user spins like a drill to attack. It has a high critical-hit ratio."),
    ("MOVE_FEINT", "An attack that hits a foe using PROTECT or DETECT and lifts the effect."),
    ("MOVE_FLARE_BLITZ", "A fiery charge that may burn the foe. The user is also hurt by recoil."),
    ("MOVE_FLASH_CANNON", "Light energy is fired at the foe. It may lower the foe's SP. DEF."),
    ("MOVE_FOUL_PLAY", "The foe's own strength is turned against it: its ATTACK sets the damage."),
    ("MOVE_ICE_SHARD", "Chunks of ice are hurled at the foe at high speed. It strikes first."),
    ("MOVE_MOONBLAST", "The power of the moon is used to attack. It may lower the foe's SP. ATK."),
    ("MOVE_NASTY_PLOT", "The user thinks up wicked plans to sharply raise its SP. ATK."),
    ("MOVE_PLAY_ROUGH", "The user plays rough with the foe. It may lower the foe's ATTACK."),
    ("MOVE_POISON_JAB", "The foe is stabbed with a poisoned arm or spike. It may poison the foe."),
    ("MOVE_POWER_WHIP", "The user whirls its vines or tentacles and lashes the foe hard."),
    ("MOVE_QUIVER_DANCE", "A light, mystic dance that raises SP. ATK, SP. DEF and SPEED."),
    ("MOVE_ROOST", "The user lands and rests its body. It restores up to half its max HP."),
    ("MOVE_SCALD", "Boiling water is shot at the foe. It may give the foe a burn."),
    ("MOVE_SHELL_SMASH", "Breaks its shell: sharply raises ATTACK, SP. ATK, SPEED; lowers defenses."),
    ("MOVE_STEALTH_ROCK", "Pointed stones float around the foe's side to hurt any POKéMON sent in."),
    ("MOVE_SUCKER_PUNCH", "Strikes first if the foe is readying an attack. It fails otherwise."),
    ("MOVE_U_TURN", "The user attacks, then hurries back to switch with a waiting POKéMON."),
    ("MOVE_X_SCISSOR", "The user slashes the foe with its scythes or claws crossed like scissors."),
    ("MOVE_ACID_SPRAY", "Spits a liquid that may sharply lower the foe's SP. DEF."),
    ("MOVE_ACROBATICS", "A nimble strike that hits harder if the user holds no item."),
    ("MOVE_ACUPRESSURE", "The user presses a pressure point to sharply raise one of its stats."),
    ("MOVE_AFTER_YOU", "The user helps the target and makes it move right after the user."),
    ("MOVE_ALLY_SWITCH", "The user trades places with an ally. It always goes first."),
    ("MOVE_AQUA_RING", "A veil of water restores a little HP every turn."),
    ("MOVE_AQUA_TAIL", "The user attacks by swinging its tail as if it were a wave."),
    ("MOVE_ASSURANCE", "Hits twice as hard if the foe has already been hurt this turn."),
    ("MOVE_AURORA_VEIL", "A veil that weakens damage to the user's side. Works only in hail or snow."),
    ("MOVE_AUTOTOMIZE", "The user sheds weight to sharply raise its SPEED."),
    ("MOVE_AVALANCHE", "Hits twice as hard if the user was hurt first. It strikes late."),
    ("MOVE_BABY_DOLL_EYES", "The user stares with big eyes to lower the foe's ATTACK. Strikes first."),
    ("MOVE_BELCH", "The user lets out a damaging belch. It works only after eating a BERRY."),
    ("MOVE_BOOMBURST", "A deafening blast of sound that damages everything around the user."),
    ("MOVE_BRAVE_BIRD", "The user dives at the foe at full power. It is hurt by recoil."),
    ("MOVE_BRINE", "Hits twice as hard if the foe's HP is down to half or less."),
    ("MOVE_BUG_BITE", "The user bites the foe and eats any BERRY it holds."),
    ("MOVE_BULLDOZE", "The user stomps the ground, hitting all around and lowering SPEED."),
    ("MOVE_BULLET_PUNCH", "The user strikes with a hard punch. It is sure to strike first."),
    ("MOVE_BURN_UP", "The user burns itself out. Its FIRE type is lost after the attack."),
    ("MOVE_CHARGE_BEAM", "A beam of electricity that may raise the user's SP. ATK."),
    ("MOVE_CIRCLE_THROW", "The foe is thrown and a waiting POKéMON is dragged in. Strikes last."),
    ("MOVE_CLOSE_COMBAT", "An all-out brawl that lowers the user's DEFENSE and SP. DEF."),
    ("MOVE_COIL", "The user coils up to raise its ATTACK, DEFENSE and accuracy."),
    ("MOVE_COPYCAT", "The user copies the move used just before it by any POKéMON."),
    ("MOVE_COTTON_GUARD", "The user wraps itself in cotton to drastically raise its DEFENSE."),
    ("MOVE_CROSS_POISON", "A slash that may poison the foe. It has a high critical-hit ratio."),
    ("MOVE_DEFOG", "A strong wind lowers the foe's evasion and clears hazards from the field."),
    ("MOVE_DISARMING_VOICE", "A charming cry that damages the foe. It never misses."),
    ("MOVE_DISCHARGE", "A flare of electricity hits all around the user. It may paralyze."),
    ("MOVE_DOUBLE_HIT", "The user slams the foe with a tail or vine two times in a row."),
    ("MOVE_DRACO_METEOR", "Comets fall on the foe. The user's SP. ATK falls sharply after."),
    ("MOVE_DRAGON_ASCENT", "The user soars and strikes. It lowers the user's DEFENSE and SP. DEF."),
    ("MOVE_DRAGON_HAMMER", "The user swings its whole body like a hammer to hit the foe."),
    ("MOVE_DRAGON_RUSH", "The user tackles with menace. It may make the foe flinch."),
    ("MOVE_DRAINING_KISS", "A kiss that damages the foe. The user recovers most of the damage as HP."),
    ("MOVE_DRAIN_PUNCH", "A punch that damages the foe. The user recovers half of it as HP."),
    ("MOVE_DUAL_CHOP", "The user attacks with brutal hits, striking the foe two times in a row."),
    ("MOVE_EARTH_POWER", "The ground erupts under the foe. It may lower the foe's SP. DEF."),
    ("MOVE_ECHOED_VOICE", "A cry that grows stronger when used again each turn."),
    ("MOVE_EERIE_IMPULSE", "An eerie pulse sharply lowers the foe's SP. ATK."),
    ("MOVE_ELECTRIC_TERRAIN", "Electricity covers the field for five turns. Nobody falls asleep."),
    ("MOVE_ELECTRO_BALL", "Hits harder the faster the user is than the foe."),
    ("MOVE_ENERGY_BALL", "A ball of natural energy that may lower the foe's SP. DEF."),
    ("MOVE_ENTRAINMENT", "The user dances to make the foe's ability the same as its own."),
    ("MOVE_FAIRY_WIND", "The user stirs up a fairy wind and strikes the foe with it."),
    ("MOVE_FELL_STINGER", "If this move knocks out the foe, the user's ATTACK rises sharply."),
    ("MOVE_FINAL_GAMBIT", "The user risks everything: it faints and deals damage equal to its HP."),
    ("MOVE_FIRE_FANG", "The user bites with flame-cloaked fangs. It may burn or make the foe flinch."),
    ("MOVE_FLAME_CHARGE", "The user cloaks itself in flame and charges. It raises the user's SPEED."),
    ("MOVE_FLING", "The user flings its held item at the foe. Power depends on the item."),
    ("MOVE_FLOWER_SHIELD", "A flower shield raises the DEFENSE of every GRASS-type POKéMON."),
    ("MOVE_FOCUS_BLAST", "The user focuses its mind and blasts the foe. It may lower SP. DEF."),
    ("MOVE_FORCE_PALM", "The foe is hit with a shock wave from the palm. It may paralyze."),
    ("MOVE_FREEZE_DRY", "The foe is chilled to the bone. It may freeze and is strong against WATER."),
    ("MOVE_FROST_BREATH", "A cold breath that always lands a critical hit on the foe."),
    ("MOVE_GASTRO_ACID", "Stomach acid is spat out. The foe's ability stops working."),
    ("MOVE_GIGA_IMPACT", "The user charges with all its power. It must rest on the next turn."),
    ("MOVE_GRASSY_TERRAIN", "Grass covers the field for five turns, healing POKéMON a little each turn."),
    ("MOVE_GRASS_KNOT", "A snare of grass trips the foe. It hurts a heavier foe more."),
    ("MOVE_GRAVITY", "Gravity grows for five turns. Flying POKéMON and levitation fail."),
    ("MOVE_GUARD_SPLIT", "The user shares its DEFENSE and SP. DEF with the foe by averaging them."),
    ("MOVE_GUARD_SWAP", "The user and the foe swap their DEFENSE and SP. DEF changes."),
    ("MOVE_GUNK_SHOT", "The user shoots filthy garbage at the foe. It may poison the foe."),
    ("MOVE_GYRO_BALL", "Hits harder the slower the user is than the foe."),
    ("MOVE_HAMMER_ARM", "The user swings a strong fist like a hammer. It lowers the user's SPEED."),
    ("MOVE_HEAD_SMASH", "A life-risking headbutt with very strong recoil damage."),
    ("MOVE_HEALING_WISH", "The user faints and a waiting POKéMON is fully healed."),
    ("MOVE_HEAL_PULSE", "The user emits a healing pulse that restores half of the target's HP."),
    ("MOVE_HEAVY_SLAM", "The user slams the foe. It hits harder the heavier the user is."),
    ("MOVE_HEX", "Hits twice as hard if the foe has a status problem."),
    ("MOVE_HIGH_HORSEPOWER", "The user fiercely attacks the foe with its full body."),
    ("MOVE_HONE_CLAWS", "The user sharpens its claws to raise its ATTACK and accuracy."),
    ("MOVE_HURRICANE", "Wraps the foe in a fierce wind. It may confuse the foe."),
    ("MOVE_ICE_FANG", "The user bites with cold-infused fangs. It may freeze or make the foe flinch."),
    ("MOVE_ICICLE_CRASH", "The user attacks by blasting icicles. It may make the foe flinch."),
    ("MOVE_INCINERATE", "The foe is burned with fire. A BERRY or gem it holds is burned up."),
    ("MOVE_INFERNO", "The foe is engulfed in intense fire. It is sure to burn the foe."),
    ("MOVE_INFESTATION", "The foe is infested and attacked for four to five turns."),
    ("MOVE_IRON_HEAD", "The user slams the foe with a hard head. It may make the foe flinch."),
    ("MOVE_LASER_FOCUS", "The user focuses its mind. Its next attack is sure to be a critical hit."),
    ("MOVE_LAST_RESORT", "Works only after the user has used all its other moves."),
    ("MOVE_LAVA_PLUME", "Scarlet flames torch all around the user. It may burn them."),
    ("MOVE_LEAFAGE", "The user attacks by pelting the foe with leaves."),
    ("MOVE_LEAF_STORM", "A storm of sharp leaves. The user's SP. ATK falls sharply after."),
    ("MOVE_LEAF_TORNADO", "A whirl of leaves hits the foe. It may lower the foe's accuracy."),
    ("MOVE_LIFE_DEW", "The user scatters water that restores the HP of itself and its allies."),
    ("MOVE_LIQUIDATION", "A blast of water that may lower the foe's DEFENSE."),
    ("MOVE_LOW_SWEEP", "A low attack at the foe's legs that lowers its SPEED."),
    ("MOVE_LUNGE", "The user makes a lunge at the foe. It lowers the foe's ATTACK."),
    ("MOVE_MAGIC_ROOM", "A bizarre area forms for five turns. Held items stop working."),
    ("MOVE_MAGNETIC_FLUX", "Raises DEFENSE and SP. DEF of allies with PLUS or MINUS."),
    ("MOVE_MAGNET_RISE", "The user floats on electromagnetism for five turns. GROUND moves miss."),
    ("MOVE_METAL_BURST", "Returns 1.5 times the damage the user last took from the foe."),
    ("MOVE_MISTY_TERRAIN", "Mist covers the field for five turns. DRAGON moves are weakened."),
    ("MOVE_NIGHT_SLASH", "The user slashes the instant it can. It has a high critical-hit ratio."),
    ("MOVE_NOBLE_ROAR", "The user roars to lower the foe's ATTACK and SP. ATK."),
    ("MOVE_NUZZLE", "The user rubs its electrified cheeks on the foe. It paralyzes the foe."),
    ("MOVE_ORIGIN_PULSE", "The user hits all foes with countless beams of light."),
    ("MOVE_PAYBACK", "Hits twice as hard if the user moves after the foe."),
    ("MOVE_PETAL_BLIZZARD", "A fierce blizzard of petals hits everything around the user."),
    ("MOVE_PHANTOM_FORCE", "The user vanishes, then strikes on the next turn. It ignores PROTECT."),
    ("MOVE_PLAY_NICE", "The user befriends the foe and lowers its ATTACK. It never misses."),
    ("MOVE_PLUCK", "The user pecks the foe and eats any BERRY it holds."),
    ("MOVE_POWER_GEM", "The user attacks with a ray of light that sparkles like a gem."),
    ("MOVE_POWER_SPLIT", "The user shares its ATTACK and SP. ATK with the foe by averaging them."),
    ("MOVE_POWER_SWAP", "The user and the foe swap their ATTACK and SP. ATK changes."),
    ("MOVE_POWER_TRICK", "The user swaps its own ATTACK and DEFENSE."),
    ("MOVE_POWER_UP_PUNCH", "Each hit with this fist raises the user's ATTACK."),
    ("MOVE_PRECIPICE_BLADES", "Fiery blades of stone rise from the ground and hit all foes."),
    ("MOVE_PSYCHO_CUT", "Tangible blades of psychic power. It has a high critical-hit ratio."),
    ("MOVE_PSYCHO_SHIFT", "The user passes its own status problem on to the foe."),
    ("MOVE_PSYSHOCK", "A strange wave hits the foe's physical DEFENSE instead of SP. DEF."),
    ("MOVE_QUASH", "The user suppresses the foe and makes it move last this turn."),
    ("MOVE_QUICK_GUARD", "Protects the user's side from priority moves for one turn."),
    ("MOVE_RAGE_POWDER", "The user scatters a powder to make the foes aim only at it."),
    ("MOVE_RAZOR_SHELL", "The user cuts with sharp shells. It may lower the foe's DEFENSE."),
    ("MOVE_REFLECT_TYPE", "The user takes on the same type as the foe."),
    ("MOVE_ROCK_CLIMB", "A charge that may confuse the foe."),
    ("MOVE_ROCK_POLISH", "The user polishes its body to sharply raise its SPEED."),
    ("MOVE_ROUND", "A song that hits harder when others use it in the same turn."),
    ("MOVE_SEED_BOMB", "The user slams a barrage of hard-shelled seeds down on the foe."),
    ("MOVE_SHADOW_CLAW", "The user slashes with a claw made of shadow. High critical-hit ratio."),
    ("MOVE_SHADOW_SNEAK", "The user extends its shadow and strikes. It is sure to strike first."),
    ("MOVE_SIMPLE_BEAM", "A mysterious beam makes the foe's ability SIMPLE."),
    ("MOVE_SMACK_DOWN", "The foe is knocked out of the air and loses its flying advantage."),
    ("MOVE_SNARL", "The user yells as if to vent frustration. It lowers the foe's SP. ATK."),
    ("MOVE_SOAK", "The user shoots water at the foe and makes it a WATER type."),
    ("MOVE_SPIKY_SHIELD", "Blocks any attack. Contact hurts the attacker. It may fail if repeated."),
    ("MOVE_STICKY_WEB", "A web is laid on the foe's side to lower the SPEED of arrivals."),
    ("MOVE_STOMPING_TANTRUM", "Hits twice as hard if the user's last move failed."),
    ("MOVE_STONE_EDGE", "Stabs the foe with sharpened stones. It has a high critical-hit ratio."),
    ("MOVE_STORED_POWER", "The user attacks with stored power. It hits harder with each stat raised."),
    ("MOVE_STRENGTH_SAP", "The user restores HP by the foe's ATTACK, then lowers the foe's ATTACK."),
    ("MOVE_STRUGGLE_BUG", "The user resists and attacks all foes. It lowers their SP. ATK."),
    ("MOVE_SWITCHEROO", "The user trades items with the foe faster than the eye can follow."),
    ("MOVE_TAILWIND", "A whirlwind blows for four turns and doubles the SPEED of the user's side."),
    ("MOVE_TEARFUL_LOOK", "The user gets teary eyed. It lowers the foe's ATTACK and SP. ATK."),
    ("MOVE_THROAT_CHOP", "A chop to the throat. The foe cannot use sound moves for two turns."),
    ("MOVE_THUNDER_FANG", "The user bites with electrified fangs. It may paralyze or make the foe flinch."),
    ("MOVE_TOXIC_SPIKES", "Poison spikes are laid on the foe's side to poison arrivals."),
    ("MOVE_TOXIC_THREAD", "Poison thread lowers the foe's SPEED and poisons it."),
    ("MOVE_TRICK_ROOM", "A bizarre area forms for five turns. The slowest POKéMON moves first."),
    ("MOVE_VACUUM_WAVE", "The user whirls its fists to send a wave. It is sure to strike first."),
    ("MOVE_VENOM_DRENCH", "Poisonous liquid lowers ATTACK, SP. ATK and SPEED of a poisoned foe."),
    ("MOVE_VENOSHOCK", "Hits twice as hard if the foe is poisoned."),
    ("MOVE_VOLT_SWITCH", "The user attacks, then hurries back to switch with a waiting POKéMON."),
    ("MOVE_WIDE_GUARD", "Protects the user's side from moves that hit many POKéMON for a turn."),
    ("MOVE_WILD_CHARGE", "The user rams the foe cloaked in electricity. Recoil hurts the user."),
    ("MOVE_WONDER_ROOM", "A bizarre area forms for five turns. DEFENSE and SP. DEF are swapped."),
    ("MOVE_WOOD_HAMMER", "The user slams its rugged body into the foe. Recoil hurts the user."),
    ("MOVE_WORK_UP", "The user is roused and its ATTACK and SP. ATK rise."),
    ("MOVE_WORRY_SEED", "A seed that causes worry makes the foe's ability INSOMNIA."),
    ("MOVE_ZEN_HEADBUTT", "The user focuses its willpower and rams the foe. It may make it flinch."),
    // D-1280: the Gen 9 moves the newest level-up lists give (the plain ones first; the eight that need engine code have their line here and are owed
    // at their levels until the engine builds them, NOT_ON_ENGINE below).
    ("MOVE_AURA_SPHERE", "The user fires a blast of aura. It is sure to hit."),
    ("MOVE_SMART_STRIKE", "The user stabs with a sharp horn. It is sure to hit."),
    ("MOVE_HYPER_DRILL", "A spinning horn pierces the foe, even through PROTECT."),
    ("MOVE_SLUDGE_WAVE", "A wave of filth washes over the foe. It may poison the foe."),
    ("MOVE_MYSTICAL_FIRE", "The user breathes a mystical fire. It lowers the foe's SP. ATK."),
    ("MOVE_DUAL_WINGBEAT", "The user slams the foe with its wings, twice in a row."),
    ("MOVE_TWIN_BEAM", "The user shoots mystical beams from both eyes. It hits twice."),
    ("MOVE_WAVE_CRASH", "The user wraps in water and charges. The user is hurt by recoil."),
    ("MOVE_HEADLONG_RUSH", "A full-body tackle. It lowers the user's DEFENSE and SP. DEF."),
    ("MOVE_STORM_THROW", "The user strikes the foe with a fierce blow. It is always a critical hit."),
    ("MOVE_PSYSTRIKE", "A wave of psychic power hits the foe's DEFENSE, not its SP. DEF."),
    ("MOVE_POWER_TRIP", "The user boasts its strength. It hits harder with each stat raised."),
    ("MOVE_AXE_KICK", "A heel drop that may confuse the foe. If it misses, the user is hurt."),
    ("MOVE_RETALIATE", "Hits twice as hard if a POKéMON on the user's side fainted last turn."),
    ("MOVE_RAGE_FIST", "A punch that grows stronger each time the user has been hit."),
    ("MOVE_COMEUPPANCE", "The user pays back, 1.5 times over, the last hit a foe dealt it this turn."),
    ("MOVE_RAGING_BULL", "A furious charge that also breaks REFLECT, LIGHT SCREEN and AURORA VEIL."),
    ("MOVE_SNOWSCAPE", "Snow falls for five turns. It raises the DEFENSE of ICE-type POKéMON."),
    ("MOVE_CHILLY_RECEPTION", "A bad joke makes it snow for five turns. The user then switches out."),
    ("MOVE_SHED_TAIL", "The user spends half its HP on a SUBSTITUTE for the POKéMON it switches to."),
];

/// The added moves (modern.json added_moves) the engine does not claim yet: their scripts reach a command not built. The ONE hand-kept list (the engine's
/// test and the battle screen both read it): a move leaves it when the engine builds it, and the engine test fails if it disagrees with what the engine
/// claims, either way. One name per line, sorted (a test checks), so two changes that each add or remove a move do not touch the same line.
/// D-1280: every Gen 9 level-up move is built (design/GEN9-EIGHT-MOVES.md); the list is empty and may not grow.
pub const NOT_ON_ENGINE: &[&str] = &[
];

/// Whether a move is one of the moves Modern adds (a row of the shipped table's `added_moves`).
pub fn is_added(id: &str) -> bool {
    modern_table()["added_moves"].get(id).is_some()
}

/// An added move's name in FireRed's capitals ("U-TURN"), from the shipped table; None for any other move.
pub fn name(id: &str) -> Option<&'static str> {
    modern_table()["added_moves"].get(id)?["name"].as_str()
}

/// Puts the added moves into the game's tables (core::Data::source): each one's number (`number`) under its constant
/// name, its PP, type, power, accuracy and priority as the screens read FireRed's (the shipped table's: an added move
/// has no FireRed numbers, so it shows these under either rule set), its name and its line; and Let's Go's level-up
/// lists (D-1277: the newest games', every kind 1 to 386), by the game's numbers, read only under MODERN BATTLES
/// (core::Data::level_up_moves). Err names a row that breaks the number rule or meets a number already taken.
pub fn add_to(data: &mut crate::core::Data) -> Result<(), String> {
    let table = modern_table();
    let added = table["added_moves"].as_object().ok_or("no added moves in Modern's table")?;
    let taken: HashMap<u16, String> = data.ids.iter().filter(|(k, _)| k.starts_with("MOVE_")).map(|(k, v)| (*v, k.clone())).collect();
    let descriptions: HashMap<&str, &str> = DESCRIPTIONS.iter().copied().collect();
    for (name, row) in added {
        let id = number(row).ok_or_else(|| format!("{name}: no number above {FIRERED_LAST}"))?;
        if let Some(other) = taken.get(&id) {
            return Err(format!("{name}: number {id} is {other}'s"));
        }
        if data.ids.insert(name.clone(), id).is_some() {
            return Err(format!("{name}: already a constant"));
        }
        let pp = row["pp"].as_u64().ok_or_else(|| format!("{name}: no PP"))? as u8;
        let ty = row["type"].as_i64().filter(|t| *t >= 0).ok_or_else(|| format!("{name}: no type number"))?;
        let mut fields = HashMap::new();
        fields.insert("type".to_string(), ty.to_string());
        fields.insert("power".to_string(), row["power"].as_u64().unwrap_or(0).to_string());
        // "Never misses" (null) is FireRed's accuracy 0, as battle::modern_numbers reads it.
        fields.insert("accuracy".to_string(), row["accuracy"].as_u64().unwrap_or(0).to_string());
        fields.insert("pp".to_string(), pp.to_string());
        fields.insert("priority".to_string(), row["priority"].as_i64().unwrap_or(0).to_string());
        data.moves.insert(id, crate::core::Move { pp, fields });
        let label = row["name"].as_str().map_or_else(|| name.trim_start_matches("MOVE_").replace('_', " "), str::to_string);
        data.text.move_names.insert(id.to_string(), label);
        if let Some(line) = descriptions.get(name.as_str()) {
            data.text.move_descriptions.insert(id.to_string(), (*line).to_string());
        }
    }
    for (kind, row) in table["species"].as_object().ok_or("no kinds in Modern's table")? {
        // D-457 (ST-1): a kind with the newest games' list (the three Kanto starter lines) learns by it, else Let's Go's.
        let Some(list) = row.get("newest_level_up").or_else(|| row.get("letsgo_level_up")).and_then(|l| l.as_array()) else { continue };
        let Some(&species) = data.ids.get(kind) else { continue };
        let mut out = Vec::with_capacity(list.len());
        for entry in list {
            let level = entry[0].as_u64().ok_or_else(|| format!("{kind}: a level-up row with no level"))? as u16;
            let mv = entry[1].as_str().ok_or_else(|| format!("{kind}: a level-up row with no move"))?;
            let id = *data.ids.get(mv).ok_or_else(|| format!("{kind}: {mv} has no number"))?;
            out.push([level, id]);
        }
        data.modern_learnsets.insert(species, out);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The one list of moves the engine does not claim is sorted, has no name twice, and names only added moves (so a merge of two changes that each
    /// touch a different line is still a valid list, and a typo is caught).
    #[test]
    fn the_not_on_engine_list_is_sorted_unique_and_added_moves_only() {
        let mut sorted: Vec<&str> = NOT_ON_ENGINE.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted, NOT_ON_ENGINE, "one name per line, sorted, no name twice");
        for m in NOT_ON_ENGINE {
            assert!(is_added(m), "{m} is no added move");
        }
    }

    /// MA-W point 1: every added move has a number above FireRed's 354 that no FireRed move or other added move has,
    /// and the number is the row's own: the same numbers come out of a table with a row added later (or one taken
    /// away), so a save's moves never change meaning between versions.
    #[test]
    fn the_number_rule_is_stable() {
        let added = modern_table()["added_moves"].as_object().unwrap();
        let numbers: HashMap<&String, u16> = added.iter().map(|(k, v)| (k, number(v).unwrap())).collect();
        let mut seen: Vec<u16> = numbers.values().copied().collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), added.len(), "no number twice");
        assert!(seen[0] > FIRERED_LAST);
        // A later table: one more row (the simulator's number for a move of a later game) and one row fewer.
        let mut later = added.clone();
        later.insert("MOVE_LATER_ONE".into(), serde_json::json!({"num": 801, "pp": 10, "type": 0}));
        later.remove("MOVE_ACID_SPRAY");
        for (k, v) in &later {
            if let Some(n) = numbers.get(k) {
                assert_eq!(number(v), Some(*n), "{k}");
            }
        }
        // Pinned values: a change here is a change to every save holding the move.
        assert_eq!(numbers[&"MOVE_AIR_SLASH".to_string()], 403);
        assert_eq!(numbers[&"MOVE_ROOST".to_string()], 355);
        assert_eq!(numbers[&"MOVE_U_TURN".to_string()], 369);
        // A number at or under FireRed's last is refused.
        assert_eq!(number(&serde_json::json!({"num": 354})), None);
    }

    /// MA-W points 1 and 3: the game's tables hold every added move under its constant and number, with the name
    /// in FireRed's capitals; every added move has its own line, no longer than FireRed's longest.
    #[test]
    fn the_tables_name_every_added_move() {
        let d = crate::core::Data::source();
        let added = modern_table()["added_moves"].as_object().unwrap();
        for (k, row) in added {
            let id = d.ids[k];
            assert_eq!(Some(id), number(row));
            assert!(d.moves.contains_key(&id), "{k}");
            let name = d.text.move_name(id).unwrap();
            assert_eq!(name, name.to_uppercase());
        }
        assert_eq!(d.text.move_name(d.ids["MOVE_U_TURN"]), Some("U-TURN"));
        assert_eq!(d.text.move_name(d.ids["MOVE_AIR_SLASH"]), Some("AIR SLASH"));
        // FireRed's own numbers are untouched.
        assert_eq!((d.ids["MOVE_POUND"], d.ids["MOVE_PSYCHO_BOOST"]), (1, 354));
        for (k, row) in added {
            // EVERY added move has its line (a blank learn / forget panel was the owner's find on SEED BOMB), no longer than FireRed's.
            let line = d.text.move_description(d.ids[k]).unwrap_or_else(|| panic!("{k}: no line"));
            assert!(!line.trim().is_empty() && line.chars().count() <= 78 && !line.contains('\n'), "{k}: {line}");
        }
        for (k, _) in DESCRIPTIONS {
            assert!(added.contains_key(*k), "{k}: a line for a move the table lacks");
        }
        // The owner's SEED BOMB: its description is the line the learn / forget panel shows.
        assert!(d.text.move_description(d.ids["MOVE_SEED_BOMB"]).is_some_and(|l| l.starts_with("The user slams a barrage of hard-shelled seeds")));
        // D-1277: the newest games' list for every kind 1 to 386.
        assert_eq!(d.modern_learnsets.len(), 386);
        assert!(d.modern_learnsets.contains_key(&d.ids["SPECIES_CHIKORITA"]));
    }

    use crate::core::{Data, OtId, Pokemon, Rng};
    use crate::learn::{self, Step};

    /// The engine's data on for this thread, under the rules given (MODERN BATTLES or not).
    fn engine(modern: bool) {
        crate::engine::set_modern(modern);
    }

    /// The one gate (E-1c): a core move number the engine claims under the rules.
    fn claimed(d: &Data, split: bool) -> impl Fn(u16) -> bool + '_ {
        move |m| {
            d.ids.iter().find(|(k, v)| **v == m && k.starts_with("MOVE_")).is_some_and(|(k, _)| {
                crate::engine::active().is_some_and(|all| crate::engine::claims(all, k, split))
            })
        }
    }

    fn mon(d: &Data, kind: &str, level: u8) -> Pokemon {
        Pokemon::create(d, &mut Rng { state: 7, calls: 0 }, d.ids[kind], level, 0, Some(0), OtId::Player, 1).unwrap()
    }

    /// MA-W point 2 (MM-13): under MODERN BATTLES a level-up teaches an added move by Let's Go's list: PIDGEY (one of
    /// the kinds that battle today) learns AIR SLASH at 27, through the engine's claim. Under FireRed's rules the same
    /// level teaches nothing of the kind.
    #[test]
    fn a_modern_level_up_teaches_an_added_move() {
        engine(true);
        let mut d = Data::source();
        d.use_modern_numbers(true);
        let air = d.ids["MOVE_AIR_SLASH"];
        assert!(claimed(&d, true)(air), "the engine claims AIR SLASH under Modern");
        // D-1277: PIDGEY's newest list teaches AIR SLASH at 49 (Let's Go's list had it at 27).
        let mut p = mon(&d, "SPECIES_PIDGEY", 48);
        p.moves[3] = 0;
        p.level = 49;
        let steps = learn::level_up(&d, &mut p, 48, claimed(&d, true)).unwrap();
        assert!(steps.contains(&Step::Learned { move_id: air, slot: 3 }), "{steps:?}");
        assert_eq!((p.moves[3], p.pp[3]), (air, 15), "AIR SLASH with its 15 PP");
        // FireRed's rules: FireRed's list, no added move.
        crate::engine::set_modern(false);
        let fire = Data::source();
        let mut q = mon(&fire, "SPECIES_PIDGEY", 48);
        q.moves[3] = 0;
        q.level = 49;
        let steps = learn::level_up(&fire, &mut q, 48, claimed(&fire, false)).unwrap();
        assert!(steps.iter().all(|s| !matches!(s, Step::Learned { move_id, .. } | Step::Ask { move_id } | Step::Owed { move_id, .. } if *move_id > FIRERED_LAST)), "{steps:?}");
    }

    /// MA-W point 7 (E-1c's gate): an added move the engine does not claim yet is owed at its level, never learned,
    /// and offered at a later level-up once claimed; one it claims is learned. ROOST (PIDGEY at 37, the newest list's, D-1277) either way.
    #[test]
    fn an_unclaimed_added_move_is_owed() {
        engine(true);
        let mut d = Data::source();
        d.use_modern_numbers(true);
        let roost = d.ids["MOVE_ROOST"];
        let mut p = mon(&d, "SPECIES_PIDGEY", 36);
        p.moves[3] = 0;
        p.level = 37;
        // A gate that does not claim it: owed, said once.
        let without = |m: u16| m != roost && claimed(&d, true)(m);
        let steps = learn::level_up(&d, &mut p, 36, without).unwrap();
        assert!(steps.contains(&Step::Owed { move_id: roost, first: true }), "{steps:?}");
        assert!(!p.moves.contains(&roost) && p.owed_moves.iter().any(|&[m, l]| m == roost && l == 37));
        // The engine's own answer today decides the next level-up.
        p.level = 38;
        let steps = learn::level_up(&d, &mut p, 37, claimed(&d, true)).unwrap();
        if claimed(&d, true)(roost) {
            assert!(steps.contains(&Step::Learned { move_id: roost, slot: 3 }), "{steps:?}");
        } else {
            assert!(!p.moves.contains(&roost) && p.owed_moves.iter().any(|&[m, _]| m == roost), "still owed");
        }
    }

    /// MA-W section 4: REMEMBER MOVES offers a Modern move due at a level already passed (PIDGEY 50: AIR SLASH at 49, the newest list's, D-1277),
    /// under MODERN BATTLES only.
    #[test]
    fn remember_moves_offers_an_added_move() {
        let mut d = Data::source();
        let air = d.ids["MOVE_AIR_SLASH"];
        let p = mon(&d, "SPECIES_PIDGEY", 50);
        assert!(!learn::rememberable(&d, &p).contains(&air), "FireRed's rules: FireRed's list");
        d.use_modern_numbers(true);
        let mut q = mon(&d, "SPECIES_PIDGEY", 50);
        q.moves = [d.ids["MOVE_TACKLE"], 0, 0, 0];
        let list = learn::rememberable(&d, &q);
        assert!(list.contains(&air), "{list:?}");
        learn::remember(&d, &mut q, air, None).unwrap();
        assert_eq!((q.moves[1], q.pp[1]), (air, 15));
    }

    /// D-457 (ST-1, ST-2, ST-4): under MODERN BATTLES the three Kanto starter lines learn by the newest games' list with
    /// METAL CLAW at 10 for CHARMANDER: a CHARMANDER levelling from 9 to 10 learns it through the player's own path
    /// (the engine's gate); a level-13 one that never got it is OFFERED it, and DRAGON BREATH (12), by REMEMBER MOVES
    /// and not given by itself. FireRed's rules keep FireRed's list (METAL CLAW at 13, FireRed's own line).
    #[test]
    fn starters_learn_the_newest_games_list_under_modern() {
        engine(true);
        let mut d = Data::source();
        d.use_modern_numbers(true);
        let claw = d.ids["MOVE_METAL_CLAW"];
        let breath = d.ids["MOVE_DRAGON_BREATH"];
        let mut c = mon(&d, "SPECIES_CHARMANDER", 9);
        c.moves[3] = 0;
        c.level = 10;
        let steps = learn::level_up(&d, &mut c, 9, claimed(&d, true)).unwrap();
        assert!(steps.contains(&Step::Learned { move_id: claw, slot: 3 }), "{steps:?}");
        // Past both levels already: nothing taught by itself, both offered.
        let mut old = mon(&d, "SPECIES_CHARMANDER", 13);
        old.moves = [d.ids["MOVE_SCRATCH"], d.ids["MOVE_EMBER"], 0, 0];
        let before = old.moves;
        let list = learn::rememberable(&d, &old);
        assert!(list.contains(&claw) && list.contains(&breath), "{list:?}");
        assert_eq!(old.moves, before);
        // FireRed's rules: FireRed's list, METAL CLAW at 13 and no DRAGON BREATH.
        let fire = Data::source();
        let kind = fire.ids["SPECIES_CHARMANDER"];
        assert!(fire.level_up_moves(kind).contains(&[13, claw]) && !fire.level_up_moves(kind).iter().any(|[_, m]| *m == breath));
        assert!(!fire.level_up_moves(kind).contains(&[10, claw]));
    }

    /// D-457 (ST-1): none of the nine kinds' Modern lists holds a move the game lacks (a move of the newest list the
    /// game does not ship is left out by the generator), and every kind of the three lines takes the newest list.
    #[test]
    fn the_starter_lists_hold_only_moves_the_game_has() {
        let mut d = Data::source();
        d.use_modern_numbers(true);
        for name in ["BULBASAUR", "IVYSAUR", "VENUSAUR", "CHARMANDER", "CHARMELEON", "CHARIZARD", "SQUIRTLE", "WARTORTLE", "BLASTOISE"] {
            let kind = d.ids[&format!("SPECIES_{name}")];
            let list = d.level_up_moves(kind);
            assert!(!list.is_empty(), "{name}");
            for [_, m] in list {
                assert!(d.moves.contains_key(m) && d.text.move_name(*m).is_some(), "{name}: move {m} is not in the game");
            }
        }
        let squirtle = d.level_up_moves(d.ids["SPECIES_SQUIRTLE"]);
        assert!(squirtle.contains(&[3, d.ids["MOVE_WATER_GUN"]]), "the newest list: WATER GUN at 3, not Let's Go's 18");
    }

    /// D-1277: under MODERN BATTLES every kind numbered 1 to 386, a kind above 151 and a kind under it that is no starter, learns by the newest
    /// games' list (not Let's Go's, not FireRed's); under FireRed's rules all 386 keep FireRed's list; and no list names a move without a number
    /// and a name in the game (a move of the newest list the game lacks is left out by the generator, D-457).
    #[test]
    fn every_kind_learns_by_the_newest_list_under_modern() {
        let fire = Data::source();
        let mut modern = Data::source();
        modern.use_modern_numbers(true);
        let table = modern_table();
        let mut kinds = 0;
        for (kind, row) in table["species"].as_object().unwrap() {
            let Some(newest) = row.get("newest_level_up").and_then(|l| l.as_array()) else { continue };
            kinds += 1;
            let id = modern.ids[kind.as_str()];
            let list = modern.level_up_moves(id);
            assert_eq!(list.len(), newest.len(), "{kind}");
            assert!(!list.is_empty(), "{kind}");
            for [level, mv] in list {
                assert!(*level >= 1 && modern.moves.contains_key(mv) && modern.text.move_name(*mv).is_some(), "{kind}: move {mv} has no number or name");
            }
            // FireRed's rules: FireRed's own list, bit for bit.
            assert_eq!(fire.level_up_moves(id), fire.species[&id].learnset.as_slice(), "{kind}");
        }
        assert_eq!(kinds, 386);
        // One above 151 and one under it that is no starter: the newest list's first lines, and not what they had.
        let chikorita = modern.ids["SPECIES_CHIKORITA"];
        let (growl, tackle, leaf) = (modern.ids["MOVE_GROWL"], modern.ids["MOVE_TACKLE"], modern.ids["MOVE_RAZOR_LEAF"]);
        assert!(modern.level_up_moves(chikorita).contains(&[6, leaf]) && modern.level_up_moves(chikorita).contains(&[1, growl]) && modern.level_up_moves(chikorita).contains(&[1, tackle]));
        assert!(!fire.level_up_moves(chikorita).contains(&[6, leaf]), "FireRed's CHIKORITA learns RAZOR LEAF later");
        let pidgey = modern.ids["SPECIES_PIDGEY"];
        assert!(modern.level_up_moves(pidgey).contains(&[5, modern.ids["MOVE_SAND_ATTACK"]]) && !modern.level_up_moves(pidgey).contains(&[3, modern.ids["MOVE_SAND_ATTACK"]]), "not Let's Go's list (SAND ATTACK at 3)");
    }

    /// MA-W point 2: wild and trainers' Pokemon without set moves take the newest games' list under MODERN BATTLES (through
    /// the gate), and never an added move under FireRed's rules.
    #[test]
    pub(crate) fn wild_moves_follow_the_rules_list() {
        engine(true);
        let mut d = Data::source();
        d.use_modern_numbers(true);
        let air = d.ids["MOVE_AIR_SLASH"];
        let mut wild = mon(&d, "SPECIES_PIDGEOTTO", 60);
        crate::encounter::owe_unclaimed_moves(&d, &mut wild, true);
        assert!(wild.moves.contains(&air), "{:?}", wild.moves);
        assert!(d.initial_moves_where(d.ids["SPECIES_PIDGEOTTO"], 60, claimed(&d, true)).contains(&air));
        crate::engine::set_modern(false);
        let fire = Data::source();
        // FireRed's own kinds (MELTAN and MELMETAL, numbered past them, have only Let's Go's list: FireRed has none for them).
        for (&kind, info) in fire.species.iter().filter(|(kind, _)| **kind < crate::added_species::MELTAN) {
            if info.learnset.is_empty() {
                continue;
            }
            for level in [5u8, 20, 40, 60, 100] {
                assert!(fire.initial_moves(kind, level).iter().all(|&m| m <= FIRERED_LAST), "kind {kind} at {level}");
            }
        }
    }

    /// MA-W point 2: under FireRed's rules every list is FireRed's, bit for bit: each kind's level-up list is its
    /// learnset, and a Pokemon made at any level (wild, gift, trainer) knows what the old code gave it
    /// (GiveBoxMonInitialMoveset over the learnset). Under MODERN BATTLES every kind takes the newest games' list (D-1277), and the loop below holds FireRed's for all 386.
    #[test]
    fn firered_rules_are_unchanged() {
        let fire = Data::source();
        let old = |kind: u16, level: u8| {
            let mut moves = [0u16; 4];
            for &[l, m] in &fire.species[&kind].learnset {
                if l > u16::from(level) {
                    break;
                }
                if moves.contains(&m) {
                    continue;
                }
                match moves.iter().position(|&x| x == 0) {
                    Some(s) => moves[s] = m,
                    None => {
                        moves.rotate_left(1);
                        moves[3] = m;
                    }
                }
            }
            moves
        };
        for (&kind, info) in &fire.species {
            assert_eq!(fire.level_up_moves(kind), info.learnset.as_slice());
            if info.learnset.is_empty() || info.dex == 0 {
                continue;
            }
            for level in [1u8, 5, 12, 27, 50, 100] {
                assert_eq!(fire.initial_moves(kind, level), old(kind, level), "kind {kind} at {level}");
                let made = Pokemon::create(&fire, &mut Rng { state: 3, calls: 0 }, kind, level, 0, Some(0), OtId::Player, 1).unwrap();
                assert_eq!(made.moves, old(kind, level), "kind {kind} made at {level}");
            }
        }
        let mut modern = Data::source();
        modern.use_modern_numbers(true);
        let chikorita = modern.ids["SPECIES_CHIKORITA"];
        assert_ne!(modern.level_up_moves(chikorita), fire.species[&chikorita].learnset.as_slice(), "D-1277: a kind above 151 learns by the newest list");
        let pidgey = modern.ids["SPECIES_PIDGEY"];
        assert_ne!(modern.level_up_moves(pidgey), fire.species[&pidgey].learnset.as_slice());
    }

    /// MA-W point 5: a Pokemon knowing an added move saves and loads with it and its PP; a save without one (as every
    /// older save is) loads to the same thing it was.
    #[test]
    fn a_save_round_trips_an_added_move() {
        let d = Data::source();
        let dir = crate::TestPath::new(format!("fr3d-added-moves-{}", crate::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut state = crate::core::State::new(&d, 5, 5);
        let old = mon(&d, "SPECIES_PIDGEY", 30);
        state.party.push(old.clone());
        let older = dir.join("older.json");
        state.save(&older).unwrap();
        let back = crate::core::State::load(&d, &older).unwrap();
        assert_eq!(serde_json::to_value(&back).unwrap(), serde_json::to_value(&state).unwrap(), "an older save loads unchanged");
        let (air, u_turn) = (d.ids["MOVE_AIR_SLASH"], d.ids["MOVE_U_TURN"]);
        let mut p = old;
        p.moves[1] = air;
        p.pp[1] = 9;
        p.owed_moves = vec![[u_turn, 29]];
        state.party.push(p.clone());
        let path = dir.join("added.json");
        state.save(&path).unwrap();
        let back = crate::core::State::load(&d, &path).unwrap();
        assert_eq!((back.party[1].moves, back.party[1].pp, back.party[1].owed_moves.clone()), (p.moves, p.pp, p.owed_moves));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// MW-1: with MODERN BATTLES off a Pokemon that knows an added move keeps it in its slot with its PP; it cannot be
    /// chosen and one line says so (the other moves still can). Under MODERN BATTLES the engine's claim lets it be
    /// chosen.
    #[test]
    fn mw1_an_added_move_stays_but_cannot_be_chosen_without_modern_battles() {
        use crate::battle::{Battle, Data as BattleRules, Mon};
        engine(false);
        let core = Data::source();
        let rules = BattleRules::source();
        let air = core.ids["MOVE_AIR_SLASH"];
        let mut p = mon(&core, "SPECIES_PIDGEY", 30);
        p.moves = [core.ids["MOVE_TACKLE"], air, 0, 0];
        p.pp = [35, 12, 0, 0];
        let me = Mon::from_pokemon(&rules, &core, &p).expect("a Pokemon with an added move still battles");
        assert_eq!((me.moves[1].as_str(), me.pp[1]), ("MOVE_AIR_SLASH", 12), "kept in its slot with its PP");
        let foe = Mon::from_pokemon(&rules, &core, &mon(&core, "SPECIES_RATTATA", 5)).unwrap();
        let mut b = Battle::wild(&rules, me.clone(), foe.clone(), 255, 9);
        b.set_modern_rules(false);
        assert!(b.is_rules_out(0, 1) && b.is_limited(0, 1) && !b.is_rules_out(0, 0));
        assert_eq!(b.play(&rules, 1).unwrap_err(), "PIDGEY can't use AIR SLASH without MODERN BATTLES!");
        assert_eq!(b.mons[0].pp[1], 12, "no PP spent");
        // Under MODERN BATTLES the engine claims it: no refusal.
        crate::engine::set_modern(true);
        let modern = rules.with_modern_numbers().unwrap();
        let mut b = Battle::wild(&modern, me, foe, 255, 9);
        b.set_modern_rules(true);
        assert!(!b.is_rules_out(0, 1));
    }
}
