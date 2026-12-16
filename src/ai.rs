//! Competent, fast, guaranteed-terminating AI heuristics across 4 difficulty profiles.

use std::collections::VecDeque;

use crate::map::{sort_by, sort_by_key, DefenceBonus, Good};
use crate::sim::{Action, AiDifficulty, GameState, Phase};

#[derive(Clone, Copy, Debug)]
pub struct AiProfile {
    pub max_trades: u8,
    pub want_sets: i32,
    pub buy_premium: i32,
    pub sell_min_premium: i32,
    pub max_raises: u8,
    pub max_moves: u8,
    pub max_attacks: u8,
    #[allow(dead_code)]
    pub attack_margin2: i32,
    pub focus_leader: bool,
    pub keep_front_garrison: bool,
    pub start_bonus_marks: i32,
    pub start_bonus_units: (i32, i32),
    pub start_bonus_goods: i32,
}

pub fn profile(d: AiDifficulty) -> AiProfile {
    match d {
        AiDifficulty::Easy => AiProfile {
            max_trades: 2,
            want_sets: 1,
            buy_premium: 0,
            sell_min_premium: 0,
            max_raises: 1,
            max_moves: 1,
            max_attacks: 1,
            attack_margin2: 6,
            focus_leader: false,
            keep_front_garrison: false,
            start_bonus_marks: -6,
            start_bonus_units: (0, 0),
            start_bonus_goods: 0,
        },
        AiDifficulty::Normal => AiProfile {
            max_trades: 12,
            want_sets: 6,
            buy_premium: 7,
            sell_min_premium: 0,
            max_raises: 8,
            max_moves: 10,
            max_attacks: 14,
            attack_margin2: 1,
            focus_leader: false,
            keep_front_garrison: false,
            start_bonus_marks: 0,
            start_bonus_units: (0, 0),
            start_bonus_goods: 0,
        },
        AiDifficulty::Hard => AiProfile {
            max_trades: 16,
            want_sets: 6,
            buy_premium: 5,
            sell_min_premium: 1,
            max_raises: 10,
            max_moves: 12,
            max_attacks: 18,
            attack_margin2: 1,
            focus_leader: false,
            keep_front_garrison: true,
            start_bonus_marks: 6,
            start_bonus_units: (1, 0),
            start_bonus_goods: 0,
        },
        AiDifficulty::Expert => AiProfile {
            max_trades: 20,
            want_sets: 8,
            buy_premium: 3,
            sell_min_premium: 2,
            max_raises: 12,
            max_moves: 14,
            max_attacks: 24,
            attack_margin2: 1,
            focus_leader: true,
            keep_front_garrison: true,
            start_bonus_marks: 12,
            start_bonus_units: (1, 1),
            start_bonus_goods: 1,
        },
    }
}

/// Budget tracker so an AI turn is mathematically guaranteed to terminate.
#[derive(Clone, Debug, Default)]
pub struct AiTurnBudget {
    pub trades: u8,
    pub raises: u8,
    pub moves: u8,
    pub attacks: u8,
}

/// Effective defence in half-units: `2*units + (Fortified ? 2 : 0) + (RockyShore ? 1 : 0)`.
pub fn def_eff2(gs: &GameState, island: usize) -> i32 {
    let bonus = match gs.map.islands[island].size.defence() {
        DefenceBonus::Fortified => 2,
        DefenceBonus::RockyShore => 1,
        DefenceBonus::None => 0,
    };
    2 * gs.islands[island].units + bonus
}

