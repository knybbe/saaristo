//! Pure, serializable, deterministic simulation for Saaristo.
//! Zero rendering or platform dependencies — ready for future online multiplayer.

use std::rc::Rc;

use crate::map::{DefenceBonus, Good, MapDef, MapId};

pub const DEFAULT_ROUNDS: u32 = 12;
pub const START_MARKS: i32 = 18;
pub const START_GOODS: [i32; 3] = [1, 1, 1];
pub const START_MAIN_UNITS: i32 = 4;
pub const START_OUTPOST_UNITS: i32 = 2;
/// Cost to raise 1 unit (boat + crew): 1 Tar + 1 Fish + 1 Timber.
pub const UNIT_COST: [i32; 3] = [1, 1, 1];

pub fn plural(n: i32, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{n} {word}s")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum AiDifficulty {
    Easy,
    Normal,
    Hard,
    Expert,
}

impl AiDifficulty {
    pub const ALL: [AiDifficulty; 4] = [
        AiDifficulty::Easy,
        AiDifficulty::Normal,
        AiDifficulty::Hard,
        AiDifficulty::Expert,
    ];

    pub fn key(self) -> &'static str {
        match self {
            AiDifficulty::Easy => "easy",
            AiDifficulty::Normal => "normal",
            AiDifficulty::Hard => "hard",
            AiDifficulty::Expert => "expert",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            AiDifficulty::Easy => "Easy",
            AiDifficulty::Normal => "Normal",
            AiDifficulty::Hard => "Hard",
            AiDifficulty::Expert => "Expert",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            AiDifficulty::Easy => "Relaxed AI, weaker start.",
            AiDifficulty::Normal => "Fair fight.",
            AiDifficulty::Hard => "Sharp trader, attacks at even odds, +6 mk start.",
            AiDifficulty::Expert => "Ruthless, targets the leader, bigger start.",
        }
    }

    pub fn from_key(s: &str) -> Option<AiDifficulty> {
        if s.eq_ignore_ascii_case("easy") {
            Some(AiDifficulty::Easy)
        } else if s.eq_ignore_ascii_case("normal") {
            Some(AiDifficulty::Normal)
        } else if s.eq_ignore_ascii_case("hard") {
            Some(AiDifficulty::Hard)
        } else if s.eq_ignore_ascii_case("expert") {
            Some(AiDifficulty::Expert)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlayerKind {
    Human,
    Ai(AiDifficulty),
    /// Reserved for future online multiplayer.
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
    pub fn human_seat(id: u8, name: impl Into<String>, badge: char) -> Self {
        Player {
            id,
            name: name.into(),
            badge,
            kind: PlayerKind::Human,
            marks: START_MARKS,
            goods: START_GOODS,
            eliminated: false,
        }
    }

    pub fn ai_seat(id: u8, name: impl Into<String>, badge: char, difficulty: AiDifficulty) -> Self {
        let prof = crate::ai::profile(difficulty);
        Player {
            id,
            name: name.into(),
            badge,
            kind: PlayerKind::Ai(difficulty),
            marks: (START_MARKS + prof.start_bonus_marks).max(0),
            goods: [
                (START_GOODS[0] + prof.start_bonus_goods).max(0),
                (START_GOODS[1] + prof.start_bonus_goods).max(0),
                (START_GOODS[2] + prof.start_bonus_goods).max(0),
            ],
            eliminated: false,
        }
    }

    pub fn can_raise_unit(&self) -> bool {
        self.goods[0] >= UNIT_COST[0]
            && self.goods[1] >= UNIT_COST[1]
            && self.goods[2] >= UNIT_COST[2]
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
        Market {
            prices: base,
            round_start_prices: base,
        }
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
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            WinReason::Domination => "Domination",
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
pub struct PendingMoveIn {
    pub from: usize,
    pub to: usize,
    pub moved_in: i32,
    pub max_move: i32,
}

impl PendingMoveIn {
    pub fn minus_block(&self) -> Option<&'static str> {
        if self.moved_in <= 1 {
            Some("At least 1 must move in")
        } else {
            None
        }
    }

    pub fn plus_block(&self, total_units: i32, to_cap: i32) -> Option<String> {
        if self.moved_in < self.max_move {
            None
        } else if self.moved_in >= to_cap && total_units - self.moved_in > 1 {
            Some(format!("Island full (cap {to_cap})"))
        } else if total_units - self.moved_in <= 1 && self.moved_in < to_cap {
            Some("At least 1 must stay".to_string())
        } else {
            Some(format!("Island full (cap {to_cap})"))
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    NextPhase,
    Buy(Good),
    Sell(Good),
    RaiseUnit { island: usize },
    Attack { from: usize, to: usize },
    MoveUnit { from: usize, to: usize },
    SetMoveIn(i32),
    ConfirmMoveIn,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RaiseBlock {
    NotYourTurn,
    WrongPhase,
    NoIslandSelected,
    NotYours,
    IslandFull { cap: i32 },
    Missing { tar: i32, fish: i32, timber: i32 },
}

impl RaiseBlock {
    pub fn label(&self) -> String {
        match self {
            RaiseBlock::NotYourTurn => "Wait for your turn".to_string(),
            RaiseBlock::WrongPhase => "Conquer phase only".to_string(),
            RaiseBlock::NoIslandSelected | RaiseBlock::NotYours => "Select your island".to_string(),
            RaiseBlock::IslandFull { cap } => format!("Island full ({cap}/{cap})"),
            RaiseBlock::Missing { tar, fish, timber } => {
                let mut parts = Vec::with_capacity(3);
                if *tar > 0 {
                    parts.push(format!("{tar} Tar"));
                }
                if *fish > 0 {
                    parts.push(format!("{fish} Fish"));
                }
                if *timber > 0 {
                    parts.push(format!("{timber} Timber"));
                }
                format!("Need {}", parts.join(" "))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BattleResult {
    pub from: usize,
    pub to: usize,
    pub attacker: u8,
    pub defender: Option<u8>,
    pub att_dice: Vec<u8>,
    pub def_dice_raw: Vec<u8>,
    pub def_dice: Vec<u8>,
    pub def_bonus: DefenceBonus,
    pub att_loss: i32,
    pub def_loss: i32,
    pub conquered: bool,
    pub moved_in: i32,
    pub att_remaining: i32,
    pub def_remaining: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SimEvent {
    Produced {
        player: u8,
        island: usize,
        good: Good,
        amount: i32,
    },
    Traded {
        player: u8,
        good: Good,
        bought: bool,
        price: i32,
    },
    Raised {
        player: u8,
        island: usize,
    },
    Moved {
        player: u8,
        from: usize,
        to: usize,
    },
    Battle(BattleResult),
    MoveInAdjusted {
        player: u8,
        from: usize,
        to: usize,
        moved_in: i32,
    },
    MoveInConfirmed {
        player: u8,
        from: usize,
        to: usize,
        moved_in: i32,
    },
    PhaseChanged {
        player: u8,
        round: u32,
        phase: Phase,
    },
    MarketDrifted {
        prices: [i32; 3],
    },
    PlayerEliminated {
        player: u8,
    },
    GameOver(MatchOutcome),
}

/// Deterministic SplitMix64 PRNG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rng {
    pub state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let s = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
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

/// Apply island size defence bonus to sorted-descending defender dice.
/// Returns `true` if any die value changed.
pub fn apply_defence_bonus(bonus: DefenceBonus, def_dice: &mut Vec<u8>, rng: &mut Rng) -> bool {
    if def_dice.is_empty() {
        return false;
    }
    match bonus {
        DefenceBonus::None => false,
        DefenceBonus::Fortified => {
            if def_dice[0] < 6 {
                def_dice[0] += 1;
                true
            } else {
                false
            }
        }
        DefenceBonus::RockyShore => {
            let before = def_dice.clone();
            let mut rerolled = false;
            for d in def_dice.iter_mut() {
                if *d == 1 {
                    *d = rng.roll_d6();
                    rerolled = true;
                }
            }
            if rerolled {
                def_dice.sort_unstable_by(|a, b| b.cmp(a));
            }
            *def_dice != before
        }
    }
}

/// Compare sorted-descending attacker and defender dice; ties go to the defender.
/// Returns `(att_loss, def_loss)`.
pub fn compare_dice(att_sorted_desc: &[u8], def_sorted_desc: &[u8]) -> (i32, i32) {
    let pairs = att_sorted_desc.len().min(def_sorted_desc.len());
    let mut att_loss = 0;
    let mut def_loss = 0;
    for i in 0..pairs {
        if att_sorted_desc[i] > def_sorted_desc[i] {
            def_loss += 1;
        } else {
            att_loss += 1;
        }
    }
    (att_loss, def_loss)
}

#[derive(Clone, Copy, Debug)]
pub struct MatchConfig {
    pub seed: u64,
    pub ai_count: usize,
    pub difficulty: AiDifficulty,
    pub max_rounds: u32,
    pub map: MapId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub ais: usize,
    pub diff: AiDifficulty,
    pub map: MapId,
    pub rseed: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            ais: 2,
            diff: AiDifficulty::Normal,
            map: MapId::Turku,
            rseed: 4821,
        }
    }
}

impl Settings {
    pub fn parse(raw: &str) -> Self {
        let mut out = Self::default();
        let mut map_key: Option<&str> = None;
        for part in raw.trim().split(';') {
            let Some((k, v)) = part.split_once('=') else {
                continue;
            };
            let k = k.trim();
            let v = v.trim();
            match k {
                "ais" => {
                    if let Ok(n) = v.parse::<usize>() {
                        if (1..=3).contains(&n) {
                            out.ais = n;
                        }
                    }
                }
                "diff" => {
                    if let Some(d) = AiDifficulty::from_key(v) {
                        out.diff = d;
                    }
                }
                "rseed" => {
                    if let Ok(rs) = v.parse::<u32>() {
                        out.rseed = rs;
                    }
                }
                "map" => {
                    map_key = Some(v);
                }
                _ => {}
            }
        }
        if let Some(mk) = map_key {
            if let Some(mid) = MapId::from_key(mk, out.rseed) {
                out.map = mid;
            }
        }
        out
    }

    pub fn encode(&self) -> String {
        format!(
            "ais={};diff={};map={};rseed={}",
            self.ais,
            self.diff.key(),
            self.map.key(),
            self.rseed
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GameState {
    pub map: Rc<MapDef>,
    pub seed: u64,
    pub rng: Rng,
    pub max_rounds: u32,
    pub round: u32,
    pub current: usize,
    pub phase: Phase,
    pub players: Vec<Player>,
    pub islands: Vec<IslandState>,
    pub market: Market,
    pub outcome: Option<MatchOutcome>,
    /// Tracks whether current player has already collected production for this turn.
    pub produced_this_turn: bool,
    /// Pending post-conquest troop distribution step for human seats (reversible until confirmed).
    pub pending_move: Option<PendingMoveIn>,
}

const AI_NAMES: [&str; 3] = ["Kari", "Signe", "Olof"];
pub const PLAYER_BADGES: [char; 4] = ['Y', 'K', 'S', 'O'];

impl GameState {
    /// Start a new match with 1 Human + `cfg.ai_count` AI players (clamped to 1..=3).
    pub fn new(cfg: &MatchConfig) -> (Self, Vec<SimEvent>) {
        let ai_count = cfg.ai_count.clamp(1, 3);
        let mut players = Vec::with_capacity(1 + ai_count);
        players.push(Player::human_seat(0, "You", PLAYER_BADGES[0]));
        for i in 0..ai_count {
            players.push(Player::ai_seat(
                (i + 1) as u8,
                AI_NAMES[i],
                PLAYER_BADGES[i + 1],
                cfg.difficulty,
            ));
        }
        Self::new_with_players(cfg.seed, cfg.map, players, cfg.max_rounds)
    }

    /// Start a new match with an explicit seat roster (supports AI-vs-AI tests & future Remote).
    pub fn new_with_players(
        seed: u64,
        map: MapId,
        players: Vec<Player>,
        max_rounds: u32,
    ) -> (Self, Vec<SimEvent>) {
        assert!(
            (2..=4).contains(&players.len()),
            "Saaristo requires 2..=4 seats"
        );
        assert!(
            players.iter().all(|p| !p.name.contains([',', ';', '|'])),
            "player names must not contain delimiters"
        );
        let map_def = Rc::new(crate::maps::build_map(map));
        let mut islands: Vec<IslandState> = map_def
            .islands
            .iter()
            .map(|def| IslandState {
                owner: None,
                units: def.size.neutral_garrison(),
            })
            .collect();

        for (seat, &(main_id, out_id)) in map_def.starts.iter().take(players.len()).enumerate() {
            let (b_main, b_out) = match players[seat].kind {
                PlayerKind::Ai(d) => crate::ai::profile(d).start_bonus_units,
                _ => (0, 0),
            };
            let main_cap = map_def.islands[main_id].size.capacity();
            let out_cap = map_def.islands[out_id].size.capacity();
            islands[main_id] = IslandState {
                owner: Some(seat as u8),
                units: (START_MAIN_UNITS + b_main).clamp(1, main_cap),
            };
            islands[out_id] = IslandState {
                owner: Some(seat as u8),
                units: (START_OUTPOST_UNITS + b_out).clamp(1, out_cap),
            };
        }

        let mut gs = GameState {
            map: map_def,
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
            pending_move: None,
        };
        let events = gs.run_production();
        (gs, events)
    }

    pub fn current_player(&self) -> &Player {
        &self.players[self.current]
    }

    pub fn owned_count(&self, player_id: u8) -> usize {
        self.islands
            .iter()
            .filter(|isl| isl.owner == Some(player_id))
            .count()
    }

    pub fn total_units(&self, player_id: u8) -> i32 {
        self.islands
            .iter()
            .filter(|isl| isl.owner == Some(player_id))
            .map(|isl| isl.units)
            .sum()
    }

    pub fn domination_target(&self) -> usize {
        self.map.domination_target()
    }

    pub fn capacity(&self, island: usize) -> i32 {
        self.map.islands[island].size.capacity()
    }

    pub fn difficulty(&self) -> Option<AiDifficulty> {
        self.players.iter().find_map(|p| match p.kind {
            PlayerKind::Ai(d) => Some(d),
            _ => None,
        })
    }

    pub fn raise_block(&self, pid: u8, island: Option<usize>) -> Option<RaiseBlock> {
        if self.outcome.is_some() || self.current != pid as usize {
            return Some(RaiseBlock::NotYourTurn);
        }
        if self.phase != Phase::Conquer {
            return Some(RaiseBlock::WrongPhase);
        }
        let Some(id) = island else {
            return Some(RaiseBlock::NoIslandSelected);
        };
        if id >= self.map.len() {
            return Some(RaiseBlock::NoIslandSelected);
        }
        if self.islands[id].owner != Some(pid) {
            return Some(RaiseBlock::NotYours);
        }
        let cap = self.capacity(id);
        if self.islands[id].units >= cap {
            return Some(RaiseBlock::IslandFull { cap });
        }
        let p = &self.players[pid as usize];
        let tar = (UNIT_COST[0] - p.goods[0]).max(0);
        let fish = (UNIT_COST[1] - p.goods[1]).max(0);
        let timber = (UNIT_COST[2] - p.goods[2]).max(0);
        if tar > 0 || fish > 0 || timber > 0 {
            return Some(RaiseBlock::Missing { tar, fish, timber });
        }
        None
    }

    pub fn missing_buy_cost(&self, tar: i32, fish: i32, timber: i32) -> i32 {
        let mut m = self.market.clone();
        let mut cost = 0;
        for _ in 0..tar.max(0) {
            cost += m.apply_buy(Good::Tar);
        }
        for _ in 0..fish.max(0) {
            cost += m.apply_buy(Good::Fish);
        }
        for _ in 0..timber.max(0) {
            cost += m.apply_buy(Good::Timber);
        }
        cost
    }

    /// Human-readable outcome reason describing the victory condition.
    #[allow(dead_code)]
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
                    format!("Domination (holds {held} of {} islands)", self.map.len())
                }
            }
            other => other.label().to_string(),
        }
    }

    /// Viewer-perspective `(headline, reason)` for the Result card and aria-live announcement.
    pub fn outcome_text_for(&self, viewer: u8) -> (String, String) {
        let outcome = self.outcome.unwrap_or(MatchOutcome {
            winner: viewer,
            reason: WinReason::Wealth,
        });
        let total_isl = self.map.len();
        if outcome.winner == viewer {
            let headline = "Victory!".to_string();
            let reason = match outcome.reason {
                WinReason::Domination => {
                    let all_out = self
                        .players
                        .iter()
                        .filter(|p| p.id != viewer)
                        .all(|p| p.eliminated && self.owned_count(p.id) == 0);
                    if all_out {
                        "Every rival has been driven from the archipelago.".to_string()
                    } else {
                        format!(
                            "You hold {} of {} islands.",
                            self.owned_count(viewer),
                            total_isl
                        )
                    }
                }
                WinReason::Wealth | WinReason::Elimination => {
                    let my_w = self.wealth(viewer);
                    let best_rival = self
                        .players
                        .iter()
                        .filter(|p| p.id != viewer)
                        .max_by(|a, b| {
                            self.wealth(a.id)
                                .cmp(&self.wealth(b.id))
                                .then_with(|| (!a.eliminated).cmp(&(!b.eliminated)))
                                .then_with(|| b.id.cmp(&a.id))
                        });
                    if let Some(rv) = best_rival {
                        format!(
                            "Richest after {} {}: {} mk vs {} {} mk.",
                            self.max_rounds,
                            if self.max_rounds == 1 { "round" } else { "rounds" },
                            my_w,
                            rv.name,
                            self.wealth(rv.id)
                        )
                    } else {
                        format!(
                            "Richest after {} {}: {} mk.",
                            self.max_rounds,
                            if self.max_rounds == 1 { "round" } else { "rounds" },
                            my_w
                        )
                    }
                }
            };
            (headline, reason)
        } else {
            let headline = "Defeated".to_string();
            let w = &self.players[outcome.winner as usize];
            let reason = match outcome.reason {
                WinReason::Elimination => {
                    let lead_isl = self.owned_count(w.id) as i32;
                    format!(
                        "You lost your last island in round {}. {} leads with {}.",
                        self.round,
                        w.name,
                        plural(lead_isl, "island")
                    )
                }
                WinReason::Wealth => {
                    format!(
                        "{} was richer after {} {}: {} mk vs your {} mk.",
                        w.name,
                        self.max_rounds,
                        if self.max_rounds == 1 { "round" } else { "rounds" },
                        self.wealth(w.id),
                        self.wealth(viewer)
                    )
                }
                WinReason::Domination => {
                    format!(
                        "{} controls {} of {} islands.",
                        w.name,
                        self.owned_count(w.id),
                        total_isl
                    )
                }
            };
            (headline, reason)
        }
    }

    /// `(marks, goods_val, island_val, total_wealth)` breakdown for `player_id`.
    pub fn wealth_breakdown(&self, player_id: u8) -> (i32, i32, i32, i32) {
        let Some(p) = self.players.get(player_id as usize) else {
            return (0, 0, 0, 0);
        };
        let goods_val = p.goods[0] * self.market.prices[0]
            + p.goods[1] * self.market.prices[1]
            + p.goods[2] * self.market.prices[2];
        let island_val: i32 = self
            .islands
            .iter()
            .enumerate()
            .filter(|(_, isl)| isl.owner == Some(player_id))
            .map(|(idx, _)| self.map.islands[idx].size.island_value())
            .sum();
        let total = p.marks + goods_val + island_val;
        (p.marks, goods_val, island_val, total)
    }

    /// Wealth = marks + goods at current market buy price + owned island size values.
    pub fn wealth(&self, player_id: u8) -> i32 {
        self.wealth_breakdown(player_id).3
    }

    /// Apply a player action deterministically, returning resulting events or an error reason.
    pub fn apply(&mut self, action: Action) -> Result<Vec<SimEvent>, &'static str> {
        if self.outcome.is_some() {
            return Err("Match is already over");
        }
        if self.pending_move.is_some()
            && !matches!(action, Action::SetMoveIn(_) | Action::ConfirmMoveIn)
        {
            return Err("Confirm troop move-in first");
        }
        let mut events = Vec::new();
        let pid = self.current as u8;

        match action {
            Action::SetMoveIn(n) => {
                let Some(mut pm) = self.pending_move else {
                    return Err("No troop move-in pending");
                };
                let total = self.islands[pm.from].units + self.islands[pm.to].units;
                let cap = self.capacity(pm.to);
                if n < 1 {
                    return Err("At least 1 must move in");
                }
                if n > cap {
                    return Err("Island full");
                }
                if total - n < 1 {
                    return Err("At least 1 must stay");
                }
                self.islands[pm.to].units = n;
                self.islands[pm.from].units = total - n;
                pm.moved_in = n;
                self.pending_move = Some(pm);
                events.push(SimEvent::MoveInAdjusted {
                    player: pid,
                    from: pm.from,
                    to: pm.to,
                    moved_in: n,
                });
            }
            Action::ConfirmMoveIn => {
                let Some(pm) = self.pending_move.take() else {
                    return Err("No troop move-in pending");
                };
                events.push(SimEvent::MoveInConfirmed {
                    player: pid,
                    from: pm.from,
                    to: pm.to,
                    moved_in: pm.moved_in,
                });
            }
            Action::Buy(good) => {
                if self.phase == Phase::Produce {
                    return Err("Trading is not allowed in the Produce phase");
                }
                let cost = self.market.buy_price(good);
                if self.players[self.current].marks < cost {
                    return Err("Not enough marks");
                }
                let paid = self.market.apply_buy(good);
                self.players[self.current].marks -= paid;
                self.players[self.current].goods[good.idx()] += 1;
                events.push(SimEvent::Traded {
                    player: pid,
                    good,
                    bought: true,
                    price: paid,
                });
            }
            Action::Sell(good) => {
                if self.phase == Phase::Produce {
                    return Err("Trading is not allowed in the Produce phase");
                }
                if self.players[self.current].goods[good.idx()] <= 0 {
                    return Err("No units of this good to sell");
                }
                let gain = self.market.apply_sell(good);
                self.players[self.current].goods[good.idx()] -= 1;
                self.players[self.current].marks += gain;
                events.push(SimEvent::Traded {
                    player: pid,
                    good,
                    bought: false,
                    price: gain,
                });
            }
            Action::RaiseUnit { island } => {
                if self.phase != Phase::Conquer {
                    return Err("Units can only be raised in the Conquer phase");
                }
                if island >= self.map.len() || self.islands[island].owner != Some(pid) {
                    return Err("Select one of your own islands");
                }
                if self.islands[island].units >= self.capacity(island) {
                    return Err("Island full");
                }
                if !self.players[self.current].can_raise_unit() {
                    return Err("Need 1 Tar, 1 Fish and 1 Timber");
                }
                for i in 0..3 {
                    self.players[self.current].goods[i] -= UNIT_COST[i];
                }
                self.islands[island].units += 1;
                events.push(SimEvent::Raised {
                    player: pid,
                    island,
                });
            }
            Action::MoveUnit { from, to } => {
                if self.phase != Phase::Conquer {
                    return Err("Units can only move in the Conquer phase");
                }
                if !self.map.are_adjacent(from, to) {
                    return Err("Islands are not connected by a sea lane");
                }
                if self.islands[from].owner != Some(pid) || self.islands[to].owner != Some(pid) {
                    return Err("Both islands must belong to you");
                }
                if self.islands[from].units < 2 {
                    return Err("Must leave at least 1 unit on the origin island");
                }
                if self.islands[to].units >= self.capacity(to) {
                    return Err("Destination island full");
                }
                self.islands[from].units -= 1;
                self.islands[to].units += 1;
                events.push(SimEvent::Moved {
                    player: pid,
                    from,
                    to,
                });
            }
            Action::Attack { from, to } => {
                if self.phase != Phase::Conquer {
                    return Err("Attacks are only allowed in the Conquer phase");
                }
                if !self.map.are_adjacent(from, to) {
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
                    if self.outcome.is_none()
                        && self.players[self.current].kind == PlayerKind::Human
                    {
                        let total = self.islands[from].units + self.islands[to].units;
                        let cap = self.capacity(to);
                        let max_move = (total - 1).min(cap).max(1);
                        self.pending_move = Some(PendingMoveIn {
                            from,
                            to,
                            moved_in: self.islands[to].units,
                            max_move,
                        });
                    }
                }
            }
            Action::NextPhase => match self.phase {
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
            },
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
                let def = &self.map.islands[idx];
                let amount = def.size.production();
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
        let def_dice_raw = def_dice.clone();

        let island_bonus = self.map.islands[to].size.defence();
        let bonus_changed = apply_defence_bonus(island_bonus, &mut def_dice, &mut self.rng);
        let def_bonus = if bonus_changed {
            island_bonus
        } else {
            DefenceBonus::None
        };

        let (att_loss, def_loss) = compare_dice(&att_dice, &def_dice);

        self.islands[from].units -= att_loss;
        self.islands[to].units -= def_loss;

        let mut conquered = false;
        let mut moved_in = 0;
        if self.islands[to].units <= 0 {
            conquered = true;
            let cap = self.capacity(to);
            let move_in = (self.islands[from].units - 1).min(cap).max(1);
            self.islands[from].units -= move_in;
            self.islands[to].owner = Some(attacker);
            self.islands[to].units = move_in;
            moved_in = move_in;
        }

        BattleResult {
            from,
            to,
            attacker,
            defender,
            att_dice,
            def_dice_raw,
            def_dice,
            def_bonus,
            att_loss,
            def_loss,
            conquered,
            moved_in,
            att_remaining: self.islands[from].units,
            def_remaining: self.islands[to].units,
        }
    }

    fn check_midgame_outcome(&mut self, events: &mut Vec<SimEvent>) {
        // 1. Check domination (>= 70% of islands).
        let target = self.domination_target();
        for p in &self.players {
            if !p.eliminated && self.owned_count(p.id) >= target {
                let outcome = MatchOutcome {
                    winner: p.id,
                    reason: WinReason::Domination,
                };
                self.outcome = Some(outcome);
                events.push(SimEvent::GameOver(outcome));
                return;
            }
        }
        // 2. If the human player (any Human seat) lost all islands, end the match immediately.
        if self
            .players
            .iter()
            .any(|p| p.kind == PlayerKind::Human && p.eliminated)
        {
            let winner = self.richest_alive_player();
            let outcome = MatchOutcome {
                winner,
                reason: WinReason::Elimination,
            };
            self.outcome = Some(outcome);
            events.push(SimEvent::GameOver(outcome));
            return;
        }
        // 3. If only one player survives, they win by domination.
        let alive: Vec<u8> = self
            .players
            .iter()
            .filter(|p| !p.eliminated)
            .map(|p| p.id)
            .collect();
        if alive.len() == 1 {
            let outcome = MatchOutcome {
                winner: alive[0],
                reason: WinReason::Domination,
            };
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
            events.push(SimEvent::MarketDrifted {
                prices: self.market.prices,
            });
            if self.round >= self.max_rounds {
                let winner = self.richest_alive_player();
                let outcome = MatchOutcome {
                    winner,
                    reason: WinReason::Wealth,
                };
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
                    .then_with(|| b.id.cmp(&a.id))
            })
            .map(|p| p.id)
            .unwrap_or(0)
    }

    /// Compact deterministic v2 serialization of full game state (for autosave / resume / online sync).
    pub fn serialize(&self) -> String {
        let mut s = format!(
            "v2|{}|{}|{}|{}|{}|{}|{}|{}|{}|{},{},{}|{},{},{}|",
            self.map.id.key(),
            self.map.id.seed(),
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
                PlayerKind::Ai(AiDifficulty::Hard) => 4,
                PlayerKind::Ai(AiDifficulty::Expert) => 5,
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
        if let Some(pm) = self.pending_move {
            s.push_str(&format!(
                "|{},{},{},{}",
                pm.from, pm.to, pm.moved_in, pm.max_move
            ));
        }
        s
    }

    pub fn deserialize(raw: &str) -> Result<Self, &'static str> {
        let parts: Vec<&str> = raw.split('|').collect();
        if parts.first() == Some(&"v1") {
            return Err("unsupported save version");
        }
        if (parts.len() != 15 && parts.len() != 16) || parts[0] != "v2" {
            return Err("invalid format");
        }
        let map_seed: u32 = parts[2].parse().map_err(|_| "bad map seed")?;
        let map_id = MapId::from_key(parts[1], map_seed).ok_or("bad map key")?;
        let map = Rc::new(crate::maps::build_map(map_id));

        let seed: u64 = parts[3].parse().map_err(|_| "bad seed")?;
        let rng_state: u64 = parts[4].parse().map_err(|_| "bad rng")?;
        let max_rounds: u32 = parts[5].parse().map_err(|_| "bad max_rounds")?;
        if max_rounds == 0 {
            return Err("bad max_rounds");
        }
        let round: u32 = parts[6].parse().map_err(|_| "bad round")?;
        if round == 0 {
            return Err("bad round");
        }
        let current: usize = parts[7].parse().map_err(|_| "bad current")?;
        let phase = match parts[8] {
            "0" => Phase::Produce,
            "1" => Phase::Trade,
            "2" => Phase::Conquer,
            _ => return Err("bad phase"),
        };
        let produced_this_turn = match parts[9] {
            "1" => true,
            "0" => false,
            _ => return Err("bad produced flag"),
        };

        let parse_triple = |s: &str| -> Result<[i32; 3], &'static str> {
            let v: Vec<i32> = s
                .split(',')
                .map(|x| x.parse::<i32>())
                .collect::<Result<_, _>>()
                .map_err(|_| "bad triple")?;
            if v.len() != 3 {
                return Err("bad triple len");
            }
            Ok([v[0], v[1], v[2]])
        };
        let prices = parse_triple(parts[10])?;
        let round_start_prices = parse_triple(parts[11])?;

        let outcome = if parts[12] == "none" {
            None
        } else {
            let mut it = parts[12].split(',');
            let winner: u8 = it
                .next()
                .ok_or("bad outcome")?
                .parse()
                .map_err(|_| "bad winner")?;
            let reason = match it.next().ok_or("bad reason")? {
                "0" => WinReason::Domination,
                "1" => WinReason::Wealth,
                "2" => WinReason::Elimination,
                _ => return Err("bad reason"),
            };
            Some(MatchOutcome { winner, reason })
        };

        let mut players = Vec::new();
        for (idx, chunk) in parts[13].split(';').enumerate() {
            let f: Vec<&str> = chunk.split(',').collect();
            if f.len() != 9 {
                return Err("bad player");
            }
            let kind = match f[3] {
                "0" => PlayerKind::Human,
                "1" => PlayerKind::Ai(AiDifficulty::Easy),
                "2" => PlayerKind::Ai(AiDifficulty::Normal),
                "3" => PlayerKind::Remote,
                "4" => PlayerKind::Ai(AiDifficulty::Hard),
                "5" => PlayerKind::Ai(AiDifficulty::Expert),
                _ => return Err("bad kind"),
            };
            let pid: u8 = f[0].parse().map_err(|_| "bad pid")?;
            if pid as usize != idx {
                return Err("bad pid sequence");
            }
            players.push(Player {
                id: pid,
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
        if !(2..=4).contains(&players.len()) || current >= players.len() {
            return Err("bad player count or current");
        }
        if let Some(o) = outcome {
            if (o.winner as usize) >= players.len() {
                return Err("bad outcome winner");
            }
        }

        let isl_chunks: Vec<&str> = parts[14].split(';').collect();
        if isl_chunks.len() != map.len() {
            return Err("island count mismatch");
        }
        let mut islands = Vec::with_capacity(map.len());
        for (i, chunk) in isl_chunks.iter().enumerate() {
            let mut it = chunk.split(',');
            let own: i32 = it.next().ok_or("bad own")?.parse().map_err(|_| "bad own")?;
            let units: i32 = it
                .next()
                .ok_or("bad units")?
                .parse()
                .map_err(|_| "bad units")?;
            if it.next().is_some() {
                return Err("extra island fields");
            }
            if own < -1 || (own >= 0 && (own as usize) >= players.len()) {
                return Err("bad island owner");
            }
            let cap = map.islands[i].size.capacity();
            if units < 0 || units > cap {
                return Err("units exceed capacity");
            }
            islands.push(IslandState {
                owner: if own < 0 { None } else { Some(own as u8) },
                units,
            });
        }

        let pending_move = if parts.len() == 16 && !parts[15].is_empty() && parts[15] != "none" {
            if phase != Phase::Conquer || outcome.is_some() {
                return Err("bad pending move state");
            }
            let pf: Vec<&str> = parts[15].split(',').collect();
            if pf.len() != 4 {
                return Err("bad pending move fields");
            }
            let from: usize = pf[0].parse().map_err(|_| "bad pending from")?;
            let to: usize = pf[1].parse().map_err(|_| "bad pending to")?;
            let moved_in: i32 = pf[2].parse().map_err(|_| "bad pending moved_in")?;
            let max_move: i32 = pf[3].parse().map_err(|_| "bad pending max_move")?;
            if from >= map.len() || to >= map.len() || from == to || !map.are_adjacent(from, to) {
                return Err("bad pending islands");
            }
            if islands[from].owner != Some(current as u8)
                || islands[to].owner != Some(current as u8)
            {
                return Err("bad pending owner");
            }
            if islands[from].units < 1 || islands[to].units != moved_in {
                return Err("bad pending unit totals");
            }
            let expected_max = (islands[from].units + islands[to].units - 1)
                .min(map.islands[to].size.capacity())
                .max(1);
            if moved_in < 1 || moved_in > max_move || max_move != expected_max {
                return Err("bad pending bounds");
            }
            Some(PendingMoveIn {
                from,
                to,
                moved_in,
                max_move,
            })
        } else {
            None
        };

        Ok(GameState {
            map,
            seed,
            rng: Rng { state: rng_state },
            max_rounds,
            round,
            current,
            phase,
            players,
            islands,
            market: Market {
                prices,
                round_start_prices,
            },
            outcome,
            produced_this_turn,
            pending_move,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{next_ai_action, play_full_ai_turn, AiTurnBudget};
    use crate::map::IslandSize;

    fn cfg_turku(seed: u64, ai_count: usize, difficulty: AiDifficulty, max_rounds: u32) -> MatchConfig {
        MatchConfig {
            seed,
            ai_count,
            difficulty,
            max_rounds,
            map: MapId::Turku,
        }
    }

    #[test]
    fn test_production_on_turn_start() {
        let (mut gs, evs) = GameState::new(&cfg_turku(42, 2, AiDifficulty::Normal, 12));
        // Seat 0 on Turku starts with Berghamn (id 8, Fish, Medium -> +2) and Utö (id 12, Tar, Skerry -> +1).
        // Initial goods [1, 1, 1] + produced [+1 Tar, +2 Fish, 0 Timber] => [2, 3, 1].
        assert_eq!(gs.players[0].goods, [2, 3, 1]);
        let prod_count = evs
            .iter()
            .filter(|e| matches!(e, SimEvent::Produced { player: 0, .. }))
            .count();
        assert_eq!(prod_count, 2);

        // Advance human turn through Trade -> Conquer -> End Turn so Seat 1 produces.
        gs.apply(Action::NextPhase).unwrap();
        gs.apply(Action::NextPhase).unwrap();
        let turn_evs = gs.apply(Action::NextPhase).unwrap();
        assert_eq!(gs.current, 1);
        // Seat 1 owns Rymättylä (Fish, Medium -> +2) + Velkua (Tar, Small -> +1) => [2, 3, 1].
        assert_eq!(gs.players[1].goods, [2, 3, 1]);
        assert!(turn_evs
            .iter()
            .any(|e| matches!(e, SimEvent::Produced { player: 1, .. })));
    }

    #[test]
    fn test_market_price_movement_and_drift() {
        let (mut gs, _) = GameState::new(&cfg_turku(99, 1, AiDifficulty::Normal, 12));
        gs.apply(Action::NextPhase).unwrap(); // Trade
        let p0 = gs.market.buy_price(Good::Tar);
        assert_eq!(p0, 8);
        assert_eq!(gs.market.trend(Good::Tar), PriceTrend::Flat);

        gs.apply(Action::Buy(Good::Tar)).unwrap();
        assert_eq!(gs.market.buy_price(Good::Tar), 9);
        assert_eq!(gs.market.trend(Good::Tar), PriceTrend::Up);
        assert_eq!(gs.players[0].marks, START_MARKS - 8);

        gs.apply(Action::Sell(Good::Tar)).unwrap();
        assert_eq!(gs.players[0].marks, START_MARKS);
        gs.apply(Action::Sell(Good::Tar)).unwrap();
        gs.apply(Action::Sell(Good::Tar)).unwrap();
        assert_eq!(gs.market.buy_price(Good::Tar), 6);
        assert_eq!(gs.market.trend(Good::Tar), PriceTrend::Down);

        gs.apply(Action::NextPhase).unwrap(); // Conquer
        gs.apply(Action::NextPhase).unwrap(); // AI 1 turn
        gs.apply(Action::NextPhase).unwrap();
        gs.apply(Action::NextPhase).unwrap();
        gs.apply(Action::NextPhase).unwrap(); // End of round 1 -> drift!
        assert_eq!(gs.round, 2);
        assert_eq!(gs.market.buy_price(Good::Tar), 7);
    }

    #[test]
    fn test_dice_resolution_fixed_seed_and_determinism() {
        let build = || {
            let (mut gs, _) = GameState::new(&cfg_turku(1234567, 1, AiDifficulty::Normal, 12));
            gs.apply(Action::NextPhase).unwrap();
            gs.apply(Action::NextPhase).unwrap();
            let evs = gs.apply(Action::Attack { from: 8, to: 4 }).unwrap();
            let battle = evs
                .into_iter()
                .find_map(|e| {
                    if let SimEvent::Battle(b) = e {
                        Some(b)
                    } else {
                        None
                    }
                })
                .expect("battle event");
            (gs, battle)
        };
        let (gs1, b1) = build();
        let (gs2, b2) = build();
        assert_eq!(b1, b2);
        assert_eq!(gs1.serialize(), gs2.serialize());
        assert_eq!(b1.att_dice.len(), 3);
        assert_eq!(b1.def_dice.len(), 2);
        assert!(b1.att_dice.windows(2).all(|w| w[0] >= w[1]));
        assert_eq!(b1.att_loss + b1.def_loss, 2);
    }

    #[test]
    fn test_conquest_and_ownership_transfer() {
        let (mut gs, _) = GameState::new(&cfg_turku(777, 1, AiDifficulty::Normal, 12));
        gs.apply(Action::NextPhase).unwrap();
        gs.apply(Action::NextPhase).unwrap();
        gs.islands[8].units = 9;
        gs.islands[4].units = 1;
        let mut conquered = false;
        for _ in 0..10 {
            let evs = gs.apply(Action::Attack { from: 8, to: 4 }).unwrap();
            if evs.iter().any(|e| matches!(e, SimEvent::Battle(b) if b.conquered)) {
                conquered = true;
                break;
            }
        }
        assert!(conquered);
        assert_eq!(gs.islands[4].owner, Some(0));
        assert_eq!(gs.islands[8].units, 1, "1 garrison unit stays behind");
        assert!(gs.islands[4].units >= 1);
    }

    #[test]
    fn test_win_by_domination() {
        let (mut gs, _) = GameState::new(&cfg_turku(2026, 1, AiDifficulty::Normal, 12));
        for isl in gs.islands.iter_mut().take(11) {
            *isl = IslandState {
                owner: Some(0),
                units: 3,
            };
        }
        gs.islands[11] = IslandState {
            owner: None,
            units: 1,
        };
        gs.islands[10].units = 6;
        gs.islands[15] = IslandState {
            owner: Some(1),
            units: 2,
        };
        gs.phase = Phase::Conquer;

        while gs.outcome.is_none() {
            if gs.islands[10].units < 2 {
                gs.islands[10].units = 6;
            }
            gs.apply(Action::Attack { from: 10, to: 11 }).unwrap();
        }
        assert_eq!(
            gs.outcome,
            Some(MatchOutcome {
                winner: 0,
                reason: WinReason::Domination
            })
        );
    }

    #[test]
    fn test_win_and_lose_by_wealth_at_round_n() {
        let (mut gs, _) = GameState::new(&cfg_turku(50, 1, AiDifficulty::Easy, 2));
        gs.players[0].marks = 500;
        while gs.outcome.is_none() {
            gs.apply(Action::NextPhase).unwrap();
        }
        assert_eq!(
            gs.outcome,
            Some(MatchOutcome {
                winner: 0,
                reason: WinReason::Wealth
            })
        );

        let (mut gs2, _) = GameState::new(&cfg_turku(50, 1, AiDifficulty::Easy, 2));
        gs2.players[1].marks = 500;
        while gs2.outcome.is_none() {
            gs2.apply(Action::NextPhase).unwrap();
        }
        assert_eq!(
            gs2.outcome,
            Some(MatchOutcome {
                winner: 1,
                reason: WinReason::Wealth
            })
        );
    }

    #[test]
    fn test_ai_turn_always_terminates() {
        for seed in 1..=30 {
            for diff in [AiDifficulty::Easy, AiDifficulty::Normal] {
                let (mut gs, _) = GameState::new(&cfg_turku(seed * 97, 3, diff, 12));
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
                    assert!(steps <= 60, "AI turn exceeded 60 actions on seed {seed}");
                }
            }
        }
    }

    #[test]
    fn test_full_ai_vs_ai_match_terminates_with_winner() {
        for seed in [7u64, 42, 1337, 2026, 9999] {
            let players = vec![
                Player::ai_seat(0, "A", 'Y', AiDifficulty::Normal),
                Player::ai_seat(1, "B", 'K', AiDifficulty::Normal),
                Player::ai_seat(2, "C", 'S', AiDifficulty::Normal),
                Player::ai_seat(3, "D", 'O', AiDifficulty::Easy),
            ];
            let (mut gs, _) =
                GameState::new_with_players(seed, MapId::Turku, players, DEFAULT_ROUNDS);
            let mut turns = 0;
            while gs.outcome.is_none() {
                let diff = match gs.current_player().kind {
                    PlayerKind::Ai(d) => d,
                    _ => AiDifficulty::Normal,
                };
                play_full_ai_turn(&mut gs, diff);
                turns += 1;
                assert!(
                    turns <= (DEFAULT_ROUNDS as usize) * 4 + 4,
                    "match exceeded max rounds"
                );
            }
            let out = gs.outcome.expect("must have outcome");
            assert!((out.winner as usize) < gs.players.len());
            assert!(gs.round <= DEFAULT_ROUNDS);

            let enc = gs.serialize();
            let dec = GameState::deserialize(&enc).expect("deserialize");
            assert_eq!(gs, dec);
        }
    }

    #[test]
    fn test_autoplay_win_vs_easy_and_passive_loss_vs_normal() {
        let mut dom_seed = None;
        for seed in 1..=100u64 {
            let (mut gs, _) = GameState::new(&cfg_turku(seed, 1, AiDifficulty::Easy, 12));
            while gs.outcome.is_none() {
                let diff = if gs.current == 0 {
                    AiDifficulty::Normal
                } else {
                    AiDifficulty::Easy
                };
                play_full_ai_turn(&mut gs, diff);
            }
            if gs.outcome
                == Some(MatchOutcome {
                    winner: 0,
                    reason: WinReason::Domination,
                })
            {
                dom_seed = Some(seed);
                break;
            }
        }
        assert!(
            dom_seed.is_some(),
            "Normal autoplay should achieve domination vs 1 Easy AI"
        );
        println!("DOMINATION_SEED={}", dom_seed.unwrap());

        let (mut gs, _) = GameState::new(&cfg_turku(42, 3, AiDifficulty::Normal, 12));
        while gs.outcome.is_none() {
            if gs.current == 0 {
                gs.apply(Action::NextPhase).unwrap();
            } else {
                play_full_ai_turn(&mut gs, AiDifficulty::Normal);
            }
        }
        assert_ne!(
            gs.outcome.unwrap().winner,
            0,
            "passive human must lose against 3 Normal AIs"
        );
    }

    #[test]
    fn test_outcome_reason_text_domination_variants() {
        let (mut gs, _) = GameState::new(&cfg_turku(10, 1, AiDifficulty::Easy, 12));
        let outcome = MatchOutcome {
            winner: 0,
            reason: WinReason::Domination,
        };

        gs.islands[..10].fill(IslandState {
            owner: Some(0),
            units: 2,
        });
        gs.islands[10..].fill(IslandState {
            owner: Some(1),
            units: 1,
        });
        gs.players[1].eliminated = false;
        assert_eq!(
            gs.outcome_reason_text(outcome),
            "Domination (holds 10 of 16 islands)"
        );

        gs.islands[..12].fill(IslandState {
            owner: Some(0),
            units: 2,
        });
        assert_eq!(
            gs.outcome_reason_text(outcome),
            "Domination (holds 12 of 16 islands)"
        );

        gs.islands[12..].fill(IslandState {
            owner: None,
            units: 1,
        });
        gs.players[1].eliminated = true;
        assert_eq!(
            gs.outcome_reason_text(outcome),
            "Domination (all rivals eliminated)"
        );
        assert_eq!(WinReason::Domination.label(), "Domination");
    }

    // --- v0.2.0 Acceptance Tests: Sizes (U-S1..U-S14) ---

    #[test]
    fn test_u_s1_production_per_size() {
        let (mut gs, _) = GameState::new(&cfg_turku(1, 1, AiDifficulty::Normal, 12));
        for isl in &mut gs.islands {
            isl.owner = None;
        }
        // Pick one island of each size on Turku with known goods:
        // Skerry: 12 (Utö, Tar -> +1)
        // Small: 1 (Kustavi, Tar -> +1)
        // Medium: 0 (Iniö, Timber -> +2)
        // Large: 5 (Korpo, Timber -> +3)
        assert_eq!(gs.map.islands[12].size, IslandSize::Skerry);
        assert_eq!(gs.map.islands[1].size, IslandSize::Small);
        assert_eq!(gs.map.islands[0].size, IslandSize::Medium);
        assert_eq!(gs.map.islands[5].size, IslandSize::Large);

        for (id, want) in [(12, 1), (1, 1), (0, 2), (5, 3)] {
            for isl in &mut gs.islands {
                isl.owner = None;
            }
            gs.islands[id].owner = Some(0);
            gs.players[0].goods = [0, 0, 0];
            gs.produced_this_turn = false;
            gs.run_production();
            let g = gs.map.islands[id].good.idx();
            assert_eq!(gs.players[0].goods[g], want);
        }
    }

    #[test]
    fn test_u_s2_raise_unit_capacity() {
        let (mut gs, _) = GameState::new(&cfg_turku(1, 1, AiDifficulty::Normal, 12));
        gs.phase = Phase::Conquer;
        gs.players[0].goods = [5, 5, 5];
        // Island 12 (Utö) is Skerry (cap 4)
        gs.islands[12] = IslandState {
            owner: Some(0),
            units: 3,
        };
        assert!(gs.apply(Action::RaiseUnit { island: 12 }).is_ok());
        assert_eq!(gs.islands[12].units, 4);
        assert_eq!(
            gs.apply(Action::RaiseUnit { island: 12 }),
            Err("Island full")
        );
    }

    #[test]
    fn test_u_s3_move_unit_into_full_island() {
        let (mut gs, _) = GameState::new(&cfg_turku(1, 1, AiDifficulty::Normal, 12));
        gs.phase = Phase::Conquer;
        // 8 (Berghamn, Medium) is adjacent to 12 (Utö, Skerry, cap 4)
        gs.islands[8] = IslandState {
            owner: Some(0),
            units: 4,
        };
        gs.islands[12] = IslandState {
            owner: Some(0),
            units: 4,
        };
        assert_eq!(
            gs.apply(Action::MoveUnit { from: 8, to: 12 }),
            Err("Destination island full")
        );
    }

    #[test]
    fn test_u_s4_conquest_move_in_clamped_to_capacity() {
        let (mut gs, _) = GameState::new(&cfg_turku(7, 1, AiDifficulty::Normal, 12));
        gs.phase = Phase::Conquer;
        // 5 (Korpo, Large, cap 12) adjacent to 9 (Nötö) and 9 adjacent to 12 (Utö, Skerry, cap 4)
        // Use 8 (Berghamn, Medium) -> 12 (Utö, Skerry, cap 4); set 12 attackers on 8 for conquest test
        gs.islands[8] = IslandState {
            owner: Some(0),
            units: 12,
        };
        gs.islands[12] = IslandState {
            owner: None,
            units: 1,
        };
        let mut total_before = 12;
        loop {
            let evs = gs.apply(Action::Attack { from: 8, to: 12 }).unwrap();
            let b = evs
                .into_iter()
                .find_map(|e| if let SimEvent::Battle(b) = e { Some(b) } else { None })
                .unwrap();
            total_before -= b.att_loss;
            if b.conquered {
                assert_eq!(gs.islands[12].owner, Some(0));
                assert!(gs.islands[12].units <= 4);
                assert_eq!(gs.islands[12].units, 4);
                assert_eq!(gs.islands[8].units, total_before - 4);
                break;
            }
        }
    }

    #[test]
    fn test_u_s5_defence_bonus_fortified() {
        let mut rng = Rng::new(1);
        let mut d1 = vec![5, 3];
        assert!(apply_defence_bonus(DefenceBonus::Fortified, &mut d1, &mut rng));
        assert_eq!(d1, vec![6, 3]);

        let mut d2 = vec![6, 2];
        assert!(!apply_defence_bonus(DefenceBonus::Fortified, &mut d2, &mut rng));
        assert_eq!(d2, vec![6, 2]);

        let mut d3 = vec![2];
        assert!(apply_defence_bonus(DefenceBonus::Fortified, &mut d3, &mut rng));
        assert_eq!(d3, vec![3]);
    }

    #[test]
    fn test_u_s6_defence_bonus_rocky_shore() {
        let mut rng = Rng::new(42);
        let mut rng_ref = rng;
        let r1 = rng_ref.roll_d6();
        let r2 = rng_ref.roll_d6();
        let mut want = vec![r1, r2];
        want.sort_unstable_by(|a, b| b.cmp(a));

        let mut d1 = vec![1, 1];
        let _changed = apply_defence_bonus(DefenceBonus::RockyShore, &mut d1, &mut rng);
        assert_eq!(rng.state, rng_ref.state, "rng must advance by exactly 2 rolls");
        assert_eq!(d1, want);
        assert!(d1[0] >= d1[1]);

        let saved_state = rng.state;
        let mut d2 = vec![4, 2];
        assert!(!apply_defence_bonus(DefenceBonus::RockyShore, &mut d2, &mut rng));
        assert_eq!(d2, vec![4, 2]);
        assert_eq!(rng.state, saved_state, "rng must not advance when no 1s");
    }

    #[test]
    fn test_u_s7_compare_dice() {
        assert_eq!(compare_dice(&[6, 4, 1], &[6, 3]), (1, 1));
        assert_eq!(compare_dice(&[5], &[5, 2]), (1, 0));
        assert_eq!(compare_dice(&[6, 6], &[5]), (0, 1));
    }

    #[test]
    fn test_u_s8_monte_carlo_defence_odds() {
        let n = 20_000;
        let cases = [
            (DefenceBonus::None, 1.079f64, 0.372f64),
            (DefenceBonus::Fortified, 0.887f64, 0.239f64),
            (DefenceBonus::RockyShore, 0.905f64, 0.289f64),
        ];
        for (bonus, ref_mean, ref_double) in cases {
            let mut rng = Rng::new(2026_0200);
            let mut total_def_loss = 0i64;
            let mut double_kills = 0i64;
            for _ in 0..n {
                let mut att = vec![rng.roll_d6(), rng.roll_d6(), rng.roll_d6()];
                let mut def = vec![rng.roll_d6(), rng.roll_d6()];
                att.sort_unstable_by(|a, b| b.cmp(a));
                def.sort_unstable_by(|a, b| b.cmp(a));
                apply_defence_bonus(bonus, &mut def, &mut rng);
                let (_al, dl) = compare_dice(&att, &def);
                total_def_loss += dl as i64;
                if dl == 2 {
                    double_kills += 1;
                }
            }
            let mean = total_def_loss as f64 / n as f64;
            let dbl = double_kills as f64 / n as f64;
            assert!(
                (mean - ref_mean).abs() <= 0.03,
                "{bonus:?} mean {mean:.4} outside {ref_mean} +/- 0.03"
            );
            assert!(
                (dbl - ref_double).abs() <= 0.015,
                "{bonus:?} double-kill {dbl:.4} outside {ref_double} +/- 0.015"
            );
        }
    }

    #[test]
    fn test_u_s9_wealth_island_values() {
        let (mut gs, _) = GameState::new(&cfg_turku(1, 1, AiDifficulty::Normal, 12));
        gs.players[0].marks = 0;
        gs.players[0].goods = [0, 0, 0];
        for (id, want_val) in [(12, 20), (1, 40), (0, 70), (5, 110)] {
            for isl in &mut gs.islands {
                isl.owner = None;
            }
            gs.islands[id].owner = Some(0);
            assert_eq!(gs.wealth(0), want_val);
        }
    }

    #[test]
    fn test_u_s10_plural() {
        assert_eq!(plural(1, "unit"), "1 unit");
        assert_eq!(plural(0, "unit"), "0 units");
        assert_eq!(plural(2, "island"), "2 islands");
    }

    #[test]
    fn test_u_s11_raise_block_labels() {
        let (mut gs, _) = GameState::new(&cfg_turku(1, 1, AiDifficulty::Normal, 12));
        gs.phase = Phase::Conquer;
        assert_eq!(
            gs.raise_block(0, None).unwrap().label(),
            "Select your island"
        );

        gs.players[0].goods = [0, 2, 0];
        let blk = gs.raise_block(0, Some(8)).unwrap();
        assert_eq!(
            blk,
            RaiseBlock::Missing {
                tar: 1,
                fish: 0,
                timber: 1
            }
        );
        assert_eq!(blk.label(), "Need 1 Tar 1 Timber");

        gs.islands[8].units = 9; // Medium cap 9
        let blk_full = gs.raise_block(0, Some(8)).unwrap();
        assert_eq!(blk_full, RaiseBlock::IslandFull { cap: 9 });
        assert_eq!(blk_full.label(), "Island full (9/9)");
    }

    #[test]
    fn test_u_s12_trading_allowed_in_conquer_rejected_in_produce() {
        let (mut gs, _) = GameState::new(&cfg_turku(1, 1, AiDifficulty::Normal, 12));
        assert_eq!(gs.phase, Phase::Produce);
        assert!(gs.apply(Action::Buy(Good::Tar)).is_err());
        assert!(gs.apply(Action::Sell(Good::Tar)).is_err());

        gs.phase = Phase::Conquer;
        assert!(gs.apply(Action::Buy(Good::Tar)).is_ok());
        assert!(gs.apply(Action::Sell(Good::Tar)).is_ok());
    }

    #[test]
    fn test_u_s13_domination_thresholds_helsinki_and_kvarken() {
        for (map, target) in [(MapId::HelsinkiPorvoo, 10usize), (MapId::Kvarken, 14usize)] {
            let (mut gs, _) = GameState::new(&MatchConfig {
                seed: 12,
                ai_count: 1,
                difficulty: AiDifficulty::Easy,
                max_rounds: 12,
                map,
            });
            assert_eq!(gs.domination_target(), target);
            // Give player 0 `target - 1` islands, keep 1 AI island alive, and conquer one adjacent neutral island.
            let ai_isl = gs.map.len() - 1;
            for i in 0..gs.map.len() {
                gs.islands[i] = IslandState {
                    owner: None,
                    units: 1,
                };
            }
            gs.islands[ai_isl] = IslandState {
                owner: Some(1),
                units: 2,
            };
            for isl in gs.islands.iter_mut().take(target - 1) {
                *isl = IslandState {
                    owner: Some(0),
                    units: 4,
                };
            }
            // Find an owned island < target-1 adjacent to a neutral island != ai_isl
            let (from, to) = (0..(target - 1))
                .find_map(|f| {
                    gs.map
                        .neighbors(f)
                        .iter()
                        .copied()
                        .find(|&nb| nb >= target - 1 && nb != ai_isl)
                        .map(|t| (f, t))
                })
                .expect("adjacent neutral");
            gs.islands[from].units = gs.capacity(from);
            gs.phase = Phase::Conquer;
            while gs.outcome.is_none() {
                if gs.islands[from].units < 2 {
                    gs.islands[from].units = gs.capacity(from);
                }
                gs.apply(Action::Attack { from, to }).unwrap();
            }
            assert_eq!(gs.owned_count(0), target);
            assert_eq!(
                gs.outcome,
                Some(MatchOutcome {
                    winner: 0,
                    reason: WinReason::Domination
                })
            );
        }
    }

    #[test]
    fn test_u_s14_outcome_text_for_6_variants() {
        // 1. Human won, domination (on Åland 18 islands, holds 13)
        let (mut gs, _) = GameState::new(&MatchConfig {
            seed: 1,
            ai_count: 1,
            difficulty: AiDifficulty::Normal,
            max_rounds: 12,
            map: MapId::Aland,
        });
        for (i, isl) in gs.islands.iter_mut().enumerate().take(18) {
            isl.owner = if i < 13 { Some(0) } else { Some(1) };
        }
        gs.players[1].eliminated = false;
        gs.outcome = Some(MatchOutcome {
            winner: 0,
            reason: WinReason::Domination,
        });
        assert_eq!(
            gs.outcome_text_for(0),
            ("Victory!".into(), "You hold 13 of 18 islands.".into())
        );

        // 2. Human won, all rivals out
        for isl in gs.islands.iter_mut().take(18).skip(13) {
            isl.owner = None;
        }
        gs.players[1].eliminated = true;
        assert_eq!(
            gs.outcome_text_for(0),
            (
                "Victory!".into(),
                "Every rival has been driven from the archipelago.".into()
            )
        );

        // 3. Human won, wealth
        let (mut gs_w, _) = GameState::new(&cfg_turku(1, 1, AiDifficulty::Normal, 12));
        for isl in &mut gs_w.islands {
            isl.owner = None;
        }
        gs_w.players[0].goods = [0, 0, 0];
        gs_w.players[1].goods = [0, 0, 0];
        gs_w.players[0].marks = 412;
        gs_w.players[1].marks = 388;
        gs_w.outcome = Some(MatchOutcome {
            winner: 0,
            reason: WinReason::Wealth,
        });
        assert_eq!(
            gs_w.outcome_text_for(0),
            (
                "Victory!".into(),
                "Richest after 12 rounds: 412 mk vs Kari 388 mk.".into()
            )
        );

        // 4. Human lost, eliminated
        let (mut gs_e, _) = GameState::new(&cfg_turku(1, 1, AiDifficulty::Normal, 12));
        for (i, isl) in gs_e.islands.iter_mut().enumerate() {
            isl.owner = if i < 9 { Some(1) } else { None };
        }
        gs_e.players[0].eliminated = true;
        gs_e.round = 7;
        gs_e.outcome = Some(MatchOutcome {
            winner: 1,
            reason: WinReason::Elimination,
        });
        assert_eq!(
            gs_e.outcome_text_for(0),
            (
                "Defeated".into(),
                "You lost your last island in round 7. Kari leads with 9 islands.".into()
            )
        );

        // 5. Human lost, wealth
        gs_w.players[0].marks = 312;
        gs_w.players[1].marks = 405;
        gs_w.outcome = Some(MatchOutcome {
            winner: 1,
            reason: WinReason::Wealth,
        });
        assert_eq!(
            gs_w.outcome_text_for(0),
            (
                "Defeated".into(),
                "Kari was richer after 12 rounds: 405 mk vs your 312 mk.".into()
            )
        );

        // 6. Human lost, AI domination (Signe = seat 2 controls 12 of 16)
        let (mut gs_d, _) = GameState::new(&cfg_turku(1, 2, AiDifficulty::Normal, 12));
        for (i, isl) in gs_d.islands.iter_mut().enumerate() {
            isl.owner = if i < 12 { Some(2) } else { Some(0) };
        }
        gs_d.outcome = Some(MatchOutcome {
            winner: 2,
            reason: WinReason::Domination,
        });
        assert_eq!(
            gs_d.outcome_text_for(0),
            ("Defeated".into(), "Signe controls 12 of 16 islands.".into())
        );
    }

    // --- v0.2.0 Acceptance Tests: Serialization & Settings (U-P1..U-P3) ---

    #[test]
    fn test_u_p1_serialize_round_trip_all_maps() {
        for map in [
            MapId::Turku,
            MapId::Aland,
            MapId::HelsinkiPorvoo,
            MapId::Kvarken,
            MapId::Porvoo,
            MapId::Pettu,
            MapId::Random(4821),
        ] {
            let (mut gs, _) = GameState::new(&MatchConfig {
                seed: 77,
                ai_count: 3,
                difficulty: AiDifficulty::Hard,
                max_rounds: 12,
                map,
            });
            let enc1 = gs.serialize();
            let dec1 = GameState::deserialize(&enc1).expect("round 1 deserialize");
            assert_eq!(gs, dec1);

            for _ in 0..(5 * 4) {
                if gs.outcome.is_some() {
                    break;
                }
                let diff = match gs.current_player().kind {
                    PlayerKind::Ai(d) => d,
                    _ => AiDifficulty::Normal,
                };
                play_full_ai_turn(&mut gs, diff);
            }
            let enc5 = gs.serialize();
            let dec5 = GameState::deserialize(&enc5).expect("round 5 deserialize");
            assert_eq!(gs, dec5);
        }
    }

    #[test]
    fn test_u_p2_deserialize_rejects_v1_and_invalid() {
        let v1 = "v1|42|123|12|1|0|0|1|8,6,7|8,6,7|none|0,You,Y,0,18,2,3,1,0;1,Kari,K,2,18,1,1,1,0|-1,1;-1,1";
        assert_eq!(GameState::deserialize(v1), Err("unsupported save version"));

        let (gs, _) = GameState::new(&cfg_turku(42, 1, AiDifficulty::Normal, 12));
        let valid = gs.serialize();

        // Wrong island count
        let bad_count = format!("{valid};-1,1");
        assert!(GameState::deserialize(&bad_count).is_err());

        // Units > capacity (Utö id 12 is Skerry cap 4; replace all ",4" or set an island to 99 units)
        let mut parts: Vec<String> = valid.split('|').map(|s| s.to_string()).collect();
        parts[14] = (0..16).map(|_| "0,99").collect::<Vec<_>>().join(";");
        assert_eq!(
            GameState::deserialize(&parts.join("|")),
            Err("units exceed capacity")
        );

        // Bad owner >= players.len()
        parts[14] = (0..16).map(|_| "5,1").collect::<Vec<_>>().join(";");
        assert_eq!(
            GameState::deserialize(&parts.join("|")),
            Err("bad island owner")
        );
    }

    #[test]
    fn test_u_p3_settings_parser_handles_garbage_and_defaults() {
        assert_eq!(Settings::parse(""), Settings::default());
        assert_eq!(
            Settings::parse("garbage;;;ais=99;diff=impossible;map=mars;rseed=nope"),
            Settings::default()
        );
        let s = Settings {
            ais: 3,
            diff: AiDifficulty::Expert,
            map: MapId::Random(9123),
            rseed: 9123,
        };
        assert_eq!(Settings::parse(&s.encode()), s);
        let partial = Settings::parse("diff=hard;map=kvarken");
        assert_eq!(partial.ais, 2);
        assert_eq!(partial.diff, AiDifficulty::Hard);
        assert_eq!(partial.map, MapId::Kvarken);
        assert_eq!(Settings::parse("map=porvoo").map, MapId::Porvoo);
        assert_eq!(Settings::parse("map=pettu").map, MapId::Pettu);
        assert_eq!(Settings::parse("map=helsinki").map, MapId::HelsinkiPorvoo);
    }

    #[test]
    fn test_reversible_post_conquest_move_in_bounds_default_and_save_resume() {
        let (mut gs, _) = GameState::new(&cfg_turku(777, 1, AiDifficulty::Normal, 12));
        gs.apply(Action::NextPhase).unwrap();
        gs.apply(Action::NextPhase).unwrap();

        // Case 1: Berghamn (8, Medium) with 6 units conquers Houtskär (4, Medium, cap 9).
        gs.islands[8].units = 6;
        gs.islands[4] = IslandState {
            owner: None,
            units: 1,
        };
        let mut att_lost = 0;
        loop {
            let evs = gs.apply(Action::Attack { from: 8, to: 4 }).unwrap();
            let b = evs
                .into_iter()
                .find_map(|e| if let SimEvent::Battle(b) = e { Some(b) } else { None })
                .unwrap();
            att_lost += b.att_loss;
            if b.conquered {
                break;
            }
        }
        let survivors = 6 - att_lost;
        let expected_default = (survivors - 1).clamp(1, 9);
        let pm = gs.pending_move.expect("human conquest must open pending_move");
        assert_eq!(pm.from, 8);
        assert_eq!(pm.to, 4);
        assert_eq!(pm.moved_in, expected_default, "default must equal old automatic max");
        assert_eq!(pm.max_move, expected_default);
        assert_eq!(gs.islands[4].units, expected_default);
        assert_eq!(gs.islands[8].units, 1);
        assert_eq!(
            pm.plus_block(survivors, gs.capacity(4)).as_deref(),
            Some("At least 1 must stay")
        );

        // Other actions are blocked until confirmed
        assert_eq!(
            gs.apply(Action::NextPhase),
            Err("Confirm troop move-in first")
        );

        // Out-of-bounds rejected
        assert_eq!(gs.apply(Action::SetMoveIn(0)), Err("At least 1 must move in"));
        assert_eq!(
            gs.apply(Action::SetMoveIn(survivors)),
            Err("At least 1 must stay")
        );

        // Reversible adjustments: decrease -> min -> increase -> decrease again -> mid-step save/resume
        gs.apply(Action::SetMoveIn(1)).unwrap();
        assert_eq!(gs.islands[4].units, 1);
        assert_eq!(gs.islands[8].units, survivors - 1);
        assert_eq!(
            gs.pending_move.unwrap().minus_block(),
            Some("At least 1 must move in")
        );

        if expected_default >= 3 {
            gs.apply(Action::SetMoveIn(3)).unwrap();
            assert_eq!(gs.islands[4].units, 3);
            assert_eq!(gs.islands[8].units, survivors - 3);

            gs.apply(Action::SetMoveIn(2)).unwrap();
            assert_eq!(gs.islands[4].units, 2);
            assert_eq!(gs.islands[8].units, survivors - 2);
        }

        // Save/resume mid-step preserves pending_move and island unit split
        let saved = gs.serialize();
        let mut resumed = GameState::deserialize(&saved).expect("deserialize mid-move-in");
        assert_eq!(resumed, gs);
        assert_eq!(resumed.pending_move, gs.pending_move);

        // Confirm finalises without changing the chosen split
        let chosen = resumed.pending_move.unwrap().moved_in;
        resumed.apply(Action::ConfirmMoveIn).unwrap();
        assert!(resumed.pending_move.is_none());
        assert_eq!(resumed.islands[4].units, chosen);
        assert_eq!(resumed.islands[8].units, survivors - chosen);

        // Case 2: Capacity-limited conquest onto Skerry (cap 4) with 8 attackers -> plus_block reports Island full (cap 4)
        resumed.islands[8].units = 8;
        resumed.islands[12] = IslandState {
            owner: None,
            units: 1,
        };
        loop {
            let evs = resumed.apply(Action::Attack { from: 8, to: 12 }).unwrap();
            let b = evs
                .into_iter()
                .find_map(|e| if let SimEvent::Battle(b) = e { Some(b) } else { None })
                .unwrap();
            if b.conquered {
                break;
            }
        }
        let pm2 = resumed.pending_move.expect("pending_move on skerry");
        let tot2 = resumed.islands[8].units + resumed.islands[12].units;
        assert_eq!(pm2.moved_in, 4);
        assert_eq!(pm2.max_move, 4);
        assert_eq!(
            pm2.plus_block(tot2, resumed.capacity(12)).as_deref(),
            Some("Island full (cap 4)")
        );
        assert_eq!(resumed.apply(Action::SetMoveIn(5)), Err("Island full"));
        resumed.apply(Action::ConfirmMoveIn).unwrap();
    }
}
