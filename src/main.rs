//! Saaristo — Risk meets M.U.L.E. in the Finnish archipelago.

mod ai;
mod audio;
mod map;
mod platform;
mod render;
mod sim;
mod ui;

use macroquad::miniquad;
use macroquad::prelude::*;

use ai::{next_ai_action, AiTurnBudget};
use audio::{Audio, Sfx};
use map::{are_adjacent, Good, ISLANDS, ISLAND_COUNT};
use render::{draw_map, ActionHighlight, FloatingPopup, Layout, MapDrawState};
use sim::{
    Action, AiDifficulty, BattleResult, GameState, MatchOutcome, Phase, PlayerKind, PriceTrend,
    SimEvent, WinReason, DEFAULT_ROUNDS,
};
use ui::{
    draw_die, draw_good_icon, draw_speaker_icon, draw_trend_arrow, focus_ring, Align, Theme, Ui,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const GIT_SHA: &str = env!("SAARISTO_GIT_SHA");
const BEST_KEY: &str = "saaristo-best-v1";
const MUTE_KEY: &str = "saaristo-muted-v1";

// Accessibility action codes shared between Rust (`saaristo_sync`) and JS (`saaristo_action`).
const ACT_START: i32 = 1;
const ACT_SET_AIS: i32 = 2;
const ACT_SET_DIFF: i32 = 3;
const ACT_MUTE: i32 = 4;
const ACT_HELP: i32 = 5;
const ACT_CLOSE_HELP: i32 = 6;
const ACT_NEXT_PHASE: i32 = 7;
const ACT_BUY: i32 = 8;
const ACT_SELL: i32 = 9;
const ACT_RAISE: i32 = 10;
const ACT_ISLAND: i32 = 11;
const ACT_ATTACK_AGAIN: i32 = 12;
const ACT_BATTLE_STOP: i32 = 13;
const ACT_SKIP_AI: i32 = 14;
const ACT_PLAY_AGAIN: i32 = 15;
const ACT_TO_TITLE: i32 = 16;

// Debug command codes (`window.__saaristo_debug` -> `saaristo_debug_cmd`, active only with `?debug=1`).
const DBG_AUTOPLAY: i32 = 1;
const DBG_FAST_AI: i32 = 2;
const DBG_PASSIVE_HUMAN: i32 = 3;
const DBG_SET_SEED: i32 = 4;

fn window_conf() -> Conf {
    Conf {
        window_title: "Saaristo".to_string(),
        window_width: 1280,
        window_height: 800,
        high_dpi: true,
        sample_count: 1,
        ..Default::default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    Title,
    Game,
    Result,
}

#[derive(Clone, Debug, Default)]
struct BestRecord {
    wins: u32,
    best_wealth: i32,
    best_rounds: u32,
}

impl BestRecord {
    fn load() -> Self {
        let Some(s) = platform::store_get(BEST_KEY) else {
            return Self::default();
        };
        let p: Vec<&str> = s.trim().split(',').collect();
        if p.len() < 3 {
            return Self::default();
        }
        BestRecord {
            wins: p[0].parse().unwrap_or(0),
            best_wealth: p[1].parse().unwrap_or(0),
            best_rounds: p[2].parse().unwrap_or(0),
        }
    }

    fn save(&self) {
        platform::store_set(
            BEST_KEY,
            &format!("{},{},{}", self.wins, self.best_wealth, self.best_rounds),
        );
    }

    fn record_win(&mut self, wealth: i32, round: u32, reason: WinReason) -> bool {
        self.wins += 1;
        let is_new_best = wealth > self.best_wealth;
        if is_new_best {
            self.best_wealth = wealth;
        }
        if reason == WinReason::Domination && (self.best_rounds == 0 || round < self.best_rounds) {
            self.best_rounds = round;
        }
        self.save();
        is_new_best
    }
}

struct ActiveBattle {
    res: BattleResult,
    roll_t: f32,
}

struct AiStepState {
    seat: usize,
    round: u32,
    wall_start: f64,
    step_wait: f32,
    budget: AiTurnBudget,
    status: String,
    last_battle: Option<BattleResult>,
}

#[derive(Default)]
struct InputCollector {
    touches: Vec<(miniquad::TouchPhase, u64, f32, f32)>,
    mouse: bool,
}

impl miniquad::EventHandler for InputCollector {
    fn update(&mut self) {}
    fn draw(&mut self) {}
    fn touch_event(&mut self, phase: miniquad::TouchPhase, id: u64, x: f32, y: f32) {
        self.touches.push((phase, id, x, y));
    }
    fn mouse_motion_event(&mut self, _x: f32, _y: f32) {
        self.mouse = true;
    }
    fn mouse_button_down_event(&mut self, _b: miniquad::MouseButton, _x: f32, _y: f32) {
        self.mouse = true;
    }
}

struct App {
    ui: Ui,
    input_sub: usize,
    touch_mode: bool,
    ui_touch: Option<u64>,
    touch_pos: Vec2,
    press_at: Option<Vec2>,
    audio: Audio,
    screen: Screen,
    help_open: bool,
    ai_count: usize,
    difficulty: AiDifficulty,
    max_rounds: u32,
    next_seed: u64,
    fixed_seed: Option<u64>,
    gs: GameState,
    selected: Option<usize>,
    cursor: Option<usize>,
    popups: Vec<FloatingPopup>,
    highlight: Option<ActionHighlight>,
    battle: Option<ActiveBattle>,
    ai_step: Option<AiStepState>,
    hint_msg: String,
    hint_t: f32,
    best: BestRecord,
    new_best: bool,
    // Accessibility & debug telemetry tracking
    last_a11y_sig: String,
    pending_announce: Option<String>,
    debug: bool,
    autoplay: bool,
    fast_ai: bool,
    passive_human: bool,
    last_logged_focus: Option<String>,
    last_ui_sig: String,
    time: f32,
}

impl App {
    fn new() -> Self {
        let muted = platform::store_get(MUTE_KEY).is_some_and(|v| v.trim() == "1");
        let debug = platform::query_int("debug") == Some(1);

        let mut ai_count = 2usize;
        let mut difficulty = AiDifficulty::Normal;
        let mut max_rounds = DEFAULT_ROUNDS;
        let mut fixed_seed = None;
        let mut autoplay = false;
        let mut fast_ai = false;
        let mut passive_human = false;

        if debug {
            if let Some(n) = platform::query_int("ais") {
                ai_count = (n as usize).clamp(1, 3);
            }
            if let Some(d) = platform::query_str("difficulty") {
                if d.eq_ignore_ascii_case("easy") {
                    difficulty = AiDifficulty::Easy;
                } else if d.eq_ignore_ascii_case("normal") {
                    difficulty = AiDifficulty::Normal;
                }
            }
            if let Some(r) = platform::query_int("rounds") {
                if r >= 1 {
                    max_rounds = r as u32;
                }
            }
            if let Some(s) = platform::query_int("seed") {
                fixed_seed = Some(s as u64);
            }
            autoplay = platform::query_int("autoplay") == Some(1);
            fast_ai = platform::query_int("fast_ai") == Some(1);
            passive_human = platform::query_int("passive_human") == Some(1);
        }

        let init_seed = fixed_seed.unwrap_or_else(|| {
            let now_ms = (miniquad::date::now() * 1000.0) as u64;
            now_ms ^ 0x5AA7_1570_2026
        });

        let (gs, _) = GameState::new(init_seed, ai_count, difficulty, max_rounds);

        let input_sub = {
            simulate_mouse_with_touch(false);
            macroquad::input::utils::register_input_subscriber()
        };

        let mut app = App {
            ui: Ui::new(),
            input_sub,
            touch_mode: false,
            ui_touch: None,
            touch_pos: vec2(-1000.0, -1000.0),
            press_at: None,
            audio: Audio::new(muted),
            screen: Screen::Title,
            help_open: false,
            ai_count,
            difficulty,
            max_rounds,
            next_seed: init_seed,
            fixed_seed,
            gs,
            selected: None,
            cursor: None,
            popups: Vec::new(),
            highlight: None,
            battle: None,
            ai_step: None,
            hint_msg: String::new(),
            hint_t: 0.0,
            best: BestRecord::load(),
            new_best: false,
            last_a11y_sig: String::new(),
            pending_announce: Some("Saaristo title screen".to_string()),
            debug,
            autoplay,
            fast_ai,
            passive_human,
            last_logged_focus: None,
            last_ui_sig: String::new(),
            time: 0.0,
        };
        app.log_state();
        app
    }

    fn debug_log(&self, json_body: &str) {
        if self.debug {
            platform::log(&format!("SAARISTO {json_body}"));
        }
    }

    fn log_state(&mut self) {
        if !self.debug {
            return;
        }
        self.last_ui_sig.clear();
        let scr = if self.help_open {
            "help"
        } else {
            match self.screen {
                Screen::Title => "title",
                Screen::Game => "game",
                Screen::Result => "result",
            }
        };
        self.debug_log(&format!(
            "{{\"ev\":\"state\",\"screen\":\"{scr}\",\"ais\":{},\"difficulty\":\"{}\"}}",
            self.ai_count,
            match self.difficulty {
                AiDifficulty::Easy => "easy",
                AiDifficulty::Normal => "normal",
            }
        ));
    }

    fn log_snapshot(&self, layout: &Layout) {
        if !self.debug {
            return;
        }
        let p = self.gs.current_player();
        let kind_str = match p.kind {
            PlayerKind::Human => "Human",
            PlayerKind::Ai(_) => "Ai",
            PlayerKind::Remote => "Remote",
        };
        let wealth_list: Vec<String> = self
            .gs
            .players
            .iter()
            .map(|pl| self.gs.wealth(pl.id).to_string())
            .collect();
        let trends: Vec<&str> = Good::ALL
            .iter()
            .map(|&g| match self.gs.market.trend(g) {
                PriceTrend::Up => "Up",
                PriceTrend::Down => "Down",
                PriceTrend::Flat => "Flat",
            })
            .collect();
        let mut isl_json = String::with_capacity(768);
        for id in 0..ISLAND_COUNT {
            if id > 0 {
                isl_json.push(',');
            }
            let ist = self.gs.islands[id];
            let pos = layout.island_pos(id);
            let hr = layout.island_hit_rect(id);
            let own = ist.owner.map(|o| o.to_string()).unwrap_or_else(|| "null".into());
            isl_json.push_str(&format!(
                "{{\"id\":{},\"name\":\"{}\",\"owner\":{},\"units\":{},\"x\":{},\"y\":{},\"r\":{}}}",
                id,
                ISLANDS[id].name,
                own,
                ist.units,
                pos.x.round() as i32,
                pos.y.round() as i32,
                (hr.w * 0.5).round() as i32
            ));
        }
        let (winner_str, reason_str) = match self.gs.outcome {
            Some(o) => (
                o.winner.to_string(),
                format!("\"{}\"", match o.reason {
                    WinReason::Domination => "Domination",
                    WinReason::Wealth => "Wealth",
                    WinReason::Elimination => "Elimination",
                }),
            ),
            None => ("null".into(), "null".into()),
        };
        self.debug_log(&format!(
            "{{\"ev\":\"snapshot\",\"seed\":{},\"round\":{},\"max_rounds\":{},\"phase\":\"{}\",\"current\":{},\"current_kind\":\"{}\",\"marks\":{},\"goods\":[{},{},{}],\"prices\":[{},{},{}],\"sell_prices\":[{},{},{}],\"trends\":[\"{}\",\"{}\",\"{}\"],\"wealth\":[{}],\"islands\":[{}],\"winner\":{},\"reason\":{}}}",
            self.gs.seed,
            self.gs.round,
            self.gs.max_rounds,
            self.gs.phase.name(),
            self.gs.current,
            kind_str,
            self.gs.players[0].marks,
            self.gs.players[0].goods[0],
            self.gs.players[0].goods[1],
            self.gs.players[0].goods[2],
            self.gs.market.prices[0],
            self.gs.market.prices[1],
            self.gs.market.prices[2],
            self.gs.market.sell_price(Good::Tar),
            self.gs.market.sell_price(Good::Fish),
            self.gs.market.sell_price(Good::Timber),
            trends[0],
            trends[1],
            trends[2],
            wealth_list.join(","),
            isl_json,
            winner_str,
            reason_str
        ));
    }

    fn start_match(&mut self) {
        self.audio.start();
        self.audio.play(Sfx::Click);
        let seed = if let Some(s) = self.fixed_seed {
            s
        } else {
            self.next_seed = self.next_seed.wrapping_add(0x9E37_79B9);
            self.next_seed ^ ((miniquad::date::now() * 1000.0) as u64)
        };
        let (gs, evs) = GameState::new(seed, self.ai_count, self.difficulty, self.max_rounds);
        self.gs = gs;
        self.screen = Screen::Game;
        self.help_open = false;
        self.selected = None;
        self.cursor = None;
        self.popups.clear();
        self.highlight = None;
        self.battle = None;
        self.ai_step = None;
        self.new_best = false;
        self.hint_msg.clear();
        self.hint_t = 0.0;
        self.handle_sim_events(&evs);
        self.pending_announce = Some(format!(
            "Match started against {} AI. Round 1, Produce phase.",
            self.ai_count
        ));
        self.log_state();
        let layout = self.current_layout();
        self.log_snapshot(&layout);
    }

    fn current_layout(&self) -> Layout {
        let tall = self.gs.phase == Phase::Trade || self.battle.is_some();
        Layout::compute(screen_width(), screen_height(), tall)
    }

    fn is_desktop_wide(&self) -> bool {
        screen_width() >= 1050.0 && screen_height() >= 650.0
    }

    fn show_hint(&mut self, msg: impl Into<String>) {
        self.hint_msg = msg.into();
        self.hint_t = 3.2;
    }

    fn toggle_mute(&mut self) {
        self.audio.start();
        let m = !self.audio.muted;
        self.audio.set_muted(m);
        platform::store_set(MUTE_KEY, if m { "1" } else { "0" });
        if !m {
            self.audio.play(Sfx::Click);
        }
        self.pending_announce = Some(if m {
            "Sound muted".into()
        } else {
            "Sound unmuted".into()
        });
    }

    fn apply_player_action(&mut self, action: Action) {
        match self.gs.apply(action) {
            Ok(evs) => {
                self.handle_sim_events(&evs);
                let layout = self.current_layout();
                self.log_snapshot(&layout);
            }
            Err(reason) => {
                self.show_hint(reason);
            }
        }
    }

    fn handle_sim_events(&mut self, evs: &[SimEvent]) {
        for ev in evs {
            match ev {
                SimEvent::Produced { player, island, good, amount } => {
                    if *player == 0 {
                        self.popups.push(FloatingPopup {
                            island: *island,
                            good: *good,
                            amount: *amount,
                            t: 1.7,
                        });
                    }
                }
                SimEvent::Traded { player, .. } => {
                    if *player == 0 {
                        self.audio.play(Sfx::Coin);
                    }
                }
                SimEvent::Raised { player, .. } => {
                    if *player == 0 {
                        self.audio.play(Sfx::Build);
                    }
                }
                SimEvent::Moved { player, from, to } => {
                    if *player == 0 {
                        self.audio.play(Sfx::Click);
                    }
                    self.highlight = Some(ActionHighlight {
                        from: *from,
                        to: *to,
                        attack: false,
                        t: 0.75,
                    });
                }
                SimEvent::Battle(b) => {
                    self.highlight = Some(ActionHighlight {
                        from: b.from,
                        to: b.to,
                        attack: true,
                        t: 1.0,
                    });
                    if self.debug {
                        if b.attacker == 0 {
                            self.last_ui_sig.clear();
                        }
                        let ad: Vec<String> = b.att_dice.iter().map(|d| d.to_string()).collect();
                        let dd: Vec<String> = b.def_dice.iter().map(|d| d.to_string()).collect();
                        self.debug_log(&format!(
                            "{{\"ev\":\"battle\",\"attacker\":{},\"from\":{},\"to\":{},\"att_dice\":[{}],\"def_dice\":[{}],\"att_loss\":{},\"def_loss\":{},\"conquered\":{}}}",
                            b.attacker,
                            b.from,
                            b.to,
                            ad.join(","),
                            dd.join(","),
                            b.att_loss,
                            b.def_loss,
                            b.conquered
                        ));
                    }
                    if b.attacker == 0 && !self.autoplay {
                        self.audio.play(if b.conquered { Sfx::Conquer } else { Sfx::Dice });
                        self.battle = Some(ActiveBattle {
                            res: b.clone(),
                            roll_t: 0.42,
                        });
                    }
                }
                SimEvent::PhaseChanged { player, round, phase } => {
                    if *phase != Phase::Produce {
                        self.popups.clear();
                    }
                    if *player == 0 && !self.autoplay {
                        if *phase == Phase::Conquer {
                            // Clear non-owned selection when entering Conquer so tap-own-then-neighbor is crisp.
                            if self.selected.is_some_and(|s| self.gs.islands[s].owner != Some(0)) {
                                self.selected = None;
                            }
                        }
                        self.pending_announce = Some(format!(
                            "Round {round}, {} phase",
                            phase.name()
                        ));
                    }
                }
                SimEvent::GameOver(outcome) => {
                    self.finish_match(*outcome);
                }
                _ => {}
            }
        }
    }

    fn finish_match(&mut self, outcome: MatchOutcome) {
        // Close any active AI timer cleanly if the AI won mid-turn.
        if let Some(ai) = self.ai_step.take() {
            let elapsed_ms = ((miniquad::date::now() - ai.wall_start) * 1000.0).round() as i64;
            self.debug_log(&format!(
                "{{\"ev\":\"ai_turn_end\",\"player\":{},\"round\":{},\"elapsed_ms\":{},\"skipped\":false}}",
                ai.seat, ai.round, elapsed_ms
            ));
        }
        self.battle = None;
        self.screen = Screen::Result;
        let reason_txt = self.gs.outcome_reason_text(outcome);
        if outcome.winner == 0 {
            let w = self.gs.wealth(0);
            self.new_best = self.best.record_win(w, self.gs.round, outcome.reason);
            self.audio.play(Sfx::Win);
            self.pending_announce = Some(format!(
                "Victory! You won by {reason_txt} with {w} marks wealth."
            ));
        } else {
            self.new_best = false;
            self.audio.play(Sfx::Lose);
            let wname = &self.gs.players[outcome.winner as usize].name;
            self.pending_announce = Some(format!("Defeat. {wname} won by {reason_txt}."));
        }
        self.log_state();
        let layout = self.current_layout();
        self.log_snapshot(&layout);
    }

    fn on_island_tap(&mut self, id: usize) {
        if id >= ISLAND_COUNT || self.screen != Screen::Game || self.help_open {
            return;
        }
        if self.gs.current != 0 || self.autoplay {
            return;
        }
        if let Some(b) = &mut self.battle {
            if b.roll_t > 0.0 {
                b.roll_t = 0.0;
                return;
            }
            let conquered_to = b.res.conquered.then_some(b.res.to);
            self.battle = None;
            if let Some(c_id) = conquered_to {
                self.selected = Some(c_id);
            }
        }

        if self.gs.phase != Phase::Conquer {
            self.selected = if self.selected == Some(id) { None } else { Some(id) };
            self.audio.play(Sfx::Click);
            return;
        }

        // Conquer phase tap rules:
        // 1. Tap your island -> selects it (tap same island again -> deselects).
        // 2. While your island is selected:
        //    - Tap adjacent enemy/neutral -> Attack (requires >= 2 units).
        //    - Tap adjacent owned -> Move 1 unit (if >= 2 units; else switch selection).
        //    - Tap non-adjacent island -> switch selection.
        match self.selected {
            None => {
                self.selected = Some(id);
                self.audio.play(Sfx::Click);
            }
            Some(sel) if sel == id => {
                self.selected = None;
                self.audio.play(Sfx::Click);
            }
            Some(sel) if self.gs.islands[sel].owner == Some(0) && are_adjacent(sel, id) => {
                if self.gs.islands[id].owner == Some(0) {
                    if self.gs.islands[sel].units >= 2 {
                        self.apply_player_action(Action::MoveUnit { from: sel, to: id });
                        self.show_hint(format!(
                            "Moved 1 unit: {} -> {}",
                            ISLANDS[sel].name, ISLANDS[id].name
                        ));
                    } else {
                        self.selected = Some(id);
                        self.audio.play(Sfx::Click);
                    }
                } else if self.gs.islands[sel].units >= 2 {
                    self.apply_player_action(Action::Attack { from: sel, to: id });
                } else {
                    self.show_hint("Need at least 2 units on your island to attack");
                    self.audio.play(Sfx::Click);
                }
            }
            Some(_) => {
                self.selected = Some(id);
                self.audio.play(Sfx::Click);
            }
        }
    }

    fn update_ai(&mut self, dt: f32) {
        if self.screen != Screen::Game || self.help_open || self.gs.outcome.is_some() {
            return;
        }

        // Debug passive-human mode: automatically advance human phases without acting.
        if self.gs.current == 0 && self.passive_human && !self.autoplay {
            self.battle = None;
            while self.gs.outcome.is_none() && self.gs.current == 0 {
                let Ok(evs) = self.gs.apply(Action::NextPhase) else { break };
                self.handle_sim_events(&evs);
            }
            let layout = self.current_layout();
            self.log_snapshot(&layout);
            return;
        }

        let is_ai_seat = self.gs.current != 0 || self.autoplay;
        if !is_ai_seat {
            self.ai_step = None;
            return;
        }

        let seat = self.gs.current;
        let round = self.gs.round;
        let diff = match self.gs.players[seat].kind {
            PlayerKind::Ai(d) => d,
            _ => AiDifficulty::Normal,
        };

        // Start tracking this AI seat's turn if not already active.
        let need_init = self
            .ai_step
            .as_ref()
            .is_none_or(|st| st.seat != seat || st.round != round);
        if need_init {
            let now = miniquad::date::now();
            self.debug_log(&format!(
                "{{\"ev\":\"ai_turn_start\",\"player\":{seat},\"round\":{round}}}"
            ));
            self.ai_step = Some(AiStepState {
                seat,
                round,
                wall_start: now,
                step_wait: if self.fast_ai { 0.0 } else { 0.12 },
                budget: AiTurnBudget::default(),
                status: format!("{} is collecting goods...", self.gs.players[seat].name),
                last_battle: None,
            });
        }

        if self.fast_ai {
            self.flush_current_ai_turn(false);
            return;
        }

        let elapsed = miniquad::date::now() - self.ai_step.as_ref().unwrap().wall_start;
        // Hard wall-clock cap (0.95 s) guarantees every normal-speed AI turn finishes in < 1.3 s
        // even under low frame rates on software WebGL (SwiftShader), while showing clear highlights.
        if elapsed >= 0.95 {
            self.flush_current_ai_turn(false);
            return;
        }

        if let Some(st) = &mut self.ai_step {
            st.step_wait -= dt;
            if st.step_wait > 0.0 {
                return;
            }
        }

        // Execute one meaningful visual beat per step:
        // - Trade phase: batch all trades into 1 beat so we don't spend 8 frames on coin clicks.
        // - Conquer phase: batch raises/moves into 1 beat, then show each attack individually!
        self.step_one_ai_beat(diff);
    }

    fn step_one_ai_beat(&mut self, diff: AiDifficulty) {
        let Some(mut st) = self.ai_step.take() else { return };
        let seat = st.seat;
        let round = st.round;
        let mut all_evs = Vec::new();
        let mut wait = 0.14f32;

        match self.gs.phase {
            Phase::Produce => {
                if let Ok(evs) = self.gs.apply(Action::NextPhase) {
                    all_evs.extend(evs);
                }
                st.status = format!("{} is visiting the market...", self.gs.players[seat].name);
                wait = 0.14;
            }
            Phase::Trade => {
                let mut bought = 0;
                let mut sold = 0;
                for _ in 0..16 {
                    if self.gs.phase != Phase::Trade || self.gs.outcome.is_some() {
                        break;
                    }
                    let act = next_ai_action(&self.gs, diff, &mut st.budget);
                    match act {
                        Action::Buy(_) => bought += 1,
                        Action::Sell(_) => sold += 1,
                        _ => {}
                    }
                    if let Ok(evs) = self.gs.apply(act) {
                        all_evs.extend(evs);
                    } else {
                        let _ = self.gs.apply(Action::NextPhase).map(|e| all_evs.extend(e));
                        break;
                    }
                }
                st.status = if bought + sold > 0 {
                    format!(
                        "{}: sold {}, bought {}",
                        self.gs.players[seat].name, sold, bought
                    )
                } else {
                    format!("{} held goods", self.gs.players[seat].name)
                };
                wait = 0.16;
            }
            Phase::Conquer => {
                // Batch raises & moves until an Attack or End Turn is chosen.
                let mut raised = 0;
                let mut moved = 0;
                for _ in 0..20 {
                    if self.gs.current != seat || self.gs.round != round || self.gs.outcome.is_some() {
                        break;
                    }
                    let act = next_ai_action(&self.gs, diff, &mut st.budget);
                    match act {
                        Action::RaiseUnit { .. } => {
                            raised += 1;
                            if let Ok(evs) = self.gs.apply(act) {
                                all_evs.extend(evs);
                            }
                        }
                        Action::MoveUnit { .. } => {
                            moved += 1;
                            if let Ok(evs) = self.gs.apply(act) {
                                all_evs.extend(evs);
                            }
                        }
                        Action::Attack { from, to } => {
                            if let Ok(evs) = self.gs.apply(act) {
                                for e in &evs {
                                    if let SimEvent::Battle(b) = e {
                                        st.last_battle = Some(b.clone());
                                        st.status = if b.conquered {
                                            format!(
                                                "{} conquered {}!",
                                                self.gs.players[seat].name, ISLANDS[to].name
                                            )
                                        } else {
                                            format!(
                                                "{}: {} -> {}",
                                                self.gs.players[seat].name,
                                                ISLANDS[from].name,
                                                ISLANDS[to].name
                                            )
                                        };
                                    }
                                }
                                all_evs.extend(evs);
                            }
                            wait = 0.18;
                            break;
                        }
                        _ => {
                            if raised + moved > 0 && st.last_battle.is_none() {
                                st.status = format!(
                                    "{}: +{} units, {} moves",
                                    self.gs.players[seat].name, raised, moved
                                );
                            }
                            if let Ok(evs) = self.gs.apply(Action::NextPhase) {
                                all_evs.extend(evs);
                            }
                            wait = 0.08;
                            break;
                        }
                    }
                }
            }
        }

        let turn_ended = self.gs.outcome.is_some() || self.gs.current != seat || self.gs.round != round;
        if turn_ended {
            let elapsed_ms = ((miniquad::date::now() - st.wall_start) * 1000.0).round() as i64;
            self.debug_log(&format!(
                "{{\"ev\":\"ai_turn_end\",\"player\":{seat},\"round\":{round},\"elapsed_ms\":{elapsed_ms},\"skipped\":false}}"
            ));
        } else {
            st.step_wait = wait;
            self.ai_step = Some(st);
        }

        self.handle_sim_events(&all_evs);
        if turn_ended && self.gs.outcome.is_none() {
            let layout = self.current_layout();
            self.log_snapshot(&layout);
        }
    }

    fn flush_current_ai_turn(&mut self, skipped: bool) {
        let Some(mut st) = self.ai_step.take() else { return };
        let seat = st.seat;
        let round = st.round;
        let diff = match self.gs.players[seat].kind {
            PlayerKind::Ai(d) => d,
            _ => AiDifficulty::Normal,
        };
        let mut all_evs = Vec::new();
        let mut safety = 0usize;
        while self.gs.outcome.is_none()
            && self.gs.current == seat
            && self.gs.round == round
            && safety < 80
        {
            let act = next_ai_action(&self.gs, diff, &mut st.budget);
            match self.gs.apply(act) {
                Ok(evs) => all_evs.extend(evs),
                Err(_) => {
                    if let Ok(evs) = self.gs.apply(Action::NextPhase) {
                        all_evs.extend(evs);
                    } else {
                        break;
                    }
                }
            }
            safety += 1;
        }
        let elapsed_ms = ((miniquad::date::now() - st.wall_start) * 1000.0).round() as i64;
        self.debug_log(&format!(
            "{{\"ev\":\"ai_turn_end\",\"player\":{seat},\"round\":{round},\"elapsed_ms\":{elapsed_ms},\"skipped\":{skipped}}}"
        ));
        self.handle_sim_events(&all_evs);
        if self.gs.outcome.is_none() {
            let layout = self.current_layout();
            self.log_snapshot(&layout);
        }
    }

    /// Skip button / Space: finishes current AI turn (and any remaining AI seats until Human's turn) immediately!
    fn skip_all_ai_turns(&mut self) {
        self.audio.play(Sfx::Click);
        for _ in 0..4 {
            if self.gs.outcome.is_some() || (self.gs.current == 0 && !self.autoplay) {
                break;
            }
            if self.ai_step.is_none() {
                let now = miniquad::date::now();
                let seat = self.gs.current;
                let round = self.gs.round;
                self.debug_log(&format!(
                    "{{\"ev\":\"ai_turn_start\",\"player\":{seat},\"round\":{round}}}"
                ));
                self.ai_step = Some(AiStepState {
                    seat,
                    round,
                    wall_start: now,
                    step_wait: 0.0,
                    budget: AiTurnBudget::default(),
                    status: String::new(),
                    last_battle: None,
                });
            }
            self.flush_current_ai_turn(true);
            if self.autoplay {
                break;
            }
        }
    }

    fn process_debug_cmds(&mut self) {
        if !self.debug {
            return;
        }
        for (cmd, arg) in platform::take_debug_cmds() {
            match cmd {
                DBG_AUTOPLAY => self.autoplay = arg != 0,
                DBG_FAST_AI => self.fast_ai = arg != 0,
                DBG_PASSIVE_HUMAN => self.passive_human = arg != 0,
                DBG_SET_SEED => {
                    if arg >= 0 {
                        self.fixed_seed = Some(arg as u64);
                    } else {
                        self.fixed_seed = None;
                    }
                }
                _ => {}
            }
        }
    }

    fn process_a11y_actions(&mut self) {
        for (code, arg) in platform::take_actions() {
            self.audio.start();
            match code {
                ACT_START => {
                    if self.screen == Screen::Title {
                        self.start_match();
                    }
                }
                ACT_SET_AIS => {
                    self.ai_count = (arg as usize).clamp(1, 3);
                    self.audio.play(Sfx::Click);
                    self.log_state();
                }
                ACT_SET_DIFF => {
                    self.difficulty = if arg == 0 {
                        AiDifficulty::Easy
                    } else {
                        AiDifficulty::Normal
                    };
                    self.audio.play(Sfx::Click);
                    self.log_state();
                }
                ACT_MUTE => self.toggle_mute(),
                ACT_HELP => {
                    self.help_open = true;
                    self.audio.play(Sfx::Click);
                    self.pending_announce = Some("Rules and controls opened".into());
                    self.log_state();
                }
                ACT_CLOSE_HELP => {
                    self.help_open = false;
                    self.audio.play(Sfx::Click);
                    self.pending_announce = Some("Closed rules".into());
                    self.log_state();
                }
                ACT_NEXT_PHASE => {
                    if self.screen == Screen::Game && self.gs.current == 0 && !self.help_open {
                        self.battle = None;
                        self.apply_player_action(Action::NextPhase);
                    }
                }
                ACT_BUY => {
                    if let Some(g) = Good::from_idx(arg as usize) {
                        self.apply_player_action(Action::Buy(g));
                    }
                }
                ACT_SELL => {
                    if let Some(g) = Good::from_idx(arg as usize) {
                        self.apply_player_action(Action::Sell(g));
                    }
                }
                ACT_RAISE => {
                    if let Some(sel) = self.selected {
                        self.apply_player_action(Action::RaiseUnit { island: sel });
                    }
                }
                ACT_ISLAND => {
                    self.on_island_tap(arg as usize);
                }
                ACT_ATTACK_AGAIN => {
                    if let Some(b) = self.battle.take() {
                        if !b.res.conquered && self.gs.islands[b.res.from].units >= 2 {
                            self.apply_player_action(Action::Attack {
                                from: b.res.from,
                                to: b.res.to,
                            });
                        }
                    }
                }
                ACT_BATTLE_STOP => {
                    if let Some(b) = &mut self.battle {
                        if b.roll_t > 0.0 {
                            b.roll_t = 0.0;
                        } else if let Some(done) = self.battle.take() {
                            if done.res.conquered {
                                self.selected = Some(done.res.to);
                            }
                        }
                    }
                }
                ACT_SKIP_AI => {
                    self.skip_all_ai_turns();
                }
                ACT_PLAY_AGAIN => {
                    self.start_match();
                }
                ACT_TO_TITLE => {
                    self.screen = Screen::Title;
                    self.help_open = false;
                    self.battle = None;
                    self.ai_step = None;
                    self.pending_announce = Some("Saaristo title screen".into());
                    self.log_state();
                }
                _ => {}
            }
        }
    }

    fn handle_keyboard(&mut self) {
        if is_key_pressed(KeyCode::M) {
            self.toggle_mute();
            return;
        }
        if is_key_pressed(KeyCode::H) {
            self.help_open = !self.help_open;
            self.audio.play(Sfx::Click);
            self.log_state();
            return;
        }
        if self.help_open {
            if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
                self.help_open = false;
                self.audio.play(Sfx::Click);
                self.log_state();
            }
            return;
        }

        match self.screen {
            Screen::Title => {
                if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
                    self.start_match();
                } else if is_key_pressed(KeyCode::Key1) {
                    self.ai_count = 1;
                    self.log_state();
                } else if is_key_pressed(KeyCode::Key2) {
                    self.ai_count = 2;
                    self.log_state();
                } else if is_key_pressed(KeyCode::Key3) {
                    self.ai_count = 3;
                    self.log_state();
                }
            }
            Screen::Result => {
                if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
                    self.start_match();
                } else if is_key_pressed(KeyCode::Escape) {
                    self.screen = Screen::Title;
                    self.log_state();
                }
            }
            Screen::Game => {
                // Space skips dice animation or fast-forwards AI turn.
                if is_key_pressed(KeyCode::Space) {
                    if let Some(b) = &mut self.battle {
                        if b.roll_t > 0.0 {
                            b.roll_t = 0.0;
                            return;
                        }
                    }
                    if self.gs.current != 0 || self.autoplay {
                        self.skip_all_ai_turns();
                        return;
                    }
                }

                if is_key_pressed(KeyCode::Escape) {
                    if let Some(b) = self.battle.take() {
                        if b.res.conquered {
                            self.selected = Some(b.res.to);
                        }
                    } else {
                        self.selected = None;
                        self.cursor = None;
                    }
                    return;
                }

                if self.gs.current != 0 || self.autoplay {
                    return;
                }

                // Next phase shortcuts: N, or 1/2/3 to jump forward to Trade/Conquer/EndTurn.
                if is_key_pressed(KeyCode::N)
                    || (is_key_pressed(KeyCode::Key2) && self.gs.phase == Phase::Produce)
                    || (is_key_pressed(KeyCode::Key3) && self.gs.phase == Phase::Trade)
                    || (is_key_pressed(KeyCode::Key1) && self.gs.phase == Phase::Conquer)
                {
                    self.battle = None;
                    self.apply_player_action(Action::NextPhase);
                    return;
                }

                if is_key_pressed(KeyCode::R) || is_key_pressed(KeyCode::B) {
                    if let Some(sel) = self.selected {
                        self.apply_player_action(Action::RaiseUnit { island: sel });
                    }
                    return;
                }

                // Arrow keys move island cursor across the 4x4 archipelago grid.
                let mut step: Option<(i32, i32)> = None;
                if is_key_pressed(KeyCode::Right) {
                    step = Some((1, 0));
                } else if is_key_pressed(KeyCode::Left) {
                    step = Some((-1, 0));
                } else if is_key_pressed(KeyCode::Down) {
                    step = Some((0, 1));
                } else if is_key_pressed(KeyCode::Up) {
                    step = Some((0, -1));
                }
                if let Some((dx, dy)) = step {
                    let cur = self.cursor.or(self.selected).unwrap_or(8);
                    let col = (cur % 4) as i32;
                    let row = (cur / 4) as i32;
                    let ncol = (col + dx).rem_euclid(4);
                    let nrow = (row + dy).rem_euclid(4);
                    self.cursor = Some((nrow * 4 + ncol) as usize);
                }

                if is_key_pressed(KeyCode::Enter) {
                    if let Some(b) = &self.battle {
                        if b.roll_t <= 0.0 {
                            let res = self.battle.take().unwrap().res;
                            if !res.conquered && self.gs.islands[res.from].units >= 2 {
                                self.apply_player_action(Action::Attack {
                                    from: res.from,
                                    to: res.to,
                                });
                            } else if res.conquered {
                                self.selected = Some(res.to);
                            }
                            return;
                        }
                    }
                    let target = self.cursor.or(self.selected).unwrap_or(8);
                    self.cursor = Some(target);
                    self.on_island_tap(target);
                }
            }
        }
    }

    fn update_pointer(&mut self) {
        let dpi = self.ui.dpi;
        let mut col = InputCollector::default();
        macroquad::input::utils::repeat_all_miniquad_input(&mut col, self.input_sub);
        if !col.touches.is_empty() {
            self.touch_mode = true;
        } else if col.mouse && self.ui_touch.is_none() {
            self.touch_mode = false;
        }

        if !self.touch_mode {
            self.ui_touch = None;
            let (mx, my) = mouse_position();
            let pressed = is_mouse_button_pressed(MouseButton::Left);
            let released = is_mouse_button_released(MouseButton::Left);
            if pressed {
                self.press_at = Some(vec2(mx, my));
                self.audio.start();
            }
            self.ui.p = ui::Pointer {
                pos: vec2(mx, my),
                down: is_mouse_button_down(MouseButton::Left),
                pressed,
                released,
                press_at: self.press_at,
                consumed: false,
            };
            return;
        }

        use miniquad::TouchPhase as Ph;
        let mut pressed = false;
        let mut released = false;
        let mut pos = if self.ui_touch.is_some() {
            self.touch_pos
        } else {
            vec2(-1000.0, -1000.0)
        };
        for (phase, id, x, y) in col.touches {
            let p = vec2(x, y) / dpi;
            match phase {
                Ph::Started => {
                    if self.ui_touch.is_none() {
                        self.ui_touch = Some(id);
                        self.press_at = Some(p);
                        pressed = true;
                        pos = p;
                        self.audio.start();
                    }
                }
                Ph::Moved => {
                    if self.ui_touch == Some(id) {
                        pos = p;
                    }
                }
                Ph::Ended | Ph::Cancelled => {
                    if self.ui_touch == Some(id) {
                        self.ui_touch = None;
                        released = true;
                        pos = p;
                        if phase == Ph::Cancelled {
                            self.press_at = None;
                        }
                    }
                }
            }
        }
        self.touch_pos = pos;
        self.ui.p = ui::Pointer {
            pos,
            down: self.ui_touch.is_some(),
            pressed,
            released,
            press_at: self.press_at,
            consumed: false,
        };
    }

    fn focused_control_id(&self) -> Option<String> {
        let (code, arg) = platform::focused()?;
        let id = match code {
            ACT_START => "start".into(),
            ACT_SET_AIS => format!("ais_{arg}"),
            ACT_SET_DIFF => format!("diff_{arg}"),
            ACT_MUTE => "mute".into(),
            ACT_HELP => "help".into(),
            ACT_CLOSE_HELP => "close_help".into(),
            ACT_NEXT_PHASE => "next_phase".into(),
            ACT_BUY => format!("buy_{arg}"),
            ACT_SELL => format!("sell_{arg}"),
            ACT_RAISE => "raise_unit".into(),
            ACT_ISLAND => format!("island_{arg}"),
            ACT_ATTACK_AGAIN => "attack_again".into(),
            ACT_BATTLE_STOP => "battle_stop".into(),
            ACT_SKIP_AI => "skip_ai".into(),
            ACT_PLAY_AGAIN => "play_again".into(),
            ACT_TO_TITLE => "to_title".into(),
            _ => return None,
        };
        Some(id)
    }

    fn draw_title(&mut self) {
        let sw = screen_width();
        let sh = screen_height();
        let layout = Layout::full_bleed(sw, sh);
        let st = MapDrawState {
            gs: &self.gs,
            selected: None,
            cursor: None,
            focused_island: None,
            popups: &[],
            highlight: None,
            time: self.time,
        };
        draw_map(&mut self.ui, &layout, &st);
        // Clear map island targets so only title controls are active on Title screen.
        self.ui.buttons.clear();

        // Dim backdrop softly so the card stands out crisply in both light and dark modes.
        let veil = if self.ui.theme.dark {
            Color::new(0.02, 0.05, 0.10, 0.54)
        } else {
            Color::new(0.06, 0.16, 0.28, 0.26)
        };
        draw_rectangle(0.0, 0.0, sw, sh, veil);

        let short = sh < 460.0;
        let desk = self.is_desktop_wide();
        let cw = if short {
            (sw - 32.0).min(520.0)
        } else if desk {
            (sw - 28.0).min(468.0)
        } else {
            (sw - 28.0).min(410.0)
        };
        let has_best = self.best.wins > 0;
        let ch: f32 = (if short {
            if has_best { 306.0f32 } else { 286.0f32 }
        } else if desk {
            if has_best { 426.0f32 } else { 394.0f32 }
        } else if has_best {
            390.0f32
        } else {
            362.0f32
        })
        .min(sh - 34.0);
        let cx = ((sw - cw) * 0.5).round();
        let cy = ((sh - ch) * 0.5 - if short { 4.0 } else { 8.0 }).max(8.0).round();
        let card = Rect::new(cx, cy, cw, ch);
        self.ui.panel(card);

        let pad = if short { 16.0 } else if desk { 22.0 } else { 20.0 };
        let ix = card.x + pad;
        let iw = card.w - pad * 2.0;
        let mut y = card.y + if short { 24.0 } else if desk { 34.0 } else { 32.0 };

        // Title + PREVIEW pill
        let title_sz = if short { 26.0 } else { 32.0 };
        let pill_sz = if desk { 16.0 } else { 11.5 };
        let tw = self.ui.text_size("SAARISTO", title_sz).x;
        let pw = self.ui.text_size("PREVIEW", pill_sz).x + pill_sz * 1.3;
        let total_tw = tw + 10.0 + pw;
        let tx = card.x + (card.w - total_tw) * 0.5;
        self.ui.text("SAARISTO", tx, y, title_sz, self.ui.theme.ink, Align::Left);
        self.ui.pill("PREVIEW", tx + tw + 10.0, y, pill_sz, Align::Left);
        y += if short { 22.0 } else if desk { 30.0 } else { 28.0 };

        self.ui.text_fit(
            "Risk meets M.U.L.E. in the Finnish archipelago",
            card.x + card.w * 0.5,
            y,
            if short { 13.5 } else if desk { 18.0 } else { 15.0 },
            iw,
            self.ui.theme.ink_dim,
            Align::Center,
        );
        y += if short { 22.0 } else if desk { 32.0 } else { 30.0 };

        // Opponents selector (1 AI / 2 AI / 3 AI) — all >= 44 px tall!
        let lbl_sz = if desk { 18.0 } else { 13.5 };
        let lbl_step = if desk { 16.0 } else { 12.0 };
        self.ui.text("Opponents", ix, y, lbl_sz, self.ui.theme.ink_dim, Align::Left);
        y += lbl_step;
        let gap = 8.0;
        let bw3 = ((iw - gap * 2.0) / 3.0).floor();
        let bh = 44.0;
        for (i, cnt) in [1usize, 2, 3].into_iter().enumerate() {
            let r = Rect::new(ix + i as f32 * (bw3 + gap), y, bw3, bh);
            let label = format!("{cnt} AI");
            if self.ui.button_toggle(&format!("ais_{cnt}"), r, &label, self.ai_count == cnt) {
                self.ai_count = cnt;
                self.audio.play(Sfx::Click);
                self.log_state();
            }
        }
        y += bh + if short { 10.0 } else if desk { 18.0 } else { 16.0 };

        // Difficulty selector (Easy / Normal) — >= 44 px tall!
        self.ui.text("AI Difficulty", ix, y, lbl_sz, self.ui.theme.ink_dim, Align::Left);
        y += lbl_step;
        let bw2 = ((iw - gap) * 0.5).floor();
        let diffs = [
            (0, AiDifficulty::Easy, "Easy"),
            (1, AiDifficulty::Normal, "Normal"),
        ];
        for (i, (arg, d, label)) in diffs.into_iter().enumerate() {
            let r = Rect::new(ix + i as f32 * (bw2 + gap), y, bw2, bh);
            if self.ui.button_toggle(&format!("diff_{arg}"), r, label, self.difficulty == d) {
                self.difficulty = d;
                self.audio.play(Sfx::Click);
                self.log_state();
            }
        }
        y += bh + if short { 12.0 } else { 18.0 };

        // Start Match + Rules + Sound row(s)
        if short {
            let mute_w = 46.0;
            let help_w = 88.0;
            let start_w = (iw - mute_w - help_w - gap * 2.0).max(120.0);
            let sr = Rect::new(ix, y, start_w, 46.0);
            let hr = Rect::new(sr.right() + gap, y, help_w, 46.0);
            let mr = Rect::new(hr.right() + gap, y, mute_w, 46.0);
            if self.ui.button_primary("start", sr, "Start Match", true) {
                self.start_match();
            }
            if self.ui.button("help", hr, "Rules", true) {
                self.help_open = true;
                self.audio.play(Sfx::Click);
                self.log_state();
            }
            let muted = self.audio.muted;
            if self.ui.button_raw("mute", mr, true, muted, false) {
                self.toggle_mute();
            }
            draw_speaker_icon(mr, self.ui.theme.ink, muted, self.ui.theme.red);
            y += 56.0;
        } else {
            let sr = Rect::new(ix, y, iw, 48.0);
            if self.ui.button_primary("start", sr, "Start Match", true) {
                self.start_match();
            }
            y += 48.0 + 10.0;
            let mute_w = 48.0;
            let hr = Rect::new(ix, y, iw - mute_w - gap, 44.0);
            let mr = Rect::new(hr.right() + gap, y, mute_w, 44.0);
            if self.ui.button("help", hr, "How to Play", true) {
                self.help_open = true;
                self.audio.play(Sfx::Click);
                self.log_state();
            }
            let muted = self.audio.muted;
            if self.ui.button_raw("mute", mr, true, muted, false) {
                self.toggle_mute();
            }
            draw_speaker_icon(mr, self.ui.theme.ink, muted, self.ui.theme.red);
            y += 56.0;
        }

        if has_best {
            let rec = if self.best.best_rounds > 0 {
                format!(
                    "Best: {}m wealth · fastest dom R{} · {} wins",
                    self.best.best_wealth, self.best.best_rounds, self.best.wins
                )
            } else {
                format!(
                    "Best: {}m wealth · {} wins",
                    self.best.best_wealth, self.best.wins
                )
            };
            self.ui.text_fit(
                &rec,
                card.x + card.w * 0.5,
                y.min(card.bottom() - if desk { 16.0 } else { 12.0 }),
                if desk { 16.0 } else { 12.5 },
                iw,
                self.ui.theme.gold,
                Align::Center,
            );
        }

        // Bottom-left version badge ("v0.1.0 · <sha>")
        let ver_sz = if desk { 16.0 } else { 12.5 };
        let ver_h = if desk { 24.0 } else { 20.0 };
        let ver = format!("v{VERSION} · {GIT_SHA}");
        let vw = self.ui.text_size(&ver, ver_sz).x + 14.0;
        let vx = 10.0;
        let vy = sh - 24.0;
        draw_rectangle(vx - 4.0, vy - ver_h * 0.5, vw, ver_h, self.ui.theme.panel);
        self.ui.text(&ver, vx + 3.0, vy, ver_sz, self.ui.theme.ink_dim, Align::Left);
    }

    fn poll_map_tap(&mut self) {
        if self.screen != Screen::Game || self.help_open || !self.ui.p.released || self.ui.p.consumed {
            return;
        }
        let layout = self.current_layout();
        if !layout.map_rect.contains(self.ui.p.pos) {
            return;
        }
        let Some(start_pos) = self.ui.p.press_at else { return };
        if !layout.map_rect.contains(start_pos) {
            return;
        }
        let mut best: Option<(usize, f32)> = None;
        for id in 0..ISLAND_COUNT {
            let hr = layout.island_hit_rect(id);
            if hr.contains(self.ui.p.pos) && hr.contains(start_pos) {
                let d = layout.island_pos(id).distance(self.ui.p.pos);
                if best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((id, d));
                }
            }
        }
        if let Some((id, _)) = best {
            self.ui.p.consumed = true;
            self.on_island_tap(id);
        }
    }

    fn draw_game(&mut self) {
        let layout = self.current_layout();
        let focused_id = self.focused_control_id();
        let focused_island = focused_id
            .as_deref()
            .and_then(|s| s.strip_prefix("island_"))
            .and_then(|n| n.parse::<usize>().ok());

        // 1. Sea & archipelago map (strictly inside `layout.map_rect`)
        {
            let st = MapDrawState {
                gs: &self.gs,
                selected: self.selected,
                cursor: self.cursor,
                focused_island,
                popups: &self.popups,
                highlight: self.highlight.as_ref(),
                time: self.time,
            };
            draw_map(&mut self.ui, &layout, &st);
        }

        // 2. Top HUD bar (`layout.top_rect`)
        self.draw_top_bar(&layout);

        // 3. Dock panel (`layout.dock_rect` — right side on landscape/desktop, bottom on portrait)
        self.draw_dock(&layout);
    }

    fn draw_top_bar(&mut self, layout: &Layout) {
        let tr = layout.top_rect;
        let theme = self.ui.theme;
        draw_rectangle(tr.x, tr.y, tr.w, tr.h, theme.panel);
        draw_line(tr.x, tr.bottom(), tr.right(), tr.bottom(), 1.5, theme.border);

        let btn_s = 44.0;
        let mute_r = Rect::new(tr.right() - btn_s - 6.0, tr.y + 3.0, btn_s, btn_s);
        let help_r = Rect::new(mute_r.x - btn_s - 6.0, tr.y + 3.0, btn_s, btn_s);

        if self.ui.button("help", help_r, "?", true) {
            self.help_open = !self.help_open;
            self.audio.play(Sfx::Click);
            self.log_state();
        }
        let muted = self.audio.muted;
        if self.ui.button_raw("mute", mute_r, true, muted, false) {
            self.toggle_mute();
        }
        draw_speaker_icon(mute_r, theme.ink, muted, theme.red);

        let cur = self.gs.current_player();
        let turn_str = if self.gs.current == 0 {
            format!(
                "R{}/{} · {}",
                self.gs.round,
                self.gs.max_rounds,
                self.gs.phase.name().to_uppercase()
            )
        } else {
            format!(
                "R{}/{} · [{}] {}'s Turn",
                self.gs.round, self.gs.max_rounds, cur.badge, cur.name
            )
        };
        let turn_col = if self.gs.current == 0 {
            theme.accent
        } else {
            theme.player_color(Some(cur.id))
        };

        let me = &self.gs.players[0];
        let my_isl = self.gs.owned_count(0);
        let dom = GameState::domination_target();
        let my_wealth = self.gs.wealth(0);

        if tr.w < 620.0 {
            // Two-row portrait header: Row 1 = Round/Phase + [?] [Sound], Row 2 = Stockpile & Islands.
            let avail_w = (help_r.x - 14.0).max(80.0);
            self.ui.text_fit(&turn_str, 10.0, tr.y + 24.0, 16.5, avail_w, turn_col, Align::Left);

            let row2_y = tr.y + 60.0;
            let res_line = format!(
                "{}m  |  Tar {} · Fish {} · Timber {}  |  Isl {}/{}",
                me.marks, me.goods[0], me.goods[1], me.goods[2], my_isl, dom
            );
            self.ui.text_fit(
                &res_line,
                10.0,
                row2_y,
                13.5,
                tr.w - 20.0,
                theme.ink,
                Align::Left,
            );
        } else {
            // Wide single-row header
            let desk = self.is_desktop_wide();
            let cy = tr.y + tr.h * 0.5;
            let turn_sz = if desk { 20.0 } else { 17.0 };
            self.ui.text(&turn_str, 14.0, cy, turn_sz, turn_col, Align::Left);

            let res_x = if desk { 268.0 } else { 248.0f32.min(tr.w * 0.28) };
            let avail_w = (help_r.x - res_x - 12.0).max(120.0);
            let res_line = format!(
                "Marks: {}m   Tar: {}   Fish: {}   Timber: {}   Islands: {}/{}   Wealth: {}m",
                me.marks, me.goods[0], me.goods[1], me.goods[2], my_isl, dom, my_wealth
            );
            let stats_sz = if desk { 18.0 } else { 14.5 };
            self.ui.text_fit(&res_line, res_x, cy, stats_sz, avail_w, theme.ink, Align::Left);
        }
    }

    fn draw_dock(&mut self, layout: &Layout) {
        let dr = layout.dock_rect;
        let theme = self.ui.theme;
        draw_rectangle(dr.x, dr.y, dr.w, dr.h, theme.panel);
        if layout.side_dock {
            draw_line(dr.x, dr.y, dr.x, dr.bottom(), 1.5, theme.border);
        } else {
            draw_line(dr.x, dr.y, dr.right(), dr.y, 1.5, theme.border);
        }

        if self.gs.current != 0 || self.autoplay {
            self.draw_dock_ai(dr);
            return;
        }

        if self.battle.is_some() {
            self.draw_dock_battle(dr);
            return;
        }

        match self.gs.phase {
            Phase::Produce => self.draw_dock_produce(dr),
            Phase::Trade => self.draw_dock_trade(dr, layout.side_dock),
            Phase::Conquer => self.draw_dock_conquer(dr, layout.side_dock),
        }
    }

    /// Compact live faction standings panel shown in tall side docks so desktop space is informative.
    fn draw_standings_box(&self, ix: f32, top_y: f32, iw: f32, bottom_limit: f32) {
        let wide = iw >= 360.0;
        let row_h = if wide { 32.0 } else { 26.0 };
        let row_step = if wide { 37.0 } else { 30.0 };
        let hdr_off = if wide { 26.0 } else { 22.0 };
        let rows = self.gs.players.len() as f32;
        let needed = hdr_off + rows * row_step;
        if bottom_limit - top_y < needed + 8.0 {
            return;
        }
        let theme = self.ui.theme;
        let hdr_sz = if wide { 18.0 } else { 12.5 };
        let row_sz = if wide { 18.0 } else { 13.0 };
        self.ui.text("ARCHIPELAGO STANDINGS", ix, top_y + 10.0, hdr_sz, theme.ink_dim, Align::Left);
        let mut order: Vec<u8> = self.gs.players.iter().map(|p| p.id).collect();
        order.sort_by_key(|&a| std::cmp::Reverse(self.gs.wealth(a)));
        let mut y = top_y + hdr_off;
        for pid in order {
            let p = &self.gs.players[pid as usize];
            let rr = Rect::new(ix, y, iw, row_h);
            self.ui.card(rr);
            draw_rectangle(rr.x, rr.y, 5.0, rr.h, theme.player_color(Some(pid)));
            let left = format!("[{}] {}", p.badge, p.name);
            let right = if p.eliminated {
                "Eliminated".to_string()
            } else {
                format!(
                    "{} isl · {}u · {}m",
                    self.gs.owned_count(pid),
                    self.gs.total_units(pid),
                    self.gs.wealth(pid)
                )
            };
            self.ui.text(&left, rr.x + 12.0, rr.y + rr.h * 0.5, row_sz, theme.ink, Align::Left);
            let lw = self.ui.text_size(&left, row_sz).x;
            self.ui.text_fit(
                &right,
                rr.right() - 10.0,
                rr.y + rr.h * 0.5,
                row_sz,
                (rr.w - lw - 28.0).max(80.0),
                if p.eliminated { theme.ink_dim } else { theme.ink },
                Align::Right,
            );
            y += row_step;
        }
    }

    fn draw_dock_ai(&mut self, dr: Rect) {
        let theme = self.ui.theme;
        let desk = self.is_desktop_wide() && dr.w >= 380.0;
        let pad = if desk { 14.0 } else { 12.0 };
        let ix = dr.x + pad;
        let iw = dr.w - pad * 2.0;

        let cur = self.gs.current_player();
        let col = theme.player_color(Some(cur.id));
        self.ui.text_fit(
            &format!("[{}] {} is playing ({})", cur.badge, cur.name, self.gs.phase.name()),
            ix,
            dr.y + 22.0,
            if desk { 20.0 } else { 16.0 },
            iw,
            col,
            Align::Left,
        );

        let status = self
            .ai_step
            .as_ref()
            .map(|s| s.status.as_str())
            .unwrap_or("Planning moves...");
        self.ui.text_fit(status, ix, dr.y + 50.0, if desk { 18.0 } else { 14.0 }, iw, theme.ink, Align::Left);

        let mut after_y = dr.y + 70.0;
        if let Some(b) = self.ai_step.as_ref().and_then(|s| s.last_battle.as_ref()) {
            let sum = format!(
                "Battle: {} vs {} -> att -{}, def -{}",
                ISLANDS[b.from].name, ISLANDS[b.to].name, b.att_loss, b.def_loss
            );
            self.ui.text_fit(&sum, ix, dr.y + 76.0, if desk { 18.0 } else { 13.5 }, iw, theme.ink_dim, Align::Left);
            after_y = dr.y + 98.0;
        }

        let skip_r = Rect::new(ix, dr.bottom() - 48.0 - 10.0, iw, 48.0);
        self.draw_standings_box(ix, after_y + 10.0, iw, skip_r.y - 10.0);
        if self.ui.button_primary("skip_ai", skip_r, "Skip AI (Space)", true) {
            self.skip_all_ai_turns();
        }
    }

    fn draw_dock_battle(&mut self, dr: Rect) {
        let Some(b_state) = &self.battle else { return };
        let res = b_state.res.clone();
        let rolling = b_state.roll_t > 0.0;
        let theme = self.ui.theme;
        let desk = self.is_desktop_wide() && dr.w >= 380.0;

        let pad = if desk { 14.0 } else { 12.0 };
        let ix = dr.x + pad;
        let iw = dr.w - pad * 2.0;

        let def_name = match res.defender {
            Some(d) => self.gs.players[d as usize].name.as_str(),
            None => "Neutral",
        };
        let header = if rolling {
            format!(
                "Battle: {} vs {} ({})",
                ISLANDS[res.from].name, ISLANDS[res.to].name, def_name
            )
        } else if res.conquered {
            format!("CONQUERED {}!", ISLANDS[res.to].name)
        } else {
            format!(
                "{} (You·{}) vs {} ({}·{})",
                ISLANDS[res.from].name,
                res.att_remaining,
                ISLANDS[res.to].name,
                def_name,
                res.def_remaining
            )
        };
        let h_col = if !rolling && res.conquered {
            theme.green
        } else {
            theme.ink
        };
        self.ui.text_fit(
            &header,
            ix,
            dr.y + if desk { 22.0 } else { 19.0 },
            if desk { 20.0 } else { 16.0 },
            iw,
            h_col,
            Align::Left,
        );

        // Cohesive bounded dice arena card so ATK/DEF labels, dice, and status stay tightly grouped on all screens.
        let btn_y = dr.bottom() - 46.0 - 10.0;
        let arena_top = dr.y + if desk { 40.0 } else { 33.0 };
        let arena_h = if desk {
            (btn_y - arena_top - 12.0).clamp(128.0, 140.0)
        } else {
            (btn_y - arena_top - 8.0).clamp(96.0, 124.0)
        };
        let arena_r = Rect::new(ix, arena_top, iw, arena_h);
        self.ui.card(arena_r);

        let pad_in = if desk { 12.0 } else { 10.0 };
        let ax = arena_r.x + pad_in;
        let aw = arena_r.w - pad_in * 2.0;
        let die_s = if desk {
            42.0f32.min((aw - 48.0) / 5.2)
        } else {
            ((arena_h - 60.0) * 0.92).clamp(32.0, 40.0).min((aw - 48.0) / 5.2)
        };
        let die_y = (arena_top + if desk { 28.0 } else { 21.0 }).round();

        let att_fill = theme.player_color(Some(res.attacker));
        let def_fill = theme.player_color(res.defender);
        let white = Color::new(1.0, 1.0, 1.0, 1.0);

        // Animate rolling pips deterministically from `self.time` until settled.
        let tick = (self.time * 24.0) as u8;
        let def_n = res.def_dice.len();
        let gap = 7.0;

        let cap_sz = if desk { 18.0 } else { 12.0 };
        let cap_y = arena_top + if desk { 14.0 } else { 11.0 };
        self.ui.text("ATK", ax, cap_y, cap_sz, theme.ink_dim, Align::Left);
        self.ui.text("DEF", ax + aw, cap_y, cap_sz, theme.ink_dim, Align::Right);

        for (i, &val) in res.att_dice.iter().enumerate() {
            let shown = if rolling { ((tick.wrapping_add(i as u8 * 2)) % 6) + 1 } else { val };
            let r = Rect::new(ax + i as f32 * (die_s + gap), die_y, die_s, die_s);
            draw_die(r, shown, att_fill, white, white);
        }

        for (i, &val) in res.def_dice.iter().enumerate() {
            let shown = if rolling { ((tick.wrapping_add(i as u8 * 3 + 1)) % 6) + 1 } else { val };
            let rx = ax + aw - (def_n - i) as f32 * die_s - (def_n - 1 - i) as f32 * gap;
            let r = Rect::new(rx, die_y, die_s, die_s);
            draw_die(r, shown, def_fill, white, white);
        }

        let can_again = !res.conquered && self.gs.islands[res.from].units >= 2;
        let (summary, sub_note) = if rolling {
            (
                "Rolling dice... tap dock to reveal".to_string(),
                "Battle stays open until Stop / Continue",
            )
        } else if res.conquered {
            (
                format!("You: -{}   |   Defender: -{}", res.att_loss, res.def_loss),
                "Island captured · tap Continue below",
            )
        } else if can_again {
            (
                format!("You: -{}   |   Defender: -{}", res.att_loss, res.def_loss),
                "Choose Stop or Attack Again below",
            )
        } else {
            (
                format!("You: -{}   |   Defender: -{}", res.att_loss, res.def_loss),
                "1 unit left on origin · tap Continue",
            )
        };
        let sum_y = (die_y + die_s + if desk { 20.0 } else { 14.0 }).min(arena_r.bottom() - if desk { 30.0 } else { 22.0 });
        self.ui.text_fit(
            &summary,
            dr.x + dr.w * 0.5,
            sum_y,
            if desk { 18.0 } else { 13.5 },
            aw,
            theme.ink,
            Align::Center,
        );
        self.ui.text_fit(
            sub_note,
            dr.x + dr.w * 0.5,
            (sum_y + if desk { 22.0 } else { 16.0 }).min(arena_r.bottom() - if desk { 10.0 } else { 7.0 }),
            if desk { 18.0 } else { 12.0 },
            aw,
            theme.ink_dim,
            Align::Center,
        );

        self.draw_standings_box(ix, arena_r.bottom() + 16.0, iw, btn_y - 10.0);

        // Action buttons: while rolling, tapping "Skip Roll" OR anywhere on the battle dock skips the roll
        // and reveals the settled result without closing the battle.
        if rolling {
            let sr = Rect::new(ix, btn_y, iw, 46.0);
            let skip_clicked = self.ui.button("battle_stop", sr, "Skip Roll", true);
            if self.ui.p.pressed && dr.contains(self.ui.p.pos) {
                self.ui.p.consumed = true;
            }
            let dock_tapped = self.ui.p.released
                && dr.contains(self.ui.p.pos)
                && self.ui.p.press_at.is_some_and(|s| dr.contains(s));
            if skip_clicked || dock_tapped {
                self.audio.play(Sfx::Click);
                if let Some(b) = &mut self.battle {
                    b.roll_t = 0.0;
                }
            }
        } else if can_again {
            let bw = ((iw - 10.0) * 0.5).floor();
            let stop_r = Rect::new(ix, btn_y, bw, 46.0);
            let again_r = Rect::new(stop_r.right() + 10.0, btn_y, iw - bw - 10.0, 46.0);
            if self.ui.button("battle_stop", stop_r, "Stop", true) {
                self.battle = None;
            }
            if self.ui.button_primary("attack_again", again_r, "Attack Again", true) {
                self.battle = None;
                self.apply_player_action(Action::Attack {
                    from: res.from,
                    to: res.to,
                });
            }
        } else {
            let done_r = Rect::new(ix, btn_y, iw, 46.0);
            if self.ui.button_primary("battle_stop", done_r, "Continue", true) {
                let conquered_to = res.conquered.then_some(res.to);
                self.battle = None;
                if let Some(cid) = conquered_to {
                    self.selected = Some(cid);
                }
            }
        }
    }

    fn draw_dock_produce(&mut self, dr: Rect) {
        let theme = self.ui.theme;
        let desk = self.is_desktop_wide() && dr.w >= 380.0;
        let pad = if desk { 14.0 } else { 12.0 };
        let ix = dr.x + pad;
        let iw = dr.w - pad * 2.0;

        // Calculate total yields for player 0 so Produce screen communicates clearly.
        let mut yields = [0i32; 3];
        for (idx, ist) in self.gs.islands.iter().enumerate() {
            if ist.owner == Some(0) {
                yields[ISLANDS[idx].good.idx()] += ISLANDS[idx].size as i32;
            }
        }
        self.ui.text_fit(
            &format!(
                "Harvested: +{} Tar, +{} Fish, +{} Timber",
                yields[0], yields[1], yields[2]
            ),
            ix,
            dr.y + if desk { 21.0 } else { 19.0 },
            if desk { 18.0 } else { 15.5 },
            iw,
            theme.ink,
            Align::Left,
        );

        let sub = if let Some(sel) = self.selected {
            let def = ISLANDS[sel];
            let ist = self.gs.islands[sel];
            let who = ist
                .owner
                .map(|o| self.gs.players[o as usize].name.as_str())
                .unwrap_or("Neutral");
            format!(
                "{}: {} +{} · {} ({} units)",
                def.name,
                def.good.name(),
                def.size,
                who,
                ist.units
            )
        } else if self.gs.round == 1 {
            "First-turn tip: Tap Next: Trade to buy missing goods for units.".to_string()
        } else {
            "Tap any island to inspect, or proceed to the market.".to_string()
        };
        let after_tip = self.ui.text_wrap(
            &sub,
            ix,
            dr.y + if desk { 45.0 } else { 40.0 },
            if desk { 18.0 } else { 13.5 },
            iw,
            if desk { 21.0 } else { 17.0 },
            2,
            theme.ink_dim,
        );

        let next_r = Rect::new(ix, dr.bottom() - 48.0 - 10.0, iw, 48.0);

        // Resource harvest & stockpile summary cards fill the Produce dock cleanly on phones & desktop.
        let cards_top = (after_tip + if desk { 6.0 } else { 2.0 }).max(dr.y + if desk { 72.0 } else { 62.0 });
        let cards_h = (next_r.y - cards_top - 10.0).min(if desk { 64.0 } else { 56.0 });
        if cards_h >= 40.0 {
            let cgap = 8.0;
            let cw = ((iw - cgap * 2.0) / 3.0).floor();
            let card_sz = if desk { 18.0 } else { 12.5 };
            for (i, g) in Good::ALL.into_iter().enumerate() {
                let cr = Rect::new(ix + i as f32 * (cw + cgap), cards_top, cw, cards_h);
                self.ui.card(cr);
                let top_cy = cr.y + cards_h * 0.34;
                let bot_cy = cr.y + cards_h * 0.72;
                draw_good_icon(g, cr.x + 12.0, top_cy, if desk { 6.8 } else { 6.0 }, theme.dark);
                self.ui.text_fit(
                    &format!("{} +{}", g.name(), yields[i]),
                    cr.x + 24.0,
                    top_cy,
                    card_sz,
                    (cw - 28.0).max(32.0),
                    if yields[i] > 0 { theme.green } else { theme.ink_dim },
                    Align::Left,
                );
                self.ui.text_fit(
                    &format!("Stock: {}", self.gs.players[0].goods[i]),
                    cr.x + 10.0,
                    bot_cy,
                    card_sz,
                    (cw - 16.0).max(36.0),
                    theme.ink,
                    Align::Left,
                );
            }
            self.draw_standings_box(ix, cards_top + cards_h + 18.0, iw, next_r.y - 10.0);
        }

        if self.ui.button_primary("next_phase", next_r, self.gs.phase.next_label(), true) {
            self.apply_player_action(Action::NextPhase);
        }
    }

    fn draw_dock_trade(&mut self, dr: Rect, side_dock: bool) {
        let theme = self.ui.theme;
        let desk = side_dock && self.is_desktop_wide() && dr.w >= 380.0;
        let pad = if desk { 14.0 } else { 10.0 };
        let iw = if side_dock {
            dr.w - pad * 2.0
        } else {
            // Keep wide bottom docks (e.g. tablet 820) compact instead of leaving a wide gap.
            (dr.w - pad * 2.0).min(480.0)
        };
        let ix = (dr.x + (dr.w - iw) * 0.5).round();

        let hdr = if self.gs.round == 1 {
            "Market · 1 Unit needs 1 Tar + 1 Fish + 1 Timber"
        } else {
            "Shared Market · Buy (+) raises price, Sell (-) lowers"
        };
        self.ui.text_fit(
            hdr,
            ix,
            dr.y + if desk { 19.0 } else { 16.0 },
            if desk { 18.0 } else { 13.5 },
            iw,
            theme.ink_dim,
            Align::Left,
        );

        let next_h = 46.0;
        let next_y = dr.bottom() - next_h - 8.0;
        let rows_top = dr.y + if desk { 36.0 } else { 28.0 };
        let avail_h = (next_y - rows_top - 8.0).max(132.0);
        let row_gap = if side_dock { 8.0 } else { 5.0 };
        let row_h = ((avail_h - row_gap * 2.0) / 3.0).floor().clamp(44.0, 56.0);

        let btn_w = if iw < 290.0 {
            66.0
        } else if !side_dock && iw >= 420.0 {
            94.0
        } else if desk {
            88.0
        } else {
            78.0
        };

        for (i, g) in Good::ALL.into_iter().enumerate() {
            let ry = rows_top + i as f32 * (row_h + row_gap);
            let buy_p = self.gs.market.buy_price(g);
            let sell_p = self.gs.market.sell_price(g);
            let qty = self.gs.players[0].goods[g.idx()];
            let marks = self.gs.players[0].marks;
            let trend = self.gs.market.trend(g);

            let buy_r = Rect::new(ix + iw - btn_w, ry, btn_w, row_h);
            let sell_r = Rect::new(buy_r.x - btn_w - 6.0, ry, btn_w, row_h);

            let cy = ry + row_h * 0.5;
            draw_good_icon(g, ix + 8.0, cy, 7.0, theme.dark);
            draw_trend_arrow(trend, ix + 24.0, cy, 5.5, &theme);

            let info_w = (sell_r.x - (ix + 34.0) - 6.0).max(50.0);
            let info = format!("{} ({qty})", g.name());
            self.ui.text_fit(
                &info,
                ix + 34.0,
                cy,
                if desk { 18.0 } else { 15.0 },
                info_w,
                theme.ink,
                Align::Left,
            );

            let sell_lbl = format!("- +{sell_p}m");
            if self.ui.button(&format!("sell_{i}"), sell_r, &sell_lbl, qty > 0) {
                self.apply_player_action(Action::Sell(g));
            }
            let buy_lbl = format!("+ -{buy_p}m");
            if self.ui.button(&format!("buy_{i}"), buy_r, &buy_lbl, marks >= buy_p) {
                self.apply_player_action(Action::Buy(g));
            }
        }

        let rows_bottom = rows_top + 3.0 * row_h + 2.0 * row_gap;
        if side_dock {
            self.draw_standings_box(ix, rows_bottom + 18.0, iw, next_y - 10.0);
        }

        let next_r = Rect::new(ix, next_y, iw, next_h);
        if self.ui.button_primary("next_phase", next_r, self.gs.phase.next_label(), true) {
            self.apply_player_action(Action::NextPhase);
        }
    }

    fn draw_dock_conquer(&mut self, dr: Rect, side_dock: bool) {
        let theme = self.ui.theme;
        let desk = side_dock && self.is_desktop_wide() && dr.w >= 380.0;
        let pad = if desk { 14.0 } else { 12.0 };
        let ix = dr.x + pad;
        let iw = dr.w - pad * 2.0;

        let own_selected = self
            .selected
            .filter(|&s| self.gs.islands[s].owner == Some(0));
        let can_afford = self.gs.players[0].can_raise_unit();
        let can_raise = own_selected.is_some() && can_afford;

        let line1 = match self.selected {
            Some(sel) => {
                let def = ISLANDS[sel];
                let ist = self.gs.islands[sel];
                let who = ist
                    .owner
                    .map(|o| self.gs.players[o as usize].name.as_str())
                    .unwrap_or("Neutral");
                format!(
                    "{} · {} ({} units) · {} +{}",
                    def.name,
                    who,
                    ist.units,
                    def.good.name(),
                    def.size
                )
            }
            None => "Tap one of your islands [Y] to command".to_string(),
        };
        self.ui.text_fit(
            &line1,
            ix,
            dr.y + if desk { 22.0 } else { 20.0 },
            if desk { 18.0 } else { 15.5 },
            iw,
            theme.ink,
            Align::Left,
        );

        let line2 = if self.hint_t > 0.0 && !self.hint_msg.is_empty() {
            self.hint_msg.clone()
        } else if let Some(sel) = own_selected {
            if self.gs.islands[sel].units >= 2 {
                "Tap red lane to attack, green lane to move 1 unit.".to_string()
            } else if can_afford {
                "1 unit here - raise +1 unit so you can attack!".to_string()
            } else {
                "1 unit must stay on garrison. Select an island with 2+ units.".to_string()
            }
        } else if !can_afford {
            "Need 1 Tar + 1 Fish + 1 Timber to raise a unit.".to_string()
        } else {
            "Select your island to raise +1 unit or launch an attack.".to_string()
        };
        let l2_col = if self.hint_t > 0.0 {
            theme.gold
        } else {
            theme.ink_dim
        };
        let after_hint = self.ui.text_wrap(
            &line2,
            ix,
            dr.y + if desk { 46.0 } else { 42.0 },
            if desk { 18.0 } else { 13.5 },
            iw,
            if desk { 21.0 } else { 17.0 },
            2,
            l2_col,
        );

        let raise_label = "+1 Unit (1T 1F 1W)";
        if side_dock {
            let next_r = Rect::new(ix, dr.bottom() - 48.0 - 10.0, iw, 48.0);
            let raise_r = Rect::new(ix, next_r.y - 48.0 - 10.0, iw, 48.0);
            self.draw_standings_box(ix, after_hint + 10.0, iw, raise_r.y - 10.0);
            if self.ui.button("raise_unit", raise_r, raise_label, can_raise) {
                if let Some(sel) = own_selected {
                    self.apply_player_action(Action::RaiseUnit { island: sel });
                }
            }
            if self.ui.button_primary("next_phase", next_r, self.gs.phase.next_label(), true) {
                self.apply_player_action(Action::NextPhase);
            }
        } else {
            let btn_y = dr.bottom() - 48.0 - 10.0;
            let gap = 10.0;
            let raise_w = (iw * 0.56).floor();
            let next_w = iw - raise_w - gap;
            let raise_r = Rect::new(ix, btn_y, raise_w, 48.0);
            let next_r = Rect::new(raise_r.right() + gap, btn_y, next_w, 48.0);
            if self.ui.button("raise_unit", raise_r, raise_label, can_raise) {
                if let Some(sel) = own_selected {
                    self.apply_player_action(Action::RaiseUnit { island: sel });
                }
            }
            if self.ui.button_primary("next_phase", next_r, self.gs.phase.next_label(), true) {
                self.apply_player_action(Action::NextPhase);
            }
        }
    }

    fn draw_result(&mut self) {
        let sw = screen_width();
        let sh = screen_height();
        let layout = Layout::full_bleed(sw, sh);
        let st = MapDrawState {
            gs: &self.gs,
            selected: None,
            cursor: None,
            focused_island: None,
            popups: &[],
            highlight: None,
            time: self.time,
        };
        draw_map(&mut self.ui, &layout, &st);
        self.ui.buttons.clear();

        let veil = if self.ui.theme.dark {
            Color::new(0.02, 0.05, 0.10, 0.70)
        } else {
            Color::new(0.06, 0.16, 0.28, 0.44)
        };
        draw_rectangle(0.0, 0.0, sw, sh, veil);

        let outcome = self.gs.outcome.unwrap_or(MatchOutcome {
            winner: 0,
            reason: WinReason::Wealth,
        });
        let won = outcome.winner == 0;
        let short = sh < 460.0;
        let desk = self.is_desktop_wide();

        let cw = (sw - 24.0).min(if short {
            540.0
        } else if desk {
            568.0
        } else if sw >= 600.0 {
            500.0
        } else {
            440.0
        });
        let rows = self.gs.players.len() as f32;
        let row_h = if short { 28.0 } else if desk { 42.0 } else { 36.0 };
        let ch = ((if short { 136.0 } else if desk { 196.0 } else { 164.0 }) + rows * row_h).min(sh - 16.0);
        let card = Rect::new(((sw - cw) * 0.5).round(), ((sh - ch) * 0.5).round(), cw, ch);
        self.ui.panel(card);

        let pad = if desk { 22.0 } else { 18.0 };
        let ix = card.x + pad;
        let iw = card.w - pad * 2.0;
        let mut y = card.y + if short { 22.0 } else if desk { 34.0 } else { 30.0 };

        let headline = if won { "VICTORY!" } else { "DEFEAT" };
        let h_col = if won {
            self.ui.theme.green
        } else {
            self.ui.theme.red
        };
        let h_sz = if short { 24.0 } else if desk { 32.0 } else { 30.0 };
        let pill_sz = if desk { 16.0 } else { 11.5 };
        if won && self.new_best {
            let hw = self.ui.text_size(headline, h_sz).x;
            let pw = self.ui.text_size("NEW BEST", pill_sz).x + pill_sz * 1.3;
            let hx = card.x + (card.w - (hw + 10.0 + pw)) * 0.5;
            self.ui.text(headline, hx, y, h_sz, h_col, Align::Left);
            self.ui.pill("NEW BEST", hx + hw + 10.0, y, pill_sz, Align::Left);
        } else {
            self.ui.text(headline, card.x + card.w * 0.5, y, h_sz, h_col, Align::Center);
        }
        y += if short { 20.0 } else if desk { 30.0 } else { 26.0 };

        let wname = &self.gs.players[outcome.winner as usize].name;
        let reason_txt = self.gs.outcome_reason_text(outcome);
        let sub = if won {
            format!("You triumphed in Round {} · {reason_txt}", self.gs.round)
        } else {
            format!("{wname} won in Round {} · {reason_txt}", self.gs.round)
        };
        let body_sz = if desk { 18.0 } else { 14.0 };
        self.ui.text_fit(
            &sub,
            card.x + card.w * 0.5,
            y,
            body_sz,
            iw,
            self.ui.theme.ink_dim,
            Align::Center,
        );
        y += if short { 18.0 } else if desk { 28.0 } else { 24.0 };

        // Standings sorted by wealth descending
        let mut order: Vec<u8> = self.gs.players.iter().map(|p| p.id).collect();
        order.sort_by_key(|&a| std::cmp::Reverse(self.gs.wealth(a)));

        for (rank, pid) in order.into_iter().enumerate() {
            let p = &self.gs.players[pid as usize];
            let rr = Rect::new(ix, y, iw, row_h - 4.0);
            self.ui.card(rr);
            let pcol = self.ui.theme.player_color(Some(pid));
            draw_rectangle(rr.x, rr.y, 6.0, rr.h, pcol);
            let isl_n = self.gs.owned_count(pid);
            let w = self.gs.wealth(pid);
            let left = format!("{}. [{}] {}", rank + 1, p.badge, p.name);
            let right = if p.eliminated && isl_n == 0 {
                format!("Eliminated · {}m cash · {w}m wealth", p.marks)
            } else {
                format!("{isl_n} isl · {}m cash · {w}m wealth", p.marks)
            };
            self.ui.text(&left, rr.x + 14.0, rr.y + rr.h * 0.5, body_sz, self.ui.theme.ink, Align::Left);
            let left_w = self.ui.text_size(&left, body_sz).x;
            self.ui.text_fit(
                &right,
                rr.right() - 10.0,
                rr.y + rr.h * 0.5,
                body_sz,
                (rr.w - left_w - 30.0).max(110.0),
                if p.eliminated && isl_n == 0 {
                    self.ui.theme.ink_dim
                } else {
                    self.ui.theme.ink
                },
                Align::Right,
            );
            y += row_h;
        }

        let btn_y = card.bottom() - 46.0 - if short { 12.0 } else if desk { 16.0 } else { 14.0 };
        let gap = 10.0;
        let title_w = (iw * 0.38).floor();
        let again_w = iw - title_w - gap;
        let title_r = Rect::new(ix, btn_y, title_w, 46.0);
        let again_r = Rect::new(title_r.right() + gap, btn_y, again_w, 46.0);
        if self.ui.button("to_title", title_r, "Title", true) {
            self.screen = Screen::Title;
            self.audio.play(Sfx::Click);
            self.log_state();
        }
        if self.ui.button_primary("play_again", again_r, "Play Again", true) {
            self.start_match();
        }
    }

    fn draw_help_overlay(&mut self) {
        if !self.help_open {
            return;
        }
        // Only the Help modal controls should be active while Help is open.
        self.ui.buttons.clear();

        let sw = screen_width();
        let sh = screen_height();
        let veil = if self.ui.theme.dark {
            Color::new(0.01, 0.03, 0.07, 0.80)
        } else {
            Color::new(0.05, 0.13, 0.24, 0.54)
        };
        draw_rectangle(0.0, 0.0, sw, sh, veil);

        let short = sh < 460.0;
        let desk = self.is_desktop_wide();
        let cw = (sw - 24.0).min(if short {
            580.0
        } else if desk {
            604.0
        } else if sw >= 600.0 {
            520.0
        } else {
            470.0
        });
        let ch = (if short {
            354.0f32
        } else if desk {
            540.0f32
        } else {
            440.0f32
        })
        .min(sh - 16.0);
        let card = Rect::new(((sw - cw) * 0.5).round(), ((sh - ch) * 0.5).round(), cw, ch);
        self.ui.panel(card);

        let pad = if desk { 22.0 } else { 16.0 };
        let ix = card.x + pad;
        let iw = card.w - pad * 2.0;
        let mut y = card.y + if short { 22.0 } else if desk { 32.0 } else { 28.0 };

        self.ui.text(
            "HOW TO PLAY SAARISTO",
            ix,
            y,
            if short { 18.0 } else if desk { 28.0 } else { 21.0 },
            self.ui.theme.accent,
            Align::Left,
        );
        y += if short { 22.0 } else if desk { 34.0 } else { 28.0 };

        let lines: &[(&str, &str)] = &[
            ("WIN:", "Own 12/16 islands (70%) OR hold most Wealth after 12 rounds."),
            ("1. PRODUCE:", "Your islands harvest Tar, Fish or Timber (+1 to +3 by size)."),
            ("2. TRADE:", "Buy (+) & sell (-) goods for Marks. Trades shift prices!"),
            ("3. CONQUER:", "Spend 1 Tar + 1 Fish + 1 Timber to raise +1 Unit on your island."),
            ("ATTACK:", "Tap your island (2+ units), then tap a red neighbor (Risk dice)."),
            ("MOVE:", "Tap your island (2+ units), then tap a green owned neighbor."),
            ("KEYS:", "Arrows + Enter island, N next phase, R raise, Space skip, Esc back."),
        ];
        let step_y = if short { 34.0 } else if desk { 54.0 } else { 44.0 };
        let txt_sz = if desk { 18.0 } else { 13.5 };
        let body_off = if desk { 20.0 } else { 15.0 };
        for &(head, body) in lines {
            self.ui.text(head, ix, y, txt_sz, self.ui.theme.gold, Align::Left);
            self.ui.text_fit(body, ix, y + body_off, txt_sz, iw, self.ui.theme.ink, Align::Left);
            y += step_y;
        }

        let close_r = Rect::new(ix, card.bottom() - 46.0 - if desk { 16.0 } else { 12.0 }, iw, 46.0);
        if self.ui.button_primary("close_help", close_r, "Got It", true) {
            self.help_open = false;
            self.audio.play(Sfx::Click);
            self.log_state();
        }
    }

    fn ui_state_key(&self) -> (&'static str, u32, usize, bool, &'static str, &'static str, Option<usize>) {
        let scr = if self.help_open {
            "help"
        } else {
            match self.screen {
                Screen::Title => "title",
                Screen::Game => "game",
                Screen::Result => "result",
            }
        };
        let is_ai = self.gs.current != 0 || self.autoplay;
        let phase = if is_ai { "AI" } else { self.gs.phase.name() };
        let battle = match &self.battle {
            None => "null",
            Some(b) if b.roll_t > 0.0 => "\"rolling\"",
            Some(_) => "\"settled\"",
        };
        (scr, self.gs.round, self.gs.current, is_ai, phase, battle, self.selected)
    }

    fn draw_focus_and_emit_telemetry(&mut self, buttons_match_state: bool) {
        let fid = self.focused_control_id();
        let mut found_rect: Option<(String, Rect)> = None;
        if let Some(ref want) = fid {
            if let Some((_, r, _)) = self.ui.buttons.iter().find(|(id, _, _)| id == want) {
                found_rect = Some((want.clone(), *r));
                // Islands already draw their focus ring in `draw_map`; draw button focus rings here.
                if !want.starts_with("island_") {
                    focus_ring(*r, self.ui.theme.dark);
                }
            }
        }

        if self.debug {
            let cur_focus_key = found_rect.as_ref().map(|(id, _)| id.clone());
            if cur_focus_key != self.last_logged_focus {
                self.last_logged_focus = cur_focus_key;
                match found_rect {
                    Some((id, r)) => self.debug_log(&format!(
                        "{{\"ev\":\"focus\",\"id\":\"{id}\",\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}",
                        r.x.round() as i32,
                        r.y.round() as i32,
                        r.w.round() as i32,
                        r.h.round() as i32
                    )),
                    None => self.debug_log("{\"ev\":\"focus\",\"id\":null}"),
                }
            }

            if !buttons_match_state {
                // Force the next frame (which draws the post-transition widgets) to emit fresh UI telemetry.
                self.last_ui_sig.clear();
                return;
            }

            let (scr, round, cur, is_ai, phase, battle_state, sel) = self.ui_state_key();
            let turn = if is_ai { "ai" } else { "human" };
            let sel_state = sel.map(|s| s.to_string()).unwrap_or_else(|| "null".into());
            let mut ui_json = format!(
                "{{\"ev\":\"ui\",\"screen\":\"{scr}\",\"round\":{round},\"current\":{cur},\"turn\":\"{turn}\",\"phase\":\"{phase}\",\"battle\":{battle_state},\"selected\":{sel_state},\"buttons\":["
            );
            for (i, (id, r, enabled)) in self.ui.buttons.iter().enumerate() {
                if i > 0 {
                    ui_json.push(',');
                }
                ui_json.push_str(&format!(
                    "{{\"id\":\"{id}\",\"x\":{},\"y\":{},\"w\":{},\"h\":{},\"enabled\":{enabled}}}",
                    r.x.round() as i32,
                    r.y.round() as i32,
                    r.w.round() as i32,
                    r.h.round() as i32
                ));
            }
            ui_json.push_str("]}");
            if ui_json != self.last_ui_sig {
                self.last_ui_sig = ui_json.clone();
                self.debug_log(&ui_json);
            }
        }
    }

    fn sync_a11y_dom(&mut self) {
        let scr_name = if self.help_open {
            "help"
        } else {
            match self.screen {
                Screen::Title => "title",
                Screen::Game => "game",
                Screen::Result => "result",
            }
        };

        // Build hidden accessible button descriptors: (id, label, code, arg, Option<pressed>)
        let mut btns: Vec<(String, String, i32, i32, Option<bool>)> = Vec::new();
        let muted = self.audio.muted;

        if self.help_open {
            btns.push(("close_help".into(), "Close rules".into(), ACT_CLOSE_HELP, 0, None));
        } else {
            match self.screen {
                Screen::Title => {
                    btns.push(("start".into(), "Start Match".into(), ACT_START, 0, None));
                    for cnt in [1, 2, 3] {
                        btns.push((
                            format!("ais_{cnt}"),
                            format!("{cnt} AI opponents"),
                            ACT_SET_AIS,
                            cnt,
                            Some(self.ai_count == cnt as usize),
                        ));
                    }
                    btns.push((
                        "diff_0".into(),
                        "Easy AI difficulty".into(),
                        ACT_SET_DIFF,
                        0,
                        Some(self.difficulty == AiDifficulty::Easy),
                    ));
                    btns.push((
                        "diff_1".into(),
                        "Normal AI difficulty".into(),
                        ACT_SET_DIFF,
                        1,
                        Some(self.difficulty == AiDifficulty::Normal),
                    ));
                    btns.push(("help".into(), "How to Play".into(), ACT_HELP, 0, None));
                    btns.push(("mute".into(), "Mute sound".into(), ACT_MUTE, 0, Some(muted)));
                }
                Screen::Game => {
                    if self.gs.current != 0 || self.autoplay {
                        btns.push(("skip_ai".into(), "Skip AI turn".into(), ACT_SKIP_AI, 0, None));
                    } else if let Some(b) = &self.battle {
                        if b.roll_t > 0.0 {
                            btns.push(("battle_stop".into(), "Skip dice roll".into(), ACT_BATTLE_STOP, 0, None));
                        } else if !b.res.conquered && self.gs.islands[b.res.from].units >= 2 {
                            btns.push((
                                "attack_again".into(),
                                "Attack Again".into(),
                                ACT_ATTACK_AGAIN,
                                0,
                                None,
                            ));
                            btns.push(("battle_stop".into(), "Stop attack".into(), ACT_BATTLE_STOP, 0, None));
                        } else {
                            btns.push(("battle_stop".into(), "Continue".into(), ACT_BATTLE_STOP, 0, None));
                        }
                    } else {
                        btns.push((
                            "next_phase".into(),
                            self.gs.phase.next_label().into(),
                            ACT_NEXT_PHASE,
                            0,
                            None,
                        ));
                        if self.gs.phase == Phase::Trade {
                            for (i, g) in Good::ALL.into_iter().enumerate() {
                                btns.push((
                                    format!("sell_{i}"),
                                    format!("Sell 1 {} for {} marks", g.name(), self.gs.market.sell_price(g)),
                                    ACT_SELL,
                                    i as i32,
                                    None,
                                ));
                                btns.push((
                                    format!("buy_{i}"),
                                    format!("Buy 1 {} for {} marks", g.name(), self.gs.market.buy_price(g)),
                                    ACT_BUY,
                                    i as i32,
                                    None,
                                ));
                            }
                        } else if self.gs.phase == Phase::Conquer
                            && self.selected.is_some_and(|s| self.gs.islands[s].owner == Some(0))
                            && self.gs.players[0].can_raise_unit()
                        {
                            btns.push((
                                "raise_unit".into(),
                                "Raise 1 unit".into(),
                                ACT_RAISE,
                                0,
                                None,
                            ));
                        }
                        for id in 0..ISLAND_COUNT {
                            let def = ISLANDS[id];
                            let ist = self.gs.islands[id];
                            let who = ist
                                .owner
                                .map(|o| self.gs.players[o as usize].name.as_str())
                                .unwrap_or("Neutral");
                            btns.push((
                                format!("island_{id}"),
                                format!("{} ({}, {} units)", def.name, who, ist.units),
                                ACT_ISLAND,
                                id as i32,
                                Some(self.selected == Some(id)),
                            ));
                        }
                    }
                    btns.push(("help".into(), "Rules".into(), ACT_HELP, 0, None));
                    btns.push(("mute".into(), "Mute sound".into(), ACT_MUTE, 0, Some(muted)));
                }
                Screen::Result => {
                    btns.push(("play_again".into(), "Play Again".into(), ACT_PLAY_AGAIN, 0, None));
                    btns.push(("to_title".into(), "Return to Title".into(), ACT_TO_TITLE, 0, None));
                }
            }
        }

        let mut sig = format!("{scr_name}|");
        for (id, lbl, code, arg, pressed) in &btns {
            sig.push_str(&format!("{id}:{lbl}:{code}:{arg}:{pressed:?};"));
        }

        let announce = self.pending_announce.take();
        if sig == self.last_a11y_sig && announce.is_none() {
            return;
        }
        self.last_a11y_sig = sig;

        let mut json = format!("{{\"screen\":\"{scr_name}\",\"buttons\":[");
        for (i, (id, lbl, code, arg, pressed)) in btns.iter().enumerate() {
            if i > 0 {
                json.push(',');
            }
            let pressed_field = match pressed {
                Some(true) => ",\"pressed\":true",
                Some(false) => ",\"pressed\":false",
                None => "",
            };
            json.push_str(&format!(
                "{{\"id\":\"{id}\",\"label\":\"{lbl}\",\"code\":{code},\"arg\":{arg}{pressed_field}}}"
            ));
        }
        json.push(']');
        if let Some(msg) = announce {
            let safe = msg.replace('"', "'");
            json.push_str(&format!(",\"announce\":\"{safe}\""));
        }
        json.push('}');
        platform::sync(&json);
    }

    fn frame(&mut self) {
        let dt = get_frame_time().min(0.1);
        self.time += dt;
        self.ui.dpi = screen_dpi_scale().clamp(1.0, 2.5);
        self.ui.theme = Theme::for_mode(platform::dark_mode());
        self.ui.warm_fonts();
        self.ui.buttons.clear();

        // Decay transient timers
        for p in &mut self.popups {
            p.t -= dt;
        }
        self.popups.retain(|p| p.t > 0.0);
        if let Some(hl) = &mut self.highlight {
            hl.t -= dt;
            if hl.t <= 0.0 {
                self.highlight = None;
            }
        }
        if let Some(b) = &mut self.battle {
            if b.roll_t > 0.0 {
                b.roll_t = (b.roll_t - dt).max(0.0);
            }
        }
        if self.hint_t > 0.0 {
            self.hint_t = (self.hint_t - dt).max(0.0);
        }

        self.process_debug_cmds();
        self.process_a11y_actions();
        self.update_pointer();
        self.handle_keyboard();
        self.poll_map_tap();
        self.update_ai(dt);

        clear_background(self.ui.theme.sea_deep);

        let pre_draw_key = self.ui_state_key();
        match self.screen {
            Screen::Title => self.draw_title(),
            Screen::Game => self.draw_game(),
            Screen::Result => self.draw_result(),
        }
        self.draw_help_overlay();
        if self.ui.p.released {
            self.press_at = None;
        }
        let buttons_match_state = self.ui_state_key() == pre_draw_key;
        self.draw_focus_and_emit_telemetry(buttons_match_state);
        self.sync_a11y_dom();
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut app = App::new();
    // Draw one pre-warmed frame before hiding the HTML loader.
    app.frame();
    platform::ready();
    next_frame().await;
    loop {
        app.frame();
        next_frame().await;
    }
}
