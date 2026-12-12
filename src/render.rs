//! Responsive screen layout and stylized Nordic archipelago map renderer.

use macroquad::prelude::*;

use crate::map::{are_adjacent, island_outline, Good, ISLANDS, ISLAND_COUNT, SEA_LANES};
use crate::sim::{GameState, Phase};
use crate::ui::{draw_good_icon, focus_ring, Align, Ui};

#[derive(Clone, Copy)]
pub struct Layout {
    pub side_dock: bool,
    pub top_rect: Rect,
    pub dock_rect: Rect,
    pub map_rect: Rect,
    pub chart_rect: Rect,
}

impl Layout {
    pub fn compute(sw: f32, sh: f32, _tall_bottom_dock: bool) -> Self {
        let side_dock = sw >= 720.0 && sw > sh * 1.12;
        let wide_desk = sw >= 1100.0 && sh >= 700.0;
        let top_h = if sw < 620.0 {
            76.0
        } else if sh < 450.0 {
            48.0
        } else if wide_desk {
            56.0
        } else {
            54.0
        };
        let top_rect = Rect::new(0.0, 0.0, sw, top_h);

        let (dock_rect, map_rect) = if side_dock {
            let max_dw = if wide_desk { 420.0 } else { 364.0 };
            let dw = (sw * 0.33).clamp(272.0, max_dw).round();
            let dr = Rect::new(sw - dw, top_h, dw, (sh - top_h).max(100.0));
            let mr = Rect::new(0.0, top_h, (sw - dw).max(200.0), (sh - top_h).max(100.0));
            (dr, mr)
        } else {
            // Constant dock height keeps the map and thumb-reachable phase button rock-steady across all phases.
            let base_dh: f32 = if sh >= 1000.0 {
                248.0
            } else if sh >= 850.0 {
                234.0
            } else {
                226.0
            };
            let dh = base_dh.min((sh - top_h) * 0.46).round();
            let dr = Rect::new(0.0, sh - dh, sw, dh);
            let mr = Rect::new(0.0, top_h, sw, (sh - top_h - dh).max(160.0));
            (dr, mr)
        };

        // Keep chart aspect comfortable on ultra-wide or very tall canvases while filling screens well.
        let max_w = (map_rect.h * 1.68).max(320.0).min(map_rect.w);
        let max_h = (map_rect.w * 1.45).max(260.0).min(map_rect.h);
        let cw = max_w.min(1060.0);
        let ch = max_h.min(860.0);
        let chart_rect = Rect::new(
            (map_rect.x + (map_rect.w - cw) * 0.5).round(),
            (map_rect.y + (map_rect.h - ch) * 0.5).round(),
            cw.round(),
            ch.round(),
        );

        Layout {
            side_dock,
            top_rect,
            dock_rect,
            map_rect,
            chart_rect,
        }
    }

    /// Full-bleed background map layout used behind centered Title and Result cards.
    pub fn full_bleed(sw: f32, sh: f32) -> Self {
        let mr = Rect::new(0.0, 0.0, sw.max(200.0), sh.max(160.0));
        let max_w = (mr.h * 1.68).max(320.0).min(mr.w);
        let max_h = (mr.w * 1.45).max(260.0).min(mr.h);
        let cw = max_w.min(1180.0);
        let ch = max_h.min(880.0);
        let chart_rect = Rect::new(
            ((mr.w - cw) * 0.5).round(),
            ((mr.h - ch) * 0.5).round(),
            cw.round(),
            ch.round(),
        );
        Layout {
            side_dock: false,
            top_rect: Rect::new(0.0, 0.0, sw, 0.0),
            dock_rect: Rect::new(0.0, sh, sw, 0.0),
            map_rect: mr,
            chart_rect,
        }
    }

