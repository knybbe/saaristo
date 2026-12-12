// Saaristo end-to-end Playwright suite.
//
//   node run.mjs [all|a11y|session|shots]
//   BASE_URL=https://knybbe.github.io/saaristo node run.mjs
//
// If BASE_URL is not set, automatically serves ../../site on a free local port
// and shuts it down cleanly afterwards. Fails on any console, WebGL, or page error.

import { chromium } from 'playwright';
import AxeBuilder from '@axe-core/playwright';
import { createServer } from 'node:http';
import { mkdirSync, readFileSync, existsSync, statSync } from 'node:fs';
import { dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const SITE_DIR = resolve(HERE, '../../site');
const SHOTS = join(HERE, 'shots');
mkdirSync(SHOTS, { recursive: true });

const EXPLICIT_BASE = process.env.BASE_URL || process.argv.find(a => a.startsWith('http'));
const MODE = process.argv.find(a => ['shots', 'session', 'a11y', 'all'].includes(a)) || 'all';

const VIEWPORTS = [
  { name: 'phone-412x915', width: 412, height: 915, mobile: true },
  { name: 'phone-360x780', width: 360, height: 780, mobile: true },
  { name: 'phone-land-844x390', width: 844, height: 390, mobile: true },
  { name: 'tablet-820x1180', width: 820, height: 1180, mobile: true },
  { name: 'desktop-1440x900', width: 1440, height: 900, mobile: false },
];

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.wasm': 'application/wasm',
  '.css': 'text/css; charset=utf-8',
  '.png': 'image/png',
  '.webp': 'image/webp',
  '.svg': 'image/svg+xml',
};

const sleep = ms => new Promise(r => setTimeout(r, ms));

function startLocalServer() {
  return new Promise((res, rej) => {
    if (!existsSync(join(SITE_DIR, 'index.html'))) {
      rej(new Error(`site/index.html not found at ${SITE_DIR}. Run ./scripts/build-web.sh first.`));
      return;
    }
    const srv = createServer((req, reply) => {
      const urlPath = new URL(req.url, 'http://127.0.0.1').pathname;
      const rel = urlPath === '/' ? 'index.html' : urlPath.replace(/^\/+/, '');
      const full = resolve(SITE_DIR, rel);
      if (!full.startsWith(SITE_DIR) || !existsSync(full) || statSync(full).isDirectory()) {
        reply.writeHead(404, { 'Content-Type': 'text/plain' });
        reply.end('Not found');
        return;
      }
      const data = readFileSync(full);
      const mime = MIME[extname(full)] || 'application/octet-stream';
      reply.writeHead(200, {
        'Content-Type': mime,
        'Content-Length': data.length,
        'Cache-Control': 'no-store',
      });
      reply.end(data);
    });
    srv.listen(0, '127.0.0.1', () => {
      const addr = srv.address();
      res({ server: srv, url: `http://127.0.0.1:${addr.port}` });
    });
    srv.on('error', rej);
  });
}

function launch() {
  return chromium.launch({
    args: [
      '--use-angle=swiftshader',
      '--enable-unsafe-swiftshader',
      '--ignore-gpu-blocklist',
      '--autoplay-policy=no-user-gesture-required',
    ],
  });
}

class Game {
  constructor(page, label) {
    this.page = page;
    this.label = label;
    this.events = [];
    this.errors = [];
    this.ui = null;
    this.snapshot = null;
    page.on('console', msg => {
      const text = msg.text();
      if (msg.type() === 'error') this.errors.push(`console.error: ${text}`);
      if (!text.startsWith('SAARISTO ')) return;
      let ev;
      try {
        ev = JSON.parse(text.slice(9));
      } catch {
        this.errors.push(`bad telemetry: ${text}`);
        return;
      }
      ev._at = Date.now();
      if (ev.ev === 'ui') {
        this.ui = ev;
      } else {
        if (ev.ev === 'snapshot') this.snapshot = ev;
        this.events.push(ev);
      }
    });
    page.on('pageerror', e => this.errors.push(`pageerror: ${e.message}`));
    page.on('requestfailed', r => {
      // Ignore intentional aborted route tests
      if (r.failure()?.errorText === 'net::ERR_ABORTED') return;
      this.errors.push(`requestfailed: ${r.url()} ${r.failure()?.errorText}`);
    });
  }

