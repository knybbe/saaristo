//! Competent, fast, guaranteed-terminating AI heuristics for Saaristo.

use std::collections::VecDeque;

use crate::map::{neighbors, Good, ISLANDS, ISLAND_COUNT};
use crate::sim::{Action, AiDifficulty, GameState, Phase};

/// Budget tracker so an AI turn is mathematically guaranteed to terminate.
#[derive(Clone, Debug, Default)]
pub struct AiTurnBudget {
    pub trades: u8,
    pub raises: u8,
    pub moves: u8,
    pub attacks: u8,
}

/// Choose the next single `Action` for the current player given `difficulty` and `budget`.
/// Always returns a valid action and guarantees progression through `Produce -> Trade -> Conquer -> End Turn`.
pub fn next_ai_action(gs: &GameState, difficulty: AiDifficulty, budget: &mut AiTurnBudget) -> Action {
    if gs.outcome.is_some() {
        return Action::NextPhase;
    }
    let pid = gs.current as u8;
    let p = &gs.players[gs.current];
    let final_round = gs.round >= gs.max_rounds;

    match gs.phase {
        Phase::Produce => Action::NextPhase,
        Phase::Trade => {
            let max_trades = match difficulty {
                AiDifficulty::Easy => 2,
                AiDifficulty::Normal => 12,
            };
            if budget.trades >= max_trades {
                return Action::NextPhase;
            }
            let sets = p.goods[0].min(p.goods[1]).min(p.goods[2]);
            let want_sets = match (difficulty, final_round) {
                (AiDifficulty::Easy, _) => 1,
                (AiDifficulty::Normal, true) => 2, // Conserve wealth in final round unless grabbing weak islands
                (AiDifficulty::Normal, false) => 6,
            };

            // On the final round, don't sell goods at a 1-mark spread discount unless needed to buy a missing set piece.
            if !final_round || sets < want_sets {
                let mut best_sell: Option<(Good, i32)> = None;
                for g in Good::ALL {
                    let qty = p.goods[g.idx()];
                    let sell_p = gs.market.sell_price(g);
                    let high_price = sell_p >= g.base_price();
                    let excess = qty - (sets + 1).max(1);
                    if (excess >= 1 && (high_price || qty >= 2)) || (qty >= 3 && sell_p >= g.min_price()) {
                        let score = sell_p * 2 + excess * 3;
                        if best_sell.is_none_or(|(_, bs)| score > bs) {
                            best_sell = Some((g, score));
                        }
                    }
                }
                if let Some((g, _)) = best_sell {
                    let qty = p.goods[g.idx()];
                    let min_g = p.goods[0].min(p.goods[1]).min(p.goods[2]);
                    if qty > min_g + 1 || (gs.market.sell_price(g) >= g.base_price() + 2 && qty > 1) {
                        budget.trades += 1;
                        return Action::Sell(g);
                    }
                }
            }

            if sets < want_sets {
                let scarcest = Good::ALL
                    .into_iter()
                    .min_by_key(|&g| (p.goods[g.idx()], gs.market.buy_price(g)))
                    .unwrap();
                let buy_p = gs.market.buy_price(scarcest);
                let max_willing = match difficulty {
                    AiDifficulty::Easy => scarcest.base_price(),
                    AiDifficulty::Normal => scarcest.base_price() + 7,
                };
                if p.marks >= buy_p && buy_p <= max_willing {
                    budget.trades += 1;
                    return Action::Buy(scarcest);
                }
            }

            Action::NextPhase
        }
        Phase::Conquer => {
            let (max_raises, max_moves, max_attacks) = match (difficulty, final_round) {
                (AiDifficulty::Easy, _) => (1, 1, 1),
                (AiDifficulty::Normal, true) => (2, 10, 14),
                (AiDifficulty::Normal, false) => (8, 10, 14),
            };

            // 1. Raise units on the best border island (on final round, only raise if adjacent to a conquerable <=2-unit target).
            if budget.raises < max_raises && p.can_raise_unit() {
                if let Some(target_isl) = pick_raise_island(gs, pid, final_round) {
                    budget.raises += 1;
                    return Action::RaiseUnit { island: target_isl };
                }
            }

            // 2. Move spare units from interior islands toward the nearest border.
            if budget.moves < max_moves {
                if let Some((from, to)) = pick_reposition(gs, pid) {
                    budget.moves += 1;
                    return Action::MoveUnit { from, to };
                }
            }

            // 3. Attack neighboring neutral or enemy islands where odds are good.
            if budget.attacks < max_attacks {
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
fn front_distances(gs: &GameState, pid: u8) -> [u8; ISLAND_COUNT] {
    let mut dist = [u8::MAX; ISLAND_COUNT];
    let mut q = VecDeque::new();
    for i in 0..ISLAND_COUNT {
        if gs.islands[i].owner != Some(pid) {
            dist[i] = 0;
            q.push_back(i);
        }
    }
    while let Some(cur) = q.pop_front() {
        let d = dist[cur];
        for nb in neighbors(cur) {
            if dist[nb] == u8::MAX {
                dist[nb] = d.saturating_add(1);
                q.push_back(nb);
            }
        }
    }
    dist
}

fn pick_raise_island(gs: &GameState, pid: u8, final_round: bool) -> Option<usize> {
    let dist = front_distances(gs, pid);
    let mut best: Option<(usize, i32)> = None;
    for idx in 0..ISLAND_COUNT {
        if gs.islands[idx].owner != Some(pid) {
            continue;
        }
        let nbs = neighbors(idx);
        let mut threat = 0i32;
        let mut opportunity = 0i32;
        let mut has_soft_target = false;
        for nb in nbs {
            if gs.islands[nb].owner != Some(pid) {
                let nb_units = gs.islands[nb].units;
                if nb_units <= 2 {
                    has_soft_target = true;
                }
                if gs.islands[nb].owner.is_some() {
                    threat = threat.max(nb_units);
                }
                let gap = (nb_units + 2 - gs.islands[idx].units).abs();
                let opp_val = ISLANDS[nb].size as i32 * 6 + (12 - gap * 2);
                opportunity = opportunity.max(opp_val);
            }
        }
        if final_round && !has_soft_target {
            continue;
        }
        let score = if dist[idx] == 1 {
            let need_def = (threat - gs.islands[idx].units + 1).max(0) * 4;
            30 + need_def + opportunity + gs.islands[idx].units.min(5)
        } else {
            10 - (dist[idx].min(9) as i32)
        };
        if best.is_none_or(|(_, bs)| score > bs) {
            best = Some((idx, score));
        }
    }
    best.map(|(i, _)| i)
}

fn pick_reposition(gs: &GameState, pid: u8) -> Option<(usize, usize)> {
    let dist = front_distances(gs, pid);
    for from in 0..ISLAND_COUNT {
        if gs.islands[from].owner != Some(pid) || gs.islands[from].units < 2 {
            continue;
        }
        if dist[from] <= 1 {
            continue;
        }
        if let Some(to) = neighbors(from)
            .into_iter()
            .filter(|&nb| gs.islands[nb].owner == Some(pid) && dist[nb] < dist[from])
            .min_by_key(|&nb| (dist[nb], gs.islands[nb].units))
        {
            return Some((from, to));
        }
    }
    None
}

fn pick_attack(gs: &GameState, pid: u8, difficulty: AiDifficulty) -> Option<(usize, usize)> {
    let leader = gs.richest_alive_player();
    let mut best: Option<((usize, usize), i32)> = None;
    for from in 0..ISLAND_COUNT {
        if gs.islands[from].owner != Some(pid) || gs.islands[from].units < 2 {
            continue;
        }
        let my_u = gs.islands[from].units;
        let att_force = my_u - 1;
        for to in neighbors(from) {
            if gs.islands[to].owner == Some(pid) {
                continue;
            }
            let def_u = gs.islands[to].units;
            let good_odds = match difficulty {
                AiDifficulty::Easy => att_force >= def_u + 3,
                AiDifficulty::Normal => att_force > def_u || (att_force >= 3 && att_force >= def_u),
            };
            if !good_odds {
                continue;
            }
            let neutral_bonus = if gs.islands[to].owner.is_none() { 7 } else { 4 };
            let leader_bonus = if gs.islands[to].owner == Some(leader) && leader != pid { 6 } else { 0 };
            let size_bonus = ISLANDS[to].size as i32 * 6;
            let odds_bonus = (att_force - def_u) * 5;
            let score = neutral_bonus + leader_bonus + size_bonus + odds_bonus;
            if best.is_none_or(|(_, bs)| score > bs) {
                best = Some(((from, to), score));
            }
        }
    }
    best.map(|(pair, _)| pair)
}

/// Run an entire AI turn synchronously (used by unit tests and headless match simulation).
#[allow(dead_code)]
pub fn play_full_ai_turn(gs: &mut GameState, difficulty: AiDifficulty) -> Vec<crate::sim::SimEvent> {
    let mut all_events = Vec::new();
    let start_player = gs.current;
    let start_round = gs.round;
    let mut budget = AiTurnBudget::default();
    let mut safety = 0usize;
    while gs.outcome.is_none() && gs.current == start_player && gs.round == start_round && safety < 80 {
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
