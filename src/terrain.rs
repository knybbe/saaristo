//! Procedural Finnish archipelago terrain geometry, render-target cache,
//! animated deep-water waves, and setup-screen map preview thumbnails.

use macroquad::prelude::*;

pub use crate::map::island_outline;
use crate::map::{outline_rho_at, point_segment_dist, sort_by, IslandSize, MapDef, MapId};
use crate::render::{Layout, MapView};
use crate::sim::Rng;
use crate::ui::Theme;

pub struct WaveSeed {
    pub u: f32,
    pub v: f32,
    pub phase: f32,
    pub half_w: f32,
}

pub struct TerrainGeom {
    pub outlines: Vec<Vec<(f32, f32)>>,
    pub preview_outlines: Vec<Vec<(f32, f32)>>,
    pub waves: Vec<WaveSeed>,
}

impl TerrainGeom {
    pub fn build(map: &MapDef) -> Self {
        let outlines: Vec<Vec<(f32, f32)>> = map
            .islands
            .iter()
            .map(|d| island_outline(d.shape_seed, d.size))
            .collect();

        // 12-vertex simplified outlines for fast setup-screen thumbnails.
        let preview_outlines: Vec<Vec<(f32, f32)>> = outlines
            .iter()
            .map(|pts| {
                let k = 12usize;
                (0..k)
                    .map(|i| {
                        let th = (i as f32 / k as f32) * std::f32::consts::TAU;
                        let r = outline_rho_at(pts, th);
                        (r * th.cos(), r * th.sin())
                    })
                    .collect()
            })
            .collect();

        // Seed 56 deep-water wave positions well clear of islands and ferry lanes.
        let map_salt: u64 = match map.id {
            MapId::Porvoo => 5,
            MapId::Pettu => 6,
            _ => 0,
        };
        let mut rng = Rng::new(
            (map.id.seed() as u64)
                ^ 0x77A7_E500
                ^ (map.len() as u64 * 97)
                ^ map_salt.wrapping_mul(0x9E37_79B9),
        );
        let mut waves = Vec::with_capacity(56);
        let approx_r = 0.26 / (map.len() as f32).sqrt();
        for _ in 0..700 {
            if waves.len() >= 56 {
                break;
            }
            let u = 0.03 + ((rng.next_u64() % 10000) as f32 / 10000.0) * 0.94;
            let v = 0.04 + ((rng.next_u64() % 10000) as f32 / 10000.0) * 0.92;
            let clear_isl = map.islands.iter().all(|isl| {
                let min_d = approx_r * isl.size.visual_scale() * 1.85;
                (u - isl.u).hypot(v - isl.v) >= min_d
            });
            if !clear_isl {
                continue;
            }
            let clear_lane = map.lanes.iter().all(|&(a, b)| {
                let pa = (map.islands[a].u, map.islands[a].v);
                let pb = (map.islands[b].u, map.islands[b].v);
                point_segment_dist((u, v), pa, pb) >= 0.035
            });
            if !clear_lane {
                continue;
            }
            let clear_wave = waves
                .iter()
                .all(|w: &WaveSeed| (u - w.u).hypot(v - w.v) >= 0.055);
            if !clear_wave {
                continue;
            }
            let phase = ((rng.next_u64() % 6283) as f32) / 1000.0;
            let half_w = 7.0 + ((rng.next_u64() % 50) as f32) * 0.12;
            waves.push(WaveSeed {
                u,
                v,
                phase,
                half_w,
            });
        }

        TerrainGeom {
            outlines,
            preview_outlines,
            waves,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct CacheKey {
    map_id: MapId,
    mx: i32,
    my: i32,
    mw: i32,
    mh: i32,
    w_px: u32,
    h_px: u32,
    dpi_bits: u32,
    dark: bool,
    zoom_bucket: u8,
}

#[derive(Default)]
pub struct TerrainCache {
    rt: Option<RenderTarget>,
    key: Option<CacheKey>,
    pub builds: u32,
}

impl TerrainCache {
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        geom: &TerrainGeom,
        map: &MapDef,
        layout: &Layout,
        dpi: f32,
        theme: &Theme,
        zoom_bucket: u8,
    ) {
        let mr = layout.map_rect;
        if mr.w < 16.0 || mr.h < 16.0 {
            return;
        }
        let zoom_scale = (zoom_bucket as f32 * 0.5).clamp(1.0, 2.5);
        let raw_w = (mr.w * dpi * zoom_scale).round().max(64.0);
        let raw_h = (mr.h * dpi * zoom_scale).round().max(64.0);
        let clamp_scale = (4096.0 / raw_w.max(raw_h)).min(1.0);
        let w_px = (raw_w * clamp_scale).round() as u32;
        let h_px = (raw_h * clamp_scale).round() as u32;

        let want = CacheKey {
            map_id: map.id,
            mx: mr.x.round() as i32,
            my: mr.y.round() as i32,
            mw: mr.w.round() as i32,
            mh: mr.h.round() as i32,
            w_px,
            h_px,
            dpi_bits: (dpi * 100.0).round() as u32,
            dark: theme.dark,
            zoom_bucket,
        };

        if self.key != Some(want) || self.rt.is_none() {
            self.rebuild(want, geom, map, layout, theme);
        }
    }

    pub fn blit(&self, layout: &Layout, view: MapView) {
        let mr = layout.map_rect;
        if mr.w < 16.0 || mr.h < 16.0 {
            return;
        }
        if let Some(rt) = &self.rt {
            let mc = mr.center();
            let dst_pos = mc + (vec2(mr.x, mr.y) - mc) * view.zoom + view.pan;
            let dst_size = vec2(mr.w, mr.h) * view.zoom;
            draw_texture_ex(
                &rt.texture,
                dst_pos.x,
                dst_pos.y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(dst_size),
                    flip_y: false,
                    ..Default::default()
                },
            );
        }
    }

    fn rebuild(
        &mut self,
        key: CacheKey,
        geom: &TerrainGeom,
        map: &MapDef,
        layout: &Layout,
        theme: &Theme,
    ) {
        let rt = render_target(key.w_px, key.h_px);
        rt.texture.set_filter(FilterMode::Linear);

        let mr = layout.map_rect;
        unsafe {
            get_internal_gl().flush();
            get_internal_gl().quad_gl.scissor(None);
        }
        // Negate `from_display_rect`'s `zoom.y` (`+2 / mr.h`) so world top (`mr.y`, North)
        // maps to FBO UV v=0 and blits right-side-up with `flip_y: false`.
        let mut cam = Camera2D::from_display_rect(mr);
        cam.zoom = vec2(2.0 / mr.w, 2.0 / mr.h);
        cam.render_target = Some(rt.clone());
        set_camera(&cam);

        render_static_terrain(geom, map, layout, theme);

        unsafe {
            get_internal_gl().flush();
        }
        set_default_camera();

        self.rt = Some(rt);
        self.key = Some(key);
        self.builds += 1;
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

pub fn draw_star_poly(center: Vec2, outline: &[(f32, f32)], scale: f32, color: Color) {
    let k = outline.len();
    for i in 0..k {
        let a = outline[i];
        let b = outline[(i + 1) % k];
        draw_triangle(
            center,
            vec2(center.x + a.0 * scale, center.y + a.1 * scale),
            vec2(center.x + b.0 * scale, center.y + b.1 * scale),
            color,
        );
    }
}

pub fn draw_star_outline(
    center: Vec2,
    outline: &[(f32, f32)],
    scale: f32,
    thickness: f32,
    color: Color,
) {
    let k = outline.len();
    for i in 0..k {
        let a = outline[i];
        let b = outline[(i + 1) % k];
        draw_line(
            center.x + a.0 * scale,
            center.y + a.1 * scale,
            center.x + b.0 * scale,
            center.y + b.1 * scale,
            thickness,
            color,
        );
    }
}

fn render_static_terrain(geom: &TerrainGeom, map: &MapDef, layout: &Layout, theme: &Theme) {
    let mr = layout.map_rect;
    let n = map.len();
    let neutral_view = MapView::default();

    // 1. Sea base: vertical gradient + subtle large-scale deep-water variation blobs (6% alpha).
    let bands = 24usize;
    let bh = mr.h / bands as f32;
    for i in 0..bands {
        let t = i as f32 / (bands - 1).max(1) as f32;
        let col = Color::new(
            theme.sea_deep_top.r + (theme.sea_deep_bottom.r - theme.sea_deep_top.r) * t,
            theme.sea_deep_top.g + (theme.sea_deep_bottom.g - theme.sea_deep_top.g) * t,
            theme.sea_deep_top.b + (theme.sea_deep_bottom.b - theme.sea_deep_top.b) * t,
            1.0,
        );
        draw_rectangle(mr.x, mr.y + i as f32 * bh, mr.w, bh + 1.0, col);
    }

    let map_salt: u64 = match map.id {
        MapId::Porvoo => 5,
        MapId::Pettu => 6,
        _ => 0,
    };
    let mut blob_rng = Rng::new((map.id.seed() as u64) ^ 0x5EA0_B10B ^ map_salt.wrapping_mul(0x85EB_CA6B));
    let blob_col = with_alpha(theme.sea_mid, 0.06);
    for _ in 0..5 {
        let bx = mr.x + ((blob_rng.next_u64() % 1000) as f32 / 1000.0) * mr.w;
        let by = mr.y + ((blob_rng.next_u64() % 1000) as f32 / 1000.0) * mr.h;
        let br = mr.w.min(mr.h) * (0.18 + ((blob_rng.next_u64() % 100) as f32 / 100.0) * 0.16);
        draw_poly(bx, by, 18, br, 0.0, blob_col);
    }

    // Precompute base positions, radii, and decorative skerry rocks (rejected if within 10 px of any lane).
    let centers: Vec<Vec2> = (0..n)
        .map(|i| layout.island_pos(map, i, neutral_view))
        .collect();
    let radii: Vec<f32> = (0..n)
        .map(|i| layout.island_visual_radius(map, i, neutral_view))
        .collect();

    let lane_segs: Vec<((f32, f32), (f32, f32))> = map
        .lanes
        .iter()
        .map(|&(a, b)| ((centers[a].x, centers[a].y), (centers[b].x, centers[b].y)))
        .collect();

    let mut deco_rocks: Vec<(Vec2, f32, u32)> = Vec::new();
    for i in 0..n {
        let def = &map.islands[i];
        let mut r_rng = Rng::new(def.shape_seed as u64 ^ 0xDEC0_70C5);
        let count = 1 + (r_rng.next_u64() % 3) as usize;
        for _ in 0..count {
            let ang = ((r_rng.next_u64() % 6283) as f32) / 1000.0;
            let dist_mul = 1.30 + ((r_rng.next_u64() % 38) as f32) * 0.01;
            let rho = outline_rho_at(&geom.outlines[i], ang);
            let pos = centers[i] + vec2(ang.cos(), ang.sin()) * (radii[i] * rho * dist_mul);
            let rock_r = (radii[i] * 0.14).clamp(2.2, 4.8);
            if pos.x < mr.x + 12.0
                || pos.x > mr.right() - 12.0
                || pos.y < mr.y + 12.0
                || pos.y > mr.bottom() - 12.0
            {
                continue;
            }
            let near_lane = lane_segs
                .iter()
                .any(|&(pa, pb)| point_segment_dist((pos.x, pos.y), pa, pb) < 11.0 + rock_r);
            let near_other = (0..n)
                .any(|j| j != i && pos.distance(centers[j]) < radii[j] * 1.35 + rock_r);
            if !near_lane && !near_other {
                deco_rocks.push((pos, rock_r, (r_rng.next_u64() as u32).max(1)));
            }
        }
    }

    // 2. Depth shading: layered outermost-in across all islands so adjacent shallows blend naturally.
    let mid_col = with_alpha(theme.sea_mid, 0.55);
    let shallow_col = with_alpha(theme.sea_shallow, 0.75);
    let shoal_col = theme.sea_shoal;

    for i in 0..n {
        draw_star_poly(centers[i], &geom.outlines[i], radii[i] * 2.00, mid_col);
    }
    for i in 0..n {
        draw_star_poly(centers[i], &geom.outlines[i], radii[i] * 1.55, shallow_col);
    }
    for &(rc, rr, _) in &deco_rocks {
        draw_poly(rc.x, rc.y, 7, rr * 1.65, 15.0, with_alpha(shoal_col, 0.85));
    }
    for i in 0..n {
        draw_star_poly(centers[i], &geom.outlines[i], radii[i] * 1.22, shoal_col);
    }

    // 3. Ferry lanes: dashed (9 px dash, 6 px gap), 2 px, trimmed to the x1.15 coastline of each endpoint + buoy dots every ~70 px.
    let buoy_col = if theme.dark {
        Color::new(0.85, 0.35, 0.30, 0.80)
    } else {
        Color::new(0.72, 0.20, 0.18, 0.82)
    };
    for &(a, b) in &map.lanes {
        let pa = centers[a];
        let pb = centers[b];
        let delta = pb - pa;
        let len = delta.length();
        if len <= 4.0 {
            continue;
        }
        let dir = delta / len;
        let ang_ab = delta.y.atan2(delta.x);
        let ang_ba = (-delta.y).atan2(-delta.x);
        let trim_a = radii[a] * outline_rho_at(&geom.outlines[a], ang_ab) * 1.15;
        let trim_b = radii[b] * outline_rho_at(&geom.outlines[b], ang_ba) * 1.15;
        let mut t = trim_a;
        let end = (len - trim_b).max(t);
        let dash = 9.0f32;
        let gap = 6.0f32;
        while t < end {
            let t1 = (t + dash).min(end);
            let p0 = pa + dir * t;
            let p1 = pa + dir * t1;
            draw_line(p0.x, p0.y, p1.x, p1.y, 2.0, theme.lane);
            t += dash + gap;
        }
        // Small round buoy seamark every ~70 px
        let span = end - trim_a;
        if span >= 50.0 {
            let n_buoys = ((span / 70.0).floor() as usize).max(1);
            for bi in 1..=n_buoys {
                let bt = trim_a + span * (bi as f32 / (n_buoys + 1) as f32);
                let bp = pa + dir * bt;
                draw_circle(bp.x, bp.y, 2.2, buoy_col);
            }
        }
    }

    // Decorative rocks
    for &(rc, rr, rseed) in &deco_rocks {
        draw_poly(
            rc.x + 0.7,
            rc.y + 1.0,
            7,
            rr,
            (rseed % 360) as f32,
            Color::new(0.0, 0.04, 0.08, 0.22),
        );
        draw_poly(rc.x, rc.y, 7, rr, (rseed % 360) as f32, theme.granite);
    }

    // 4 & 5. Land + Details (sand rim, rapakivi granite, forest floor, granite outcrops, pines, falu-red cottages, skerry seamark)
    let outcrop_col = if theme.dark {
        Color::new(
            (theme.granite.r + 0.11).min(1.0),
            (theme.granite.g + 0.10).min(1.0),
            (theme.granite.b + 0.10).min(1.0),
            0.9,
        )
    } else {
        Color::new(
            (theme.granite.r + 0.13).min(1.0),
            (theme.granite.g + 0.11).min(1.0),
            (theme.granite.b + 0.10).min(1.0),
            0.9,
        )
    };

    for i in 0..n {
        let def = &map.islands[i];
        let c = centers[i];
        let r = radii[i];
        let out = &geom.outlines[i];

        // Subtle drop shadow
        draw_star_poly(
            c + vec2(1.2, 1.8),
            out,
            r * 1.04,
            Color::new(0.0, 0.03, 0.07, 0.22),
        );

        // Sand/shingle rim on Small+ (Skerries are bare granite rock)
        if def.size != IslandSize::Skerry {
            draw_star_poly(c, out, r * 1.06, theme.sand);
        }

        // Rapakivi granite shore
        draw_star_poly(c, out, r, theme.granite);

        // Inner forest floor on Small+
        if def.size != IslandSize::Skerry {
            draw_star_poly(c, out, r * 0.78, theme.forest_floor);
        }

        let mut d_rng = Rng::new(def.shape_seed as u64 ^ 0xDE7A_1155);

        // Granite shore outcrops (2..=4 irregular blobs on the shore band)
        let n_outcrops = 2 + (d_rng.next_u64() % 3) as usize;
        for _ in 0..n_outcrops {
            let ang = ((d_rng.next_u64() % 6283) as f32) / 1000.0;
            let rho = outline_rho_at(out, ang);
            let band = if def.size == IslandSize::Skerry {
                0.45
            } else {
                0.83
            };
            let op = c + vec2(ang.cos(), ang.sin()) * (r * rho * band);
            let orad = (r * 0.13).clamp(1.6, 4.5);
            draw_poly(op.x, op.y, 6, orad, ang.to_degrees(), outcrop_col);
        }

        // Pines: dark-green 3-vertex triangles + 1 px shadow, scattered inside 0.72 * coastline
        let pine_target = match def.size {
            IslandSize::Skerry => 0,
            IslandSize::Small => 5,
            IslandSize::Medium => 10,
            IslandSize::Large => 18,
        };
        let mut pines: Vec<Vec2> = Vec::with_capacity(pine_target);
        let min_p_dist = (r * 0.24).max(3.2);
        for _ in 0..(pine_target * 14) {
            if pines.len() >= pine_target {
                break;
            }
            let ang = ((d_rng.next_u64() % 6283) as f32) / 1000.0;
            let rad_f = (((d_rng.next_u64() % 1000) as f32) / 1000.0).sqrt() * 0.68;
            let rho = outline_rho_at(out, ang);
            let pp = c + vec2(ang.cos(), ang.sin()) * (r * rho * rad_f);
            if pines.iter().all(|&q| q.distance(pp) >= min_p_dist) {
                pines.push(pp);
            }
        }
        sort_by(&mut pines, |a, b| a.y.total_cmp(&b.y));
        let ph = (r * 0.26).clamp(4.0, 9.5);
        let pw = ph * 0.74;
        let p_shadow = Color::new(0.0, 0.03, 0.04, 0.30);
        for pp in pines {
            draw_triangle(
                vec2(pp.x + 1.0, pp.y - ph * 0.55 + 1.0),
                vec2(pp.x - pw * 0.5 + 1.0, pp.y + ph * 0.45 + 1.0),
                vec2(pp.x + pw * 0.5 + 1.0, pp.y + ph * 0.45 + 1.0),
                p_shadow,
            );
            draw_triangle(
                vec2(pp.x, pp.y - ph * 0.58),
                vec2(pp.x - pw * 0.5, pp.y + ph * 0.44),
                vec2(pp.x + pw * 0.5, pp.y + ph * 0.44),
                theme.pine,
            );
        }

        // Villages: Medium 1 and Large 2 clusters of 3-5 falu-red cottages on the land band (kept out of south label area)
        let n_clusters = match def.size {
            IslandSize::Medium => 1,
            IslandSize::Large => 2,
            _ => 0,
        };
        for ci in 0..n_clusters {
            // Place clusters on NW/NE/W/E coastal shoulders (avoiding bottom 90 deg label zone and center badge)
            let base_ang = if ci == 0 {
                -std::f32::consts::FRAC_PI_4 * 2.8
            } else {
                -std::f32::consts::FRAC_PI_4 * 0.9
            } + (((d_rng.next_u64() % 100) as f32 / 100.0) - 0.5) * 0.5;
            let n_cottages = 3 + (d_rng.next_u64() % 3) as usize;
            let cw = (r * 0.13).clamp(3.2, 6.2);
            let ch = (r * 0.09).clamp(2.4, 4.4);
            for k in 0..n_cottages {
                let ka = base_ang + (k as f32 - 1.5) * 0.19;
                let rho = outline_rho_at(out, ka);
                let dist_f = 0.63 + ((k % 2) as f32) * 0.11;
                let cp = c + vec2(ka.cos(), ka.sin()) * (r * rho * dist_f);
                let rx = (cp.x - cw * 0.5).round();
                let ry = (cp.y - ch * 0.5).round();
                // Falu-red cottage body + white gable trim + dark roof ridge
                draw_rectangle(rx, ry, cw, ch, theme.cottage);
                draw_line(
                    rx,
                    ry,
                    rx + cw,
                    ry,
                    1.2,
                    Color::new(0.14, 0.10, 0.09, 0.95),
                );
                draw_line(
                    rx,
                    ry + 1.0,
                    rx,
                    ry + ch,
                    1.0,
                    Color::new(0.96, 0.96, 0.94, 0.90),
                );
            }
        }

        // Skerry seamark: tiny white/black day-mark or lighthouse (3-rect stack)
        if def.size == IslandSize::Skerry {
            let sx = (c.x + r * 0.18).round();
            let sy = (c.y - r * 0.62).round();
            draw_rectangle(sx - 2.0, sy + 4.0, 4.0, 3.0, Color::new(0.15, 0.17, 0.20, 1.0));
            draw_rectangle(sx - 1.5, sy + 1.0, 3.0, 3.0, Color::new(0.96, 0.97, 0.98, 1.0));
            draw_rectangle(sx - 1.5, sy - 2.0, 3.0, 3.0, Color::new(0.84, 0.22, 0.20, 1.0));
        }
    }
}

/// Draw animated (or reduced-motion static) 2-segment wave crests across deep water.
pub fn draw_waves(
    geom: &TerrainGeom,
    layout: &Layout,
    view: MapView,
    theme: &Theme,
    time: f32,
    frozen: bool,
) {
    let t = if frozen { 0.0 } else { time };
    let cr = layout.chart_rect;
    let mr = layout.map_rect;
    let mc = mr.center();

    let base_rgb = if theme.dark {
        (0.58f32, 0.82f32, 0.96f32)
    } else {
        (0.95f32, 0.99f32, 1.00f32)
    };

    for w in &geom.waves {
        let drift = if frozen {
            0.0
        } else {
            (t * 2.3 + w.phase).sin() * 4.5
        };
        let alpha = if frozen {
            0.30
        } else {
            0.34 + 0.22 * (t * 1.4 + w.phase).sin()
        };
        let world_p = vec2(cr.x + w.u * cr.w + drift, cr.y + w.v * cr.h);
        let sp = mc + (world_p - mc) * view.zoom + view.pan;
        let hw = w.half_w * view.zoom.sqrt();
        if sp.x - hw < mr.x + 2.0
            || sp.x + hw > mr.right() - 2.0
            || sp.y < mr.y + 4.0
            || sp.y > mr.bottom() - 4.0
        {
            continue;
        }
        let col = Color::new(base_rgb.0, base_rgb.1, base_rgb.2, alpha);
        // Short 2-segment wave arc
        draw_line(sp.x - hw, sp.y + 1.2, sp.x, sp.y - 1.1, 1.6, col);
        draw_line(sp.x, sp.y - 1.1, sp.x + hw, sp.y + 1.2, 1.6, col);
    }
}

/// Uncached thumbnail preview of `map` inside `r` for the setup screen (§5.6).
pub fn draw_map_preview(geom: &TerrainGeom, map: &MapDef, r: Rect, theme: &Theme) {
    draw_rectangle(r.x, r.y, r.w, r.h, theme.sea_deep_top);
    draw_rectangle(
        r.x,
        r.y + r.h * 0.5,
        r.w,
        r.h * 0.5,
        with_alpha(theme.sea_deep_bottom, 0.65),
    );

    let pad_x = (r.w * 0.06).clamp(8.0, 18.0);
    let pad_y = (r.h * 0.09).clamp(7.0, 14.0);
    let iw = (r.w - pad_x * 2.0).max(40.0);
    let ih = (r.h - pad_y * 2.0).max(30.0);
    let base_r = (((iw * ih).sqrt() * 0.24) / (map.len() as f32).sqrt()).clamp(5.0, 16.0);

    let pos_of = |i: usize| -> Vec2 {
        vec2(
            r.x + pad_x + map.islands[i].u * iw,
            r.y + pad_y + map.islands[i].v * ih,
        )
    };

    // Layered shoal halos
    for i in 0..map.len() {
        let p = pos_of(i);
        let ir = base_r * map.islands[i].size.visual_scale();
        draw_star_poly(
            p,
            &geom.preview_outlines[i],
            ir * 2.05,
            with_alpha(theme.sea_shallow, 0.72),
        );
    }
    for i in 0..map.len() {
        let p = pos_of(i);
        let ir = base_r * map.islands[i].size.visual_scale();
        draw_star_poly(p, &geom.preview_outlines[i], ir * 1.48, theme.sea_shoal);
    }

    // Lanes
    for &(a, b) in &map.lanes {
        let pa = pos_of(a);
        let pb = pos_of(b);
        draw_line(pa.x, pa.y, pb.x, pb.y, 1.1, theme.lane);
    }

    // Island blobs
    for i in 0..map.len() {
        let p = pos_of(i);
        let sz = map.islands[i].size;
        let ir = base_r * sz.visual_scale();
        draw_star_poly(p, &geom.preview_outlines[i], ir, theme.granite);
        if sz != IslandSize::Skerry {
            draw_star_poly(p, &geom.preview_outlines[i], ir * 0.72, theme.pine);
        }
    }

    // Seat start markers
    for (seat, &(main_id, out_id)) in map.starts.iter().enumerate() {
        let col = theme.player_color(Some(seat as u8));
        let pm = pos_of(main_id);
        let po = pos_of(out_id);
        draw_circle(pm.x, pm.y, 3.6, col);
        draw_circle_lines(pm.x, pm.y, 3.8, 1.0, WHITE);
        draw_circle(po.x, po.y, 2.4, col);
    }

    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, theme.border);
}