    pub fn island_pos(&self, id: usize) -> Vec2 {
        let def = ISLANDS[id];
        // Leave inner margin for island polygon + name plate below so nothing ever clips.
        let pad_x = (self.chart_rect.w * 0.04).clamp(14.0, 32.0);
        let pad_top = (self.chart_rect.h * 0.03).clamp(10.0, 26.0);
        let pad_bot = (self.chart_rect.h * 0.06).clamp(20.0, 38.0);
        let inner_w = (self.chart_rect.w - pad_x * 2.0).max(120.0);
        let inner_h = (self.chart_rect.h - pad_top - pad_bot).max(120.0);
        vec2(
            (self.chart_rect.x + pad_x + def.u * inner_w).round(),
            (self.chart_rect.y + pad_top + def.v * inner_h).round(),
        )
    }

    pub fn base_island_radius(&self) -> f32 {
        let cell_x = self.chart_rect.w * 0.22;
        let cell_y = self.chart_rect.h * 0.22;
        (cell_x.min(cell_y) * 0.29).clamp(17.5, 33.0)
    }

    pub fn island_visual_radius(&self, id: usize) -> f32 {
        let scale = match ISLANDS[id].size {
            1 => 0.86,
            2 => 1.00,
            _ => 1.14,
        };
        self.base_island_radius() * scale
    }

    /// Touch target rectangle (>= 44x44 CSS px) for island `id`.
    pub fn island_hit_rect(&self, id: usize) -> Rect {
        let c = self.island_pos(id);
        let r = self.island_visual_radius(id).max(22.5);
        Rect::new(c.x - r, c.y - r, r * 2.0, r * 2.0)
    }
}

pub struct FloatingPopup {
    pub island: usize,
    pub good: Good,
    pub amount: i32,
    pub t: f32,
}

pub struct ActionHighlight {
    pub from: usize,
    pub to: usize,
    pub attack: bool,
    pub t: f32,
}

pub struct MapDrawState<'a> {
    pub gs: &'a GameState,
    pub selected: Option<usize>,
    pub cursor: Option<usize>,
    pub focused_island: Option<usize>,
    pub popups: &'a [FloatingPopup],
    pub highlight: Option<&'a ActionHighlight>,
    pub time: f32,
}

