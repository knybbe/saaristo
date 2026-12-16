# Saaristo

A turn-based strategy browser game (`v0.2.2`, Preview) — **Risk meets M.U.L.E. in the Finnish archipelago**.

Play: https://knybbe.github.io/saaristo/

Command 12–22 islands across 7 areas — from bare outer skerries like Utö, Signilskär, Harmaja, Söderskär, and Holmögadd to fortified pine and tar strongholds like Korpo, Fasta Åland, Laajasalo, Emäsalo, Pettu, and Replot — against 1 to 3 AI rivals across 4 difficulty levels.

## Areas

| Area | Islands | Domination Target | Character |
| --- | --- | --- | --- |
| **Turku archipelago** (`turku`) | 16 | 12 | Classic balanced archipelago with 3 Large strongholds (Korpo, Pargas, Kimito) |
| **Åland** (`aland`) | 18 | 13 | Central Large hub (Fasta Åland) ringed by outer skerries and eastern ferry chains |
| **Helsinki** (`helsinki`) | 14 | 10 | Compact, fast coastal strip from Harmaja and Suomenlinna to Kulosaari, Lauttasaari, and Melkki |
| **Kvarken** (`kvarken`) | 20 | 14 | Skerry-heavy strait (7 skerries) anchored by Replot |
| **Porvoo** (`porvoo`) | 16 | 12 | Heavy-island coastal archipelago with 5 Large strongholds (Emäsalo, Kråkö, Sarvisalo, Suur- and Vähä-Pellinki) |
| **Pettu** (`pettu`) | 16 | 12 | Salo/Särkisalo ferry chain around Large central Pettu, Ulkoluoto, Siksalo, and outer skerries |
| **Random** (`random`) | 12–22 | ⌈0.7·n⌉ | Seeded planar archipelago generator (`New layout` reseeds) |

## How a Match Plays

Each turn moves through three thumb-friendly phases:

1. **Produce** — Every island you own harvests **Tar** (dark barrel), **Fish** (blue fish), or **Timber** (green pine & log), `+1` to `+3` based on island size.
2. **Trade** — Buy and sell goods for **Marks** on a shared archipelago market. Selling lowers prices, buying raises them (AI trades shift prices too), and prices drift 1 mark back toward equilibrium at the end of each round.
3. **Conquer** — Spend **1 Tar + 1 Fish + 1 Timber** to raise `+1 Unit` (boat & crew) on an owned island up to its capacity. You can also open the **Market** (`T`) or tap **Buy missing** directly during Conquer. Tap your island (2+ units), then tap an **Attack** lane (crossed swords, solid red) to fight with Risk-style dice (up to 3 attacker dice vs up to 2 defender dice, ties to defender), or tap a **Move** lane (arrows, dashed green) to shift 1 unit. When you conquer an island, a reversible **Move troops** step lets you adjust how many surviving attackers move in (`1` up to `min(total − 1, capacity)`) before confirming.

### Island Sizes

| Size | Production / turn | Capacity (max units) | Island value (wealth) | Neutral garrison | Defence bonus |
| --- | --- | --- | --- | --- | --- |
| **Skerry** | +1 | 4 | 20 mk | 1 | **Rocky shore**: defender re-rolls each `1` once |
| **Small** | +1 | 6 | 40 mk | 1 | — |
| **Medium** | +2 | 9 | 70 mk | 2 | — |
| **Large** | +3 | 12 | 110 mk | 4 | **Fortified**: `+1` to defender's highest die (max 6) |

### AI Difficulty Levels

| Difficulty | Profile |
| --- | --- |
| **Easy** | Relaxed AI, cautious attacks, `-6 mk` weaker start |
| **Normal** | Fair fight, balanced trading and expansion |
| **Hard** | Sharp trader, attacks at tight odds, protects front garrisons, `+6 mk` and `+1` main unit start |
| **Expert** | Ruthless chain-attacker, focuses the runaway leader, `+12 mk`, `+1` main & outpost unit, `+1` of each good start |

### Victory, Defeat & Persistence

- **Domination**: Win instantly by holding **70% of the archipelago** (10–16 islands depending on area) or eliminating every rival.
- **Most Wealth**: Otherwise, after **12 rounds**, highest total wealth (`Marks + Goods at market value + Island values`) wins.
- **How you lose**: You are defeated if you lose your last island, or if a rival has more wealth than you when round 12 ends. Rivals who lose all islands are out.
- **Save & Resume**: Unfinished matches autosave in `localStorage` (`saaristo-save-v2`) after every action and AI turn so you can resume from the setup card. Setup choices (`saaristo-settings-v2`), mute state, and best records persist across sessions.

## Controls

