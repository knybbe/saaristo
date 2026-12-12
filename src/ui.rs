//! Screen-space UI primitives, Nordic light/dark theme tokens, pre-warmed
//! crisp text, accessible buttons (>=44 px), and vector icons.

use macroquad::prelude::*;

use crate::map::Good;
use crate::sim::PriceTrend;

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub sea_deep: Color,
    pub sea_mid: Color,
    pub sea_shoal: Color,
    pub panel: Color,
    pub panel_alt: Color,
    pub border: Color,
    pub ink: Color,
    pub ink_dim: Color,
    pub btn: Color,
    pub btn_hot: Color,
    pub btn_disabled: Color,
    pub accent: Color,
    pub accent_hot: Color,
    pub accent_ink: Color,
    pub island_rock: Color,
    pub island_pine: Color,
    pub lane: Color,
    pub gold: Color,
    pub green: Color,
    pub red: Color,
}

impl Theme {
    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Theme {
                dark: true,
                sea_deep: Color::new(0.035, 0.095, 0.175, 1.0),
                sea_mid: Color::new(0.055, 0.145, 0.255, 1.0),
                sea_shoal: Color::new(0.09, 0.225, 0.365, 1.0),
                panel: Color::new(0.045, 0.085, 0.15, 0.985),
                panel_alt: Color::new(0.075, 0.135, 0.225, 0.99),
                border: Color::new(0.20, 0.34, 0.50, 1.0),
                ink: Color::new(0.95, 0.97, 0.992, 1.0),
                ink_dim: Color::new(0.75, 0.82, 0.90, 1.0),
                btn: Color::new(0.08, 0.15, 0.25, 0.98),
                btn_hot: Color::new(0.13, 0.23, 0.37, 1.0),
                btn_disabled: Color::new(0.06, 0.10, 0.17, 0.70),
                accent: Color::new(0.22, 0.74, 0.97, 1.0),
                accent_hot: Color::new(0.49, 0.83, 0.99, 1.0),
                accent_ink: Color::new(0.025, 0.065, 0.12, 1.0),
                island_rock: Color::new(0.32, 0.37, 0.43, 1.0),
                island_pine: Color::new(0.17, 0.39, 0.29, 1.0),
                lane: Color::new(0.42, 0.65, 0.88, 0.38),
                gold: Color::new(0.98, 0.78, 0.28, 1.0),
                green: Color::new(0.22, 0.82, 0.52, 1.0),
                red: Color::new(0.96, 0.38, 0.36, 1.0),
            }
        } else {
            Theme {
                dark: false,
                sea_deep: Color::new(0.76, 0.865, 0.945, 1.0),
                sea_mid: Color::new(0.835, 0.91, 0.97, 1.0),
                sea_shoal: Color::new(0.91, 0.955, 0.99, 1.0),
                panel: Color::new(0.975, 0.988, 1.0, 0.99),
                panel_alt: Color::new(0.915, 0.95, 0.985, 0.99),
                border: Color::new(0.54, 0.68, 0.81, 1.0),
                ink: Color::new(0.045, 0.095, 0.17, 1.0),
                ink_dim: Color::new(0.16, 0.25, 0.36, 1.0),
                btn: Color::new(0.885, 0.93, 0.975, 0.99),
                btn_hot: Color::new(0.79, 0.88, 0.96, 1.0),
                btn_disabled: Color::new(0.925, 0.95, 0.975, 0.80),
                accent: Color::new(0.01, 0.36, 0.56, 1.0),
                accent_hot: Color::new(0.02, 0.29, 0.46, 1.0),
                accent_ink: Color::new(1.0, 1.0, 1.0, 1.0),
                island_rock: Color::new(0.58, 0.63, 0.68, 1.0),
                island_pine: Color::new(0.18, 0.44, 0.30, 1.0),
                lane: Color::new(0.11, 0.28, 0.47, 0.62),
                gold: Color::new(0.55, 0.33, 0.01, 1.0),
                green: Color::new(0.05, 0.43, 0.24, 1.0),
                red: Color::new(0.74, 0.12, 0.13, 1.0),
            }
        }
    }

    pub fn player_color(&self, owner: Option<u8>) -> Color {
        match (owner, self.dark) {
            (Some(0), true) => Color::new(0.23, 0.55, 0.98, 1.0),  // You: Ocean Blue
            (Some(0), false) => Color::new(0.11, 0.34, 0.82, 1.0),
            (Some(1), true) => Color::new(0.93, 0.31, 0.31, 1.0),  // Kari: Brick Red
            (Some(1), false) => Color::new(0.80, 0.15, 0.15, 1.0),
            (Some(2), true) => Color::new(0.95, 0.64, 0.12, 1.0),  // Signe: Ochre Gold
            (Some(2), false) => Color::new(0.76, 0.41, 0.04, 1.0),
            (Some(3), true) => Color::new(0.68, 0.38, 0.96, 1.0),  // Olof: Nordic Plum
            (Some(3), false) => Color::new(0.50, 0.16, 0.78, 1.0),
            (_, true) => Color::new(0.42, 0.49, 0.57, 1.0),        // Neutral Granite
            (_, false) => Color::new(0.36, 0.43, 0.51, 1.0),
        }
    }

    pub fn player_badge_ink(&self, owner: Option<u8>) -> Color {
        match (owner, self.dark) {
            (Some(2), true) => Color::new(0.08, 0.06, 0.02, 1.0),
            _ => Color::new(1.0, 1.0, 1.0, 1.0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Default)]
pub struct Pointer {
    pub pos: Vec2,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    pub press_at: Option<Vec2>,
    pub consumed: bool,
}

pub struct Ui {
    pub dpi: f32,
    pub theme: Theme,
    pub p: Pointer,
    warmed_dpi: f32,
    pub buttons: Vec<(String, Rect, bool)>,
}

/// Pre-rasterised character set — strictly every glyph drawn on the canvas.
const GLYPHS: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~äöåÄÖÅ·";
/// Logical CSS-px font sizes; `warm_fonts` pre-caches `(fs * dpi_scale).ceil()` to match macroquad's internal scaling.
const FONT_SIZES: [u16; 7] = [14, 16, 18, 20, 24, 28, 32];
const DESKTOP_SNAPS: [u16; 6] = [16, 18, 20, 24, 28, 32];

impl Ui {
    pub fn new() -> Self {
        Ui {
            dpi: 1.0,
            theme: Theme::for_mode(true),
            p: Pointer::default(),
            warmed_dpi: -1.0,
            buttons: Vec::new(),
        }
    }

    /// Pre-warm every font size at the exact DPI-scaled pixel size macroquad uses
    /// internally, then force the single GPU atlas texture upload while the draw
    /// batch is empty so `glDeleteTexture` never fires mid-frame.
    pub fn warm_fonts(&mut self) {
        let dpi = macroquad::miniquad::window::dpi_scale();
        if (dpi - self.warmed_dpi).abs() < 0.005 {
            return;
        }
        self.warmed_dpi = dpi;
        unsafe {
            get_internal_gl().flush();
        }
        let chars: Vec<char> = GLYPHS.chars().collect();
        let font = get_default_font();
        for fs in FONT_SIZES {
            let actual = (fs as f32 * dpi).ceil() as u16;
            font.populate_font_cache(&chars, actual);
        }
        draw_text_ex(
            " ",
            -9999.0,
            -9999.0,
            TextParams {
                font_size: FONT_SIZES[0],
                font_scale: 1.0,
                color: Color::new(0.0, 0.0, 0.0, 0.0),
                ..Default::default()
            },
        );
        unsafe {
            get_internal_gl().flush();
        }
    }

    fn safe(s: &str) -> std::borrow::Cow<'_, str> {
        if s.chars().all(|c| GLYPHS.contains(c)) {
            std::borrow::Cow::Borrowed(s)
        } else {
            std::borrow::Cow::Owned(
                s.chars()
                    .map(|c| if GLYPHS.contains(c) { c } else { '?' })
                    .collect(),
            )
        }
    }

    fn font_px(&self, size: f32) -> (u16, f32) {
        let want = size.max(8.0);
        // On 1x DPI screens, ProggyClean below 16px drops below 1-px stroke coverage;
        // snap UI sizes >= 11.5 to crisp >= 16px 1.0x pre-warmed sizes.
        if self.dpi <= 1.25 {
            if want >= 11.5 {
                let fs = DESKTOP_SNAPS
                    .into_iter()
                    .min_by(|&a, &b| {
                        (a as f32 - want)
                            .abs()
                            .partial_cmp(&(b as f32 - want).abs())
                            .unwrap()
                    })
                    .unwrap_or(18);
                return (fs, 1.0);
            }
            return (14, (want / 14.0).min(1.0));
        }
        let fs = FONT_SIZES
            .into_iter()
            .min_by(|&a, &b| (a as f32 - want).abs().partial_cmp(&(b as f32 - want).abs()).unwrap())
            .unwrap_or(18);
        (fs, want / fs as f32)
    }

    fn use_integer_1x(&self, scale: f32) -> bool {
        (self.dpi - 1.0).abs() < 0.05 && (scale - 1.0).abs() < 0.01
    }

    fn char_adv_1x(fs: u16) -> f32 {
        measure_text("A", None, fs, 1.0).width.round().max(5.0)
    }

    pub fn text_size(&self, s: &str, size: f32) -> Vec2 {
        let s = Self::safe(s);
        let (fs, scale) = self.font_px(size);
        if self.use_integer_1x(scale) {
            let w = s.chars().count() as f32 * Self::char_adv_1x(fs);
            return vec2(w, fs as f32);
        }
        let d = measure_text(s.as_ref(), None, fs, scale);
        vec2(d.width, size)
    }

    /// Draw crisp text vertically centered on `cy`.
    pub fn text(&self, s: &str, x: f32, cy: f32, size: f32, color: Color, align: Align) {
        let s = Self::safe(s);
        let s = s.as_ref();
        if s.is_empty() {
            return;
        }
        let (fs, scale) = self.font_px(size);
        let d = measure_text(s, None, fs, scale);
        if self.use_integer_1x(scale) {
            let adv = Self::char_adv_1x(fs);
            let w = s.chars().count() as f32 * adv;
            let dx = match align {
                Align::Left => x,
                Align::Center => x - w / 2.0,
                Align::Right => x - w,
            }
            .round();
            let dy = (cy - d.height / 2.0 + d.offset_y).round();
            let params = TextParams {
                font_size: fs,
                font_scale: 1.0,
                color,
                ..Default::default()
            };
            // Step each monospaced character on exact integer device pixels so linear atlas
            // filtering never smears vertical stems; double-pass non-16/32 sizes to match sRGB 2.2 gamma.
            let boost = fs != 16 && fs != 32;
            let mut buf = [0u8; 4];
            for (i, ch) in s.chars().enumerate() {
                if ch != ' ' {
                    let cs: &str = ch.encode_utf8(&mut buf);
                    let cx = dx + i as f32 * adv;
                    draw_text_ex(cs, cx, dy, params.clone());
                    if boost {
                        draw_text_ex(cs, cx, dy, params.clone());
                    }
                }
            }
            return;
        }
        let dx = match align {
            Align::Left => x,
            Align::Center => x - d.width / 2.0,
            Align::Right => x - d.width,
        };
        let dy = cy - d.height / 2.0 + d.offset_y;
        let params = TextParams {
            font_size: fs,
            font_scale: scale,
            color,
            ..Default::default()
        };
        draw_text_ex(s, dx.round(), dy.round(), params);
    }

    /// Draw text fitted within `max_w` so labels never clip or overflow on narrow screens.
    #[allow(clippy::too_many_arguments)]
    pub fn text_fit(&self, s: &str, x: f32, cy: f32, max_size: f32, max_w: f32, color: Color, align: Align) {
        if self.dpi <= 1.25 {
            let cap = max_size.max(16.0) + 0.5;
            for &cand in &[32.0f32, 28.0, 24.0, 20.0, 18.0, 16.0] {
                if cand <= cap && self.text_size(s, cand).x <= max_w {
                    self.text(s, x, cy, cand, color, align);
                    return;
                }
            }
            let w14 = measure_text(Self::safe(s).as_ref(), None, 14, 1.0).width.max(1.0);
            let scaled = (14.0 * (max_w / w14)).clamp(9.0, 11.4);
            self.text(s, x, cy, scaled, color, align);
            return;
        }
        let mut size = max_size;
        for _ in 0..3 {
            let w = self.text_size(s, size).x;
            if w <= max_w || w <= 1.0 || size <= 9.0 {
                break;
            }
            size = (size * (max_w / w) - 0.5).max(9.0);
        }
        self.text(s, x, cy, size, color, align);
    }

    /// Draw word-wrapped left-aligned text (up to `max_lines`), returning the y center after the last line.
    #[allow(clippy::too_many_arguments)]
    pub fn text_wrap(&self, s: &str, x: f32, top_cy: f32, size: f32, max_w: f32, line_h: f32, max_lines: usize, color: Color) -> f32 {
        let mut lines: Vec<String> = Vec::with_capacity(max_lines);
        let mut cur = String::new();
        for word in s.split_whitespace() {
            let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if !cur.is_empty() && self.text_size(&cand, size).x > max_w && lines.len() + 1 < max_lines {
                lines.push(cur);
                cur = word.to_string();
            } else {
                cur = cand;
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        for (i, line) in lines.iter().enumerate() {
            self.text_fit(line, x, top_cy + i as f32 * line_h, size, max_w, color, Align::Left);
        }
        top_cy + lines.len() as f32 * line_h
    }

    pub fn panel(&self, r: Rect) {
        draw_rectangle(r.x, r.y, r.w, r.h, self.theme.panel);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, self.theme.border);
    }

    pub fn card(&self, r: Rect) {
        draw_rectangle(r.x, r.y, r.w, r.h, self.theme.panel_alt);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, self.theme.border);
    }

    fn hot(&self, r: Rect) -> bool {
        r.contains(self.p.pos)
    }

    pub fn register_target(&mut self, id: &str, r: Rect) {
        self.buttons.push((id.to_string(), r, true));
    }

    pub fn button_raw(&mut self, id: &str, r: Rect, enabled: bool, selected: bool, primary: bool) -> bool {
        self.buttons.push((id.to_string(), r, enabled));
        let hot = enabled && self.hot(r);
        let pressed_inside = enabled && self.p.press_at.is_some_and(|s| r.contains(s));
        if self.p.pressed && self.hot(r) {
            self.p.consumed = true;
        }
        let active = pressed_inside && self.p.down;
        let fill = if !enabled {
            self.theme.btn_disabled
        } else if primary {
            if active || (hot && !self.p.down) {
                self.theme.accent_hot
            } else {
                self.theme.accent
            }
        } else if selected {
            Color::new(
                self.theme.accent.r,
                self.theme.accent.g,
                self.theme.accent.b,
                if self.theme.dark { 0.28 } else { 0.18 },
            )
        } else if active || (hot && !self.p.down) {
            self.theme.btn_hot
        } else {
            self.theme.btn
        };
        draw_rectangle(r.x, r.y, r.w, r.h, fill);
        let edge = if !enabled {
            Color::new(self.theme.border.r, self.theme.border.g, self.theme.border.b, 0.45)
        } else if active {
            self.theme.gold
        } else if primary || selected || hot {
            self.theme.accent
        } else {
            self.theme.border
        };
        draw_rectangle_lines(r.x, r.y, r.w, r.h, if selected || primary { 2.5 } else { 1.5 }, edge);
        enabled && self.p.released && hot && pressed_inside
    }

    pub fn button(&mut self, id: &str, r: Rect, label: &str, enabled: bool) -> bool {
        let clicked = self.button_raw(id, r, enabled, false, false);
        let col = if enabled { self.theme.ink } else { self.theme.ink_dim };
        let size = (r.h * 0.42).min(19.0);
        self.text_fit(label, r.x + r.w / 2.0, r.y + r.h / 2.0, size, (r.w - 12.0).max(16.0), col, Align::Center);
        clicked
    }

    pub fn button_toggle(&mut self, id: &str, r: Rect, label: &str, pressed: bool) -> bool {
        let clicked = self.button_raw(id, r, true, pressed, false);
        let col = if pressed { self.theme.ink } else { self.theme.ink_dim };
        let size = (r.h * 0.40).min(18.0);
        self.text_fit(label, r.x + r.w / 2.0, r.y + r.h / 2.0, size, (r.w - 10.0).max(16.0), col, Align::Center);
        clicked
    }

    pub fn button_primary(&mut self, id: &str, r: Rect, label: &str, enabled: bool) -> bool {
        let clicked = self.button_raw(id, r, enabled, false, true);
        let col = if enabled { self.theme.accent_ink } else { self.theme.ink_dim };
        let size = (r.h * 0.42).min(20.0);
        self.text_fit(label, r.x + r.w / 2.0, r.y + r.h / 2.0, size, (r.w - 14.0).max(16.0), col, Align::Center);
        clicked
    }

    pub fn pill(&self, label: &str, x: f32, cy: f32, size: f32, align: Align) -> Rect {
        let tw = self.text_size(label, size).x;
        let px = size * 0.65;
        let h = (size * 1.65).round();
        let w = (tw + px * 2.0).round();
        let rx = match align {
            Align::Left => x,
            Align::Center => x - w / 2.0,
            Align::Right => x - w,
        };
        let ry = (cy - h / 2.0).round();
        let rad = h * 0.5;
        let mid_w = (w - h).max(0.0);
        draw_circle(rx + rad, ry + rad, rad, self.theme.accent);
        draw_circle(rx + w - rad, ry + rad, rad, self.theme.accent);
        draw_rectangle(rx + rad, ry, mid_w, h, self.theme.accent);
        self.text(label, rx + w / 2.0, cy, size, self.theme.accent_ink, Align::Center);
        Rect::new(rx, ry, w, h)
    }
}