/// Identify runaway leader per §3.2: owns >= `domination_target - 3` islands or wealth >= 1.2x second-highest.
pub fn find_runaway_leader(gs: &GameState) -> Option<u8> {
    let dom_thresh = gs.domination_target().saturating_sub(3);
    let mut alive_wealth: Vec<(u8, i32, usize)> = gs
        .players
        .iter()
        .filter(|p| !p.eliminated)
        .map(|p| (p.id, gs.wealth(p.id), gs.owned_count(p.id)))
        .collect();
    if alive_wealth.len() < 2 {
        return None;
    }
    sort_by(&mut alive_wealth, |a, b| {
        b.2.cmp(&a.2).then_with(|| b.1.cmp(&a.1))
    });
    if alive_wealth[0].2 >= dom_thresh {
        return Some(alive_wealth[0].0);
    }
    sort_by_key(&mut alive_wealth, |a| std::cmp::Reverse(a.1));
    let (top_id, top_w, _) = alive_wealth[0];
    let second_w = alive_wealth[1].1.max(1);
    if top_w * 5 >= second_w * 6 {
        return Some(top_id);
    }
    None
}

fn has_planned_attack_if_raised(gs: &GameState, pid: u8) -> bool {
    for idx in 0..gs.map.len() {
        if gs.islands[idx].owner != Some(pid) || gs.islands[idx].units >= gs.capacity(idx) {
            continue;
        }
        let cur_att = (gs.islands[idx].units - 1).max(0);
        let new_att = gs.islands[idx].units; // +1 unit -> att_force = units
        for &nb in gs.map.neighbors(idx) {
            if gs.islands[nb].owner != Some(pid) {
                let d2 = def_eff2(gs, nb);
                if 2 * cur_att <= d2 && 2 * new_att > d2 {
                    return true;
                }
            }
        }
    }
    false
}