| Action | Touch | Mouse | Keyboard |
| --- | --- | --- | --- |
| Select / attack / move | Tap your island, then tap neighbor | Click your island, then click neighbor | Arrow keys move cursor (auto-pans), `Enter` select/act |
| Post-conquest troop move-in | `−` / `+`, tap conquered/source island, then `Confirm` | Click `−` / `+` or island, then `Confirm` | Left/Down `−1`, Right/Up `+1`, `Enter` confirm |
| Zoom & pan map | Two-finger pinch, drag on water, double-tap water or `Fit` to reset | Mouse wheel over map, left-drag on water, `Fit` to reset | `+` / `=` zoom in, `-` zoom out, `0` reset |
| Standings sheet | Tap HUD standings strip | Click standings strip | `S` |
| Market in Conquer | Tap `Market` (or `Buy missing`) | Click `Market` | `T` |
| Advance phase / End turn | Phase button (`Next: Trade`, `Next: Conquer`, `End Turn`) | Click phase button | `N` (or `2`/`3`/`1`) |
| Raise `+1 Unit` | `+1 Unit` button in Conquer | Click `+1 Unit` | `R` or `B` |
| Skip dice roll / Skip AI | Tap battle dock / `Skip Roll` or `Skip AI` | Click battle dock / `Skip Roll` or `Skip AI` | `Space` |
| Rules / Help | `?` / `How to Play` (`Next ›` / `‹ Back`) | Click `?` | `H` (Left/Right pages) |
| Mute sound | Speaker button | Click speaker | `M` |
| Cancel / close sheet | Tap selected island or outside sheet | Click selected island | `Esc` |
| Accessible DOM controls | — | — | `Tab` / `Shift+Tab` (draws canvas focus ring) |

## Build and Run

Requires stable Rust and the `wasm32-unknown-unknown` target:

```sh
rustup target add wasm32-unknown-unknown
./scripts/build-web.sh
cd site && python3 -m http.server 8000
```

Natively:

```sh
cargo run --release
```

## Tests

```sh
cargo test                    # 50 unit tests: 6 fixed maps + random, sizes, defence Monte-Carlo, move-in & v2 saves, AI balance, WCAG & Oklab owner colours, font glyphs, label layout
cd tests/e2e && npm ci
node run.mjs                  # auto-serves site/, runs a11y + session + setup + resume + readability + qa + 210-shot matrix
```

Override `BASE_URL` to verify a deployed build:

```sh
cd tests/e2e && BASE_URL=https://knybbe.github.io/saaristo node run.mjs
```

### Debug Hooks (`?debug=1`)

When `?debug=1` is present in the URL, machine-readable `SAARISTO {...}` telemetry lines are logged (`state`, `snapshot`, `battle`, `ai_turn_start`, `ai_turn_end`, `save`, `resume`, `save_discarded`, `ff_done`, `ui`, `focus`). Debug query parameters (`?map=turku|aland|helsinki|kvarken|porvoo|pettu|random`, `?mapseed=N`, `?difficulty=easy|normal|hard|expert`, `?seed=N`, `?ais=1..3`, `?rounds=N`, `?ff=N`, `?save=1`, `?reduced_motion=1`, `?autoplay=1`, `?fast_ai=1`, `?passive_human=1`) and `window.__saaristo_debug` (`setAutoplay`, `setFastAi`, `setPassiveHuman`, `setSeed`, `fastForward`, `setMap`, `clearSave`, `freezeWaves`) are enabled for automated verification.

## Tech

Rust + [macroquad](https://github.com/not-fl3/macroquad) `0.4.16` compiled directly to `wasm32-unknown-unknown` without `wasm-bindgen` (`site/saaristo.wasm` ≤ 260 KiB gzip budget enforced in `scripts/build-web.sh`), with an embedded subset of **Atkinson Hyperlegible** pre-warmed into a linear-filtered glyph atlas at startup. Static archipelago terrain (sea gradients, layered shoals, trimmed ferry routes, rapakivi granite shores, pine woods, falu-red cottages, skerry seamarks) is rendered procedurally into a cached WebGL render target while pure deterministic simulation (`GameState` + `Action` + SplitMix64 RNG + v2 state serialization) remains render-free.

## Credits

Made for Newborg Game Labs. Design and code: Kim Nyberg.

## Licence

© 2026 Kim Nyberg. All rights reserved. See [LICENSE](LICENSE).

Third-party Rust crates (macroquad and its dependencies, MIT / Apache-2.0) and the embedded subset of Atkinson Hyperlegible (© Braille Institute of America, Inc., SIL Open Font License 1.1; see [src/fonts/OFL.txt](src/fonts/OFL.txt)) retain their own licences.
