//! Responsive screen layout, dynamic archipelago map overlays, and collision-free label placement.

use macroquad::prelude::*;

use crate::map::{outline_rho_at, sort_by_key, Good, IslandDef, IslandSize, MapDef};
use crate::sim::{GameState, Phase};
use crate::terrain::{
    draw_star_outline, draw_star_poly, draw_waves, TerrainCache, TerrainGeom,
};
use crate::ui::{draw_arrow_icon, draw_swords_icon, focus_ring, Align, Ui};

#[derive(Clone, Copy, Debug)]
pub struct MapView {
    pub zoom: f32,
    pub pan: Vec2,
}

impl Default for MapView {
    fn default() -> Self {
        MapView {
            zoom: 1.0,
            pan: Vec2::ZERO,
        }
    }
}

impl MapView {
    pub fn zoom_bucket(self) -> u8 {
        (self.zoom * 2.0).round().clamp(2.0, 5.0) as u8
    }

    pub fn clamp_pan(&mut self, map_rect: Rect) {
        if self.zoom <= 1.001 {
            self.zoom = 1.0;
            self.pan = Vec2::ZERO;
            return;
        }
        let max_x = map_rect.w * ((self.zoom - 1.0) * 0.5 + 0.10);
        let max_y = map_rect.h * ((self.zoom - 1.0) * 0.5 + 0.10);
        self.pan.x = self.pan.x.clamp(-max_x, max_x);
        self.pan.y = self.pan.y.clamp(-max_y, max_y);
    }
}

#[derive(Clone, Copy)]
pub struct Layout {
    pub side_dock: bool,
    pub top_rect: Rect,
    pub dock_rect: Rect,
    pub map_rect: Rect,
    pub chart_rect: Rect,
}

impl Layout {
    pub fn target_bottom_dock_h(
        sh: f32,
        top_h: f32,
        phase: Phase,
        is_ai: bool,
        has_battle: bool,
        has_pending_move: bool,
        market_open_in_conquer: bool,
    ) -> f32 {
        let raw: f32 = if is_ai {
            132.0
        } else if has_battle && has_pending_move {
            274.0
        } else if has_battle {
            236.0
        } else if has_pending_move {
            188.0
        } else {
            match phase {
                Phase::Produce => 176.0,
                Phase::Trade => 224.0,
                Phase::Conquer => {
                    if market_open_in_conquer {
                        224.0
                    } else {
                        176.0
                    }
                }
            }
        };
        raw.min(sh * 0.46).min((sh - top_h - 140.0).max(120.0)).round()
    }