  mark() {
    return this.events.length;
  }

  async waitFor(pred, what, timeout = 25000, start = 0) {
    const t0 = Date.now();
    let seen = start;
    while (Date.now() - t0 < timeout) {
      this.assertClean();
      for (; seen < this.events.length; seen++) {
        if (pred(this.events[seen])) return this.events[seen];
      }
      await sleep(35);
    }
    throw new Error(`[${this.label}] timed out waiting for ${what} (last snapshot: ${JSON.stringify(this.snapshot?.phase)} R${this.snapshot?.round})`);
  }

  async next(pred, what, timeout = 25000, start = this.events.length) {
    return this.waitFor(pred, what, timeout, start);
  }

  async button(id, timeout = 10000) {
    const t0 = Date.now();
    while (Date.now() - t0 < timeout) {
      this.assertClean();
      const b = this.ui?.buttons.find(x => x.id === id);
      if (b) return { x: b.x + b.w / 2, y: b.y + b.h / 2, w: b.w, h: b.h, raw: b };
      await sleep(35);
    }
    const ids = (this.ui?.buttons || []).map(b => b.id).join(', ');
    throw new Error(`[${this.label}] button "${id}" not shown (available: [${ids}])`);
  }

  assertClean() {
    if (this.errors.length) {
      throw new Error(`[${this.label}] console/page errors:\n  ${this.errors.join('\n  ')}`);
    }
  }
}

async function newGame(browser, vp, scheme, label, opts = {}) {
  const context = await browser.newContext({
    viewport: { width: vp.width, height: vp.height },
    deviceScaleFactor: vp.mobile ? 2 : 1,
    isMobile: vp.mobile,
    hasTouch: vp.mobile,
    colorScheme: scheme,
  });
  const page = await context.newPage();
  const game = new Game(page, label);
  if (opts.delayWasm) {
    await page.route('**/*.wasm', async route => {
      await sleep(opts.delayWasm);
      await route.continue();
    });
  }
  return { context, page, game };
}

async function press(page, vp, x, y) {
  if (vp.mobile) await page.touchscreen.tap(x, y);
  else await page.mouse.click(x, y);
}

async function tapButton(game, vp, id) {
  const b = await game.button(id);
  if (b.w < 43 || b.h < 43) {
    throw new Error(`[${game.label}] control "${id}" smaller than 44px touch target: ${b.w}x${b.h}`);
  }
  await press(game.page, vp, b.x, b.y);
  return b;
}

// ------------------------------------------------------------------ a11y

async function assertAxeClean(page, label) {
  const res = await new AxeBuilder({ page }).analyze();
  if (res.violations.length > 0) {
    const detail = res.violations
      .map(v => `${v.id} (${v.impact}): ${v.nodes.map(n => n.html).join(' | ')}`)
      .join('\n  ');
    throw new Error(`[${label}] axe violations:\n  ${detail}`);
  }
}

async function pixelDiff(page, a, b) {
  return page.evaluate(async ([a64, b64]) => {
    const load = async s => createImageBitmap(await (await fetch('data:image/png;base64,' + s)).blob());
    const [ia, ib] = await Promise.all([load(a64), load(b64)]);
    const data = img => {
      const c = new OffscreenCanvas(img.width, img.height);
      const x = c.getContext('2d');
      x.drawImage(img, 0, 0);
      return x.getImageData(0, 0, img.width, img.height).data;
    };
    const da = data(ia), db = data(ib);
    let n = 0;
    for (let i = 0; i < da.length; i += 4) {
      const d = Math.max(
        Math.abs(da[i] - db[i]),
        Math.abs(da[i + 1] - db[i + 1]),
        Math.abs(da[i + 2] - db[i + 2]),
      );
      if (d > 50) n++;
    }
    return { n, total: da.length / 4 };
  }, [a.toString('base64'), b.toString('base64')]);
}