/// High-contrast keyboard focus ring visible against both light and dark themes.
pub fn focus_ring(r: Rect, dark: bool) {
    let tint = if dark {
        Color::new(1.0, 1.0, 1.0, 0.16)
    } else {
        Color::new(0.01, 0.35, 0.65, 0.14)
    };
    draw_rectangle(r.x, r.y, r.w, r.h, tint);
    let o = 3.0;
    let halo = if dark {
        Color::new(0.0, 0.02, 0.06, 0.95)
    } else {
        Color::new(1.0, 1.0, 1.0, 0.95)
    };
    let ring = if dark {
        Color::new(1.0, 0.96, 0.65, 1.0)
    } else {
        Color::new(0.02, 0.22, 0.48, 1.0)
    };
    draw_rectangle_lines(r.x - o - 2.0, r.y - o - 2.0, r.w + (o + 2.0) * 2.0, r.h + (o + 2.0) * 2.0, 2.0, halo);
    draw_rectangle_lines(r.x - o, r.y - o, r.w + o * 2.0, r.h + o * 2.0, 3.0, ring);
}

/// Resource icon (Tar droplet/barrel, Fish silhouette, Timber pine tree).
pub fn draw_good_icon(good: Good, cx: f32, cy: f32, r: f32, dark: bool) {
    match good {
        Good::Tar => {
            let fill = if dark { Color::new(0.86, 0.62, 0.28, 1.0) } else { Color::new(0.45, 0.28, 0.10, 1.0) };
            let hoop = if dark { Color::new(0.25, 0.16, 0.06, 1.0) } else { Color::new(0.92, 0.78, 0.55, 1.0) };
            draw_rectangle(cx - r * 0.65, cy - r * 0.78, r * 1.3, r * 1.56, fill);
            draw_line(cx - r * 0.68, cy - r * 0.32, cx + r * 0.68, cy - r * 0.32, 1.8, hoop);
            draw_line(cx - r * 0.68, cy + r * 0.32, cx + r * 0.68, cy + r * 0.32, 1.8, hoop);
        }
        Good::Fish => {
            let col = if dark { Color::new(0.38, 0.80, 0.98, 1.0) } else { Color::new(0.08, 0.44, 0.72, 1.0) };
            draw_poly(cx - r * 0.12, cy, 8, r * 0.68, 0.0, col);
            draw_triangle(
                vec2(cx + r * 0.32, cy),
                vec2(cx + r * 0.88, cy - r * 0.55),
                vec2(cx + r * 0.88, cy + r * 0.55),
                col,
            );
        }
        Good::Timber => {
            let pine = if dark { Color::new(0.28, 0.82, 0.50, 1.0) } else { Color::new(0.12, 0.50, 0.26, 1.0) };
            let trunk = Color::new(0.48, 0.32, 0.18, 1.0);
            draw_rectangle(cx - r * 0.18, cy + r * 0.32, r * 0.36, r * 0.55, trunk);
            draw_triangle(vec2(cx, cy - r * 0.95), vec2(cx - r * 0.78, cy + r * 0.08), vec2(cx + r * 0.78, cy + r * 0.08), pine);
            draw_triangle(vec2(cx, cy - r * 0.42), vec2(cx - r * 0.88, cy + r * 0.45), vec2(cx + r * 0.88, cy + r * 0.45), pine);
        }
    }
}