pub fn draw_map(ui: &mut Ui, layout: &Layout, st: &MapDrawState) {
    let mr = layout.map_rect;
    let theme = ui.theme;

    // 1. Sea background + maritime chart grid lines + gentle animated wave ripples.
    draw_rectangle(mr.x, mr.y, mr.w, mr.h, theme.sea_deep);
    let cr = layout.chart_rect;
    draw_rectangle(cr.x + 4.0, cr.y + 4.0, (cr.w - 8.0).max(10.0), (cr.h - 8.0).max(10.0), theme.sea_mid);

    let grid_col = Color::new(theme.lane.r, theme.lane.g, theme.lane.b, if theme.dark { 0.10 } else { 0.13 });
    for i in 1..4 {
        let gx = (cr.x + cr.w * (i as f32 / 4.0)).round();
        let gy = (cr.y + cr.h * (i as f32 / 4.0)).round();
        draw_line(gx, mr.y, gx, mr.bottom(), 1.0, grid_col);
        draw_line(mr.x, gy, mr.right(), gy, 1.0, grid_col);
    }

    // Subtle animated wave crests across open water.
    let wave_col = Color::new(theme.sea_shoal.r, theme.sea_shoal.g, theme.sea_shoal.b, if theme.dark { 0.45 } else { 0.65 });
    for w in 0..10 {
        let fx = ((w * 73 + 19) % 100) as f32 / 100.0;
        let fy = ((w * 41 + 11) % 100) as f32 / 100.0;
        let drift = (st.time * 0.9 + w as f32 * 1.3).sin() * 6.0;
        let wx = cr.x + 20.0 + fx * (cr.w - 40.0) + drift;
        let wy = cr.y + 18.0 + fy * (cr.h - 36.0);
        draw_line(wx - 10.0, wy, wx + 10.0, wy, 1.5, wave_col);
    }

    // 2. Shoal halos under every island first so sea lanes connect cleanly over shallow water.
    for (id, def) in ISLANDS.iter().enumerate() {
        let c = layout.island_pos(id);
        let r = layout.island_visual_radius(id);
        draw_poly_island(c, r * 1.30, def.shape_seed, theme.sea_shoal);
    }

    // 3. Sea lanes (highlighting tactical moves/attacks from `selected` during Conquer).
    let pid = st.gs.current as u8;
    let can_act = st.gs.phase == Phase::Conquer
        && st.selected.is_some_and(|s| st.gs.islands[s].owner == Some(pid) && st.gs.islands[s].units >= 2);

    for &(a, b) in SEA_LANES {
        let pa = layout.island_pos(a);
        let pb = layout.island_pos(b);
        let mut active_attack = false;
        let mut active_move = false;
        if can_act {
            if let Some(sel) = st.selected {
                if sel == a || sel == b {
                    let other = if sel == a { b } else { a };
                    if st.gs.islands[other].owner == Some(pid) {
                        active_move = true;
                    } else {
                        active_attack = true;
                    }
                }
            }
        }
        if active_attack {
            draw_dashed_lane(pa, pb, 3.2, theme.red, 9.0, 5.0);
        } else if active_move {
            draw_dashed_lane(pa, pb, 3.0, theme.green, 9.0, 5.0);
        } else {
            draw_dashed_lane(pa, pb, 1.8, theme.lane, 7.0, 6.0);
        }
    }

    // Active AI or battle highlight beam.
    if let Some(hl) = st.highlight {
        let pa = layout.island_pos(hl.from);
        let pb = layout.island_pos(hl.to);
        let col = if hl.attack { theme.red } else { theme.accent };
        draw_line(pa.x, pa.y, pb.x, pb.y, 4.5, col);
        let dir = (pb - pa).normalize_or_zero();
        let perp = vec2(-dir.y, dir.x);
        let tip = pa.lerp(pb, 0.68);
        draw_triangle(tip + dir * 8.0, tip - dir * 7.0 + perp * 6.5, tip - dir * 7.0 - perp * 6.5, col);
    }

    // 4. Stylized islands, color-blind patterns, resource icons, unit shields, and name plates.
    let compact = layout.chart_rect.h < 380.0 || layout.chart_rect.w < 400.0;
    let large_chart = layout.chart_rect.w >= 720.0 && layout.chart_rect.h >= 600.0;
    let name_size = if compact { 12.5 } else if large_chart { 16.0 } else { 14.0 };
    let unit_size = if compact { 13.5 } else if large_chart { 16.0 } else { 15.0 };

    for id in 0..ISLAND_COUNT {
        let def = ISLANDS[id];
        let ist = st.gs.islands[id];
        let c = layout.island_pos(id);
        let r = layout.island_visual_radius(id);
        let hit = layout.island_hit_rect(id);
        ui.register_target(&format!("island_{id}"), hit);

        let owner_col = theme.player_color(ist.owner);

        // Selection / attackable / movable rings.
        if st.selected == Some(id) {
            let pulse = 3.5 + (st.time * 5.0).sin() * 1.2;
            draw_circle_lines(c.x, c.y, r + pulse + 3.0, 3.0, theme.gold);
        } else if can_act && st.selected.is_some_and(|s| are_adjacent(s, id)) {
            let ring_col = if ist.owner == Some(pid) { theme.green } else { theme.red };
            draw_circle_lines(c.x, c.y, r + 4.5, 2.2, ring_col);
        }
        if st.cursor == Some(id) && st.focused_island != Some(id) {
            draw_circle_lines(c.x, c.y, r + 6.5, 2.0, theme.accent);
        }

        // Drop shadow + granite body + inner pine forest.
        draw_poly_island(c + vec2(1.5, 2.5), r, def.shape_seed, Color::new(0.0, 0.03, 0.08, 0.30));
        draw_poly_island(c, r, def.shape_seed, theme.island_rock);
        draw_poly_island(c + vec2(-1.0, -1.0), r * 0.66, def.shape_seed.wrapping_add(17), theme.island_pine);

        // Owner territory border + color-blind pattern around rim.
        draw_poly_outline(c, r, def.shape_seed, if ist.owner.is_some() { 3.2 } else { 1.8 }, owner_col);
        draw_owner_pattern(c, r, ist.owner, owner_col);

        // Utö special tiny lighthouse landmark for archipelago charm!
        if id == 12 {
            draw_rectangle(c.x - 2.0, c.y - r * 0.85, 4.0, 8.0, Color::new(0.92, 0.25, 0.22, 1.0));
            draw_circle(c.x, c.y - r * 0.85 - 2.0, 2.5, theme.gold);
        }

        // Top-right resource + yield mini-chip (+1 / +2 / +3).
        let chip_w = if compact { 27.0 } else if large_chart { 36.0 } else { 31.0 };
        let chip_h = if compact { 15.0 } else if large_chart { 19.0 } else { 17.0 };
        let chip_x = (c.x + r * 0.22).round();
        let chip_y = (c.y - r - chip_h * 0.48).round();
        draw_rectangle(chip_x, chip_y, chip_w, chip_h, theme.panel);
        draw_rectangle_lines(chip_x, chip_y, chip_w, chip_h, 1.2, theme.border);
        draw_good_icon(def.good, chip_x + 7.5, chip_y + chip_h * 0.5, if compact { 4.8 } else { 5.4 }, theme.dark);
        ui.text(
            &format!("+{}", def.size),
            chip_x + chip_w - 3.0,
            chip_y + chip_h * 0.5,
            if compact { 11.5 } else if large_chart { 16.0 } else { 12.5 },
            theme.ink,
            Align::Right,
        );

        // Center garrison shield: shows BOTH player badge letter (Y/K/S/O) AND unit count for color-blind clarity.
        let badge_txt = match ist.owner {
            Some(o) => {
                let ch = st.gs.players.get(o as usize).map(|p| p.badge).unwrap_or('?');
                format!("{ch}·{}", ist.units)
            }
            None => format!("{}", ist.units),
        };
        let bw = (ui.text_size(&badge_txt, unit_size).x + 10.0).max(22.0).round();
        let bh = (unit_size + 5.0).round();
        let bx = (c.x - bw * 0.5).round();
        let by = (c.y - bh * 0.5 + 2.0).round();
        draw_rectangle(bx, by, bw, bh, owner_col);
        draw_rectangle_lines(bx, by, bw, bh, 1.5, Color::new(0.0, 0.0, 0.0, 0.45));
        ui.text(
            &badge_txt,
            c.x,
            by + bh * 0.5,
            unit_size,
            theme.player_badge_ink(ist.owner),
            Align::Center,
        );

        // Bottom island name plate (high-contrast pill so names never blur into sea lanes).
        let nw = (ui.text_size(def.name, name_size).x + 8.0).round();
        let nh = (name_size + 3.0).round();
        let nx = (c.x - nw * 0.5).round();
        let ny = (c.y + r * 0.86 + 2.0).round();
        let plate_bg = if theme.dark {
            Color::new(0.03, 0.07, 0.13, 0.86)
        } else {
            Color::new(0.97, 0.99, 1.0, 0.88)
        };
        draw_rectangle(nx, ny, nw, nh, plate_bg);
        ui.text(def.name, c.x, ny + nh * 0.5, name_size, theme.ink, Align::Center);

        if st.focused_island == Some(id) {
            focus_ring(hit, theme.dark);
        }
    }

    // 5. Floating "+N Good" production popups — kept near the upper-left island shoulder
    //    so they never overlap the name plate of the row above on short landscape viewports.
    for pop in st.popups {
        let c = layout.island_pos(pop.island);
        let r = layout.island_visual_radius(pop.island);
        let prog = (1.0 - pop.t / 1.7).clamp(0.0, 1.0);
        let alpha = (1.0 - prog * prog).clamp(0.0, 1.0);
        let py = if compact {
            c.y - r * 0.65 - prog * 9.0
        } else {
            c.y - r - 8.0 - prog * 14.0
        };
        let px = (c.x - r * 0.28).clamp(mr.x + 36.0, mr.right() - 36.0);
        let label = format!("+{} {}", pop.amount, pop.good.name());
        let pop_sz = if compact { 12.0 } else if large_chart { 16.0 } else { 14.0 };
        let lw = ui.text_size(&label, pop_sz).x + 10.0;
        let lh = if compact { 17.0 } else if large_chart { 22.0 } else { 20.0 };
        let bg = Color::new(theme.panel.r, theme.panel.g, theme.panel.b, 0.94 * alpha);
        draw_rectangle(px - lw * 0.5, py - lh * 0.5, lw, lh, bg);
        draw_rectangle_lines(
            px - lw * 0.5,
            py - lh * 0.5,
            lw,
            lh,
            1.5,
            Color::new(theme.gold.r, theme.gold.g, theme.gold.b, alpha),
        );
        ui.text(
            &label,
            px,
            py,
            pop_sz,
            Color::new(theme.ink.r, theme.ink.g, theme.ink.b, alpha),
            Align::Center,
        );
    }
}