/// Choose the next single `Action` for the current player given `difficulty` and `budget`.
/// Always returns a valid action and guarantees progression through `Produce -> Trade -> Conquer -> End Turn`.
pub fn next_ai_action(
    gs: &GameState,
    difficulty: AiDifficulty,
    budget: &mut AiTurnBudget,
) -> Action {
    if gs.outcome.is_some() {
        return Action::NextPhase;
    }
    if gs.pending_move.is_some() {
        return Action::ConfirmMoveIn;
    }
    let prof = profile(difficulty);
    let pid = gs.current as u8;
    let p = &gs.players[gs.current];
    let final_round = gs.round >= gs.max_rounds && difficulty != AiDifficulty::Easy;

    match gs.phase {
        Phase::Produce => Action::NextPhase,
        Phase::Trade => {
            if budget.trades >= prof.max_trades {
                return Action::NextPhase;
            }
            let free_cap: i32 = (0..gs.map.len())
                .filter(|&i| gs.islands[i].owner == Some(pid))
                .map(|i| (gs.capacity(i) - gs.islands[i].units).max(0))
                .sum();
            let sets = p.goods[0].min(p.goods[1]).min(p.goods[2]);
            let base_want = if final_round { 2 } else { prof.want_sets };
            let want_sets = base_want.min(free_cap);

            let scarcest = Good::ALL
                .into_iter()
                .min_by_key(|&g| (p.goods[g.idx()], gs.market.buy_price(g)))
                .unwrap();
            let need_cash_for_set =
                sets < want_sets && p.marks < gs.market.buy_price(scarcest);

            match difficulty {
                AiDifficulty::Easy => {
                    // Sells only >= 3 stock, no final-round wealth preservation.
                    for g in Good::ALL {
                        if p.goods[g.idx()] >= 3 && p.goods[g.idx()] > sets + 1 {
                            budget.trades += 1;
                            return Action::Sell(g);
                        }
                    }
                }
                AiDifficulty::Normal => {
                    if !final_round || sets < want_sets {
                        let mut best_sell: Option<(Good, i32)> = None;
                        for g in Good::ALL {
                            let qty = p.goods[g.idx()];
                            let sell_p = gs.market.sell_price(g);
                            let high_price = sell_p >= g.base_price();
                            let excess = qty - (sets + 1).max(1);
                            if (excess >= 1 && (high_price || qty >= 2))
                                || (qty >= 3 && sell_p >= g.min_price())
                            {
                                let score = sell_p * 2 + excess * 3;
                                if best_sell.is_none_or(|(_, bs)| score > bs) {
                                    best_sell = Some((g, score));
                                }
                            }
                        }
                        if let Some((g, _)) = best_sell {
                            let qty = p.goods[g.idx()];
                            if qty > sets + 1
                                || (gs.market.sell_price(g) >= g.base_price() + 2 && qty > 1)
                            {
                                budget.trades += 1;
                                return Action::Sell(g);
                            }
                        }
                    }
                }
                AiDifficulty::Hard | AiDifficulty::Expert => {
                    // Smart traders: sell excess when sell_price >= base + sell_min_premium,
                    // or fund an immediate needed set from >= 3 stock (Expert never sells below base on final round).
                    if !final_round || sets < want_sets {
                        let mut best_sell: Option<(Good, i32)> = None;
                        for g in Good::ALL {
                            let qty = p.goods[g.idx()];
                            let sell_p = gs.market.sell_price(g);
                            if final_round
                                && difficulty == AiDifficulty::Expert
                                && sell_p < g.base_price()
                            {
                                continue;
                            }
                            let excess = qty - (sets + 1).max(1);
                            let good_premium = sell_p >= g.base_price() + prof.sell_min_premium;
                            let fund_set = need_cash_for_set && qty >= 2 && excess >= 1;
                            if (excess >= 1 && good_premium) || fund_set {
                                let score = sell_p * 3 + excess * 4;
                                if best_sell.is_none_or(|(_, bs)| score > bs) {
                                    best_sell = Some((g, score));
                                }
                            }
                        }
                        if let Some((g, _)) = best_sell {
                            budget.trades += 1;
                            return Action::Sell(g);
                        }
                    }
                }
            }

            if sets < want_sets {
                let buy_p = gs.market.buy_price(scarcest);
                let premium = if difficulty == AiDifficulty::Expert
                    && has_planned_attack_if_raised(gs, pid)
                {
                    7
                } else {
                    prof.buy_premium
                };
                let max_willing = scarcest.base_price() + premium;
                if p.marks >= buy_p && buy_p <= max_willing {
                    budget.trades += 1;
                    return Action::Buy(scarcest);
                }
            }

            Action::NextPhase
        }
        Phase::Conquer => {
            let max_raises = if final_round {
                prof.max_raises.min(2)
            } else {
                prof.max_raises
            };

            if budget.raises < max_raises && p.can_raise_unit() {
                if let Some(target_isl) = pick_raise_island(gs, pid, difficulty, final_round) {
                    budget.raises += 1;
                    return Action::RaiseUnit { island: target_isl };
                }
            }

            if budget.moves < prof.max_moves {
                if let Some((from, to)) = pick_reposition(gs, pid, difficulty) {
                    budget.moves += 1;
                    return Action::MoveUnit { from, to };
                }
            }

            if budget.attacks < prof.max_attacks {
                if let Some((from, to)) = pick_attack(gs, pid, difficulty) {
                    budget.attacks += 1;
                    return Action::Attack { from, to };
                }
            }

            Action::NextPhase
        }
    }
}

/// Shortest hop distance from each island to any island NOT owned by `pid`.
fn front_distances(gs: &GameState, pid: u8) -> Vec<u8> {
    let n = gs.map.len();
    let mut dist = vec![u8::MAX; n];
    let mut q = VecDeque::new();
    for (i, isl) in gs.islands.iter().enumerate() {
        if isl.owner != Some(pid) {
            dist[i] = 0;
            q.push_back(i);
        }
    }
    while let Some(cur) = q.pop_front() {
        let d = dist[cur];
        for &nb in gs.map.neighbors(cur) {
            if dist[nb] == u8::MAX {
                dist[nb] = d.saturating_add(1);
                q.push_back(nb);
            }
        }
    }
    dist
}