async function checkFocusRing(game, wantId, shot) {
  const page = game.page;
  await page.evaluate(() => document.getElementById('glcanvas').focus());
  await sleep(120);

  let ev = null;
  for (let i = 0; i < 24 && !ev; i++) {
    const m = game.mark();
    await page.keyboard.press('Tab');
    const activeId = await page.evaluate(() => document.activeElement?.dataset?.id || '');
    if (activeId === wantId) {
      ev = await game.next(e => e.ev === 'focus' && e.id === wantId, `focus ${wantId}`, 5000, m);
    }
  }
  if (!ev) throw new Error(`[${game.label}] could not Tab to hidden control "${wantId}"`);
  await sleep(180);

  const vpSize = page.viewportSize();
  const pad = 10;
  const cx = Math.max(0, ev.x - pad);
  const cy = Math.max(0, ev.y - pad);
  const cw = Math.min(vpSize.width - cx, ev.w + pad * 2);
  const ch = Math.min(vpSize.height - cy, ev.h + pad * 2);
  const clip = { x: cx, y: cy, width: cw, height: ch };

  const focusedPng = await page.screenshot({ clip });
  const m = game.mark();
  await page.evaluate(() => document.getElementById('glcanvas').focus());
  await game.next(e => e.ev === 'focus' && e.id === null, 'focus cleared', 5000, m);
  await sleep(180);
  const plainPng = await page.screenshot({ clip });

  const diff = await pixelDiff(page, focusedPng, plainPng);
  if (diff.n < 120) {
    throw new Error(`[${game.label}] focus ring on "${wantId}" not visible enough (${diff.n} px changed)`);
  }
  console.log(`  focus ring ok: ${wantId} (${diff.n}/${diff.total} px changed, ${shot})`);
}