/// Price trend indicator: green up triangle, red down triangle, or neutral dash.
pub fn draw_trend_arrow(trend: PriceTrend, cx: f32, cy: f32, r: f32, theme: &Theme) {
    match trend {
        PriceTrend::Up => {
            draw_triangle(
                vec2(cx, cy - r * 0.75),
                vec2(cx - r * 0.75, cy + r * 0.65),
                vec2(cx + r * 0.75, cy + r * 0.65),
                theme.green,
            );
        }
        PriceTrend::Down => {
            draw_triangle(
                vec2(cx, cy + r * 0.75),
                vec2(cx - r * 0.75, cy - r * 0.65),
                vec2(cx + r * 0.75, cy - r * 0.65),
                theme.red,
            );
        }
        PriceTrend::Flat => {
            draw_line(cx - r * 0.6, cy, cx + r * 0.6, cy, 2.2, theme.ink_dim);
        }
    }
}

/// Crisp graphical die (1..=6) with pips.
pub fn draw_die(rect: Rect, value: u8, fill: Color, pip_col: Color, border: Color) {
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, border);
    let pr = (rect.w.min(rect.h) * 0.105).max(2.0);
    let cx = rect.x + rect.w * 0.5;
    let cy = rect.y + rect.h * 0.5;
    let ox = rect.w * 0.25;
    let oy = rect.h * 0.25;
    let pips: &[(f32, f32)] = match value {
        1 => &[(0.0, 0.0)],
        2 => &[(-1.0, -1.0), (1.0, 1.0)],
        3 => &[(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)],
        4 => &[(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)],
        5 => &[(-1.0, -1.0), (1.0, -1.0), (0.0, 0.0), (-1.0, 1.0), (1.0, 1.0)],
        _ => &[(-1.0, -1.0), (1.0, -1.0), (-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)],
    };
    for &(px, py) in pips {
        draw_circle(cx + px * ox, cy + py * oy, pr, pip_col);
    }
}

