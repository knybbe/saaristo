# Saaristo: status (prototype v0.2.2, Preview)

_Updated 2026-12-16._

## v0.2.2: legible font, resource symbols, reversible post-conquest troop move, stronger owner colours

- **Embedded antialiased sans-serif font (`src/ui.rs`, `src/fonts/`)**: Replaced macroquad's built-in `ProggyClean` bitmap font everywhere on the canvas with an embedded `VALID_GLYPHS` subset of **Atkinson Hyperlegible** (SIL OFL 1.1, `src/fonts/OFL.txt`), pre-warmed once per DPI into a `FilterMode::Linear` glyph atlas (`[14, 16, 18, 20, 24, 28, 36]`) with smooth sub-pixel antialiased bold stems, cap-height optical centering, native Nordic diacritics (`ä ö å Ä Ö Å`), and real typographic punctuation (`· – — − × … ‹ ›`).
- **Procedural resource pictograms (`src/ui.rs`, `src/main.rs`)**: Replaced every one-letter `T4 F1 W1` shortcut in the top HUD and standings sheet with procedural vector pictograms — dark hooped barrel for **Tar**, blue forked-tail fish silhouette for **Fish**, and layered green spruce + brown trunk for **Timber** — paired with counts/words across HUD, Produce, Trade, Conquer, and a Help Page 1 symbol legend, plus desktop hover tooltips and full-word `"Tar X, Fish Y, Timber Z"` accessibility/telemetry labels.
- **Reversible post-conquest troop move-in (`src/sim.rs`, `src/ai.rs`, `src/render.rs`, `src/main.rs`)**: Added deterministic `PendingMoveIn`, `Action::SetMoveIn(i32)`, and `Action::ConfirmMoveIn` (persisted backward-compatibly in `saaristo-save-v2` as an optional 16th field). After a human conquest (when the match has not ended), the battle dock opens a `Move troops` card defaulted to the maximum legal transfer `min(total - 1, capacity)` with `− N +` steppers, direct source/conquered island taps, keyboard Arrow/Enter support, explicit disabled-limit reasons (`"At least 1 must stay"`, `"Island full (cap N)"`, `"At least 1 must move in"`), and a live map transfer corridor until `Confirm`. AI seats retain automatic transfer.
- **Stronger owner colours & secondary cues (`src/ui.rs`, `src/render.rs`)**: Upgraded seat colours (Cobalt Blue, Crimson Red, Golden Amber, Orchid Purple) with a `~44–48%` saturated land tint over owned islands (keeping Neutral untinted granite), contrasting shoreline halo + `3.8–4.6 px` shore band, stronger per-seat coastal patterns, distinct per-seat badge plate shapes (pill `Y`, octagon `K`, top/bottom-ruled shield `S`, side-barred square `O`), and haloed dual-ring selection/lane highlights verified by WCAG AA and pairwise Oklab distance unit tests.
- **Sizes & verification**:
  - Release WASM: **636,272 bytes raw (~621.4 KiB), 254,007 bytes gzip (~248.1 KiB)** (~12.2 KB under the 266,240-byte / 260 KiB budget; small-slice stable insertion sort omits `core::slice::sort` monomorphizations from WASM while keeping all 109 embedded font glyphs intact).
  - `cargo test`: **51/51** passing; `cargo clippy` clean on both native and `wasm32-unknown-unknown`.
  - Playwright e2e (`node tests/e2e/run.mjs`): all 7 suites (`a11y`, `session`, `setup`, `resume`, `readability`, `qa`, `shots` — 210 PNGs) passing locally with zero console/WebGL/page errors; manual screenshot review verified legible antialiased text, resource pictograms, reversible post-conquest move-in dock, non-overlapping Trade dock, and distinct owner colours across Pettu and Åland `412×915` light and dark.

## Known weaknesses

- Market uses deterministic 1-mark supply steps and end-of-round drift without random M.U.L.E. colony events (storms, tar fires, bumper catches) yet.
- Regular friendly unit movement in Conquer repositions 1 unit per tap between adjacent owned islands (only post-conquest occupation uses a multi-unit `− N +` stepper).
- Online multiplayer (`PlayerKind::Remote`) is unimplemented, though `GameState` and `Action` (including `SetMoveIn` / `ConfirmMoveIn`) are pure, deterministic, and v2-serializable.

---

## v0.2.1: Porvoo and Pettu maps, Helsinki rename, renderer-independent wave test, phone map fill

