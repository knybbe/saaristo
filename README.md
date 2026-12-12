# Saaristo

A turn-based strategy browser game (`v0.1.0`, Preview) — **Risk meets M.U.L.E. in the Finnish archipelago**.

Play: https://knybbe.github.io/saaristo/

Command 16 stylized Finnish archipelago islands — from outer skerries like Utö, Jurmo, and Kökar to rich pine and tar hubs like Korpo, Nauvo, Pargas, and Kimito — against 1 to 3 AI rivals.

## How a Match Plays

Each turn moves through three thumb-friendly phases:

1. **Produce** — Every island you own yields **Tar**, **Fish**, or **Timber** (`+1` to `+3` based on island size).
2. **Trade** — Buy and sell goods for **Marks** on a shared archipelago market. Selling lowers prices, buying raises them (AI trades shift prices too!), and prices drift back toward equilibrium at the end of each round.
3. **Conquer** — Spend **1 Tar + 1 Fish + 1 Timber** to raise `+1 Unit` (boat & crew) on any owned island. Tap your island, then tap an adjacent enemy or neutral island to **attack** with Risk-style dice (up to 3 attacker dice vs up to 2 defender dice, ties to defender), or tap an adjacent owned island to **move** 1 unit along the sea lane.

### Victory & Defeat

- **Domination**: Instantly win by controlling **70% of the archipelago (12 of 16 islands)**.
- **Most Wealth**: Otherwise, after **12 rounds**, highest total wealth (`Marks + Goods at market value + Island value`) wins.
- **Elimination**: Lose immediately if you lose all your islands.
- Best victories persist in `localStorage`.

## Controls

| Action | Touch | Mouse | Keyboard |
| --- | --- | --- | --- |
| Select / attack / move | Tap your island, then tap neighbor | Click your island, then click neighbor | Arrow keys move cursor, `Enter` select/act |
| Advance phase / End turn | Big phase button (`Next: Trade`, `Next: Conquer`, `End Turn`) | Click phase button | `N` (or `2`/`3`/`1`) |
| Raise `+1 Unit` | `+1 Unit` button in Conquer | Click `+1 Unit` | `R` or `B` |
| Skip dice roll / Skip AI | Tap `Skip Roll` or `Skip AI` | Click `Skip Roll` or `Skip AI` | `Space` |
| Rules / Help | `?` button | Click `?` | `H` |
| Mute sound | Speaker button | Click speaker | `M` |
| Cancel / deselect | Tap selected island again | Click selected island | `Esc` |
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
cargo test                    # deterministic sim, market, dice, conquest, win/lose, AI termination
cd tests/e2e && npm install
node run.mjs                  # auto-serves site/ on a free port, runs a11y + session + 80-shot matrix
```

Override `BASE_URL` to verify a deployed build:

```sh
cd tests/e2e && BASE_URL=https://knybbe.github.io/saaristo node run.mjs
```

### Debug Hooks (`?debug=1`)

When `?debug=1` is present in the URL, machine-readable `SAARISTO {...}` telemetry lines are logged to the console (`state`, `snapshot`, `battle`, `ai_turn_start`, `ai_turn_end`, `ui`, `focus`), and debug-only parameters (`?seed=N`, `?ais=1..3`, `?difficulty=easy|normal`, `?rounds=N`, `?autoplay=1`, `?fast_ai=1`, `?passive_human=1`) plus `window.__saaristo_debug` are enabled for automated testing.

## Tech

Rust + [macroquad](https://github.com/not-fl3/macroquad) `0.4.16` compiled directly to `wasm32-unknown-unknown` without `wasm-bindgen`. Pure deterministic simulation (`GameState` + `Action` + seeded SplitMix64 RNG + compact state serialization) kept separate from rendering so online multiplayer (`PlayerKind::Remote`) can be added cleanly later.

## Credits

Made for Newborg Game Labs. Design and code: Kim Nyberg.

## Licence

© 2026 Kim Nyberg. All rights reserved. See [LICENSE](LICENSE).

Third-party Rust crates (macroquad and its dependencies, MIT / Apache-2.0) retain their own licences.