pub fn draw_speaker_icon(r: Rect, c: Color, muted: bool, red: Color) {
    let s = r.w.min(r.h) * 0.44;
    let cx = r.x + r.w / 2.0 - s * 0.22;
    let cy = r.y + r.h / 2.0;
    draw_rectangle(cx - s * 0.48, cy - s * 0.20, s * 0.28, s * 0.40, c);
    draw_triangle(
        vec2(cx - s * 0.22, cy - s * 0.20),
        vec2(cx + s * 0.22, cy - s * 0.52),
        vec2(cx + s * 0.22, cy + s * 0.52),
        c,
    );
    draw_triangle(
        vec2(cx - s * 0.22, cy - s * 0.20),
        vec2(cx + s * 0.22, cy + s * 0.52),
        vec2(cx - s * 0.22, cy + s * 0.20),
        c,
    );
    if muted {
        draw_line(cx + s * 0.40, cy - s * 0.28, cx + s * 0.85, cy + s * 0.28, 2.2, red);
        draw_line(cx + s * 0.40, cy + s * 0.28, cx + s * 0.85, cy - s * 0.28, 2.2, red);
    } else {
        draw_line(cx + s * 0.42, cy - s * 0.22, cx + s * 0.42, cy + s * 0.22, 2.0, c);
        draw_line(cx + s * 0.66, cy - s * 0.38, cx + s * 0.66, cy + s * 0.38, 2.0, c);
    }
}
