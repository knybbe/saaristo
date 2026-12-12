//! Pure, serializable, deterministic simulation for Saaristo.
//! Zero rendering or platform dependencies — ready for future online multiplayer.

use crate::map::{are_adjacent, Good, ISLANDS, ISLAND_COUNT, START_PAIRS};

pub const DEFAULT_ROUNDS: u32 = 12;
pub const START_MARKS: i32 = 18;
pub const START_GOODS: [i32; 3] = [1, 1, 1];
pub const START_MAIN_UNITS: i32 = 4;
pub const START_OUTPOST_UNITS: i32 = 2;
/// Cost to raise 1 unit (boat + crew): 1 Tar + 1 Fish + 1 Timber.
pub const UNIT_COST: [i32; 3] = [1, 1, 1];
/// Marks value per island size unit in wealth scoring.
pub const ISLAND_VALUE_PER_SIZE: i32 = 45;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AiDifficulty {
    Easy,
    Normal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlayerKind {
    Human,
    Ai(AiDifficulty),
    /// Reserved for future online multiplayer; not constructed in v0.1.0.
    #[allow(dead_code)]
    Remote,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    pub id: u8,
    pub name: String,
    pub badge: char,
    pub kind: PlayerKind,
    pub marks: i32,
    pub goods: [i32; 3],
    pub eliminated: bool,
}

impl Player {
    pub fn can_raise_unit(&self) -> bool {
        self.goods[0] >= UNIT_COST[0] && self.goods[1] >= UNIT_COST[1] && self.goods[2] >= UNIT_COST[2]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IslandState {
    pub owner: Option<u8>,
    pub units: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Produce,
    Trade,
    Conquer,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::Produce => "Produce",
            Phase::Trade => "Trade",
            Phase::Conquer => "Conquer",
        }
    }

    pub fn next_label(self) -> &'static str {
        match self {
            Phase::Produce => "Next: Trade",
            Phase::Trade => "Next: Conquer",
            Phase::Conquer => "End Turn",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PriceTrend {
    Down,
    Flat,
    Up,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Market {
    pub prices: [i32; 3],
    pub round_start_prices: [i32; 3],
}

impl Market {
    pub fn new() -> Self {
        let base = [
            Good::Tar.base_price(),
            Good::Fish.base_price(),
            Good::Timber.base_price(),
        ];
        Market { prices: base, round_start_prices: base }
    }

    pub fn buy_price(&self, good: Good) -> i32 {
        self.prices[good.idx()]
    }

    /// Sell price is 1 mark below buy price (min 1) so buy-then-sell cannot mint marks.
    pub fn sell_price(&self, good: Good) -> i32 {
        (self.prices[good.idx()] - 1).max(1)
    }

    pub fn trend(&self, good: Good) -> PriceTrend {
        let i = good.idx();
        if self.prices[i] > self.round_start_prices[i] {
            PriceTrend::Up
        } else if self.prices[i] < self.round_start_prices[i] {
            PriceTrend::Down
        } else {
            PriceTrend::Flat
        }
    }

    pub fn apply_buy(&mut self, good: Good) -> i32 {
        let cost = self.buy_price(good);
        let i = good.idx();
        self.prices[i] = (self.prices[i] + 1).min(good.max_price());
        cost
    }

    pub fn apply_sell(&mut self, good: Good) -> i32 {
        let gain = self.sell_price(good);
        let i = good.idx();
        self.prices[i] = (self.prices[i] - 1).max(good.min_price());
        gain
    }

    /// Drift 1 mark back toward equilibrium at the end of each full round.
    pub fn drift_round(&mut self) {
        for g in Good::ALL {
            let i = g.idx();
            let base = g.base_price();
            if self.prices[i] > base {
                self.prices[i] -= 1;
            } else if self.prices[i] < base {
                self.prices[i] += 1;
            }
        }
        self.round_start_prices = self.prices;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WinReason {
    Domination,
    Wealth,
    Elimination,
}

impl WinReason {
    pub fn label(self) -> &'static str {
        match self {
            WinReason::Domination => "Domination (70%+ islands)",
            WinReason::Wealth => "Most Wealth",
            WinReason::Elimination => "Eliminated",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MatchOutcome {
    pub winner: u8,
    pub reason: WinReason,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    NextPhase,
    Buy(Good),
    Sell(Good),
    RaiseUnit { island: usize },
    Attack { from: usize, to: usize },
    MoveUnit { from: usize, to: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BattleResult {
    pub from: usize,
    pub to: usize,
    pub attacker: u8,
    pub defender: Option<u8>,
    pub att_dice: Vec<u8>,
    pub def_dice: Vec<u8>,
    pub att_loss: i32,
    pub def_loss: i32,
    pub conquered: bool,
    pub att_remaining: i32,
    pub def_remaining: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SimEvent {
    Produced { player: u8, island: usize, good: Good, amount: i32 },
    Traded { player: u8, good: Good, bought: bool, price: i32 },
    Raised { player: u8, island: usize },
    Moved { player: u8, from: usize, to: usize },
    Battle(BattleResult),
    PhaseChanged { player: u8, round: u32, phase: Phase },
    MarketDrifted { prices: [i32; 3] },
    PlayerEliminated { player: u8 },
    GameOver(MatchOutcome),
}

/// Deterministic SplitMix64 PRNG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rng {
    pub state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let s = if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed };
        Rng { state: s }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn roll_d6(&mut self) -> u8 {
        ((self.next_u64() % 6) + 1) as u8
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub seed: u64,
    pub rng: Rng,
    pub max_rounds: u32,
    pub round: u32,
    pub current: usize,
    pub phase: Phase,
    pub players: Vec<Player>,
    pub islands: [IslandState; ISLAND_COUNT],
    pub market: Market,
    pub outcome: Option<MatchOutcome>,
    /// Tracks whether current player has already collected production for this turn.
    pub produced_this_turn: bool,
}

const AI_NAMES: [&str; 3] = ["Kari", "Signe", "Olof"];
const PLAYER_BADGES: [char; 4] = ['Y', 'K', 'S', 'O'];

impl GameState {
    /// Start a new match with 1 Human + `ai_count` AI players (clamped to 1..=3).
    pub fn new(seed: u64, ai_count: usize, difficulty: AiDifficulty, max_rounds: u32) -> (Self, Vec<SimEvent>) {
        let ai_count = ai_count.clamp(1, 3);
        let mut players = Vec::with_capacity(1 + ai_count);
        players.push(Player {
            id: 0,
            name: "You".to_string(),
            badge: PLAYER_BADGES[0],
            kind: PlayerKind::Human,
            marks: START_MARKS,
            goods: START_GOODS,
            eliminated: false,
        });
        for i in 0..ai_count {
            players.push(Player {
                id: (i + 1) as u8,
                name: AI_NAMES[i].to_string(),
                badge: PLAYER_BADGES[i + 1],
                kind: PlayerKind::Ai(difficulty),
                marks: START_MARKS,
                goods: START_GOODS,
                eliminated: false,
            });
        }
        Self::new_with_players(seed, players, max_rounds)
    }

    /// Start a new match with an explicit seat roster (supports AI-vs-AI tests & future Remote).
    pub fn new_with_players(seed: u64, players: Vec<Player>, max_rounds: u32) -> (Self, Vec<SimEvent>) {
        assert!((2..=4).contains(&players.len()), "Saaristo requires 2..=4 seats");
        let mut islands = [IslandState { owner: None, units: 1 }; ISLAND_COUNT];
        for (i, def) in ISLANDS.iter().enumerate() {
            islands[i] = IslandState { owner: None, units: def.neutral_units };
        }
        for (seat, &(main_id, out_id)) in START_PAIRS.iter().take(players.len()).enumerate() {
            islands[main_id] = IslandState { owner: Some(seat as u8), units: START_MAIN_UNITS };
            islands[out_id] = IslandState { owner: Some(seat as u8), units: START_OUTPOST_UNITS };
        }

        let mut gs = GameState {
            seed,
            rng: Rng::new(seed),
            max_rounds: max_rounds.max(1),
            round: 1,
            current: 0,
            phase: Phase::Produce,
            players,
            islands,
            market: Market::new(),
            outcome: None,
            produced_this_turn: false,
        };
        let events = gs.run_production();
        (gs, events)
    }

    pub fn current_player(&self) -> &Player {
        &self.players[self.current]
    }

    pub fn owned_count(&self, player_id: u8) -> usize {
        self.islands.iter().filter(|isl| isl.owner == Some(player_id)).count()
    }

    pub fn total_units(&self, player_id: u8) -> i32 {
        self.islands
            .iter()
            .filter(|isl| isl.owner == Some(player_id))
            .map(|isl| isl.units)
            .sum()
    }

    /// Domination threshold: own >= 70% of islands (12 of 16).
    pub fn domination_target() -> usize {
        (ISLAND_COUNT * 7).div_ceil(10)
    }

    /// Human-readable outcome reason describing the true victory condition.
    pub fn outcome_reason_text(&self, outcome: MatchOutcome) -> String {
        match outcome.reason {
            WinReason::Domination => {
                let held = self.owned_count(outcome.winner);
                let all_rivals_eliminated = self
                    .players
                    .iter()
                    .filter(|p| p.id != outcome.winner)
                    .all(|p| p.eliminated && self.owned_count(p.id) == 0);
                if all_rivals_eliminated {
                    "Domination (all rivals eliminated)".to_string()
                } else {
                    format!("Domination (holds {held} of {ISLAND_COUNT} islands)")
                }
            }
            other => other.label().to_string(),
        }
    }

    /// Wealth = marks + goods at current market buy price + owned island size * ISLAND_VALUE_PER_SIZE.
    pub fn wealth(&self, player_id: u8) -> i32 {
        let Some(p) = self.players.get(player_id as usize) else { return 0 };
        let goods_val = p.goods[0] * self.market.prices[0]
            + p.goods[1] * self.market.prices[1]
            + p.goods[2] * self.market.prices[2];
        let island_val: i32 = self
            .islands
            .iter()
            .enumerate()
            .filter(|(_, isl)| isl.owner == Some(player_id))
            .map(|(idx, _)| ISLANDS[idx].size as i32 * ISLAND_VALUE_PER_SIZE)
            .sum();
        p.marks + goods_val + island_val
    }

    /// Apply a player action deterministically, returning resulting events or an error reason.
    pub fn apply(&mut self, action: Action) -> Result<Vec<SimEvent>, &'static str> {
        if self.outcome.is_some() {
            return Err("Match is already over");
        }
        let mut events = Vec::new();
        let pid = self.current as u8;

        match action {
            Action::Buy(good) => {
                if self.phase != Phase::Trade {
                    return Err("Trading is only allowed in the Trade phase");
                }
                let cost = self.market.buy_price(good);
                if self.players[self.current].marks < cost {
                    return Err("Not enough marks");
                }
                let paid = self.market.apply_buy(good);
                self.players[self.current].marks -= paid;
                self.players[self.current].goods[good.idx()] += 1;
                events.push(SimEvent::Traded { player: pid, good, bought: true, price: paid });
            }
            Action::Sell(good) => {
                if self.phase != Phase::Trade {
                    return Err("Trading is only allowed in the Trade phase");
                }
                if self.players[self.current].goods[good.idx()] <= 0 {
                    return Err("No units of this good to sell");
                }
                let gain = self.market.apply_sell(good);
                self.players[self.current].goods[good.idx()] -= 1;
                self.players[self.current].marks += gain;
                events.push(SimEvent::Traded { player: pid, good, bought: false, price: gain });
            }
            Action::RaiseUnit { island } => {
                if self.phase != Phase::Conquer {
                    return Err("Units can only be raised in the Conquer phase");
                }
                if island >= ISLAND_COUNT || self.islands[island].owner != Some(pid) {
                    return Err("Select one of your own islands");
                }
                if !self.players[self.current].can_raise_unit() {
                    return Err("Need 1 Tar, 1 Fish and 1 Timber");
                }
                for i in 0..3 {
                    self.players[self.current].goods[i] -= UNIT_COST[i];
                }
                self.islands[island].units += 1;
                events.push(SimEvent::Raised { player: pid, island });
            }
            Action::MoveUnit { from, to } => {
                if self.phase != Phase::Conquer {
                    return Err("Units can only move in the Conquer phase");
                }
                if !are_adjacent(from, to) {
                    return Err("Islands are not connected by a sea lane");
                }
                if self.islands[from].owner != Some(pid) || self.islands[to].owner != Some(pid) {
                    return Err("Both islands must belong to you");
                }
                if self.islands[from].units < 2 {
                    return Err("Must leave at least 1 unit on the origin island");
                }
                self.islands[from].units -= 1;
                self.islands[to].units += 1;
                events.push(SimEvent::Moved { player: pid, from, to });
            }
            Action::Attack { from, to } => {
                if self.phase != Phase::Conquer {
                    return Err("Attacks are only allowed in the Conquer phase");
                }
                if !are_adjacent(from, to) {
                    return Err("Target island is not adjacent");
                }
                if self.islands[from].owner != Some(pid) {
                    return Err("Must attack from your own island");
                }
                if self.islands[to].owner == Some(pid) {
                    return Err("Cannot attack your own island");
                }
                if self.islands[from].units < 2 {
                    return Err("Need at least 2 units to attack");
                }
                let battle = self.resolve_battle(from, to);
                let defender_id = battle.defender;
                let conquered = battle.conquered;
                events.push(SimEvent::Battle(battle));

                if conquered {
                    if let Some(def) = defender_id {
                        if self.owned_count(def) == 0 && !self.players[def as usize].eliminated {
                            self.players[def as usize].eliminated = true;
                            events.push(SimEvent::PlayerEliminated { player: def });
                        }
                    }
                    self.check_midgame_outcome(&mut events);
                }
            }
            Action::NextPhase => {
                match self.phase {
                    Phase::Produce => {
                        self.phase = Phase::Trade;
                        events.push(SimEvent::PhaseChanged {
                            player: pid,
                            round: self.round,
                            phase: Phase::Trade,
                        });
                    }
                    Phase::Trade => {
                        self.phase = Phase::Conquer;
                        events.push(SimEvent::PhaseChanged {
                            player: pid,
                            round: self.round,
                            phase: Phase::Conquer,
                        });
                    }
                    Phase::Conquer => {
                        self.advance_turn(&mut events);
                    }
                }
            }
        }

        Ok(events)
    }

    fn run_production(&mut self) -> Vec<SimEvent> {
        let mut events = Vec::new();
        if self.produced_this_turn || self.outcome.is_some() {
            return events;
        }
        self.produced_this_turn = true;
        let pid = self.current as u8;
        for (idx, isl) in self.islands.iter().enumerate() {
            if isl.owner == Some(pid) {
                let def = ISLANDS[idx];
                let amount = def.size as i32;
                self.players[self.current].goods[def.good.idx()] += amount;
                events.push(SimEvent::Produced {
                    player: pid,
                    island: idx,
                    good: def.good,
                    amount,
                });
            }
        }
        events
    }

    fn resolve_battle(&mut self, from: usize, to: usize) -> BattleResult {
        let attacker = self.current as u8;
        let defender = self.islands[to].owner;
        let att_count = (self.islands[from].units - 1).clamp(1, 3) as usize;
        let def_count = self.islands[to].units.clamp(1, 2) as usize;

        let mut att_dice = Vec::with_capacity(att_count);
        for _ in 0..att_count {
            att_dice.push(self.rng.roll_d6());
        }
        let mut def_dice = Vec::with_capacity(def_count);
        for _ in 0..def_count {
            def_dice.push(self.rng.roll_d6());
        }
        att_dice.sort_unstable_by(|a, b| b.cmp(a));
        def_dice.sort_unstable_by(|a, b| b.cmp(a));

        let pairs = att_dice.len().min(def_dice.len());
        let mut att_loss = 0;
        let mut def_loss = 0;
        for i in 0..pairs {
            if att_dice[i] > def_dice[i] {
                def_loss += 1;
            } else {
                att_loss += 1;
            }
        }

        self.islands[from].units -= att_loss;
        self.islands[to].units -= def_loss;

        let mut conquered = false;
        if self.islands[to].units <= 0 {
            conquered = true;
            // Move all attacking force minus 1 garrison onto the conquered island.
            let move_in = (self.islands[from].units - 1).max(1);
            self.islands[from].units -= move_in;
            self.islands[to].owner = Some(attacker);
            self.islands[to].units = move_in;
        }

        BattleResult {
            from,
            to,
            attacker,
            defender,
            att_dice,
            def_dice,
            att_loss,
            def_loss,
            conquered,
            att_remaining: self.islands[from].units,
            def_remaining: self.islands[to].units,
        }
    }

    fn check_midgame_outcome(&mut self, events: &mut Vec<SimEvent>) {
        // 1. Check domination (>= 70% of islands).
        let target = Self::domination_target();
        for p in &self.players {
            if !p.eliminated && self.owned_count(p.id) >= target {
                let outcome = MatchOutcome { winner: p.id, reason: WinReason::Domination };
                self.outcome = Some(outcome);
                events.push(SimEvent::GameOver(outcome));
                return;
            }
        }
        // 2. If the human player (any Human seat) lost all islands, end the match immediately.
        if let Some(human) = self.players.iter().find(|p| p.kind == PlayerKind::Human && p.eliminated) {
            let _ = human;
            let winner = self.richest_alive_player();
            let outcome = MatchOutcome { winner, reason: WinReason::Elimination };
            self.outcome = Some(outcome);
            events.push(SimEvent::GameOver(outcome));
            return;
        }
        // 3. If only one player survives, they win by domination.
        let alive: Vec<u8> = self.players.iter().filter(|p| !p.eliminated).map(|p| p.id).collect();
        if alive.len() == 1 {
            let outcome = MatchOutcome { winner: alive[0], reason: WinReason::Domination };
            self.outcome = Some(outcome);
            events.push(SimEvent::GameOver(outcome));
        }
    }

    fn advance_turn(&mut self, events: &mut Vec<SimEvent>) {
        let n = self.players.len();
        let mut next = self.current + 1;
        let mut wrapped = false;

        loop {
            if next >= n {
                next = 0;
                wrapped = true;
            }
            if !self.players[next].eliminated {
                break;
            }
            next += 1;
            if next == self.current {
                break;
            }
        }

        if wrapped {
            self.market.drift_round();
            events.push(SimEvent::MarketDrifted { prices: self.market.prices });
            if self.round >= self.max_rounds {
                let winner = self.richest_alive_player();
                let outcome = MatchOutcome { winner, reason: WinReason::Wealth };
                self.outcome = Some(outcome);
                events.push(SimEvent::GameOver(outcome));
                return;
            }
            self.round += 1;
        }

        self.current = next;
        self.phase = Phase::Produce;
        self.produced_this_turn = false;
        events.push(SimEvent::PhaseChanged {
            player: self.current as u8,
            round: self.round,
            phase: Phase::Produce,
        });
        let prod = self.run_production();
        events.extend(prod);
    }

    pub fn richest_alive_player(&self) -> u8 {
        self.players
            .iter()
            .filter(|p| !p.eliminated)
            .max_by(|a, b| {
                self.wealth(a.id)
                    .cmp(&self.wealth(b.id))
                    .then_with(|| self.owned_count(a.id).cmp(&self.owned_count(b.id)))
                    .then_with(|| self.total_units(a.id).cmp(&self.total_units(b.id)))
                    .then_with(|| b.id.cmp(&a.id)) // lower seat index wins exact ties
            })
            .map(|p| p.id)
            .unwrap_or(0)
    }

    /// Compact deterministic serialization of full game state (for save / online sync).
    #[allow(dead_code)]
    pub fn serialize(&self) -> String {
        let mut s = format!(
            "v1|{}|{}|{}|{}|{}|{}|{}|{},{},{}|{},{},{}|",
            self.seed,
            self.rng.state,
            self.max_rounds,
            self.round,
            self.current,
            match self.phase {
                Phase::Produce => 0,
                Phase::Trade => 1,
                Phase::Conquer => 2,
            },
            if self.produced_this_turn { 1 } else { 0 },
            self.market.prices[0],
            self.market.prices[1],
            self.market.prices[2],
            self.market.round_start_prices[0],
            self.market.round_start_prices[1],
            self.market.round_start_prices[2],
        );
        match self.outcome {
            None => s.push_str("none|"),
            Some(o) => {
                let r = match o.reason {
                    WinReason::Domination => 0,
                    WinReason::Wealth => 1,
                    WinReason::Elimination => 2,
                };
                s.push_str(&format!("{},{}|", o.winner, r));
            }
        }
        // Players
        for (i, p) in self.players.iter().enumerate() {
            if i > 0 {
                s.push(';');
            }
            let k = match p.kind {
                PlayerKind::Human => 0,
                PlayerKind::Ai(AiDifficulty::Easy) => 1,
                PlayerKind::Ai(AiDifficulty::Normal) => 2,
                PlayerKind::Remote => 3,
            };
            s.push_str(&format!(
                "{},{},{},{},{},{},{},{},{}",
                p.id,
                p.name,
                p.badge,
                k,
                p.marks,
                p.goods[0],
                p.goods[1],
                p.goods[2],
                if p.eliminated { 1 } else { 0 }
            ));
        }
        s.push('|');
        // Islands
        for (i, isl) in self.islands.iter().enumerate() {
            if i > 0 {
                s.push(';');
            }
            let own: i32 = isl.owner.map(|v| v as i32).unwrap_or(-1);
            s.push_str(&format!("{},{}", own, isl.units));
        }
        s
    }

    #[allow(dead_code)]
    pub fn deserialize(raw: &str) -> Result<Self, &'static str> {
        let parts: Vec<&str> = raw.split('|').collect();
        if parts.len() != 13 || parts[0] != "v1" {
            return Err("invalid format");
        }
        let seed: u64 = parts[1].parse().map_err(|_| "bad seed")?;
        let rng_state: u64 = parts[2].parse().map_err(|_| "bad rng")?;
        let max_rounds: u32 = parts[3].parse().map_err(|_| "bad max_rounds")?;
        let round: u32 = parts[4].parse().map_err(|_| "bad round")?;
        let current: usize = parts[5].parse().map_err(|_| "bad current")?;
        let phase = match parts[6] {
            "0" => Phase::Produce,
            "1" => Phase::Trade,
            "2" => Phase::Conquer,
            _ => return Err("bad phase"),
        };
        let produced_this_turn = parts[7] == "1";

        let parse_triple = |s: &str| -> Result<[i32; 3], &'static str> {
            let v: Vec<i32> = s.split(',').map(|x| x.parse::<i32>()).collect::<Result<_, _>>().map_err(|_| "bad triple")?;
            if v.len() != 3 { return Err("bad triple len"); }
            Ok([v[0], v[1], v[2]])
        };
        let prices = parse_triple(parts[8])?;
        let round_start_prices = parse_triple(parts[9])?;

        let outcome = if parts[10] == "none" {
            None
        } else {
            let mut it = parts[10].split(',');
            let winner: u8 = it.next().ok_or("bad outcome")?.parse().map_err(|_| "bad winner")?;
            let reason = match it.next().ok_or("bad reason")? {
                "0" => WinReason::Domination,
                "1" => WinReason::Wealth,
                "2" => WinReason::Elimination,
                _ => return Err("bad reason"),
            };
            Some(MatchOutcome { winner, reason })
        };

        let mut players = Vec::new();
        for chunk in parts[11].split(';') {
            let f: Vec<&str> = chunk.split(',').collect();
            if f.len() != 9 { return Err("bad player"); }
            let kind = match f[3] {
                "0" => PlayerKind::Human,
                "1" => PlayerKind::Ai(AiDifficulty::Easy),
                "2" => PlayerKind::Ai(AiDifficulty::Normal),
                "3" => PlayerKind::Remote,
                _ => return Err("bad kind"),
            };
            players.push(Player {
                id: f[0].parse().map_err(|_| "bad pid")?,
                name: f[1].to_string(),
                badge: f[2].chars().next().ok_or("bad badge")?,
                kind,
                marks: f[4].parse().map_err(|_| "bad marks")?,
                goods: [
                    f[5].parse().map_err(|_| "bad g0")?,
                    f[6].parse().map_err(|_| "bad g1")?,
                    f[7].parse().map_err(|_| "bad g2")?,
                ],
                eliminated: f[8] == "1",
            });
        }

        let mut islands = [IslandState { owner: None, units: 1 }; ISLAND_COUNT];
        let isl_chunks: Vec<&str> = parts[12].split(';').collect();
        if isl_chunks.len() != ISLAND_COUNT {
            return Err("bad islands len");
        }
        for (i, chunk) in isl_chunks.iter().enumerate() {
            let mut it = chunk.split(',');
            let own: i32 = it.next().ok_or("bad own")?.parse().map_err(|_| "bad own")?;
            let units: i32 = it.next().ok_or("bad units")?.parse().map_err(|_| "bad units")?;
            islands[i] = IslandState {
                owner: if own < 0 { None } else { Some(own as u8) },
                units,
            };
        }

        Ok(GameState {
            seed,
            rng: Rng { state: rng_state },
            max_rounds,
            round,
            current,
            phase,
            players,
            islands,
            market: Market { prices, round_start_prices },
            outcome,
            produced_this_turn,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{next_ai_action, play_full_ai_turn, AiTurnBudget};

    #[test]
    fn test_production_on_turn_start() {
        let (mut gs, evs) = GameState::new(42, 2, AiDifficulty::Normal, 12);
        // Seat 0 starts with Kökar (id 8, Fish, size 2) and Utö (id 12, Tar, size 1).
        // Initial goods [1, 1, 1] + produced [+1 Tar, +2 Fish, 0 Timber] => [2, 3, 1].
        assert_eq!(gs.players[0].goods, [2, 3, 1]);
        let prod_count = evs.iter().filter(|e| matches!(e, SimEvent::Produced { player: 0, .. })).count();
        assert_eq!(prod_count, 2);

        // Advance human turn through Trade -> Conquer -> End Turn so Seat 1 produces.
        gs.apply(Action::NextPhase).unwrap();
        gs.apply(Action::NextPhase).unwrap();
        let turn_evs = gs.apply(Action::NextPhase).unwrap();
        assert_eq!(gs.current, 1);
        // Seat 1 owns Pargas (Timber 2) + Rymättylä (Fish 1) => [1, 2, 3].
        assert_eq!(gs.players[1].goods, [1, 2, 3]);
        assert!(turn_evs.iter().any(|e| matches!(e, SimEvent::Produced { player: 1, .. })));
    }

    #[test]
    fn test_market_price_movement_and_drift() {
        let (mut gs, _) = GameState::new(99, 1, AiDifficulty::Normal, 12);
        gs.apply(Action::NextPhase).unwrap(); // Trade
        let p0 = gs.market.buy_price(Good::Tar);
        assert_eq!(p0, 8);
        assert_eq!(gs.market.trend(Good::Tar), PriceTrend::Flat);

        // Buying raises price and marks Up trend.
        gs.apply(Action::Buy(Good::Tar)).unwrap();
        assert_eq!(gs.market.buy_price(Good::Tar), 9);
        assert_eq!(gs.market.trend(Good::Tar), PriceTrend::Up);
        assert_eq!(gs.players[0].marks, START_MARKS - 8);

        // Selling twice lowers price below base (8) to 7, trend Down, no free-money arbitrage.
        gs.apply(Action::Sell(Good::Tar)).unwrap(); // sells at 8, price -> 8
        assert_eq!(gs.players[0].marks, START_MARKS);
        gs.apply(Action::Sell(Good::Tar)).unwrap(); // sells at 7, price -> 7
        gs.apply(Action::Sell(Good::Tar)).unwrap(); // sells at 6, price -> 6
        assert_eq!(gs.market.buy_price(Good::Tar), 6);
        assert_eq!(gs.market.trend(Good::Tar), PriceTrend::Down);

        // Complete round so market drifts 1 step back toward base (6 -> 7).
        gs.apply(Action::NextPhase).unwrap(); // Conquer
        gs.apply(Action::NextPhase).unwrap(); // AI 1 turn
        // Make AI skip trading so we isolate drift
        gs.apply(Action::NextPhase).unwrap();
        gs.apply(Action::NextPhase).unwrap();
        gs.apply(Action::NextPhase).unwrap(); // End of round 1 -> drift!
        assert_eq!(gs.round, 2);
        assert_eq!(gs.market.buy_price(Good::Tar), 7);
    }

    #[test]
    fn test_dice_resolution_fixed_seed_and_determinism() {
        let build = || {
            let (mut gs, _) = GameState::new(1234567, 1, AiDifficulty::Normal, 12);
            gs.apply(Action::NextPhase).unwrap();
            gs.apply(Action::NextPhase).unwrap();
            // Attack Houtskär (4, neutral 1 unit) from Kökar (8, owned 4 units => 3 dice vs 1 die).
            let evs = gs.apply(Action::Attack { from: 8, to: 4 }).unwrap();
            let battle = evs
                .into_iter()
                .find_map(|e| if let SimEvent::Battle(b) = e { Some(b) } else { None })
                .expect("battle event");
            (gs, battle)
        };
        let (gs1, b1) = build();
        let (gs2, b2) = build();
        assert_eq!(b1, b2);
        assert_eq!(gs1.serialize(), gs2.serialize());
        assert_eq!(b1.att_dice.len(), 3);
        assert_eq!(b1.def_dice.len(), 1);
        assert!(b1.att_dice.windows(2).all(|w| w[0] >= w[1]));
        assert_eq!(b1.att_loss + b1.def_loss, 1);
    }

    #[test]
    fn test_conquest_and_ownership_transfer() {
        let (mut gs, _) = GameState::new(777, 1, AiDifficulty::Normal, 12);
        gs.apply(Action::NextPhase).unwrap();
        gs.apply(Action::NextPhase).unwrap();
        gs.islands[8].units = 10; // Ensure overwhelming force on Kökar
        gs.islands[4].units = 1;  // Houtskär neutral 1
        let mut conquered = false;
        for _ in 0..10 {
            let evs = gs.apply(Action::Attack { from: 8, to: 4 }).unwrap();
            if evs.iter().any(|e| matches!(e, SimEvent::Battle(b) if b.conquered)) {
                conquered = true;
                break;
            }
        }
        assert!(conquered, "overwhelming stack should conquer 1-unit neutral island");
        assert_eq!(gs.islands[4].owner, Some(0));
        assert_eq!(gs.islands[8].units, 1, "1 garrison unit stays behind");
        assert!(gs.islands[4].units >= 1, "attacking force moves in");
    }

    #[test]
    fn test_win_by_domination() {
        let (mut gs, _) = GameState::new(2026, 1, AiDifficulty::Normal, 12);
        // Give player 0 11 islands (one short of 12 = 70% of 16), and set up conquest of the 12th.
        for isl in gs.islands.iter_mut().take(11) {
            *isl = IslandState { owner: Some(0), units: 3 };
        }
        gs.islands[11] = IslandState { owner: None, units: 1 };
        gs.islands[10].units = 12; // Adjacent to 11
        gs.islands[15] = IslandState { owner: Some(1), units: 2 };
        gs.phase = Phase::Conquer;

        while gs.outcome.is_none() {
            gs.apply(Action::Attack { from: 10, to: 11 }).unwrap();
        }
        assert_eq!(
            gs.outcome,
            Some(MatchOutcome { winner: 0, reason: WinReason::Domination })
        );
    }

    #[test]
    fn test_win_and_lose_by_wealth_at_round_n() {
        // Case A: Human ahead in wealth at end of round 2 (max_rounds = 2) -> Human wins.
        let (mut gs, _) = GameState::new(50, 1, AiDifficulty::Easy, 2);
        gs.players[0].marks = 500;
        while gs.outcome.is_none() {
            gs.apply(Action::NextPhase).unwrap();
        }
        assert_eq!(
            gs.outcome,
            Some(MatchOutcome { winner: 0, reason: WinReason::Wealth })
        );

        // Case B: Human behind in wealth at end of round 2 -> Human loses (AI wins).
        let (mut gs2, _) = GameState::new(50, 1, AiDifficulty::Easy, 2);
        gs2.players[1].marks = 500;
        while gs2.outcome.is_none() {
            gs2.apply(Action::NextPhase).unwrap();
        }
        assert_eq!(
            gs2.outcome,
            Some(MatchOutcome { winner: 1, reason: WinReason::Wealth })
        );
    }

    #[test]
    fn test_ai_turn_always_terminates() {
        for seed in 1..=30 {
            for diff in [AiDifficulty::Easy, AiDifficulty::Normal] {
                let (mut gs, _) = GameState::new(seed * 97, 3, diff, 12);
                // Advance past human turn to AI 1
                gs.apply(Action::NextPhase).unwrap();
                gs.apply(Action::NextPhase).unwrap();
                gs.apply(Action::NextPhase).unwrap();
                assert_eq!(gs.current, 1);

                let mut budget = AiTurnBudget::default();
                let mut steps = 0;
                while gs.current == 1 && gs.outcome.is_none() {
                    let act = next_ai_action(&gs, diff, &mut budget);
                    gs.apply(act).expect("AI must only emit valid actions");
                    steps += 1;
                    assert!(steps <= 50, "AI turn exceeded 50 actions on seed {seed}");
                }
            }
        }
    }

    #[test]
    fn test_full_ai_vs_ai_match_terminates_with_winner() {
        for seed in [7u64, 42, 1337, 2026, 9999] {
            let players = vec![
                Player { id: 0, name: "A".into(), badge: 'Y', kind: PlayerKind::Ai(AiDifficulty::Normal), marks: START_MARKS, goods: START_GOODS, eliminated: false },
                Player { id: 1, name: "B".into(), badge: 'K', kind: PlayerKind::Ai(AiDifficulty::Normal), marks: START_MARKS, goods: START_GOODS, eliminated: false },
                Player { id: 2, name: "C".into(), badge: 'S', kind: PlayerKind::Ai(AiDifficulty::Normal), marks: START_MARKS, goods: START_GOODS, eliminated: false },
                Player { id: 3, name: "D".into(), badge: 'O', kind: PlayerKind::Ai(AiDifficulty::Easy),   marks: START_MARKS, goods: START_GOODS, eliminated: false },
            ];
            let (mut gs, _) = GameState::new_with_players(seed, players, DEFAULT_ROUNDS);
            let mut turns = 0;
            while gs.outcome.is_none() {
                let diff = match gs.current_player().kind {
                    PlayerKind::Ai(d) => d,
                    _ => AiDifficulty::Normal,
                };
                play_full_ai_turn(&mut gs, diff);
                turns += 1;
                assert!(turns <= (DEFAULT_ROUNDS as usize) * 4 + 4, "match exceeded max rounds");
            }
            let out = gs.outcome.expect("must have outcome");
            assert!((out.winner as usize) < gs.players.len());
            assert!(gs.round <= DEFAULT_ROUNDS);

            // Also verify round-trip serialization at end of match.
            let enc = gs.serialize();
            let dec = GameState::deserialize(&enc).expect("deserialize");
            assert_eq!(gs, dec);
        }
    }

    #[test]
    fn test_autoplay_win_vs_easy_and_passive_loss_vs_normal() {
        // Verify we have deterministic seeds for e2e forced win (domination or wealth) and forced loss!
        let mut dom_seed = None;
        for seed in 1..=100u64 {
            let (mut gs, _) = GameState::new(seed, 1, AiDifficulty::Easy, 12);
            while gs.outcome.is_none() {
                let diff = if gs.current == 0 { AiDifficulty::Normal } else { AiDifficulty::Easy };
                play_full_ai_turn(&mut gs, diff);
            }
            if gs.outcome == Some(MatchOutcome { winner: 0, reason: WinReason::Domination }) {
                dom_seed = Some(seed);
                break;
            }
        }
        assert!(dom_seed.is_some(), "Normal autoplay should achieve domination vs 1 Easy AI");
        println!("DOMINATION_SEED={}", dom_seed.unwrap());

        // Passive human vs 3 Normal AIs loses reliably on seed 42.
        let (mut gs, _) = GameState::new(42, 3, AiDifficulty::Normal, 12);
        while gs.outcome.is_none() {
            if gs.current == 0 {
                gs.apply(Action::NextPhase).unwrap();
            } else {
                play_full_ai_turn(&mut gs, AiDifficulty::Normal);
            }
        }
        assert_ne!(gs.outcome.unwrap().winner, 0, "passive human must lose against 3 Normal AIs");
    }

    #[test]
    fn test_outcome_reason_text_domination_variants() {
        let (mut gs, _) = GameState::new(10, 1, AiDifficulty::Easy, 12);
        let outcome = MatchOutcome {
            winner: 0,
            reason: WinReason::Domination,
        };

        // 1. Rival still holds islands (even if winner holds 10 or 12 islands) -> exact island count.
        gs.islands[..10].fill(IslandState { owner: Some(0), units: 2 });
        gs.islands[10..].fill(IslandState { owner: Some(1), units: 1 });
        gs.players[1].eliminated = false;
        assert_eq!(
            gs.outcome_reason_text(outcome),
            "Domination (holds 10 of 16 islands)"
        );

        gs.islands[..12].fill(IslandState { owner: Some(0), units: 2 });
        assert_eq!(
            gs.outcome_reason_text(outcome),
            "Domination (holds 12 of 16 islands)"
        );

        // 2. All rivals eliminated (0 islands and marked eliminated) -> "all rivals eliminated".
        gs.islands[12..].fill(IslandState { owner: None, units: 1 });
        gs.players[1].eliminated = true;
        assert_eq!(
            gs.outcome_reason_text(outcome),
            "Domination (all rivals eliminated)"
        );
    }
}