fn borders_dangerous_rival(gs: &GameState, pid: u8, island: usize, except: Option<usize>) -> bool {
    let leader = gs.richest_alive_player();
    gs.map.neighbors(island).iter().any(|&nb| {
        if Some(nb) == except {
            return false;
        }
        match gs.islands[nb].owner {
            Some(o) if o != pid => {
                (o == 0 || o == leader || gs.islands[nb].units >= 2) && gs.islands[nb].units >= 1
            }
            _ => false,
        }
    })
}

fn pick_raise_island(
    gs: &GameState,
    pid: u8,
    difficulty: AiDifficulty,
    final_round: bool,
) -> Option<usize> {
    let prof = profile(difficulty);
    let dist = front_distances(gs, pid);
    let leader = find_runaway_leader(gs).unwrap_or_else(|| gs.richest_alive_player());
    let mut best: Option<(usize, i32)> = None;

    for idx in 0..gs.map.len() {
        if gs.islands[idx].owner != Some(pid) || gs.islands[idx].units >= gs.capacity(idx) {
            continue;
        }
        let nbs = gs.map.neighbors(idx);
        let mut threat = 0i32;
        let mut opportunity = 0i32;
        let mut has_soft_target = false;
        let mut borders_rival = false;

        for &nb in nbs {
            if gs.islands[nb].owner != Some(pid) {
                let nb_units = gs.islands[nb].units;
                let d2 = def_eff2(gs, nb);
                if d2 <= 5 {
                    has_soft_target = true;
                }
                if let Some(o) = gs.islands[nb].owner {
                    threat = threat.max(nb_units);
                    if o == 0 || o == leader {
                        borders_rival = true;
                    }
                }
                let def = &gs.map.islands[nb];
                let gap = (d2 - 2 * (gs.islands[idx].units - 1)).abs();
                let mut opp_val = def.size.production() * 8 + (14 - gap * 2);
                if matches!(difficulty, AiDifficulty::Hard | AiDifficulty::Expert) {
                    opp_val += def.size.island_value() / 10;
                    if gs.islands[nb].owner == Some(leader) && leader != pid {
                        opp_val += 14;
                    }
                }
                opportunity = opportunity.max(opp_val);
            }
        }
        if final_round && !has_soft_target {
            continue;
        }
        let garrison_boost =
            if prof.keep_front_garrison && gs.islands[idx].units == 1 && borders_rival {
                26
            } else {
                0
            };
        let score = if dist[idx] == 1 {
            let need_def = (threat - gs.islands[idx].units + 1).max(0) * 4;
            30 + need_def + opportunity + garrison_boost + gs.islands[idx].units.min(5)
        } else {
            10 - (dist[idx].min(9) as i32)
        };
        if best.is_none_or(|(_, bs)| score > bs) {
            best = Some((idx, score));
        }
    }
    best.map(|(i, _)| i)
}

fn pick_reposition(
    gs: &GameState,
    pid: u8,
    difficulty: AiDifficulty,
) -> Option<(usize, usize)> {
    let prof = profile(difficulty);
    let dist = front_distances(gs, pid);
    for from in 0..gs.map.len() {
        if gs.islands[from].owner != Some(pid) || gs.islands[from].units < 2 {
            continue;
        }
        if dist[from] <= 1 {
            continue;
        }
        if prof.keep_front_garrison
            && gs.islands[from].units == 2
            && borders_dangerous_rival(gs, pid, from, None)
        {
            continue;
        }
        if let Some(to) = gs
            .map
            .neighbors(from)
            .iter()
            .copied()
            .filter(|&nb| {
                gs.islands[nb].owner == Some(pid)
                    && dist[nb] < dist[from]
                    && gs.islands[nb].units < gs.capacity(nb)
            })
            .min_by_key(|&nb| (dist[nb], gs.islands[nb].units))
        {
            return Some((from, to));
        }
    }
    None
}