- **New maps (`src/map.rs`, `src/maps.rs`)**: Added **Porvoo** (`porvoo`, 16 islands, domination 12, `shape_seed` map index 5) and **Pettu** (`pettu`, 16 islands in Salo/Särkisalo, domination 12, `shape_seed` map index 6), both passing `MapDef::validate()` and full AI turn/match and v2 save/resume tests.
- **Helsinki rename**: Kept save/settings key `"helsinki"`, renamed every user-visible display/chip/a11y label from `"Helsinki–Porvoo"` to `"Helsinki"`, and renamed eastern island slots `#8..#13` to Helsinki islands (`Kulosaari`, `Katajaluoto`, `Vartiosaari`, `Lauttasaari`, `Melkki`, `Kuivasaari`) while preserving positions, sizes, goods, lanes, and starts.
- **7-map setup grid (`src/main.rs`, `web/index.html`)**: 2×3 fixed-area grid (`Turku · 16`, `Åland · 18`, `Helsinki · 14`, `Kvarken · 20`, `Porvoo · 16`, `Pettu · 16`) plus `Random #<seed>` row (splitting cleanly with `New layout` when Random is active), all `>= 44 px` touch targets and `>= 14 px` text without clipping across `360×780`, `412×915`, `844×390`, `820×1180`, and `1440×900`.
- **Phone portrait map fill & popup layout (`src/terrain.rs`, `src/render.rs`)**: Fixed offscreen `TerrainCache` FBO rebuild inheriting screen-space `glScissor` (which previously clipped an `88 px` strip off the bottom of the cached terrain texture on phones), extended portrait `chart_rect` to fill `map_rect` down to the dock, Linear-settled `eased_map_h` in 150 ms, and added badge/label collision avoidance to transient `+N Good` floating popups.
- **Renderer-independent `E-V2` & expanded e2e (`tests/e2e/run.mjs`)**: Replaced fixed frame-count `0.1%..8%` wave check with a time-and-frame-windowed rAF check comparing animated diff (`0.1% < diff < 35%` and `> reduced_motion`) against the `reduced_motion=1` baseline (`<= 0.05%`); extended `setup`, `readability`, and `shots` suites to all 7 maps across all 5 viewports in light and dark (**200 verified screenshots**).
- **Sizes & verification**:
  - Release WASM: **652,280 bytes raw (~637.0 KiB), 250,625 bytes gzip (~244.8 KiB)** (within the 266,240-byte / 260 KiB budget).
  - `cargo test`: **46/46** passing; `cargo clippy` clean on both native and `wasm32-unknown-unknown`.
  - Playwright e2e (`node tests/e2e/run.mjs`): all 7 suites (`a11y`, `session`, `setup`, `resume`, `readability`, `qa`, `shots` — 200 PNGs) passing locally with zero console/WebGL/page errors; manual screenshot review confirmed clean labels, full portrait map fill, and non-overlapping 7-map setup cards on `360×780` and `412×915` light and dark.

---

## v0.2.0 (cf68061): archipelago rework