async function a11ySuite(browser, base) {
  const vp = VIEWPORTS[4]; // 1440x900

  // 1. Axe checks on loader, live canvas page, and 404 error card in light + dark.
  for (const scheme of ['light', 'dark']) {
    const { context, page, game } = await newGame(browser, vp, scheme, `axe-${scheme}`, { delayWasm: 1800 });
    await page.goto(`${base}/?debug=1`);
    await sleep(350);
    await assertAxeClean(page, `loading-${scheme}`);
    await game.waitFor(e => e.ev === 'state' && e.screen === 'title', 'title');
    await sleep(500);
    await assertAxeClean(page, `title-${scheme}`);
    game.assertClean();
    await context.close();

    const errCtx = await browser.newContext({ viewport: { width: vp.width, height: vp.height }, colorScheme: scheme });
    const errPage = await errCtx.newPage();
    await errPage.route('**/*.wasm', route => route.fulfill({ status: 404, body: 'Not found' }));
    await errPage.goto(`${base}/`);
    await errPage.locator('#err .btn').waitFor({ state: 'visible', timeout: 10000 });
    await assertAxeClean(errPage, `error-card-${scheme}`);
    await errCtx.close();
    console.log(`  axe ok: loader + game + error-card (${scheme})`);
  }

  // 2. aria-pressed toggles, aria-live announcements, and visible Tab focus rings.
  const { context, page, game } = await newGame(browser, vp, 'dark', 'a11y-controls');
  await page.goto(`${base}/?debug=1&seed=101`);
  await game.waitFor(e => e.ev === 'state' && e.screen === 'title', 'title');
  await sleep(350);

  const meta = await page.evaluate(() => {
    const c = document.getElementById('glcanvas');
    const nav = document.getElementById('a11y-controls');
    const btns = [...nav.querySelectorAll('button')].map(b => ({
      id: b.dataset.id,
      label: b.textContent.trim(),
      pressed: b.getAttribute('aria-pressed'),
    }));
    return {
      role: c?.getAttribute('role'),
      tabIndex: c?.getAttribute('tabindex'),
      ariaLabel: c?.getAttribute('aria-label') || '',
      navDisplay: getComputedStyle(nav).display,
      navPe: getComputedStyle(nav).pointerEvents,
      btns,
    };
  });
  if (meta.role !== 'application' || meta.tabIndex !== '0') {
    throw new Error(`bad canvas attributes: ${JSON.stringify(meta)}`);
  }
  if (meta.navDisplay === 'none' || meta.navPe !== 'none') {
    throw new Error(`a11y layer must be clipped 1x1 with pointer-events:none, got ${meta.navDisplay} / ${meta.navPe}`);
  }
  const ais2 = meta.btns.find(b => b.id === 'ais_2');
  const ais1 = meta.btns.find(b => b.id === 'ais_1');
  const mute0 = meta.btns.find(b => b.id === 'mute');
  if (ais2?.pressed !== 'true' || ais1?.pressed !== 'false' || mute0?.pressed !== 'false') {
    throw new Error(`expected aria-pressed states on toggles, got ${JSON.stringify(meta.btns)}`);
  }

  // Toggle 1 AI and Mute via hidden DOM buttons and verify aria-pressed flips + aria-live announces!
  await page.evaluate(() => document.querySelector('#a11y-controls button[data-id="ais_1"]').click());
  await game.waitFor(e => e.ev === 'state' && e.ais === 1, 'ais=1');
  await sleep(120);
  const afterAis = await page.evaluate(() => ({
    ais1: document.querySelector('#a11y-controls button[data-id="ais_1"]')?.getAttribute('aria-pressed'),
    ais2: document.querySelector('#a11y-controls button[data-id="ais_2"]')?.getAttribute('aria-pressed'),
  }));
  if (afterAis.ais1 !== 'true' || afterAis.ais2 !== 'false') {
    throw new Error(`aria-pressed did not update on AI count toggle: ${JSON.stringify(afterAis)}`);
  }

  await page.evaluate(() => document.querySelector('#a11y-controls button[data-id="mute"]').click());
  await sleep(150);
  const muteAfter = await page.evaluate(() => ({
    pressed: document.querySelector('#a11y-controls button[data-id="mute"]')?.getAttribute('aria-pressed'),
    live: document.getElementById('live')?.textContent || '',
  }));
  if (muteAfter.pressed !== 'true' || !muteAfter.live.toLowerCase().includes('muted')) {
    throw new Error(`mute aria-pressed / aria-live failed: ${JSON.stringify(muteAfter)}`);
  }

  // Focus ring verification on Title and in-game controls
  await checkFocusRing(game, 'start', 'title-start');
  await checkFocusRing(game, 'diff_0', 'title-diff');

  const mStart = game.mark();
  await page.evaluate(() => document.querySelector('#a11y-controls button[data-id="start"]').click());
  await game.next(e => e.ev === 'snapshot' && e.phase === 'Produce', 'game started via a11y', 10000, mStart);
  await assertAxeClean(page, 'in-game-dark');
  await checkFocusRing(game, 'next_phase', 'game-next');
  await checkFocusRing(game, 'island_8', 'game-island');

  game.assertClean();
  await context.close();
  console.log('a11y suite PASSED');
}

// ------------------------------------------------------------------ session

