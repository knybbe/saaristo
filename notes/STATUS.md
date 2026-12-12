# Saaristo: status (v0.2.0, Preview)

_Updated 2026-12-12._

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
