//! ALLY SWITCH (moves.ts allyswitch, sim/battle.ts swapPosition): two allied battlers of a double battle trade places.
//!
//! A battler is a place (0 and 2 the player's, 1 and 3 the foe's; side = id & 1). Showdown's swapPosition moves the two Pokemon and
//! everything that belongs to them (HP, status, stages, volatiles, what each chose to do this turn) and leaves the places as they are:
//! the side's conditions, a move another battler aimed at a place (it meets whoever stands there now), and a Wish or Future Sight
//! waiting on a place. `swap_battlers` does that for every field of `Battle`: the destructuring below names ALL of them, so a field
//! added to `Battle` stops the build until it is placed here (swapped with its Pokemon, remapped where it holds a battler's number,
//! or left because it belongs to a place or to no battler).
use crate::battle::Battle;

impl Battle {
    /// The two allied battlers `a` and `b` (0 and 2, or 1 and 3) trade places.
    pub fn swap_battlers(&mut self, a: usize, b: usize) {
        let at = |x: usize| if x == a { b } else if x == b { a } else { x };
        let Battle {
            mons,
            rng: _,
            turn: _,
            flags: _,
            first_battle: _,
            log: _,
            used: _,
            winner: _,
            last_ai: _,
            foe_decided: _,
            script_foe: _,
            is_wild: _,
            smart_ai: _,
            seen: _,
            foe_bench: _,
            foe_items: _,
            foe_item_slots: _,
            foe_items_no: _,
            foe_picks: _,
            player_picks: _,
            foe_sent_out: _,
            foe_label: _,
            foe_rank: _,
            foe_swap: _,
            foe_switched_last: _,
            legendary: _,
            legendary_song: _,
            roamer: _,
            double: _,
            absent: _,
            replacement_owed: _,
            sent_to: _,
            given_exp: _,
            exp_owed: _,
            exp_stops: _,
            case6_due: _,
            switched_out: _,
            double_turn: _,
            caught: _,
            log_starts: _,
            events: _,
            shown_weather: _,
            events_synced: _,
            away,
            show_trace: _,
            benched_standing: _,
            bench_exp_shares: _,
            ground: _,
            future_counter: _,
            future_move: _,
            future_attacker,
            future_damage: _,
            party_order: _,
            party_active,
            forced_switch,
            party_healed: _,
            spikes: _,
            substitute_hp,
            perish_timer,
            end_order,
            turn_order,
            action_number: _,
            reorder,
            ally_swap: _,
            ally_switch_count,
            ally_switch_turn,
            last_move_any: _,
            last_taken,
            roost_types,
            side_conditions: _,
            hazard_order: _,
            exp_share: _,
            exp_share_holder: _,
            exp_items: _,
            team_share: _,
            prize_doubled: _,
            no_exp: _,
            fled: _,
            catch_rate: _,
            run_tries: _,
            safari: _,
            ghost: _,
            catch_context: _,
            safeguard_turns: _,
            stockpile,
            stockpile_gain,
            knocked_off_slots: _,
            owner: _,
            badges: _,
            obedience_badges: _,
            not_first_strike,
            payday_money: _,
            last_printed,
            baton_target,
            current_move: _,
            ask_mid_move: _,
            awaiting_pick: _,
            end_turn_owed: _,
            came_in,
            bounce_move,
            steal_move,
            helping_hand,
            follow_me,
            lightning_rod_redirected,
            last_landed,
            last_hit_type,
            last_hit_by,
            wish_counter: _,
            wish_name: _,
            locked_move,
            recharge_timer,
            chosen_move,
            wrapped_move,
            first_turn,
            unable,
            truant,
            taken_damage,
            taken_by,
            rollout_timer,
            fury_cutter,
            used_held_item,
            used_item_turn,
            weather: _,
            weather_turns: _,
            terrain: _,
            terrain_turns: _,
            trick_room_turns: _,
            gravity_turns: _,
            magic_room_turns: _,
            wonder_room_turns: _,
            tailwind_turns: _,
            echoed_multiplier: _,
            try_move_passed: _,
            echoed_duration: _,
            move_this_result,
            move_last_result,
            smacked_down,
            ate_berry,
            ate_berry_slots: _,
            fainted_this_turn: _,
            fainted_last_turn: _,
            times_hit: _,
            hits_taken,
            used_moves,
            throat_chop,
            hurt_this_turn,
            round_boosted,
            hit_by_this_turn,
            cancel_action,
            acting,
            autotomized,
            protected,
            endured,
            protect_uses,
            ability_record: _,
            party_others: _,
            last_resulting_move,
            sure_hit_by,
            charge_timer,
            random_turn: _,
            disabled_move,
            choiced_move,
            disable_timer,
            taunt_timer,
            encored_move,
            encore_pos,
            encore_timer,
            physical_dmg,
            physical_by,
            special_dmg,
            special_by,
            reflect_turns: _,
            light_screen_turns: _,
            aurora_veil_turns: _,
            aqua_ring,
            laser_focus,
            spiky,
            quick_guard: _,
            wide_guard: _,
            rage_powder: _,
            magnet_rise,
            healing_wish: _,
            mist_turns: _,
            split: _,
            modern_formula: _,
            modern_crit: _,
            modern_fractions: _,
            modern_status: _,
            modern_types: _,
            modern_details: _,
            modern_abilities: _,
            mega: _,
            modern_catch: _,
            modern_sports: _,
        } = self;
        mons.swap(a, b);
        ally_switch_count.swap(a, b);
        ally_switch_turn.swap(a, b);
        away.swap(a, b);
        for v in future_attacker.iter_mut() {
            *v = at(*v);
        }
        party_active.swap(a, b);
        forced_switch.swap(a, b);
        substitute_hp.swap(a, b);
        perish_timer.swap(a, b);
        for v in end_order.iter_mut() {
            *v = at(*v);
        }
        for v in turn_order.iter_mut() {
            *v = at(*v);
        }
        if let Some((who, _)) = reorder {
            *who = at(*who);
        }
        last_taken.swap(a, b);
        roost_types.swap(a, b);
        stockpile.swap(a, b);
        stockpile_gain.swap(a, b);
        not_first_strike.swap(a, b);
        last_printed.swap(a, b);
        baton_target.swap(a, b);
        came_in.swap(a, b);
        bounce_move.swap(a, b);
        steal_move.swap(a, b);
        helping_hand.swap(a, b);
        for v in follow_me.iter_mut().flatten() {
            *v = at(*v);
        }
        lightning_rod_redirected.swap(a, b);
        last_landed.swap(a, b);
        last_hit_type.swap(a, b);
        last_hit_by.swap(a, b);
        for v in last_hit_by.iter_mut().flatten() {
            *v = at(*v);
        }
        locked_move.swap(a, b);
        recharge_timer.swap(a, b);
        chosen_move.swap(a, b);
        wrapped_move.swap(a, b);
        first_turn.swap(a, b);
        unable.swap(a, b);
        truant.swap(a, b);
        taken_damage.swap(a, b);
        taken_by.swap(a, b);
        for v in taken_by.iter_mut() {
            *v = at(*v);
        }
        rollout_timer.swap(a, b);
        fury_cutter.swap(a, b);
        used_held_item.swap(a, b);
        used_item_turn.swap(a, b);
        move_this_result.swap(a, b);
        move_last_result.swap(a, b);
        smacked_down.swap(a, b);
        ate_berry.swap(a, b);
        hits_taken.swap(a, b);
        for list in hits_taken.iter_mut() {
            for hit in list.iter_mut() {
                hit.0 = at(hit.0);
            }
        }
        used_moves.swap(a, b);
        throat_chop.swap(a, b);
        hurt_this_turn.swap(a, b);
        round_boosted.swap(a, b);
        hit_by_this_turn.swap(a, b);
        for row in hit_by_this_turn.iter_mut() {
            row.swap(a, b);
        }
        cancel_action.swap(a, b);
        acting.swap(a, b);
        autotomized.swap(a, b);
        protected.swap(a, b);
        endured.swap(a, b);
        protect_uses.swap(a, b);
        last_resulting_move.swap(a, b);
        sure_hit_by.swap(a, b);
        for v in sure_hit_by.iter_mut().flatten() {
            *v = at(*v);
        }
        charge_timer.swap(a, b);
        disabled_move.swap(a, b);
        choiced_move.swap(a, b);
        disable_timer.swap(a, b);
        taunt_timer.swap(a, b);
        encored_move.swap(a, b);
        encore_pos.swap(a, b);
        encore_timer.swap(a, b);
        physical_dmg.swap(a, b);
        physical_by.swap(a, b);
        for v in physical_by.iter_mut() {
            *v = at(*v);
        }
        special_dmg.swap(a, b);
        special_by.swap(a, b);
        for v in special_by.iter_mut() {
            *v = at(*v);
        }
        aqua_ring.swap(a, b);
        laser_focus.swap(a, b);
        spiky.swap(a, b);
        magnet_rise.swap(a, b);
    }
}