fn pick_attack(
    gs: &GameState,
    pid: u8,
    difficulty: AiDifficulty,
) -> Option<(usize, usize)> {
    let prof = profile(difficulty);
    let richest = gs.richest_alive_player();
    let runaway = if prof.focus_leader {
        find_runaway_leader(gs).filter(|&l| l != pid)
    } else {
        None
    };

    let mut best: Option<((usize, usize), i32)> = None;
    for from in 0..gs.map.len() {
        if gs.islands[from].owner != Some(pid) || gs.islands[from].units < 2 {
            continue;
        }
        let my_u = gs.islands[from].units;
        let att_force = my_u - 1;
        let att2 = 2 * att_force;

        for &to in gs.map.neighbors(from) {
            if gs.islands[to].owner == Some(pid) {
                continue;
            }
            if prof.keep_front_garrison
                && my_u == 2
                && gs.islands[to].owner.is_none()
                && borders_dangerous_rival(gs, pid, from, Some(to))
            {
                continue;
            }

            let d2 = def_eff2(gs, to);
            let good_odds = match difficulty {
                AiDifficulty::Easy => att2 >= d2 + 6,
                AiDifficulty::Normal => att2 > d2 || (att_force >= 3 && att2 >= d2),
                AiDifficulty::Hard => att2 > d2 || (att_force >= 4 && d2 <= 4),
                AiDifficulty::Expert => {
                    att2 > d2
                        || (att_force >= 4 && d2 <= 4)
                        || (att_force >= 3 && att2 >= d2)
                }
            };
            if !good_odds {
                continue;
            }

            if difficulty == AiDifficulty::Easy {
                return Some((from, to));
            }

            // Expert focus_leader (§3.2): skip attacks on third-party rivals that don't border the leader.
            if let Some(ldr) = runaway {
                if let Some(owner) = gs.islands[to].owner {
                    if owner != ldr {
                        let borders_ldr = gs
                            .map
                            .neighbors(to)
                            .iter()
                            .any(|&nb| gs.islands[nb].owner == Some(ldr));
                        if !borders_ldr {
                            continue;
                        }
                    }
                }
            }

            let def = &gs.map.islands[to];
            let score = match difficulty {
                AiDifficulty::Normal => {
                    let neutral_bonus = if gs.islands[to].owner.is_none() { 7 } else { 4 };
                    let leader_bonus = if gs.islands[to].owner == Some(richest) && richest != pid {
                        6
                    } else {
                        0
                    };
                    let size_bonus = def.size.production() * 6;
                    let odds_bonus = (att2 - d2) * 3;
                    neutral_bonus + leader_bonus + size_bonus + odds_bonus
                }
                AiDifficulty::Hard | AiDifficulty::Expert => {
                    let size_val = def.size.production() * 12 + def.size.island_value() / 6;
                    let owner_val = match gs.islands[to].owner {
                        None => 10,
                        Some(o) if o == 0 || o == richest => 16,
                        Some(_) => 8,
                    };
                    let runaway_bonus = if runaway.is_some() && gs.islands[to].owner == runaway {
                        50
                    } else {
                        0
                    };
                    let weak_bonus = (16 - d2 * 2) + (att2 - d2) * 4;
                    size_val + owner_val + runaway_bonus + weak_bonus
                }
                AiDifficulty::Easy => 0,
            };

            if best.is_none_or(|(_, bs)| score > bs) {
                best = Some(((from, to), score));
            }
        }
    }
    best.map(|(pair, _)| pair)
}