    pub fn compute(sw: f32, sh: f32, bottom_dock_h: f32, eased_map_h: Option<f32>) -> Self {
        let side_dock = sw >= 720.0 && sw > sh * 1.12;
        let wide_desk = sw >= 1100.0 && sh >= 700.0;
        let top_h = if sw < 620.0 {
            88.0 // Row 1 (44) status + ? + mute; Row 2 (44) standings strip touch target
        } else if sh < 450.0 {
            48.0
        } else {
            56.0
        };
        let top_rect = Rect::new(0.0, 0.0, sw, top_h);

        let (dock_rect, map_rect) = if side_dock {
            let dw = if wide_desk {
                420.0
            } else {
                (sw * 0.38).clamp(300.0, 340.0).round()
            };
            let dr = Rect::new(sw - dw, top_h, dw, (sh - top_h).max(100.0));
            let mr = Rect::new(0.0, top_h, (sw - dw).max(200.0), (sh - top_h).max(100.0));
            (dr, mr)
        } else {
            let dh = bottom_dock_h.clamp(120.0, (sh * 0.46).max(132.0)).round();
            let dr = Rect::new(0.0, sh - dh, sw, dh);
            let target_mh = (sh - top_h - dh).max(140.0);
            let mh = eased_map_h.unwrap_or(target_mh).clamp(140.0, sh - top_h);
            let mr = Rect::new(0.0, top_h, sw, mh.round());
            (dr, mr)
        };

        let max_w = (map_rect.h * 1.68).max(320.0).min(map_rect.w);
        let max_h = (map_rect.w * 1.95).max(240.0).min(map_rect.h);
        let cw = max_w.min(1060.0);
        let ch = max_h.min(960.0);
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

    /// Full-bleed background map layout used behind Title and Result cards.
    pub fn full_bleed(sw: f32, sh: f32) -> Self {
        let mr = Rect::new(0.0, 0.0, sw.max(200.0), sh.max(160.0));
        let max_w = (mr.h * 1.85).max(320.0).min(mr.w);
        let max_h = (mr.w * 2.30).max(260.0).min(mr.h);
        let cw = max_w.min(1380.0);
        let ch = max_h.min(1120.0);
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

    pub fn island_base_pos(&self, def: &IslandDef) -> Vec2 {
        let portrait = self.chart_rect.h > self.chart_rect.w * 1.12;
        let pad_x = (self.chart_rect.w * 0.05).clamp(16.0, 36.0);
        let pad_top = if portrait {
            (self.chart_rect.h * 0.026).clamp(14.0, 20.0)
        } else {
            (self.chart_rect.h * 0.04).clamp(14.0, 28.0)
        };
        let pad_bot = if portrait {
            (self.chart_rect.h * 0.015).clamp(6.0, 12.0)
        } else {
            (self.chart_rect.h * 0.065).clamp(22.0, 40.0)
        };
        let inner_w = (self.chart_rect.w - pad_x * 2.0).max(120.0);
        let inner_h = (self.chart_rect.h - pad_top - pad_bot).max(120.0);
        vec2(
            (self.chart_rect.x + pad_x + def.u * inner_w).round(),
            (self.chart_rect.y + pad_top + def.v * inner_h).round(),
        )
    }

    pub fn island_pos(&self, map: &MapDef, id: usize, view: MapView) -> Vec2 {
        let base = self.island_base_pos(&map.islands[id]);
        if (view.zoom - 1.0).abs() < 1e-4 && view.pan.length_squared() < 1e-4 {
            return base;
        }
        let mc = self.map_rect.center();
        mc + (base - mc) * view.zoom + view.pan
    }

    pub fn base_island_radius(&self, n_islands: usize) -> f32 {
        let n = (n_islands.max(12)) as f32;
        let portrait_scale = if self.chart_rect.h > self.chart_rect.w * 1.25 {
            1.08
        } else {
            1.0
        };
        ((self.chart_rect.w.min(self.chart_rect.h) * portrait_scale * 0.62 / n.sqrt()) * 0.5)
            .clamp(13.5, 38.0)
    }

    pub fn island_visual_radius(&self, map: &MapDef, id: usize, view: MapView) -> f32 {
        self.base_island_radius(map.len()) * map.islands[id].size.visual_scale() * view.zoom
    }

    /// Touch target rectangle (`>= 44x44` CSS px) for island `id`.
    pub fn island_hit_rect(&self, map: &MapDef, id: usize, view: MapView) -> Rect {
        let c = self.island_pos(map, id, view);
        let r = self.island_visual_radius(map, id, view).max(22.5);
        Rect::new(c.x - r, c.y - r, r * 2.0, r * 2.0)
    }

    /// Hit-test `pt` against all islands (precise star-polygon + `>= 44 px` fallback rect; nearest centre wins).
    pub fn hit_test_island(
        &self,
        map: &MapDef,
        geom: &TerrainGeom,
        view: MapView,
        pt: Vec2,
    ) -> Option<usize> {
        if !self.map_rect.contains(pt) {
            return None;
        }
        let mut best_star: Option<(usize, f32)> = None;
        let mut best_rect: Option<(usize, f32)> = None;

        for (id, outline) in geom.outlines.iter().enumerate().take(map.len()) {
            let c = self.island_pos(map, id, view);
            let r = self.island_visual_radius(map, id, view);
            let d = c.distance(pt);
            let ang = (pt.y - c.y).atan2(pt.x - c.x);
            let poly_r = r * outline_rho_at(outline, ang) * 1.12;
            if d <= poly_r && best_star.is_none_or(|(_, bd)| d < bd) {
                best_star = Some((id, d));
            }
            let hr = self.island_hit_rect(map, id, view);
            if hr.contains(pt) && best_rect.is_none_or(|(_, bd)| d < bd) {
                best_rect = Some((id, d));
            }
        }
        best_star.or(best_rect).map(|(id, _)| id)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LabelMode {
    Full,
    Short,
    Hidden,
}

impl LabelMode {
    pub fn as_str(self) -> &'static str {
        match self {
            LabelMode::Full => "Full",
            LabelMode::Short => "Short",
            LabelMode::Hidden => "Hidden",
        }
    }
}

#[derive(Clone, Debug)]
pub struct LabelInput {
    pub id: usize,
    pub pos: Vec2,
    pub radius: f32,
    pub size: IslandSize,
    pub name: String,
    pub short: String,
    pub badge_text: String,
    pub badge_font_px: f32,
    pub label_font_px: f32,
    pub selected: bool,
    pub focused: bool,
    pub in_battle: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelBox {
    pub id: usize,
    pub rect: Rect,
    pub mode: LabelMode,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeBox {
    pub id: usize,
    pub rect: Rect,
}

fn rects_overlap(a: Rect, b: Rect, pad: f32) -> bool {
    a.x - pad < b.right()
        && a.right() + pad > b.x
        && a.y - pad < b.bottom()
        && a.bottom() + pad > b.y
}

fn inside_bounds(r: Rect, bounds: Rect, margin: f32) -> bool {
    r.x >= bounds.x + margin
        && r.y >= bounds.y + margin
        && r.right() <= bounds.right() - margin
        && r.bottom() <= bounds.bottom() - margin
}

fn clamp_rect_into(mut r: Rect, bounds: Rect, margin: f32) -> Rect {
    let min_x = bounds.x + margin;
    let max_x = (bounds.right() - margin - r.w).max(min_x);
    let min_y = bounds.y + margin;
    let max_y = (bounds.bottom() - margin - r.h).max(min_y);
    r.x = r.x.clamp(min_x, max_x).round();
    r.y = r.y.clamp(min_y, max_y).round();
    r
}

/// Pure, GPU-free collision-avoiding badge and label layout (§6.2).
pub fn layout_labels(
    items: &[LabelInput],
    bounds: Rect,
    measure: &dyn Fn(&str, f32) -> f32,
) -> (Vec<BadgeBox>, Vec<LabelBox>) {
    let n = items.len();
    // 1. Place all badges first; badges are never hidden.
    let mut badge_centers: Vec<Vec2> = items
        .iter()
        .map(|it| vec2(it.pos.x, it.pos.y - 0.10 * it.radius))
        .collect();
    let badge_sizes: Vec<Vec2> = items
        .iter()
        .map(|it| {
            let bw = (measure(&it.badge_text, it.badge_font_px) + 10.0)
                .max(24.0)
                .round();
            let bh = (it.badge_font_px + 5.0).round();
            vec2(bw, bh)
        })
        .collect();

    // Nudge overlapping badges apart while clamping within `0.65 * r` (or minimum needed) and `bounds`.
    for _pass in 0..8 {
        let mut any_overlap = false;
        for i in 0..n {
            for j in (i + 1)..n {
                let ri = Rect::new(
                    badge_centers[i].x - badge_sizes[i].x * 0.5,
                    badge_centers[i].y - badge_sizes[i].y * 0.5,
                    badge_sizes[i].x,
                    badge_sizes[i].y,
                );
                let rj = Rect::new(
                    badge_centers[j].x - badge_sizes[j].x * 0.5,
                    badge_centers[j].y - badge_sizes[j].y * 0.5,
                    badge_sizes[j].x,
                    badge_sizes[j].y,
                );
                if rects_overlap(ri, rj, 1.5) {
                    any_overlap = true;
                    let mut dir = badge_centers[i] - badge_centers[j];
                    if dir.length_squared() < 0.01 {
                        dir = vec2(1.0, 0.3);
                    }
                    dir = dir.normalize();
                    let push = 3.5;
                    badge_centers[i] += dir * push;
                    badge_centers[j] -= dir * push;
                }
            }
        }
        for i in 0..n {
            let max_disp = (items[i].radius * 0.65).max(16.0);
            let anchor = vec2(items[i].pos.x, items[i].pos.y - 0.10 * items[i].radius);
            let off = badge_centers[i] - anchor;
            if off.length() > max_disp {
                badge_centers[i] = anchor + off.normalize() * max_disp;
            }
            let r = clamp_rect_into(
                Rect::new(
                    badge_centers[i].x - badge_sizes[i].x * 0.5,
                    badge_centers[i].y - badge_sizes[i].y * 0.5,
                    badge_sizes[i].x,
                    badge_sizes[i].y,
                ),
                bounds,
                2.0,
            );
            badge_centers[i] = r.center();
        }
        if !any_overlap {
            break;
        }
    }

    let badges: Vec<BadgeBox> = (0..n)
        .map(|i| {
            let r = clamp_rect_into(
                Rect::new(
                    (badge_centers[i].x - badge_sizes[i].x * 0.5).round(),
                    (badge_centers[i].y - badge_sizes[i].y * 0.5).round(),
                    badge_sizes[i].x,
                    badge_sizes[i].y,
                ),
                bounds,
                2.0,
            );
            BadgeBox {
                id: items[i].id,
                rect: r,
            }
        })
        .collect();

    // 2. Priority order for labels: selected -> focused -> battle -> Large -> Medium -> Small -> Skerry -> id.
    let mut order: Vec<usize> = (0..n).collect();
    sort_by_key(&mut order, |&idx| {
        let it = &items[idx];
        (
            !it.selected,
            !it.focused,
            !it.in_battle,
            std::cmp::Reverse(it.size as u8),
            it.id,
        )
    });

    let mut labels = vec![
        LabelBox {
            id: 0,
            rect: Rect::new(0.0, 0.0, 0.0, 0.0),
            mode: LabelMode::Hidden,
        };
        n
    ];
    for (i, it) in items.iter().enumerate() {
        labels[i].id = it.id;
    }

    let mut accepted: Vec<Rect> = Vec::with_capacity(n);

    for idx in order {
        let it = &items[idx];
        let br = badges[idx].rect;
        let lh = (it.label_font_px + 4.0).round();

        let try_place = |txt: &str, extra_ring: bool, accepted: &[Rect]| -> Option<Rect> {
            let lw = (measure(txt, it.label_font_px) + 8.0).round();
            let min_x = bounds.x + 2.0;
            let max_x = (bounds.right() - 2.0 - lw).max(min_x);
            let clamp_x = |x: f32| -> f32 { x.clamp(min_x, max_x).round() };

            let bot_y = (it.pos.y + it.radius * 0.82).max(br.bottom()) + 2.0;
            let top_y = (it.pos.y - it.radius * 0.82).min(br.y) - lh - 2.0;
            let right_x = (it.pos.x + it.radius * 0.85).max(br.right()) + 3.0;
            let left_x = (it.pos.x - it.radius * 0.85).min(br.x) - lw - 3.0;
            let mid_y = (it.pos.y - lh * 0.5).round();

            let mut cands = Vec::with_capacity(if extra_ring { 12 } else { 4 });
            // (a) below, (b) above, (c) right, (d) left
            cands.push(Rect::new(clamp_x(it.pos.x - lw * 0.5), bot_y.round(), lw, lh));
            cands.push(Rect::new(clamp_x(it.pos.x - lw * 0.5), top_y.round(), lw, lh));
            cands.push(Rect::new(right_x.round(), mid_y, lw, lh));
            cands.push(Rect::new(left_x.round(), mid_y, lw, lh));

            if extra_ring {
                for dy in [bot_y + 12.0, top_y - 12.0] {
                    cands.push(Rect::new(clamp_x(it.pos.x - lw * 0.5), dy.round(), lw, lh));
                    cands.push(Rect::new(clamp_x(right_x), dy.round(), lw, lh));
                    cands.push(Rect::new(clamp_x(left_x), dy.round(), lw, lh));
                }
            }

            cands.into_iter().find(|&cand| {
                inside_bounds(cand, bounds, 2.0)
                    && badges.iter().all(|b| !rects_overlap(cand, b.rect, 1.0))
                    && accepted.iter().all(|&a| !rects_overlap(cand, a, 1.0))
            })
        };

        let force_priority = it.selected || it.focused;
        if let Some(r) = try_place(&it.name, force_priority, &accepted) {
            labels[idx] = LabelBox {
                id: it.id,
                rect: r,
                mode: LabelMode::Full,
            };
            accepted.push(r);
        } else if let Some(r) = try_place(&it.short, force_priority, &accepted) {
            labels[idx] = LabelBox {
                id: it.id,
                rect: r,
                mode: LabelMode::Short,
            };
            accepted.push(r);
        }
    }

    (badges, labels)
}

#[derive(Clone, Debug)]
pub struct PopupInput {
    pub island: usize,
    pub text: String,
}

#[allow(clippy::too_many_arguments)]
fn ring_popup_candidates(
    ix0: f32,
    iy0: f32,
    ix1: f32,
    iy1: f32,
    cx: f32,
    cy: f32,
    lw: f32,
    lh: f32,
    g: f32,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
    out: &mut Vec<Rect>,
) {
    out.clear();
    let x_left = (ix0 - g - lw).clamp(min_x, max_x).round();
    let x_right = (ix1 + g).clamp(min_x, max_x).round();
    let y_top = (iy0 - g - lh).clamp(min_y, max_y).round();
    let y_bot = (iy1 + g).clamp(min_y, max_y).round();
    let mid_x = (cx - lw * 0.5).clamp(min_x, max_x).round();
    let mid_y = (cy - lh * 0.5).clamp(min_y, max_y).round();

    let half_span_x = (mid_x - x_left).abs().max((x_right - mid_x).abs());
    let half_span_y = (mid_y - y_top).abs().max((y_bot - mid_y).abs());
    let step = if g <= 48.0 { 8.0 } else { 14.0 };
    let max_k = ((half_span_x.max(half_span_y) / step).ceil() as i32).max(0) + 1;

    let mut push_unique = |x: f32, y: f32| {
        let r = Rect::new(
            x.clamp(min_x, max_x).round(),
            y.clamp(min_y, max_y).round(),
            lw,
            lh,
        );
        if !out.contains(&r) {
            out.push(r);
        }
    };

    for k in 0..=max_k {
        let d = k as f32 * step;
        if k == 0 {
            push_unique(mid_x, y_top);
            push_unique(mid_x, y_bot);
            push_unique(x_left, mid_y);
            push_unique(x_right, mid_y);
        } else {
            for s in [-d, d] {
                let x = mid_x + s;
                if x >= x_left - step && x <= x_right + step {
                    push_unique(x.clamp(x_left, x_right), y_top);
                }
            }
            for s in [-d, d] {
                let x = mid_x + s;
                if x >= x_left - step && x <= x_right + step {
                    push_unique(x.clamp(x_left, x_right), y_bot);
                }
            }
            for s in [-d, d] {
                let y = mid_y + s;
                if y >= y_top - step && y <= y_bot + step {
                    push_unique(x_left, y.clamp(y_top, y_bot));
                }
            }
            for s in [-d, d] {
                let y = mid_y + s;
                if y >= y_top - step && y <= y_bot + step {
                    push_unique(x_right, y.clamp(y_top, y_bot));
                }
            }
        }
    }
}

/// Pure, GPU-free collision-avoiding harvest popup layout.
/// Tries placing each popup above, below, left, or right of its island (picking the first free
/// position overlapping no shown label plate, badge, or popup); if none is free, offsets it along
/// expanding rings while keeping every popup inside `bounds`.
pub fn layout_popups(
    popups: &[PopupInput],
    islands: &[(Vec2, f32)],
    badges: &[BadgeBox],
    labels: &[LabelBox],
    bounds: Rect,
    measure: &dyn Fn(&str, f32) -> f32,
) -> Vec<Rect> {
    const POP_FONT_PX: f32 = 16.0;
    const POP_H: f32 = 22.0;
    const GAPS_NEAR: [f32; 5] = [3.0, 12.0, 22.0, 34.0, 48.0];
    const GAPS_FAR: [f32; 10] = [
        68.0, 92.0, 122.0, 160.0, 210.0, 270.0, 350.0, 450.0, 580.0, 720.0,
    ];

    let m = popups.len();
    if m == 0 {
        return Vec::new();
    }

    struct Meta {
        c: Vec2,
        lw: f32,
        ix0: f32,
        iy0: f32,
        ix1: f32,
        iy1: f32,
        margin: f32,
        min_x: f32,
        max_x: f32,
        min_y: f32,
        max_y: f32,
        primaries: [Rect; 4],
        free_primaries: usize,
    }

    let static_free = |cand: Rect, margin: f32, pad: f32| -> bool {
        inside_bounds(cand, bounds, margin)
            && badges.iter().all(|b| !rects_overlap(cand, b.rect, pad))
            && labels
                .iter()
                .all(|l| l.mode == LabelMode::Hidden || !rects_overlap(cand, l.rect, pad))
    };

    let metas: Vec<Meta> = popups
        .iter()
        .map(|p| {
            let lw = (measure(&p.text, POP_FONT_PX) + 12.0).round();
            let (c, r) = islands
                .get(p.island)
                .copied()
                .unwrap_or((bounds.center(), 16.0));
            let br = badges
                .iter()
                .find(|b| b.id == p.island)
                .map(|b| b.rect)
                .unwrap_or(Rect::new(c.x, c.y, 0.0, 0.0));
            let ix0 = (c.x - r).min(br.x);
            let ix1 = (c.x + r).max(br.right());
            let iy0 = (c.y - r).min(br.y);
            let iy1 = (c.y + r).max(br.bottom());
            let margin = if bounds.w >= lw + 4.0 && bounds.h >= POP_H + 4.0 {
                2.0
            } else {
                0.0
            };
            let min_x = (bounds.x + margin).round();
            let max_x = (bounds.right() - margin - lw).max(min_x).round();
            let min_y = (bounds.y + margin).round();
            let max_y = (bounds.bottom() - margin - POP_H).max(min_y).round();
            let mid_x = (c.x - lw * 0.5).clamp(min_x, max_x).round();
            let mid_y = (c.y - POP_H * 0.5).clamp(min_y, max_y).round();
            // (1) above, (2) below, (3) left, (4) right
            let primaries = [
                Rect::new(mid_x, (iy0 - 3.0 - POP_H).round(), lw, POP_H),
                Rect::new(mid_x, (iy1 + 3.0).round(), lw, POP_H),
                Rect::new((ix0 - 4.0 - lw).round(), mid_y, lw, POP_H),
                Rect::new((ix1 + 4.0).round(), mid_y, lw, POP_H),
            ];
            let free_primaries = primaries
                .iter()
                .filter(|&&cand| static_free(cand, margin, 2.0))
                .count();
            Meta {
                c,
                lw,
                ix0,
                iy0,
                ix1,
                iy1,
                margin,
                min_x,
                max_x,
                min_y,
                max_y,
                primaries,
                free_primaries,
            }
        })
        .collect();

    let mut order: Vec<usize> = (0..m).collect();
    sort_by_key(&mut order, |&i| (metas[i].free_primaries, i));

    let mut out = vec![Rect::new(0.0, 0.0, 0.0, 0.0); m];
    let mut placed: Vec<Rect> = Vec::with_capacity(m);
    let mut ring_buf: Vec<Rect> = Vec::with_capacity(64);

    for idx in order {
        let meta = &metas[idx];
        let is_free = |cand: Rect, pad: f32, avoid_land: bool, placed: &[Rect]| -> bool {
            static_free(cand, meta.margin, pad)
                && placed.iter().all(|&p| !rects_overlap(cand, p, pad))
                && (!avoid_land
                    || islands.iter().all(|&(oc, orad)| {
                        let hr = orad * 0.65;
                        !rects_overlap(
                            cand,
                            Rect::new(oc.x - hr, oc.y - hr, hr * 2.0, hr * 2.0),
                            0.0,
                        )
                    }))
        };

        // 1. Try above, below, left, right first (preferring open water when multiple are free).
        let mut chosen = meta
            .primaries
            .iter()
            .copied()
            .find(|&cand| is_free(cand, 2.0, true, &placed))
            .or_else(|| {
                meta.primaries
                    .iter()
                    .copied()
                    .find(|&cand| is_free(cand, 2.0, false, &placed))
            });

        // 2. If none of the 4 cardinal slots is free, offset outward along near then far rings.
        if chosen.is_none() {
            'search: for pad in [2.0, 0.5] {
                for gaps in [&GAPS_NEAR[..], &GAPS_FAR[..]] {
                    for avoid_land in [true, false] {
                        for &g in gaps {
                            ring_popup_candidates(
                                meta.ix0,
                                meta.iy0,
                                meta.ix1,
                                meta.iy1,
                                meta.c.x,
                                meta.c.y,
                                meta.lw,
                                POP_H,
                                g,
                                meta.min_x,
                                meta.max_x,
                                meta.min_y,
                                meta.max_y,
                                &mut ring_buf,
                            );
                            if let Some(&cand) = ring_buf
                                .iter()
                                .find(|&&cand| is_free(cand, pad, avoid_land, &placed))
                            {
                                chosen = Some(cand);
                                break 'search;
                            }
                        }
                    }
                }
            }
        }

        // 3. Ultimate fallback (only reachable if bounds is artificially packed): stay inside bounds
        // with minimum overlaps.
        let final_rect = chosen.unwrap_or_else(|| {
            let mut best = clamp_rect_into(meta.primaries[0], bounds, meta.margin);
            let mut best_pen = i32::MAX;
            for &g in GAPS_NEAR.iter().chain(GAPS_FAR.iter()) {
                ring_popup_candidates(
                    meta.ix0,
                    meta.iy0,
                    meta.ix1,
                    meta.iy1,
                    meta.c.x,
                    meta.c.y,
                    meta.lw,
                    POP_H,
                    g,
                    meta.min_x,
                    meta.max_x,
                    meta.min_y,
                    meta.max_y,
                    &mut ring_buf,
                );
                for &cand in &ring_buf {
                    let clamped = clamp_rect_into(cand, bounds, meta.margin);
                    let mut pen = 0i32;
                    for &pp in &placed {
                        if rects_overlap(clamped, pp, 0.0) {
                            pen += 100;
                        }
                    }
                    for bb in badges {
                        if rects_overlap(clamped, bb.rect, 0.0) {
                            pen += 40;
                        }
                    }
                    for lb in labels {
                        if lb.mode != LabelMode::Hidden && rects_overlap(clamped, lb.rect, 0.0) {
                            pen += 20;
                        }
                    }
                    if pen < best_pen {
                        best_pen = pen;
                        best = clamped;
                    }
                }
            }
            best
        });

        out[idx] = final_rect;
        placed.push(final_rect);
    }

    out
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

#[derive(Clone, Debug)]
pub struct LaneHighlightInfo {
    pub from: usize,
    pub to: usize,
    pub kind: &'static str,  // "attack" | "move" | "full"
    pub style: &'static str, // "solid" | "dashed"
}

pub struct MapDrawState<'a> {
    pub gs: &'a GameState,
    pub geom: &'a TerrainGeom,
    pub view: MapView,
    pub zoom_bucket: u8,
    pub selected: Option<usize>,
    pub cursor: Option<usize>,
    pub focused_island: Option<usize>,
    pub battle_pair: Option<(usize, usize)>,
    pub popups: &'a [FloatingPopup],
    pub highlight: Option<&'a ActionHighlight>,
    pub time: f32,
    pub waves_frozen: bool,
    pub backdrop_only: bool,
}

/// Compute active Conquer lane highlights without needing to draw (used by both renderer and snapshot telemetry).
pub fn compute_lane_highlights(gs: &GameState, selected: Option<usize>) -> Vec<LaneHighlightInfo> {
    let mut out = Vec::new();
    let pid = gs.current as u8;
    if gs.current != 0 || gs.phase != Phase::Conquer || gs.pending_move.is_some() {
        return out;
    }
    let Some(sel) = selected else {
        return out;
    };
    if sel >= gs.map.len() || gs.islands[sel].owner != Some(pid) || gs.islands[sel].units < 2 {
        return out;
    }
    for &nb in gs.map.neighbors(sel) {
        if gs.islands[nb].owner != Some(pid) {
            out.push(LaneHighlightInfo {
                from: sel,
                to: nb,
                kind: "attack",
                style: "solid",
            });
        } else if gs.islands[nb].units >= gs.capacity(nb) {
            out.push(LaneHighlightInfo {
                from: sel,
                to: nb,
                kind: "full",
                style: "dashed",
            });
        } else {
            out.push(LaneHighlightInfo {
                from: sel,
                to: nb,
                kind: "move",
                style: "dashed",
            });
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn compute_map_labels(
    ui: &Ui,
    layout: &Layout,
    gs: &GameState,
    view: MapView,
    selected: Option<usize>,
    cursor: Option<usize>,
    focused_island: Option<usize>,
    battle_pair: Option<(usize, usize)>,
) -> (Vec<BadgeBox>, Vec<LabelBox>) {
    let phone = layout.map_rect.w < 620.0;
    let label_px = if phone { 14.0 } else { 16.0 };
    let badge_px = if phone { 15.0 } else { 16.0 };
    let pm_pair = gs.pending_move.map(|pm| (pm.from, pm.to));

    let inputs: Vec<LabelInput> = (0..gs.map.len())
        .map(|id| {
            let def = &gs.map.islands[id];
            let ist = gs.islands[id];
            let in_pm = pm_pair.is_some_and(|(a, b)| a == id || b == id);
            let is_sel = selected == Some(id) || in_pm;
            let is_foc = focused_island == Some(id) || cursor == Some(id);
            let in_bat = battle_pair.is_some_and(|(a, b)| a == id || b == id) || in_pm;
            let cap = def.size.capacity();
            let badge_text = match ist.owner {
                Some(o) => {
                    let ch = gs.players.get(o as usize).map(|p| p.badge).unwrap_or('?');
                    if is_sel || is_foc {
                        format!("{ch} {}/{cap}", ist.units)
                    } else {
                        format!("{ch} {}", ist.units)
                    }
                }
                None => {
                    if is_sel || is_foc {
                        format!("· {}/{cap}", ist.units)
                    } else {
                        format!("· {}", ist.units)
                    }
                }
            };
            LabelInput {
                id,
                pos: layout.island_pos(&gs.map, id, view),
                radius: layout.island_visual_radius(&gs.map, id, view),
                size: def.size,
                name: def.name.clone(),
                short: def.short.clone(),
                badge_text,
                badge_font_px: badge_px,
                label_font_px: label_px,
                selected: is_sel,
                focused: is_foc,
                in_battle: in_bat,
            }
        })
        .collect();

    layout_labels(&inputs, layout.map_rect, &|txt, sz| {
        if (sz - badge_px).abs() < 0.25 && (txt.starts_with(['Y', 'K', 'S', 'O', '·'])) {
            ui.text_size_bold(txt, sz).x
        } else {
            ui.text_size(txt, sz).x
        }
    })
}

pub fn compute_map_popups(
    ui: &Ui,
    layout: &Layout,
    map: &MapDef,
    view: MapView,
    popups: &[FloatingPopup],
    badges: &[BadgeBox],
    labels: &[LabelBox],
) -> Vec<Rect> {
    if popups.is_empty() {
        return Vec::new();
    }
    let islands: Vec<(Vec2, f32)> = (0..map.len())
        .map(|id| {
            (
                layout.island_pos(map, id, view),
                layout.island_visual_radius(map, id, view),
            )
        })
        .collect();
    let inputs: Vec<PopupInput> = popups
        .iter()
        .map(|p| PopupInput {
            island: p.island,
            text: format!("+{} {}", p.amount, p.good.name()),
        })
        .collect();
    layout_popups(&inputs, &islands, badges, labels, layout.map_rect, &|txt, sz| {
        ui.text_size(txt, sz).x
    })
}

pub fn draw_map(
    ui: &mut Ui,
    cache: &mut TerrainCache,
    layout: &Layout,
    st: &MapDrawState,
) {
    let mr = layout.map_rect;
    let theme = ui.theme;
    let map = &st.gs.map;
    let n = map.len();

    // Build/update terrain render target BEFORE enabling screen-space scissor so glScissor
    // never clips the offscreen FBO during cache generation.
    let dpi = ui.dpi;
    cache.prepare(st.geom, map, layout, dpi, &theme, st.zoom_bucket);

    // Clip map rendering strictly to `layout.map_rect` so zoomed terrain never bleeds into side docks.
    unsafe {
        get_internal_gl().flush();
        get_internal_gl().quad_gl.scissor(Some((
            (mr.x * dpi).round() as i32,
            (mr.y * dpi).round() as i32,
            (mr.w * dpi).round().max(1.0) as i32,
            (mr.h * dpi).round().max(1.0) as i32,
        )));
    }

    // Layers 1..5: Cached procedural archipelago terrain
    cache.blit(layout, st.view);

    // Layer 6: Animated (or reduced-motion static) deep-water waves
    draw_waves(st.geom, layout, st.view, &theme, st.time, st.waves_frozen);

    if st.backdrop_only {
        unsafe {
            get_internal_gl().flush();
            get_internal_gl().quad_gl.scissor(None);
        }
        return;
    }

    // Layer 7: Dynamic tactical attack/move lanes & active battle/AI beam
    let lanes_hl = compute_lane_highlights(st.gs, st.selected);
    for hl in &lanes_hl {
        let pa = layout.island_pos(map, hl.from, st.view);
        let pb = layout.island_pos(map, hl.to, st.view);
        let ra = layout.island_visual_radius(map, hl.from, st.view);
        let rb = layout.island_visual_radius(map, hl.to, st.view);
        let delta = pb - pa;
        let len = delta.length();
        if len <= 8.0 {
            continue;
        }
        let dir = delta / len;
        let ang_ab = delta.y.atan2(delta.x);
        let ang_ba = (-delta.y).atan2(-delta.x);
        let t0 = ra * outline_rho_at(&st.geom.outlines[hl.from], ang_ab) * 1.15;
        let t1 = (len - rb * outline_rho_at(&st.geom.outlines[hl.to], ang_ba) * 1.15).max(t0);
        let p0 = pa + dir * t0;
        let p1 = pa + dir * t1;
        let mid = (p0 + p1) * 0.5;
        let span = (t1 - t0).max(0.0);

        let lane_halo = if theme.dark {
            Color::new(0.01, 0.04, 0.09, 0.85)
        } else {
            Color::new(1.0, 1.0, 1.0, 0.88)
        };
        match hl.kind {
            "attack" => {
                draw_line(p0.x, p0.y, p1.x, p1.y, 6.4, lane_halo);
                draw_line(p0.x, p0.y, p1.x, p1.y, 4.0, theme.red);
                // Contrasting halo + red dashed target ring around destination
                draw_dashed_ring(pb, rb * 1.26, 14, 4.6, lane_halo);
                draw_dashed_ring(pb, rb * 1.26, 14, 2.6, theme.red);
                // Midpoint plate with crossed-swords icon (+ "Attack" when space allows)
                let show_word = span >= 78.0;
                let tw = if show_word {
                    ui.text_size_bold("Attack", 14.0).x + 22.0
                } else {
                    20.0
                };
                let pr = Rect::new((mid.x - tw * 0.5).round(), (mid.y - 10.0).round(), tw, 20.0);
                ui.plate(pr, theme.label_plate, Some(theme.red));
                if show_word {
                    draw_swords_icon(pr.x + 10.0, mid.y, 5.5, theme.red);
                    ui.text_bold("Attack", pr.x + 18.0, mid.y, 14.0, theme.ink, Align::Left);
                } else {
                    draw_swords_icon(mid.x, mid.y, 5.8, theme.red);
                }
            }
            "move" => {
                draw_dashed_segment(p0, p1, 5.2, lane_halo, 8.0, 5.0);
                draw_dashed_segment(p0, p1, 3.0, theme.green, 8.0, 5.0);
                // Directional chevrons every ~18 px
                let perp = vec2(-dir.y, dir.x);
                let mut ct = 16.0;
                while ct + 10.0 < span {
                    let cp = p0 + dir * ct;
                    draw_line(
                        cp.x - dir.x * 4.5 + perp.x * 4.0,
                        cp.y - dir.y * 4.5 + perp.y * 4.0,
                        cp.x,
                        cp.y,
                        2.2,
                        theme.green,
                    );
                    draw_line(
                        cp.x - dir.x * 4.5 - perp.x * 4.0,
                        cp.y - dir.y * 4.5 - perp.y * 4.0,
                        cp.x,
                        cp.y,
                        2.2,
                        theme.green,
                    );
                    ct += 18.0;
                }
                let show_word = span >= 70.0;
                let tw = if show_word {
                    ui.text_size_bold("Move", 14.0).x + 22.0
                } else {
                    20.0
                };
                let pr = Rect::new((mid.x - tw * 0.5).round(), (mid.y - 10.0).round(), tw, 20.0);
                ui.plate(pr, theme.label_plate, Some(theme.green));
                if show_word {
                    draw_arrow_icon(pr.x + 10.0, mid.y, dir, 5.2, theme.green);
                    ui.text_bold("Move", pr.x + 18.0, mid.y, 14.0, theme.ink, Align::Left);
                } else {
                    draw_arrow_icon(mid.x, mid.y, dir, 5.5, theme.green);
                }
            }
            _ => {
                draw_dashed_segment(p0, p1, 2.5, theme.ink_dim, 6.0, 6.0);
                let tw = ui.text_size("Full", 14.0).x + 10.0;
                let pr = Rect::new((mid.x - tw * 0.5).round(), (mid.y - 10.0).round(), tw, 20.0);
                ui.plate(pr, theme.label_plate, Some(theme.border));
                ui.text("Full", mid.x, mid.y, 14.0, theme.ink_dim, Align::Center);
            }
        }
    }

    // Active post-conquest troop transfer corridor when `pending_move` is open (shoreline-to-shoreline arrow, never overlapping labels)
    if let Some(pm) = st.gs.pending_move {
        if pm.from < n && pm.to < n {
            let pa = layout.island_pos(map, pm.from, st.view);
            let pb = layout.island_pos(map, pm.to, st.view);
            let ra = layout.island_visual_radius(map, pm.from, st.view);
            let rb = layout.island_visual_radius(map, pm.to, st.view);
            let delta = pb - pa;
            let len = delta.length();
            if len > 8.0 {
                let dir = delta / len;
                let perp = vec2(-dir.y, dir.x);
                let ang_ab = delta.y.atan2(delta.x);
                let ang_ba = (-delta.y).atan2(-delta.x);
                let t0 = ra * outline_rho_at(&st.geom.outlines[pm.from], ang_ab) * 1.24;
                let t1 =
                    (len - rb * outline_rho_at(&st.geom.outlines[pm.to], ang_ba) * 1.26).max(t0);
                let p0 = pa + dir * t0;
                let p1 = pa + dir * t1;
                let halo = if theme.dark {
                    Color::new(0.01, 0.04, 0.09, 0.88)
                } else {
                    Color::new(1.0, 1.0, 1.0, 0.92)
                };
                draw_line(p0.x, p0.y, p1.x, p1.y, 7.0, halo);
                draw_line(p0.x, p0.y, p1.x, p1.y, 4.2, theme.green);
                let tip = p0.lerp(p1, 0.62);
                draw_triangle(
                    tip + dir * 9.5,
                    tip - dir * 7.5 + perp * 7.2,
                    tip - dir * 7.5 - perp * 7.2,
                    halo,
                );
                draw_triangle(
                    tip + dir * 8.0,
                    tip - dir * 6.2 + perp * 5.8,
                    tip - dir * 6.2 - perp * 5.8,
                    theme.green,
                );
            }
        }
    } else if let Some(hl) = st.highlight {
        if hl.from < n && hl.to < n {
            let pa = layout.island_pos(map, hl.from, st.view);
            let pb = layout.island_pos(map, hl.to, st.view);
            let col = if hl.attack { theme.red } else { theme.accent };
            draw_line(pa.x, pa.y, pb.x, pb.y, 4.5, col);
            let dir = (pb - pa).normalize_or_zero();
            let perp = vec2(-dir.y, dir.x);
            let tip = pa.lerp(pb, 0.68);
            draw_triangle(
                tip + dir * 8.5,
                tip - dir * 7.0 + perp * 6.5,
                tip - dir * 7.0 - perp * 6.5,
                col,
            );
        }
    }

    // Layer 8 & 10: Saturated island land tint, bold shore bands, geometric patterns, pennants, and selection rings
    let pm_pair = st.gs.pending_move.map(|pm| (pm.from, pm.to));
    for id in 0..n {
        let ist = st.gs.islands[id];
        let c = layout.island_pos(map, id, st.view);
        let r = layout.island_visual_radius(map, id, st.view);
        let out = &st.geom.outlines[id];
        let hit = layout.island_hit_rect(map, id, st.view);
        ui.register_target(&format!("island_{id}"), hit);

        let owner_col = theme.player_color(ist.owner);
        let in_pm = pm_pair.is_some_and(|(a, b)| a == id || b == id);
        let is_sel = st.selected == Some(id) || in_pm;

        // Distinct beacon selection ring (white+gold/navy dual ring outside shore band so it never confuses with Blue/Red seats)
        let sel_outer = if theme.dark {
            Color::new(1.0, 0.94, 0.52, 1.0)
        } else {
            Color::new(0.04, 0.12, 0.22, 0.96)
        };
        let sel_inner = if theme.dark {
            Color::new(0.02, 0.06, 0.12, 0.92)
        } else {
            Color::new(1.0, 0.92, 0.36, 1.0)
        };
        if is_sel {
            let pulse = if st.waves_frozen {
                1.0
            } else {
                0.75 + 0.25 * (st.time * 4.5).sin()
            };
            draw_star_poly(
                c,
                out,
                r * 1.25,
                Color::new(1.0, 0.94, 0.45, (if theme.dark { 0.18 } else { 0.26 }) * pulse),
            );
            draw_star_outline(c, out, r * 1.22, 5.0, sel_inner);
            draw_star_outline(c, out, r * 1.22, 2.6, sel_outer);
        } else if st.cursor == Some(id) && st.focused_island != Some(id) {
            draw_star_outline(c, out, r * 1.21, 3.8, sel_inner);
            draw_star_outline(c, out, r * 1.21, 2.0, sel_outer);
        }

        // Ownership land tint (~44-48% alpha) + thick shore band + secondary pattern (Neutral stays untinted stone)
        if ist.owner.is_some() {
            let tint = theme.player_tint(ist.owner);
            draw_star_poly(c, out, r * 1.04, tint);

            let casing = if theme.dark {
                Color::new(0.02, 0.05, 0.10, 0.88)
            } else {
                Color::new(1.0, 1.0, 1.0, 0.85)
            };
            draw_star_outline(
                c,
                out,
                r * 1.10,
                if is_sel { 6.6 } else { 5.8 },
                casing,
            );
            draw_star_outline(
                c,
                out,
                r * 1.10,
                if is_sel { 4.6 } else { 3.8 },
                owner_col,
            );
            draw_star_outline(
                c,
                out,
                r * 1.01,
                2.0,
                Color::new(tint.r, tint.g, tint.b, 0.85),
            );
            draw_owner_pattern_organic(c, r, out, ist.owner, owner_col, casing);

            // Upper-right shore pennant flag
            let fang = -std::f32::consts::FRAC_PI_4 * 0.85;
            let frho = outline_rho_at(out, fang);
            let base = c + vec2(fang.cos(), fang.sin()) * (r * frho * 0.92);
            let pole_top = base + vec2(0.0, -12.0);
            let pole_col = if theme.dark { WHITE } else { theme.ink };
            draw_line(base.x, base.y, pole_top.x, pole_top.y, 1.8, pole_col);
            draw_triangle(
                pole_top + vec2(-0.6, -0.8),
                pole_top + vec2(11.4, 3.8),
                pole_top + vec2(-0.6, 8.2),
                casing,
            );
            draw_triangle(
                pole_top,
                pole_top + vec2(10.5, 3.8),
                pole_top + vec2(0.0, 7.5),
                owner_col,
            );
        } else {
            draw_dashed_outline(c, out, r * 1.08, 1.7, owner_col);
        }
    }

    // Layer 9: Collision-avoided unit badges and island name plates
    let (badges, labels) = compute_map_labels(
        ui,
        layout,
        st.gs,
        st.view,
        st.selected,
        st.cursor,
        st.focused_island,
        st.battle_pair,
    );
    let phone = mr.w < 620.0;
    let label_px = if phone { 14.0 } else { 16.0 };
    let badge_px = if phone { 15.0 } else { 16.0 };

    for lb in &labels {
        if lb.mode == LabelMode::Hidden {
            continue;
        }
        let def = &map.islands[lb.id];
        let txt = match lb.mode {
            LabelMode::Full => def.name.as_str(),
            LabelMode::Short => def.short.as_str(),
            LabelMode::Hidden => continue,
        };
        let edge = if theme.dark { None } else { Some(theme.border) };
        ui.plate(lb.rect, theme.label_plate, edge);
        ui.text(
            txt,
            lb.rect.x + lb.rect.w * 0.5,
            lb.rect.y + lb.rect.h * 0.5,
            label_px,
            theme.ink,
            Align::Center,
        );
    }

    for bb in &badges {
        let id = bb.id;
        let def = &map.islands[id];
        let ist = st.gs.islands[id];
        let in_pm = pm_pair.is_some_and(|(a, b)| a == id || b == id);
        let is_sel = st.selected == Some(id) || in_pm;
        let is_foc = st.focused_island == Some(id) || st.cursor == Some(id);
        let cap = def.size.capacity();
        let txt = match ist.owner {
            Some(o) => {
                let ch = st
                    .gs
                    .players
                    .get(o as usize)
                    .map(|p| p.badge)
                    .unwrap_or('?');
                if is_sel || is_foc {
                    format!("{ch} {}/{cap}", ist.units)
                } else {
                    format!("{ch} {}", ist.units)
                }
            }
            None => {
                if is_sel || is_foc {
                    format!("· {}/{cap}", ist.units)
                } else {
                    format!("· {}", ist.units)
                }
            }
        };
        let fill = theme.player_color(ist.owner);
        let ink = theme.player_badge_ink(ist.owner);
        let halo = if theme.dark {
            Color::new(0.0, 0.0, 0.0, 0.82)
        } else {
            Color::new(1.0, 1.0, 1.0, 0.90)
        };
        ui.seat_badge_plate(bb.rect, ist.owner, fill, halo);
        ui.text_bold(
            &txt,
            bb.rect.x + bb.rect.w * 0.5,
            bb.rect.y + bb.rect.h * 0.5,
            badge_px,
            ink,
            Align::Center,
        );
    }

    if let Some(fid) = st.focused_island {
        if fid < n {
            focus_ring(layout.island_hit_rect(map, fid, st.view), theme.dark);
        }
    }

    // Layer 11: Floating "+N Good" production popups (>= 16 px text on a solid plate),
    // placed around each producing island to avoid covering badges, shown labels, or other popups.
    let popup_rects = compute_map_popups(ui, layout, map, st.view, st.popups, &badges, &labels);
    let mut drawn_popups = popup_rects.clone();
    for (i, (pop, &base_pr)) in st.popups.iter().zip(popup_rects.iter()).enumerate() {
        if pop.island >= n {
            continue;
        }
        let prog = (1.0 - pop.t / 1.7).clamp(0.0, 1.0);
        let alpha = (1.0 - prog * prog).clamp(0.0, 1.0);
        let max_drift = if st.waves_frozen {
            0
        } else {
            (prog * 8.0).round() as i32
        };
        let mut best_pr = base_pr;
        for d in (1..=max_drift).rev() {
            let cand = Rect::new(base_pr.x, base_pr.y - d as f32, base_pr.w, base_pr.h);
            let ok = inside_bounds(cand, mr, 2.0)
                && badges.iter().all(|b| !rects_overlap(cand, b.rect, 1.0))
                && labels
                    .iter()
                    .all(|l| l.mode == LabelMode::Hidden || !rects_overlap(cand, l.rect, 1.0))
                && drawn_popups
                    .iter()
                    .enumerate()
                    .all(|(j, &other)| j == i || !rects_overlap(cand, other, 1.0));
            if ok {
                best_pr = cand;
                break;
            }
        }
        drawn_popups[i] = best_pr;

        let label = format!("+{} {}", pop.amount, pop.good.name());
        let pop_sz = 16.0;
        let bg = Color::new(theme.panel.r, theme.panel.g, theme.panel.b, 0.96 * alpha);
        let edge = Color::new(theme.gold.r, theme.gold.g, theme.gold.b, alpha);
        ui.plate(best_pr, bg, Some(edge));
        ui.text(
            &label,
            best_pr.x + best_pr.w * 0.5,
            best_pr.y + best_pr.h * 0.5,
            pop_sz,
            Color::new(theme.ink.r, theme.ink.g, theme.ink.b, alpha),
            Align::Center,
        );
    }

    unsafe {
        get_internal_gl().flush();
        get_internal_gl().quad_gl.scissor(None);
    }
}

fn draw_owner_pattern_organic(
    c: Vec2,
    r: f32,
    outline: &[(f32, f32)],
    owner: Option<u8>,
    col: Color,
    halo: Color,
) {
    match owner {
        Some(0) => {
            // You: high-contrast inner double ring
            draw_star_outline(c, outline, r * 0.88, 3.6, halo);
            draw_star_outline(c, outline, r * 0.88, 2.0, col);
        }
        Some(1) => {
            // Kari: 8 bold outward coastline spikes
            for i in 0..8 {
                let a = std::f32::consts::FRAC_PI_8 + i as f32 * (std::f32::consts::TAU / 8.0);
                let rho = outline_rho_at(outline, a);
                let dir = vec2(a.cos(), a.sin());
                let p0 = c + dir * (r * rho * 1.08);
                let p1 = c + dir * (r * rho * 1.25 + 3.0);
                draw_line(p0.x, p0.y, p1.x, p1.y, 4.4, halo);
                draw_line(p0.x, p0.y, p1.x, p1.y, 2.6, col);
            }
        }
        Some(2) => {
            // Signe: 8 bold coastal beads
            for i in 0..8 {
                let a = i as f32 * (std::f32::consts::TAU / 8.0);
                let rho = outline_rho_at(outline, a);
                let p = c + vec2(a.cos(), a.sin()) * (r * rho * 1.18 + 1.8);
                draw_circle(p.x, p.y, 3.8, halo);
                draw_circle(p.x, p.y, 2.7, col);
            }
        }
        Some(3) => {
            // Olof: 6 bold tangent bars
            for i in 0..6 {
                let a = i as f32 * (std::f32::consts::TAU / 6.0);
                let rho = outline_rho_at(outline, a);
                let dir = vec2(a.cos(), a.sin());
                let perp = vec2(-dir.y, dir.x);
                let p = c + dir * (r * rho * 1.18 + 1.8);
                draw_line(
                    p.x - perp.x * 4.5,
                    p.y - perp.y * 4.5,
                    p.x + perp.x * 4.5,
                    p.y + perp.y * 4.5,
                    4.4,
                    halo,
                );
                draw_line(
                    p.x - perp.x * 4.2,
                    p.y - perp.y * 4.2,
                    p.x + perp.x * 4.2,
                    p.y + perp.y * 4.2,
                    2.6,
                    col,
                );
            }
        }
        _ => {}
    }
}

fn draw_dashed_outline(c: Vec2, outline: &[(f32, f32)], scale: f32, thickness: f32, col: Color) {
    let k = outline.len();
    for i in (0..k).step_by(2) {
        let a = outline[i];
        let b = outline[(i + 1) % k];
        draw_line(
            c.x + a.0 * scale,
            c.y + a.1 * scale,
            c.x + b.0 * scale,
            c.y + b.1 * scale,
            thickness,
            col,
        );
    }
}

fn draw_dashed_ring(c: Vec2, radius: f32, segments: usize, thickness: f32, col: Color) {
    for i in 0..segments {
        let a0 = (i as f32 / segments as f32) * std::f32::consts::TAU;
        let a1 = ((i as f32 + 0.55) / segments as f32) * std::f32::consts::TAU;
        draw_line(
            c.x + a0.cos() * radius,
            c.y + a0.sin() * radius,
            c.x + a1.cos() * radius,
            c.y + a1.sin() * radius,
            thickness,
            col,
        );
    }
}

fn draw_dashed_segment(a: Vec2, b: Vec2, thickness: f32, color: Color, dash: f32, gap: f32) {
    let delta = b - a;
    let len = delta.length();
    if len <= 1.0 {
        return;
    }
    let dir = delta / len;
    let mut t = 0.0;
    while t < len {
        let t1 = (t + dash).min(len);
        let p0 = a + dir * t;
        let p1 = a + dir * t1;
        draw_line(p0.x, p0.y, p1.x, p1.y, thickness, color);
        t += dash + gap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapId;
    use crate::maps::build_map;

    fn build_kvarken_inputs(bounds: Rect, selected: Option<usize>) -> Vec<LabelInput> {
        let map = build_map(MapId::Kvarken);
        let base_r = ((bounds.w.min(bounds.h) * 0.62 / (map.len() as f32).sqrt()) * 0.5)
            .clamp(13.5, 36.0);
        let pad_x = (bounds.w * 0.05).clamp(16.0, 36.0);
        let pad_top = (bounds.h * 0.04).clamp(14.0, 28.0);
        let pad_bot = (bounds.h * 0.065).clamp(22.0, 40.0);
        let iw = bounds.w - pad_x * 2.0;
        let ih = bounds.h - pad_top - pad_bot;

        map.islands
            .iter()
            .map(|d| {
                let is_sel = selected == Some(d.id);
                LabelInput {
                    id: d.id,
                    pos: vec2(bounds.x + pad_x + d.u * iw, bounds.y + pad_top + d.v * ih),
                    radius: base_r * d.size.visual_scale(),
                    size: d.size,
                    name: d.name.clone(),
                    short: d.short.clone(),
                    badge_text: if is_sel { "Y 4/9".into() } else { "Y 4".into() },
                    badge_font_px: 15.0,
                    label_font_px: 14.0,
                    selected: is_sel,
                    focused: false,
                    in_battle: false,
                }
            })
            .collect()
    }

    #[test]
    fn test_u_t3_layout_labels_kvarken_360x420_no_overlaps() {
        let bounds = Rect::new(0.0, 88.0, 360.0, 420.0);
        let inputs = build_kvarken_inputs(bounds, None);
        // Realistic monospace measure (~7.4 px per char at 14px)
        let measure = |s: &str, sz: f32| -> f32 { s.chars().count() as f32 * (sz * 0.52) };
        let (badges, labels) = layout_labels(&inputs, bounds, &measure);

        assert_eq!(badges.len(), 20);
        assert_eq!(labels.len(), 20);

        for b in &badges {
            assert!(
                inside_bounds(b.rect, bounds, 0.0),
                "badge {} outside bounds: {:?}",
                b.id,
                b.rect
            );
        }
        for i in 0..badges.len() {
            for j in (i + 1)..badges.len() {
                assert!(
                    !rects_overlap(badges[i].rect, badges[j].rect, 0.0),
                    "badges {i} and {j} overlap"
                );
            }
        }

        let shown: Vec<&LabelBox> = labels
            .iter()
            .filter(|l| l.mode != LabelMode::Hidden)
            .collect();
        assert!(
            shown.len() >= 12,
            "expected >= 60% (12/20) labels shown, got {}",
            shown.len()
        );

        for l in &shown {
            assert!(
                inside_bounds(l.rect, bounds, 0.0),
                "label {} outside bounds: {:?}",
                l.id,
                l.rect
            );
            for b in &badges {
                assert!(
                    !rects_overlap(l.rect, b.rect, 0.0),
                    "label {} overlaps badge {}",
                    l.id,
                    b.id
                );
            }
        }
        for i in 0..shown.len() {
            for j in (i + 1)..shown.len() {
                assert!(
                    !rects_overlap(shown[i].rect, shown[j].rect, 0.0),
                    "labels {} and {} overlap",
                    shown[i].id,
                    shown[j].id
                );
            }
        }
    }

    #[test]
    fn test_u_t4_layout_labels_selected_island_gets_full_when_crowded() {
        let bounds = Rect::new(0.0, 88.0, 360.0, 340.0); // even shorter crowded chart
        let measure = |s: &str, sz: f32| -> f32 { s.chars().count() as f32 * (sz * 0.52) };
        for sel in 0..20 {
            let inputs = build_kvarken_inputs(bounds, Some(sel));
            let (_badges, labels) = layout_labels(&inputs, bounds, &measure);
            assert_eq!(
                labels[sel].mode,
                LabelMode::Full,
                "selected island {sel} did not get Full label"
            );
        }
    }

    #[test]
    fn test_layout_labels_porvoo_pettu_helsinki_portrait_no_overlaps() {
        let measure = |s: &str, sz: f32| -> f32 { s.chars().count() as f32 * (sz * 0.52) };
        for (sw, sh) in [(360.0, 780.0), (412.0, 915.0)] {
            let layout = Layout::compute(sw, sh, 176.0, None);
            for mid in [MapId::Porvoo, MapId::Pettu, MapId::HelsinkiPorvoo] {
                let map = build_map(mid);
                let build_inputs = |selected: Option<usize>| -> Vec<LabelInput> {
                    map.islands
                        .iter()
                        .map(|d| {
                            let is_sel = selected == Some(d.id);
                            LabelInput {
                                id: d.id,
                                pos: layout.island_pos(&map, d.id, MapView::default()),
                                radius: layout.island_visual_radius(&map, d.id, MapView::default()),
                                size: d.size,
                                name: d.name.clone(),
                                short: d.short.clone(),
                                badge_text: if is_sel { "Y 4/9".into() } else { "Y 4".into() },
                                badge_font_px: 15.0,
                                label_font_px: 14.0,
                                selected: is_sel,
                                focused: false,
                                in_battle: false,
                            }
                        })
                        .collect()
                };
                let (badges, labels) = layout_labels(&build_inputs(None), layout.map_rect, &measure);
                assert_eq!(badges.len(), map.len());
                for b in &badges {
                    assert!(inside_bounds(b.rect, layout.map_rect, 0.0));
                }
                for i in 0..badges.len() {
                    for j in (i + 1)..badges.len() {
                        assert!(!rects_overlap(badges[i].rect, badges[j].rect, 0.0));
                    }
                }
                let shown: Vec<&LabelBox> = labels
                    .iter()
                    .filter(|l| l.mode != LabelMode::Hidden)
                    .collect();
                assert!(
                    shown.len() * 4 >= map.len() * 3,
                    "{mid:?} at {sw}x{sh}: too few labels shown ({}/{})",
                    shown.len(),
                    map.len()
                );
                for l in &shown {
                    assert!(inside_bounds(l.rect, layout.map_rect, 0.0));
                    for b in &badges {
                        assert!(!rects_overlap(l.rect, b.rect, 0.0));
                    }
                }
                for i in 0..shown.len() {
                    for j in (i + 1)..shown.len() {
                        assert!(!rects_overlap(shown[i].rect, shown[j].rect, 0.0));
                    }
                }
                for sel in 0..map.len() {
                    let (_b, lbls) =
                        layout_labels(&build_inputs(Some(sel)), layout.map_rect, &measure);
                    assert_eq!(lbls[sel].mode, LabelMode::Full);
                }
            }
        }
    }

    #[test]
    fn test_layout_popups_avoid_labels_badges_and_popups_all_maps_viewports() {
        let measure = |s: &str, sz: f32| -> f32 { s.chars().count() as f32 * (sz * 0.52) };
        let viewports = [
            (360.0, 780.0),
            (412.0, 915.0),
            (768.0, 1024.0),
            (844.0, 390.0),
            (1280.0, 800.0),
        ];
        let map_ids = [
            MapId::Turku,
            MapId::Aland,
            MapId::HelsinkiPorvoo,
            MapId::Kvarken,
            MapId::Porvoo,
            MapId::Pettu,
            MapId::Random(4821),
            MapId::Random(101),
            MapId::Random(999),
        ];

        for (sw, sh) in viewports {
            let dh = Layout::target_bottom_dock_h(sh, if sw < 620.0 { 88.0 } else if sh < 450.0 { 48.0 } else { 56.0 }, Phase::Produce, false, false, false, false);
            let layout = Layout::compute(sw, sh, dh, None);
            let phone = layout.map_rect.w < 620.0;
            let label_px = if phone { 14.0 } else { 16.0 };
            let badge_px = if phone { 15.0 } else { 16.0 };

            for mid in map_ids {
                let map = build_map(mid);
                let (s0, s1) = map.starts[0];
                let islands: Vec<(Vec2, f32)> = (0..map.len())
                    .map(|id| {
                        (
                            layout.island_pos(&map, id, MapView::default()),
                            layout.island_visual_radius(&map, id, MapView::default()),
                        )
                    })
                    .collect();
                let label_inputs: Vec<LabelInput> = map
                    .islands
                    .iter()
                    .map(|d| LabelInput {
                        id: d.id,
                        pos: islands[d.id].0,
                        radius: islands[d.id].1,
                        size: d.size,
                        name: d.name.clone(),
                        short: d.short.clone(),
                        badge_text: if d.id == s0 || d.id == s1 {
                            format!("Y {}", d.size.neutral_garrison() + 1)
                        } else {
                            format!("· {}", d.size.neutral_garrison())
                        },
                        badge_font_px: badge_px,
                        label_font_px: label_px,
                        selected: false,
                        focused: false,
                        in_battle: false,
                    })
                    .collect();
                let (badges, labels) = layout_labels(&label_inputs, layout.map_rect, &measure);

                if mid == MapId::Pettu && (sw - 412.0).abs() < 0.1 {
                    let bjorn = map
                        .islands
                        .iter()
                        .position(|d| d.name == "Björnholma")
                        .expect("Björnholma on Pettu");
                    assert_eq!(labels[bjorn].mode, LabelMode::Full);
                }

                // Check both Round-1 start (2 producing islands) and crowded late-game (up to 12 producing islands)
                let crowded_n = (map.len() * 3 / 4).min(14);
                let crowded_ids: Vec<usize> = (0..crowded_n).collect();
                for prod_ids in [&[s0, s1][..], &crowded_ids[..]] {
                    let pop_inputs: Vec<PopupInput> = prod_ids
                        .iter()
                        .map(|&id| {
                            let d = &map.islands[id];
                            PopupInput {
                                island: id,
                                text: format!("+{} {}", d.size.production(), d.good.name()),
                            }
                        })
                        .collect();
                    let pop_rects = layout_popups(
                        &pop_inputs,
                        &islands,
                        &badges,
                        &labels,
                        layout.map_rect,
                        &measure,
                    );
                    assert_eq!(pop_rects.len(), pop_inputs.len());

                    for (pi, &pr) in pop_rects.iter().enumerate() {
                        assert!(
                            inside_bounds(pr, layout.map_rect, 0.0),
                            "{mid:?} {sw}x{sh}: popup {pi} outside map_rect: {pr:?} vs {:?}",
                            layout.map_rect
                        );
                        for b in &badges {
                            assert!(
                                !rects_overlap(pr, b.rect, 0.0),
                                "{mid:?} {sw}x{sh}: popup {pi} (island {}) overlaps badge {}",
                                pop_inputs[pi].island,
                                b.id
                            );
                        }
                        for l in &labels {
                            if l.mode != LabelMode::Hidden {
                                assert!(
                                    !rects_overlap(pr, l.rect, 0.0),
                                    "{mid:?} {sw}x{sh}: popup {pi} (island {}) overlaps label {} ({})",
                                    pop_inputs[pi].island,
                                    l.id,
                                    map.islands[l.id].name
                                );
                            }
                        }
                        for (pj, &other) in pop_rects.iter().enumerate().skip(pi + 1) {
                            assert!(
                                !rects_overlap(pr, other, 0.0),
                                "{mid:?} {sw}x{sh}: popups {pi} and {pj} overlap"
                            );
                        }
                    }
                }
            }
        }
    }
}
