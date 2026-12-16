# Saaristo v0.2.0 — Implementation Spec

_Status: ready to implement · Written 2026-12-12 from `notes/INTENT-020.md` · Target: one long implementation session._

This spec is the contract for v0.2.0. It is written against the v0.1.0 code at commit `5e3fdbb` and names real files, types and functions. Where it says **MUST**, the acceptance tests in §13 check it.

**Kim's feedback (verbatim):** "Saaristo looks and feel is boring, should look like real archipelago, text later unreadable, islands should be different sizes, more difficulty levels and areas to choose from".

---

## 0. Ground rules and constraints

- Stack stays the same: Rust stable + `macroquad = 0.4.16` (default-features off) → `wasm32-unknown-unknown`, no `wasm-bindgen`. WASM keeps loading lazily from `web/index.html` (existing `fetchWasm` + loader).
- **Procedural art only.** No image, font or audio assets. Everything is drawn with macroquad shapes into a cached render target (see §5).
- **Size budget:** release `site/saaristo.wasm` gzip **≤ 266,240 bytes (260 KiB)**. v0.1.0 is 195,491 bytes. `scripts/build-web.sh` MUST fail (exit 1) if gzip is over budget (see §11).
- GitHub Pages deploys on push to `main` only (`.github/workflows/pages.yml` stays as it is). Do not add scheduled Actions.
- Licence stays proprietary (`LICENSE`, "All rights reserved"). Don't add MIT anywhere. Keep the **Preview** label.
- `GameState` stays pure, deterministic and render-free (`src/sim.rs`). Map data stays in Rust.
- Don't break the hidden a11y layer contract (`saaristo_sync` JSON → `<nav id="a11y-controls">`) or the `SAARISTO {...}` debug telemetry format. Only add fields.
- Keep e2e free of fixed sleeps. Wait on telemetry, the same way `tests/e2e/run.mjs` does now.

### Suggested implementation order (each step leaves `cargo test` green)

1. Data model refactor: `MapDef`, `IslandSize`, `Vec` islands, `Rc<MapDef>` in `GameState` (§1). Port existing tests.
2. Island sizes: production, capacity, defence, wealth (§2), with unit tests.
3. Difficulty profiles (§3), with unit and balance tests.
4. Map catalogue and random map generator (§4), with tests.
5. Serialization v2, autosave/resume, settings persistence (§8).
6. Terrain renderer, render-target cache, owner visuals, label layout (§5, §6).
7. UI: setup screen, phone HUD strip, docks, trade labels, raise reason, market in Conquer, attack/move styling, pinch/zoom (§7, §9).
8. Text size and contrast pass (§6.4), with unit tests.
9. Version bump and docs (§11).
10. E2E extensions and screenshot matrix (§13.2–13.3). Run everything locally.

---

## 1. Data model refactor (maps become data)

### 1.1 Files

| File | Role after v0.2.0 |
|---|---|
| `src/map.rs` | Types only: `Good` (unchanged), **new** `IslandSize`, `IslandDef`, `MapDef`, `MapId`, adjacency helpers, `island_outline` (rewritten, §5.2). |
| `src/maps.rs` (**new**) | Static data for the 4 hand-made maps plus `random_map(seed)` generator. `pub fn build_map(id: MapId) -> MapDef`. |
| `src/terrain.rs` (**new**) | Procedural coastline geometry and the static terrain render-target cache (§5). |
| `src/render.rs` | Layout, per-frame dynamic map layer (owners, badges, labels, highlights, waves), label collision (§6.2). |
| `src/sim.rs`, `src/ai.rs`, `src/main.rs`, `src/ui.rs` | Updated as described below. |

### 1.2 Types (`src/map.rs`)

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum IslandSize { Skerry = 0, Small = 1, Medium = 2, Large = 3 }