async function sessionSuite(browser, base) {
  // 1. 412x915 touch phone: real human turn via taps (Produce -> Trade -> Conquer raise + attack + dice),
  //    measure normal-speed AI turn durations (< 2 s each), test Skip AI instant finish, then finish match via autoplay.
  {
    const vp = VIEWPORTS[0]; // 412x915 touch
    const { context, page, game } = await newGame(browser, vp, 'dark', 'session-touch');
    await page.goto(`${base}/?debug=1&seed=101&ais=2`);
    await game.waitFor(e => e.ev === 'state' && e.screen === 'title', 'title');
    await sleep(200);

    let m = game.mark();
    await tapButton(game, vp, 'start');
    let snap = await game.next(e => e.ev === 'snapshot' && e.round === 1 && e.phase === 'Produce', 'R1 Produce', 10000, m);
    if (snap.goods[0] !== 2 || snap.goods[1] !== 3 || snap.goods[2] !== 1) {
      throw new Error(`unexpected Turn 1 production goods: ${JSON.stringify(snap.goods)}`);
    }

    // Advance to Trade
    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    snap = await game.next(e => e.ev === 'snapshot' && e.phase === 'Trade', 'R1 Trade', 10000, m);

    // Sell 1 Fish (sell_1) and Buy 1 Timber (buy_2) via touch taps
    const fishPriceBefore = snap.prices[1];
    const timberPriceBefore = snap.prices[2];
    m = game.mark();
    await tapButton(game, vp, 'sell_1');
    snap = await game.next(e => e.ev === 'snapshot' && e.goods[1] === 2, 'sold 1 Fish', 10000, m);
    if (snap.prices[1] >= fishPriceBefore || snap.trends[1] !== 'Down') {
      throw new Error(`expected Fish price down after sell, got ${JSON.stringify(snap)}`);
    }

    m = game.mark();
    await tapButton(game, vp, 'buy_2');
    snap = await game.next(e => e.ev === 'snapshot' && e.goods[2] === 2, 'bought 1 Timber', 10000, m);
    if (snap.prices[2] <= timberPriceBefore || snap.trends[2] !== 'Up') {
      throw new Error(`expected Timber price up after buy, got ${JSON.stringify(snap)}`);
    }

    // Advance to Conquer
    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Conquer', 'R1 Conquer', 10000, m);

    // Tap owned Kökar (island_8), raise +1 unit, then tap adjacent neutral Houtskär (island_4) to attack!
    await tapButton(game, vp, 'island_8');
    await sleep(120);
    m = game.mark();
    await tapButton(game, vp, 'raise_unit');
    snap = await game.next(e => e.ev === 'snapshot' && e.islands[8].units === 5, 'raised unit on Kökar', 10000, m);

    m = game.mark();
    await tapButton(game, vp, 'island_4');
    const battleEv = await game.next(e => e.ev === 'battle' && e.from === 8 && e.to === 4, 'battle dice event', 10000, m);
    if (battleEv.att_dice.length !== 3 || battleEv.def_dice.length < 1) {
      throw new Error(`unexpected dice counts: ${JSON.stringify(battleEv)}`);
    }
    // Wait for dice animation (0.42s) to settle and close battle dock
    await sleep(500);
    await tapButton(game, vp, 'battle_stop');
    await sleep(120);

    // End Turn -> Measure normal-speed AI turns (AI 1 and AI 2) and assert < 2000 ms each!
    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    const ai1End = await game.next(e => e.ev === 'ai_turn_end' && e.player === 1, 'AI 1 end', 10000, m);
    const ai2End = await game.next(e => e.ev === 'ai_turn_end' && e.player === 2, 'AI 2 end', 10000, m);
    console.log(`  AI normal durations: seat1=${ai1End.elapsed_ms}ms, seat2=${ai2End.elapsed_ms}ms`);
    if (ai1End.elapsed_ms >= 2000 || ai2End.elapsed_ms >= 2000) {
      throw new Error(`AI turn took >= 2s! seat1=${ai1End.elapsed_ms}ms, seat2=${ai2End.elapsed_ms}ms`);
    }
    await game.next(e => e.ev === 'snapshot' && e.round === 2 && e.current === 0, 'R2 Human start', 10000, m);

    // Test Skip AI button on Round 2: end human turn quickly, then tap Skip AI immediately!
    await tapButton(game, vp, 'next_phase');
    await sleep(80);
    await tapButton(game, vp, 'next_phase');
    await sleep(80);
    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'ai_turn_start' && e.player === 1, 'R2 AI 1 start', 5000, m);
    const skipT0 = Date.now();
    await tapButton(game, vp, 'skip_ai');
    await game.next(e => e.ev === 'snapshot' && e.round === 3 && e.current === 0, 'R3 Human after Skip AI', 5000, m);
    const skipElapsed = Date.now() - skipT0;
    const skippedEv = game.events.slice(m).find(e => e.ev === 'ai_turn_end' && e.skipped === true);
    if (!skippedEv || skipElapsed > 800) {
      throw new Error(`Skip AI did not finish immediately (elapsed=${skipElapsed}ms, ev=${JSON.stringify(skippedEv)})`);
    }
    console.log(`  Skip AI ok (${skipElapsed}ms to finish remaining AI seats)`);

    // Now switch on fast_ai + autoplay to finish the rest of the match and assert a winner!
    m = game.mark();
    await page.evaluate(() => {
      window.__saaristo_debug.setFastAi(true);
      window.__saaristo_debug.setAutoplay(true);
    });
    await game.next(e => e.ev === 'state' && e.screen === 'result', 'match finished via autoplay', 15000, m);
    if (game.snapshot?.winner === null || game.snapshot?.winner === undefined) {
      throw new Error(`match ended without winner: ${JSON.stringify(game.snapshot)}`);
    }
    console.log(`  full touch + autoplay match ok: winner=${game.snapshot.winner} (${game.snapshot.reason}) in R${game.snapshot.round}`);
    game.assertClean();
    await context.close();
  }

  // 2. Forced Win (Domination via Easy AI & seed=1) -> shows VICTORY screen & persists localStorage best!
  {
    const vp = VIEWPORTS[0];
    const { context, page, game } = await newGame(browser, vp, 'light', 'forced-win');
    await page.goto(`${base}/?debug=1&seed=1&ais=1&difficulty=easy&autoplay=1&fast_ai=1`);
    await game.waitFor(e => e.ev === 'state' && e.screen === 'title', 'title');
    const m = game.mark();
    await tapButton(game, vp, 'start');
    await game.next(e => e.ev === 'state' && e.screen === 'result', 'win result screen', 15000, m);
    if (game.snapshot?.winner !== 0 || game.snapshot?.reason !== 'Domination') {
      throw new Error(`expected Domination win for seat 0, got ${JSON.stringify(game.snapshot)}`);
    }
    await game.button('play_again');
    const stored = await page.evaluate(() => localStorage.getItem('saaristo-best-v1'));
    if (!stored || !stored.startsWith('1,')) {
      throw new Error(`expected best result in localStorage, got ${stored}`);
    }
    console.log(`  forced win (Domination) ok: wealth=${game.snapshot.wealth[0]}, localStorage=${stored}`);
    game.assertClean();
    await context.close();
  }

  // 3. Forced Loss (Passive human vs 3 Normal AIs, seed=42) -> shows DEFEAT screen!
  {
    const vp = VIEWPORTS[0];
    const { context, page, game } = await newGame(browser, vp, 'dark', 'forced-loss');
    await page.goto(`${base}/?debug=1&seed=42&ais=3&difficulty=normal&passive_human=1&fast_ai=1`);
    await game.waitFor(e => e.ev === 'state' && e.screen === 'title', 'title');
    const m = game.mark();
    await tapButton(game, vp, 'start');
    await game.next(e => e.ev === 'state' && e.screen === 'result', 'loss result screen', 15000, m);
    if (game.snapshot?.winner === 0) {
      throw new Error(`expected loss for passive human, got ${JSON.stringify(game.snapshot)}`);
    }
    await game.button('play_again');
    console.log(`  forced loss ok: winner=seat ${game.snapshot.winner} (${game.snapshot.reason})`);
    game.assertClean();
    await context.close();
  }

  // 4. Desktop mouse + keyboard smoke (1440x900)
  {
    const vp = VIEWPORTS[4];
    const { context, page, game } = await newGame(browser, vp, 'dark', 'desktop-kb-mouse');
    await page.goto(`${base}/?debug=1&seed=77&ais=2`);
    await game.waitFor(e => e.ev === 'state' && e.screen === 'title', 'title');
    await tapButton(game, vp, 'start');
    await game.waitFor(e => e.ev === 'snapshot' && e.phase === 'Produce', 'Produce');

    // Keyboard H opens Help, Escape closes Help
    let m = game.mark();
    await page.keyboard.press('h');
    await game.next(e => e.ev === 'state' && e.screen === 'help', 'help open via H', 5000, m);
    m = game.mark();
    await page.keyboard.press('Escape');
    await game.next(e => e.ev === 'state' && e.screen === 'game', 'help closed via Esc', 5000, m);

    // Keyboard N -> Trade, mouse buy Timber, keyboard N -> Conquer
    m = game.mark();
    await page.keyboard.press('n');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Trade', 'Trade via N', 5000, m);
    await tapButton(game, vp, 'buy_2');
    m = game.mark();
    await page.keyboard.press('n');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Conquer', 'Conquer via N', 5000, m);

    // Keyboard Enter selects default cursor island Kökar (8), R raises +1 unit, ArrowUp + Enter attacks Houtskär (4)!
    await page.keyboard.press('Enter');
    await sleep(100);
    m = game.mark();
    await page.keyboard.press('r');
    await game.next(e => e.ev === 'snapshot' && e.islands[8].units === 5, 'Raise via R', 5000, m);
    await page.keyboard.press('ArrowUp');
    m = game.mark();
    await page.keyboard.press('Enter');
    await game.next(e => e.ev === 'battle' && e.from === 8 && e.to === 4, 'Attack via ArrowUp+Enter', 5000, m);

    // Keyboard N ends turn, Space skips AI turns!
    m = game.mark();
    await page.keyboard.press('n');
    await game.next(e => e.ev === 'ai_turn_start', 'AI turn start', 5000, m);
    await page.keyboard.press('Space');
    await game.next(e => e.ev === 'snapshot' && e.round === 2 && e.current === 0, 'Space skipped AI', 5000, m);

    console.log('  desktop mouse + keyboard smoke ok');
    game.assertClean();
    await context.close();
  }

  console.log('session suite PASSED');
}

