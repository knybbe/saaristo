//! Saaristo — Risk meets M.U.L.E. in the Finnish archipelago.

mod ai;
mod audio;
mod map;
mod maps;
mod platform;
mod render;
mod sim;
mod terrain;
mod ui;

use macroquad::miniquad;
use macroquad::prelude::*;

use ai::{next_ai_action, play_full_ai_turn, AiTurnBudget};
use audio::{Audio, Sfx};
use map::{sort_by_key, DefenceBonus, Good, MapDef, MapId};
use maps::build_map;
use render::{
    compute_lane_highlights, compute_map_labels, compute_map_popups, draw_map, ActionHighlight,
    FloatingPopup, Layout, MapDrawState, MapView,
};
use sim::{
    plural, Action, AiDifficulty, BattleResult, GameState, MatchConfig, MatchOutcome, Phase,
    PlayerKind, PriceTrend, RaiseBlock, Settings, SimEvent, WinReason, DEFAULT_ROUNDS,
};
use terrain::{draw_map_preview, TerrainCache, TerrainGeom};
use ui::{
    draw_arrow_icon, draw_die, draw_good_icon, draw_speaker_icon, draw_swords_icon,
    draw_trend_arrow, draw_zoom_reset_icon, focus_ring, Align, Theme, Ui,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const GIT_SHA: &str = env!("SAARISTO_GIT_SHA");
const BEST_KEY: &str = "saaristo-best-v1";
const MUTE_KEY: &str = "saaristo-muted-v1";
const SAVE_KEY: &str = "saaristo-save-v2";
const SETTINGS_KEY: &str = "saaristo-settings-v2";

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
const ACT_SET_MAP: i32 = 17;
const ACT_RESUME: i32 = 18;
const ACT_DISCARD_SAVE: i32 = 19;
const ACT_TOGGLE_STANDINGS: i32 = 20;
const ACT_MARKET: i32 = 21;
const ACT_BUY_MISSING: i32 = 22;
const ACT_ZOOM: i32 = 23;
const ACT_MAP_RESEED: i32 = 24;
const ACT_HELP_PAGE: i32 = 25;
const ACT_MOVE_DELTA: i32 = 26;
const ACT_MOVE_CONFIRM: i32 = 27;

// Debug command codes (`window.__saaristo_debug` -> `saaristo_debug_cmd`, active only with `?debug=1`).
const DBG_AUTOPLAY: i32 = 1;
const DBG_FAST_AI: i32 = 2;
const DBG_PASSIVE_HUMAN: i32 = 3;
const DBG_SET_SEED: i32 = 4;
const DBG_FAST_FORWARD: i32 = 5;
const DBG_SET_MAP: i32 = 6;
const DBG_FREEZE_WAVES: i32 = 7;
const DBG_SET_MAP_SEED: i32 = 8;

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

struct A11yBtn {
    id: String,
    label: String,
    code: i32,
    arg: i32,
    pressed: Option<bool>,
    disabled: bool,
}

struct App {
    ui: Ui,
    input_sub: usize,
    touch_mode: bool,
    ui_touch: Option<u64>,
    touch_pos: Vec2,
    press_at: Option<Vec2>,
    prev_mouse_pos: Vec2,
    active_touches: Vec<(u64, Vec2)>,
    pinch_prev: Option<(Vec2, f32)>,
    pinch_cooldown: bool,
    panning_water: bool,
    last_water_tap: Option<(f32, Vec2)>,
    audio: Audio,
    screen: Screen,
    help_open: bool,
    help_page: u8,
    standings_open: bool,
    standings_sheet_rect: Option<Rect>,
    conquer_market_open: bool,
    ai_count: usize,
    difficulty: AiDifficulty,
    selected_map: MapId,
    rseed: u32,
    setup_map: MapDef,
    setup_geom: TerrainGeom,
    setup_preview_gs: GameState,
    max_rounds: u32,
    next_seed: u64,
    fixed_seed: Option<u64>,
    gs: GameState,
    game_geom: TerrainGeom,
    game_cache: TerrainCache,
    bg_cache: TerrainCache,
    view: MapView,
    terrain_zoom_bucket: u8,
    zoom_settle_t: f32,
    eased_map_h: Option<f32>,
    dock_slack_px: i32,
    last_battle_dice_rects: Vec<Rect>,
    saved_game: Option<GameState>,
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
    last_a11y_sig: String,
    pending_announce: Option<String>,
    debug: bool,
    autoplay: bool,
    fast_ai: bool,
    passive_human: bool,
    force_save: bool,
    force_reduced_motion: bool,
    freeze_waves: bool,
    ff_on_start: u32,
    in_ff: bool,
    last_logged_focus: Option<String>,
    last_ui_sig: String,
    time: f32,
}

impl App {
    fn new() -> Self {
        let muted = platform::store_get(MUTE_KEY).is_some_and(|v| v.trim() == "1");
        let debug = platform::query_int("debug") == Some(1);

        let settings = platform::store_get(SETTINGS_KEY)
            .map(|s| Settings::parse(&s))
            .unwrap_or_default();

        let mut ai_count = settings.ais;
        let mut difficulty = settings.diff;
        let mut rseed = settings.rseed;
        let mut selected_map = settings.map;
        let mut max_rounds = DEFAULT_ROUNDS;
        let mut fixed_seed = None;
        let mut autoplay = false;
        let mut fast_ai = false;
        let mut passive_human = false;
        let mut force_save = false;
        let mut force_reduced_motion = false;
        let mut ff_on_start = 0u32;

        if debug {
            if let Some(n) = platform::query_int("ais") {
                ai_count = (n as usize).clamp(1, 3);
            }
            if let Some(d) = platform::query_str("difficulty") {
                if let Some(parsed) = AiDifficulty::from_key(&d) {
                    difficulty = parsed;
                }
            }
            if let Some(ms) = platform::query_int("mapseed") {
                rseed = ms as u32;
                if matches!(selected_map, MapId::Random(_)) {
                    selected_map = MapId::Random(rseed);
                }
            }
            if let Some(m) = platform::query_str("map") {
                if let Some(mid) = MapId::from_key(&m, rseed) {
                    selected_map = mid;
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
            if let Some(ff) = platform::query_int("ff") {
                if ff >= 1 {
                    ff_on_start = ff as u32;
                }
            }
            autoplay = platform::query_int("autoplay") == Some(1);
            fast_ai = platform::query_int("fast_ai") == Some(1);
            passive_human = platform::query_int("passive_human") == Some(1);
            force_save = platform::query_int("save") == Some(1);
            force_reduced_motion = platform::query_int("reduced_motion") == Some(1);
        }

        let init_seed = fixed_seed.unwrap_or_else(|| {
            let now_ms = (miniquad::date::now() * 1000.0) as u64;
            now_ms ^ 0x5AA7_1570_2026
        });

        let setup_map = build_map(selected_map);
        let setup_geom = TerrainGeom::build(&setup_map);
        let (setup_preview_gs, _) = GameState::new(&MatchConfig {
            seed: init_seed,
            ai_count,
            difficulty,
            max_rounds,
            map: selected_map,
        });
        let gs = setup_preview_gs.clone();
        let game_geom = TerrainGeom::build(&gs.map);

        let mut saved_game = None;
        let mut discarded_reason: Option<String> = None;
        if let Some(raw_save) = platform::store_get(SAVE_KEY) {
            let first_line = raw_save.lines().next().unwrap_or("").trim();
            if !first_line.is_empty() {
                match GameState::deserialize(first_line) {
                    Ok(sgs) => {
                        if sgs.outcome.is_some() {
                            discarded_reason = Some("match already finished".into());
                        } else if sgs.players.first().map(|p| p.kind) != Some(PlayerKind::Human) {
                            discarded_reason = Some("seat 0 not human".into());
                        } else {
                            saved_game = Some(sgs);
                        }
                    }
                    Err(e) => {
                        discarded_reason = Some(e.to_string());
                    }
                }
            } else {
                discarded_reason = Some("empty save".into());
            }
            if discarded_reason.is_some() {
                platform::store_remove(SAVE_KEY);
            }
        }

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
            prev_mouse_pos: vec2(0.0, 0.0),
            active_touches: Vec::new(),
            pinch_prev: None,
            pinch_cooldown: false,
            panning_water: false,
            last_water_tap: None,
            audio: Audio::new(muted),
            screen: Screen::Title,
            help_open: false,
            help_page: 0,
            standings_open: false,
            standings_sheet_rect: None,
            conquer_market_open: false,
            ai_count,
            difficulty,
            selected_map,
            rseed,
            setup_map,
            setup_geom,
            setup_preview_gs,
            max_rounds,
            next_seed: init_seed,
            fixed_seed,
            gs,
            game_geom,
            game_cache: TerrainCache::default(),
            bg_cache: TerrainCache::default(),
            view: MapView::default(),
            terrain_zoom_bucket: 2,
            zoom_settle_t: 0.0,
            eased_map_h: None,
            dock_slack_px: 0,
            last_battle_dice_rects: Vec::new(),
            saved_game,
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
            force_save,
            force_reduced_motion,
            freeze_waves: false,
            ff_on_start,
            in_ff: false,
            last_logged_focus: None,
            last_ui_sig: String::new(),
            time: 0.0,
        };
        if let Some(why) = discarded_reason {
            app.debug_log(&format!(
                "{{\"ev\":\"save_discarded\",\"why\":\"{}\"}}",
                json_escape(&why)
            ));
        }
        app.log_state();
        app
    }

    fn persist_settings(&self) {
        let s = Settings {
            ais: self.ai_count,
            diff: self.difficulty,
            map: self.selected_map,
            rseed: self.rseed,
        };
        platform::store_set(SETTINGS_KEY, &s.encode());
    }

    fn set_selected_map(&mut self, id: MapId, persist: bool) {
        self.selected_map = id;
        if let MapId::Random(s) = id {
            self.rseed = s;
        }
        self.setup_map = build_map(id);
        self.setup_geom = TerrainGeom::build(&self.setup_map);
        let (pgs, _) = GameState::new(&MatchConfig {
            seed: 1,
            ai_count: self.ai_count,
            difficulty: self.difficulty,
            max_rounds: self.max_rounds,
            map: id,
        });
        self.setup_preview_gs = pgs;
        if persist {
            self.persist_settings();
        }
    }

    fn reseed_random_map(&mut self) {
        let now_mix = ((miniquad::date::now() * 1000.0) as u32) ^ (self.time.to_bits());
        let mut next = self
            .rseed
            .wrapping_mul(1664525)
            .wrapping_add(1013904223)
            ^ (now_mix & 0xFFFF);
        next = (next % 9000) + 1000;
        if next == self.rseed {
            next = (next % 9000) + 1001;
        }
        self.rseed = next;
        self.set_selected_map(MapId::Random(next), true);
    }

    fn write_save(&mut self) {
        if self.gs.outcome.is_some() {
            return;
        }
        if self.debug && (self.autoplay || self.in_ff) && !self.force_save {
            return;
        }
        let ai_cnt = self.gs.players.len().saturating_sub(1);
        let diff_k = self.gs.difficulty().unwrap_or(self.difficulty).key();
        let map_k = self.gs.map.id.key();
        let ts = (miniquad::date::now() * 1000.0) as u64;
        let payload = format!(
            "{}\nais={ai_cnt};diff={diff_k};map={map_k};ts={ts}",
            self.gs.serialize()
        );
        platform::store_set(SAVE_KEY, &payload);
        self.saved_game = Some(self.gs.clone());
        self.debug_log(&format!("{{\"ev\":\"save\",\"round\":{}}}", self.gs.round));
    }

    fn clear_save(&mut self) {
        self.saved_game = None;
        platform::store_remove(SAVE_KEY);
    }

    fn resume_save(&mut self) {
        let Some(saved) = self.saved_game.clone() else {
            return;
        };
        self.audio.start();
        self.audio.play(Sfx::Click);
        self.gs = saved;
        self.game_geom = TerrainGeom::build(&self.gs.map);
        self.screen = Screen::Game;
        self.help_open = false;
        self.standings_open = false;
        self.conquer_market_open = false;
        self.selected = self.gs.pending_move.map(|pm| pm.to);
        self.cursor = None;
        self.popups.clear();
        self.highlight = None;
        self.battle = None;
        self.ai_step = None;
        self.eased_map_h = None;
        self.reset_view();
        let r = self.gs.round;
        self.pending_announce = Some(format!("Resumed round {r}"));
        self.debug_log(&format!("{{\"ev\":\"resume\",\"round\":{r}}}"));
        self.log_state();
        let layout = self.current_layout();
        self.log_snapshot(&layout);
    }

    fn reset_view(&mut self) {
        self.view = MapView::default();
        self.terrain_zoom_bucket = 2;
        self.zoom_settle_t = 0.0;
    }

    fn zoom_around(&mut self, anchor: Vec2, new_zoom: f32, map_rect: Rect) {
        let nz = new_zoom.clamp(1.0, 2.5);
        if (nz - self.view.zoom).abs() < 1e-4 {
            return;
        }
        let mc = map_rect.center();
        let world_off = (anchor - mc - self.view.pan) / self.view.zoom;
        self.view.zoom = nz;
        if nz <= 1.001 {
            self.view.zoom = 1.0;
            self.view.pan = Vec2::ZERO;
            self.terrain_zoom_bucket = 2;
            self.zoom_settle_t = 0.0;
        } else {
            self.view.pan = anchor - mc - world_off * nz;
            self.view.clamp_pan(map_rect);
            self.zoom_settle_t = 0.25;
        }
    }

    fn ensure_island_visible(&mut self, id: usize) {
        if self.view.zoom <= 1.01 || id >= self.gs.map.len() {
            return;
        }
        let layout = self.current_layout();
        let mr = layout.map_rect;
        let p = layout.island_pos(&self.gs.map, id, self.view);
        let pad = 36.0;
        if p.x < mr.x + pad {
            self.view.pan.x += (mr.x + pad) - p.x;
        } else if p.x > mr.right() - pad {
            self.view.pan.x -= p.x - (mr.right() - pad);
        }
        if p.y < mr.y + pad {
            self.view.pan.y += (mr.y + pad) - p.y;
        } else if p.y > mr.bottom() - pad {
            self.view.pan.y -= p.y - (mr.bottom() - pad);
        }
        self.view.clamp_pan(mr);
    }

    fn waves_frozen(&self) -> bool {
        self.freeze_waves || self.force_reduced_motion || platform::reduced_motion()
    }

    fn total_terrain_builds(&self) -> u32 {
        self.game_cache.builds + self.bg_cache.builds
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
        let active_map = if self.screen == Screen::Title {
            &self.setup_map
        } else {
            &self.gs.map
        };
        let active_diff = if self.screen == Screen::Title {
            self.difficulty
        } else {
            self.gs.difficulty().unwrap_or(self.difficulty)
        };
        self.debug_log(&format!(
            "{{\"ev\":\"state\",\"screen\":\"{scr}\",\"ais\":{},\"difficulty\":\"{}\",\"map\":\"{}\",\"map_seed\":{},\"n_islands\":{},\"dom_target\":{},\"version\":\"{VERSION}\",\"has_save\":{}}}",
            self.ai_count,
            active_diff.key(),
            active_map.id.key(),
            active_map.id.seed(),
            active_map.len(),
            active_map.domination_target(),
            self.saved_game.is_some()
        ));
    }

    fn compute_battle_dice_rects(&self, dr: Rect, res: &BattleResult) -> Vec<Rect> {
        let desk = self.is_desktop_wide() && dr.w >= 380.0;
        let pad = if desk { 14.0 } else { 12.0 };
        let ix = dr.x + pad;
        let iw = dr.w - pad * 2.0;
        let pad_in = if desk { 12.0 } else { 8.0 };
        let ax = ix + pad_in;
        let aw = iw - pad_in * 2.0;

        let want_die = if dr.w < 620.0 || self.gs.pending_move.is_some() {
            44.0f32
        } else {
            52.0f32
        };
        let gap = 6.0f32;
        let total_dice = (res.att_dice.len() + res.def_dice.len()).max(2) as f32;
        let max_fit = ((aw - 18.0 - gap * (total_dice - 1.0)) / total_dice).max(44.0);
        let die_s = want_die.min(max_fit).max(44.0);
        let die_y = if self.gs.pending_move.is_some() {
            (dr.y + 30.0 + 22.0).round()
        } else {
            let arena_top = dr.y + if desk { 38.0 } else { 32.0 };
            (arena_top + if desk { 30.0 } else { 26.0 }).round()
        };

        let mut rects = Vec::with_capacity(res.att_dice.len() + res.def_dice.len());
        for i in 0..res.att_dice.len() {
            rects.push(Rect::new(
                (ax + i as f32 * (die_s + gap)).round(),
                die_y,
                die_s,
                die_s,
            ));
        }
        let def_n = res.def_dice.len();
        for i in 0..def_n {
            let rx = ax + aw - (def_n - i) as f32 * die_s - (def_n - 1 - i) as f32 * gap;
            rects.push(Rect::new(rx.round(), die_y, die_s, die_s));
        }
        rects
    }

    fn log_snapshot(&self, layout: &Layout) {
        use std::fmt::Write as _;
        if !self.debug {
            return;
        }
        fn push_rect_xywh(out: &mut String, r: Rect) {
            let _ = write!(
                out,
                "\"x\":{},\"y\":{},\"w\":{},\"h\":{}",
                r.x.round() as i32,
                r.y.round() as i32,
                r.w.round() as i32,
                r.h.round() as i32
            );
        }
        let p = self.gs.current_player();
        let kind_str = match p.kind {
            PlayerKind::Human => "Human",
            PlayerKind::Ai(_) => "Ai",
            PlayerKind::Remote => "Remote",
        };
        let trend_name = |g: Good| match self.gs.market.trend(g) {
            PriceTrend::Up => "Up",
            PriceTrend::Down => "Down",
            PriceTrend::Flat => "Flat",
        };
        let me0 = &self.gs.players[0];
        let mut out = String::with_capacity(2048);
        let _ = write!(
            out,
            "{{\"ev\":\"snapshot\",\"seed\":{},\"round\":{},\"max_rounds\":{},\"phase\":\"{}\",\"current\":{},\"current_kind\":\"{}\",\"marks\":{},\"goods\":[{},{},{}],\"resources\":{{\"Tar\":{},\"Fish\":{},\"Timber\":{}}},\"resources_label\":\"Tar {}, Fish {}, Timber {}\",\"prices\":[{},{},{}],\"sell_prices\":[{},{},{}],\"trends\":[\"{}\",\"{}\",\"{}\"],\"wealth\":[",
            self.gs.seed,
            self.gs.round,
            self.gs.max_rounds,
            self.gs.phase.name(),
            self.gs.current,
            kind_str,
            me0.marks,
            me0.goods[0],
            me0.goods[1],
            me0.goods[2],
            me0.goods[0],
            me0.goods[1],
            me0.goods[2],
            me0.goods[0],
            me0.goods[1],
            me0.goods[2],
            self.gs.market.prices[0],
            self.gs.market.prices[1],
            self.gs.market.prices[2],
            self.gs.market.sell_price(Good::Tar),
            self.gs.market.sell_price(Good::Fish),
            self.gs.market.sell_price(Good::Timber),
            trend_name(Good::Tar),
            trend_name(Good::Fish),
            trend_name(Good::Timber),
        );
        for (i, pl) in self.gs.players.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{}", self.gs.wealth(pl.id));
        }
        out.push_str("],\"islands\":[");
        let n = self.gs.map.len();
        for id in 0..n {
            if id > 0 {
                out.push(',');
            }
            let def = &self.gs.map.islands[id];
            let ist = self.gs.islands[id];
            let pos = layout.island_pos(&self.gs.map, id, self.view);
            let hr = layout.island_hit_rect(&self.gs.map, id, self.view);
            let _ = write!(
                out,
                "{{\"id\":{},\"name\":\"{}\",\"owner\":",
                id,
                json_escape(&def.name)
            );
            match ist.owner {
                Some(o) => {
                    let _ = write!(out, "{o}");
                }
                None => out.push_str("null"),
            }
            let _ = write!(
                out,
                ",\"units\":{},\"cap\":{},\"size\":\"{}\",\"x\":{},\"y\":{},\"r\":{}}}",
                ist.units,
                def.size.capacity(),
                def.size.name(),
                pos.x.round() as i32,
                pos.y.round() as i32,
                (hr.w * 0.5).round() as i32
            );
        }

        let focused_island = self
            .focused_control_id()
            .as_deref()
            .and_then(|s| s.strip_prefix("island_"))
            .and_then(|s| s.parse::<usize>().ok());
        let battle_pair = self.battle.as_ref().map(|b| (b.res.from, b.res.to));
        let (badges, labels) = compute_map_labels(
            &self.ui,
            layout,
            &self.gs,
            self.view,
            self.selected,
            self.cursor,
            focused_island,
            battle_pair,
        );
        out.push_str("],\"labels\":[");
        for (i, l) in labels.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{{\"id\":{},", l.id);
            push_rect_xywh(&mut out, l.rect);
            let _ = write!(out, ",\"mode\":\"{}\"}}", l.mode.as_str());
        }
        out.push_str("],\"badges\":[");
        for (i, b) in badges.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{{\"id\":{},", b.id);
            push_rect_xywh(&mut out, b.rect);
            out.push('}');
        }

        let popup_rects = compute_map_popups(
            &self.ui,
            layout,
            &self.gs.map,
            self.view,
            &self.popups,
            &badges,
            &labels,
        );
        out.push_str("],\"popups\":[");
        for (i, (pop, r)) in self.popups.iter().zip(popup_rects.iter()).enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{{\"island\":{},", pop.island);
            push_rect_xywh(&mut out, *r);
            out.push('}');
        }

        let lanes_hl = compute_lane_highlights(&self.gs, self.selected);
        out.push_str("],\"lanes_hl\":[");
        for (i, hl) in lanes_hl.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"from\":{},\"to\":{},\"kind\":\"{}\",\"style\":\"{}\"}}",
                hl.from, hl.to, hl.kind, hl.style
            );
        }
        out.push_str("],\"map_rect\":{");
        push_rect_xywh(&mut out, layout.map_rect);
        out.push_str("},\"top_rect\":{");
        push_rect_xywh(&mut out, layout.top_rect);
        out.push_str("},\"dock_rect\":{");
        push_rect_xywh(&mut out, layout.dock_rect);
        out.push_str("},\"hud\":{\"strip\":[");
        for (i, pl) in self.gs.players.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"badge\":\"{}\",\"islands\":{},\"wealth\":{}}}",
                pl.badge,
                self.gs.owned_count(pl.id),
                self.gs.wealth(pl.id)
            );
        }
        let _ = write!(out, "],\"standings_open\":{}}},\"battle_rects\":", self.standings_open);
        if let Some(b) = &self.battle {
            let rects = self.compute_battle_dice_rects(layout.dock_rect, &b.res);
            out.push_str("{\"dice\":[");
            for (i, r) in rects.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push('{');
                push_rect_xywh(&mut out, *r);
                out.push('}');
            }
            out.push_str("]}");
        } else {
            out.push_str("null");
        }

        out.push_str(",\"pending_move\":");
        if let Some(pm) = self.gs.pending_move {
            let stay = self.gs.islands[pm.from].units;
            let total = stay + pm.moved_in;
            let cap = self.gs.capacity(pm.to);
            let _ = write!(
                out,
                "{{\"from\":{},\"to\":{},\"moved_in\":{},\"min\":1,\"max\":{},\"stay\":{},\"cap\":{},\"minus_reason\":",
                pm.from, pm.to, pm.moved_in, pm.max_move, stay, cap
            );
            match pm.minus_block() {
                Some(s) => {
                    let _ = write!(out, "\"{}\"", json_escape(s));
                }
                None => out.push_str("null"),
            }
            out.push_str(",\"plus_reason\":");
            match pm.plus_block(total, cap) {
                Some(s) => {
                    let _ = write!(out, "\"{}\"", json_escape(&s));
                }
                None => out.push_str("null"),
            }
            out.push('}');
        } else {
            out.push_str("null");
        }

        if let Some(o) = self.gs.outcome {
            let (hl, rsn) = self.gs.outcome_text_for(0);
            let rname = match o.reason {
                WinReason::Domination => "Domination",
                WinReason::Wealth => "Wealth",
                WinReason::Elimination => "Elimination",
            };
            let _ = write!(
                out,
                ",\"result\":{{\"headline\":\"{}\",\"reason\":\"{}\"}},\"winner\":{},\"reason\":\"{}\"}}",
                json_escape(&hl),
                json_escape(&rsn),
                o.winner,
                rname
            );
        } else {
            out.push_str(",\"result\":null,\"winner\":null,\"reason\":null}");
        }
        self.debug_log(&out);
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
        let (gs, evs) = GameState::new(&MatchConfig {
            seed,
            ai_count: self.ai_count,
            difficulty: self.difficulty,
            max_rounds: self.max_rounds,
            map: self.selected_map,
        });
        self.gs = gs;
        self.game_geom = TerrainGeom::build(&self.gs.map);
        self.screen = Screen::Game;
        self.help_open = false;
        self.standings_open = false;
        self.conquer_market_open = false;
        self.selected = self.gs.pending_move.map(|pm| pm.to);
        self.cursor = None;
        self.popups.clear();
        self.highlight = None;
        self.battle = None;
        self.ai_step = None;
        self.new_best = false;
        self.hint_msg.clear();
        self.hint_t = 0.0;
        self.eased_map_h = None;
        self.reset_view();

        if self.ff_on_start > 0 {
            let n_ff = self.ff_on_start;
            self.run_fast_forward(n_ff);
            return;
        }

        self.handle_sim_events(&evs);
        self.write_save();
        self.pending_announce = Some(format!(
            "Match started on {} against {} AI ({}). Round 1, Produce phase.",
            self.gs.map.id.display(),
            self.ai_count,
            self.difficulty.name()
        ));
        self.log_state();
        let layout = self.current_layout();
        self.log_snapshot(&layout);
    }

    fn run_fast_forward(&mut self, rounds: u32) {
        if rounds == 0 {
            return;
        }
        self.in_ff = true;
        let target_round = self.gs.round.saturating_add(rounds);
        let mut safety = 0usize;
        while self.gs.outcome.is_none()
            && !(self.gs.round >= target_round
                && self.gs.current == 0
                && self.gs.phase == Phase::Produce)
            && safety < 400
        {
            let diff = match self.gs.current_player().kind {
                PlayerKind::Ai(d) => d,
                _ => AiDifficulty::Normal,
            };
            play_full_ai_turn(&mut self.gs, diff);
            safety += 1;
        }
        self.in_ff = false;
        self.popups.clear();
        self.highlight = None;
        self.battle = None;
        self.ai_step = None;
        self.selected = None;
        self.debug_log(&format!("{{\"ev\":\"ff_done\",\"round\":{}}}", self.gs.round));

        if let Some(outcome) = self.gs.outcome {
            self.finish_match(outcome);
        } else {
            if self.force_save {
                self.write_save();
            }
            self.log_state();
            let layout = self.current_layout();
            self.log_snapshot(&layout);
        }
    }

    fn target_dock_h(&self) -> f32 {
        let sw = screen_width();
        let sh = screen_height();
        let top_h = if sw < 620.0 {
            88.0
        } else if sh < 450.0 {
            48.0
        } else {
            56.0
        };
        let is_ai = self.gs.current != 0 || self.autoplay;
        Layout::target_bottom_dock_h(
            sh,
            top_h,
            self.gs.phase,
            is_ai,
            self.battle.is_some(),
            self.gs.pending_move.is_some(),
            self.conquer_market_open,
        )
    }

    fn current_layout(&self) -> Layout {
        Layout::compute(
            screen_width(),
            screen_height(),
            self.target_dock_h(),
            self.eased_map_h,
        )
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

    fn toggle_standings(&mut self) {
        self.standings_open = !self.standings_open;
        self.audio.play(Sfx::Click);
        self.pending_announce = Some(if self.standings_open {
            "Standings opened".into()
        } else {
            "Standings closed".into()
        });
        let layout = self.current_layout();
        self.log_snapshot(&layout);
    }

    fn buy_missing_for_unit(&mut self) {
        let Some(RaiseBlock::Missing { tar, fish, timber }) =
            self.gs.raise_block(0, self.selected)
        else {
            return;
        };
        let cost = self.gs.missing_buy_cost(tar, fish, timber);
        if self.gs.players[0].marks < cost {
            self.show_hint(format!("Need {cost} mk to buy missing goods"));
            return;
        }
        let mut all_evs = Vec::new();
        for (g, count) in [(Good::Tar, tar), (Good::Fish, fish), (Good::Timber, timber)] {
            for _ in 0..count {
                if let Ok(evs) = self.gs.apply(Action::Buy(g)) {
                    all_evs.extend(evs);
                }
            }
        }
        if !all_evs.is_empty() {
            self.handle_sim_events(&all_evs);
            if self.gs.outcome.is_none() {
                self.write_save();
                let layout = self.current_layout();
                self.log_snapshot(&layout);
            }
        }
    }

    fn adjust_pending_move(&mut self, delta: i32) {
        let Some(pm) = self.gs.pending_move else {
            return;
        };
        if let Some(b) = &mut self.battle {
            if b.roll_t > 0.0 {
                b.roll_t = 0.0;
            }
        }
        let target = pm.moved_in + delta;
        let total = self.gs.islands[pm.from].units + self.gs.islands[pm.to].units;
        let cap = self.gs.capacity(pm.to);
        if target < 1 {
            self.audio.play(Sfx::Click);
            self.show_hint("At least 1 must move in");
            return;
        }
        if target > pm.max_move {
            self.audio.play(Sfx::Click);
            if let Some(rsn) = pm.plus_block(total, cap) {
                self.show_hint(rsn);
            }
            return;
        }
        self.audio.play(Sfx::Click);
        self.apply_player_action(Action::SetMoveIn(target));
        if let Some(b) = &mut self.battle {
            b.res.moved_in = target;
            b.res.att_remaining = self.gs.islands[pm.from].units;
        }
    }

    fn confirm_pending_move(&mut self) {
        let Some(pm) = self.gs.pending_move else {
            return;
        };
        self.audio.play(Sfx::Click);
        self.battle = None;
        self.selected = Some(pm.to);
        self.apply_player_action(Action::ConfirmMoveIn);
    }

    fn apply_player_action(&mut self, action: Action) {
        match self.gs.apply(action) {
            Ok(evs) => {
                if matches!(action, Action::NextPhase) {
                    self.conquer_market_open = false;
                }
                self.handle_sim_events(&evs);
                if self.gs.outcome.is_none() {
                    self.write_save();
                    let layout = self.current_layout();
                    self.log_snapshot(&layout);
                }
            }
            Err(reason) => {
                self.show_hint(reason);
            }
        }
    }

    fn handle_sim_events(&mut self, evs: &[SimEvent]) {
        for ev in evs {
            match ev {
                SimEvent::Produced {
                    player,
                    island,
                    good,
                    amount,
                } => {
                    if *player == 0 && !self.in_ff {
                        self.popups.push(FloatingPopup {
                            island: *island,
                            good: *good,
                            amount: *amount,
                            t: 1.7,
                        });
                    }
                }
                SimEvent::Traded { player, .. } => {
                    if *player == 0 && !self.in_ff {
                        self.audio.play(Sfx::Coin);
                    }
                }
                SimEvent::Raised { player, .. } => {
                    if *player == 0 && !self.in_ff {
                        self.audio.play(Sfx::Build);
                    }
                }
                SimEvent::Moved { player, from, to } => {
                    if *player == 0 && !self.in_ff {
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
                    if self.debug && !self.in_ff {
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
                    if b.attacker == 0 && !self.autoplay && !self.in_ff {
                        self.audio
                            .play(if b.conquered { Sfx::Conquer } else { Sfx::Dice });
                        self.battle = Some(ActiveBattle {
                            res: b.clone(),
                            roll_t: if self.waves_frozen() { 0.0 } else { 0.40 },
                        });
                    }
                }
                SimEvent::PhaseChanged {
                    player,
                    round,
                    phase,
                } => {
                    if *phase != Phase::Produce {
                        self.popups.clear();
                    }
                    if *phase != Phase::Conquer {
                        self.conquer_market_open = false;
                    }
                    if *player == 0 && !self.autoplay && !self.in_ff {
                        if *phase == Phase::Conquer
                            && self.selected.is_some_and(|s| self.gs.islands[s].owner != Some(0))
                        {
                            self.selected = None;
                        }
                        self.pending_announce =
                            Some(format!("Round {round}, {} phase", phase.name()));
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
        if let Some(ai) = self.ai_step.take() {
            let elapsed_ms = ((miniquad::date::now() - ai.wall_start) * 1000.0).round() as i64;
            self.debug_log(&format!(
                "{{\"ev\":\"ai_turn_end\",\"player\":{},\"round\":{},\"elapsed_ms\":{},\"skipped\":false}}",
                ai.seat, ai.round, elapsed_ms
            ));
        }
        self.clear_save();
        self.battle = None;
        self.standings_open = false;
        self.conquer_market_open = false;
        self.screen = Screen::Result;

        let (headline, reason_txt) = self.gs.outcome_text_for(0);
        if outcome.winner == 0 {
            let w = self.gs.wealth(0);
            self.new_best = self.best.record_win(w, self.gs.round, outcome.reason);
            self.audio.play(Sfx::Win);
        } else {
            self.new_best = false;
            self.audio.play(Sfx::Lose);
        }
        self.pending_announce = Some(format!("{headline} {reason_txt}"));
        self.log_state();
        let layout = self.current_layout();
        self.log_snapshot(&layout);
    }

    fn on_island_tap(&mut self, id: usize) {
        let n = self.gs.map.len();
        if id >= n || self.screen != Screen::Game || self.help_open {
            return;
        }
        if self.standings_open {
            self.standings_open = false;
        }
        if self.gs.current != 0 || self.autoplay {
            return;
        }
        if let Some(b) = &mut self.battle {
            if b.roll_t > 0.0 {
                b.roll_t = 0.0;
                return;
            }
        }
        if let Some(pm) = self.gs.pending_move {
            if id == pm.to {
                self.adjust_pending_move(1);
            } else if id == pm.from {
                self.adjust_pending_move(-1);
            } else {
                self.audio.play(Sfx::Click);
                self.show_hint("Confirm troop move-in first");
            }
            return;
        }
        if let Some(b) = self.battle.take() {
            if b.res.conquered {
                self.selected = Some(b.res.to);
            }
        }

        if self.gs.phase != Phase::Conquer {
            self.selected = if self.selected == Some(id) {
                None
            } else {
                Some(id)
            };
            self.audio.play(Sfx::Click);
            let layout = self.current_layout();
            self.log_snapshot(&layout);
            return;
        }

        match self.selected {
            None => {
                self.selected = Some(id);
                self.audio.play(Sfx::Click);
                let layout = self.current_layout();
                self.log_snapshot(&layout);
            }
            Some(sel) if sel == id => {
                self.selected = None;
                self.audio.play(Sfx::Click);
                let layout = self.current_layout();
                self.log_snapshot(&layout);
            }
            Some(sel)
                if self.gs.islands[sel].owner == Some(0) && self.gs.map.are_adjacent(sel, id) =>
            {
                if self.gs.islands[id].owner == Some(0) {
                    if self.gs.islands[sel].units >= 2 {
                        let from_name = self.gs.map.islands[sel].name.clone();
                        let to_name = self.gs.map.islands[id].name.clone();
                        if self.gs.islands[id].units >= self.gs.capacity(id) {
                            self.show_hint("Destination island full");
                            self.audio.play(Sfx::Click);
                        } else {
                            self.apply_player_action(Action::MoveUnit { from: sel, to: id });
                            self.show_hint(format!("Moved 1 unit: {from_name} -> {to_name}"));
                        }
                    } else {
                        self.selected = Some(id);
                        self.audio.play(Sfx::Click);
                        let layout = self.current_layout();
                        self.log_snapshot(&layout);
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
                let layout = self.current_layout();
                self.log_snapshot(&layout);
            }
        }
    }

    fn update_ai(&mut self, dt: f32) {
        if self.screen != Screen::Game || self.help_open || self.gs.outcome.is_some() {
            return;
        }

        if self.gs.current == 0 && self.passive_human && !self.autoplay {
            self.battle = None;
            if self.gs.pending_move.is_some() {
                let _ = self.gs.apply(Action::ConfirmMoveIn);
            }
            while self.gs.outcome.is_none() && self.gs.current == 0 {
                let Ok(evs) = self.gs.apply(Action::NextPhase) else {
                    break;
                };
                self.handle_sim_events(&evs);
            }
            if self.gs.outcome.is_none() {
                self.write_save();
                let layout = self.current_layout();
                self.log_snapshot(&layout);
            }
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
                step_wait: if self.fast_ai && self.autoplay {
                    0.0
                } else if self.fast_ai {
                    0.08
                } else {
                    0.12
                },
                budget: AiTurnBudget::default(),
                status: format!("{} is collecting goods...", self.gs.players[seat].name),
                last_battle: None,
            });
            if !self.autoplay {
                return;
            }
        }

        if self.fast_ai {
            if let Some(st) = &mut self.ai_step {
                st.step_wait -= dt;
                if st.step_wait > 0.0 {
                    return;
                }
            }
            self.flush_current_ai_turn(false);
            return;
        }

        let elapsed = miniquad::date::now() - self.ai_step.as_ref().unwrap().wall_start;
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

        self.step_one_ai_beat(diff);
    }

    fn step_one_ai_beat(&mut self, diff: AiDifficulty) {
        let Some(mut st) = self.ai_step.take() else {
            return;
        };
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
                for _ in 0..24 {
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
                let mut raised = 0;
                let mut moved = 0;
                for _ in 0..48 {
                    if self.gs.current != seat
                        || self.gs.round != round
                        || self.gs.outcome.is_some()
                    {
                        break;
                    }
                    let act = next_ai_action(&self.gs, diff, &mut st.budget);
                    match act {
                        Action::ConfirmMoveIn | Action::SetMoveIn(_) => {
                            if let Ok(evs) = self.gs.apply(act) {
                                all_evs.extend(evs);
                            }
                        }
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
                                                self.gs.players[seat].name,
                                                self.gs.map.islands[to].name
                                            )
                                        } else {
                                            format!(
                                                "{}: {} -> {}",
                                                self.gs.players[seat].name,
                                                self.gs.map.islands[from].name,
                                                self.gs.map.islands[to].name
                                            )
                                        };
                                    }
                                }
                                all_evs.extend(evs);
                            }
                            wait = 0.16;
                            break;
                        }
                        _ => {
                            if raised + moved > 0 && st.last_battle.is_none() {
                                st.status = format!(
                                    "{}: +{}, {} moves",
                                    self.gs.players[seat].name,
                                    plural(raised, "unit"),
                                    moved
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

        let turn_ended =
            self.gs.outcome.is_some() || self.gs.current != seat || self.gs.round != round;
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
            self.write_save();
            let layout = self.current_layout();
            self.log_snapshot(&layout);
        }
    }

    fn flush_current_ai_turn(&mut self, skipped: bool) {
        let Some(mut st) = self.ai_step.take() else {
            return;
        };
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
            && safety < 180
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
            self.write_save();
            let layout = self.current_layout();
            self.log_snapshot(&layout);
        }
    }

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
                DBG_FAST_FORWARD => {
                    let n = arg.max(0) as u32;
                    if self.screen == Screen::Game {
                        self.run_fast_forward(n);
                    } else {
                        self.ff_on_start = n;
                    }
                }
                DBG_SET_MAP_SEED => {
                    if arg >= 0 {
                        self.rseed = arg as u32;
                    }
                }
                DBG_SET_MAP => {
                    let mid = match arg {
                        0 => MapId::Turku,
                        1 => MapId::Aland,
                        2 => MapId::HelsinkiPorvoo,
                        3 => MapId::Kvarken,
                        5 => MapId::Porvoo,
                        6 => MapId::Pettu,
                        _ => MapId::Random(self.rseed),
                    };
                    self.set_selected_map(mid, false);
                    self.log_state();
                }
                DBG_FREEZE_WAVES => {
                    self.freeze_waves = arg != 0;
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
                    self.persist_settings();
                    self.audio.play(Sfx::Click);
                    self.log_state();
                }
                ACT_SET_DIFF => {
                    self.difficulty = match arg {
                        0 => AiDifficulty::Easy,
                        1 => AiDifficulty::Normal,
                        2 => AiDifficulty::Hard,
                        _ => AiDifficulty::Expert,
                    };
                    self.persist_settings();
                    self.audio.play(Sfx::Click);
                    self.log_state();
                }
                ACT_SET_MAP => {
                    let mid = match arg {
                        0 => MapId::Turku,
                        1 => MapId::Aland,
                        2 => MapId::HelsinkiPorvoo,
                        3 => MapId::Kvarken,
                        5 => MapId::Porvoo,
                        6 => MapId::Pettu,
                        _ => MapId::Random(self.rseed),
                    };
                    self.set_selected_map(mid, true);
                    self.audio.play(Sfx::Click);
                    self.log_state();
                }
                ACT_MAP_RESEED => {
                    self.reseed_random_map();
                    self.audio.play(Sfx::Click);
                    self.log_state();
                }
                ACT_RESUME => {
                    if self.screen == Screen::Title {
                        self.resume_save();
                    }
                }
                ACT_DISCARD_SAVE => {
                    self.clear_save();
                    self.audio.play(Sfx::Click);
                    self.pending_announce = Some("Saved game discarded".into());
                    self.log_state();
                }
                ACT_TOGGLE_STANDINGS => {
                    if self.screen == Screen::Game {
                        self.toggle_standings();
                    }
                }
                ACT_MARKET => {
                    if self.screen == Screen::Game && self.gs.phase == Phase::Conquer {
                        self.conquer_market_open = arg != 0;
                        self.audio.play(Sfx::Click);
                    }
                }
                ACT_BUY_MISSING => {
                    if self.screen == Screen::Game && self.gs.phase == Phase::Conquer {
                        self.buy_missing_for_unit();
                    }
                }
                ACT_ZOOM => {
                    if self.screen == Screen::Game {
                        let layout = self.current_layout();
                        let mc = layout.map_rect.center();
                        match arg {
                            0 => self.reset_view(),
                            d if d > 0 => self.zoom_around(mc, self.view.zoom * 1.25, layout.map_rect),
                            _ => self.zoom_around(mc, self.view.zoom / 1.25, layout.map_rect),
                        }
                    }
                }
                ACT_MUTE => self.toggle_mute(),
                ACT_HELP => {
                    self.help_open = true;
                    self.help_page = 0;
                    self.audio.play(Sfx::Click);
                    self.pending_announce = Some("Rules and controls opened. How you lose: You are defeated if you lose your last island, or if a rival has more wealth than you when round 12 ends.".into());
                    self.log_state();
                }
                ACT_HELP_PAGE => {
                    self.help_page = if arg > 0 { 1 } else { 0 };
                    self.audio.play(Sfx::Click);
                }
                ACT_CLOSE_HELP => {
                    self.help_open = false;
                    self.audio.play(Sfx::Click);
                    self.pending_announce = Some("Closed rules".into());
                    self.log_state();
                }
                ACT_NEXT_PHASE => {
                    if self.screen == Screen::Game && self.gs.current == 0 && !self.help_open {
                        if self.gs.pending_move.is_some() {
                            self.show_hint("Confirm troop move-in first");
                        } else {
                            self.battle = None;
                            self.apply_player_action(Action::NextPhase);
                        }
                    }
                }
                ACT_MOVE_DELTA => {
                    if self.screen == Screen::Game && self.gs.current == 0 && !self.help_open {
                        self.adjust_pending_move(if arg < 0 { -1 } else { 1 });
                    }
                }
                ACT_MOVE_CONFIRM => {
                    if self.screen == Screen::Game && self.gs.current == 0 && !self.help_open {
                        self.confirm_pending_move();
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
                            continue;
                        }
                    }
                    if self.gs.pending_move.is_some() {
                        self.confirm_pending_move();
                    } else if let Some(done) = self.battle.take() {
                        if done.res.conquered {
                            self.selected = Some(done.res.to);
                        }
                        let layout = self.current_layout();
                        self.log_snapshot(&layout);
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
                    self.standings_open = false;
                    self.conquer_market_open = false;
                    self.battle = None;
                    self.ai_step = None;
                    self.pending_announce = Some("Saaristo title screen".into());
                    self.log_state();
                }
                _ => {}
            }
        }
    }

    fn move_cursor_spatial(&mut self, dx: f32, dy: f32) {
        let n = self.gs.map.len();
        if n == 0 {
            return;
        }
        let default_start = self.gs.map.starts[0].0.min(n - 1);
        let cur = self.cursor.or(self.selected).unwrap_or(default_start).min(n - 1);
        let u0 = self.gs.map.islands[cur].u;
        let v0 = self.gs.map.islands[cur].v;
        let dir = vec2(dx, dy).normalize_or_zero();

        let mut best_cone: Option<(usize, f32)> = None;
        let mut best_half: Option<(usize, f32)> = None;
        for (j, isl) in self.gs.map.islands.iter().enumerate() {
            if j == cur {
                continue;
            }
            let delta = vec2(isl.u - u0, isl.v - v0);
            let along = delta.dot(dir);
            if along <= 0.01 {
                continue;
            }
            let perp = (delta.x * dir.y - delta.y * dir.x).abs();
            let score = along + perp * 2.2;
            if along >= perp * 0.55 && best_cone.is_none_or(|(_, bs)| score < bs) {
                best_cone = Some((j, score));
            }
            if best_half.is_none_or(|(_, bs)| score < bs) {
                best_half = Some((j, score));
            }
        }

        let next = if let Some((j, _)) = best_cone.or(best_half) {
            j
        } else {
            // Wrap around to the opposite side along `-dir`
            (0..n)
                .filter(|&j| j != cur)
                .min_by(|&a, &b| {
                    let da = vec2(self.gs.map.islands[a].u - u0, self.gs.map.islands[a].v - v0);
                    let db = vec2(self.gs.map.islands[b].u - u0, self.gs.map.islands[b].v - v0);
                    let sa = da.dot(dir) + (da.x * dir.y - da.y * dir.x).abs() * 1.5;
                    let sb = db.dot(dir) + (db.x * dir.y - db.y * dir.x).abs() * 1.5;
                    sa.partial_cmp(&sb).unwrap()
                })
                .unwrap_or(cur)
        };
        self.cursor = Some(next);
        self.ensure_island_visible(next);
    }

    fn handle_keyboard(&mut self) {
        if is_key_pressed(KeyCode::M) {
            self.toggle_mute();
            return;
        }
        if is_key_pressed(KeyCode::H) {
            self.help_open = !self.help_open;
            self.help_page = 0;
            self.audio.play(Sfx::Click);
            self.log_state();
            return;
        }
        if self.help_open {
            if is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::PageDown) {
                self.help_page = (self.help_page + 1).min(1);
            } else if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::PageUp) {
                self.help_page = self.help_page.saturating_sub(1);
            } else if is_key_pressed(KeyCode::Escape)
                || is_key_pressed(KeyCode::Enter)
                || is_key_pressed(KeyCode::Space)
            {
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
                    self.persist_settings();
                    self.log_state();
                } else if is_key_pressed(KeyCode::Key2) {
                    self.ai_count = 2;
                    self.persist_settings();
                    self.log_state();
                } else if is_key_pressed(KeyCode::Key3) {
                    self.ai_count = 3;
                    self.persist_settings();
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
                if is_key_pressed(KeyCode::S) {
                    self.toggle_standings();
                    return;
                }
                if is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd) {
                    let layout = self.current_layout();
                    self.zoom_around(layout.map_rect.center(), self.view.zoom * 1.25, layout.map_rect);
                    return;
                }
                if is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract) {
                    let layout = self.current_layout();
                    self.zoom_around(layout.map_rect.center(), self.view.zoom / 1.25, layout.map_rect);
                    return;
                }
                if is_key_pressed(KeyCode::Key0) || is_key_pressed(KeyCode::Kp0) {
                    self.reset_view();
                    return;
                }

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
                    if self.standings_open {
                        self.toggle_standings();
                    } else if self.gs.pending_move.is_some() {
                        self.show_hint("Press Confirm or Enter to finish troop move");
                    } else if self.conquer_market_open {
                        self.conquer_market_open = false;
                        self.audio.play(Sfx::Click);
                    } else if let Some(b) = self.battle.take() {
                        if b.res.conquered {
                            self.selected = Some(b.res.to);
                        }
                        let layout = self.current_layout();
                        self.log_snapshot(&layout);
                    } else {
                        self.selected = None;
                        self.cursor = None;
                        let layout = self.current_layout();
                        self.log_snapshot(&layout);
                    }
                    return;
                }

                if self.gs.current != 0 || self.autoplay {
                    return;
                }

                // Keyboard controls for reversible post-conquest troop distribution (§3):
                // Arrows change the unit count, Enter confirms.
                if self.gs.pending_move.is_some() {
                    if let Some(b) = &mut self.battle {
                        if b.roll_t > 0.0 {
                            if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
                                b.roll_t = 0.0;
                            }
                            return;
                        }
                    }
                    if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::Down) {
                        self.adjust_pending_move(-1);
                    } else if is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::Up) {
                        self.adjust_pending_move(1);
                    } else if is_key_pressed(KeyCode::Enter) {
                        self.confirm_pending_move();
                    }
                    return;
                }

                if is_key_pressed(KeyCode::T) && self.gs.phase == Phase::Conquer {
                    self.conquer_market_open = !self.conquer_market_open;
                    self.audio.play(Sfx::Click);
                    return;
                }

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

                if is_key_pressed(KeyCode::Right) {
                    self.move_cursor_spatial(1.0, 0.0);
                } else if is_key_pressed(KeyCode::Left) {
                    self.move_cursor_spatial(-1.0, 0.0);
                } else if is_key_pressed(KeyCode::Down) {
                    self.move_cursor_spatial(0.0, 1.0);
                } else if is_key_pressed(KeyCode::Up) {
                    self.move_cursor_spatial(0.0, -1.0);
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
                                let layout = self.current_layout();
                                self.log_snapshot(&layout);
                            }
                            return;
                        }
                    }
                    let default_start = self.gs.map.starts[0].0.min(self.gs.map.len() - 1);
                    let target = self
                        .cursor
                        .or(self.selected)
                        .unwrap_or(default_start)
                        .min(self.gs.map.len() - 1);
                    self.cursor = Some(target);
                    self.on_island_tap(target);
                }
            }
        }
    }

    fn is_empty_water(&self, layout: &Layout, p: Vec2) -> bool {
        if !layout.map_rect.contains(p) {
            return false;
        }
        if self.view.zoom > 1.05 {
            let zr = Rect::new(layout.map_rect.x + 8.0, layout.map_rect.y + 8.0, 44.0, 44.0);
            if zr.contains(p) {
                return false;
            }
        }
        if let Some(sr) = self.standings_sheet_rect {
            if sr.contains(p) {
                return false;
            }
        }
        layout
            .hit_test_island(&self.gs.map, &self.game_geom, self.view, p)
            .is_none()
    }

    fn update_pointer(&mut self) {
        let dpi = self.ui.dpi;
        let mut col = InputCollector::default();
        macroquad::input::utils::repeat_all_miniquad_input(&mut col, self.input_sub);
        if !col.touches.is_empty() {
            self.touch_mode = true;
        } else if col.mouse && self.active_touches.is_empty() && self.ui_touch.is_none() {
            self.touch_mode = false;
        }

        let can_map_gesture =
            self.screen == Screen::Game && !self.help_open && !self.standings_open;
        let layout = self.current_layout();

        // Mouse wheel zoom over map (§9.3)
        let (_wx, wy) = mouse_wheel();
        if can_map_gesture && wy.abs() > 0.001 {
            let (mx, my) = mouse_position();
            let mp = vec2(mx, my);
            if layout.map_rect.contains(mp) {
                let factor = if wy > 0.0 { 1.18 } else { 1.0 / 1.18 };
                self.zoom_around(mp, self.view.zoom * factor, layout.map_rect);
            }
        }

        if !self.touch_mode {
            self.ui_touch = None;
            self.active_touches.clear();
            let (mx, my) = mouse_position();
            let mp = vec2(mx, my);
            let pressed = is_mouse_button_pressed(MouseButton::Left);
            let down = is_mouse_button_down(MouseButton::Left);
            let released = is_mouse_button_released(MouseButton::Left);
            if pressed {
                self.press_at = Some(mp);
                self.panning_water = false;
                self.audio.start();
            }
            if down && can_map_gesture && self.view.zoom > 1.01 {
                if let Some(start_p) = self.press_at {
                    if !self.panning_water
                        && self.is_empty_water(&layout, start_p)
                        && start_p.distance(mp) >= 8.0
                    {
                        self.panning_water = true;
                    }
                    if self.panning_water {
                        self.view.pan += mp - self.prev_mouse_pos;
                        self.view.clamp_pan(layout.map_rect);
                    }
                }
            }
            self.prev_mouse_pos = mp;
            let consumed = self.panning_water;
            if released {
                self.panning_water = false;
            }
            self.ui.p = ui::Pointer {
                pos: mp,
                down,
                pressed,
                released,
                press_at: self.press_at,
                consumed,
                release_consumed: consumed,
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
                    if let Some(slot) = self.active_touches.iter_mut().find(|t| t.0 == id) {
                        slot.1 = p;
                    } else {
                        self.active_touches.push((id, p));
                    }
                    if self.active_touches.len() >= 2 {
                        let t0 = self.active_touches[0].1;
                        let t1 = self.active_touches[1].1;
                        self.pinch_prev = Some(((t0 + t1) * 0.5, t0.distance(t1)));
                        self.pinch_cooldown = true;
                        self.ui_touch = None;
                        self.press_at = None;
                        self.panning_water = false;
                        pressed = false;
                    } else if !self.pinch_cooldown && self.ui_touch.is_none() {
                        self.ui_touch = Some(id);
                        self.press_at = Some(p);
                        self.panning_water = false;
                        pressed = true;
                        pos = p;
                        self.audio.start();
                    }
                }
                Ph::Moved => {
                    if let Some(slot) = self.active_touches.iter_mut().find(|t| t.0 == id) {
                        slot.1 = p;
                    }
                    if self.active_touches.len() >= 2 {
                        let t0 = self.active_touches[0].1;
                        let t1 = self.active_touches[1].1;
                        let mid = (t0 + t1) * 0.5;
                        let dist = t0.distance(t1);
                        if can_map_gesture {
                            if let Some((pmid, pdist)) = self.pinch_prev {
                                if layout.map_rect.contains(mid) || layout.map_rect.contains(pmid) {
                                    self.view.pan += mid - pmid;
                                    if pdist > 6.0 && dist > 6.0 {
                                        let nz = (self.view.zoom * (dist / pdist)).clamp(1.0, 2.5);
                                        self.zoom_around(mid, nz, layout.map_rect);
                                    } else {
                                        self.view.clamp_pan(layout.map_rect);
                                    }
                                }
                            }
                        }
                        self.pinch_prev = Some((mid, dist));
                    } else if self.ui_touch == Some(id) {
                        if can_map_gesture && self.view.zoom > 1.01 {
                            if let Some(start_p) = self.press_at {
                                if !self.panning_water
                                    && self.is_empty_water(&layout, start_p)
                                    && start_p.distance(p) >= 8.0
                                {
                                    self.panning_water = true;
                                }
                                if self.panning_water {
                                    self.view.pan += p - self.touch_pos;
                                    self.view.clamp_pan(layout.map_rect);
                                }
                            }
                        }
                        pos = p;
                    }
                }
                Ph::Ended | Ph::Cancelled => {
                    self.active_touches.retain(|t| t.0 != id);
                    if self.active_touches.len() < 2 {
                        self.pinch_prev = None;
                    }
                    if self.active_touches.is_empty() {
                        self.pinch_cooldown = false;
                    }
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
        let consumed = self.panning_water || self.pinch_cooldown;
        if released {
            self.panning_water = false;
        }
        self.ui.p = ui::Pointer {
            pos,
            down: self.ui_touch.is_some(),
            pressed,
            released,
            press_at: self.press_at,
            consumed,
            release_consumed: consumed,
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
            ACT_SET_MAP => match arg {
                0 => "map_turku".into(),
                1 => "map_aland".into(),
                2 => "map_helsinki".into(),
                3 => "map_kvarken".into(),
                5 => "map_porvoo".into(),
                6 => "map_pettu".into(),
                _ => "map_random".into(),
            },
            ACT_RESUME => "resume".into(),
            ACT_DISCARD_SAVE => "discard_save".into(),
            ACT_TOGGLE_STANDINGS => "standings".into(),
            ACT_MARKET => {
                if arg == 0 {
                    "market_close".into()
                } else {
                    "market".into()
                }
            }
            ACT_BUY_MISSING => "buy_missing".into(),
            ACT_ZOOM => "zoom_reset".into(),
            ACT_MAP_RESEED => "map_reseed".into(),
            ACT_HELP_PAGE => {
                if arg > 0 {
                    "help_next".into()
                } else {
                    "help_prev".into()
                }
            }
            ACT_MOVE_DELTA => {
                if arg < 0 {
                    "move_dec".into()
                } else {
                    "move_inc".into()
                }
            }
            ACT_MOVE_CONFIRM => "move_confirm".into(),
            _ => return None,
        };
        Some(id)
    }

    fn resume_button_label(&self) -> Option<String> {
        let s = self.saved_game.as_ref()?;
        let diff = s.difficulty().unwrap_or(self.difficulty);
        Some(format!(
            "Resume · Round {} · {} · {}",
            s.round,
            s.map.id.display(),
            diff.name()
        ))
    }

    fn draw_area_selector(&mut self, ix: f32, y_top: f32, iw: f32, preview_h: f32) -> f32 {
        let gap = 5.0;
        let bh = 44.0;
        let bw3 = ((iw - gap * 2.0) / 3.0).floor();
        let is_rand = matches!(self.selected_map, MapId::Random(_));

        let fixed_maps = [
            ("map_turku", MapId::Turku, "Turku · 16"),
            ("map_aland", MapId::Aland, "Åland · 18"),
            ("map_helsinki", MapId::HelsinkiPorvoo, "Helsinki · 14"),
            ("map_kvarken", MapId::Kvarken, "Kvarken · 20"),
            ("map_porvoo", MapId::Porvoo, "Porvoo · 16"),
            ("map_pettu", MapId::Pettu, "Pettu · 16"),
        ];
        for (idx, (id, mid, lbl)) in fixed_maps.into_iter().enumerate() {
            let row = (idx / 3) as f32;
            let col = idx % 3;
            let w = if col == 2 {
                iw - 2.0 * (bw3 + gap)
            } else {
                bw3
            };
            let r = Rect::new(
                ix + col as f32 * (bw3 + gap),
                y_top + row * (bh + gap),
                w,
                bh,
            );
            if self.ui.button_toggle(id, r, lbl, self.selected_map == mid) {
                self.set_selected_map(mid, true);
                self.audio.play(Sfx::Click);
                self.log_state();
            }
        }
        let y2 = y_top + bh + gap;

        // Row 3: Random #seed (splits with New layout when Random selected)
        let y3 = y2 + bh + gap;
        let rand_lbl = format!("Random #{}", self.rseed);
        if is_rand {
            let bw2 = ((iw - gap) * 0.5).floor();
            let r_rd = Rect::new(ix, y3, bw2, bh);
            let r_re = Rect::new(ix + bw2 + gap, y3, iw - bw2 - gap, bh);
            if self.ui.button_toggle("map_random", r_rd, &rand_lbl, true) {
                self.audio.play(Sfx::Click);
            }
            if self.ui.button("map_reseed", r_re, "New layout", true) {
                self.reseed_random_map();
                self.audio.play(Sfx::Click);
                self.log_state();
            }
        } else {
            let r_rd = Rect::new(ix, y3, iw, bh);
            if self.ui.button_toggle("map_random", r_rd, &rand_lbl, false) {
                let rseed = self.rseed;
                self.set_selected_map(MapId::Random(rseed), true);
                self.audio.play(Sfx::Click);
                self.log_state();
            }
        }

        let py = y3 + bh + 8.0;
        let prev_r = Rect::new(ix, py, iw, preview_h);
        draw_map_preview(&self.setup_geom, &self.setup_map, prev_r, &self.ui.theme);

        let cap_y = prev_r.bottom() + 12.0;
        let cap = format!(
            "{} · {} · win with {}",
            self.setup_map.id.display(),
            plural(self.setup_map.len() as i32, "island"),
            self.setup_map.domination_target()
        );
        self.ui.text_fit(
            &cap,
            ix + iw * 0.5,
            cap_y,
            if self.is_desktop_wide() { 16.0 } else { 14.0 },
            iw,
            self.ui.theme.ink_dim,
            Align::Center,
        );
        cap_y + 12.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_title_resume_row(&mut self, x: f32, y: f32, w: f32, disc_w: f32, gap: f32, bh: f32) -> bool {
        let Some(res_lbl) = self.resume_button_label() else {
            return false;
        };
        let res_r = Rect::new(x, y, w - disc_w - gap, bh);
        let disc_r = Rect::new(res_r.right() + gap, y, disc_w, bh);
        if self.ui.button_primary("resume", res_r, &res_lbl, true) {
            self.resume_save();
        }
        if self.ui.button("discard_save", disc_r, "Discard", true) {
            self.clear_save();
            self.audio.play(Sfx::Click);
            self.log_state();
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_title_match_controls(
        &mut self,
        x: f32,
        mut y: f32,
        w: f32,
        show_headers: bool,
        hdr_off: f32,
        hdr_step: f32,
        lbl_sz: f32,
        desc_sz: f32,
        step_gap: f32,
        after_diff_gap: f32,
        after_desc_gap: f32,
        help_w: f32,
    ) -> f32 {
        let bh = 44.0;
        let gap = 6.0;
        if show_headers {
            self.ui
                .text("Rivals", x, y + hdr_off, lbl_sz, self.ui.theme.ink_dim, Align::Left);
            y += hdr_step;
        }
        let bw3 = ((w - gap * 2.0) / 3.0).floor();
        for (i, (id, lbl, cnt)) in [("ais_1", "1 AI", 1usize), ("ais_2", "2 AI", 2), ("ais_3", "3 AI", 3)]
            .into_iter()
            .enumerate()
        {
            let r = Rect::new(x + i as f32 * (bw3 + gap), y, bw3, bh);
            if self.ui.button_toggle(id, r, lbl, self.ai_count == cnt) {
                self.ai_count = cnt;
                self.persist_settings();
                self.audio.play(Sfx::Click);
                self.log_state();
            }
        }
        y += bh + step_gap;

        if show_headers {
            self.ui.text(
                "Difficulty",
                x,
                y + hdr_off,
                lbl_sz,
                self.ui.theme.ink_dim,
                Align::Left,
            );
            y += hdr_step;
        }
        let bw4 = ((w - gap * 3.0) / 4.0).floor();
        for (i, (id, d)) in ["diff_0", "diff_1", "diff_2", "diff_3"]
            .into_iter()
            .zip(AiDifficulty::ALL)
            .enumerate()
        {
            let r = Rect::new(x + i as f32 * (bw4 + gap), y, bw4, bh);
            if self.ui.button_toggle(id, r, d.name(), self.difficulty == d) {
                self.difficulty = d;
                self.persist_settings();
                self.audio.play(Sfx::Click);
                self.log_state();
            }
        }
        y += bh + after_diff_gap;
        self.ui.text_fit(
            self.difficulty.description(),
            x,
            y,
            desc_sz,
            w,
            self.ui.theme.ink_dim,
            Align::Left,
        );
        y += after_desc_gap;

        let start_lbl = if self.saved_game.is_some() {
            "New Match"
        } else {
            "Start Match"
        };
        let mute_w = 46.0;
        let start_w = (w - mute_w - help_w - gap * 2.0).max(110.0);
        let sr = Rect::new(x, y, start_w, 46.0);
        let hr = Rect::new(sr.right() + gap, y, help_w, 46.0);
        let mr = Rect::new(hr.right() + gap, y, mute_w, 46.0);
        let start_clicked = if self.saved_game.is_some() {
            self.ui.button("start", sr, start_lbl, true)
        } else {
            self.ui.button_primary("start", sr, start_lbl, true)
        };
        if start_clicked {
            self.start_match();
        }
        if self.ui.button("help", hr, "How to Play", true) {
            self.help_open = true;
            self.help_page = 0;
            self.audio.play(Sfx::Click);
            self.log_state();
        }
        let muted = self.audio.muted;
        if self.ui.button_raw("mute", mr, true, muted, false) {
            self.toggle_mute();
        }
        draw_speaker_icon(mr, self.ui.theme.ink, muted, self.ui.theme.red);
        y + 58.0
    }

    fn draw_title(&mut self) {
        let sw = screen_width();
        let sh = screen_height();
        let layout = Layout::full_bleed(sw, sh);
        {
            let st = MapDrawState {
                gs: &self.setup_preview_gs,
                geom: &self.setup_geom,
                view: MapView::default(),
                zoom_bucket: 2,
                selected: None,
                cursor: None,
                focused_island: None,
                battle_pair: None,
                popups: &[],
                highlight: None,
                time: self.time,
                waves_frozen: self.waves_frozen(),
                backdrop_only: true,
            };
            draw_map(&mut self.ui, &mut self.bg_cache, &layout, &st);
        }
        self.ui.buttons.clear();

        let veil = if self.ui.theme.dark {
            Color::new(0.02, 0.05, 0.10, 0.28)
        } else {
            Color::new(0.06, 0.16, 0.28, 0.14)
        };
        draw_rectangle(0.0, 0.0, sw, sh, veil);

        let landscape_short = sw >= 700.0 && sh < 500.0;
        let two_col = landscape_short || (sw >= 1100.0 && sh >= 700.0);
        let desk = self.is_desktop_wide();
        let has_save = self.saved_game.is_some();
        let has_best = self.best.wins > 0;

        if two_col {
            let cw = if landscape_short {
                (sw * 0.94).round().min(sw - 16.0)
            } else {
                800.0f32.min(sw - 32.0)
            };
            let ch = if landscape_short {
                (sh - 16.0).min(376.0)
            } else if has_save {
                482.0
            } else {
                448.0
            };
            let card = Rect::new(
                ((sw - cw) * 0.5).round(),
                ((sh - ch) * 0.5).max(6.0).round(),
                cw,
                ch,
            );
            self.ui.panel(card);

            let pad = if landscape_short { 12.0 } else { 20.0 };
            let ix = card.x + pad;
            let iw = card.w - pad * 2.0;
            let top_cy = card.y + if landscape_short { 20.0 } else { 28.0 };

            let title_sz = if landscape_short { 24.0 } else { 32.0 };
            self.ui
                .text("Saaristo", ix, top_cy, title_sz, self.ui.theme.ink, Align::Left);
            let tw = self.ui.text_size("Saaristo", title_sz).x;
            let pill_r = self
                .ui
                .pill("Preview", ix + tw + 10.0, top_cy, 14.0, Align::Left);
            self.ui.text(
                &format!("v{VERSION}"),
                pill_r.right() + 10.0,
                top_cy,
                if desk { 16.0 } else { 14.0 },
                self.ui.theme.ink_dim,
                Align::Left,
            );

            if has_best {
                let rec = self.best_record_line();
                self.ui.text_fit(
                    &rec,
                    ix + iw,
                    top_cy,
                    if desk { 16.0 } else { 14.0 },
                    iw * 0.48,
                    self.ui.theme.gold,
                    Align::Right,
                );
            }

            let col_gap = if landscape_short { 14.0 } else { 22.0 };
            let left_w = ((iw - col_gap) * if landscape_short { 0.48 } else { 0.50 }).floor();
            let right_x = ix + left_w + col_gap;
            let right_w = iw - left_w - col_gap;
            let body_top = card.y + if landscape_short { 40.0 } else { 58.0 };

            let prev_h = if landscape_short {
                (card.bottom() - body_top - 182.0).clamp(100.0, 140.0)
            } else {
                194.0
            };
            self.draw_area_selector(ix, body_top, left_w, prev_h);

            let mut ry = body_top;
            let step_gap = if landscape_short { 8.0 } else { 14.0 };
            if self.draw_title_resume_row(right_x, ry, right_w, 82.0, 6.0, 44.0) {
                ry += 44.0 + step_gap;
            }
            self.draw_title_match_controls(
                right_x,
                ry,
                right_w,
                !landscape_short,
                7.0,
                20.0,
                16.0,
                if desk { 16.0 } else { 14.0 },
                step_gap,
                12.0,
                if landscape_short { 14.0 } else { 20.0 },
                if landscape_short { 96.0 } else { 126.0 },
            );
        } else {
            let tablet = sw >= 620.0;
            let cw = if tablet {
                560.0f32.min(sw - 24.0)
            } else {
                sw - 12.0
            };
            let prev_h = if tablet { 180.0 } else { 110.0 };
            let mut ch: f32 = if tablet { 644.0 } else { 574.0 };
            if has_save {
                ch += 52.0;
            }
            if has_best {
                ch += 22.0;
            }
            ch = ch.min(sh - 12.0);
            let card = Rect::new(
                ((sw - cw) * 0.5).round(),
                ((sh - ch) * 0.5).max(6.0).round(),
                cw,
                ch,
            );
            self.ui.panel(card);

            let pad = if tablet { 18.0 } else { 10.0 };
            let ix = card.x + pad;
            let iw = card.w - pad * 2.0;
            let mut y = card.y + if tablet { 26.0 } else { 22.0 };

            let title_sz = if tablet { 32.0 } else { 24.0 };
            self.ui
                .text("Saaristo", ix, y, title_sz, self.ui.theme.ink, Align::Left);
            let tw = self.ui.text_size("Saaristo", title_sz).x;
            self.ui
                .pill("Preview", ix + tw + 8.0, y, 14.0, Align::Left);
            self.ui.text(
                &format!("v{VERSION}"),
                ix + iw,
                y,
                if tablet { 16.0 } else { 14.0 },
                self.ui.theme.ink_dim,
                Align::Right,
            );
            y += if tablet { 24.0 } else { 20.0 };

            if self.draw_title_resume_row(ix, y, iw, 80.0, 6.0, 44.0) {
                y += 44.0 + 8.0;
            }

            y = self.draw_area_selector(ix, y, iw, prev_h);
            y += if tablet { 8.0 } else { 4.0 };

            let lbl_sz = if tablet { 16.0 } else { 14.0 };
            y = self.draw_title_match_controls(
                ix,
                y,
                iw,
                true,
                6.0,
                18.0,
                lbl_sz,
                lbl_sz,
                if tablet { 10.0 } else { 6.0 },
                11.0,
                15.0,
                if tablet { 136.0 } else { 108.0 },
            );

            if has_best {
                let rec = self.best_record_line();
                self.ui.text_fit(
                    &rec,
                    card.x + card.w * 0.5,
                    y.min(card.bottom() - 12.0),
                    lbl_sz,
                    iw,
                    self.ui.theme.gold,
                    Align::Center,
                );
            }
        }

        let ver_sz = if desk { 16.0 } else { 14.0 };
        let ver_h = if desk { 24.0 } else { 22.0 };
        let ver = format!("v{VERSION} · {GIT_SHA}");
        let vw = self.ui.text_size(&ver, ver_sz).x + 14.0;
        let vx = 8.0;
        let vy = sh - 14.0;
        draw_rectangle(vx - 4.0, vy - ver_h * 0.5, vw, ver_h, self.ui.theme.panel);
        self.ui
            .text(&ver, vx + 3.0, vy, ver_sz, self.ui.theme.ink_dim, Align::Left);
    }

    fn best_record_line(&self) -> String {
        if self.best.best_rounds > 0 {
            format!(
                "Best: {} mk · fastest dom R{} · {}",
                self.best.best_wealth,
                self.best.best_rounds,
                plural(self.best.wins as i32, "win")
            )
        } else {
            format!(
                "Best: {} mk · {}",
                self.best.best_wealth,
                plural(self.best.wins as i32, "win")
            )
        }
    }

    fn poll_map_tap(&mut self) {
        if self.screen != Screen::Game
            || self.help_open
            || !self.ui.p.released
            || self.ui.p.consumed
        {
            return;
        }
        let layout = self.current_layout();
        let Some(start_pos) = self.ui.p.press_at else {
            return;
        };
        if start_pos.distance(self.ui.p.pos) >= 16.0 {
            return;
        }

        // Dismiss standings sheet when tapping outside it
        if self.standings_open {
            if let Some(sr) = self.standings_sheet_rect {
                if !sr.contains(self.ui.p.pos) && layout.map_rect.contains(self.ui.p.pos) {
                    self.ui.p.consumed = true;
                    self.toggle_standings();
                    return;
                }
                if sr.contains(self.ui.p.pos) {
                    self.ui.p.consumed = true;
                    return;
                }
            }
        }

        if !layout.map_rect.contains(self.ui.p.pos) || !layout.map_rect.contains(start_pos) {
            return;
        }

        // Check Fit / zoom_reset button area before islands
        if self.view.zoom > 1.05 {
            let zr = Rect::new(layout.map_rect.x + 8.0, layout.map_rect.y + 8.0, 44.0, 44.0);
            if zr.contains(self.ui.p.pos) {
                return;
            }
        }

        let end_hit =
            layout.hit_test_island(&self.gs.map, &self.game_geom, self.view, self.ui.p.pos);
        let start_hit =
            layout.hit_test_island(&self.gs.map, &self.game_geom, self.view, start_pos);

        if let (Some(id_end), Some(id_start)) = (end_hit, start_hit) {
            if id_end == id_start {
                self.ui.p.consumed = true;
                self.on_island_tap(id_end);
                return;
            }
        }

        // Double-tap on empty water resets zoom (§9.4)
        if end_hit.is_none() {
            if let Some((prev_t, prev_p)) = self.last_water_tap {
                if self.time - prev_t <= 0.35
                    && prev_p.distance(self.ui.p.pos) <= 28.0
                    && self.view.zoom > 1.01
                {
                    self.reset_view();
                    self.last_water_tap = None;
                    return;
                }
            }
            self.last_water_tap = Some((self.time, self.ui.p.pos));
        }
    }

    fn draw_game(&mut self) {
        let layout = self.current_layout();
        let focused_id = self.focused_control_id();
        let focused_island = focused_id
            .as_deref()
            .and_then(|s| s.strip_prefix("island_"))
            .and_then(|n| n.parse::<usize>().ok());
        let battle_pair = self.battle.as_ref().map(|b| (b.res.from, b.res.to));

        // 1. Archipelago map
        {
            let st = MapDrawState {
                gs: &self.gs,
                geom: &self.game_geom,
                view: self.view,
                zoom_bucket: self.terrain_zoom_bucket,
                selected: self.selected,
                cursor: self.cursor,
                focused_island,
                battle_pair,
                popups: &self.popups,
                highlight: self.highlight.as_ref(),
                time: self.time,
                waves_frozen: self.waves_frozen(),
                backdrop_only: false,
            };
            draw_map(&mut self.ui, &mut self.game_cache, &layout, &st);
        }

        // Fit / zoom_reset button at map top-left when zoomed in (§9.4)
        if self.view.zoom > 1.05 {
            let zr = Rect::new(layout.map_rect.x + 8.0, layout.map_rect.y + 8.0, 44.0, 44.0);
            if self
                .ui
                .button_raw_labeled("zoom_reset", zr, true, false, false, "Fit")
            {
                self.reset_view();
                self.audio.play(Sfx::Click);
            }
            draw_zoom_reset_icon(zr, self.ui.theme.ink);
        }

        // 2. Top HUD bar + Standings strip
        self.draw_top_bar(&layout);

        // 3. Dock panel
        self.draw_dock(&layout);

        // 4. Optional Standings Sheet overlay (§7.3)
        if self.standings_open {
            self.draw_standings_sheet(&layout);
        } else {
            self.standings_sheet_rect = None;
        }
    }

    fn draw_standings_strip(&mut self, r: Rect) {
        let theme = self.ui.theme;
        let open = self.standings_open;
        if self
            .ui
            .button_raw_labeled("standings", r, true, open, false, "Standings")
        {
            self.toggle_standings();
        }
        let n = self.gs.players.len().max(1);
        let gap = 4.0;
        let cw = ((r.w - 8.0 - gap * (n as f32 - 1.0)) / n as f32).floor();
        let ch = (r.h - 10.0).clamp(24.0, 32.0);
        let cy = r.y + r.h * 0.5;
        let compact = cw < 105.0;

        for (i, p) in self.gs.players.iter().enumerate() {
            let cx = r.x + 4.0 + i as f32 * (cw + gap);
            let cr = Rect::new(cx, (cy - ch * 0.5).round(), cw, ch);
            draw_rectangle(cr.x, cr.y, cr.w, cr.h, theme.panel_alt);
            let pcol = theme.player_color(Some(p.id));
            draw_rectangle(cr.x, cr.y, 4.0, cr.h, pcol);
            let is_cur = self.gs.current == i;
            draw_rectangle_lines(
                cr.x,
                cr.y,
                cr.w,
                cr.h,
                if is_cur { 2.0 } else { 1.0 },
                if is_cur { theme.accent } else { theme.border },
            );

            let isl = self.gs.owned_count(p.id);
            let w = self.gs.wealth(p.id);
            let txt = if p.eliminated {
                format!("{} out", p.badge)
            } else if compact {
                format!("{} {isl}·{w}", p.badge)
            } else {
                format!("{} {isl} isl · {w} mk", p.badge)
            };
            self.ui.text_fit(
                &txt,
                cr.x + 8.0,
                cy,
                if self.is_desktop_wide() { 16.0 } else { 14.0 },
                (cr.w - 11.0).max(24.0),
                if p.eliminated { theme.ink_dim } else { theme.ink },
                Align::Left,
            );
        }
    }

    fn draw_standings_sheet(&mut self, layout: &Layout) {
        let theme = self.ui.theme;
        let sw = screen_width();
        let sh = screen_height();
        let top_y = layout.top_rect.bottom();
        let w = if sw >= 680.0 {
            540.0f32.min(sw - 16.0)
        } else {
            sw
        };
        let x = ((sw - w) * 0.5).round();
        let row_h = 54.0;
        let want_h = 46.0 + self.gs.players.len() as f32 * (row_h + 6.0) + 12.0;
        let h = want_h.min(sh * 0.60).round();
        let sr = Rect::new(x, top_y, w, h);
        self.standings_sheet_rect = Some(sr);

        // Consume pointer presses inside the sheet so underlying islands don't register clicks
        if self.ui.p.pressed && sr.contains(self.ui.p.pos) {
            self.ui.p.consumed = true;
        }
        self.ui.panel(sr);

        let ix = sr.x + 12.0;
        let iw = sr.w - 24.0;
        let dom = self.gs.domination_target();
        let me_marks = self.gs.players[0].marks;
        let me_goods = self.gs.players[0].goods;
        let owned0 = self.gs.owned_count(0);
        let hdr_sz = if self.is_desktop_wide() { 15.0 } else { 14.0 };
        let hdr_cy = sr.y + 20.0;
        let left_hdr = format!("Standings · {me_marks} mk ·");
        self.ui
            .text_bold(&left_hdr, ix, hdr_cy, hdr_sz, theme.ink, Align::Left);
        let mut gx = ix + self.ui.text_size_bold(&left_hdr, hdr_sz).x + 8.0;
        let icon_r = if self.is_desktop_wide() { 8.2 } else { 7.6 };
        for g in Good::ALL {
            let qty = me_goods[g.idx()];
            let qs = qty.to_string();
            let tip = format!("{}: {qty}", g.name());
            gx += self
                .ui
                .good_pair(g, &qs, gx, hdr_cy, hdr_sz, icon_r, theme.ink, true, Some(tip))
                + 7.0;
        }
        let dom_hdr = format!("Win {owned0}/{dom}");
        if gx + self.ui.text_size(&dom_hdr, 14.0).x <= ix + iw {
            self.ui
                .text(&dom_hdr, ix + iw, hdr_cy, 14.0, theme.ink_dim, Align::Right);
        }

        let mut y = sr.y + 38.0;
        for p in &self.gs.players {
            if y + row_h > sr.bottom() - 4.0 {
                break;
            }
            let rr = Rect::new(ix, y, iw, row_h);
            self.ui.card(rr);
            let pcol = theme.player_color(Some(p.id));
            draw_rectangle(rr.x, rr.y, 5.0, rr.h, pcol);

            let isl = self.gs.owned_count(p.id);
            let units = self.gs.total_units(p.id);
            let (m_val, g_val, i_val, tot_w) = self.gs.wealth_breakdown(p.id);

            let top_l = if p.eliminated {
                format!("[{}] {} · out", p.badge, p.name)
            } else {
                format!(
                    "[{}] {} · {} · {}",
                    p.badge,
                    p.name,
                    plural(isl as i32, "island"),
                    plural(units, "unit")
                )
            };
            self.ui.text_fit(
                &top_l,
                rr.x + 11.0,
                rr.y + 16.0,
                14.0,
                rr.w * 0.62,
                theme.ink,
                Align::Left,
            );

            // Domination progress bar on top-right
            let bar_w = 82.0f32.min(rr.w * 0.28);
            let bar_x = rr.right() - bar_w - 8.0;
            let bar_r = Rect::new(bar_x, rr.y + 8.0, bar_w, 15.0);
            draw_rectangle(bar_r.x, bar_r.y, bar_r.w, bar_r.h, theme.btn_disabled);
            let fill_w = (bar_r.w * (isl as f32 / dom.max(1) as f32)).clamp(0.0, bar_r.w);
            draw_rectangle(bar_r.x, bar_r.y, fill_w, bar_r.h, pcol);
            draw_rectangle_lines(bar_r.x, bar_r.y, bar_r.w, bar_r.h, 1.0, theme.border);
            let prog_txt = format!("{isl}/{dom}");
            self.ui.text(
                &prog_txt,
                bar_x - 6.0,
                rr.y + 16.0,
                14.0,
                theme.ink_dim,
                Align::Right,
            );

            let bot_l = format!("{m_val} mk + {g_val} goods + {i_val} isl = {tot_w} mk");
            self.ui.text_fit(
                &bot_l,
                rr.x + 11.0,
                rr.y + 38.0,
                14.0,
                rr.w - 18.0,
                theme.ink_dim,
                Align::Left,
            );
            y += row_h + 6.0;
        }
    }

    fn draw_top_bar(&mut self, layout: &Layout) {
        let tr = layout.top_rect;
        let theme = self.ui.theme;
        draw_rectangle(tr.x, tr.y, tr.w, tr.h, theme.panel);
        draw_line(tr.x, tr.bottom(), tr.right(), tr.bottom(), 1.5, theme.border);

        let btn_s = 44.0;
        let btn_pad = if tr.w < 400.0 { 4.0 } else { 6.0 };
        let mute_r = Rect::new(tr.right() - btn_s - btn_pad, tr.y + 2.0, btn_s, btn_s);
        let help_r = Rect::new(mute_r.x - btn_s - btn_pad, tr.y + 2.0, btn_s, btn_s);

        if self.ui.button("help", help_r, "?", true) {
            self.help_open = !self.help_open;
            self.help_page = 0;
            self.audio.play(Sfx::Click);
            self.log_state();
        }
        let muted = self.audio.muted;
        if self.ui.button_raw("mute", mute_r, true, muted, false) {
            self.toggle_mute();
        }
        draw_speaker_icon(mute_r, theme.ink, muted, theme.red);

        let is_human_turn = self.gs.current == 0;
        let me_marks = self.gs.players[0].marks;
        let me_goods = self.gs.players[0].goods;
        let round = self.gs.round;
        let max_rounds = self.gs.max_rounds;
        let phase_name = self.gs.phase.name();
        let cur_id = self.gs.current_player().id;
        let cur_badge = self.gs.current_player().badge;
        let cur_name = self.gs.current_player().name.clone();
        let turn_col = if is_human_turn {
            theme.ink
        } else {
            theme.player_color(Some(cur_id))
        };

        let draw_hud_status = |ui: &mut Ui, x0: f32, cy: f32, max_w: f32, sz: f32, icon_r: f32| {
            if is_human_turn {
                let gap = if max_w < 265.0 { 5.0 } else { 7.0 };
                let sep = if max_w < 265.0 { 7.0 } else { 10.0 };
                let mut goods_w = 0.0f32;
                for (gi, g) in Good::ALL.into_iter().enumerate() {
                    let qs = me_goods[g.idx()].to_string();
                    goods_w += icon_r * 2.0 + 3.0 + ui.text_size_bold(&qs, sz).x;
                    if gi < 2 {
                        goods_w += gap;
                    }
                }
                let pref_budget = (max_w - goods_w - sep).max(84.0);
                let full_prefix = format!("R{round}/{max_rounds} · {phase_name} · {me_marks} mk");
                let prefix = if ui.text_size_bold(&full_prefix, sz).x <= pref_budget {
                    full_prefix
                } else {
                    format!("R{round}/{max_rounds} {phase_name} · {me_marks} mk")
                };
                ui.text_fit_bold(&prefix, x0, cy, sz, pref_budget, turn_col, Align::Left);
                let drawn_pw = ui.text_size_bold(&prefix, sz).x.min(pref_budget);
                let mut gx = x0 + drawn_pw + sep;
                for g in Good::ALL {
                    let qty = me_goods[g.idx()];
                    let qs = qty.to_string();
                    let tip = format!("{}: {qty}", g.name());
                    gx += ui.good_pair(g, &qs, gx, cy, sz, icon_r, theme.ink, true, Some(tip)) + gap;
                }
            } else {
                let ai_str = format!("R{round}/{max_rounds} · [{cur_badge}] {cur_name}'s turn");
                ui.text_fit_bold(&ai_str, x0, cy, sz, max_w, turn_col, Align::Left);
            }
        };

        if tr.w < 620.0 {
            let x0 = if tr.w < 400.0 { 6.0 } else { 8.0 };
            let avail_w = (help_r.x - x0 - 4.0).max(80.0);
            let sz = if tr.w >= 400.0 { 15.0 } else { 14.0 };
            let icon_r = if tr.w >= 400.0 { 8.2 } else { 7.3 };
            draw_hud_status(&mut self.ui, x0, tr.y + 23.0, avail_w, sz, icon_r);
            let strip_r = Rect::new(4.0, tr.y + 44.0, tr.w - 8.0, 44.0);
            self.draw_standings_strip(strip_r);
        } else {
            let desk = self.is_desktop_wide();
            let cy = tr.y + tr.h * 0.5;
            let status_w = (tr.w * 0.43).clamp(256.0, 440.0);
            let sz = if desk { 17.0 } else { 15.0 };
            let icon_r = if desk { 8.8 } else { 8.2 };
            draw_hud_status(&mut self.ui, 12.0, cy, status_w, sz, icon_r);
            let strip_x = 18.0 + status_w;
            let strip_w = (help_r.x - strip_x - 8.0).max(160.0);
            let strip_r = Rect::new(strip_x, (cy - 22.0).round(), strip_w, 44.0);
            self.draw_standings_strip(strip_r);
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
            self.last_battle_dice_rects.clear();
            self.draw_dock_ai(dr, layout.side_dock);
            return;
        }

        if self.battle.is_some() || self.gs.pending_move.is_some() {
            self.draw_dock_battle(dr, layout.side_dock);
            return;
        }
        self.last_battle_dice_rects.clear();

        match self.gs.phase {
            Phase::Produce => self.draw_dock_produce(dr, layout.side_dock),
            Phase::Trade => self.draw_dock_trade(dr, layout.side_dock),
            Phase::Conquer => self.draw_dock_conquer(dr, layout.side_dock),
        }
    }

    fn draw_standings_box(&self, ix: f32, top_y: f32, iw: f32, bottom_limit: f32) -> bool {
        let wide = iw >= 360.0;
        let row_h = if wide { 34.0 } else { 28.0 };
        let row_step = if wide { 38.0 } else { 32.0 };
        let hdr_off = 26.0;
        let rows = self.gs.players.len() as f32;
        let needed = hdr_off + rows * row_step;
        if bottom_limit - top_y < needed + 4.0 {
            return false;
        }
        let theme = self.ui.theme;
        let hdr_sz = if wide { 18.0 } else { 15.0 };
        let row_sz = if wide { 18.0 } else { 15.0 };
        self.ui.text(
            "ARCHIPELAGO STANDINGS",
            ix,
            top_y + 11.0,
            hdr_sz,
            theme.ink_dim,
            Align::Left,
        );
        let mut order: Vec<u8> = self.gs.players.iter().map(|p| p.id).collect();
        sort_by_key(&mut order, |&a| std::cmp::Reverse(self.gs.wealth(a)));
        let mut y = top_y + hdr_off;
        for pid in order {
            let p = &self.gs.players[pid as usize];
            let rr = Rect::new(ix, y, iw, row_h);
            self.ui.card(rr);
            draw_rectangle(rr.x, rr.y, 5.0, rr.h, theme.player_color(Some(pid)));
            let left = format!("[{}] {}", p.badge, p.name);
            let right = if p.eliminated {
                "out".to_string()
            } else {
                format!(
                    "{} isl · {}u · {} mk",
                    self.gs.owned_count(pid),
                    self.gs.total_units(pid),
                    self.gs.wealth(pid)
                )
            };
            self.ui.text(
                &left,
                rr.x + 12.0,
                rr.y + rr.h * 0.5,
                row_sz,
                theme.ink,
                Align::Left,
            );
            let lw = self.ui.text_size(&left, row_sz).x;
            self.ui.text_fit(
                &right,
                rr.right() - 10.0,
                rr.y + rr.h * 0.5,
                row_sz,
                (rr.w - lw - 26.0).max(80.0),
                if p.eliminated { theme.ink_dim } else { theme.ink },
                Align::Right,
            );
            y += row_step;
        }
        true
    }

    fn inner_dock_span(&self, dr: Rect, side_dock: bool) -> (f32, f32) {
        let desk = side_dock && self.is_desktop_wide() && dr.w >= 380.0;
        let pad = if desk { 14.0 } else { 10.0 };
        let iw = if side_dock {
            dr.w - pad * 2.0
        } else {
            (dr.w - pad * 2.0).min(560.0)
        };
        let ix = (dr.x + (dr.w - iw) * 0.5).round();
        (ix, iw)
    }

    fn draw_dock_ai(&mut self, dr: Rect, side_dock: bool) {
        let theme = self.ui.theme;
        let desk = side_dock && self.is_desktop_wide() && dr.w >= 380.0;
        let (ix, iw) = self.inner_dock_span(dr, side_dock);

        let cur = self.gs.current_player();
        let col = theme.player_color(Some(cur.id));
        self.ui.text_fit(
            &format!(
                "[{}] {} is playing ({})",
                cur.badge,
                cur.name,
                self.gs.phase.name()
            ),
            ix,
            dr.y + 20.0,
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
        self.ui.text_fit(
            status,
            ix,
            dr.y + 44.0,
            if desk { 18.0 } else { 15.0 },
            iw,
            theme.ink,
            Align::Left,
        );

        let mut last_content_y = dr.y + 56.0;
        if let Some(b) = self.ai_step.as_ref().and_then(|s| s.last_battle.as_ref()) {
            let sum = format!(
                "{} vs {}: att -{}, def -{}",
                self.gs.map.islands[b.from].name,
                self.gs.map.islands[b.to].name,
                b.att_loss,
                b.def_loss
            );
            self.ui.text_fit(
                &sum,
                ix,
                dr.y + 66.0,
                if desk { 16.0 } else { 15.0 },
                iw,
                theme.ink_dim,
                Align::Left,
            );
            last_content_y = dr.y + 76.0;
        }

        let skip_r = Rect::new(ix, dr.bottom() - 48.0 - 8.0, iw, 48.0);
        if side_dock && self.draw_standings_box(ix, last_content_y + 12.0, iw, skip_r.y - 10.0) {
            self.dock_slack_px = 0;
        } else {
            self.dock_slack_px = (skip_r.y - last_content_y).max(0.0).round() as i32;
        }
        if self
            .ui
            .button_primary("skip_ai", skip_r, "Skip AI (Space)", true)
        {
            self.skip_all_ai_turns();
        }
    }

    fn draw_move_in_card(&mut self, ix: f32, move_top: f32, iw: f32, btn_y: f32) -> f32 {
        let Some(pm) = self.gs.pending_move else {
            return move_top;
        };
        let theme = self.ui.theme;
        let card_h = (btn_y - move_top - 6.0).clamp(80.0, 108.0);
        let mr = Rect::new(ix, move_top, iw, card_h);
        self.ui.card(mr);

        let from_name = self.gs.map.islands[pm.from].name.clone();
        let to_name = self.gs.map.islands[pm.to].name.clone();
        let stay = self.gs.islands[pm.from].units;
        let cap = self.gs.capacity(pm.to);
        let total = stay + pm.moved_in;
        let minus_rsn = pm.minus_block();
        let plus_rsn = pm.plus_block(total, cap);

        let line1 = format!(
            "{from_name}: {stay} stay  —  {to_name}: {}/{cap}",
            pm.moved_in
        );
        self.ui.text_fit_bold(
            &line1,
            mr.x + mr.w * 0.5,
            mr.y + 13.0,
            15.0,
            iw - 14.0,
            theme.ink,
            Align::Center,
        );

        let step_h = 44.0;
        let step_y = (mr.y + (card_h - step_h) * 0.5 + 1.0).round();
        let step_w = 56.0;
        let dec_r = Rect::new(mr.x + 10.0, step_y, step_w, step_h);
        let inc_r = Rect::new(mr.right() - step_w - 10.0, step_y, step_w, step_h);

        let dec_clicked = self
            .ui
            .button_raw_labeled("move_dec", dec_r, minus_rsn.is_none(), false, false, "−");
        self.ui.text_bold(
            "−",
            dec_r.center().x,
            dec_r.center().y,
            20.0,
            if minus_rsn.is_none() {
                theme.ink
            } else {
                theme.ink_dim
            },
            Align::Center,
        );
        if dec_clicked {
            self.adjust_pending_move(-1);
        }

        let inc_clicked = self
            .ui
            .button_raw_labeled("move_inc", inc_r, plus_rsn.is_none(), false, false, "+");
        self.ui.text_bold(
            "+",
            inc_r.center().x,
            inc_r.center().y,
            20.0,
            if plus_rsn.is_none() {
                theme.ink
            } else {
                theme.ink_dim
            },
            Align::Center,
        );
        if inc_clicked {
            self.adjust_pending_move(1);
        }

        let mid_txt = format!("Move {}", plural(pm.moved_in, "unit"));
        self.ui.text_fit_bold(
            &mid_txt,
            mr.x + mr.w * 0.5,
            step_y + step_h * 0.5,
            17.0,
            (inc_r.x - dec_r.right() - 10.0).max(60.0),
            theme.ink,
            Align::Center,
        );

        let (foot_txt, foot_col) = if self.hint_t > 0.0 && !self.hint_msg.is_empty() {
            (self.hint_msg.clone(), theme.gold)
        } else if let (Some(m_r), Some(p_r)) = (minus_rsn, plus_rsn.as_deref()) {
            (format!("{m_r} · {p_r}"), theme.ink_dim)
        } else if let Some(p_r) = plus_rsn {
            (format!("+ limit: {p_r}"), theme.ink_dim)
        } else if let Some(m_r) = minus_rsn {
            (format!("− limit: {m_r}"), theme.ink_dim)
        } else {
            ("Tap islands or − / + to adjust".to_string(), theme.ink_dim)
        };
        self.ui.text_fit(
            &foot_txt,
            mr.x + mr.w * 0.5,
            mr.bottom() - 10.0,
            14.0,
            iw - 14.0,
            foot_col,
            Align::Center,
        );

        mr.bottom()
    }

    fn draw_dock_battle(&mut self, dr: Rect, side_dock: bool) {
        let theme = self.ui.theme;
        let desk = side_dock && self.is_desktop_wide() && dr.w >= 380.0;
        let (ix, iw) = self.inner_dock_span(dr, side_dock);
        let btn_h = 48.0;
        let btn_y = dr.bottom() - btn_h - 8.0;

        // Resumed mid-conquest move-in step (`self.battle` is None, `self.gs.pending_move` is Some)
        if self.battle.is_none() {
            self.last_battle_dice_rects.clear();
            let Some(pm) = self.gs.pending_move else {
                return;
            };
            let hdr = format!("{} conquered! Move troops", self.gs.map.islands[pm.to].name);
            self.ui.text_fit_bold(
                &hdr,
                ix,
                dr.y + 18.0,
                if desk { 20.0 } else { 16.0 },
                iw,
                theme.green,
                Align::Left,
            );
            let card_bot = self.draw_move_in_card(ix, dr.y + 32.0, iw, btn_y);
            if side_dock && self.draw_standings_box(ix, card_bot + 14.0, iw, btn_y - 10.0) {
                self.dock_slack_px = 0;
            } else {
                self.dock_slack_px = (btn_y - card_bot).max(0.0).round() as i32;
            }
            let confirm_r = Rect::new(ix, btn_y, iw, btn_h);
            if self
                .ui
                .button_primary("move_confirm", confirm_r, "Confirm", true)
            {
                self.confirm_pending_move();
            }
            return;
        }

        let b_state = self.battle.as_ref().unwrap();
        let res = b_state.res.clone();
        let rolling = b_state.roll_t > 0.0;
        let show_move_step = !rolling && self.gs.pending_move.is_some();

        let (def_name, def_badge) = match res.defender {
            Some(d) => {
                let pl = &self.gs.players[d as usize];
                (pl.name.as_str(), pl.badge)
            }
            None => ("Neutral", '·'),
        };
        let header = if rolling {
            format!(
                "Battle: {} vs {} ({})",
                self.gs.map.islands[res.from].name, self.gs.map.islands[res.to].name, def_name
            )
        } else if show_move_step {
            format!("{} conquered! Move troops", self.gs.map.islands[res.to].name)
        } else if res.conquered {
            format!("{} conquered!", self.gs.map.islands[res.to].name)
        } else {
            format!(
                "{} (Y {}) vs {} ({} {})",
                self.gs.map.islands[res.from].name,
                res.att_remaining,
                self.gs.map.islands[res.to].name,
                def_badge,
                res.def_remaining
            )
        };
        self.ui.text_fit_bold(
            &header,
            ix,
            dr.y + 17.0,
            if desk { 20.0 } else { 16.0 },
            iw,
            if !rolling && res.conquered {
                theme.green
            } else {
                theme.ink
            },
            Align::Left,
        );

        let has_mod_chip = !rolling
            && res.def_bonus != DefenceBonus::None
            && res
                .def_dice
                .iter()
                .enumerate()
                .any(|(i, &v)| res.def_dice_raw.get(i).copied().unwrap_or(v) != v);

        let arena_top = if show_move_step {
            dr.y + 30.0
        } else {
            dr.y + if desk { 36.0 } else { 32.0 }
        };
        let arena_h = if show_move_step {
            if has_mod_chip {
                86.0
            } else {
                72.0
            }
        } else if side_dock {
            152.0f32.min((btn_y - arena_top - 10.0).max(120.0))
        } else {
            (btn_y - arena_top - 8.0).max(120.0)
        };
        let arena_r = Rect::new(ix, arena_top, iw, arena_h);
        self.ui.card(arena_r);

        let dice_rects = self.compute_battle_dice_rects(dr, &res);
        self.last_battle_dice_rects = dice_rects.clone();

        let pad_in = if desk { 12.0 } else { 8.0 };
        let ax = arena_r.x + pad_in;
        let aw = arena_r.w - pad_in * 2.0;

        let cap_sz = if show_move_step {
            15.0
        } else if desk {
            18.0
        } else {
            16.0
        };
        let cap_y = arena_top + if show_move_step { 11.0 } else { 13.0 };
        self.ui
            .text("Attacker Y", ax, cap_y, cap_sz, theme.ink, Align::Left);
        let def_hdr = if res.defender.is_some() {
            format!("Defender {def_badge}")
        } else {
            "Defender ·".to_string()
        };
        self.ui
            .text(&def_hdr, ax + aw, cap_y, cap_sz, theme.ink, Align::Right);

        let att_fill = theme.player_color(Some(res.attacker));
        let att_pip = theme.player_badge_ink(Some(res.attacker));
        let def_fill = theme.player_color(res.defender);
        let def_pip = theme.player_badge_ink(res.defender);
        let tick = (self.time * 24.0) as u8;

        for (i, &val) in res.att_dice.iter().enumerate() {
            let shown = if rolling {
                ((tick.wrapping_add(i as u8 * 2)) % 6) + 1
            } else {
                val
            };
            let r = dice_rects[i];
            draw_die(r, shown, att_fill, att_pip, theme.border);
        }

        let att_n = res.att_dice.len();
        for (i, &val) in res.def_dice.iter().enumerate() {
            let shown = if rolling {
                ((tick.wrapping_add(i as u8 * 3 + 1)) % 6) + 1
            } else {
                val
            };
            let r = dice_rects[att_n + i];
            draw_die(r, shown, def_fill, def_pip, theme.border);

            if !rolling && res.def_bonus != DefenceBonus::None {
                let raw_val = res.def_dice_raw.get(i).copied().unwrap_or(val);
                if raw_val != val {
                    let tag_r = Rect::new(r.x, r.y - 16.0, 20.0, 16.0);
                    self.ui.plate(tag_r, theme.panel, Some(theme.border));
                    let raw_s = raw_val.to_string();
                    self.ui.text(
                        &raw_s,
                        tag_r.x + tag_r.w * 0.5,
                        tag_r.y + tag_r.h * 0.5,
                        14.0,
                        theme.ink_dim,
                        Align::Center,
                    );
                    draw_line(
                        tag_r.x + 3.0,
                        tag_r.y + tag_r.h * 0.5,
                        tag_r.right() - 3.0,
                        tag_r.y + tag_r.h * 0.5,
                        1.6,
                        theme.red,
                    );

                    let chip = match res.def_bonus {
                        DefenceBonus::Fortified => "+1",
                        DefenceBonus::RockyShore => "re-roll",
                        DefenceBonus::None => "",
                    };
                    let cw = (self.ui.text_size(chip, 14.0).x + 8.0).max(26.0);
                    let cr = Rect::new((r.x + (r.w - cw) * 0.5).round(), r.bottom() + 1.0, cw, 17.0);
                    self.ui.plate(cr, theme.panel, Some(theme.gold));
                    self.ui.text(
                        chip,
                        cr.x + cr.w * 0.5,
                        cr.y + cr.h * 0.5,
                        14.0,
                        theme.gold,
                        Align::Center,
                    );
                }
            }
        }

        if show_move_step {
            let move_bot = self.draw_move_in_card(ix, arena_r.bottom() + 6.0, iw, btn_y);
            if side_dock && self.draw_standings_box(ix, move_bot + 12.0, iw, btn_y - 10.0) {
                self.dock_slack_px = 0;
            } else {
                self.dock_slack_px = (btn_y - move_bot).max(0.0).round() as i32;
            }
            let confirm_r = Rect::new(ix, btn_y, iw, btn_h);
            if self
                .ui
                .button_primary("move_confirm", confirm_r, "Confirm", true)
            {
                self.confirm_pending_move();
            }
            return;
        }

        let die_bottom = dice_rects
            .first()
            .map(|r| r.bottom())
            .unwrap_or(arena_top + 74.0);

        let result_line = if rolling {
            "Rolling dice… tap dock to reveal".to_string()
        } else if res.conquered {
            format!(
                "{} conquered! {} moved in (cap {}).",
                self.gs.map.islands[res.to].name,
                plural(res.moved_in, "unit"),
                self.gs.capacity(res.to)
            )
        } else {
            format!(
                "You lost {}, {} lost {}.",
                plural(res.att_loss, "unit"),
                def_name,
                plural(res.def_loss, "unit")
            )
        };

        let bonus_caption = match (!rolling, res.def_bonus) {
            (true, DefenceBonus::Fortified) => Some("Fortified (Large): +1 on top die"),
            (true, DefenceBonus::RockyShore) => Some("Rocky shore (Skerry): re-rolled 1s"),
            _ => None,
        };

        let res_sz = if desk { 18.0 } else { 16.0 };
        let sum_y = (die_bottom + if has_mod_chip { 27.0 } else { 18.0 })
            .min(arena_r.bottom() - if bonus_caption.is_some() { 26.0 } else { 13.0 });
        self.ui.text_fit(
            &result_line,
            dr.x + dr.w * 0.5,
            sum_y,
            res_sz,
            aw,
            theme.ink,
            Align::Center,
        );
        if let Some(bcap) = bonus_caption {
            self.ui.text_fit(
                bcap,
                dr.x + dr.w * 0.5,
                (sum_y + 18.0).min(arena_r.bottom() - 9.0),
                14.0,
                aw,
                theme.gold,
                Align::Center,
            );
        }

        if side_dock && self.draw_standings_box(ix, arena_r.bottom() + 14.0, iw, btn_y - 10.0) {
            self.dock_slack_px = 0;
        } else {
            self.dock_slack_px = (btn_y - arena_r.bottom()).max(0.0).round() as i32;
        }

        let can_again = !res.conquered && self.gs.islands[res.from].units >= 2;
        if rolling {
            let sr = Rect::new(ix, btn_y, iw, btn_h);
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
            let bw = ((iw - 10.0) * 0.44).floor();
            let stop_r = Rect::new(ix, btn_y, bw, btn_h);
            let again_r = Rect::new(stop_r.right() + 10.0, btn_y, iw - bw - 10.0, btn_h);
            if self.ui.button("battle_stop", stop_r, "Stop", true) {
                self.battle = None;
                let layout = self.current_layout();
                self.log_snapshot(&layout);
            }
            if self
                .ui
                .button_primary("attack_again", again_r, "Attack Again", true)
            {
                self.battle = None;
                self.apply_player_action(Action::Attack {
                    from: res.from,
                    to: res.to,
                });
            }
        } else {
            let done_r = Rect::new(ix, btn_y, iw, btn_h);
            if self
                .ui
                .button_primary("battle_stop", done_r, "Continue", true)
            {
                let conquered_to = res.conquered.then_some(res.to);
                self.battle = None;
                if let Some(cid) = conquered_to {
                    self.selected = Some(cid);
                }
                let layout = self.current_layout();
                self.log_snapshot(&layout);
            }
        }
    }

    fn draw_dock_produce(&mut self, dr: Rect, side_dock: bool) {
        let theme = self.ui.theme;
        let desk = side_dock && self.is_desktop_wide() && dr.w >= 380.0;
        let (ix, iw) = self.inner_dock_span(dr, side_dock);

        let mut yields = [0i32; 3];
        for (idx, ist) in self.gs.islands.iter().enumerate() {
            if ist.owner == Some(0) {
                let def = &self.gs.map.islands[idx];
                yields[def.good.idx()] += def.size.production();
            }
        }
        let h_sz = if desk { 17.0 } else { 15.0 };
        let h_cy = dr.y + 18.0;
        self.ui
            .text_bold("Harvested:", ix, h_cy, h_sz, theme.ink, Align::Left);
        let mut hx = ix + self.ui.text_size_bold("Harvested:", h_sz).x + 8.0;
        let show_words = iw >= 355.0;
        for (i, g) in Good::ALL.into_iter().enumerate() {
            let lbl = if show_words {
                format!("+{} {}", yields[i], g.name())
            } else {
                format!("+{}", yields[i])
            };
            let tip = format!("Harvested +{} {}", yields[i], g.name());
            let col = if yields[i] > 0 {
                theme.green
            } else {
                theme.ink_dim
            };
            hx += self
                .ui
                .good_pair(g, &lbl, hx, h_cy, h_sz, 8.0, col, true, Some(tip))
                + 9.0;
        }

        let sub = if let Some(sel) = self.selected.filter(|&s| s < self.gs.map.len()) {
            let def = &self.gs.map.islands[sel];
            let ist = self.gs.islands[sel];
            let who = ist
                .owner
                .map(|o| self.gs.players[o as usize].name.as_str())
                .unwrap_or("Neutral");
            format!(
                "{} ({}) · {} +{} · {} ({}/{})",
                def.name,
                def.size.name(),
                def.good.name(),
                def.size.production(),
                who,
                ist.units,
                def.size.capacity()
            )
        } else {
            "Tap an island to inspect, or advance to Trade.".to_string()
        };
        self.ui.text_fit(
            &sub,
            ix,
            dr.y + 39.0,
            if desk { 16.0 } else { 14.0 },
            iw,
            theme.ink_dim,
            Align::Left,
        );

        let next_r = Rect::new(ix, dr.bottom() - 48.0 - 8.0, iw, 48.0);
        let cards_top = dr.y + 54.0;
        let cards_h = if side_dock {
            60.0
        } else {
            (next_r.y - cards_top - 10.0).clamp(44.0, 62.0)
        };
        let cgap = 8.0;
        let cw = ((iw - cgap * 2.0) / 3.0).floor();
        let card_sz = if desk { 16.0 } else { 14.0 };
        for (i, g) in Good::ALL.into_iter().enumerate() {
            let cr = Rect::new(ix + i as f32 * (cw + cgap), cards_top, cw, cards_h);
            self.ui.card(cr);
            let top_cy = cr.y + cards_h * 0.34;
            let bot_cy = cr.y + cards_h * 0.72;
            draw_good_icon(g, cr.x + 13.0, top_cy, 8.0, theme.dark);
            self.ui.add_hover_tip(
                cr,
                format!(
                    "{}: +{} this turn, stock ×{}",
                    g.name(),
                    yields[i],
                    self.gs.players[0].goods[i]
                ),
            );
            self.ui.text_fit_bold(
                &format!("{} +{}", g.name(), yields[i]),
                cr.x + 25.0,
                top_cy,
                card_sz,
                (cw - 28.0).max(32.0),
                if yields[i] > 0 {
                    theme.green
                } else {
                    theme.ink_dim
                },
                Align::Left,
            );
            self.ui.text_fit(
                &format!("Stock ×{}", self.gs.players[0].goods[i]),
                cr.x + 10.0,
                bot_cy,
                card_sz,
                (cw - 14.0).max(36.0),
                theme.ink,
                Align::Left,
            );
        }

        let last_y = cards_top + cards_h;
        if side_dock && self.draw_standings_box(ix, last_y + 16.0, iw, next_r.y - 10.0) {
            self.dock_slack_px = 0;
        } else {
            self.dock_slack_px = (next_r.y - last_y).max(0.0).round() as i32;
        }

        if self
            .ui
            .button_primary("next_phase", next_r, self.gs.phase.next_label(), true)
        {
            self.apply_player_action(Action::NextPhase);
        }
    }

    fn draw_trade_rows(&mut self, ix: f32, rows_top: f32, iw: f32, avail_h: f32, desk: bool) -> f32 {
        let theme = self.ui.theme;
        let row_gap = 5.0;
        let row_h = ((avail_h - row_gap * 2.0) / 3.0).floor().clamp(44.0, 56.0);
        let btn_w = ((iw - 110.0) * 0.5).floor().clamp(100.0, 168.0);
        let two_line_btn = btn_w < 145.0;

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
            draw_good_icon(g, ix + 10.0, cy, 8.5, theme.dark);
            draw_trend_arrow(trend, ix + 26.0, cy, 5.0, &theme);

            let info_w = (sell_r.x - (ix + 35.0) - 4.0).max(44.0);
            let info = format!("{} ×{qty}", g.name());
            self.ui.add_hover_tip(
                Rect::new(ix, ry, (sell_r.x - ix - 2.0).max(40.0), row_h),
                format!(
                    "{}: stock ×{qty} (sell +{sell_p} mk, buy −{buy_p} mk)",
                    g.name()
                ),
            );
            self.ui.text_fit_bold(
                &info,
                ix + 35.0,
                cy,
                if desk { 16.0 } else { 15.0 },
                info_w,
                theme.ink,
                Align::Left,
            );

            let can_sell = qty > 0;
            let sell_canon = format!("Sell 1 {} +{sell_p} mk", g.name());
            let sell_clicked = if two_line_btn {
                let l2 = if can_sell {
                    format!("+{sell_p} mk")
                } else {
                    format!("No {} to sell", g.name())
                };
                self.ui.button_two_line(
                    &format!("sell_{i}"),
                    sell_r,
                    &sell_canon,
                    &format!("Sell 1 {}", g.name()),
                    &l2,
                    can_sell,
                )
            } else {
                let vis = if can_sell {
                    sell_canon.clone()
                } else {
                    format!("No {} to sell", g.name())
                };
                let clicked = self.ui.button_raw_labeled(
                    &format!("sell_{i}"),
                    sell_r,
                    can_sell,
                    false,
                    false,
                    &sell_canon,
                );
                self.ui.text_fit(
                    &vis,
                    sell_r.x + sell_r.w * 0.5,
                    sell_r.y + sell_r.h * 0.5,
                    if desk { 16.0 } else { 14.0 },
                    sell_r.w - 8.0,
                    if can_sell { theme.ink } else { theme.ink_dim },
                    Align::Center,
                );
                clicked
            };
            if sell_clicked {
                self.apply_player_action(Action::Sell(g));
            }

            let can_buy = marks >= buy_p;
            let buy_canon = format!("Buy 1 {} −{buy_p} mk", g.name());
            let buy_clicked = if two_line_btn {
                let l2 = if can_buy {
                    format!("−{buy_p} mk")
                } else {
                    format!("Need {buy_p} mk")
                };
                self.ui.button_two_line(
                    &format!("buy_{i}"),
                    buy_r,
                    &buy_canon,
                    &format!("Buy 1 {}", g.name()),
                    &l2,
                    can_buy,
                )
            } else {
                let vis = if can_buy {
                    buy_canon.clone()
                } else {
                    format!("Need {buy_p} mk")
                };
                let clicked = self.ui.button_raw_labeled(
                    &format!("buy_{i}"),
                    buy_r,
                    can_buy,
                    false,
                    false,
                    &buy_canon,
                );
                self.ui.text_fit(
                    &vis,
                    buy_r.x + buy_r.w * 0.5,
                    buy_r.y + buy_r.h * 0.5,
                    if desk { 16.0 } else { 14.0 },
                    buy_r.w - 8.0,
                    if can_buy { theme.ink } else { theme.ink_dim },
                    Align::Center,
                );
                clicked
            };
            if buy_clicked {
                self.apply_player_action(Action::Buy(g));
            }
        }
        rows_top + 3.0 * row_h + 2.0 * row_gap
    }

    fn draw_dock_trade(&mut self, dr: Rect, side_dock: bool) {
        let theme = self.ui.theme;
        let desk = side_dock && self.is_desktop_wide() && dr.w >= 380.0;
        let (ix, iw) = self.inner_dock_span(dr, side_dock);

        let h_sz = if desk { 15.0 } else { 14.0 };
        let h_cy = dr.y + 15.0;
        let pref = format!("Market · {} mk · +1 Unit =", self.gs.players[0].marks);
        self.ui
            .text_bold(&pref, ix, h_cy, h_sz, theme.ink_dim, Align::Left);
        let mut rx = ix + self.ui.text_size_bold(&pref, h_sz).x + 7.0;
        for (gi, g) in Good::ALL.into_iter().enumerate() {
            let lbl = if desk {
                format!("1 {}", g.name())
            } else {
                "1".to_string()
            };
            rx += self.ui.good_pair(
                g,
                &lbl,
                rx,
                h_cy,
                h_sz,
                7.6,
                theme.ink,
                true,
                Some(format!("1 {} per unit", g.name())),
            );
            if gi < 2 {
                self.ui
                    .text("+", rx + 3.0, h_cy, h_sz, theme.ink_dim, Align::Left);
                rx += self.ui.text_size("+", h_sz).x + 6.0;
            }
        }

        let next_h = 46.0;
        let next_y = dr.bottom() - next_h - 8.0;
        let rows_top = dr.y + 26.0;
        let avail_h = if side_dock {
            162.0
        } else {
            (next_y - rows_top - 8.0).max(136.0)
        };
        let rows_bottom = self.draw_trade_rows(ix, rows_top, iw, avail_h, desk);

        if side_dock && self.draw_standings_box(ix, rows_bottom + 16.0, iw, next_y - 10.0) {
            self.dock_slack_px = 0;
        } else {
            self.dock_slack_px = (next_y - rows_bottom).max(0.0).round() as i32;
        }

        let next_r = Rect::new(ix, next_y, iw, next_h);
        if self
            .ui
            .button_primary("next_phase", next_r, self.gs.phase.next_label(), true)
        {
            self.apply_player_action(Action::NextPhase);
        }
    }

    fn draw_dock_conquer(&mut self, dr: Rect, side_dock: bool) {
        let theme = self.ui.theme;
        let desk = side_dock && self.is_desktop_wide() && dr.w >= 380.0;
        let (ix, iw) = self.inner_dock_span(dr, side_dock);

        // Bottom-dock Market-in-Conquer swap (§7.5)
        if !side_dock && self.conquer_market_open {
            let hdr = format!("Market in Conquer · {} mk", self.gs.players[0].marks);
            self.ui
                .text_fit(&hdr, ix, dr.y + 15.0, 14.0, iw, theme.ink_dim, Align::Left);
            let btn_h = 46.0;
            let btn_y = dr.bottom() - btn_h - 8.0;
            let rows_top = dr.y + 26.0;
            let avail_h = (btn_y - rows_top - 8.0).max(136.0);
            let rows_bottom = self.draw_trade_rows(ix, rows_top, iw, avail_h, false);
            self.dock_slack_px = (btn_y - rows_bottom).max(0.0).round() as i32;

            let gap = 8.0;
            let back_w = (iw * 0.42).floor();
            let back_r = Rect::new(ix, btn_y, back_w, btn_h);
            let next_r = Rect::new(back_r.right() + gap, btn_y, iw - back_w - gap, btn_h);
            if self.ui.button("market_close", back_r, "‹ Back", true) {
                self.conquer_market_open = false;
                self.audio.play(Sfx::Click);
            }
            if self
                .ui
                .button_primary("next_phase", next_r, self.gs.phase.next_label(), true)
            {
                self.apply_player_action(Action::NextPhase);
            }
            return;
        }

        let own_selected = self
            .selected
            .filter(|&s| s < self.gs.map.len() && self.gs.islands[s].owner == Some(0));
        let raise_blk = self.gs.raise_block(0, self.selected);
        let can_raise = raise_blk.is_none();
        let raise_reason = raise_blk.map(|b| b.label());

        let quick_buy_cost = match raise_blk {
            Some(RaiseBlock::Missing { tar, fish, timber }) => {
                let c = self.gs.missing_buy_cost(tar, fish, timber);
                (self.gs.players[0].marks >= c).then_some(c)
            }
            _ => None,
        };

        let line1 = match self.selected.filter(|&s| s < self.gs.map.len()) {
            Some(sel) => {
                let def = &self.gs.map.islands[sel];
                let ist = self.gs.islands[sel];
                let who = ist
                    .owner
                    .map(|o| self.gs.players[o as usize].name.as_str())
                    .unwrap_or("Neutral");
                format!(
                    "{} ({}) · {} ({} / cap {}) · {} +{}",
                    def.name,
                    def.size.name(),
                    who,
                    plural(ist.units, "unit"),
                    def.size.capacity(),
                    def.good.name(),
                    def.size.production()
                )
            }
            None => "Conquer · Tap one of your islands [Y] to command".to_string(),
        };
        self.ui.text_fit(
            &line1,
            ix,
            dr.y + 19.0,
            if desk { 18.0 } else { 15.0 },
            iw,
            theme.ink,
            Align::Left,
        );

        // Inline tactical hint with vector sword/arrow icons when an own 2+ unit island is selected
        let hint_y = dr.y + 42.0;
        let content_bottom = if self.hint_t > 0.0 && !self.hint_msg.is_empty() {
            self.ui.text_wrap(
                &self.hint_msg,
                ix,
                hint_y,
                if desk { 16.0 } else { 14.0 },
                iw,
                18.0,
                2,
                theme.gold,
            )
        } else if let Some(sel) = own_selected {
            if self.gs.islands[sel].units >= 2 {
                draw_swords_icon(ix + 7.0, hint_y, 5.5, theme.red);
                let p1 = "Attack lane to fight,";
                self.ui
                    .text(p1, ix + 18.0, hint_y, 14.0, theme.ink_dim, Align::Left);
                let w1 = self.ui.text_size(p1, 14.0).x;
                let line2_needed = 18.0 + w1 + 175.0 > iw;
                if line2_needed {
                    draw_arrow_icon(ix + 7.0, hint_y + 18.0, vec2(1.0, 0.0), 5.2, theme.green);
                    self.ui.text_fit(
                        "Move lane to shift 1 unit.",
                        ix + 18.0,
                        hint_y + 18.0,
                        14.0,
                        iw - 20.0,
                        theme.ink_dim,
                        Align::Left,
                    );
                    hint_y + 28.0
                } else {
                    let ax = ix + 26.0 + w1;
                    draw_arrow_icon(ax, hint_y, vec2(1.0, 0.0), 5.2, theme.green);
                    self.ui.text_fit(
                        "Move lane to shift 1 unit.",
                        ax + 10.0,
                        hint_y,
                        14.0,
                        (iw - (ax + 10.0 - ix)).max(60.0),
                        theme.ink_dim,
                        Align::Left,
                    );
                    hint_y + 14.0
                }
            } else {
                let txt = "1 unit must stay on garrison. Raise +1 Unit or pick a 2+ unit island.";
                self.ui.text_wrap(
                    txt,
                    ix,
                    hint_y,
                    if desk { 16.0 } else { 14.0 },
                    iw,
                    18.0,
                    2,
                    theme.ink_dim,
                )
            }
        } else {
            let txt = "Select your island to raise units, attack rivals, or shift forces.";
            self.ui.text_wrap(
                txt,
                ix,
                hint_y,
                if desk { 16.0 } else { 14.0 },
                iw,
                18.0,
                2,
                theme.ink_dim,
            )
        };

        if side_dock {
            let next_r = Rect::new(ix, dr.bottom() - 48.0 - 10.0, iw, 48.0);
            let gap = 8.0;
            let row2_y = next_r.y - 48.0 - 8.0;
            let mkt_w = 104.0;
            let raise_r = Rect::new(ix, row2_y, iw - mkt_w - gap, 48.0);
            let mkt_r = Rect::new(raise_r.right() + gap, row2_y, mkt_w, 48.0);

            let mut top_limit = raise_r.y - 8.0;
            if let Some(cost) = quick_buy_cost {
                let q_r = Rect::new(ix, raise_r.y - 44.0 - 6.0, iw, 44.0);
                top_limit = q_r.y - 8.0;
                if self.ui.button(
                    "buy_missing",
                    q_r,
                    &format!("Buy missing −{cost} mk"),
                    true,
                ) {
                    self.buy_missing_for_unit();
                }
            }

            if self.conquer_market_open {
                let m_top = content_bottom + 6.0;
                let avail_m = (top_limit - m_top - 48.0).clamp(132.0, 162.0);
                let mb = self.draw_trade_rows(ix, m_top, iw, avail_m, desk);
                let close_r = Rect::new(ix, mb + 4.0, iw, 44.0);
                if self.ui.button("market_close", close_r, "Close Market", true) {
                    self.conquer_market_open = false;
                    self.audio.play(Sfx::Click);
                }
                self.dock_slack_px = 0;
            } else if self.draw_standings_box(ix, content_bottom + 10.0, iw, top_limit) {
                self.dock_slack_px = 0;
            } else {
                self.dock_slack_px = (top_limit - content_bottom).max(0.0).round() as i32;
            }

            let raise_clicked = if let Some(ref rsn) = raise_reason {
                self.ui
                    .button_two_line("raise_unit", raise_r, "+1 Unit", "+1 Unit", rsn, false)
            } else {
                self.ui.button("raise_unit", raise_r, "+1 Unit", true)
            };
            if raise_clicked {
                if let Some(sel) = own_selected {
                    self.apply_player_action(Action::RaiseUnit { island: sel });
                }
            }
            if self
                .ui
                .button_toggle("market", mkt_r, "Market", self.conquer_market_open)
            {
                self.conquer_market_open = !self.conquer_market_open;
                self.audio.play(Sfx::Click);
            }
            if self
                .ui
                .button_primary("next_phase", next_r, self.gs.phase.next_label(), true)
            {
                self.apply_player_action(Action::NextPhase);
            }
        } else {
            // Bottom Conquer dock (176 px): middle row (reason / Buy missing + Market), bottom row (+1 Unit + End Turn)
            let btn_y = dr.bottom() - 48.0 - 8.0;
            let gap = 8.0;

            // Optional middle strip right above bottom buttons so `dock_slack_px <= 24` ALWAYS holds!
            let mid_y = btn_y - 44.0 - 6.0;
            let mkt_w = 92.0;
            let mkt_r = Rect::new(ix + iw - mkt_w, mid_y, mkt_w, 44.0);
            if self
                .ui
                .button_toggle("market", mkt_r, "Market", self.conquer_market_open)
            {
                self.conquer_market_open = !self.conquer_market_open;
                self.audio.play(Sfx::Click);
            }
            if let Some(cost) = quick_buy_cost {
                let q_r = Rect::new(ix, mid_y, iw - mkt_w - gap, 44.0);
                if self.ui.button(
                    "buy_missing",
                    q_r,
                    &format!("Buy missing −{cost} mk"),
                    true,
                ) {
                    self.buy_missing_for_unit();
                }
            } else if let Some(RaiseBlock::Missing { tar, fish, timber }) = raise_blk {
                let cy = mid_y + 22.0;
                self.ui
                    .text_bold("Need:", ix, cy, 14.0, theme.ink_dim, Align::Left);
                let mut rx = ix + self.ui.text_size_bold("Need:", 14.0).x + 6.0;
                for (g, miss) in [(Good::Tar, tar), (Good::Fish, fish), (Good::Timber, timber)] {
                    if miss > 0 {
                        let lbl = format!("{miss} {}", g.name());
                        rx += self.ui.good_pair(
                            g,
                            &lbl,
                            rx,
                            cy,
                            14.0,
                            7.6,
                            theme.ink,
                            true,
                            Some(format!("Need {miss} {}", g.name())),
                        ) + 7.0;
                    }
                }
            } else if let Some(ref rsn) = raise_reason {
                self.ui.text_fit(
                    &format!("Raise: {rsn}"),
                    ix,
                    mid_y + 22.0,
                    14.0,
                    iw - mkt_w - gap,
                    theme.ink_dim,
                    Align::Left,
                );
            } else {
                let cy = mid_y + 22.0;
                self.ui
                    .text_bold("Ready:", ix, cy, 14.0, theme.green, Align::Left);
                let mut rx = ix + self.ui.text_size_bold("Ready:", 14.0).x + 6.0;
                for (gi, g) in Good::ALL.into_iter().enumerate() {
                    rx += self.ui.good_pair(
                        g,
                        "1",
                        rx,
                        cy,
                        14.0,
                        7.6,
                        theme.green,
                        true,
                        Some(format!("1 {}", g.name())),
                    );
                    if gi < 2 {
                        self.ui
                            .text("+", rx + 2.5, cy, 14.0, theme.ink_dim, Align::Left);
                        rx += self.ui.text_size("+", 14.0).x + 5.0;
                    }
                }
                draw_arrow_icon(rx + 8.0, cy, vec2(1.0, 0.0), 4.8, theme.green);
                self.ui.text_fit_bold(
                    "+1 Unit",
                    rx + 17.0,
                    cy,
                    14.0,
                    (iw - mkt_w - gap - (rx + 17.0 - ix)).max(36.0),
                    theme.green,
                    Align::Left,
                );
            }

            self.dock_slack_px = (btn_y - (mid_y + 44.0)).max(0.0).round() as i32;

            let raise_w = (iw * 0.52).floor();
            let raise_r = Rect::new(ix, btn_y, raise_w, 48.0);
            let next_r = Rect::new(raise_r.right() + gap, btn_y, iw - raise_w - gap, 48.0);
            let raise_clicked = if let Some(ref rsn) = raise_reason {
                if raise_w >= 170.0 {
                    self.ui.button_two_line(
                        "raise_unit",
                        raise_r,
                        "+1 Unit",
                        "+1 Unit",
                        rsn,
                        false,
                    )
                } else {
                    self.ui.button("raise_unit", raise_r, "+1 Unit", false)
                }
            } else {
                self.ui.button("raise_unit", raise_r, "+1 Unit", can_raise)
            };
            if raise_clicked {
                if let Some(sel) = own_selected {
                    self.apply_player_action(Action::RaiseUnit { island: sel });
                }
            }
            if self
                .ui
                .button_primary("next_phase", next_r, self.gs.phase.next_label(), true)
            {
                self.apply_player_action(Action::NextPhase);
            }
        }
    }

    fn draw_result(&mut self) {
        let sw = screen_width();
        let sh = screen_height();
        let layout = Layout::full_bleed(sw, sh);
        {
            let st = MapDrawState {
                gs: &self.gs,
                geom: &self.game_geom,
                view: MapView::default(),
                zoom_bucket: 2,
                selected: None,
                cursor: None,
                focused_island: None,
                battle_pair: None,
                popups: &[],
                highlight: None,
                time: self.time,
                waves_frozen: self.waves_frozen(),
                backdrop_only: false,
            };
            draw_map(&mut self.ui, &mut self.bg_cache, &layout, &st);
        }
        self.ui.buttons.clear();

        let veil = if self.ui.theme.dark {
            Color::new(0.02, 0.05, 0.10, 0.72)
        } else {
            Color::new(0.06, 0.16, 0.28, 0.46)
        };
        draw_rectangle(0.0, 0.0, sw, sh, veil);

        let outcome = self.gs.outcome.unwrap_or(MatchOutcome {
            winner: 0,
            reason: WinReason::Wealth,
        });
        let won = outcome.winner == 0;
        let short = sh < 460.0;
        let desk = self.is_desktop_wide();

        let cw = (sw - 20.0).min(if short {
            560.0
        } else if desk {
            580.0
        } else if sw >= 600.0 {
            510.0
        } else {
            440.0
        });
        let rows = self.gs.players.len() as f32;
        let row_h = if short { 32.0 } else if desk { 42.0 } else { 38.0 };
        let ch = ((if short { 150.0 } else if desk { 206.0 } else { 180.0 }) + rows * row_h)
            .min(sh - 14.0);
        let card = Rect::new(
            ((sw - cw) * 0.5).round(),
            ((sh - ch) * 0.5).round(),
            cw,
            ch,
        );
        self.ui.panel(card);

        let pad = if desk { 22.0 } else { 16.0 };
        let ix = card.x + pad;
        let iw = card.w - pad * 2.0;
        let mut y = card.y + if short { 24.0 } else if desk { 36.0 } else { 30.0 };

        let (headline, reason_line) = self.gs.outcome_text_for(0);
        let h_col = if won {
            self.ui.theme.green
        } else {
            self.ui.theme.red
        };
        let h_sz = if sw >= 620.0 && !short { 36.0 } else { 28.0 };
        if won && self.new_best {
            let hw = self.ui.text_size(&headline, h_sz).x;
            let pw = self.ui.text_size("NEW BEST", 14.0).x + 18.0;
            let hx = card.x + (card.w - (hw + 10.0 + pw)) * 0.5;
            self.ui.text(&headline, hx, y, h_sz, h_col, Align::Left);
            self.ui
                .pill("NEW BEST", hx + hw + 10.0, y, 14.0, Align::Left);
        } else {
            self.ui
                .text(&headline, card.x + card.w * 0.5, y, h_sz, h_col, Align::Center);
        }
        y += if short { 22.0 } else if desk { 32.0 } else { 28.0 };

        let sub_sz = if sw >= 620.0 && !short { 18.0 } else { 16.0 };
        self.ui.text_fit(
            &reason_line,
            card.x + card.w * 0.5,
            y,
            sub_sz,
            iw,
            self.ui.theme.ink,
            Align::Center,
        );
        y += if short { 20.0 } else if desk { 28.0 } else { 24.0 };

        let mut order: Vec<u8> = self.gs.players.iter().map(|p| p.id).collect();
        sort_by_key(&mut order, |&a| std::cmp::Reverse(self.gs.wealth(a)));
        let stat_sz = 16.0;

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
                format!("out · {w} mk")
            } else {
                format!("{isl_n} isl · {} mk cash · {w} mk", p.marks)
            };
            self.ui.text(
                &left,
                rr.x + 12.0,
                rr.y + rr.h * 0.5,
                stat_sz,
                self.ui.theme.ink,
                Align::Left,
            );
            let left_w = self.ui.text_size(&left, stat_sz).x;
            self.ui.text_fit(
                &right,
                rr.right() - 10.0,
                rr.y + rr.h * 0.5,
                stat_sz,
                (rr.w - left_w - 26.0).max(100.0),
                if p.eliminated && isl_n == 0 {
                    self.ui.theme.ink_dim
                } else {
                    self.ui.theme.ink
                },
                Align::Right,
            );
            y += row_h;
        }

        let btn_y = card.bottom() - 46.0 - if short { 10.0 } else { 14.0 };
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
        if self
            .ui
            .button_primary("play_again", again_r, "Play Again", true)
        {
            self.start_match();
        }
    }

    fn help_full_text(&self) -> String {
        let active_map = if self.screen == Screen::Title {
            &self.setup_map
        } else {
            &self.gs.map
        };
        let n = active_map.len();
        let dom = active_map.domination_target();
        format!(
            "How to play Saaristo. Win instantly by holding {dom} of {n} islands, or hold the most wealth after 12 rounds. How you lose: You are defeated if you lose your last island, or if a rival has more wealth than you when round 12 ends. Rivals who lose all islands are out. Resource symbols: Tar (barrel), Fish (fish), Timber (pine). Phases: 1. Produce harvests Tar, Fish or Timber by island size. 2. Trade & Conquer: You can trade during Trade and Conquer. Spend 1 Tar + 1 Fish + 1 Timber to raise +1 Unit. After conquering an island, adjust how many troops move in (minus/plus or tap islands, leaving at least 1 behind, up to capacity) and tap Confirm. Island sizes: Skerry +1 max 4 20 mk Rocky shore (re-rolls 1s once); Small +1 max 6 40 mk; Medium +2 max 9 70 mk; Large +3 max 12 110 mk Fortified (+1 top die)."
        )
    }

    fn draw_help_overlay(&mut self) {
        if !self.help_open {
            return;
        }
        self.ui.buttons.clear();

        let sw = screen_width();
        let sh = screen_height();
        let veil = if self.ui.theme.dark {
            Color::new(0.01, 0.03, 0.07, 0.82)
        } else {
            Color::new(0.05, 0.13, 0.24, 0.56)
        };
        draw_rectangle(0.0, 0.0, sw, sh, veil);

        let short = sh < 460.0;
        let desk = self.is_desktop_wide();
        let cw = (sw - 16.0).min(if desk { 640.0 } else { 540.0 });
        let ch = (if short {
            sh - 12.0
        } else if desk {
            548.0
        } else {
            526.0
        })
        .min(sh - 12.0);
        let card = Rect::new(
            ((sw - cw) * 0.5).round(),
            ((sh - ch) * 0.5).round(),
            cw,
            ch,
        );
        self.ui.panel(card);

        let pad = if desk { 22.0 } else { 14.0 };
        let ix = card.x + pad;
        let iw = card.w - pad * 2.0;
        let mut y = card.y + if short { 22.0 } else { 28.0 };

        let active_map = if self.screen == Screen::Title {
            &self.setup_map
        } else {
            &self.gs.map
        };
        let dom = active_map.domination_target();
        let total = active_map.len();

        let hdr = format!(
            "HOW TO PLAY SAARISTO  ({}/2)",
            self.help_page + 1
        );
        self.ui.text_fit(
            &hdr,
            ix,
            y,
            if desk { 24.0 } else { 18.0 },
            iw,
            self.ui.theme.accent,
            Align::Left,
        );
        y += if short { 22.0 } else { 28.0 };

        let txt_sz = if desk { 16.0 } else { 14.0 };
        let line_h = if short { 17.0 } else if desk { 21.0 } else { 18.0 };
        let gap_y = if short { 4.0 } else { 8.0 };

        if self.help_page == 0 {
            // Resource symbol legend bar (§2)
            let leg_h = if short { 26.0 } else { 32.0 };
            let leg_r = Rect::new(ix, y - 10.0, iw, leg_h);
            self.ui.card(leg_r);
            let lcy = leg_r.center().y;
            let mut lx = leg_r.x + 10.0;
            for g in Good::ALL {
                let nm = g.name();
                lx += self.ui.good_pair(
                    g,
                    nm,
                    lx,
                    lcy,
                    txt_sz,
                    8.0,
                    self.ui.theme.ink,
                    true,
                    Some(format!("{} symbol", g.name())),
                ) + if short { 12.0 } else { 14.0 };
            }
            if lx + 95.0 <= leg_r.right() {
                self.ui.text_fit(
                    "1 each = +1 Unit",
                    leg_r.right() - 8.0,
                    lcy,
                    14.0,
                    (leg_r.right() - lx - 10.0).max(80.0),
                    self.ui.theme.ink_dim,
                    Align::Right,
                );
            }
            y = leg_r.bottom() + if short { 11.0 } else { 15.0 };

            let win_body = format!(
                "Win instantly by holding {dom} of {total} islands, or lead in Wealth after 12 rounds."
            );
            let items: [(&str, &str); 5] = [
                ("HOW YOU WIN", &win_body),
                (
                    "HOW YOU LOSE",
                    "You are defeated if you lose your last island, or if a rival has more wealth than you when round 12 ends. Rivals who lose all islands are out.",
                ),
                (
                    "PRODUCE & TRADE",
                    "Islands yield Tar, Fish or Timber. You can trade during Trade and Conquer!",
                ),
                (
                    "CONQUER & TROOP MOVE",
                    "Attack (sword lane) or Move (arrow lane). On conquest, adjust move-in (−/+ or tap islands) and Confirm.",
                ),
                (
                    "CONTROLS",
                    "Pinch/wheel/+/- zoom (0 reset), S standings, T market, N next, R raise, Space skip.",
                ),
            ];
            for (head, body) in items {
                self.ui
                    .text_bold(head, ix, y, txt_sz, self.ui.theme.gold, Align::Left);
                y = self.ui.text_wrap(
                    body,
                    ix,
                    y + line_h,
                    txt_sz,
                    iw,
                    line_h,
                    if short { 2 } else { 3 },
                    self.ui.theme.ink,
                ) + gap_y;
            }
        } else {
            self.ui.text(
                "ISLAND SIZES (YIELD · CAPACITY · WEALTH · DEFENCE)",
                ix,
                y,
                txt_sz,
                self.ui.theme.gold,
                Align::Left,
            );
            y += line_h + 4.0;
            let rows = [
                (
                    "Skerry",
                    "+1/turn · max 4 · 20 mk · Rocky shore (re-rolls 1s once)",
                ),
                ("Small", "+1/turn · max 6 · 40 mk · Standard dice"),
                ("Medium", "+2/turn · max 9 · 70 mk · Standard dice"),
                (
                    "Large",
                    "+3/turn · max 12 · 110 mk · Fortified (+1 top die, max 6)",
                ),
            ];
            for (sz_name, desc) in rows {
                let cr = Rect::new(ix, y - 8.0, iw, if short { 36.0 } else { 44.0 });
                self.ui.card(cr);
                self.ui.text(
                    sz_name,
                    cr.x + 10.0,
                    cr.y + cr.h * 0.5,
                    txt_sz,
                    self.ui.theme.accent,
                    Align::Left,
                );
                self.ui.text_fit(
                    desc,
                    cr.x + 78.0,
                    cr.y + cr.h * 0.5,
                    txt_sz,
                    cr.w - 86.0,
                    self.ui.theme.ink,
                    Align::Left,
                );
                y += cr.h + 6.0;
            }
            if !short {
                y += 6.0;
                self.ui.text_wrap(
                    "Conquered islands take at most their capacity in moving attackers; any extra units stay behind on the origin island.",
                    ix,
                    y,
                    txt_sz,
                    iw,
                    line_h,
                    2,
                    self.ui.theme.ink_dim,
                );
            }
        }

        let btn_y = card.bottom() - 46.0 - 10.0;
        let gap = 10.0;
        let nav_w = (iw * 0.36).floor();
        let nav_r = Rect::new(ix, btn_y, nav_w, 46.0);
        let close_r = Rect::new(nav_r.right() + gap, btn_y, iw - nav_w - gap, 46.0);
        if self.help_page == 0 {
            if self.ui.button("help_next", nav_r, "Next ›", true) {
                self.help_page = 1;
                self.audio.play(Sfx::Click);
            }
        } else if self.ui.button("help_prev", nav_r, "‹ Back", true) {
            self.help_page = 0;
            self.audio.play(Sfx::Click);
        }
        if self
            .ui
            .button_primary("close_help", close_r, "Got It", true)
        {
            self.help_open = false;
            self.audio.play(Sfx::Click);
            self.log_state();
        }
    }

    #[allow(clippy::type_complexity)]
    fn ui_state_key(
        &self,
    ) -> (
        &'static str,
        u32,
        usize,
        bool,
        &'static str,
        &'static str,
        Option<i32>,
        Option<usize>,
        bool,
        bool,
        u8,
    ) {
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
        let battle = match (&self.battle, self.gs.pending_move) {
            (Some(b), _) if b.roll_t > 0.0 => "\"rolling\"",
            (Some(_), _) | (None, Some(_)) => "\"settled\"",
            (None, None) => "null",
        };
        let pm_units = self.gs.pending_move.map(|pm| pm.moved_in);
        (
            scr,
            self.gs.round,
            self.gs.current,
            is_ai,
            phase,
            battle,
            pm_units,
            self.selected,
            self.conquer_market_open,
            self.standings_open,
            self.help_page,
        )
    }

    fn current_raise_reason_json(&self) -> String {
        if self.screen == Screen::Game
            && self.gs.current == 0
            && !self.autoplay
            && self.gs.phase == Phase::Conquer
        {
            match self.gs.raise_block(0, self.selected) {
                Some(b) => format!("\"{}\"", json_escape(&b.label())),
                None => "null".into(),
            }
        } else {
            "null".into()
        }
    }

    fn draw_focus_and_emit_telemetry(&mut self, buttons_match_state: bool) {
        let fid = self.focused_control_id();
        let mut found_rect: Option<(String, Rect)> = None;
        if let Some(ref want) = fid {
            if let Some(b) = self.ui.buttons.iter().find(|b| &b.id == want) {
                found_rect = Some((want.clone(), b.rect));
                if !want.starts_with("island_") {
                    focus_ring(b.rect, self.ui.theme.dark);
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
                self.last_ui_sig.clear();
                return;
            }

            use std::fmt::Write as _;
            let (
                scr,
                round,
                cur,
                is_ai,
                phase,
                battle_state,
                pm_units,
                sel,
                mkt_open,
                _st_open,
                _hp,
            ) = self.ui_state_key();
            let turn = if is_ai { "ai" } else { "human" };
            let min_t10 = (self.ui.min_text_px_frame() * 10.0).round() as i32;
            let z100 = (self.view.zoom * 100.0).round() as i32;
            let raise_rsn = self.current_raise_reason_json();
            let market_flag =
                mkt_open && self.gs.phase == Phase::Conquer && self.screen == Screen::Game;
            let move_in_active =
                pm_units.is_some() && !self.battle.as_ref().is_some_and(|b| b.roll_t > 0.0);
            let me0 = &self.gs.players[0];

            let mut ui_json = String::with_capacity(1024);
            let _ = write!(
                ui_json,
                "{{\"ev\":\"ui\",\"screen\":\"{scr}\",\"round\":{round},\"current\":{cur},\"turn\":\"{turn}\",\"phase\":\"{phase}\",\"battle\":{battle_state},\"move_in\":{move_in_active},\"selected\":",
            );
            match sel {
                Some(s) => {
                    let _ = write!(ui_json, "{s}");
                }
                None => ui_json.push_str("null"),
            }
            let _ = write!(ui_json, ",\"min_text_px\":{}", min_t10 / 10);
            if min_t10 % 10 != 0 {
                let _ = write!(ui_json, ".{}", (min_t10 % 10).abs());
            }
            let _ = write!(
                ui_json,
                ",\"terrain_builds\":{},\"zoom\":{}.{:02},\"raise_reason\":{raise_rsn},\"market_open\":{market_flag},\"dock_slack_px\":{},\"hud_resources\":\"Tar {}, Fish {}, Timber {}\",\"version\":\"{VERSION}\",\"btn_labels\":{{",
                self.total_terrain_builds(),
                z100 / 100,
                (z100 % 100).abs(),
                self.dock_slack_px,
                me0.goods[0],
                me0.goods[1],
                me0.goods[2],
            );
            let mut first_lbl = true;
            for b in &self.ui.buttons {
                if !b.label.is_empty() {
                    if !first_lbl {
                        ui_json.push(',');
                    }
                    first_lbl = false;
                    let _ = write!(
                        ui_json,
                        "\"{}\":\"{}\"",
                        json_escape(&b.id),
                        json_escape(&b.label)
                    );
                }
            }
            ui_json.push_str("},\"buttons\":[");
            for (i, b) in self.ui.buttons.iter().enumerate() {
                if i > 0 {
                    ui_json.push(',');
                }
                let _ = write!(
                    ui_json,
                    "{{\"id\":\"{}\",\"x\":{},\"y\":{},\"w\":{},\"h\":{},\"enabled\":{}}}",
                    b.id,
                    b.rect.x.round() as i32,
                    b.rect.y.round() as i32,
                    b.rect.w.round() as i32,
                    b.rect.h.round() as i32,
                    b.enabled
                );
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

        #[inline(never)]
        fn push_btn(
            btns: &mut Vec<A11yBtn>,
            id: &str,
            label: &str,
            code: i32,
            arg: i32,
            pressed: Option<bool>,
            disabled: bool,
        ) {
            btns.push(A11yBtn {
                id: id.to_string(),
                label: label.to_string(),
                code,
                arg,
                pressed,
                disabled,
            });
        }

        let mut btns: Vec<A11yBtn> = Vec::with_capacity(32);
        let muted = self.audio.muted;

        if self.help_open {
            if self.help_page == 0 {
                push_btn(&mut btns, "help_next", "Next rules page", ACT_HELP_PAGE, 1, None, false);
            } else {
                push_btn(&mut btns, "help_prev", "Previous rules page", ACT_HELP_PAGE, -1, None, false);
            }
            push_btn(&mut btns, "close_help", "Close rules", ACT_CLOSE_HELP, 0, None, false);
        } else {
            match self.screen {
                Screen::Title => {
                    if let Some(res_lbl) = self.resume_button_label() {
                        push_btn(&mut btns, "resume", &res_lbl, ACT_RESUME, 0, None, false);
                        push_btn(&mut btns, "discard_save", "Discard saved match", ACT_DISCARD_SAVE, 0, None, false);
                    }

                    let start_lbl = if self.saved_game.is_some() {
                        "New Match"
                    } else {
                        "Start Match"
                    };
                    push_btn(&mut btns, "start", start_lbl, ACT_START, 0, None, false);

                    let map_opts = [
                        ("map_turku", "Turku archipelago (16 islands)", 0, matches!(self.selected_map, MapId::Turku)),
                        ("map_aland", "Åland (18 islands)", 1, matches!(self.selected_map, MapId::Aland)),
                        ("map_helsinki", "Helsinki (14 islands)", 2, matches!(self.selected_map, MapId::HelsinkiPorvoo)),
                        ("map_kvarken", "Kvarken (20 islands)", 3, matches!(self.selected_map, MapId::Kvarken)),
                        ("map_porvoo", "Porvoo (16 islands)", 5, matches!(self.selected_map, MapId::Porvoo)),
                        ("map_pettu", "Pettu (16 islands)", 6, matches!(self.selected_map, MapId::Pettu)),
                        ("map_random", "Random archipelago", 4, matches!(self.selected_map, MapId::Random(_))),
                    ];
                    for (id, lbl, arg, is_sel) in map_opts {
                        push_btn(&mut btns, id, lbl, ACT_SET_MAP, arg, Some(is_sel), false);
                    }
                    if matches!(self.selected_map, MapId::Random(_)) {
                        let lbl = format!("New layout (current #{})", self.rseed);
                        push_btn(&mut btns, "map_reseed", &lbl, ACT_MAP_RESEED, 0, None, false);
                    }

                    for cnt in [1, 2, 3] {
                        let id = format!("ais_{cnt}");
                        let lbl = format!("{cnt} AI opponents");
                        push_btn(&mut btns, &id, &lbl, ACT_SET_AIS, cnt, Some(self.ai_count == cnt as usize), false);
                    }
                    for (i, d) in AiDifficulty::ALL.into_iter().enumerate() {
                        let id = format!("diff_{i}");
                        let lbl = format!("{} AI difficulty", d.name());
                        push_btn(&mut btns, &id, &lbl, ACT_SET_DIFF, i as i32, Some(self.difficulty == d), false);
                    }
                    push_btn(&mut btns, "help", "How to Play", ACT_HELP, 0, None, false);
                    push_btn(&mut btns, "mute", "Mute sound", ACT_MUTE, 0, Some(muted), false);
                }
                Screen::Game => {
                    let me0 = &self.gs.players[0];
                    let st_lbl = format!(
                        "Archipelago standings ({} marks, Tar {}, Fish {}, Timber {})",
                        me0.marks, me0.goods[0], me0.goods[1], me0.goods[2]
                    );
                    push_btn(&mut btns, "standings", &st_lbl, ACT_TOGGLE_STANDINGS, 0, Some(self.standings_open), false);
                    if self.view.zoom > 1.05 {
                        push_btn(&mut btns, "zoom_reset", "Reset map zoom", ACT_ZOOM, 0, None, false);
                    }

                    if self.gs.current != 0 || self.autoplay {
                        push_btn(&mut btns, "skip_ai", "Skip AI turn", ACT_SKIP_AI, 0, None, false);
                    } else if self.battle.as_ref().is_some_and(|b| b.roll_t > 0.0) {
                        push_btn(&mut btns, "battle_stop", "Skip dice roll", ACT_BATTLE_STOP, 0, None, false);
                    } else if let Some(pm) = self.gs.pending_move {
                        let stay = self.gs.islands[pm.from].units;
                        let total = stay + pm.moved_in;
                        let cap = self.gs.capacity(pm.to);
                        let minus_rsn = pm.minus_block();
                        let plus_rsn = pm.plus_block(total, cap);
                        let dec_lbl = match minus_rsn {
                            None => "Move fewer troops".to_string(),
                            Some(r) => format!("Move fewer troops (unavailable: {r})"),
                        };
                        let inc_lbl = match plus_rsn.as_deref() {
                            None => "Move more troops".to_string(),
                            Some(r) => format!("Move more troops (unavailable: {r})"),
                        };
                        push_btn(&mut btns, "move_dec", &dec_lbl, ACT_MOVE_DELTA, -1, None, minus_rsn.is_some());
                        push_btn(&mut btns, "move_inc", &inc_lbl, ACT_MOVE_DELTA, 1, None, plus_rsn.is_some());
                        let conf_lbl = format!(
                            "Confirm troop move ({} to {}, {} stay on {})",
                            plural(pm.moved_in, "unit"),
                            self.gs.map.islands[pm.to].name,
                            stay,
                            self.gs.map.islands[pm.from].name
                        );
                        push_btn(&mut btns, "move_confirm", &conf_lbl, ACT_MOVE_CONFIRM, 0, None, false);
                        for &id in &[pm.from, pm.to] {
                            let def = &self.gs.map.islands[id];
                            let ist = self.gs.islands[id];
                            let iid = format!("island_{id}");
                            let ilbl = format!("{} (You, {})", def.name, plural(ist.units, "unit"));
                            push_btn(&mut btns, &iid, &ilbl, ACT_ISLAND, id as i32, Some(id == pm.to), false);
                        }
                    } else if let Some(b) = &self.battle {
                        if !b.res.conquered && self.gs.islands[b.res.from].units >= 2 {
                            push_btn(&mut btns, "attack_again", "Attack Again", ACT_ATTACK_AGAIN, 0, None, false);
                            push_btn(&mut btns, "battle_stop", "Stop attack", ACT_BATTLE_STOP, 0, None, false);
                        } else {
                            push_btn(&mut btns, "battle_stop", "Continue", ACT_BATTLE_STOP, 0, None, false);
                        }
                    } else {
                        push_btn(&mut btns, "next_phase", self.gs.phase.next_label(), ACT_NEXT_PHASE, 0, None, false);
                        if self.gs.phase == Phase::Trade
                            || (self.gs.phase == Phase::Conquer && self.conquer_market_open)
                        {
                            for (i, g) in Good::ALL.into_iter().enumerate() {
                                let can_sell = self.gs.players[0].goods[g.idx()] > 0;
                                let buy_p = self.gs.market.buy_price(g);
                                let can_buy = self.gs.players[0].marks >= buy_p;
                                let sid = format!("sell_{i}");
                                let slbl = format!("Sell 1 {} for {} marks", g.name(), self.gs.market.sell_price(g));
                                let bid = format!("buy_{i}");
                                let blbl = format!("Buy 1 {} for {} marks", g.name(), buy_p);
                                push_btn(&mut btns, &sid, &slbl, ACT_SELL, i as i32, None, !can_sell);
                                push_btn(&mut btns, &bid, &blbl, ACT_BUY, i as i32, None, !can_buy);
                            }
                        }
                        if self.gs.phase == Phase::Conquer {
                            let blk = self.gs.raise_block(0, self.selected);
                            let (r_lbl, r_dis) = match blk {
                                None => ("Raise 1 unit".to_string(), false),
                                Some(b) => (format!("Raise 1 unit (unavailable: {})", b.label()), true),
                            };
                            push_btn(&mut btns, "raise_unit", &r_lbl, ACT_RAISE, 0, None, r_dis);

                            if let Some(RaiseBlock::Missing { tar, fish, timber }) = blk {
                                let cost = self.gs.missing_buy_cost(tar, fish, timber);
                                if self.gs.players[0].marks >= cost {
                                    let mlbl = format!("Buy missing goods for {cost} marks");
                                    push_btn(&mut btns, "buy_missing", &mlbl, ACT_BUY_MISSING, 0, None, false);
                                }
                            }

                            push_btn(
                                &mut btns,
                                "market",
                                "Market",
                                ACT_MARKET,
                                if self.conquer_market_open { 0 } else { 1 },
                                Some(self.conquer_market_open),
                                false,
                            );
                            if self.conquer_market_open {
                                push_btn(&mut btns, "market_close", "Close market", ACT_MARKET, 0, None, false);
                            }
                        }

                        for id in 0..self.gs.map.len() {
                            let def = &self.gs.map.islands[id];
                            let ist = self.gs.islands[id];
                            let who = ist
                                .owner
                                .map(|o| self.gs.players[o as usize].name.as_str())
                                .unwrap_or("Neutral");
                            let iid = format!("island_{id}");
                            let ilbl = format!("{} ({}, {})", def.name, who, plural(ist.units, "unit"));
                            push_btn(&mut btns, &iid, &ilbl, ACT_ISLAND, id as i32, Some(self.selected == Some(id)), false);
                        }
                    }
                    push_btn(&mut btns, "help", "Rules", ACT_HELP, 0, None, false);
                    push_btn(&mut btns, "mute", "Mute sound", ACT_MUTE, 0, Some(muted), false);
                }
                Screen::Result => {
                    push_btn(&mut btns, "play_again", "Play Again", ACT_PLAY_AGAIN, 0, None, false);
                    push_btn(&mut btns, "to_title", "Return to Title", ACT_TO_TITLE, 0, None, false);
                }
            }
        }

        let mut json = String::with_capacity(1024);
        let _ = std::fmt::Write::write_fmt(
            &mut json,
            format_args!("{{\"screen\":\"{scr_name}\",\"buttons\":["),
        );
        for (i, b) in btns.iter().enumerate() {
            if i > 0 {
                json.push(',');
            }
            let pressed_field = match b.pressed {
                Some(true) => ",\"pressed\":true",
                Some(false) => ",\"pressed\":false",
                None => "",
            };
            let dis_field = if b.disabled { ",\"disabled\":true" } else { "" };
            let _ = std::fmt::Write::write_fmt(
                &mut json,
                format_args!(
                    "{{\"id\":\"{}\",\"label\":\"{}\",\"code\":{},\"arg\":{}{pressed_field}{dis_field}}}",
                    json_escape(&b.id),
                    json_escape(&b.label),
                    b.code,
                    b.arg
                ),
            );
        }
        json.push(']');
        if self.help_open {
            let ht = self.help_full_text();
            let _ = std::fmt::Write::write_fmt(
                &mut json,
                format_args!(",\"help_text\":\"{}\"", json_escape(&ht)),
            );
        }

        let announce = self.pending_announce.take();
        if json == self.last_a11y_sig && announce.is_none() {
            return;
        }
        self.last_a11y_sig = json.clone();

        if let Some(msg) = announce {
            let _ = std::fmt::Write::write_fmt(
                &mut json,
                format_args!(",\"announce\":\"{}\"", json_escape(&msg)),
            );
        }
        json.push('}');
        platform::sync(&json);
    }

    fn update_map_ease(&mut self, dt: f32) {
        if self.screen != Screen::Game {
            self.eased_map_h = None;
            return;
        }
        let sw = screen_width();
        let sh = screen_height();
        let side_dock = sw >= 720.0 && sw > sh * 1.12;
        if side_dock {
            self.eased_map_h = None;
            return;
        }
        let top_h = if sw < 620.0 {
            88.0
        } else if sh < 450.0 {
            48.0
        } else {
            56.0
        };
        let target_mh = (sh - top_h - self.target_dock_h()).max(140.0);
        if self.waves_frozen() {
            self.eased_map_h = Some(target_mh);
            return;
        }
        match self.eased_map_h {
            None => self.eased_map_h = Some(target_mh),
            Some(cur) => {
                let diff = target_mh - cur;
                let max_step = (320.0 * dt).max(1.5);
                if diff.abs() <= max_step {
                    self.eased_map_h = Some(target_mh);
                } else {
                    self.eased_map_h = Some(cur + diff.signum() * max_step);
                }
            }
        }
    }

    fn frame(&mut self) {
        let dt = get_frame_time().min(0.1);
        self.time += dt;
        self.ui.dpi = screen_dpi_scale().clamp(1.0, 2.5);
        self.ui.theme = Theme::for_mode(platform::dark_mode());
        self.ui.warm_fonts();
        self.ui.begin_frame();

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
        if self.zoom_settle_t > 0.0 {
            self.zoom_settle_t -= dt;
            if self.zoom_settle_t <= 0.0 {
                self.terrain_zoom_bucket = self.view.zoom_bucket();
            }
        }

        self.process_debug_cmds();
        self.process_a11y_actions();
        self.update_map_ease(dt);
        self.update_pointer();
        self.handle_keyboard();
        self.poll_map_tap();
        self.update_ai(dt);
        self.update_map_ease(0.0);

        clear_background(self.ui.theme.sea_deep_top);

        let pre_draw_key = self.ui_state_key();
        let modal_p = self.help_open.then(|| {
            std::mem::take(&mut self.ui.p)
        });
        match self.screen {
            Screen::Title => self.draw_title(),
            Screen::Game => self.draw_game(),
            Screen::Result => self.draw_result(),
        }
        if let Some(mp) = modal_p {
            self.ui.p = mp;
        }
        self.draw_help_overlay();
        self.ui.draw_hover_tips(!self.touch_mode);
        if self.ui.p.released {
            self.press_at = None;
        }
        let buttons_match_state = self.ui_state_key() == pre_draw_key;
        self.draw_focus_and_emit_telemetry(buttons_match_state);
        self.sync_a11y_dom();
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push(' '),
            '\r' => {}
            _ => out.push(c),
        }
    }
    out
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut app = App::new();
    app.frame();
    platform::ready();
    next_frame().await;
    loop {
        app.frame();
        next_frame().await;
    }
}