impl IslandSize {
    pub const ALL: [IslandSize; 4];
    pub fn name(self) -> &'static str;        // "Skerry" | "Small" | "Medium" | "Large"
    pub fn production(self) -> i32;           // §2 table
    pub fn capacity(self) -> i32;             // §2 table
    pub fn island_value(self) -> i32;         // §2 table (marks, wealth scoring)
    pub fn neutral_garrison(self) -> i32;     // §2 table
    pub fn defence(self) -> DefenceBonus;     // §2 table
    pub fn visual_scale(self) -> f32;         // §2 table
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DefenceBonus { None, RockyShore, Fortified }

#[derive(Clone, Debug, PartialEq)]
pub struct IslandDef {
    pub id: usize,
    pub name: String,          // full display name, e.g. "Stora Fjäderägg"
    pub short: String,         // ≤ 9 chars for label collision fallback, e.g. "Fjäderägg"
    pub u: f32, pub v: f32,    // normalized [0.05..0.95]
    pub size: IslandSize,
    pub good: Good,
    pub shape_seed: u32,       // per-island coastline seed (§5.2)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum MapId { Turku, Aland, HelsinkiPorvoo, Kvarken, Random(u32) }

impl MapId {
    pub fn key(self) -> &'static str;          // "turku" | "aland" | "helsinki" | "kvarken" | "random"
    pub fn display(self) -> &'static str;      // "Turku archipelago" | "Åland" | "Helsinki–Porvoo" | "Kvarken" | "Random"
    pub fn from_key(key: &str, random_seed: u32) -> Option<MapId>;
    pub fn seed(self) -> u32;                  // 0 for fixed maps
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapDef {
    pub id: MapId,
    pub islands: Vec<IslandDef>,
    pub lanes: Vec<(usize, usize)>,
    pub starts: [(usize, usize); 4],   // (main, outpost) per seat
    adj: Vec<Vec<usize>>,              // precomputed in MapDef::new
}

impl MapDef {
    pub fn new(id: MapId, islands: Vec<IslandDef>, lanes: Vec<(usize, usize)>, starts: [(usize, usize); 4]) -> Self;
    pub fn len(&self) -> usize;
    pub fn are_adjacent(&self, a: usize, b: usize) -> bool;  // replaces free fn map::are_adjacent
    pub fn neighbors(&self, id: usize) -> &[usize];          // replaces free fn map::neighbors
    pub fn domination_target(&self) -> usize { (self.len() * 7).div_ceil(10) }
    pub fn validate(&self) -> Result<(), String>;            // planar, connected, starts valid (§4.3), used in tests
}
```

Delete `ISLAND_COUNT`, `ISLANDS`, `SEA_LANES`, `START_PAIRS` and the free `are_adjacent`/`neighbors` functions. Every use (render.rs ×5, ai.rs ×9, sim.rs ×10, main.rs ×19) switches to `gs.map.*`. The compiler will list them.

The `Good` glyph set (`ui.rs::GLYPHS`) MUST gain `– − × …` (en dash, minus, multiply, ellipsis) so map names and trade labels render. Extend `Ui::safe` to match.

### 1.3 `GameState` changes (`src/sim.rs`)

```rust
pub struct GameState {
    pub map: std::rc::Rc<MapDef>,          // NEW. Rc keeps AI-search clones cheap; Rc<T: PartialEq> keeps derive(PartialEq).
    pub islands: Vec<IslandState>,         // was [IslandState; ISLAND_COUNT]
    ...all existing fields unchanged...
}

pub struct MatchConfig {                   // NEW
    pub seed: u64,
    pub ai_count: usize,                   // 1..=3
    pub difficulty: AiDifficulty,
    pub max_rounds: u32,
    pub map: MapId,
}

impl GameState {
    pub fn new(cfg: &MatchConfig) -> (Self, Vec<SimEvent>);
    pub fn new_with_players(seed: u64, map: MapId, players: Vec<Player>, max_rounds: u32) -> (Self, Vec<SimEvent>);
    pub fn domination_target(&self) -> usize;              // was an associated fn; now self.map.domination_target()
    pub fn capacity(&self, island: usize) -> i32;
    pub fn raise_block(&self, pid: u8, island: Option<usize>) -> Option<RaiseBlock>;  // §7.6
    pub fn difficulty(&self) -> Option<AiDifficulty>;      // difficulty of the first AI seat, for UI/save labels
}
```

`outcome_reason_text` uses `self.map.len()` in place of `ISLAND_COUNT`. `WinReason::Domination.label()` becomes `"Domination"`; the percentage moves into `outcome_reason_text` (`"Domination (holds 13 of 18 islands)"`).

Add a shared helper `pub fn plural(n: i32, word: &str) -> String` in `sim.rs`: `1 unit`, `2 units`, `1 island`, `0 islands`. Use it for **every** user-visible unit or island count: dock lines, a11y labels, announcements, hints and standings.

---

## 2. Island sizes (gameplay)

### 2.1 Size table (authoritative; also shown in the Rules overlay)

| Size | Production / turn | Capacity (max units) | Island value (wealth) | Neutral garrison | Defence bonus | Visual radius × base |
|---|---|---|---|---|---|---|
| **Skerry** | 1 | 4 | 20 mk | 1 | **Rocky shore**: the defender re-rolls each die showing 1, once | 0.55 |
| **Small** | 1 | 6 | 40 mk | 1 | — | 0.80 |
| **Medium** | 2 | 9 | 70 mk | 2 | — | 1.00 |
| **Large** | 3 | 12 | 110 mk | 4 | **Fortified**: +1 to the defender's highest die (max 6) | 1.40 |

Rationale (exact odds for a 3-vs-2 roll, computed by enumeration): expected defender losses per roll are 1.08 with no bonus, 0.89 when Fortified and 0.91 with Rocky shore. The chance the attacker kills both defenders drops from 37% to 24% (Fortified) or 29% (Rocky shore). So Large islands are clearly harder to take but not untakeable. Skerries are just as sticky per roll, but they hold at most 4 units and are worth little. Small and Medium keep plain Risk odds. Starting islands are always Medium + Small/Skerry, so every seat starts with 3 production/turn.

### 2.2 Rules in `sim.rs`

- **Production** (`run_production`): `amount = def.size.production()`.
- **Capacity:**
  - `Action::RaiseUnit` fails with `Err("Island full")` if `units >= capacity`.
  - `Action::MoveUnit` fails with `Err("Destination island full")` if `to.units >= capacity(to)`.
  - On conquest, `move_in = min(attacker_units - 1, capacity(to)).max(1)`. Units that don't fit stay on `from`.
  - Neutral garrisons and starting units (main 4, outpost 2) are always ≤ capacity. `MapDef::validate` checks this.
- **Defence:** refactor `resolve_battle` into testable pure helpers:
  ```rust
  pub fn apply_defence_bonus(bonus: DefenceBonus, def_dice: &mut Vec<u8>, rng: &mut Rng) -> bool; // true if any die changed
  pub fn compare_dice(att_sorted_desc: &[u8], def_sorted_desc: &[u8]) -> (i32 /*att_loss*/, i32 /*def_loss*/);
  ```
  Order: roll attacker dice → roll defender dice → sort both descending → `apply_defence_bonus` (RockyShore: re-roll each 1 once using `rng.roll_d6()`, then re-sort; Fortified: `def[0] = (def[0] + 1).min(6)`) → `compare_dice` (ties go to the defender, as now). The bonus applies to neutral defenders too.
- `BattleResult` gains `pub def_dice_raw: Vec<u8>` (sorted, before the bonus) and `pub def_bonus: DefenceBonus` (`None` if it changed nothing). The dice UI uses them (§7.8).
- **Wealth:** `island_val = Σ size.island_value()`. `ISLAND_VALUE_PER_SIZE` is removed.
- `Player::can_raise_unit` stays (goods check). The capacity check lives in `GameState::raise_block`.

### 2.3 Rules overlay text (`draw_help_overlay`)

Add a "Island sizes" block with the §2.1 table in compact form, e.g. `Large · +3 · max 12 · Fortified (+1 top die)`. Also add:

- **"How you lose"**: "You are defeated if you lose your last island, or if a rival has more wealth than you when round 12 ends. Rivals who lose all islands are out."
- "You can trade during Trade **and** Conquer."
- "Win instantly by holding N of M islands", with N/M taken from the current map (on the title screen, from the selected map).

The help overlay must stay readable at 360×780 (≥ 14 px text). If it doesn't fit, it gets two pages (`Next ›` / `‹ Back` buttons, a11y ids `help_next`/`help_prev`). It must not shrink text below the minimum.

---

## 3. Difficulty levels

### 3.1 Enum and profile

```rust
pub enum AiDifficulty { Easy, Normal, Hard, Expert }   // sim.rs

pub struct AiProfile {               // ai.rs; pub fn profile(d: AiDifficulty) -> AiProfile
    pub max_trades: u8,
    pub want_sets: i32,              // unit-cost sets the AI tries to hold (non-final round)
    pub buy_premium: i32,            // max price above base the AI pays
    pub sell_min_premium: i32,       // AI sells excess only when sell price ≥ base + this (smart traders)
    pub max_raises: u8, pub max_moves: u8, pub max_attacks: u8,
    pub attack_margin2: i32,         // in half-units: attack if 2*att_force ≥ 2*def_eff + margin2
    pub focus_leader: bool,          // retarget the runaway leader
    pub keep_front_garrison: bool,   // never leave a 1-unit island adjacent to a human/leader island
    pub start_bonus_marks: i32,      // applied to AI seats in GameState::new
    pub start_bonus_units: (i32, i32), // (main, outpost) extra units, clamped to capacity
    pub start_bonus_goods: i32,      // +n of each good
}
```

| Param | Easy | Normal | Hard | Expert |
|---|---|---|---|---|
| max_trades | 2 | 12 | 16 | 20 |
| want_sets | 1 | 6 | 6 | 8 |
| buy_premium | 0 | 7 | 5 | 3 (7 if a set completes a planned attack this turn) |
| sell_min_premium | — (sells only ≥3 stock) | — (v0.1 rule) | 1 | 2 |
| raises / moves / attacks | 1 / 1 / 1 | 8 / 10 / 14 | 10 / 12 / 18 | 12 / 14 / 24 |
| attack rule | `att ≥ def_eff + 3` | v0.1 rule on `def_eff` | `2att ≥ 2def_eff + 1` or (`att ≥ 4` and `def_eff ≤ 2`) | Hard rule, plus chain attacks after a conquest while `att ≥ 3` |
| target scoring | first valid | weakest | prefers Large/Medium, human/leader-owned, weak garrisons | Hard + `focus_leader` (§3.2) |
| keep_front_garrison | no | no | yes | yes |
| start bonus (AI seats) | −6 marks | 0 | +6 marks, +1 unit main | +12 marks, +1 unit main & outpost, +1 each good |
| final-round wealth preservation | no | v0.1 | v0.1 | v0.1 + sells nothing below base |

`def_eff` (effective defence, half-units) = `2*units + (Fortified ? 2 : 0) + (RockyShore ? 1 : 0)`. All difficulties use it, so the AI respects the new size bonuses. All AI actions must also respect capacity: never raise or move into a full island.

### 3.2 Expert `focus_leader`

A seat is the **leader** if it owns ≥ `domination_target − 3` islands, or its wealth is ≥ 1.2× the second-highest. If the leader isn't this AI, Expert adds +50 to the target score for leader-owned islands and skips attacks on third parties that don't border the leader.

### 3.3 Setup and persistence

- The title screen gets 4 segmented buttons `Easy | Normal | Hard | Expert`. a11y ids are `diff_0`..`diff_3`, labels `"Easy AI difficulty"` … `"Expert AI difficulty"`, and each has `pressed`. Under the segment goes a one-line description, ≥ 14 px:
  - Easy: "Relaxed AI, weaker start."
  - Normal: "Fair fight."
  - Hard: "Sharp trader, attacks at even odds, +6 mk start."
  - Expert: "Ruthless, targets the leader, bigger start."
- Persist in `saaristo-settings-v2` (§8.3). `?difficulty=easy|normal|hard|expert` (debug only) overrides it.
- Serialization kinds: Human 0, Easy 1, Normal 2, Remote 3, **Hard 4, Expert 5**.

---

## 4. Maps / areas

### 4.1 Catalogue

| Key | Display | Islands | Domination | Character |
|---|---|---|---|---|
| `turku` | Turku archipelago | 16 | 12 | Classic, balanced grid with 3 Large islands in the centre and east |
| `aland` | Åland | 18 | 13 | One huge central Large (Fasta Åland, 4 neutral), many outer skerries |
| `helsinki` | Helsinki–Porvoo | 14 | 10 | Wide, compact coastal strip, fast and aggressive |
| `kvarken` | Kvarken | 20 | 14 | Skerry-heavy strait (7 skerries), one Large (Replot) |
| `random` | Random | 12–22 | ⌈0.7·n⌉ | Seeded generator (§4.4) |

The hand-made map data below has been checked: lanes are planar (no crossings), the graph is connected, every lane stays ≥ 0.06 away from non-endpoint islands, island centres are ≥ 0.17 apart, every island has degree ≥ 2, start main/outpost pairs are adjacent, start mains are Medium, and **no two seats' start islands are adjacent**. Use the tables verbatim. `shape_seed = 1000 * map_index + 101 * (i + 1)`. Goods are listed per island. Neutral garrison comes from size (§2.1).

`short` names (others equal `name`): Fasta Åland→`Åland`, Stora Fjäderägg→`Fjäderägg`, Sydostbrotten→`Sydost`, Mickelsörarna→`Mickelsör`, Molpehällorna→`Molpe`, Södra Vallgrund→`Vallgrund`, Suomenlinna→`Linna`, Santahamina→`Santa`, Kaunissaari→`Kaunis`, Pirttisaari→`Pirtti`, Valsörarna→`Valsör`, Signilskär→`Signil`, Lumparland→`Lumpar`, Hiittinen→`Hiitti`, Gullkrona→`Gullkr`, Rymättylä→`Rymätt`, Holmögadd→`Holmögd`, Fjärdgrund→`Fjärdgr`.

#### 4.1.1 `turku` (seat 0 start = Berghamn + Utö → turn 1 goods `[2,3,1]`, same as v0.1 so the existing e2e production assertion still holds)

| # | Name | u | v | Size | Good |
|---|---|---|---|---|---|
| 0 | Iniö | 0.20 | 0.12 | Medium | Timber |
| 1 | Kustavi | 0.45 | 0.08 | Small | Tar |
| 2 | Velkua | 0.66 | 0.20 | Small | Tar |
| 3 | Rymättylä | 0.86 | 0.14 | Medium | Fish |
| 4 | Houtskär | 0.12 | 0.38 | Medium | Tar |
| 5 | Korpo | 0.34 | 0.42 | Large | Timber |
| 6 | Nauvo | 0.60 | 0.40 | Medium | Tar |
| 7 | Pargas | 0.86 | 0.38 | Large | Timber |
| 8 | Berghamn | 0.10 | 0.62 | Medium | Fish |
| 9 | Nötö | 0.40 | 0.65 | Small | Fish |
| 10 | Gullkrona | 0.62 | 0.62 | Small | Timber |
| 11 | Kimito | 0.86 | 0.62 | Large | Tar |
| 12 | Utö | 0.20 | 0.90 | Skerry | Tar |
| 13 | Jurmo | 0.40 | 0.88 | Skerry | Fish |
| 14 | Rosala | 0.64 | 0.86 | Small | Timber |
| 15 | Hiittinen | 0.86 | 0.86 | Medium | Fish |

Lanes: `(0,1), (2,3), (4,5), (5,6), (6,7), (8,9), (9,10), (10,11), (12,13), (13,14), (14,15), (0,4), (4,8), (8,12), (1,5), (5,9), (9,13), (2,6), (6,10), (10,14), (3,7), (7,11), (11,15), (0,5), (2,7), (5,10), (9,12), (10,15)`
Starts: `(8,12), (3,2), (0,1), (15,14)`

#### 4.1.2 `aland`

| # | Name | u | v | Size | Good |
|---|---|---|---|---|---|
| 0 | Signilskär | 0.06 | 0.42 | Skerry | Tar |
| 1 | Eckerö | 0.16 | 0.26 | Medium | Fish |
| 2 | Fasta Åland | 0.32 | 0.38 | Large | Timber |
| 3 | Simskäla | 0.48 | 0.10 | Skerry | Fish |
| 4 | Vårdö | 0.52 | 0.28 | Small | Tar |
| 5 | Lumparland | 0.50 | 0.50 | Small | Timber |
| 6 | Lemland | 0.32 | 0.64 | Medium | Tar |
| 7 | Lågskär | 0.20 | 0.88 | Skerry | Fish |
| 8 | Föglö | 0.58 | 0.70 | Medium | Fish |
| 9 | Sottunga | 0.72 | 0.56 | Small | Tar |
| 10 | Kökar | 0.74 | 0.88 | Medium | Fish |
| 11 | Kumlinge | 0.70 | 0.34 | Medium | Timber |
| 12 | Seglinge | 0.66 | 0.12 | Skerry | Tar |
| 13 | Enklinge | 0.84 | 0.24 | Skerry | Fish |
| 14 | Brändö | 0.90 | 0.08 | Medium | Timber |
| 15 | Lappo | 0.92 | 0.42 | Small | Fish |
| 16 | Husö | 0.90 | 0.66 | Small | Timber |
| 17 | Rödhamn | 0.44 | 0.86 | Skerry | Tar |

Lanes: `(0,1), (0,2), (1,2), (2,3), (2,4), (2,5), (2,6), (6,7), (5,6), (6,17), (7,17), (5,8), (4,5), (3,4), (3,12), (4,11), (11,12), (12,14), (12,13), (13,14), (11,13), (13,15), (11,15), (9,11), (5,9), (8,9), (8,17), (8,10), (10,17), (9,16), (10,16), (15,16), (5,11)`
Starts: `(6,7), (14,13), (1,0), (10,16)`

#### 4.1.3 `helsinki`

| # | Name | u | v | Size | Good |
|---|---|---|---|---|---|
| 0 | Harmaja | 0.08 | 0.80 | Skerry | Fish |
| 1 | Suomenlinna | 0.16 | 0.56 | Medium | Tar |
| 2 | Vallisaari | 0.28 | 0.72 | Small | Timber |
| 3 | Santahamina | 0.36 | 0.48 | Medium | Timber |
| 4 | Laajasalo | 0.28 | 0.20 | Large | Tar |
| 5 | Isosaari | 0.42 | 0.88 | Small | Tar |
| 6 | Villinki | 0.50 | 0.30 | Small | Fish |
| 7 | Kaunissaari | 0.58 | 0.64 | Medium | Fish |
| 8 | Granö | 0.64 | 0.14 | Medium | Timber |
| 9 | Söderskär | 0.68 | 0.88 | Skerry | Tar |
| 10 | Pirttisaari | 0.76 | 0.46 | Small | Timber |
| 11 | Pellinki | 0.88 | 0.22 | Large | Fish |
| 12 | Emäsalo | 0.90 | 0.62 | Medium | Tar |
| 13 | Rönnskär | 0.92 | 0.88 | Skerry | Fish |

Lanes: `(0,1), (0,2), (1,2), (1,3), (1,4), (2,3), (2,5), (3,4), (3,6), (4,6), (3,7), (2,7), (5,7), (6,8), (7,9), (5,9), (7,10), (6,10), (8,10), (8,11), (10,11), (10,12), (11,12), (12,13), (9,13), (4,8)`
Starts: `(1,0), (12,13), (8,6), (7,5)`

#### 4.1.4 `kvarken`

| # | Name | u | v | Size | Good |
|---|---|---|---|---|---|
| 0 | Holmögadd | 0.06 | 0.74 | Skerry | Fish |
| 1 | Holmön | 0.14 | 0.48 | Medium | Timber |
| 2 | Ängesön | 0.10 | 0.20 | Small | Tar |
| 3 | Stora Fjäderägg | 0.26 | 0.30 | Skerry | Fish |
| 4 | Sydostbrotten | 0.30 | 0.62 | Skerry | Tar |
| 5 | Fjärdgrund | 0.26 | 0.88 | Skerry | Fish |
| 6 | Norrskär | 0.42 | 0.10 | Skerry | Fish |
| 7 | Valsörarna | 0.44 | 0.42 | Small | Fish |
| 8 | Rönnskär | 0.46 | 0.74 | Medium | Timber |
| 9 | Mickelsörarna | 0.58 | 0.24 | Small | Tar |
| 10 | Molpehällorna | 0.60 | 0.56 | Skerry | Timber |
| 11 | Bredskär | 0.62 | 0.90 | Skerry | Tar |
| 12 | Björkö | 0.72 | 0.40 | Medium | Fish |
| 13 | Södra Vallgrund | 0.74 | 0.70 | Medium | Timber |
| 14 | Köklot | 0.74 | 0.12 | Small | Fish |
| 15 | Replot | 0.90 | 0.48 | Large | Tar |
| 16 | Bergö | 0.84 | 0.90 | Medium | Fish |
| 17 | Panike | 0.92 | 0.28 | Small | Timber |
| 18 | Österö | 0.94 | 0.70 | Small | Tar |
| 19 | Maxmo | 0.92 | 0.08 | Medium | Timber |

Lanes: `(0,1), (0,4), (0,5), (1,2), (1,3), (1,4), (2,3), (2,6), (3,6), (3,7), (3,4), (4,7), (4,5), (5,8), (6,7), (6,9), (7,9), (7,10), (7,8), (8,10), (8,11), (5,11), (9,14), (9,12), (9,10), (10,12), (10,13), (11,13), (12,14), (12,15), (12,13), (13,15), (13,16), (14,19), (14,17), (12,17), (17,19), (15,17), (15,18), (13,18), (16,18)`
Starts: `(1,4), (19,14), (16,18), (8,11)`

### 4.2 Map coordinates and aspect

`Layout::island_pos` keeps mapping `u,v` into `chart_rect` (padding unchanged). `chart_rect` aspect clamps stay. `base_island_radius` scales with island count so dense maps don't collide:

```
base = (min(chart.w, chart.h) * 0.62 / sqrt(n as f32)).clamp(14.0, 40.0) * 0.5
visual_radius(id) = base * size.visual_scale()
```

Hit rect stays ≥ 44×44 CSS px (`max(visual_radius, 22.5)`). On overlap, the nearest centre wins.

### 4.3 `MapDef::validate` (used by unit tests)

Checks: (a) `n` in 12..=22; (b) no two lanes properly intersect (segment-segment orientation test, shared endpoints allowed); (c) graph connected; (d) min degree ≥ 2, max degree ≤ 6; (e) every lane's distance to every non-endpoint island centre ≥ 0.05; (f) island centres pairwise ≥ `0.45/sqrt(n)`; (g) each `starts[k]` pair adjacent, main is Medium, outpost is Small or Skerry; (h) the 8 start islands are distinct; (i) for fixed maps, no lane connects islands of different seats' start pairs; (j) start units and neutral garrisons ≤ capacity; (k) all three goods present ≥ 3 times; (l) names unique and every char is in `GLYPHS`.

### 4.4 Random map generator (`maps::random_map(seed: u32) -> MapDef`)

Deterministic from `seed` via `sim::Rng` (SplitMix64, seeded `seed as u64 ^ 0xA5A5_5A5A`):

1. `n = 12 + (rng % 11)`.
2. **Positions:** dart-throwing Poisson disk in `[0.07, 0.93]²`, min distance `d = 0.62 / sqrt(n)`, up to 60 tries per island. If placement fails, shrink `d` by 5% and restart (max 4 restarts, so `d ≥ 0.50/sqrt(n)`, which keeps rule (f) satisfied).
3. **Lanes:** Kruskal Euclidean MST (planar by construction). Then add candidate edges in ascending length while `len ≤ 1.7 × median(MST edge)`, the edge crosses no existing lane, keeps 0.05 clearance from other islands, and both endpoint degrees stay < 5. Then add edges (same rules, length cap relaxed to 2.2×) until every island has degree ≥ 2.
4. **Sizes:** shuffle a size bag with ≈ 25% Skerry, 30% Small, 30% Medium, 15% Large, guaranteeing ≥ 1 Large and ≥ 4 Medium.
5. **Goods:** round-robin `Tar, Fish, Timber` over a shuffled order.
6. **Starts:** seat 0 = Medium island with max `(v − u)` (south-west). Each next seat picks the Medium island maximising its minimum BFS distance to already chosen start islands. Outpost = adjacent Small/Skerry with a different good if possible, else any adjacent Small/Skerry. If there is none, convert the smallest adjacent neighbour to Small. If seats end up adjacent (possible on small maps), that's allowed, but prefer distance ≥ 2.
7. **Names:** shuffle this pool and take `n`. Use `short = name` when ≤ 9 chars, else the first 8 chars + "…":
   `Airisto, Askö, Bjärnö, Brunskär, Dalsbruk, Fiskö, Granholm, Hanka, Högsåra, Innamo, Kasnäs, Keistiö, Kirjais, Lillmälö, Mossala, Norrskata, Pensar, Sandö, Själö, Stenskär, Storön, Sorpo, Taalintehdas, Trunsö, Vänö, Ytterö, Örö, Hellsö, Ängsö, Lökholm, Kuggö, Jungfruskär, Holma, Saverkeit, Heisala, Ahvensaari, Kaitainen, Lövö, Pähkinäinen, Rönnö`.
8. `shape_seed = hash(seed, i)`.

The "Random" chip on the setup screen shows the current seed (`Random #4821`). A **"New layout"** button (a11y id `map_reseed`) draws a fresh seed. The seed persists in settings.

---

## 5. Real archipelago look (rendering)

Target mood: Finnish Archipelago Sea from a low-flying plane in summer (light mode) and at white-night dusk (dark mode). Pink-grey rapakivi granite shores, thin sand/shingle rims, dark pine woods, falu-red cottages, turquoise shallows fading to deep blue, dashed ferry routes.

### 5.1 Layer stack

| # | Layer | Cached? | Contents |
|---|---|---|---|
| 1 | Sea base | cache | Vertical gradient `sea_deep_top → sea_deep_bottom` over `map_rect`. Extremely subtle large-scale noise (4–6 big blobs at 6% alpha) so open water isn't flat. Remove the v0.1 chart grid lines. |
| 2 | Depth shading | cache | For each island, from outermost in: noisy outline scaled ×2.0 (`sea_mid`, α .55), ×1.55 (`sea_shallow`, α .75), ×1.22 (`sea_shoal`, α 1.0). Decorative skerries get only ×1.6 shoal. |
| 3 | Ferry lanes | cache | Dashed (dash 9, gap 6 px), 2 px, `lane` colour, trimmed to the ×1.15 coastline of each endpoint. Small round buoy dot every ~70 px. |
| 4 | Land | cache | Sand/shingle rim = outline ×1.06 `sand` (Skerry: no sand, granite only). Land fill = outline ×1.0 `granite`. Inner vegetation = outline ×0.78 `forest_floor` (Small+). |
| 5 | Details | cache | **Pines:** dark-green 3-vertex triangles + 1 px shadow, Poisson-scattered inside ×0.72. Count: Skerry 0, Small 5, Medium 10, Large 18 (scaled by radius). **Granite outcrops:** 2–4 irregular light-grey blobs on the shore band. **Villages:** Medium 1 and Large 2 clusters of 3–5 red cottages (rect `w=0.12r, h=0.08r`, falu red, 1 px white gable trim, dark roof line) on the land band, kept out of the label area. **Skerry seamark:** tiny white/black day-mark or lighthouse (3-rect stack). **Decorative rocks:** 1–3 tiny non-clickable granite blobs per island at 1.25–1.7r, rejected if within 10 px of any lane. |
| 6 | Waves | per frame | 40–70 short 2-segment arcs (`draw_line`) at seeded deep-water positions (≥ 1.8r from any island and ≥ 8 px from lanes). Each drifts ±4 px and pulses alpha `0.25 + 0.2*sin(t*1.3 + phase)`. Static when `prefers-reduced-motion: reduce` (new import `saaristo_reduced_motion() -> i32`). Optional: 1 px shimmering surf line along the ×1.10 coast for owned islands only, at 30% alpha. |
| 7 | Dynamic lanes | per frame | Attack/move highlights (§7.7), battle highlight. |
| 8 | Ownership | per frame | §5.3. |
| 9 | Labels & badges | per frame | §6.2. |
| 10 | Selection/focus | per frame | Selection = 3 px accent outline at ×1.16 + soft pulsing glow. Keyboard focus ring as now (`focus_ring`). |
| 11 | Popups | per frame | Existing `FloatingPopup`s, ≥ 16 px text on a plate. |

### 5.2 Coastline geometry (`terrain.rs`)

`island_outline(seed, size) -> Vec<(f32, f32)>` on the unit circle. Rewrite the old 8-point version:

- Vertex count `k`: Skerry 14, Small 22, Medium 30, Large 40.
- Radius `ρ(θ) = 1 + Σ_{o=1..3} a_o · sin(f_o θ + φ_o)` with `f = (2..3, 4..6, 9..13)`, `a = (0.16, 0.09, 0.05)`, seeded phases/frequencies. Add a per-island elongation `e ∈ [0.75, 1.0]` and rotation `α` (Large/Medium: e ∈ [0.6, 0.9] for long glacial ridges in NW–SE orientation ±25°, which is typical of the Finnish archipelago). Clamp `ρ ≥ 0.55` so the polygon stays **star-shaped**. That allows fan triangulation from the centre with `draw_triangle`.
- Large islands get 1–2 inlets: multiply ρ by `1 − 0.35·exp(−((θ−θi)/0.18)²)`.
- `Layout` scales the outline by `visual_radius`. The same polygon serves hit-testing (point-in-star: compare distance with `ρ(θ)·r`) for precise taps on irregular islands. Keep the ≥ 44 px fallback rect.

Precompute outlines once per map (`Vec<Vec<(f32,f32)>>` in a `TerrainGeom` struct held by `App`). Don't recompute per frame.

### 5.3 Ownership: readable without relying on colour

Per owned island, every frame:

1. **Shore ring:** owner-colour stroke following the ×1.10 outline, 3 px (4 px if selected), plus the owner **pattern** drawn along the ring. Reuse `draw_owner_pattern` semantics: You = double ring, Kari = outward ticks, Signe = dots, Olof = bars. Neutral = thin dashed granite-grey ring.
2. **Flag:** pennant on a 1 px pole at the island's upper-right shore, owner colour, 10×7 px (×dpi scale). Neutral has no flag.
3. **Badge** (§6.2): rounded plate in owner colour with the **letter + unit count**, e.g. `Y 4`. Neutral: `· 2` on a granite plate. When the island is selected or focused, also show capacity: `Y 4/9`.

Ring vs water and badge plate vs background MUST reach ≥ 3:1 contrast in both themes (§6.4 test).

### 5.4 Palette additions (`Theme`)

Add these tokens (light / dark). They are starting values; tune them so the §6.4 contrast tests pass:

| Token | Light | Dark |
|---|---|---|
| `sea_deep_top` / `sea_deep_bottom` | `#5E9CC4` / `#4F8DB8` | `#0B2236` / `#081A2B` |
| `sea_mid` | `#79B3D3` | `#123452` |
| `sea_shallow` | `#9ED0E2` | `#1B4A66` |
| `sea_shoal` | `#C4E6EE` | `#26607A` |
| `sand` | `#E8DCB4` | `#8C8466` |
| `granite` | `#B9A9A1` (pink-grey) | `#6E6560` |
| `forest_floor` | `#6E8F5A` | `#33492F` |
| `pine` | `#2E5233` | `#1C3320` |
| `cottage` | `#A3372A` | `#8A2E24` |
| `label_plate` | `#FFFFFF` α .92 | `#0A1626` α .90 |
| `border` (raised) | ≥ 3:1 vs `panel` (e.g. `#5F7A94`) | ≥ 3:1 vs `panel` (e.g. `#5B7EA3`) |

Player colours stay hue-distinct. Check each against `label_plate`/badge ink for ≥ 4.5:1. Dark gold (seat 2) keeps dark ink.

### 5.5 Terrain cache (render target)

- `struct TerrainCache { rt: RenderTarget, key: CacheKey, builds: u32 }` with `CacheKey = (map_id, sw_px, sh_px, dpi_bits, dark, zoom_bucket)`.
- Build into `render_target(w_px, h_px)` where `w_px = map_rect.w * dpi * zoom_build` (clamped to ≤ 4096 per side), with `texture.set_filter(FilterMode::Linear)`. Use `Camera2D::from_display_rect(map_rect_in_world)` with `render_target: Some(rt.clone())`. **Mind the Y-flip:** macroquad 0.4 render targets come out vertically flipped relative to screen space with `from_display_rect`. Compensate (negate `zoom.y`, or `flip_y: true` when blitting) and verify with the "north at top" screenshot check (§13.3 S5). Call `set_default_camera()` afterwards.
- Blit each frame with one `draw_texture_ex` into `map_rect`, applying the current view transform (§9.5).
- Rebuild **only** when the key changes: resize, DPI change, theme flip, map change, or zoom settling into a new bucket (`zoom_bucket = round(zoom / 0.5)`, rebuilt 250 ms after the pinch ends). Expose `builds` in telemetry (`ui.terrain_builds`).
- Title/Result screens use `Layout::full_bleed`, which needs its own cache instance (or the same one keyed by rect).
- Per-frame budget: the dynamic layers must draw ≤ ~2,500 triangles at 22 islands. Add a debug counter if convenient.

### 5.6 Map preview thumbnails

`terrain::draw_map_preview(map: &MapDef, r: Rect, theme)` draws a cheap, uncached thumbnail: sea fill, shoal discs, island blobs (outline at 12 vertices), lanes as 1 px lines, start islands marked with tiny seat dots. It's used on the setup screen (§7.1). It must look visibly different for each map (§13.3 S3).

---

## 6. Readable text everywhere

### 6.1 Minimum sizes (CSS px, i.e. before DPI)

| Context | Phone (< 620 w) | Tablet / desktop |
|---|---|---|
| Body, buttons, dock text, hints, standings | **≥ 14** (prefer 15–16) | ≥ 16 |
| Island name labels | ≥ 14 | ≥ 15 |
| Unit badges | ≥ 15, bold-ish (double draw at +0.5 px offset if needed) | ≥ 16 |
| Dice face pips | die ≥ 44 px | die ≥ 52 px |
| Dice captions / battle text | ≥ 16 | ≥ 18 |
| Result headline / subline | ≥ 28 / ≥ 16 | ≥ 36 / ≥ 18 |

Enforcement:

- `Ui::text`, `text_fit` and `text_wrap` clamp the requested size to `Ui::MIN_TEXT_PX = 14.0`.
- `text_fit` no longer shrinks below 14. It truncates with `…` instead (new `Ui::ellipsize(s, size, max_w)`).
- `Ui` tracks `min_text_px_frame` (smallest size actually drawn this frame), reported in `ui` telemetry.
- Replace every literal under 14 in `main.rs` (e.g. `12.5`, `13.0`, `13.5` in `draw_standings_box`, `draw_dock_trade`, `draw_dock_conquer`) and in `render.rs`. Grep for `\b1[0-3]\.\d` and fix them all.
- `FONT_SIZES` atlas becomes `[14, 15, 16, 18, 20, 24, 28, 32, 36]`. `DESKTOP_SNAPS` gets the same additions.

### 6.2 Labels and badges with collision avoidance (`render.rs::layout_labels`)

Pure function, unit-testable without a GPU:

```rust
pub struct LabelBox { pub id: usize, pub rect: Rect, pub mode: LabelMode }   // mode: Full | Short | Hidden
pub struct BadgeBox { pub id: usize, pub rect: Rect }
pub fn layout_labels(items: &[LabelInput], bounds: Rect, measure: &dyn Fn(&str, f32) -> f32) -> (Vec<BadgeBox>, Vec<LabelBox>);
```

Algorithm:

1. **Badges first. They are never hidden.** Place each badge centred on the island (y offset −0.1r). If two badges overlap (rare on dense random maps at 360 px), nudge them apart along the centre-to-centre vector, up to 0.6r each, staying inside `bounds`.
2. **Label priority order:** selected → focused/cursor → battle from/to → Large → Medium → Small → Skerry, then by id.
3. Per label, try candidates in order and accept the first that doesn't overlap any badge, any accepted label, or the edges of `bounds` (with 2 px margin):
   (a) full name below the island; (b) full name above; (c) full name right; (d) full name left; (e) `short` in a→d order; (f) Hidden.
4. Plate = text box + 4 px horizontal / 2 px vertical padding, radius 4, `label_plate` colour, with a 1 px `border` outline in light mode.
5. A hidden label still shows on selection/focus (priority 1 forces it, which may hide others), and the island's full name always appears in the dock line and the a11y label.

The snapshot telemetry adds `labels: [{id,x,y,w,h,mode}]` and `badges: [{id,x,y,w,h}]` in CSS px (§10) so e2e can assert no overlaps.

### 6.3 HUD, docks, dice and victory text

- Top bar phone row 1: `R3/12 · Conquer · Your turn` at 16 px. Row 2 is the standings strip (§7.3), ≥ 14 px.
- Standings rows ≥ 14 px on phones (were 12.5/13), 18 px on side docks.
- Battle dock: `ATK`/`DEF` captions → `Attacker Y` / `Defender K` (≥ 16 px). Under any modified die show `+1` / `re-roll` chips plus a caption like `Fortified (Large): +1 on top die` (§7.8).
- Result screen: headline `Victory!` / `Defeated` (≥ 28 px phone), one plain-language reason line (§7.10), stats rows ≥ 16 px. All text sits on a solid card (`panel` α ≥ 0.97), never directly over the map.
- AI dock status text ≥ 15 px.

### 6.4 Contrast

Add `pub fn contrast_ratio(a: Color, b: Color) -> f32` (WCAG relative luminance, alpha pre-composited over the given background) in `ui.rs` with unit tests (§13.1 U-T*). Required:

| Pair | Min |
|---|---|
| `ink` / `panel`, `ink` / `panel_alt`, `ink` / `label_plate` (composited over `sea_mid` and `granite`) | 4.5 |
| `ink_dim` / `panel`, `ink_dim` / `panel_alt` | 4.5 |
| `accent_ink` / `accent` | 4.5 |
| `player_badge_ink(p)` / `player_color(p)` for p in 0..4 + neutral | 4.5 |
| `border` / `panel` (was ~2.3:1 in light) | 3.0 |
| `player_color(p)` / `sea_shoal` and / `sand` (shore ring) | 3.0 |
| disabled button text / `btn_disabled` | 4.5 (disabled = dimmed fill + strike-through-free label, still legible) |

---

## 7. UI and QA fixes, per screen

### 7.1 Setup (title) screen (`draw_title`)

Contents, top to bottom:

1. `Saaristo` wordmark + `Preview` badge + `v0.2.0` (from `VERSION`).
2. **Resume card** (only when a valid save exists, §8.2): primary button `Resume · Round 5 · Åland · Hard` (a11y id `resume`) and a small text button `Discard` (id `discard_save`).
3. **Area:** 5 chips `Turku · 16`, `Åland · 18`, `Helsinki–Porvoo · 14`, `Kvarken · 20`, `Random #4821` (ids `map_turku`, `map_aland`, `map_helsinki`, `map_kvarken`, `map_random`, each with `pressed`). With Random selected, a `New layout` button appears (id `map_reseed`). Under the chips: **preview** (§5.6) + caption `16 islands · win with 12`.
4. **Rivals:** `1 | 2 | 3` (existing ids `ais_1..3`).
5. **Difficulty:** `Easy | Normal | Hard | Expert` + description (§3.3).
6. `Start Match` (primary; becomes `New Match` when a save exists, and starting overwrites the save). Plus `How to Play`, mute.
7. Best record line, ≥ 14 px.

The background is a full-bleed render of the **selected** map using the terrain cache, so changing the area visibly changes the backdrop.

| Viewport | Layout |
|---|---|
| 360×780, 412×915 | Single column card, full width minus 12 px. Chips in 2 rows (3 + 2). Preview 100% × 110 px. All controls fit without scrolling. Buttons ≥ 44 px tall. |
| 844×390 | Two columns in a card spanning ≥ 92% width: left = area chips (2 rows) + preview (≈ 160×120); right = Resume, Rivals, Difficulty, Start. Wordmark row 32 px. |
| 820×1180 | Centered card 560 px wide, single column, preview 100% × 180 px. |
| 1440×900 | Centered card 760 px wide, two columns (left = area + 300×200 preview, right = rest). |

### 7.2 Game screen layout per viewport (`Layout::compute`)

| Viewport | Top bar | Map | Dock |
|---|---|---|---|
| 360×780, 412×915 | 84 px: row 1 (44) status + `?` + mute; row 2 (34) standings strip | Between top bar and dock | Bottom, height **by phase content** (Produce 176, Trade 214, Conquer 176, Battle 236, AI 132), clamped to ≤ 46% of height. The map transitions by easing its rect over 150 ms instead of jumping. |
| 844×390 | 48 px single row with compact standings chips inline (right of status) | Left | Right side dock 300–340 px |
| 820×1180 | 56 px, standings strip inline | Top | Bottom dock as phones, inner content max 560 px wide, centred |
| 1440×900 | 56 px | Left | Right side dock 420 px with standings box |

**P4 "dock wasted space":** in every dock, the gap between the last content block and the button row MUST be ≤ 24 px, except side docks where the standings box absorbs the space. Expose `ui.dock_slack_px` in telemetry; e2e asserts ≤ 24 for bottom docks.

### 7.3 Phone HUD: wealth and standings (QA P2)

- Row 2 of the phone top bar is the **standings strip**: one chip per seat, sorted by seat, e.g. `[Y] 5 isl · 214 mk`. The chip has an owner-colour left bar, letter badge and wealth. The current player's chip gets an accent outline; eliminated seats show `out`.
- On 360 px, if four chips don't fit, show `Y 5·214`. Never go under 14 px; drop `isl` first.
- Tapping the strip (or `S` key, or a11y button `standings` with `pressed`) toggles a **standings sheet**: an overlay below the top bar, full width, max 60% height, opaque `panel`. Per player it shows islands, units, marks, goods, wealth breakdown (`Marks + Goods + Islands = Wealth`) and a domination progress bar `5 / 12`. Tap outside, `Esc` or the strip again closes it. The map stays visible below the sheet.

### 7.4 Trade buttons (QA P3 "cryptic")

Each good row: icon + name + stock (`Tar ×3`) + price trend, then two buttons:

- `Sell 1 Tar  +7 mk` (id `sell_0`), disabled with reason text `No Tar to sell`.
- `Buy 1 Tar  −8 mk` (id `buy_0`), disabled with `Need 8 mk`.

On 360 px the label may wrap to two lines inside a ≥ 48 px button (`Sell 1` / `+7 mk`). The a11y labels stay `Sell 1 Tar for 7 marks` / `Buy 1 Tar for 8 marks`; the existing e2e uses those ids.

### 7.5 Trading during Conquer (QA P3)

- `sim.rs`: `Action::Buy`/`Sell` are allowed when `phase ∈ {Trade, Conquer}`. The error text becomes `"Trading is not allowed in the Produce phase"`.
- Conquer dock gets a `Market` button (id `market`, `pressed` when open). It swaps the dock content to the same trade rows plus `Back` (id `market_close`). On side docks the market is a collapsible section above the standings.
- **Quick buy:** if the raise is blocked only by missing goods and the player can afford them, show `Buy missing −21 mk` (id `buy_missing`). It applies the `Buy` actions for each missing good in one tap.
- AI behaviour is unchanged (it trades in Trade only).

### 7.6 `+1 Unit` with a reason (QA P3)

```rust
pub enum RaiseBlock { NotYourTurn, WrongPhase, NoIslandSelected, NotYours, IslandFull { cap: i32 }, Missing { tar: i32, fish: i32, timber: i32 } }
impl RaiseBlock { pub fn label(&self) -> String }
```

Labels:
- `Select your island`
- `Island full (9/9)`
- `Need 1 Tar 1 Fish` (lists only missing goods)

The raise button shows `+1 Unit` with a second line or chip giving the reason when disabled. On 360 px the reason goes on the hint line directly above the buttons. `ui` telemetry exposes `raise_reason` (string or null). The a11y layer always includes `raise_unit` in Conquer, labelled `Raise 1 unit` or `Raise 1 unit (unavailable: Need 1 Timber)`, with `"disabled":true`. `index.html::saaristo_sync` must then render `disabled` + `aria-disabled="true"`.

### 7.7 Attack vs move shown by shape, not colour only (QA P3)

When an own island with ≥ 2 units is selected in Conquer:

- **Attack lanes:** solid 4 px line in `red`, with a crossed-swords icon (two rotated rects + guards, vector) on a plate at the midpoint, plus the label `Attack` when space allows (plate ≥ 14 px text). The target island gets a red dashed target ring.
- **Move lanes:** dashed 3 px line in `green`, with an arrow chevron every 18 px pointing to the destination, plus a midpoint plate with an arrow icon and `Move`. If the destination is full: grey, label `Full`.
- Snapshot telemetry adds `lanes_hl: [{from,to,kind:"attack"|"move"|"full",style:"solid"|"dashed"}]`.
- The dock hint becomes `Tap an Attack lane (sword) to fight, a Move lane (arrow) to shift 1 unit.` The glyph set has no emoji, so draw small vector sword/arrow icons inline in front of the words `Attack` and `Move`.

### 7.8 Dice / battle dock

- Show the attacker and defender names with letter badges, then the dice. Modified defender dice show the raw value small and struck-through above the final die, plus a chip `+1` (Fortified) or `re-roll` (Rocky shore).
- Result line ≥ 16 px: `You lost 1 unit, Kari lost 1 unit.` (uses `plural`). On conquest: `Korpo conquered! 3 units moved in (cap 12).`
- Buttons as now (`Attack Again`, `Stop`, `Continue`, `Skip Roll`), ≥ 48 px tall.

### 7.9 Plurals (QA P4)

All `"{} units"` strings go through `plural`. Grep `units\)` / `" units"`. This includes the a11y island labels in `sync_a11y_dom` (`"Utö (You, 1 unit)"`) and `draw_dock_conquer` line 1.

### 7.10 Defeat wording (QA P3)

`outcome_reason_text` gains a **perspective** variant `outcome_text_for(viewer: u8) -> (headline, reason)`:

| Case | Headline | Reason |
|---|---|---|
| Human won, domination | Victory! | You hold 13 of 18 islands. |
| Human won, all rivals out | Victory! | Every rival has been driven from the archipelago. |
| Human won, wealth | Victory! | Richest after 12 rounds: 412 mk vs Kari 388 mk. |
| Human lost, eliminated | Defeated | You lost your last island in round 7. Kari leads with 9 islands. |
| Human lost, wealth | Defeated | Kari was richer after 12 rounds: 405 mk vs your 312 mk. |
| Human lost, AI domination | Defeated | Signe controls 12 of 16 islands. |

The result screen and the aria-live announcement both use it.

### 7.11 Pinch zoom (QA P3)

- `web/index.html`: keep `<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">`. It MUST NOT contain `user-scalable=no` or `maximum-scale` (e2e asserts this). Remove the `gesturestart` `preventDefault` listener. Keep `touch-action:none` on the canvas only, since the game handles pinch itself. Remove `touch-action:none` from `html,body` so browser zoom still works outside the canvas (loader, error screen).
- In-canvas pinch/pan: see §9.5.

---

## 8. Persistence: settings, autosave, resume

### 8.1 Serialization v2 (`GameState::serialize/deserialize`)

```
v2|<map_key>|<map_seed>|<seed>|<rng>|<max_rounds>|<round>|<current>|<phase>|<produced>|p0,p1,p2|r0,r1,r2|<outcome>|<players>|<islands>
```

- 15 `|`-separated parts. Players as v1, with kind codes from §3.3. Islands `owner,units` × `map.len()`.
- `deserialize` rebuilds `map` via `maps::build_map(MapId::from_key(key, seed))`. It returns `Err` if the island count mismatches, any units exceed capacity, or the owner id ≥ the number of players.
- `v1` strings return `Err("unsupported save version")`, so old saves are silently discarded.
- Player names must not contain `,;|`. Assert this in `new_with_players`.

### 8.2 Autosave and resume (`main.rs`)

- Key `saaristo-save-v2`. Value: `<serialize()>` + `\n` + JSON-free meta `ais=2;diff=hard;map=aland;ts=<ms>`.
- **Write** after every successful human `apply_player_action`, after every AI turn ends (`flush_current_ai_turn` and the normal-path end of turn), and on `start_match`. Don't write while `autoplay`/`?ff` is running in debug unless `?save=1` is set.
- **Clear** on `finish_match` (outcome set) and on `Discard`.
- **Resume:** `App::new` loads and validates the save (deserialize OK, `outcome.is_none()`, `players[0].kind == Human`). If valid, the title shows the Resume card. `ACT_RESUME` sets `gs`, `screen = Game`, `selected = None`, `battle = None`. If `current != 0`, it starts a fresh `AiStepState` (new budget), which is acceptable. It logs `state` + `snapshot` and announces `Resumed round N`.
- A save that fails validation is deleted and the event is logged (`{"ev":"save_discarded","why":...}` in debug).

### 8.3 Settings

Key `saaristo-settings-v2`, value `ais=2;diff=normal;map=turku;rseed=4821`. It's written whenever a setup control changes, and read in `App::new` before debug overrides. Unknown or garbled values fall back to defaults (`ais=2, diff=normal, map=turku`). The mute key and best record keys stay as they are.

---

## 9. Controls

### 9.1 New a11y action codes (`main.rs` constants, `process_a11y_actions`)

| Code | Name | Arg |
|---|---|---|
| 17 | `ACT_SET_MAP` | 0 turku, 1 aland, 2 helsinki, 3 kvarken, 4 random |
| 18 | `ACT_RESUME` | — |
| 19 | `ACT_DISCARD_SAVE` | — |
| 20 | `ACT_TOGGLE_STANDINGS` | — |
| 21 | `ACT_MARKET` | 1 open / 0 close |
| 22 | `ACT_BUY_MISSING` | — |
| 23 | `ACT_ZOOM` | +1 in, −1 out, 0 reset |
| 24 | `ACT_MAP_RESEED` | — |
| 25 | `ACT_HELP_PAGE` | +1 / −1 |

`ACT_SET_DIFF` arg extends to 0..=3.

### 9.2 Keyboard additions (`handle_keyboard`)

| Key | Action |
|---|---|
| `S` | Toggle standings sheet |
| `T` | Toggle Market in Conquer |
| `+` / `=` , `-` , `0` | Zoom in / out / reset |
| Arrow keys | Unchanged: move the island cursor. When zoomed, the view auto-pans to keep the cursor island visible. |

Update the README controls table and the Rules overlay.

### 9.3 Mouse

- Wheel over the map zooms around the pointer, 1.0–2.5×.
- Drag with the left button **on empty water** pans when zoom > 1. A press that moves < 8 px counts as a tap.

### 9.4 Touch

- Two-finger pinch zooms around the midpoint. Two-finger drag pans.
- One-finger drag on water pans when zoom > 1. Taps work as before.
- Double-tap on water resets zoom.
- A `Fit` button (id `zoom_reset`, 44×44, magnifier-minus icon) appears at the map's top-left corner only when zoom > 1.05.

### 9.5 View transform

```rust
pub struct MapView { pub zoom: f32, pub pan: Vec2 }   // render.rs; owned by App
```

`Layout::island_pos`, `island_visual_radius` and hit tests apply `view`. Clamp pan so the chart edge never leaves `map_rect` by more than 10%. Islands and labels are drawn with the transform. UI (docks, top bar, buttons) is never transformed. Labels keep constant **screen** size (≥ 14 px) while islands scale. The terrain cache is blitted with the transform and rebuilt per zoom bucket (§5.5). The `MapView` resets on new match and map change. Telemetry: `ui.zoom`.

---

## 10. Debug and telemetry additions (`?debug=1` only)

**Query params:**
- `?map=turku|aland|helsinki|kvarken|random`
- `?mapseed=N`
- `?difficulty=easy|normal|hard|expert`
- `?ff=N`: after Start, fast-forward N full rounds with seat 0 played by the Normal AI. No animation, no saves unless `?save=1`. Returns control to the human at `Produce` of round N+1, or shows Result if the game ended.
- `?save=1`
- `?reduced_motion=1` (forces static waves for deterministic screenshots)

**`window.__saaristo_debug`:**
- `fastForward(n)` (`DBG_FAST_FORWARD = 5`)
- `setMap(key, seed)` (`DBG_SET_MAP = 6`, `arg = idx`; seed through a second `DBG_SET_SEED`)
- `clearSave()`: JS only, `localStorage.removeItem('saaristo-save-v2')`
- `freezeWaves(on)` (`DBG_FREEZE_WAVES = 7`)

**Telemetry fields (additive):**
- `state`: `map`, `map_seed`, `n_islands`, `dom_target`, `difficulty`, `version`, `has_save`.
- `snapshot`:
  - `islands: [{id, owner, units, cap, size}]`
  - `labels`, `badges` (§6.2)
  - `lanes_hl` (§7.7)
  - `map_rect`, `top_rect`, `dock_rect` (CSS px)
  - `hud: {strip: [{badge, islands, wealth}], standings_open}`
  - `battle_rects: {dice: [{x,y,w,h}]}` while a battle is shown
  - `result: {headline, reason}` on the Result screen
- `ui`: `min_text_px`, `terrain_builds`, `zoom`, `raise_reason`, `market_open`, `dock_slack_px`, `version`, `btn_labels: {<button id>: <visible canvas label>}` (from `ui.buttons` registered this frame).
- New events: `{"ev":"save","round":N}`, `{"ev":"resume","round":N}`, `{"ev":"save_discarded","why":"..."}`, `{"ev":"ff_done","round":N}`.

---

## 11. Version, docs, build

- `Cargo.toml` `version = "0.2.0"` (and the `Cargo.lock` package entry, via `cargo build`). The loading badge (`web/index.html` `v__VERSION__`) and title badge (`draw_title`, uses `VERSION`) follow automatically. Verify both show `v0.2.0`.
- `README.md`:
  - `v0.2.0`, Preview.
  - Maps list, island sizes table (§2.1), difficulties table (short form), defeat rules.
  - Controls table with zoom/standings/market.
  - Save/resume, the new debug params, test counts.
  - "Command 14–22 islands across 5 areas…".
- `notes/STATUS.md`: retitle `prototype v0.2.0, Preview`. Update the done list, sizes (new WASM raw/gzip numbers) and test counts. Move "single map topology" out of known weaknesses and add any new ones honestly.
- `scripts/build-web.sh`: after computing `GZ`, run `if [ "$GZ" -gt 266240 ]; then echo "wasm gzip $GZ exceeds 260 KiB budget"; exit 1; fi`.
- Keep `LICENSE` unchanged. Credits unchanged.

---

## 12. Out of scope for v0.2.0

Online multiplayer, colony events (storms, etc.), multi-unit move slider, custom typeface, map editor, more than 4 seats, localisation.

---

## 13. Acceptance tests

All tests are numbered. **Every** item must pass before the version is called done. Run `cargo test`, `./scripts/build-web.sh`, then `cd tests/e2e && node run.mjs`.

### 13.1 Rust unit tests (`cargo test`)

Port the existing 11 tests (and the audio test) to the new API with `MapId::Turku`. Keep their intent. `test_production_on_turn_start` still expects `[2,3,1]` for seat 0 on Turku. Add:

**Maps (`src/maps.rs` tests)**
- **U-M1** Each of the 4 fixed maps passes `MapDef::validate()`, with island counts 16/18/14/20 and domination targets 12/13/10/14.
- **U-M2** `random_map(s)` for s in 0..300: passes `validate()` (except rule (i)), `n ∈ 12..=22`, and `domination_target == ceil(0.7n)`.
- **U-M3** `random_map(s) == random_map(s)` (determinism), and `random_map(1) != random_map(2)`.
- **U-M4** Planarity checker sanity: a hand-made crossing pair is detected, and a shared-endpoint pair is not.
- **U-M5** Every fixed and random map has ≥ 1 Large and all 4 sizes present on fixed maps; start production is equal (3) for all seats.
- **U-M6** `MapId::from_key(k.key(), seed) == k` round-trip for all ids.

**Sizes (`src/sim.rs` tests)**
- **U-S1** Production per size: own one island of each size → goods increase 1/1/2/3.
- **U-S2** `RaiseUnit` on an island at capacity → `Err("Island full")`. At capacity−1 → Ok.
- **U-S3** `MoveUnit` into a full island → `Err("Destination island full")`.
- **U-S4** Conquest move-in clamped to capacity: 12 attackers vs Skerry (cap 4) → `to.units ≤ 4`, remainder stays on `from`.
- **U-S5** `apply_defence_bonus(Fortified, [5,3])` → `[6,3]`. `[6,2]` → unchanged and returns false. `[2]` → `[3]`.
- **U-S6** `apply_defence_bonus(RockyShore, [1,1])` with a fixed rng re-rolls both exactly once (rng advanced by 2) and the result is re-sorted descending. `[4,2]` is unchanged and the rng is not advanced.
- **U-S7** `compare_dice([6,4,1],[6,3])` → `(1,1)`. `([5],[5,2])` → `(1,0)`. `([6,6],[5])` → `(0,1)`.
- **U-S8** Monte-Carlo (20,000 battles, fixed seed, 3 att vs 2 def; reference values from exact enumeration: mean defender loss 1.079 none / 0.887 Fortified / 0.905 Rocky; attacker kills 2 in 37.2% / 23.9% / 28.9%): each mean is within ±0.03 of its reference and each double-kill rate within ±1.5 points. Large and Skerry are therefore harder than Medium, and Large still falls to 3v2 in ≥ 20% of rolls.
- **U-S9** Wealth uses island values 20/40/70/110.
- **U-S10** `plural(1,"unit") == "1 unit"`, `plural(0,"unit") == "0 units"`, `plural(2,"island") == "2 islands"`.
- **U-S11** `raise_block` returns `Missing{tar:1,fish:0,timber:1}` and its label is `"Need 1 Tar 1 Timber"`. Full island → `IslandFull{cap:9}` → `"Island full (9/9)"`.
- **U-S12** Buy/Sell allowed in Conquer; rejected in Produce.
- **U-S13** Domination on Helsinki triggers at 10 islands, on Kvarken at 14.
- **U-S14** `outcome_text_for` produces the 6 headline/reason variants in §7.10 (one test per case, built from crafted states).

**Difficulty (`src/ai.rs` tests)**
- **U-D1** For each of 4 difficulties × 5 maps (random seed 7) × 40 seeds: `play_full_ai_turn` terminates and every action returned by `next_ai_action` is accepted by `apply` (wrap in a checker that asserts `Ok`).
- **U-D2** Full AI-vs-AI matches terminate with a winner for all 4 difficulties on all maps (10 seeds each). Combined runtime of U-D1..D4 < 20 s in `cargo test` (debug build, deps at opt-level 2).
- **U-D3** Strength ordering: in 2-seat matches on Turku (seat 0 = Normal AI as a fixed opponent, seat 1 = X; 80 seeds, alternating seats), X's win rate satisfies Easy < Normal-mirror ±10% < Hard < Expert, and Expert ≥ 60%.
- **U-D4** Start bonuses: Expert AI seat starts with `START_MARKS+12` marks, main 5 units, outpost 3 units and +1 of each good (before production). Easy AI starts with `START_MARKS−6`.
- **U-D5** The AI never raises into or moves into a full island (instrumented over U-D1 runs).
- **U-D6** Serialization round-trips each difficulty kind code (1, 2, 4, 5).

**Serialization (`src/sim.rs` tests)**
- **U-P1** `deserialize(serialize(gs)) == gs` for each map (incl. Random 4821) at round 1 and after 5 AI rounds.
- **U-P2** A v1 string → `Err`. Wrong island count → `Err`. Units > capacity → `Err`.
- **U-P3** The settings string parser handles garbage and missing keys → defaults.

**Text and contrast (`src/ui.rs`, `src/render.rs` tests)**
- **U-T1** `contrast_ratio(white, black) ≈ 21`, `contrast_ratio(x, x) == 1`.
- **U-T2** All §6.4 pairs pass for both `Theme::for_mode(false)` and `for_mode(true)`.
- **U-T3** `layout_labels` on Kvarken at a 360×420 chart: no shown label overlaps any badge or another label, all badges present, all inside bounds; at least 60% of labels shown (Full or Short).
- **U-T4** `layout_labels` gives a selected island's label `Full` even when crowded.
- **U-T5** Coastline: `island_outline(seed, size)` is star-shaped (all ρ ≥ 0.55, angles strictly increasing) and has the vertex count for the size. Same seed → same outline.
- **U-T6** `Ui::ellipsize` never returns wider than `max_w` and ends with `…` when truncated (with a fake measure fn).

### 13.2 Playwright e2e (`tests/e2e/run.mjs`)

Keep existing suites (`a11y`, `session`, `shots`) green, adapted to new ids and labels where needed. Add modes `setup`, `resume`, `readability`, `qa` (all included in `all`). Keep helpers `tapButton`, `closeBattle` and `game.next`. Everything is telemetry-synchronised with no fixed sleeps.

**Suite `setup` (412×915 touch, light):**
- **E-S1** For each `diff_0..diff_3` via the a11y button layer: click → that button `aria-pressed="true"`, others false, `state.difficulty` matches. Reload → still pressed (localStorage). Clear storage at suite start.
- **E-S2** For each `map_turku|map_aland|map_helsinki|map_kvarken|map_random`: click → pressed, `state.map` key matches. Reload → persisted. Start → `snapshot.islands.length` is 16/18/14/20/12..22 and `state.dom_target` matches ⌈0.7n⌉.
- **E-S3** `map_reseed` changes `state.map_seed`. A screenshot of the title before/after differs by > 3% of pixels.
- **E-S4** Map previews differ: title screenshots for the 4 fixed maps are pairwise different (> 5% pixels).
- **E-S5** Version: `#loader .badge` (or the badge element) text contains `v0.2.0`, and `ui.version === "0.2.0"`.

**Suite `resume` (412×915 dark):**
- **E-R1** Start seed 7 Åland Hard with `?save=1`. Go to Trade, buy 1 Tar. Record the snapshot. Reload → a11y button `resume` exists and its label contains `Round 1`, `Åland`, `Hard`.
- **E-R2** Click `resume` → the first snapshot has the same marks, goods, prices, phase, owners and units as recorded.
- **E-R3** Finish the match via autoplay → reload → no `resume` button. localStorage has no `saaristo-save-v2`.
- **E-R4** Inject a corrupt save via `localStorage.setItem` → reload → no resume, and `save_discarded` telemetry is seen. No console errors.
- **E-R5** Resume while it's an AI's turn (save during an AI turn with `?save=1&fast_ai=1`, reload at `ai_turn_start`): the game continues and the AI turn ends within 3 s.

**Suite `readability`:**
- **E-T1** For every screenshot captured in `shots` (all viewports and themes), `ui.min_text_px ≥ 14` at capture time.
- **E-T2** Late-game: `?debug=1&map=kvarken&seed=11&ais=3&ff=8&reduced_motion=1` at 360×780 and 412×915 (both themes). Snapshot `labels`/`badges`: no shown label intersects another label or any badge, all `n` badges present, none intersect `top_rect`/`dock_rect`, all inside `map_rect`.
- **E-T3** Same on a Random 22-island map (find a seed with n = 22 in a unit test helper and hard-code it).
- **E-T4** Battle dock at 360×780: `ui.min_text_px ≥ 14`, and the dice rect height ≥ 44 (from snapshot battle rects).

**Suite `qa` (QAborg findings):**
- **E-Q1** (P2) At 360×780 and 412×915 in game: `snapshot.hud.strip.length == players`, each with a wealth number. Tap the strip (a11y `standings`) → `hud.standings_open === true`, `pressed` true. Tap again → false.
- **E-Q2** (P3) Conquer with no island selected: `ui.raise_reason === "Select your island"`. Select an own island with goods missing: `raise_reason` starts with `Need `. a11y `raise_unit` has `aria-disabled="true"` and the reason in its label.
- **E-Q3** (P3) In Conquer: click `market` → `buy_0` and `sell_0` appear. Buying 1 lowers marks and the snapshot phase stays `Conquer`. `buy_missing` (when shown) results in `raise_reason === null`.
- **E-Q4** (P3) Select an own island with ≥ 2 units adjacent to enemy and own islands: `snapshot.lanes_hl` contains ≥ 1 `{kind:"attack",style:"solid"}` and ≥ 1 `{kind:"move",style:"dashed"}`.
- **E-Q5** (P3) `document.querySelector('meta[name=viewport]').content` contains neither `user-scalable` nor `maximum-scale`. Pinch via CDP `Input.dispatchTouchEvent` with two touch points spreading 100 px → `ui.zoom > 1.2`. `zoom_reset` → `ui.zoom === 1`. Desktop: `page.mouse.wheel` over the map → zoom > 1. Tapping an island after zoom selects the island under the finger (snapshot `selected` matches the island whose `badges` rect contains the tap point).
- **E-Q6** (P3) Lose a match (`passive_human=1` autoplay, existing flow): `snapshot.result.headline` is `Defeated`, and the reason matches `/richer|lost your last island|controls \d+ of \d+/`. The help overlay a11y text includes `How you lose`. (Expose the help body text via the `announce` or a hidden `#help-text` element.)
- **E-Q7** (P3) Trade buttons' visible labels (telemetry `ui.btn_labels.buy_0`) match `/^Buy 1 \w+ −\d+ mk$/` and sell `/^Sell 1 \w+ \+\d+ mk$/`.
- **E-Q8** (P4) Bottom-dock viewports: `ui.dock_slack_px ≤ 24` in Produce, Trade and Conquer.
- **E-Q9** (P4) Border contrast is covered by U-T2. No e2e needed beyond screenshots.
- **E-Q10** (P4) a11y island label for a 1-unit island matches `/\(\w+, 1 unit\)$/`, and no a11y label contains `1 units`.

**Rendering/perf checks (in `readability` or `shots`):**
- **E-V1** Terrain cache: record `ui.terrain_builds` (B), let 120 frames pass (wait for 120 `ui` telemetry ticks or `requestAnimationFrame` count) → still B. `page.emulateMedia({colorScheme})` flip → B+1 (or B+2 including title). `setViewportSize` change → increments.
- **E-V2** Waves animate: two map-region screenshots 30 frames apart (frame-counted, not slept) differ in 0.1%–8% of pixels with motion on. With `reduced_motion=1` they're identical (≤ 0.05%).
- **E-V3** No console errors, WebGL errors or page errors across all suites (existing guard).

### 13.3 Screenshot matrix (`shots` suite)

Viewports: **360×780, 412×915, 844×390, 820×1180, 1440×900** × **light, dark**. All shots use `reduced_motion=1` for determinism and are saved as `tests/e2e/shots/<vp>-<scheme>-<NN>-<name>.png`.

| NN | Screen | How to reach |
|---|---|---|
| 01 | setup | load (cleared storage), Turku selected |
| 02 | setup-random | `map_random` selected (shows preview + New layout) |
| 03 | help | `help` |
| 04 | produce | start Åland seed 101 |
| 05 | trade | `next_phase` |
| 06 | conquer-select | `next_phase`, select own island with ≥ 2 units → attack + move lanes visible |
| 07 | dice | attack, settled roll (`battle === "settled"`) |
| 08 | ai-turn | end turn, capture at `ai_turn_start` |
| 09 | late-game | `map=kvarken&ais=3&ff=8` |
| 10 | standings | late-game + `standings` opened (phones/tablet); side-dock viewports show standings in the dock |
| 11 | market-in-conquer | Conquer + `market` open |
| 12 | won | autoplay vs Easy, Result |
| 13 | lost | passive human vs Normal, Result |

That's 13 × 10 = **130 shots**. Add a **maps strip** at 412×915 light and dark plus 1440×900 dark: one in-game Produce shot for each of `turku, aland, helsinki, kvarken, random(4821)`, giving **15 more** (`maps-<vp>-<scheme>-<map>.png`). Total **145**.

**Automated screenshot checks (fail the suite):**
- **S1** Not blank: each shot's luminance standard deviation > 8 (decode PNG with the `pngjs` already pulled by Playwright, or compute in the page via `canvas.toDataURL` sampling).
- **S2** Light vs dark of the same screen differ by > 20% of pixels.
- **S3** Maps strip: the 5 map shots are pairwise different by > 5%.
- **S4** Late-game (09) label/badge non-overlap is asserted via telemetry at capture time (E-T2 logic).
- **S5** North-at-top: on the Turku produce shot, the badge rect of Kustavi (id 1, v = 0.08) has a smaller y than Utö's (id 12, v = 0.90). This catches render-target Y-flip regressions; also sample a pixel at Kustavi's badge centre and check it's not sea colour.
- **S6** All 13 screens exist for all 10 viewport/theme combos.

**Manual review checklist** (implementer looks at the matrix before finishing and writes the result in `notes/STATUS.md`):
- Islands read as organic, irregular coastlines with visible sand/granite rims, pines and red cottages on Medium/Large. Skerries look like bare rock with a seamark.
- Water is darker away from land and lighter in shallows. Ferry lanes are dashed and end at the shoreline.
- Four island sizes are distinguishable at a glance at 360 px.
- Owner is identifiable in greyscale via ring pattern + letter badge.
- No text under 14 px, no label overlapping badges, no text directly on busy terrain without a plate.
- Phone portrait shows wealth/standings at all times.
- Dice and victory/defeat screens are readable in both themes.

### 13.4 Done criteria

1. `cargo test` passes with all ported and new tests (U-M*, U-S*, U-D*, U-P*, U-T*), with zero warnings in `cargo build --release --target wasm32-unknown-unknown`.
2. `./scripts/build-web.sh` succeeds with wasm gzip ≤ 266,240 bytes. Record the numbers in STATUS.md.
3. `node tests/e2e/run.mjs` (all suites) passes locally with zero console/page errors, producing 145 screenshots.
4. Version shows `v0.2.0` on the loader badge, title badge, `Cargo.toml`, README and STATUS.
5. README + STATUS updated. Rules overlay documents sizes, defence, capacity, trading in Conquer and how you lose.
6. Commit on `main` (author Kim Nyberg). The push that deploys Pages is up to Kim.

---

# v0.2.1 addendum: Porvoo and Pettu maps, Helsinki rename

Sources for names and geography: notes/maps-sources.md. Same rules as section 4: use the tables verbatim; MapDef::validate (4.3) must pass for both new maps and the changed Helsinki map. Both new maps below were checked offline against the 4.3 rules (connected, planar lanes, degree 2-6, spacing, clearance, start rules, no adjacent starts, goods).

## A. Catalogue changes

| Key | Display | Islands | Domination |
|---|---|---|---|
| helsinki | Helsinki (was Helsinki-Porvoo) | 14 | 10 |
| porvoo | Porvoo | 16 | 12 |
| pettu | Pettu | 16 | 12 |

- Add MapId::Porvoo and MapId::Pettu. Keep key "helsinki" (internal variant name may stay), but every user-visible label becomes "Helsinki" (setup chips, a11y labels, preview captions, README, STATUS). Saved settings/saves that store "helsinki" keep working.
- Helsinki: keep positions, sizes, goods, lanes and starts exactly as in v0.2.0; only rename these islands: #8 Granö -> Kulosaari, #9 Söderskär -> Katajaluoto, #10 Pirttisaari -> Vartiosaari, #11 Pellinki -> Lauttasaari, #12 Emäsalo -> Melkki, #13 Rönnskär -> Kuivasaari.
- Setup screen: 7 map choices (Turku, Åland, Helsinki, Kvarken, Porvoo, Pettu, Random). Lay them out as a grid that fits 360 px and 412 px portrait without clipping or text below 14 px (e.g. 4 + 3 chips), >= 44 px touch targets; each has a preview thumbnail (5.6). Selection persisted in localStorage as before. a11y buttons map_porvoo, map_pettu.
- Map index for shape_seed: Porvoo = 5, Pettu = 6 (keep existing indices for old maps so their shapes don't change).

## B. porvoo (Porvoo archipelago, 16 islands)

| # | Name | u | v | Size | Good |
|---|---|---|---|---|---|
| 0 | Emäsalo | 0.10 | 0.20 | Large | Timber |
| 1 | Kråkö | 0.30 | 0.08 | Large | Tar |
| 2 | Sarvisalo | 0.78 | 0.10 | Large | Timber |
| 3 | Onas | 0.08 | 0.52 | Medium | Fish |
| 4 | Vessöö | 0.40 | 0.26 | Medium | Tar |
| 5 | Tirmo | 0.64 | 0.30 | Small | Fish |
| 6 | Vähä-Pellinki | 0.86 | 0.40 | Large | Tar |
| 7 | Suur-Pellinki | 0.50 | 0.52 | Large | Timber |
| 8 | Tunnholmen | 0.22 | 0.72 | Small | Fish |
| 9 | Söderskär | 0.40 | 0.88 | Skerry | Tar |
| 10 | Lökön | 0.72 | 0.58 | Medium | Timber |
| 11 | Granön | 0.90 | 0.26 | Medium | Fish |
| 12 | Björnholmen | 0.64 | 0.66 | Skerry | Fish |
| 13 | Bockholmen | 0.86 | 0.80 | Skerry | Tar |
| 14 | Baggholmen | 0.62 | 0.86 | Skerry | Timber |
| 15 | Kivisaari | 0.30 | 0.46 | Small | Tar |

Lanes: (0,1), (0,3), (0,4), (0,15), (1,4), (2,5), (2,11), (3,8), (4,7), (4,15), (5,6), (5,7), (5,11), (6,10), (6,11), (6,13), (7,10), (7,12), (7,15), (8,9), (9,12), (9,14), (10,12), (10,13), (12,13), (12,14), (13,14)
Starts (main, outpost), seats 0-3: (3,8), (4,15), (10,12), (11,5)

## C. pettu (Pettu, Salo, 16 islands)

| # | Name | u | v | Size | Good |
|---|---|---|---|---|---|
| 0 | Pettu | 0.62 | 0.50 | Large | Timber |
| 1 | Ulkoluoto | 0.50 | 0.22 | Medium | Tar |
| 2 | Siksalo | 0.36 | 0.46 | Medium | Fish |
| 3 | Ramsö | 0.10 | 0.30 | Medium | Timber |
| 4 | Grytholmen | 0.22 | 0.36 | Small | Tar |
| 5 | Träskö | 0.12 | 0.10 | Small | Fish |
| 6 | Niksaari | 0.30 | 0.06 | Small | Timber |
| 7 | Björnholma | 0.54 | 0.08 | Small | Fish |
| 8 | Vähämaa | 0.40 | 0.16 | Skerry | Tar |
| 9 | Storön | 0.90 | 0.88 | Medium | Fish |
| 10 | Lammholmen | 0.78 | 0.80 | Skerry | Tar |
| 11 | Kråkholmen | 0.80 | 0.62 | Skerry | Timber |
| 12 | Svartholmen | 0.46 | 0.64 | Small | Fish |
| 13 | Tallholmen | 0.68 | 0.88 | Small | Tar |
| 14 | Norrholmen | 0.46 | 0.80 | Skerry | Timber |
| 15 | Storholmen | 0.40 | 0.28 | Skerry | Fish |

Lanes: (0,11), (0,12), (1,7), (1,8), (1,15), (2,4), (2,12), (2,15), (3,4), (3,5), (4,15), (5,6), (6,8), (7,8), (8,15), (9,10), (9,13), (10,11), (10,13), (12,14), (13,14)
Starts (main, outpost), seats 0-3: (1,8), (2,12), (3,5), (9,10)

Short names if labels collide: follow the existing shortening scheme (e.g. Vähä-Pellinki -> Vähä-P., Suur-Pellinki -> Suur-P.).

## D. Other fixes

1. E-V2 wave check in tests/e2e/run.mjs (~line 1220): it failed on the box's software renderer (9.5% changed vs 8% max) but passed on a Mac. Make it renderer-independent: e.g. compare the animated difference against the reduced-motion difference, or sample over a time-based interval (elapsed ms, not frames), and only require that animation happens (> 0.1%) and is not a full repaint (< 35%). Keep the reduced-motion assertion.
2. Phone portrait: there is an empty water strip between the bottom of the map and the dock. If easy, extend the map/chart rect down to the dock (keep labels inside) or scale the map to fill it; don't shrink text or touch targets.
3. Version 0.2.1 everywhere (Cargo.toml, badges, README, notes/STATUS.md). Extend e2e: select Porvoo and Pettu (and Helsinki) through the a11y layer, check persistence after reload, and add maps-*-porvoo.png / maps-*-pettu.png shots for all viewports in light and dark.

## E. Acceptance

- cargo test green incl. validation of all fixed maps and AI matches on Porvoo/Pettu; clippy clean (native + wasm32); web build within the gzip budget.
- e2e all suites pass locally, including readability (E-V2).
- Screenshots: Porvoo and Pettu on 412x915 light and dark look like the other maps, labels readable, no overlap; setup screen shows all 7 maps on 360/412 portrait.


---

# v0.2.2 addendum: legible font, resource symbols, reversible post-conquest troop move, stronger owner colours

Kim (2026-12-16): "Pettu is nice, however font is really unreadable and the one character shortcut for fish tar timber is ambiguous, use symbols instead. Also, the distribution of troops should be reversible after attack if I accidentally click one too many, keep balancing rules otherwise. Also, coloring of who owns island and color difference is too little. Fix all of those"

Current state (checked by Gameborg on the v0.2.1 shots): all canvas text uses macroquad's built-in ProggyClean pixel bitmap font (src/ui.rs mentions it), which looks thin and blocky at phone sizes. The HUD shows "T4 F1 W1". After a conquest the game moves units in automatically (src/sim.rs ~1049: move_in = (from.units - 1).min(cap).max(1)) and only reports "N units moved in (cap M)". Owner colours are pale shore rings that are hard to tell apart, especially in light mode.

## 1. Font

- Replace ProggyClean everywhere (HUD, labels, buttons, docks, dialogs, setup, results) with a legible, antialiased sans-serif with a good weight (e.g. embed a small OFL font such as Inter, Nunito Sans or Atkinson Hyperlegible, subset to VALID_GLYPHS incl. ä ö å Ä Ö Å – − × …, Regular + SemiBold/Bold). Embedding ~2 weights must keep gzipped WASM within the existing budget (266,240 B); subset aggressively. If embedding is impossible, another crisp antialiased approach is fine, but not a pixel font.
- Load the font once at startup (lazy-load rules unchanged for WASM itself). Keep the pre-warmed glyph cache approach so no font-texture reallocation happens mid-session.
- Minimum text size stays >= 14 CSS px on phone; keep contrast >= 4.5:1. Remove the ProggyClean punctuation substitutions if no longer needed.
- Keep Finnish characters correct (Åland, Emäsalo, Vähä-Pellinki, Björnholma).

## 2. Resource symbols instead of letters

- Replace every one-letter resource shortcut (HUD "T4 F1 W1", standings line, harvest popups may keep words, produce/trade dock chips, trade buttons, unit-cost text "1 Tar + 1 Fish + 1 Timber", help/rules where letters are used) with a distinct pictogram drawn procedurally (vector shapes, no image assets):
  - Tar: a tar barrel (dark brown/black barrel with hoops).
  - Fish: a fish silhouette (blue).
  - Timber: a log / stacked logs or a small pine (green/brown).
  Each symbol must be recognisable at ~16-20 CSS px on phone, distinct in shape (not only colour), and work in light and dark.
- Always pair the symbol with the number; where space allows keep the word (trade buttons already say "Buy 1 Tar").
- Accessible labels: the a11y DOM and telemetry must expose the words ("Tar 4, Fish 1, Timber 1"), and desktop hover may show a tooltip with the word. Add a small legend in Help/Rules showing the three symbols.
- Remove the letter abbreviations from the UI entirely.

## 3. Reversible troop distribution after an attack

- When a human player conquers an island, do not auto-finalise the move-in. Open a "Move troops" step in the battle dock: show source and conquered island, with "- N +" steppers (and tapping the conquered island adds one, tapping the source island or a minus removes one), plus "Confirm".
- Rules unchanged: at least 1 unit must stay on the source island, at least 1 must move in, and the conquered island's capacity is the maximum (same as today: move_in in 1..=min(from.units-1, cap)). Default value = today's automatic value (the maximum), so confirming immediately gives exactly the old result.
- Reversible: the player can decrease after increasing, any number of times, until Confirm. Disable + / - at the limits with a reason ("At least 1 must stay", "Island full (cap N)").
- Implement as explicit sim actions (e.g. Action::SetMoveIn(n) / confirm) so the state stays serialisable and deterministic; AI keeps the current automatic behaviour. Save/resume must restore a pending move-in step. Keyboard: arrows change the number, Enter confirms.
- Capacity/defence rules, dice and all other balancing stay unchanged. Unit tests: bounds, default equals old auto value, decrease after increase, save/resume mid-step.

## 4. Stronger owner colours

- Make ownership obvious at a glance on a 412 px phone in light and dark: give each seat a saturated, clearly different colour (e.g. blue, red, amber/orange, purple; check pairwise distinguishability and colour-blind safety), used for a thicker shore band / island tint (semi-transparent fill over the island land, ~35-55%) plus a strong outline. Neutral islands stay grey/stone with no seat colour.
- Keep and strengthen the secondary cue for colour-blind players: owner letter badge plus a per-seat pattern or badge shape (existing patterns may be kept if clearly visible).
- Selected/attack/move highlights must remain distinguishable from ownership colours.
- Add a contrast/distinguishability unit test or e2e pixel check if practical.

## 5. Version, tests, docs

- Version 0.2.2 everywhere (Cargo.toml, badges, README, notes/STATUS.md).
- Extend e2e: assert no "T<n> F<n> W<n>" letter shortcuts remain in telemetry/a11y text and the resource symbols are exposed by name; post-conquest move-in step: increase, decrease, confirm, and resume mid-step; screenshots include the move-in step and Pettu on 412x915 light and dark.
- Acceptance: cargo test, clippy (native + wasm32) clean, web build within budget, all e2e suites pass; screenshots show the new font, symbols and stronger owner colours.