// ------------------------------------------------------------------ shots

async function shotsSuite(browser, base) {
  for (const vp of VIEWPORTS) {
    for (const scheme of ['light', 'dark']) {
      const label = `${vp.name}-${scheme}`;
      // Main playthrough shots: title, help, produce, trade, conquer with dice, AI turn, match won
      {
        const { context, page, game } = await newGame(browser, vp, scheme, label);
        await page.goto(`${base}/?debug=1&seed=1&ais=1&difficulty=easy`);
        await game.waitFor(e => e.ev === 'state' && e.screen === 'title', 'title');
        await sleep(360);
        await page.screenshot({ path: join(SHOTS, `${label}-1-title.png`) });

        // Help screen
        let m = game.mark();
        await tapButton(game, vp, 'help');
        await game.next(e => e.ev === 'state' && e.screen === 'help', 'help', 5000, m);
        await sleep(200);
        await page.screenshot({ path: join(SHOTS, `${label}-2-help.png`) });
        m = game.mark();
        await tapButton(game, vp, 'close_help');
        await game.next(e => e.ev === 'state' && e.screen === 'title', 'close help', 5000, m);

        // Start -> Produce (capture while +N popups are floating!)
        m = game.mark();
        await tapButton(game, vp, 'start');
        await game.next(e => e.ev === 'snapshot' && e.phase === 'Produce', 'Produce', 5000, m);
        await sleep(250);
        await page.screenshot({ path: join(SHOTS, `${label}-3-produce.png`) });

        // Trade (do one buy & one sell so trend arrows show up!)
        m = game.mark();
        await tapButton(game, vp, 'next_phase');
        await game.next(e => e.ev === 'snapshot' && e.phase === 'Trade', 'Trade', 5000, m);
        await tapButton(game, vp, 'sell_1');
        await tapButton(game, vp, 'buy_2');
        await sleep(200);
        await page.screenshot({ path: join(SHOTS, `${label}-4-trade.png`) });

        // Conquer with dice
        m = game.mark();
        await tapButton(game, vp, 'next_phase');
        await game.next(e => e.ev === 'snapshot' && e.phase === 'Conquer', 'Conquer', 5000, m);
        await tapButton(game, vp, 'island_8');
        await sleep(100);
        await tapButton(game, vp, 'raise_unit');
        m = game.mark();
        await tapButton(game, vp, 'island_4');
        await game.next(e => e.ev === 'battle', 'Conquer battle', 5000, m);
        await sleep(500); // Wait for dice to settle on crisp pips
        await page.screenshot({ path: join(SHOTS, `${label}-5-conquer-dice.png`) });

        // AI turn
        await tapButton(game, vp, 'battle_stop');
        await sleep(80);
        m = game.mark();
        await tapButton(game, vp, 'next_phase');
        await game.next(e => e.ev === 'ai_turn_start', 'AI turn start', 5000, m);
        await sleep(220);
        await page.screenshot({ path: join(SHOTS, `${label}-6-ai-turn.png`) });

        // Fast-forward to Match Won (seed=1 vs 1 Easy AI wins by Domination!)
        m = game.mark();
        await page.evaluate(() => {
          window.__saaristo_debug.setFastAi(true);
          window.__saaristo_debug.setAutoplay(true);
        });
        await game.next(e => e.ev === 'state' && e.screen === 'result', 'Match won', 15000, m);
        await sleep(200);
        await page.screenshot({ path: join(SHOTS, `${label}-7-won.png`) });

        game.assertClean();
        await context.close();
      }

      // Match Lost shot
      {
        const { context, page, game } = await newGame(browser, vp, scheme, `${label}-loss`);
        await page.goto(`${base}/?debug=1&seed=42&ais=3&difficulty=normal&passive_human=1&fast_ai=1`);
        await game.waitFor(e => e.ev === 'state' && e.screen === 'title', 'title');
        const m = game.mark();
        await tapButton(game, vp, 'start');
        await game.next(e => e.ev === 'state' && e.screen === 'result', 'Match lost', 15000, m);
        await sleep(200);
        await page.screenshot({ path: join(SHOTS, `${label}-8-lost.png`) });
        game.assertClean();
        await context.close();
      }

      console.log(`  shots ok: ${label} (8 screenshots)`);
    }
  }
  console.log('shots suite PASSED');
}

// ------------------------------------------------------------------ main

let localSrv = null;
let browser = null;
try {
  let base = EXPLICIT_BASE ? EXPLICIT_BASE.replace(/\/$/, '') : null;
  if (!base) {
    localSrv = await startLocalServer();
    base = localSrv.url;
    console.log(`Serving site/ locally at ${base}`);
  } else {
    console.log(`Running e2e against BASE_URL=${base}`);
  }

  browser = await launch();

  if (MODE === 'all' || MODE === 'a11y') await a11ySuite(browser, base);
  if (MODE === 'all' || MODE === 'session') await sessionSuite(browser, base);
  if (MODE === 'all' || MODE === 'shots') await shotsSuite(browser, base);

  console.log(`ALL REQUESTED SUITES (${MODE}) PASSED CLEANLY!`);
} finally {
  if (browser) await browser.close();
  if (localSrv) localSrv.server.close();
}