- Procedural archipelago art (src/terrain.rs): noisy island coastlines, shallows and beach rims, granite skerries, pines, red cottages, depth-shaded animated water, dashed sea lanes; static terrain cached in a render target.
- Island sizes Skerry / Small / Medium / Large: production 1/1/2/3, max units 4/6/9/12, Large +1 defender top die, Skerry re-rolls 1s.
- Maps (src/maps.rs): Turku 16, Aland 18, Helsinki-Porvoo 14, Kvarken 20, seeded Random 12-22; difficulties Easy / Normal / Hard / Expert; both chosen on setup and saved in localStorage.
- Readable text (min 14 px, backing plates, label collision avoidance), save/resume (v2 format), pinch/wheel zoom and pan, trade during Conquer, clearer button labels, plural fix, QAborg P2/P3/P4 items.
- WASM gzip about 249 KB (budget 266,240 B). cargo test 45/45, clippy clean (native + wasm32).
- Live gate (Playwright on https://knybbe.github.io/saaristo/): a11y, session, setup, resume, qa and shots (145 screenshots) pass. readability suite fails only E-V2 (wave animation diff 9.5% vs 8% limit) on the box's software renderer; passed on knymacbookpro. The check is frame-count based and too tight for slow renderers.

---

# Earlier: v0.1.0 notes
# Saaristo: status (prototype v0.1.0, Preview)

_Updated 2026-12-12._

## What's done

- **Core Game (`src/sim.rs`, `src/map.rs`, `src/ai.rs`)**:
  - 16 stylized Finnish archipelago islands (`Iniö`, `Kustavi`, `Velkua`, `Rymättylä`, `Houtskär`, `Korpo`, `Nauvo`, `Pargas`, `Kökar`, `Nötö`, `Gullkrona`, `Kimito`, `Utö`, `Jurmo`, `Rosala`, `Hiittinen`) connected by a planar sea-lane graph.
  - Pure, serializable, deterministic `GameState` (`Action` enum applied by `GameState::apply`, SplitMix64 seeded RNG, `PlayerKind::{Human, Ai, Remote}` seat roster, round-trip `serialize()` / `deserialize()`).
  - 3-phase turn loop (`Produce` -> `Trade` -> `Conquer`) with big thumb-reachable phase progression buttons (`Next: Trade`, `Next: Conquer`, `End Turn`).
  - Shared dynamic M.U.L.E.-style market for **Tar**, **Fish**, and **Timber** vs **Marks**: buying raises price, selling lowers price (1-mark spread prevents zero-risk arbitrage), AI trades shift prices, trend triangles show intra-round direction, and prices drift 1 step toward equilibrium each round.
  - Conquer phase: spend `1 Tar + 1 Fish + 1 Timber` to raise `+1 Unit` on an owned island; tap owned island then adjacent enemy/neutral island to resolve Risk-style dice (up to 3 attacker vs up to 2 defender dice, ties to defender) with big graphical pipped dice, tap-anywhere-on-dock / `Skip Roll` roll reveal that keeps the battle open until `Stop` / `Attack Again` / `Continue`; tap adjacent owned island to reposition units.
  - Win by **Domination** (`>= 70%` = 12/16 islands) or **Most Wealth** after 12 rounds; lose immediately on elimination or when out-earned after Round 12.
  - Competent, fast AI with two difficulty levels (`Easy` and `Normal`), BFS front-distance unit marshaling, late-round wealth preservation, `< 1.2 s` normal turn duration, and instant `Skip AI` (`Space` / button).
- **Art, Responsive Layout & Theme (`src/render.rs`, `src/ui.rs`, `web/index.html`)**:
  - Nordic sea-chart palette in both **Light** and **Dark** modes following `prefers-color-scheme` dynamically (Yearly Labs page chrome + matching canvas light/dark palettes).
  - Color-blind distinguishable seats: distinct hues + single-letter owner badges (`Y`, `K`, `S`, `O`) paired with unit counts (`Y·4`) + geometric coastline patterns (double ring, diagonal ticks, coastal dots, cardinal bars).
  - Disjoint responsive regions (`top_rect`, `map_rect`, `dock_rect`) across portrait phones (`360×780`, `412×915`), short landscape phones (`844×390`, right-hand dock), tablets (`820×1180`), and desktop (`1440×900`, right-hand dock) so HUD and market panels never cover islands or overlap each other; Produce dock shows per-good harvest/stockpile cards, battle dock groups `ATK`/`DEF` dice inside a bounded card, and tall side docks show live `ARCHIPELAGO STANDINGS`.
  - Pre-warmed fixed glyph atlas (`[14, 16, 18, 20, 24, 28, 32]`, integer-stepped `>= 16px` `1.0x` glyphs with sRGB stem-coverage boost on 1x DPI desktop) and WCAG AA+ light/dark palette tokens so WebGL never reallocates font textures mid-session and desktop/phone text stays crisp.
- **Accessibility & Persistence**:
  - Visually hidden `<nav id="a11y-controls">` button layer synced from Rust, with `aria-pressed` on toggle buttons (`1/2/3 AI`, `Easy/Normal`, `Mute sound`), `aria-live="polite"` phase/outcome announcements, and visible canvas keyboard focus rings.
  - Best victory record and mute state persisted in `localStorage` (`saaristo-best-v1`, `saaristo-muted-v1`).
- **Audio (`src/audio.rs`)**:
  - Runtime-synthesised PCM WAV effects (UI click, coin chime, boat build, dice clatter, conquest horn, victory/defeat stingers), decoded after first user gesture.

## Sizes

- Release WASM (`opt-level = "z"`, LTO, strip): **506,413 bytes raw (~494.5 KB), 195,491 bytes gzip (~190.9 KB)**.
- `mq_js_bundle.js`: 37,407 bytes.

## Tests

- `cargo test`: 11/11 passing (production, market price movement & drift, fixed-seed dice determinism, conquest & garrison transfer, domination victory & truthful domination outcome reason formatting, wealth win/loss at round N, AI turn termination across 60 seeds/difficulties, full 4-AI match termination + serialization round-trip, autoplay domination & passive human loss).
- `tests/e2e/run.mjs`: self-contained `package.json` + `package-lock.json`; Playwright suites (`a11y`, `session`, `shots` across 5 viewports × light/dark × 8 screens = 80 screenshots) using sequence-ordered UI telemetry (`battle: "rolling"|"settled"|null`, `selected`, `enabled`, `phase`, `turn`) and `closeBattle` retries with zero fixed timing sleeps, verified locally and against live GitHub Pages.

## Known weaknesses

- Single archipelago map topology in v0.1.0 (starting stockpiles and dice are seeded, while the 16 island positions and resource types are fixed).
- Market uses deterministic 1-mark supply steps and end-of-round drift without random M.U.L.E. colony events (storms, tar fires, bumper catches) yet.
- Unit movement repositions 1 unit per tap between adjacent owned islands rather than offering a multi-unit slider for large stacks.
- In-canvas typography uses macroquad's built-in bitmap font with vector badges rather than a custom Nordic display typeface.
- Online multiplayer (`PlayerKind::Remote`) is intentionally unimplemented in v0.1.0, though `GameState` and `Action` are pure, deterministic, and serializable.