fn draw_poly_island(center: Vec2, radius: f32, seed: u32, color: Color) {
    let pts = island_outline(seed);
    for i in 0..8 {
        let a = pts[i];
        let b = pts[(i + 1) % 8];
        draw_triangle(
            center,
            vec2(center.x + a.0 * radius, center.y + a.1 * radius),
            vec2(center.x + b.0 * radius, center.y + b.1 * radius),
            color,
        );
    }
}

fn draw_poly_outline(center: Vec2, radius: f32, seed: u32, thickness: f32, color: Color) {
    let pts = island_outline(seed);
    for i in 0..8 {
        let a = pts[i];
        let b = pts[(i + 1) % 8];
        draw_line(
            center.x + a.0 * radius,
            center.y + a.1 * radius,
            center.x + b.0 * radius,
            center.y + b.1 * radius,
            thickness,
            color,
        );
    }
}

/// Distinct geometric coastline markers per seat so players are distinguishable without color.
fn draw_owner_pattern(c: Vec2, r: f32, owner: Option<u8>, col: Color) {
    match owner {
        Some(0) => {
            // Seat 0 (You): inner second ring
            draw_circle_lines(c.x, c.y, r * 0.80, 1.5, col);
        }
        Some(1) => {
            // Seat 1 (Kari): 4 diagonal corner ticks
            for i in 0..4 {
                let a = std::f32::consts::FRAC_PI_4 + i as f32 * std::f32::consts::FRAC_PI_2;
                let p0 = c + vec2(a.cos(), a.sin()) * (r * 0.82);
                let p1 = c + vec2(a.cos(), a.sin()) * (r * 1.12);
                draw_line(p0.x, p0.y, p1.x, p1.y, 2.2, col);
            }
        }
        Some(2) => {
            // Seat 2 (Signe): 6 coastal dots
            for i in 0..6 {
                let a = i as f32 * std::f32::consts::TAU / 6.0;
                let p = c + vec2(a.cos(), a.sin()) * (r * 1.04);
                draw_circle(p.x, p.y, 2.4, col);
            }
        }
        Some(3) => {
            // Seat 3 (Olof): 4 cardinal cross-bars
            for i in 0..4 {
                let a = i as f32 * std::f32::consts::FRAC_PI_2;
                let dir = vec2(a.cos(), a.sin());
                let perp = vec2(-dir.y, dir.x);
                let p = c + dir * (r * 1.04);
                draw_line(p.x - perp.x * 3.5, p.y - perp.y * 3.5, p.x + perp.x * 3.5, p.y + perp.y * 3.5, 2.2, col);
            }
        }
        _ => {}
    }
}

fn draw_dashed_lane(a: Vec2, b: Vec2, thickness: f32, color: Color, dash: f32, gap: f32) {
    let delta = b - a;
    let len = delta.length();
    if len <= 1.0 {
        return;
    }
    let dir = delta / len;
    // Trim ends so lanes stop neatly at island shoals.
    let mut t = 18.0;
    let end = (len - 18.0).max(t);
    while t < end {
        let t1 = (t + dash).min(end);
        let p0 = a + dir * t;
        let p1 = a + dir * t1;
        draw_line(p0.x, p0.y, p1.x, p1.y, thickness, color);
        t += dash + gap;
    }
}