/// Run an entire AI turn synchronously (used by unit tests, fast-forward, and headless match simulation).
pub fn play_full_ai_turn(
    gs: &mut GameState,
    difficulty: AiDifficulty,
) -> Vec<crate::sim::SimEvent> {
    let mut all_events = Vec::new();
    let start_player = gs.current;
    let start_round = gs.round;
    let mut budget = AiTurnBudget::default();
    let mut safety = 0usize;
    while gs.outcome.is_none()
        && gs.current == start_player
        && gs.round == start_round
        && safety < 180
    {
        let act = next_ai_action(gs, difficulty, &mut budget);
        match gs.apply(act) {
            Ok(evs) => all_events.extend(evs),
            Err(_) => {
                if let Ok(evs) = gs.apply(Action::NextPhase) {
                    all_events.extend(evs);
                } else {
                    break;
                }
            }
        }
        safety += 1;
    }
    all_events
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapId;
    use crate::sim::{
        MatchConfig, Player, PlayerKind, DEFAULT_ROUNDS, START_GOODS, START_MAIN_UNITS,
        START_MARKS, START_OUTPOST_UNITS,
    };

    #[test]
    fn test_u_d1_and_u_d5_ai_turn_valid_and_respects_capacity() {
        let maps = [
            MapId::Turku,
            MapId::Aland,
            MapId::HelsinkiPorvoo,
            MapId::Kvarken,
            MapId::Porvoo,
            MapId::Pettu,
            MapId::Random(7),
        ];
        for diff in AiDifficulty::ALL {
            for map in maps {
                for s in 1..=40u64 {
                    let (mut gs, _) = GameState::new(&MatchConfig {
                        seed: s * 131 + 17,
                        ai_count: 3,
                        difficulty: diff,
                        max_rounds: 12,
                        map,
                    });
                    // Advance past human turn to AI seat 1
                    gs.apply(Action::NextPhase).unwrap();
                    gs.apply(Action::NextPhase).unwrap();
                    gs.apply(Action::NextPhase).unwrap();
                    assert_eq!(gs.current, 1);

                    let mut budget = AiTurnBudget::default();
                    let mut steps = 0;
                    while gs.outcome.is_none() && gs.current == 1 && gs.round == 1 {
                        let act = next_ai_action(&gs, diff, &mut budget);
                        match act {
                            Action::RaiseUnit { island } => {
                                assert!(
                                    gs.islands[island].units < gs.capacity(island),
                                    "U-D5: AI tried to raise into full island"
                                );
                            }
                            Action::MoveUnit { to, .. } => {
                                assert!(
                                    gs.islands[to].units < gs.capacity(to),
                                    "U-D5: AI tried to move into full island"
                                );
                            }
                            _ => {}
                        }
                        gs.apply(act)
                            .unwrap_or_else(|e| panic!("U-D1: {diff:?} on {map:?} seed {s} emitted invalid {act:?}: {e}"));
                        steps += 1;
                        assert!(steps < 120, "AI turn failed to terminate");
                    }
                }
            }
        }
    }

    #[test]
    fn test_u_d2_full_ai_matches_terminate_all_maps_and_difficulties() {
        let maps = [
            MapId::Turku,
            MapId::Aland,
            MapId::HelsinkiPorvoo,
            MapId::Kvarken,
            MapId::Porvoo,
            MapId::Pettu,
            MapId::Random(7),
        ];
        for diff in AiDifficulty::ALL {
            for map in maps {
                for s in 1..=10u64 {
                    let players = vec![
                        Player::ai_seat(0, "A", 'Y', diff),
                        Player::ai_seat(1, "B", 'K', diff),
                        Player::ai_seat(2, "C", 'S', diff),
                    ];
                    let (mut gs, _) =
                        GameState::new_with_players(s * 79 + 3, map, players, DEFAULT_ROUNDS);
                    let mut turns = 0;
                    while gs.outcome.is_none() {
                        play_full_ai_turn(&mut gs, diff);
                        turns += 1;
                        assert!(turns <= 12 * 3 + 4);
                    }
                    assert!(gs.outcome.is_some());
                }
            }
        }
    }

    #[test]
    fn test_u_d3_strength_ordering_on_turku() {
        fn win_rate_vs_normal(x: AiDifficulty) -> f64 {
            let mut wins = 0usize;
            let total = 80usize;
            for i in 0..total {
                let seed = (i as u64 + 1) * 1009 + 37;
                let x_is_seat0 = i % 2 == 1;
                let players = if x_is_seat0 {
                    vec![
                        Player::ai_seat(0, "X", 'Y', x),
                        Player::ai_seat(1, "Norm", 'K', AiDifficulty::Normal),
                    ]
                } else {
                    vec![
                        Player::ai_seat(0, "Norm", 'Y', AiDifficulty::Normal),
                        Player::ai_seat(1, "X", 'K', x),
                    ]
                };
                let x_seat = if x_is_seat0 { 0u8 } else { 1u8 };
                let (mut gs, _) =
                    GameState::new_with_players(seed, MapId::Turku, players, DEFAULT_ROUNDS);
                while gs.outcome.is_none() {
                    let d = match gs.current_player().kind {
                        PlayerKind::Ai(d) => d,
                        _ => AiDifficulty::Normal,
                    };
                    play_full_ai_turn(&mut gs, d);
                }
                if gs.outcome.unwrap().winner == x_seat {
                    wins += 1;
                }
            }
            wins as f64 / total as f64
        }

        let r_easy = win_rate_vs_normal(AiDifficulty::Easy);
        let r_norm = win_rate_vs_normal(AiDifficulty::Normal);
        let r_hard = win_rate_vs_normal(AiDifficulty::Hard);
        let r_exp = win_rate_vs_normal(AiDifficulty::Expert);
        println!(
            "WIN_RATES vs Normal: Easy={:.1}%, Normal={:.1}%, Hard={:.1}%, Expert={:.1}%",
            r_easy * 100.0,
            r_norm * 100.0,
            r_hard * 100.0,
            r_exp * 100.0
        );

        assert!(
            (0.40..=0.60).contains(&r_norm),
            "Normal mirror {r_norm:.3} not in 0.50 +/- 0.10"
        );
        assert!(r_easy < r_norm, "Easy {r_easy:.3} must be < Normal {r_norm:.3}");
        assert!(r_norm < r_hard, "Normal {r_norm:.3} must be < Hard {r_hard:.3}");
        assert!(r_hard < r_exp, "Hard {r_hard:.3} must be < Expert {r_exp:.3}");
        assert!(r_exp >= 0.60, "Expert {r_exp:.3} must be >= 0.60");
    }

    #[test]
    fn test_u_d4_start_bonuses() {
        let (gs_exp, _) = GameState::new(&MatchConfig {
            seed: 5,
            ai_count: 1,
            difficulty: AiDifficulty::Expert,
            max_rounds: 12,
            map: MapId::Turku,
        });
        let p_exp = &gs_exp.players[1];
        assert_eq!(p_exp.marks, START_MARKS + 12);
        assert_eq!(
            p_exp.goods,
            [START_GOODS[0] + 1, START_GOODS[1] + 1, START_GOODS[2] + 1]
        );
        let (main1, out1) = gs_exp.map.starts[1];
        assert_eq!(gs_exp.islands[main1].units, START_MAIN_UNITS + 1); // 5
        assert_eq!(gs_exp.islands[out1].units, START_OUTPOST_UNITS + 1); // 3

        let (gs_easy, _) = GameState::new(&MatchConfig {
            seed: 5,
            ai_count: 1,
            difficulty: AiDifficulty::Easy,
            max_rounds: 12,
            map: MapId::Turku,
        });
        assert_eq!(gs_easy.players[1].marks, START_MARKS - 6);
    }

    #[test]
    fn test_u_d6_serialization_round_trips_all_difficulty_kinds() {
        let players = vec![
            Player::ai_seat(0, "E", 'Y', AiDifficulty::Easy),
            Player::ai_seat(1, "N", 'K', AiDifficulty::Normal),
            Player::ai_seat(2, "H", 'S', AiDifficulty::Hard),
            Player::ai_seat(3, "X", 'O', AiDifficulty::Expert),
        ];
        let (gs, _) = GameState::new_with_players(88, MapId::Aland, players, 12);
        let enc = gs.serialize();
        assert!(enc.contains(",1,") && enc.contains(",2,") && enc.contains(",4,") && enc.contains(",5,"));
        let dec = GameState::deserialize(&enc).expect("deserialize");
        assert_eq!(gs, dec);
    }
}
