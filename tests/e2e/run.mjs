// Saaristo v0.2.2 end-to-end Playwright suite.
//
//   node run.mjs [all|a11y|session|setup|resume|readability|qa|shots]
//   BASE_URL=https://knybbe.github.io/saaristo node run.mjs
//
// If BASE_URL is not set, automatically serves ../../site on a free local port
// and shuts it down cleanly afterwards. Fails on any console, WebGL, or page error.

import { chromium } from 'playwright';
import AxeBuilder from '@axe-core/playwright';
import { createServer } from 'node:http';
import { copyFileSync, existsSync, mkdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const SITE_DIR = resolve(HERE, '../../site');
const SHOTS = join(HERE, 'shots');
const REVIEW_SHOTS = resolve(HERE, '../../shots-022-agy');
mkdirSync(SHOTS, { recursive: true });
mkdirSync(REVIEW_SHOTS, { recursive: true });

const VALID_MODES = ['shots', 'session', 'a11y', 'setup', 'resume', 'readability', 'qa', 'all'];
const EXPLICIT_BASE = process.env.BASE_URL || process.argv.find(a => a.startsWith('http'));
const MODE = process.argv.find(a => VALID_MODES.includes(a)) || 'all';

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

const pollTick = () => new Promise(r => setTimeout(r, 25));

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
    this.state = null;
    this.snapshot = null;
    this.aiTurnActive = false;
    this.seq = 0;
    this.needUiAfterSeq = 0;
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
      ev._seq = ++this.seq;
      if (ev.ev === 'ui') {
        this.ui = ev;
      } else {
        if (ev.ev === 'state') {
          this.state = ev;
          this.needUiAfterSeq = ev._seq;
          if (ev.screen !== 'game') this.aiTurnActive = false;
        } else if (ev.ev === 'snapshot') {
          const prev = this.snapshot;
          if (!prev || prev.round !== ev.round || prev.current !== ev.current || prev.phase !== ev.phase) {
            this.needUiAfterSeq = ev._seq;
          }
          this.snapshot = ev;
          if (ev.current === 0) this.aiTurnActive = false;
        } else if (ev.ev === 'ai_turn_start') {
          this.aiTurnActive = true;
          this.needUiAfterSeq = ev._seq;
        } else if (ev.ev === 'battle' && ev.attacker === 0) {
          this.needUiAfterSeq = ev._seq;
        }
        this.events.push(ev);
      }
    });
    page.on('pageerror', e => this.errors.push(`pageerror: ${e.message}`));
    page.on('requestfailed', r => {
      if (r.failure()?.errorText === 'net::ERR_ABORTED') return;
      this.errors.push(`requestfailed: ${r.url()} ${r.failure()?.errorText}`);
    });
  }

  resetTelemetry() {
    this.events = [];
    this.ui = null;
    this.state = null;
    this.snapshot = null;
    this.aiTurnActive = false;
    this.needUiAfterSeq = 0;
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
      await pollTick();
    }
    throw new Error(`[${this.label}] timed out waiting for ${what} (last snapshot: ${JSON.stringify(this.snapshot?.phase)} R${this.snapshot?.round})`);
  }

  async next(pred, what, timeout = 25000, start = this.events.length) {
    return this.waitFor(pred, what, timeout, start);
  }

  uiSynced() {
    const u = this.ui;
    if (!u || u._seq < this.needUiAfterSeq) return false;
    if (this.state && u.screen !== this.state.screen) return false;
    if (u.screen === 'game' && this.snapshot && this.snapshot.winner === null) {
      if (this.aiTurnActive || this.snapshot.current !== 0) {
        if (u.turn !== 'ai') return false;
      } else if (u.turn !== 'human' || u.round !== this.snapshot.round || u.phase !== this.snapshot.phase) {
        return false;
      }
    }
    return true;
  }

  async waitForUi(pred, what, timeout = 15000) {
    const t0 = Date.now();
    while (Date.now() - t0 < timeout) {
      this.assertClean();
      if (this.uiSynced() && pred(this.ui)) return this.ui;
      await pollTick();
    }
    const ids = (this.ui?.buttons || []).map(b => `${b.id}${b.enabled === false ? '(off)' : ''}`).join(', ');
    throw new Error(
      `[${this.label}] timed out waiting for UI ${what} (synced=${this.uiSynced()}, screen=${this.ui?.screen}, phase=${this.ui?.phase}, battle=${this.ui?.battle}, selected=${this.ui?.selected}, buttons=[${ids}])`,
    );
  }

  async frames(n = 2) {
    await this.page.evaluate(async count => {
      for (let i = 0; i < count; i++) {
        await new Promise(r => requestAnimationFrame(r));
      }
    }, n);
    this.assertClean();
  }

  async waitAnimWindow(minMs = 400, minFrames = 6) {
    await this.page.evaluate(
      async ([ms, frames]) => {
        const t0 = performance.now();
        let count = 0;
        while (count < frames || performance.now() - t0 < ms) {
          await new Promise(r => requestAnimationFrame(r));
          count++;
        }
      },
      [minMs, minFrames],
    );
    this.assertClean();
  }

  async waitReady(timeout = 25000) {
    await this.waitFor(e => e.ev === 'state' && e.screen === 'title', 'title state', timeout);
    await this.waitForUi(u => u.buttons.length > 0, 'initial UI buttons', timeout);
    await this.page.waitForFunction(
      () => {
        const load = document.getElementById('load');
        const btns = document.querySelectorAll('#a11y-controls button');
        return (!load || load.style.display === 'none') && btns.length > 0;
      },
      null,
      { timeout },
    );
    await this.frames(1);
  }

  async button(id, timeout = 10000) {
    const t0 = Date.now();
    while (Date.now() - t0 < timeout) {
      this.assertClean();
      if (this.uiSynced()) {
        const b = this.ui.buttons.find(x => x.id === id && x.enabled !== false);
        if (b) return { x: b.x + b.w / 2, y: b.y + b.h / 2, w: b.w, h: b.h, raw: b };
      }
      await pollTick();
    }
    const ids = (this.ui?.buttons || []).map(b => `${b.id}${b.enabled === false ? '(off)' : ''}`).join(', ');
    throw new Error(
      `[${this.label}] button "${id}" not shown/enabled (synced=${this.uiSynced()}, phase=${this.ui?.phase}, available: [${ids}])`,
    );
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
  let releaseWasm = () => {};
  if (opts.holdWasm) {
    const gate = new Promise(r => {
      releaseWasm = r;
    });
    await page.route('**/*.wasm', async route => {
      await gate;
      await route.continue();
    });
  }
  return { context, page, game, releaseWasm };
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

async function closeBattle(game, vp) {
  await game.waitForUi(
    u =>
      u.battle === 'rolling' ||
      u.battle === 'settled' ||
      u.move_in === true ||
      u.buttons.some(b => b.id === 'battle_stop' || b.id === 'move_confirm') ||
      (u.battle === null && !u.move_in && u.buttons.some(b => b.id === 'next_phase' && b.enabled !== false)),
    'battle dock active or closed',
  );
  for (let attempt = 0; attempt < 8; attempt++) {
    const btns = game.ui?.buttons || [];
    const stillOpen =
      game.ui?.battle != null ||
      game.ui?.move_in === true ||
      btns.some(b => b.id === 'battle_stop' || b.id === 'attack_again' || b.id === 'move_confirm');
    const hasNext = btns.some(b => b.id === 'next_phase' && b.enabled !== false);
    if (!stillOpen && hasNext) return;
    if (btns.some(b => b.id === 'battle_stop' && b.enabled !== false)) {
      await tapButton(game, vp, 'battle_stop');
    } else if (btns.some(b => b.id === 'move_confirm' && b.enabled !== false)) {
      await tapButton(game, vp, 'move_confirm');
    }
    const waitStart = Date.now();
    let prevBattle = game.ui?.battle;
    let prevMoveIn = game.ui?.move_in;
    while (Date.now() - waitStart < 320) {
      await game.frames(1);
      const cur = game.ui?.buttons || [];
      const openNow =
        game.ui?.battle != null ||
        game.ui?.move_in === true ||
        cur.some(b => b.id === 'battle_stop' || b.id === 'attack_again' || b.id === 'move_confirm');
      if (!openNow && cur.some(b => b.id === 'next_phase' && b.enabled !== false)) {
        return;
      }
      if ((prevBattle === 'rolling' && game.ui?.battle === 'settled') || (prevMoveIn && !game.ui?.move_in)) {
        await game.frames(1);
        break;
      }
      prevBattle = game.ui?.battle;
      prevMoveIn = game.ui?.move_in;
    }
  }
  await game.waitForUi(
    u =>
      u.battle === null &&
      !u.move_in &&
      !u.buttons.some(b => b.id === 'battle_stop' || b.id === 'attack_again' || b.id === 'move_confirm') &&
      u.buttons.some(b => b.id === 'next_phase' && b.enabled !== false),
    'battle closed and next_phase shown',
  );
}

// ------------------------------------------------------------------ image & geometry helpers

async function pixelDiff(page, a, b, threshold = 36) {
  return page.evaluate(
    async ([a64, b64, thresh]) => {
      const load = async s => createImageBitmap(await (await fetch('data:image/png;base64,' + s)).blob());
      const [ia, ib] = await Promise.all([load(a64), load(b64)]);
      const data = img => {
        const c = new OffscreenCanvas(img.width, img.height);
        const x = c.getContext('2d');
        x.drawImage(img, 0, 0);
        return x.getImageData(0, 0, img.width, img.height).data;
      };
      const da = data(ia),
        db = data(ib);
      const len = Math.min(da.length, db.length);
      let n = 0;
      for (let i = 0; i < len; i += 4) {
        const d = Math.max(
          Math.abs(da[i] - db[i]),
          Math.abs(da[i + 1] - db[i + 1]),
          Math.abs(da[i + 2] - db[i + 2]),
        );
        if (d > thresh) n++;
      }
      const total = len / 4;
      return { n, total, ratio: total ? n / total : 0 };
    },
    [a.toString('base64'), b.toString('base64'), threshold],
  );
}

async function pngLuminanceStdDev(page, pngBuf) {
  return page.evaluate(async b64 => {
    const img = await createImageBitmap(await (await fetch('data:image/png;base64,' + b64)).blob());
    const c = new OffscreenCanvas(img.width, img.height);
    const x = c.getContext('2d');
    x.drawImage(img, 0, 0);
    const d = x.getImageData(0, 0, img.width, img.height).data;
    const step = 16; // sample every 4th pixel
    let count = 0;
    let sum = 0;
    let sum2 = 0;
    for (let i = 0; i < d.length; i += step) {
      const lum = 0.2126 * d[i] + 0.7152 * d[i + 1] + 0.0722 * d[i + 2];
      count++;
      sum += lum;
      sum2 += lum * lum;
    }
    const mean = sum / Math.max(1, count);
    const variance = Math.max(0, sum2 / Math.max(1, count) - mean * mean);
    return Math.sqrt(variance);
  }, pngBuf.toString('base64'));
}

async function samplePngPixelCss(page, pngBuf, cssX, cssY, vpWidth) {
  return page.evaluate(
    async ([b64, cx, cy, vw]) => {
      const img = await createImageBitmap(await (await fetch('data:image/png;base64,' + b64)).blob());
      const scale = img.width / vw;
      const px = Math.min(img.width - 1, Math.max(0, Math.round(cx * scale)));
      const py = Math.min(img.height - 1, Math.max(0, Math.round(cy * scale)));
      const c = new OffscreenCanvas(img.width, img.height);
      const x = c.getContext('2d');
      x.drawImage(img, 0, 0);
      const p = x.getImageData(px, py, 1, 1).data;
      return [p[0], p[1], p[2]];
    },
    [pngBuf.toString('base64'), cssX, cssY, vpWidth],
  );
}

function rectsIntersect(a, b) {
  return a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
}

function rectInside(inner, outer, tol = 1) {
  return (
    inner.x >= outer.x - tol &&
    inner.y >= outer.y - tol &&
    inner.x + inner.w <= outer.x + outer.w + tol &&
    inner.y + inner.h <= outer.y + outer.h + tol
  );
}

function assertSnapshotLabelsClean(snap, wantIslands, label) {
  if (!snap || !Array.isArray(snap.badges) || !Array.isArray(snap.labels)) {
    throw new Error(`[${label}] missing snapshot badges/labels`);
  }
  if (snap.badges.length !== wantIslands) {
    throw new Error(`[${label}] expected ${wantIslands} badges, got ${snap.badges.length}`);
  }
  const shown = snap.labels.filter(l => l.mode !== 'Hidden');
  for (const b of snap.badges) {
    if (!rectInside(b, snap.map_rect)) {
      throw new Error(`[${label}] badge ${b.id} outside map_rect: ${JSON.stringify(b)} vs ${JSON.stringify(snap.map_rect)}`);
    }
    if (rectsIntersect(b, snap.top_rect) || rectsIntersect(b, snap.dock_rect)) {
      throw new Error(`[${label}] badge ${b.id} intersects top/dock`);
    }
  }
  for (let i = 0; i < snap.badges.length; i++) {
    for (let j = i + 1; j < snap.badges.length; j++) {
      if (rectsIntersect(snap.badges[i], snap.badges[j])) {
        throw new Error(`[${label}] badges ${snap.badges[i].id} and ${snap.badges[j].id} overlap`);
      }
    }
  }
  for (const l of shown) {
    if (!rectInside(l, snap.map_rect)) {
      throw new Error(`[${label}] label ${l.id} outside map_rect: ${JSON.stringify(l)}`);
    }
    if (rectsIntersect(l, snap.top_rect) || rectsIntersect(l, snap.dock_rect)) {
      throw new Error(`[${label}] label ${l.id} intersects top/dock`);
    }
    for (const b of snap.badges) {
      if (rectsIntersect(l, b)) {
        throw new Error(`[${label}] label ${l.id} overlaps badge ${b.id}`);
      }
    }
  }
  for (let i = 0; i < shown.length; i++) {
    for (let j = i + 1; j < shown.length; j++) {
      if (rectsIntersect(shown[i], shown[j])) {
        throw new Error(`[${label}] labels ${shown[i].id} and ${shown[j].id} overlap`);
      }
    }
  }
  if (Array.isArray(snap.popups)) {
    for (let i = 0; i < snap.popups.length; i++) {
      const p = snap.popups[i];
      if (!rectInside(p, snap.map_rect)) {
        throw new Error(`[${label}] popup ${i} (island ${p.island}) outside map_rect: ${JSON.stringify(p)} vs ${JSON.stringify(snap.map_rect)}`);
      }
      if (rectsIntersect(p, snap.top_rect) || rectsIntersect(p, snap.dock_rect)) {
        throw new Error(`[${label}] popup ${i} (island ${p.island}) intersects top/dock`);
      }
      for (const b of snap.badges) {
        if (rectsIntersect(p, b)) {
          throw new Error(`[${label}] popup ${i} (island ${p.island}) overlaps badge ${b.id}`);
        }
      }
      for (const l of shown) {
        if (rectsIntersect(p, l)) {
          const islName = snap.islands?.find(isl => isl.id === l.id)?.name || l.id;
          throw new Error(`[${label}] popup ${i} (island ${p.island}) overlaps label ${islName} (${JSON.stringify(p)} vs ${JSON.stringify(l)})`);
        }
      }
      for (let j = i + 1; j < snap.popups.length; j++) {
        if (rectsIntersect(p, snap.popups[j])) {
          throw new Error(`[${label}] popups ${i} and ${j} overlap`);
        }
      }
    }
  }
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

async function checkFocusRing(game, wantId, shot) {
  const page = game.page;
  await page.evaluate(() => document.getElementById('glcanvas').focus());
  await game.frames(2);

  let ev = null;
  for (let i = 0; i < 42 && !ev; i++) {
    const m = game.mark();
    await page.keyboard.press('Tab');
    const activeId = await page.evaluate(() => document.activeElement?.dataset?.id || '');
    if (activeId === wantId) {
      ev = await game.next(e => e.ev === 'focus' && e.id === wantId, `focus ${wantId}`, 5000, m);
    }
  }
  if (!ev) throw new Error(`[${game.label}] could not Tab to hidden control "${wantId}"`);
  await game.frames(2);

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
  await game.frames(2);
  const plainPng = await page.screenshot({ clip });

  const diff = await pixelDiff(page, focusedPng, plainPng, 50);
  if (diff.n < 120) {
    throw new Error(`[${game.label}] focus ring on "${wantId}" not visible enough (${diff.n} px changed)`);
  }
  console.log(`  focus ring ok: ${wantId} (${diff.n}/${diff.total} px changed, ${shot})`);
}

async function a11ySuite(browser, base) {
  const vp = VIEWPORTS[4]; // 1440x900

  for (const scheme of ['light', 'dark']) {
    const { context, page, game, releaseWasm } = await newGame(browser, vp, scheme, `axe-${scheme}`, { holdWasm: true });
    await page.goto(`${base}/?debug=1`);
    await page.locator('#load #msg').waitFor({ state: 'visible', timeout: 10000 });
    await assertAxeClean(page, `loading-${scheme}`);
    releaseWasm();
    await game.waitReady();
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

  const { context, page, game } = await newGame(browser, vp, 'dark', 'a11y-controls');
  await page.goto(`${base}/?debug=1&seed=101`);
  await game.waitReady();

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

  await page.evaluate(() => document.querySelector('#a11y-controls button[data-id="ais_1"]').click());
  await game.waitFor(e => e.ev === 'state' && e.ais === 1, 'ais=1');
  await page.waitForFunction(
    () =>
      document.querySelector('#a11y-controls button[data-id="ais_1"]')?.getAttribute('aria-pressed') === 'true' &&
      document.querySelector('#a11y-controls button[data-id="ais_2"]')?.getAttribute('aria-pressed') === 'false',
    null,
    { timeout: 5000 },
  );

  await page.evaluate(() => document.querySelector('#a11y-controls button[data-id="mute"]').click());
  await page.waitForFunction(
    () =>
      document.querySelector('#a11y-controls button[data-id="mute"]')?.getAttribute('aria-pressed') === 'true' &&
      (document.getElementById('live')?.textContent || '').toLowerCase().includes('muted'),
    null,
    { timeout: 5000 },
  );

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
  {
    const vp = VIEWPORTS[0]; // 412x915 touch
    const { context, page, game } = await newGame(browser, vp, 'dark', 'session-touch');
    await page.goto(`${base}/?debug=1&seed=101&ais=2`);
    await game.waitReady();

    let m = game.mark();
    await tapButton(game, vp, 'start');
    let snap = await game.next(e => e.ev === 'snapshot' && e.round === 1 && e.phase === 'Produce', 'R1 Produce', 10000, m);
    if (snap.goods[0] !== 2 || snap.goods[1] !== 3 || snap.goods[2] !== 1) {
      throw new Error(`unexpected Turn 1 production goods: ${JSON.stringify(snap.goods)}`);
    }

    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    snap = await game.next(e => e.ev === 'snapshot' && e.phase === 'Trade', 'R1 Trade', 10000, m);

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

    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Conquer', 'R1 Conquer', 10000, m);

    await tapButton(game, vp, 'island_8');
    await game.waitForUi(u => u.selected === 8, 'Berghamn selected');
    m = game.mark();
    await tapButton(game, vp, 'raise_unit');
    snap = await game.next(e => e.ev === 'snapshot' && e.islands[8].units === 5, 'raised unit on Berghamn', 10000, m);

    m = game.mark();
    await tapButton(game, vp, 'island_4');
    const battleEv = await game.next(e => e.ev === 'battle' && e.from === 8 && e.to === 4, 'battle dice event', 10000, m);
    if (battleEv.att_dice.length !== 3 || battleEv.def_dice.length < 1) {
      throw new Error(`unexpected dice counts: ${JSON.stringify(battleEv)}`);
    }
    await closeBattle(game, vp);

    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    const ai1End = await game.next(e => e.ev === 'ai_turn_end' && e.player === 1, 'AI 1 end', 10000, m);
    const ai2End = await game.next(e => e.ev === 'ai_turn_end' && e.player === 2, 'AI 2 end', 10000, m);
    console.log(`  AI normal durations: seat1=${ai1End.elapsed_ms}ms, seat2=${ai2End.elapsed_ms}ms`);
    if (ai1End.elapsed_ms >= 2000 || ai2End.elapsed_ms >= 2000) {
      throw new Error(`AI turn took >= 2s! seat1=${ai1End.elapsed_ms}ms, seat2=${ai2End.elapsed_ms}ms`);
    }
    await game.next(e => e.ev === 'snapshot' && e.round === 2 && e.current === 0, 'R2 Human start', 10000, m);

    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Trade', 'R2 Trade', 5000, m);
    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Conquer', 'R2 Conquer', 5000, m);
    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'ai_turn_start' && e.player === 1, 'R2 AI 1 start', 5000, m);
    const skipBtn = await game.button('skip_ai');
    const skipT0 = Date.now();
    await press(game.page, vp, skipBtn.x, skipBtn.y);
    await game.next(e => e.ev === 'snapshot' && e.round === 3 && e.current === 0, 'R3 Human after Skip AI', 5000, m);
    const skipElapsed = Date.now() - skipT0;
    const skippedEv = game.events.slice(m).find(e => e.ev === 'ai_turn_end' && e.skipped === true);
    if (!skippedEv || skipElapsed > 1200) {
      throw new Error(`Skip AI did not finish immediately (elapsed=${skipElapsed}ms, ev=${JSON.stringify(skippedEv)})`);
    }
    console.log(`  Skip AI ok (${skipElapsed}ms to finish remaining AI seats)`);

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

  // Forced Win (Domination via Easy AI & seed=2)
  {
    const vp = VIEWPORTS[0];
    const { context, page, game } = await newGame(browser, vp, 'light', 'forced-win');
    await page.goto(`${base}/?debug=1&seed=2&ais=1&difficulty=easy&autoplay=1&fast_ai=1`);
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

  // Forced Loss (Passive human vs 3 Normal AIs, seed=42)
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

  // Desktop mouse + keyboard smoke (1440x900)
  {
    const vp = VIEWPORTS[4];
    const { context, page, game } = await newGame(browser, vp, 'dark', 'desktop-kb-mouse');
    await page.goto(`${base}/?debug=1&seed=77&ais=2`);
    await game.waitFor(e => e.ev === 'state' && e.screen === 'title', 'title');
    await tapButton(game, vp, 'start');
    await game.waitFor(e => e.ev === 'snapshot' && e.phase === 'Produce', 'Produce');

    let m = game.mark();
    await page.keyboard.press('h');
    await game.next(e => e.ev === 'state' && e.screen === 'help', 'help open via H', 5000, m);
    m = game.mark();
    await page.keyboard.press('Escape');
    await game.next(e => e.ev === 'state' && e.screen === 'game', 'help closed via Esc', 5000, m);

    m = game.mark();
    await page.keyboard.press('n');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Trade', 'Trade via N', 5000, m);
    await tapButton(game, vp, 'buy_2');
    m = game.mark();
    await page.keyboard.press('n');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Conquer', 'Conquer via N', 5000, m);

    await page.keyboard.press('Enter');
    await game.waitForUi(u => u.selected === 8, 'Berghamn selected via Enter');
    m = game.mark();
    await page.keyboard.press('r');
    await game.next(e => e.ev === 'snapshot' && e.islands[8].units === 5, 'Raise via R', 5000, m);
    await page.keyboard.press('ArrowUp');
    m = game.mark();
    await page.keyboard.press('Enter');
    await game.next(e => e.ev === 'battle' && e.from === 8 && e.to === 4, 'Attack via ArrowUp+Enter', 5000, m);

    await game.waitForUi(u => u.battle === 'rolling' || u.battle === 'settled', 'battle active');
    if (game.ui?.battle === 'rolling') {
      const stopBtn = await game.button('battle_stop');
      await press(page, vp, stopBtn.x, 120);
      await game.waitForUi(u => u.battle === 'settled', 'battle settled after dock click');
    }
    await closeBattle(game, vp);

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

// ------------------------------------------------------------------ setup (E-S1..E-S5)

async function setupSuite(browser, base) {
  const vp = VIEWPORTS[0]; // 412x915 touch, light
  const { context, page, game } = await newGame(browser, vp, 'light', 'setup');
  await page.goto(`${base}/?debug=1&reduced_motion=1`);
  await game.waitReady();

  // Clear storage at suite start
  await page.evaluate(() => localStorage.clear());
  game.resetTelemetry();
  await page.reload();
  await game.waitReady();

  // E-S5: Version badge & telemetry version
  const badgeText = await page.evaluate(() => document.querySelector('#load .badge, .badge')?.textContent || '');
  if (!badgeText.includes('v0.2.2') || game.ui?.version !== '0.2.2') {
    throw new Error(`E-S5 version mismatch: badge="${badgeText}", ui.version="${game.ui?.version}"`);
  }
  console.log(`  E-S5 ok: badge="${badgeText.trim()}", ui.version=${game.ui.version}`);

  // Verify Helsinki rename & Porvoo/Pettu a11y labels + 7-map setup button geometry
  const mapA11y = await page.evaluate(() =>
    Object.fromEntries(
      [...document.querySelectorAll('#a11y-controls button')]
        .filter(b => (b.dataset.id || '').startsWith('map_'))
        .map(b => [b.dataset.id, b.textContent.trim()]),
    ),
  );
  if (
    mapA11y.map_helsinki !== 'Helsinki (14 islands)' ||
    mapA11y.map_porvoo !== 'Porvoo (16 islands)' ||
    mapA11y.map_pettu !== 'Pettu (16 islands)'
  ) {
    throw new Error(`Setup map a11y labels mismatch: ${JSON.stringify(mapA11y)}`);
  }
  if ((game.ui?.btn_labels?.map_helsinki || '').includes('Porvoo')) {
    throw new Error(`Helsinki setup chip still mentions Porvoo: ${game.ui?.btn_labels?.map_helsinki}`);
  }

  // E-S1: Difficulty toggles + reload persistence
  const diffs = [
    ['diff_0', 'easy'],
    ['diff_1', 'normal'],
    ['diff_2', 'hard'],
    ['diff_3', 'expert'],
  ];
  for (const [id, key] of diffs) {
    const m = game.mark();
    await page.evaluate(bid => document.querySelector(`#a11y-controls button[data-id="${bid}"]`).click(), id);
    await game.next(e => e.ev === 'state' && e.difficulty === key, `diff ${key}`, 5000, m);
    await page.waitForFunction(
      ([want, all]) =>
        all.every(
          bid =>
            document.querySelector(`#a11y-controls button[data-id="${bid}"]`)?.getAttribute('aria-pressed') ===
            (bid === want ? 'true' : 'false'),
        ),
      [id, diffs.map(d => d[0])],
      { timeout: 5000 },
    );

    game.resetTelemetry();
    await page.reload();
    await game.waitReady();
    if (game.state?.difficulty !== key) {
      throw new Error(`E-S1 difficulty ${key} did not persist across reload: ${JSON.stringify(game.state)}`);
    }
    const pressedAfter = await page.evaluate(
      bid => document.querySelector(`#a11y-controls button[data-id="${bid}"]`)?.getAttribute('aria-pressed'),
      id,
    );
    if (pressedAfter !== 'true') {
      throw new Error(`E-S1 ${id} not pressed after reload: ${pressedAfter}`);
    }
  }
  console.log('  E-S1 ok: all 4 difficulties toggle and persist');

  // E-S2 & E-S4: Map selection, reload persistence, title preview difference, and island/domination counts
  const maps = [
    ['map_turku', 'turku', 16, 12],
    ['map_aland', 'aland', 18, 13],
    ['map_helsinki', 'helsinki', 14, 10],
    ['map_kvarken', 'kvarken', 20, 14],
    ['map_porvoo', 'porvoo', 16, 12],
    ['map_pettu', 'pettu', 16, 12],
    ['map_random', 'random', null, null],
  ];
  const fixedTitleShots = [];

  // Assert all 7 map chips fit without overlapping or clipping on both 412x915 and 360x780
  for (const checkVp of [VIEWPORTS[1], VIEWPORTS[0]]) {
    await page.setViewportSize({ width: checkVp.width, height: checkVp.height });
    await game.frames(3);
    const mapBtns = maps.map(([id]) => game.ui?.buttons?.find(b => b.id === id));
    if (mapBtns.some(b => !b)) {
      throw new Error(`Missing map chip button on ${checkVp.name}: ${JSON.stringify(game.ui?.buttons)}`);
    }
    for (const b of mapBtns) {
      if (b.w < 44 || b.h < 44) {
        throw new Error(`Map chip ${b.id} smaller than 44px on ${checkVp.name}: ${b.w}x${b.h}`);
      }
      if (!rectInside(b, { x: 0, y: 0, w: checkVp.width, h: checkVp.height }, 0)) {
        throw new Error(`Map chip ${b.id} clipped outside ${checkVp.name}: ${JSON.stringify(b)}`);
      }
    }
    for (let i = 0; i < mapBtns.length; i++) {
      for (let j = i + 1; j < mapBtns.length; j++) {
        if (rectsIntersect(mapBtns[i], mapBtns[j])) {
          throw new Error(`Map chips ${mapBtns[i].id} and ${mapBtns[j].id} overlap on ${checkVp.name}`);
        }
      }
    }
  }

  for (const [id, key, wantN, wantDom] of maps) {
    const m = game.mark();
    await page.evaluate(bid => document.querySelector(`#a11y-controls button[data-id="${bid}"]`).click(), id);
    await game.next(e => e.ev === 'state' && e.map === key, `map ${key}`, 5000, m);
    await page.waitForFunction(
      bid => document.querySelector(`#a11y-controls button[data-id="${bid}"]`)?.getAttribute('aria-pressed') === 'true',
      id,
      { timeout: 5000 },
    );
    await game.frames(2);
    if (wantN !== null) {
      fixedTitleShots.push({ key, png: await page.screenshot() });
    }

    // Reload -> persisted
    game.resetTelemetry();
    await page.reload();
    await game.waitReady();
    if (game.state?.map !== key) {
      throw new Error(`E-S2 map ${key} did not persist across reload: ${JSON.stringify(game.state)}`);
    }
    const mapPressedAfter = await page.evaluate(
      bid => document.querySelector(`#a11y-controls button[data-id="${bid}"]`)?.getAttribute('aria-pressed'),
      id,
    );
    if (mapPressedAfter !== 'true') {
      throw new Error(`E-S2 ${id} not aria-pressed after reload: ${mapPressedAfter}`);
    }

    // Start -> verify snapshot island count & domination target
    const ms = game.mark();
    await tapButton(game, vp, 'start');
    const snap = await game.next(e => e.ev === 'snapshot' && e.phase === 'Produce', `start ${key}`, 10000, ms);
    const n = snap.islands.length;
    const expectedDom = Math.ceil(0.7 * n);
    if (wantN !== null && (n !== wantN || game.state?.dom_target !== wantDom)) {
      throw new Error(`E-S2 ${key} expected n=${wantN}/dom=${wantDom}, got n=${n}/dom=${game.state?.dom_target}`);
    }
    if (wantN === null && (n < 12 || n > 22 || game.state?.dom_target !== expectedDom)) {
      throw new Error(`E-S2 random expected n in 12..22 and dom=${expectedDom}, got n=${n}/dom=${game.state?.dom_target}`);
    }

    // Clear autosave and return to Title for next map check so Resume card does not shift layout
    await page.evaluate(() => localStorage.removeItem('saaristo-save-v2'));
    game.resetTelemetry();
    await page.goto(`${base}/?debug=1&reduced_motion=1`);
    await game.waitReady();
  }
  console.log('  E-S2 ok: all 7 maps persist and start with valid island/domination counts');

  // E-S4: Pairwise fixed-map title screenshots differ by > 5%
  for (let i = 0; i < fixedTitleShots.length; i++) {
    for (let j = i + 1; j < fixedTitleShots.length; j++) {
      const d = await pixelDiff(page, fixedTitleShots[i].png, fixedTitleShots[j].png, 18);
      if (d.ratio <= 0.05) {
        throw new Error(
          `E-S4 title screenshots for ${fixedTitleShots[i].key} and ${fixedTitleShots[j].key} differ by only ${(d.ratio * 100).toFixed(2)}% (<= 5%)`,
        );
      }
    }
  }
  console.log('  E-S4 ok: fixed-map title previews/backdrops pairwise differ by > 5%');

  // E-S3: map_reseed changes state.map_seed and title screenshot by > 3%
  if (game.state?.map !== 'random') {
    const mr = game.mark();
    await page.evaluate(() => document.querySelector('#a11y-controls button[data-id="map_random"]').click());
    await game.next(e => e.ev === 'state' && e.map === 'random', 'select random', 5000, mr);
  }
  await game.frames(2);
  const seedBefore = game.state.map_seed;
  const shotBefore = await page.screenshot();

  const mReseed = game.mark();
  await tapButton(game, vp, 'map_reseed');
  await game.next(e => e.ev === 'state' && e.map_seed !== seedBefore, 'map_reseed state', 5000, mReseed);
  await game.frames(2);
  const shotAfter = await page.screenshot();
  const reseedDiff = await pixelDiff(page, shotBefore, shotAfter, 18);
  if (reseedDiff.ratio <= 0.03) {
    throw new Error(`E-S3 map_reseed screenshot changed only ${(reseedDiff.ratio * 100).toFixed(2)}% (<= 3%)`);
  }
  console.log(`  E-S3 ok: seed ${seedBefore} -> ${game.state.map_seed} (${(reseedDiff.ratio * 100).toFixed(1)}% pixels changed)`);

  game.assertClean();
  await context.close();
  console.log('setup suite PASSED');
}

// ------------------------------------------------------------------ resume (E-R1..E-R5)

async function resumeSuite(browser, base) {
  const vp = VIEWPORTS[0]; // 412x915 dark

  // E-R1, E-R2, E-R3
  {
    const { context, page, game } = await newGame(browser, vp, 'dark', 'resume-main');
    await page.goto(`${base}/?debug=1&seed=7&save=1`);
    await game.waitReady();

    // Select Åland + Hard via setup controls
    let m = game.mark();
    await page.evaluate(() => document.querySelector('#a11y-controls button[data-id="map_aland"]').click());
    await game.next(e => e.ev === 'state' && e.map === 'aland', 'aland', 5000, m);
    m = game.mark();
    await page.evaluate(() => document.querySelector('#a11y-controls button[data-id="diff_2"]').click());
    await game.next(e => e.ev === 'state' && e.difficulty === 'hard', 'hard', 5000, m);

    m = game.mark();
    await tapButton(game, vp, 'start');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Produce', 'Produce', 5000, m);

    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Trade', 'Trade', 5000, m);

    m = game.mark();
    await tapButton(game, vp, 'buy_0'); // Buy 1 Tar
    const recorded = await game.next(e => e.ev === 'snapshot' && e.prices[0] === 9, 'bought 1 Tar', 5000, m);

    // Reload -> check Resume button label
    game.resetTelemetry();
    await page.goto(`${base}/?debug=1&save=1`);
    await game.waitReady();

    const resumeLabel = await page.evaluate(
      () => document.querySelector('#a11y-controls button[data-id="resume"]')?.textContent || '',
    );
    if (!resumeLabel.includes('Round 1') || !resumeLabel.includes('Åland') || !resumeLabel.includes('Hard')) {
      throw new Error(`E-R1 bad resume label: "${resumeLabel}"`);
    }
    console.log(`  E-R1 ok: "${resumeLabel}"`);

    // E-R2: Click resume -> verify identical snapshot state
    m = game.mark();
    await tapButton(game, vp, 'resume');
    const resumed = await game.next(e => e.ev === 'snapshot', 'resumed snapshot', 5000, m);
    const sameState =
      resumed.marks === recorded.marks &&
      JSON.stringify(resumed.goods) === JSON.stringify(recorded.goods) &&
      JSON.stringify(resumed.prices) === JSON.stringify(recorded.prices) &&
      resumed.phase === recorded.phase &&
      JSON.stringify(resumed.islands.map(i => [i.owner, i.units])) ===
        JSON.stringify(recorded.islands.map(i => [i.owner, i.units]));
    if (!sameState) {
      throw new Error(`E-R2 resumed snapshot mismatch:\n  want=${JSON.stringify(recorded)}\n  got =${JSON.stringify(resumed)}`);
    }
    console.log('  E-R2 ok: resumed marks, goods, prices, phase, owners and units match');

    // E-R3: Finish match via autoplay -> reload -> no resume button & no saaristo-save-v2
    m = game.mark();
    await page.evaluate(() => {
      window.__saaristo_debug.setFastAi(true);
      window.__saaristo_debug.setAutoplay(true);
    });
    await game.next(e => e.ev === 'state' && e.screen === 'result', 'match finished', 15000, m);
    const saveAfterFinish = await page.evaluate(() => localStorage.getItem('saaristo-save-v2'));
    if (saveAfterFinish !== null) {
      throw new Error(`E-R3 expected saaristo-save-v2 removed, got ${saveAfterFinish}`);
    }

    game.resetTelemetry();
    await page.goto(`${base}/?debug=1`);
    await game.waitReady();
    const hasResume = await page.evaluate(() => !!document.querySelector('#a11y-controls button[data-id="resume"]'));
    if (hasResume) {
      throw new Error('E-R3 resume button still present after finished match');
    }
    console.log('  E-R3 ok: save cleared on match finish');

    // E-R4: Inject corrupt save -> reload -> save_discarded telemetry, no resume, no console errors
    await page.evaluate(() => localStorage.setItem('saaristo-save-v2', 'v2|corrupt|payload|123'));
    game.resetTelemetry();
    await page.reload();
    await game.waitReady();
    const discarded = game.events.find(e => e.ev === 'save_discarded');
    const hasResumeCorrupt = await page.evaluate(
      () => !!document.querySelector('#a11y-controls button[data-id="resume"]'),
    );
    if (!discarded || hasResumeCorrupt) {
      throw new Error(`E-R4 expected save_discarded and no resume, got ev=${JSON.stringify(discarded)}, hasResume=${hasResumeCorrupt}`);
    }
    console.log(`  E-R4 ok: corrupt save discarded (${discarded.why})`);

    game.assertClean();
    await context.close();
  }

  // E-R5: Resume while it's an AI's turn
  {
    const { context, page, game } = await newGame(browser, vp, 'dark', 'resume-ai-turn');
    await page.goto(`${base}/?debug=1&seed=19&ais=2&save=1&fast_ai=1`);
    await game.waitReady();

    let m = game.mark();
    await tapButton(game, vp, 'start');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Produce', 'Produce', 5000, m);
    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Trade', 'Trade', 5000, m);
    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Conquer', 'Conquer', 5000, m);

    m = game.mark();
    await tapButton(game, vp, 'next_phase'); // Ends human turn -> saves at current=1 and starts AI turn
    await game.next(e => e.ev === 'ai_turn_start' && e.player === 1, 'ai_turn_start', 5000, m);

    // Reload immediately during AI turn
    game.resetTelemetry();
    await page.reload();
    await game.waitReady();

    const t0 = Date.now();
    m = game.mark();
    await tapButton(game, vp, 'resume');
    await game.next(e => e.ev === 'ai_turn_end', 'resumed AI turn end', 3000, m);
    await game.next(e => e.ev === 'snapshot' && e.current === 0 && e.round === 2, 'human turn R2', 3000, m);
    const elapsed = Date.now() - t0;
    if (elapsed > 3000) {
      throw new Error(`E-R5 resumed AI turn took ${elapsed}ms (> 3000ms)`);
    }
    console.log(`  E-R5 ok: resumed mid-AI turn and reached R2 human in ${elapsed}ms`);

    game.assertClean();
    await context.close();
  }

  console.log('resume suite PASSED');
}

// ------------------------------------------------------------------ readability & rendering perf (E-T2..E-T4, E-V1..E-V2)

async function readabilitySuite(browser, base) {
  // E-T2 & E-T3: Late-game label/badge non-overlap on Kvarken (20), Porvoo (16), Pettu (16) and Random seed 8 (22) at 360x780 & 412x915 (light & dark)
  for (const vp of [VIEWPORTS[1], VIEWPORTS[0]]) {
    for (const scheme of ['light', 'dark']) {
      for (const [tag, query, wantN] of [
        ['kvarken-20', 'map=kvarken&seed=11&ais=3&ff=8&reduced_motion=1', 20],
        ['porvoo-16', 'map=porvoo&seed=11&ais=3&ff=8&reduced_motion=1', 16],
        ['pettu-16', 'map=pettu&seed=11&ais=3&ff=8&reduced_motion=1', 16],
        ['random-22', 'map=random&mapseed=8&seed=11&ais=3&ff=8&reduced_motion=1', 22],
      ]) {
        const label = `read-${vp.name}-${scheme}-${tag}`;
        const { context, page, game } = await newGame(browser, vp, scheme, label);
        await page.goto(`${base}/?debug=1&${query}`);
        await game.waitReady();
        const m = game.mark();
        await tapButton(game, vp, 'start');
        await game.next(e => e.ev === 'ff_done', 'ff_done', 10000, m);
        await game.waitFor(e => e.ev === 'snapshot', 'late snapshot', 5000, m);
        await game.frames(2);

        if ((game.ui?.min_text_px ?? 0) < 14) {
          throw new Error(`[${label}] min_text_px=${game.ui?.min_text_px} < 14`);
        }
        if (game.snapshot.winner === null) {
          assertSnapshotLabelsClean(game.snapshot, wantN, label);
        }
        game.assertClean();
        await context.close();
      }
    }
  }
  console.log('  E-T2 & E-T3 ok: zero label/badge overlaps on Kvarken, Porvoo, Pettu & 22-island Random at 360x780 and 412x915');

  // E-T4: Battle dock at 360x780: min_text_px >= 14 and dice rect height >= 44
  {
    const vp = VIEWPORTS[1]; // 360x780
    const { context, page, game } = await newGame(browser, vp, 'dark', 'battle-360');
    await page.goto(`${base}/?debug=1&seed=101&reduced_motion=1`);
    await game.waitReady();
    let m = game.mark();
    await tapButton(game, vp, 'start');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Produce', 'Produce', 5000, m);
    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Trade', 'Trade', 5000, m);
    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Conquer', 'Conquer', 5000, m);

    await tapButton(game, vp, 'island_8');
    await game.waitForUi(u => u.selected === 8, 'selected 8');
    m = game.mark();
    await tapButton(game, vp, 'island_4');
    const snap = await game.next(e => e.ev === 'snapshot' && e.battle_rects !== null, 'battle snapshot', 5000, m);
    await game.waitForUi(u => u.battle === 'settled', 'settled');
    await game.frames(2);

    if ((game.ui?.min_text_px ?? 0) < 14) {
      throw new Error(`E-T4 min_text_px=${game.ui?.min_text_px} < 14`);
    }
    const dice = snap.battle_rects?.dice || [];
    if (dice.length < 2 || dice.some(d => d.h < 44 || d.w < 44)) {
      throw new Error(`E-T4 dice rects smaller than 44px: ${JSON.stringify(dice)}`);
    }
    console.log(`  E-T4 ok: 360x780 battle min_text_px=${game.ui.min_text_px}, dice=${dice[0].w}x${dice[0].h}`);
    game.assertClean();
    await context.close();
  }

  // E-V1: Terrain cache stability over 120 frames, rebuilds on theme flip and viewport resize
  {
    const vp = VIEWPORTS[0];
    const { context, page, game } = await newGame(browser, vp, 'dark', 'terrain-cache');
    await page.goto(`${base}/?debug=1&seed=101&reduced_motion=1`);
    await game.waitReady();
    const m = game.mark();
    await tapButton(game, vp, 'start');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Produce', 'Produce', 5000, m);
    await game.frames(3);

    const b0 = game.ui.terrain_builds;
    await game.frames(120);
    const b1 = game.ui.terrain_builds;
    if (b1 !== b0) {
      throw new Error(`E-V1 terrain cache rebuilt unexpectedly over 120 idle frames: ${b0} -> ${b1}`);
    }

    await page.emulateMedia({ colorScheme: 'light' });
    await game.waitForUi(u => u.terrain_builds > b1, 'theme flip terrain rebuild');
    const b2 = game.ui.terrain_builds;
    if (b2 > b1 + 2) {
      throw new Error(`E-V1 theme flip rebuilt too many times: ${b1} -> ${b2}`);
    }

    await page.setViewportSize({ width: 440, height: 900 });
    await game.waitForUi(u => u.terrain_builds > b2, 'resize terrain rebuild');
    const b3 = game.ui.terrain_builds;
    console.log(`  E-V1 ok: builds idle=${b0}->${b1}, themeFlip=${b2}, resize=${b3}`);
    game.assertClean();
    await context.close();
  }

  // E-V2: Renderer-independent wave animation check over a time-based interval:
  // reduced_motion=1 stays static (<= 0.05%), while normal motion animates (> 0.1%, < 35%, and > reduced_motion diff).
  {
    const vp = VIEWPORTS[0];
    let staticRatio = 0;
    for (const reduced of [true, false]) {
      const { context, page, game } = await newGame(browser, vp, 'dark', `waves-${reduced ? 'static' : 'anim'}`);
      await page.goto(`${base}/?debug=1&seed=101${reduced ? '&reduced_motion=1' : ''}`);
      await game.waitReady();
      let m = game.mark();
      await tapButton(game, vp, 'start');
      await game.next(e => e.ev === 'snapshot' && e.phase === 'Produce', 'Produce', 5000, m);
      // Move to Trade so floating Produce popups are cleared, and let the 150ms map-rect ease settle completely before s1
      m = game.mark();
      await tapButton(game, vp, 'next_phase');
      const snap = await game.next(e => e.ev === 'snapshot' && e.phase === 'Trade', 'Trade', 5000, m);
      await game.waitAnimWindow(260, 6);

      const mr = snap.map_rect;
      const clip = { x: mr.x, y: mr.y, width: mr.w, height: mr.h };
      const s1 = await page.screenshot({ clip });
      await game.waitAnimWindow(450, 8);
      const s2 = await page.screenshot({ clip });
      const diff = await pixelDiff(page, s1, s2, 16);

      if (reduced) {
        staticRatio = diff.ratio;
        if (diff.ratio > 0.0005) {
          throw new Error(`E-V2 reduced_motion waves not static: ${(diff.ratio * 100).toFixed(4)}% changed`);
        }
        console.log(`  E-V2 static ok: ${(diff.ratio * 100).toFixed(4)}% changed`);
      } else {
        if (diff.ratio <= 0.001 || diff.ratio >= 0.35 || diff.ratio <= staticRatio + 0.001) {
          throw new Error(
            `E-V2 animated waves out of 0.1%..35% range (or not > static ${(staticRatio * 100).toFixed(4)}%): ${(diff.ratio * 100).toFixed(3)}%`,
          );
        }
        console.log(
          `  E-V2 animated ok: ${(diff.ratio * 100).toFixed(3)}% map pixels animated (vs ${(staticRatio * 100).toFixed(4)}% reduced-motion)`,
        );
      }
      game.assertClean();
      await context.close();
    }
  }

  console.log('readability suite PASSED');
}

// ------------------------------------------------------------------ qa (E-Q1..E-Q10)

async function qaSuite(browser, base) {
  // E-Q1, E-Q2, E-Q3, E-Q4, E-Q7, E-Q8, E-Q10 on phones
  for (const vp of [VIEWPORTS[1], VIEWPORTS[0]]) {
    const { context, page, game } = await newGame(browser, vp, 'dark', `qa-${vp.name}`);
    await page.goto(`${base}/?debug=1&seed=101&ais=2&reduced_motion=1`);
    await game.waitReady();

    // Check Help text contains "How you lose" (part of E-Q6)
    let m = game.mark();
    await tapButton(game, vp, 'help');
    await game.next(e => e.ev === 'state' && e.screen === 'help', 'help open', 5000, m);
    await game.waitForUi(u => u.screen === 'help', 'help UI');
    const helpBody = await page.evaluate(() => document.getElementById('help-text')?.textContent || '');
    if (!helpBody.includes('How you lose')) {
      throw new Error(`E-Q6 help overlay text missing "How you lose": "${helpBody}"`);
    }
    if (!helpBody.includes('Tar') || !helpBody.includes('Fish') || !helpBody.includes('Timber') || /\bT\d+\s+F\d+\s+W\d+\b/.test(helpBody)) {
      throw new Error(`v0.2.2 help overlay missing full resource symbol legend or has letter shortcuts: "${helpBody}"`);
    }
    m = game.mark();
    await tapButton(game, vp, 'close_help');
    await game.next(e => e.ev === 'state' && e.screen === 'title', 'help closed', 5000, m);

    m = game.mark();
    await tapButton(game, vp, 'start');
    let snap = await game.next(e => e.ev === 'snapshot' && e.phase === 'Produce', 'Produce', 5000, m);
    await game.waitForUi(u => u.phase === 'Produce', 'Produce UI');

    // E-Q8: Produce slack <= 24
    if (game.ui.dock_slack_px > 24) {
      throw new Error(`E-Q8 Produce dock_slack_px=${game.ui.dock_slack_px} > 24 on ${vp.name}`);
    }

    // E-Q10: Singular "1 unit" on Utö (island_12, Skerry with 1 neutral or 2 outpost? Wait: seat 0 outpost has 2 units; neutral Skerry island_13 Jurmo has 1 unit!)
    const a11yLabels = await page.evaluate(() =>
      [...document.querySelectorAll('#a11y-controls button')].map(b => ({
        id: b.dataset.id,
        label: b.textContent.trim(),
      })),
    );
    const jurmo = a11yLabels.find(b => b.id === 'island_13');
    if (!jurmo || !/\(\w+, 1 unit\)$/.test(jurmo.label)) {
      throw new Error(`E-Q10 expected singular "(Neutral, 1 unit)" on island_13, got ${JSON.stringify(jurmo)}`);
    }
    const badPlural = a11yLabels.find(b => b.label.includes('1 units'));
    if (badPlural) {
      throw new Error(`E-Q10 found "1 units" in ${JSON.stringify(badPlural)}`);
    }

    // v0.2.2 resource symbols check: no T<n> F<n> W<n> letter shortcuts anywhere in a11y or telemetry, and full names exposed
    const shortcutRe = /\bT\d+\s+F\d+\s+W\d+\b/;
    const badShortcutBtn = a11yLabels.find(b => shortcutRe.test(b.label));
    if (badShortcutBtn || shortcutRe.test(JSON.stringify(snap)) || shortcutRe.test(JSON.stringify(game.ui))) {
      throw new Error(`v0.2.2 found T<n> F<n> W<n> letter shortcut in a11y/telemetry: btn=${JSON.stringify(badShortcutBtn)}`);
    }
    const standingsA11y = a11yLabels.find(b => b.id === 'standings');
    const wantResLbl = `Tar ${snap.goods[0]}, Fish ${snap.goods[1]}, Timber ${snap.goods[2]}`;
    if (
      snap.resources?.Tar !== snap.goods[0] ||
      snap.resources?.Fish !== snap.goods[1] ||
      snap.resources?.Timber !== snap.goods[2] ||
      snap.resources_label !== wantResLbl ||
      game.ui?.hud_resources !== wantResLbl ||
      !standingsA11y?.label.includes(wantResLbl)
    ) {
      throw new Error(
        `v0.2.2 resource names not exposed cleanly: snap.resources_label="${snap.resources_label}", ui.hud_resources="${game.ui?.hud_resources}", standings="${standingsA11y?.label}"`,
      );
    }

    // E-Q1: HUD standings strip & toggle
    if (snap.hud?.strip?.length !== 3 || snap.hud.strip.some(s => typeof s.wealth !== 'number')) {
      throw new Error(`E-Q1 bad hud.strip: ${JSON.stringify(snap.hud)}`);
    }
    m = game.mark();
    await tapButton(game, vp, 'standings');
    snap = await game.next(e => e.ev === 'snapshot' && e.hud.standings_open === true, 'standings open', 5000, m);
    const stPressed = await page.evaluate(
      () => document.querySelector('#a11y-controls button[data-id="standings"]')?.getAttribute('aria-pressed'),
    );
    if (stPressed !== 'true') throw new Error(`E-Q1 standings aria-pressed=${stPressed}`);
    m = game.mark();
    await tapButton(game, vp, 'standings');
    await game.next(e => e.ev === 'snapshot' && e.hud.standings_open === false, 'standings closed', 5000, m);

    // Advance to Trade -> E-Q7 & E-Q8
    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Trade', 'Trade', 5000, m);
    await game.waitForUi(u => u.phase === 'Trade' && u.btn_labels?.buy_0, 'Trade labels');

    if (game.ui.dock_slack_px > 24) {
      throw new Error(`E-Q8 Trade dock_slack_px=${game.ui.dock_slack_px} > 24 on ${vp.name}`);
    }
    const buyLbl = game.ui.btn_labels.buy_0 || '';
    const sellLbl = game.ui.btn_labels.sell_0 || '';
    if (!/^Buy 1 \w+ −\d+ mk$/.test(buyLbl) || !/^Sell 1 \w+ \+\d+ mk$/.test(sellLbl)) {
      throw new Error(`E-Q7 bad trade labels: buy_0="${buyLbl}", sell_0="${sellLbl}"`);
    }

    // Advance to Conquer -> E-Q2, E-Q3, E-Q4, E-Q8
    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Conquer', 'Conquer', 5000, m);
    await game.waitForUi(u => u.phase === 'Conquer', 'Conquer UI');

    if (game.ui.dock_slack_px > 24) {
      throw new Error(`E-Q8 Conquer dock_slack_px=${game.ui.dock_slack_px} > 24 on ${vp.name}`);
    }
    if (game.ui.raise_reason !== 'Select your island') {
      throw new Error(`E-Q2 expected "Select your island", got ${game.ui.raise_reason}`);
    }

    // Select own island_8 (Berghamn, 4 units, adjacent to own Utö 12 and neutral Houtskär 4 & Nötö 9)
    m = game.mark();
    await tapButton(game, vp, 'island_8');
    snap = await game.next(e => e.ev === 'snapshot' && e.lanes_hl.length > 0, 'lanes_hl', 5000, m);

    // E-Q4: Attack (solid) & Move (dashed) lane highlights
    const hasAtk = snap.lanes_hl.some(l => l.kind === 'attack' && l.style === 'solid');
    const hasMov = snap.lanes_hl.some(l => l.kind === 'move' && l.style === 'dashed');
    if (!hasAtk || !hasMov) {
      throw new Error(`E-Q4 expected attack(solid) and move(dashed), got ${JSON.stringify(snap.lanes_hl)}`);
    }

    // Spend initial unit set [2,3,1] -> [1,2,0] so Timber is missing
    m = game.mark();
    await tapButton(game, vp, 'raise_unit');
    await game.next(e => e.ev === 'snapshot' && e.goods[2] === 0, 'spent set', 5000, m);
    await game.waitForUi(u => typeof u.raise_reason === 'string' && u.raise_reason.startsWith('Need '), 'Need reason');

    const raiseA11y = await page.evaluate(() => {
      const b = document.querySelector('#a11y-controls button[data-id="raise_unit"]');
      return {
        ariaDisabled: b?.getAttribute('aria-disabled'),
        disabled: b?.disabled,
        label: b?.textContent || '',
      };
    });
    if (raiseA11y.ariaDisabled !== 'true' || !raiseA11y.label.includes(game.ui.raise_reason)) {
      throw new Error(`E-Q2 bad a11y raise_unit: ${JSON.stringify(raiseA11y)} vs ${game.ui.raise_reason}`);
    }

    // E-Q3: Market in Conquer + buy_missing
    await tapButton(game, vp, 'market');
    await game.waitForUi(u => u.market_open === true && u.buttons.some(b => b.id === 'buy_0'), 'market open');
    const marksBefore = game.snapshot.marks;
    m = game.mark();
    await tapButton(game, vp, 'buy_0'); // Buy 1 Tar in Conquer
    snap = await game.next(e => e.ev === 'snapshot' && e.marks < marksBefore, 'bought in Conquer', 5000, m);
    if (snap.phase !== 'Conquer') {
      throw new Error(`E-Q3 expected phase Conquer, got ${snap.phase}`);
    }
    await tapButton(game, vp, 'market_close');
    await game.waitForUi(u => u.market_open === false, 'market closed');

    // Now buy_missing buys the missing Timber (7 mk <= 10 mk left) and clears raise_reason!
    await tapButton(game, vp, 'buy_missing');
    await game.waitForUi(u => u.raise_reason === null, 'raise_reason cleared after buy_missing');

    console.log(`  E-Q1..Q4, Q7, Q8, Q10 ok on ${vp.name}`);
    game.assertClean();
    await context.close();
  }

  // E-Q5: Viewport meta + CDP touch pinch + tap island while zoomed + zoom_reset + desktop wheel zoom
  {
    const vp = VIEWPORTS[0]; // 412x915 touch
    const { context, page, game } = await newGame(browser, vp, 'dark', 'qa-pinch');
    await page.goto(`${base}/?debug=1&seed=101&reduced_motion=1`);
    await game.waitReady();

    const vpContent = await page.evaluate(
      () => document.querySelector('meta[name="viewport"]')?.getAttribute('content') || '',
    );
    if (vpContent.includes('user-scalable') || vpContent.includes('maximum-scale')) {
      throw new Error(`E-Q5 viewport meta restricts zoom: "${vpContent}"`);
    }

    const m = game.mark();
    await tapButton(game, vp, 'start');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Produce', 'Produce', 5000, m);

    const cdp = await context.newCDPSession(page);
    await cdp.send('Input.dispatchTouchEvent', {
      type: 'touchStart',
      touchPoints: [
        { x: 160, y: 360, radiusX: 5, radiusY: 5, id: 1 },
        { x: 252, y: 360, radiusX: 5, radiusY: 5, id: 2 },
      ],
    });
    for (let step = 1; step <= 5; step++) {
      await cdp.send('Input.dispatchTouchEvent', {
        type: 'touchMove',
        touchPoints: [
          { x: 160 - step * 11, y: 360, radiusX: 5, radiusY: 5, id: 1 },
          { x: 252 + step * 11, y: 360, radiusX: 5, radiusY: 5, id: 2 },
        ],
      });
      await game.frames(1);
    }
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await game.waitForUi(u => u.zoom > 1.2, 'pinch zoom > 1.2');
    console.log(`  E-Q5 pinch zoom ok: zoom=${game.ui.zoom}`);

    // Tap an island while zoomed and verify snapshot/ui selected matches the badge under finger
    // Pick an island whose transformed hit button is comfortably inside map_rect (clear of top-left Fit button)
    const mr = game.snapshot.map_rect;
    const islBtn = game.ui.buttons.find(b => {
      if (!b.id.startsWith('island_')) return false;
      const cx = b.x + b.w / 2;
      const cy = b.y + b.h / 2;
      return cx > mr.x + 70 && cx < mr.x + mr.w - 30 && cy > mr.y + 70 && cy < mr.y + mr.h - 30;
    });
    if (!islBtn) throw new Error('E-Q5 no visible island target found after zoom');
    const wantIslId = Number(islBtn.id.slice('island_'.length));
    const mTap = game.mark();
    await press(page, vp, islBtn.x + islBtn.w / 2, islBtn.y + islBtn.h / 2);
    const zoomSnap = await game.next(e => e.ev === 'snapshot', 'zoomed island tap snapshot', 5000, mTap);
    await game.waitForUi(u => u.selected === wantIslId, `selected island ${wantIslId} while zoomed`);
    const tappedBadge = zoomSnap.badges.find(b => b.id === wantIslId);
    if (!tappedBadge) throw new Error(`E-Q5 missing badge for ${wantIslId}`);

    await tapButton(game, vp, 'zoom_reset');
    await game.waitForUi(u => u.zoom === 1, 'zoom_reset -> 1');
    console.log('  E-Q5 zoomed island tap + zoom_reset ok');

    game.assertClean();
    await context.close();
  }

  // E-Q5 Desktop wheel zoom + E-Q6 Defeat headline/reason
  {
    const vp = VIEWPORTS[4]; // 1440x900
    const { context, page, game } = await newGame(browser, vp, 'dark', 'qa-desktop-wheel');
    await page.goto(`${base}/?debug=1&seed=101&reduced_motion=1`);
    await game.waitReady();
    const m = game.mark();
    await tapButton(game, vp, 'start');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Produce', 'Produce', 5000, m);

    await page.mouse.move(420, 420);
    await page.mouse.wheel(0, -240);
    await game.waitForUi(u => u.zoom > 1, 'desktop mouse wheel zoom > 1');
    console.log(`  E-Q5 desktop wheel zoom ok: zoom=${game.ui.zoom}`);
    game.assertClean();
    await context.close();
  }

  {
    const vp = VIEWPORTS[0];
    const { context, page, game } = await newGame(browser, vp, 'dark', 'qa-defeat-wording');
    await page.goto(`${base}/?debug=1&seed=42&ais=3&difficulty=normal&passive_human=1&fast_ai=1`);
    await game.waitReady();
    const m = game.mark();
    await tapButton(game, vp, 'start');
    await game.next(e => e.ev === 'state' && e.screen === 'result', 'loss result', 15000, m);
    const res = game.snapshot?.result;
    if (!res || res.headline !== 'Defeated' || !/richer|lost your last island|controls \d+ of \d+/.test(res.reason)) {
      throw new Error(`E-Q6 bad defeat result text: ${JSON.stringify(res)}`);
    }
    console.log(`  E-Q6 defeat wording ok: "${res.headline} — ${res.reason}"`);
    game.assertClean();
    await context.close();
  }

  // v0.2.2 E-Q11: Reversible post-conquest troop move-in (stepper, island taps, limit reasons, mid-step save/resume, keyboard & confirm)
  {
    const vp = VIEWPORTS[0]; // 412x915 touch
    const { context, page, game } = await newGame(browser, vp, 'dark', 'qa-move-in');
    await page.goto(`${base}/?debug=1&map=aland&seed=101&save=1&reduced_motion=1`);
    await game.waitReady();

    let m = game.mark();
    await tapButton(game, vp, 'start');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Produce', 'Produce', 5000, m);
    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Trade', 'Trade', 5000, m);
    m = game.mark();
    await tapButton(game, vp, 'next_phase');
    await game.next(e => e.ev === 'snapshot' && e.phase === 'Conquer', 'Conquer', 5000, m);

    // Lemland (island_6, 4 units) conquers Rödhamn (island_17, neutral skerry, cap 4) -> default moved_in = 3, stay = 1
    await tapButton(game, vp, 'island_6');
    await game.waitForUi(u => u.selected === 6, 'selected Lemland');
    m = game.mark();
    await tapButton(game, vp, 'island_17');
    let snap = await game.next(e => e.ev === 'snapshot' && e.pending_move !== null, 'conquest pending_move', 5000, m);
    await game.waitForUi(u => u.battle === 'settled' && u.move_in === true, 'move_in UI active');

    if (
      snap.pending_move.from !== 6 ||
      snap.pending_move.to !== 17 ||
      snap.pending_move.moved_in !== 3 ||
      snap.pending_move.max !== 3 ||
      snap.pending_move.stay !== 1 ||
      snap.pending_move.plus_reason !== 'At least 1 must stay'
    ) {
      throw new Error(`E-Q11 unexpected initial pending_move: ${JSON.stringify(snap.pending_move)}`);
    }
    const incA11yAtMax = await page.evaluate(() => {
      const b = document.querySelector('#a11y-controls button[data-id="move_inc"]');
      return { disabled: b?.disabled, aria: b?.getAttribute('aria-disabled'), label: b?.textContent || '' };
    });
    if (!incA11yAtMax.disabled || incA11yAtMax.aria !== 'true' || !incA11yAtMax.label.includes('At least 1 must stay')) {
      throw new Error(`E-Q11 move_inc not disabled with reason at max: ${JSON.stringify(incA11yAtMax)}`);
    }

    // Decrease twice via move_dec: 3 -> 2 -> 1
    m = game.mark();
    await tapButton(game, vp, 'move_dec');
    snap = await game.next(e => e.ev === 'snapshot' && e.pending_move?.moved_in === 2, 'move_dec -> 2', 5000, m);
    if (snap.islands[17].units !== 2 || snap.islands[6].units !== 2) {
      throw new Error(`E-Q11 island units mismatch at moved_in=2: from=${snap.islands[6].units}, to=${snap.islands[17].units}`);
    }

    m = game.mark();
    await tapButton(game, vp, 'move_dec');
    snap = await game.next(e => e.ev === 'snapshot' && e.pending_move?.moved_in === 1, 'move_dec -> 1', 5000, m);
    await game.waitForUi(u => u.buttons.some(b => b.id === 'move_dec' && b.enabled === false), 'move_dec disabled at 1');
    if (snap.pending_move.minus_reason !== 'At least 1 must move in') {
      throw new Error(`E-Q11 expected minus_reason "At least 1 must move in", got ${JSON.stringify(snap.pending_move)}`);
    }

    // Increase via move_inc (1 -> 2), tap conquered island_17 to add 1 (2 -> 3), tap source island_6 to remove 1 (3 -> 2)
    m = game.mark();
    await tapButton(game, vp, 'move_inc');
    await game.next(e => e.ev === 'snapshot' && e.pending_move?.moved_in === 2, 'move_inc -> 2', 5000, m);

    const toIsl = game.snapshot.islands[17];
    m = game.mark();
    await press(page, vp, toIsl.x, toIsl.y);
    await game.next(e => e.ev === 'snapshot' && e.pending_move?.moved_in === 3, 'tap conquered island -> 3', 5000, m);

    const fromIsl = game.snapshot.islands[6];
    m = game.mark();
    await press(page, vp, fromIsl.x, fromIsl.y);
    snap = await game.next(e => e.ev === 'snapshot' && e.pending_move?.moved_in === 2, 'tap source island -> 2', 5000, m);

    // Reload mid-step and resume -> pending_move restored with moved_in=2!
    game.resetTelemetry();
    await page.goto(`${base}/?debug=1&save=1&reduced_motion=1`);
    await game.waitReady();
    m = game.mark();
    await tapButton(game, vp, 'resume');
    const resumedSnap = await game.next(e => e.ev === 'snapshot', 'resumed mid-move-in', 5000, m);
    await game.waitForUi(u => u.move_in === true && u.buttons.some(b => b.id === 'move_confirm'), 'resumed move_in UI');
    if (
      resumedSnap.pending_move?.from !== 6 ||
      resumedSnap.pending_move?.to !== 17 ||
      resumedSnap.pending_move?.moved_in !== 2 ||
      resumedSnap.islands[17].units !== 2 ||
      resumedSnap.islands[6].units !== 2
    ) {
      throw new Error(`E-Q11 mid-step resume mismatch: ${JSON.stringify(resumedSnap.pending_move)}`);
    }

    // Keyboard adjust (+1 via ArrowRight -> 3, -1 via ArrowLeft -> 2) and confirm via move_confirm button
    m = game.mark();
    await page.keyboard.press('ArrowRight');
    await game.next(e => e.ev === 'snapshot' && e.pending_move?.moved_in === 3, 'ArrowRight -> 3', 5000, m);
    m = game.mark();
    await page.keyboard.press('ArrowLeft');
    await game.next(e => e.ev === 'snapshot' && e.pending_move?.moved_in === 2, 'ArrowLeft -> 2', 5000, m);

    m = game.mark();
    await tapButton(game, vp, 'move_confirm');
    const doneSnap = await game.next(e => e.ev === 'snapshot' && e.pending_move === null, 'move_confirm settled', 5000, m);
    await game.waitForUi(u => u.battle === null && !u.move_in && u.buttons.some(b => b.id === 'next_phase'), 'back to Conquer');
    if (doneSnap.islands[17].owner !== 0 || doneSnap.islands[17].units !== 2 || doneSnap.islands[6].units !== 2) {
      throw new Error(`E-Q11 final units after confirm mismatch: from=${doneSnap.islands[6].units}, to=${doneSnap.islands[17].units}`);
    }
    console.log('  E-Q11 ok: post-conquest troop move-in reversible, limit reasons exposed, mid-step save/resume & confirm verified');

    game.assertClean();
    await context.close();
  }

  console.log('qa suite PASSED');
}

// ------------------------------------------------------------------ shots (145 PNGs + E-T1 + S1..S6)

async function captureVerifiedShot(game, filePath, allMeta, tag) {
  await game.frames(2);
  if ((game.ui?.min_text_px ?? 0) < 14) {
    throw new Error(`E-T1 [${tag}] min_text_px=${game.ui?.min_text_px} < 14`);
  }
  const buf = await game.page.screenshot({ path: filePath });
  const std = await pngLuminanceStdDev(game.page, buf);
  if (std <= 8) {
    throw new Error(`S1 [${tag}] screenshot appears blank (luminance stddev=${std.toFixed(2)} <= 8)`);
  }
  allMeta.set(filePath, buf);
  return buf;
}

async function shotsSuite(browser, base) {
  const shotBuffers = new Map();
  const screenNames = [
    '01-setup',
    '02-setup-random',
    '03-help',
    '04-produce',
    '05-trade',
    '06-conquer-select',
    '07-dice',
    '08-ai-turn',
    '09-late-game',
    '10-standings',
    '11-market-in-conquer',
    '12-won',
    '13-lost',
    '14-move-in',
  ];

  let checkPage = null;
  let checkCtx = null;

  for (const vp of VIEWPORTS) {
    for (const scheme of ['light', 'dark']) {
      const label = `${vp.name}-${scheme}`;

      // 01-setup, 02-setup-random, 03-help, 04-produce, 05-trade, 06-conquer-select, 11-market-in-conquer, 07-dice, 08-ai-turn
      {
        const { context, page, game } = await newGame(browser, vp, scheme, `${label}-main`);
        await page.goto(`${base}/?debug=1&seed=101&reduced_motion=1`);
        await game.waitReady();

        // 01-setup (Turku selected, cleared storage)
        await captureVerifiedShot(game, join(SHOTS, `${label}-01-setup.png`), shotBuffers, `${label}-01`);

        // 02-setup-random
        let m = game.mark();
        await tapButton(game, vp, 'map_random');
        await game.next(e => e.ev === 'state' && e.map === 'random', 'random selected', 5000, m);
        await captureVerifiedShot(game, join(SHOTS, `${label}-02-setup-random.png`), shotBuffers, `${label}-02`);

        // 03-help
        m = game.mark();
        await tapButton(game, vp, 'help');
        await game.next(e => e.ev === 'state' && e.screen === 'help', 'help', 5000, m);
        await game.waitForUi(u => u.buttons.some(b => b.id === 'close_help'), 'help UI');
        await captureVerifiedShot(game, join(SHOTS, `${label}-03-help.png`), shotBuffers, `${label}-03`);

        m = game.mark();
        await tapButton(game, vp, 'close_help');
        await game.next(e => e.ev === 'state' && e.screen === 'title', 'close help', 5000, m);

        // Select Åland for 04..08 & 11
        m = game.mark();
        await tapButton(game, vp, 'map_aland');
        await game.next(e => e.ev === 'state' && e.map === 'aland', 'aland selected', 5000, m);

        // 04-produce (Åland seed 101)
        m = game.mark();
        await tapButton(game, vp, 'start');
        await game.next(e => e.ev === 'snapshot' && e.phase === 'Produce', 'Produce', 5000, m);
        await game.waitForUi(u => u.phase === 'Produce', 'Produce UI');
        await captureVerifiedShot(game, join(SHOTS, `${label}-04-produce.png`), shotBuffers, `${label}-04`);

        // 05-trade
        m = game.mark();
        await tapButton(game, vp, 'next_phase');
        await game.next(e => e.ev === 'snapshot' && e.phase === 'Trade', 'Trade', 5000, m);
        m = game.mark();
        await tapButton(game, vp, 'sell_0');
        await game.next(e => e.ev === 'snapshot' && e.trends[0] === 'Down', 'sell_0', 5000, m);
        m = game.mark();
        await tapButton(game, vp, 'buy_2');
        await game.next(e => e.ev === 'snapshot' && e.trends[2] === 'Up', 'buy_2', 5000, m);
        await captureVerifiedShot(game, join(SHOTS, `${label}-05-trade.png`), shotBuffers, `${label}-05`);

        // 06-conquer-select (Lemland = island_6 on Åland: 4 units, borders own Lågskär 7 + neutral 2/5/17)
        m = game.mark();
        await tapButton(game, vp, 'next_phase');
        await game.next(e => e.ev === 'snapshot' && e.phase === 'Conquer', 'Conquer', 5000, m);
        await tapButton(game, vp, 'island_6');
        await game.waitForUi(u => u.selected === 6, 'Lemland selected');
        await captureVerifiedShot(game, join(SHOTS, `${label}-06-conquer-select.png`), shotBuffers, `${label}-06`);

        // 11-market-in-conquer
        await tapButton(game, vp, 'market');
        await game.waitForUi(u => u.market_open === true, 'market in conquer');
        await captureVerifiedShot(game, join(SHOTS, `${label}-11-market-in-conquer.png`), shotBuffers, `${label}-11`);
        await tapButton(game, vp, 'market_close');
        await game.waitForUi(u => u.market_open === false, 'market closed');

        // 07-dice (attack neutral Rödhamn = island_17 from Lemland = island_6 -> conquers with default moved_in = 3)
        m = game.mark();
        await tapButton(game, vp, 'island_17');
        await game.next(e => e.ev === 'battle', 'battle', 5000, m);
        await game.waitForUi(u => u.battle === 'settled' && u.move_in === true, 'settled dice + move-in');
        await captureVerifiedShot(game, join(SHOTS, `${label}-07-dice.png`), shotBuffers, `${label}-07`);

        // 14-move-in (reversible troop move-in adjusted to 2 units so both − and + steppers and map Move 2 corridor show)
        m = game.mark();
        await tapButton(game, vp, 'move_dec');
        await game.next(e => e.ev === 'snapshot' && e.pending_move?.moved_in === 2, 'move_dec -> 2', 5000, m);
        await game.waitForUi(
          u => u.move_in === true && u.buttons.some(b => b.id === 'move_inc' && b.enabled !== false),
          'move_in adjusted UI',
        );
        await captureVerifiedShot(game, join(SHOTS, `${label}-14-move-in.png`), shotBuffers, `${label}-14`);

        // 08-ai-turn
        await closeBattle(game, vp);
        m = game.mark();
        await tapButton(game, vp, 'next_phase');
        await game.next(e => e.ev === 'ai_turn_start', 'ai_turn_start', 5000, m);
        await game.waitForUi(u => u.buttons.some(b => b.id === 'skip_ai'), 'AI turn UI');
        await captureVerifiedShot(game, join(SHOTS, `${label}-08-ai-turn.png`), shotBuffers, `${label}-08`);

        game.assertClean();
        await context.close();
      }

      // 09-late-game & 10-standings (Kvarken ais=3 ff=8)
      {
        const { context, page, game } = await newGame(browser, vp, scheme, `${label}-late`);
        await page.goto(`${base}/?debug=1&map=kvarken&seed=11&ais=3&ff=8&reduced_motion=1`);
        await game.waitReady();
        let m = game.mark();
        await tapButton(game, vp, 'start');
        await game.next(e => e.ev === 'ff_done', 'ff_done', 10000, m);
        await game.waitFor(e => e.ev === 'snapshot', 'late snapshot', 5000, m);
        // S4: Late-game label/badge non-overlap check
        assertSnapshotLabelsClean(game.snapshot, 20, `${label}-09-late-game`);
        await captureVerifiedShot(game, join(SHOTS, `${label}-09-late-game.png`), shotBuffers, `${label}-09`);

        // 10-standings: open standings sheet on portrait/tablet; side-dock viewports show standings in dock (or sheet)
        const isSideDock = vp.width >= 720 && vp.width > vp.height * 1.12;
        if (!isSideDock) {
          m = game.mark();
          await tapButton(game, vp, 'standings');
          await game.next(e => e.ev === 'snapshot' && e.hud.standings_open === true, 'standings open', 5000, m);
        }
        await captureVerifiedShot(game, join(SHOTS, `${label}-10-standings.png`), shotBuffers, `${label}-10`);

        game.assertClean();
        await context.close();
      }

      // 12-won
      {
        const { context, page, game } = await newGame(browser, vp, scheme, `${label}-won`);
        await page.goto(`${base}/?debug=1&seed=2&ais=1&difficulty=easy&autoplay=1&fast_ai=1&reduced_motion=1`);
        await game.waitReady();
        const m = game.mark();
        await tapButton(game, vp, 'start');
        await game.next(e => e.ev === 'state' && e.screen === 'result', 'won result', 15000, m);
        await game.waitForUi(u => u.buttons.some(b => b.id === 'play_again'), 'won UI');
        await captureVerifiedShot(game, join(SHOTS, `${label}-12-won.png`), shotBuffers, `${label}-12`);
        game.assertClean();
        await context.close();
      }

      // 13-lost
      {
        const { context, page, game } = await newGame(browser, vp, scheme, `${label}-lost`);
        await page.goto(`${base}/?debug=1&seed=42&ais=3&difficulty=normal&passive_human=1&fast_ai=1&reduced_motion=1`);
        await game.waitReady();
        const m = game.mark();
        await tapButton(game, vp, 'start');
        await game.next(e => e.ev === 'state' && e.screen === 'result', 'lost result', 15000, m);
        await game.waitForUi(u => u.buttons.some(b => b.id === 'play_again'), 'lost UI');
        await captureVerifiedShot(game, join(SHOTS, `${label}-13-lost.png`), shotBuffers, `${label}-13`);
        game.assertClean();
        await context.close();
      }

      console.log(`  shots ok: ${label} (14 screenshots)`);
    }
  }

  // Maps strip across all 5 viewports in light & dark (70 shots): turku, aland, helsinki, kvarken, porvoo, pettu, random
  const stripCombos = VIEWPORTS.flatMap(vp => [
    [vp, 'light'],
    [vp, 'dark'],
  ]);
  const mapKeys = ['turku', 'aland', 'helsinki', 'kvarken', 'porvoo', 'pettu', 'random'];

  checkCtx = await browser.newContext({ viewport: { width: 412, height: 915 } });
  checkPage = await checkCtx.newPage();

  for (const [vp, scheme] of stripCombos) {
    const stripBufs = [];
    for (const mk of mapKeys) {
      const label = `maps-${vp.name}-${scheme}-${mk}`;
      const { context, page, game } = await newGame(browser, vp, scheme, label);
      await page.goto(`${base}/?debug=1&map=${mk}&mapseed=4821&seed=101&reduced_motion=1`);
      await game.waitReady();
      const m = game.mark();
      await tapButton(game, vp, 'start');
      const snap = await game.next(e => e.ev === 'snapshot' && e.phase === 'Produce', 'Produce', 5000, m);
      await game.waitForUi(u => u.phase === 'Produce', 'Produce UI');
      assertSnapshotLabelsClean(snap, snap.islands.length, label);
      if (!Array.isArray(snap.popups) || snap.popups.length < 2) {
        throw new Error(`[${label}] expected >= 2 Produce harvest popups, got ${JSON.stringify(snap.popups)}`);
      }
      if (mk === 'pettu') {
        const bjornIsl = snap.islands.find(i => i.name === 'Björnholma');
        const bjornLbl = bjornIsl && snap.labels.find(l => l.id === bjornIsl.id);
        if (!bjornLbl || bjornLbl.mode === 'Hidden') {
          throw new Error(`[${label}] Björnholma label hidden on Pettu: ${JSON.stringify(bjornLbl)}`);
        }
      }
      const outPath = join(SHOTS, `${label}.png`);
      const buf = await captureVerifiedShot(game, outPath, shotBuffers, label);
      stripBufs.push({ mk, buf });

      // S5: North-at-top on Turku produce shot (Kustavi id 1 v=0.08 above Utö id 12 v=0.90, and Kustavi island shore is not deep-sea color)
      if (mk === 'turku') {
        const bKustavi = snap.badges.find(b => b.id === 1);
        const bUto = snap.badges.find(b => b.id === 12);
        if (!bKustavi || !bUto || !(bKustavi.y < bUto.y)) {
          throw new Error(`S5 north-at-top failed: Kustavi=${JSON.stringify(bKustavi)}, Uto=${JSON.stringify(bUto)}`);
        }
        const iKustavi = snap.islands.find(i => i.id === 1);
        // Sample Kustavi shoal/shore just below badge vs open deep water near top-left corner of map_rect
        const shoreRgb = await samplePngPixelCss(
          page,
          buf,
          iKustavi.x,
          bKustavi.y + bKustavi.h + 3,
          vp.width,
        );
        const seaRgb = await samplePngPixelCss(
          page,
          buf,
          snap.map_rect.x + 8,
          snap.map_rect.y + 8,
          vp.width,
        );
        const colorDist =
          Math.abs(shoreRgb[0] - seaRgb[0]) +
          Math.abs(shoreRgb[1] - seaRgb[1]) +
          Math.abs(shoreRgb[2] - seaRgb[2]);
        if (colorDist < 18) {
          throw new Error(
            `S5 render-target Y-flip suspected on ${label}: Kustavi shore rgb=${shoreRgb} matches deep sea rgb=${seaRgb}`,
          );
        }
      }

      game.assertClean();
      await context.close();
    }

    // S3: Pairwise > 5% difference across all 7 maps in the strip
    for (let i = 0; i < stripBufs.length; i++) {
      for (let j = i + 1; j < stripBufs.length; j++) {
        const d = await pixelDiff(checkPage, stripBufs[i].buf, stripBufs[j].buf, 16);
        if (d.ratio <= 0.05) {
          throw new Error(
            `S3 maps strip ${vp.name}-${scheme}: ${stripBufs[i].mk} vs ${stripBufs[j].mk} differ by only ${(d.ratio * 100).toFixed(2)}% (<= 5%)`,
          );
        }
      }
    }
    console.log(`  maps strip ok: ${vp.name}-${scheme} (7 maps, S3, S5 & label non-overlap verified)`);
  }

  // S2 & S6: Light vs dark > 20% pixel difference for all 13 screens x 5 viewports, and all 200 files exist
  for (const vp of VIEWPORTS) {
    for (const scr of screenNames) {
      const lp = join(SHOTS, `${vp.name}-light-${scr}.png`);
      const dp = join(SHOTS, `${vp.name}-dark-${scr}.png`);
      if (!existsSync(lp) || !existsSync(dp)) {
        throw new Error(`S6 missing screenshot file: ${lp} or ${dp}`);
      }
      const d = await pixelDiff(checkPage, shotBuffers.get(lp), shotBuffers.get(dp), 24);
      if (d.ratio <= 0.2) {
        throw new Error(`S2 ${vp.name} ${scr} light vs dark differ by only ${(d.ratio * 100).toFixed(1)}% (<= 20%)`);
      }
    }
  }
  for (const [vp, scheme] of stripCombos) {
    for (const mk of mapKeys) {
      const p = join(SHOTS, `maps-${vp.name}-${scheme}-${mk}.png`);
      if (!existsSync(p)) throw new Error(`S6 missing map strip file: ${p}`);
    }
  }
  const expectedTotalShots = screenNames.length * VIEWPORTS.length * 2 + stripCombos.length * mapKeys.length;
  if (shotBuffers.size !== expectedTotalShots) {
    throw new Error(`S6 expected ${expectedTotalShots} total screenshots, captured ${shotBuffers.size}`);
  }

  // Copy all verified screenshots to ~/saaristo/shots-022-agy/
  for (const [fullPath] of shotBuffers) {
    const baseName = fullPath.split('/').pop();
    copyFileSync(fullPath, join(REVIEW_SHOTS, baseName));
  }

  await checkCtx.close();
  console.log(`shots suite PASSED (${expectedTotalShots} screenshots verified: S1..S6 + E-T1)`);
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
  if (MODE === 'all' || MODE === 'setup') await setupSuite(browser, base);
  if (MODE === 'all' || MODE === 'resume') await resumeSuite(browser, base);
  if (MODE === 'all' || MODE === 'readability') await readabilitySuite(browser, base);
  if (MODE === 'all' || MODE === 'qa') await qaSuite(browser, base);
  if (MODE === 'all' || MODE === 'shots') await shotsSuite(browser, base);

  console.log(`ALL REQUESTED SUITES (${MODE}) PASSED CLEANLY!`);
} finally {
  if (browser) await browser.close();
  if (localSrv) localSrv.server.close();
}
