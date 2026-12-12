//! Screen-space UI primitives, Nordic summer/white-night theme tokens,
//! WCAG contrast utilities, >= 14 CSS-px enforced text, and vector icons.

use std::cell::Cell;

use macroquad::prelude::*;

use crate::map::{Good, VALID_GLYPHS};
use crate::sim::PriceTrend;

#[allow(dead_code)]
pub const GLYPHS: &str = VALID_GLYPHS;

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub sea_deep_top: Color,
    pub sea_deep_bottom: Color,
    pub sea_mid: Color,
    pub sea_shallow: Color,
    pub sea_shoal: Color,
    pub sand: Color,
    pub granite: Color,
    pub forest_floor: Color,
    pub pine: Color,
    pub cottage: Color,
    pub label_plate: Color,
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
    pub lane: Color,
    pub gold: Color,
    pub green: Color,
    pub red: Color,
}

const fn hex_rgba(rgb: u32, a: f32) -> Color {
    Color::new(
        ((rgb >> 16) & 0xFF) as f32 / 255.0,
        ((rgb >> 8) & 0xFF) as f32 / 255.0,
        (rgb & 0xFF) as f32 / 255.0,
        a,
    )
}

impl Theme {
    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Theme {
                dark: true,
                sea_deep_top: hex_rgba(0x091D30, 1.0),
                sea_deep_bottom: hex_rgba(0x061423, 1.0),
                sea_mid: hex_rgba(0x0F2C46, 1.0),
                sea_shallow: hex_rgba(0x153B59, 1.0),
                sea_shoal: hex_rgba(0x1B4A66, 1.0),
                sand: hex_rgba(0x524C3A, 1.0),
                granite: hex_rgba(0x5E5550, 1.0),
                forest_floor: hex_rgba(0x2E432A, 1.0),
                pine: hex_rgba(0x1A321E, 1.0),
                cottage: hex_rgba(0x9E362B, 1.0),
                label_plate: hex_rgba(0x0A1626, 0.92),
                panel: hex_rgba(0x0B1526, 0.985),
                panel_alt: hex_rgba(0x122238, 0.99),
                border: hex_rgba(0x6287AD, 1.0),
                ink: hex_rgba(0xF3F8FE, 1.0),
                ink_dim: hex_rgba(0xB8C8DC, 1.0),
                btn: hex_rgba(0x14263F, 0.98),
                btn_hot: hex_rgba(0x1F395C, 1.0),
                btn_disabled: hex_rgba(0x0F1C2E, 0.85),
                accent: hex_rgba(0x38BDF8, 1.0),
                accent_hot: hex_rgba(0x7DD3FC, 1.0),
                accent_ink: hex_rgba(0x06101E, 1.0),
                lane: hex_rgba(0x88B8E6, 0.52),
                gold: hex_rgba(0xFBBF24, 1.0),
                green: hex_rgba(0x34D399, 1.0),
                red: hex_rgba(0xF87171, 1.0),
            }
        } else {
            Theme {
                dark: false,
                sea_deep_top: hex_rgba(0x5E9CC4, 1.0),
                sea_deep_bottom: hex_rgba(0x4F8DB8, 1.0),
                sea_mid: hex_rgba(0x79B3D3, 1.0),
                sea_shallow: hex_rgba(0x9ED0E2, 1.0),
                sea_shoal: hex_rgba(0xC4E6EE, 1.0),
                sand: hex_rgba(0xE8DCB4, 1.0),
                granite: hex_rgba(0xB9A9A1, 1.0),
                forest_floor: hex_rgba(0x6E8F5A, 1.0),
                pine: hex_rgba(0x2E5233, 1.0),
                cottage: hex_rgba(0xA3372A, 1.0),
                label_plate: hex_rgba(0xFFFFFF, 0.93),
                panel: hex_rgba(0xF9FCFF, 0.985),
                panel_alt: hex_rgba(0xEAF2FA, 0.99),
                border: hex_rgba(0x58738E, 1.0),
                ink: hex_rgba(0x0B182B, 1.0),
                ink_dim: hex_rgba(0x253A52, 1.0),
                btn: hex_rgba(0xE2EDF8, 0.99),
                btn_hot: hex_rgba(0xCBE0F5, 1.0),
                btn_disabled: hex_rgba(0xEBF1F7, 0.90),
                accent: hex_rgba(0x035B8E, 1.0),
                accent_hot: hex_rgba(0x024973, 1.0),
                accent_ink: hex_rgba(0xFFFFFF, 1.0),
                lane: hex_rgba(0x1A446E, 0.68),
                gold: hex_rgba(0x8A5200, 1.0),
                green: hex_rgba(0x0D6E3E, 1.0),
                red: hex_rgba(0xBD1E20, 1.0),
            }
        }
    }

    pub fn player_color(&self, owner: Option<u8>) -> Color {
        match (owner, self.dark) {
            (Some(0), true) => hex_rgba(0x5CAEFF, 1.0),  // You: Sky Ocean Blue
            (Some(0), false) => hex_rgba(0x144CC0, 1.0), // You: Deep Ocean Blue
            (Some(1), true) => hex_rgba(0xFF7D75, 1.0),  // Kari: Warm Coral Red
            (Some(1), false) => hex_rgba(0xB81D1D, 1.0), // Kari: Falu Brick Red
            (Some(2), true) => hex_rgba(0xF6B22B, 1.0),  // Signe: Ochre Gold
            (Some(2), false) => hex_rgba(0x995000, 1.0), // Signe: Deep Amber
            (Some(3), true) => hex_rgba(0xC996FF, 1.0),  // Olof: Nordic Lavender
            (Some(3), false) => hex_rgba(0x7022B0, 1.0), // Olof: Nordic Plum
            (_, true) => hex_rgba(0x9BA9BA, 1.0),        // Neutral Granite
            (_, false) => hex_rgba(0x4D5B6B, 1.0),       // Neutral Dark Granite
        }
    }

    pub fn player_badge_ink(&self, _owner: Option<u8>) -> Color {
        if self.dark {
            hex_rgba(0x070B12, 1.0)
        } else {
            hex_rgba(0xFFFFFF, 1.0)
        }
    }
}

/// Alpha-composite `fg` over opaque `bg`.
#[allow(dead_code)]
pub fn composite_over(fg: Color, bg: Color) -> Color {
    let a = fg.a.clamp(0.0, 1.0);
    Color::new(
        fg.r * a + bg.r * (1.0 - a),
        fg.g * a + bg.g * (1.0 - a),
        fg.b * a + bg.b * (1.0 - a),
        1.0,
    )
}

/// WCAG 2.1 relative luminance of an opaque sRGB color.
#[allow(dead_code)]
pub fn relative_luminance(c: Color) -> f32 {
    fn chan(v: f32) -> f32 {
        let v = v.clamp(0.0, 1.0);
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * chan(c.r) + 0.7152 * chan(c.g) + 0.0722 * chan(c.b)
}

/// WCAG 2.1 contrast ratio between `fg` (composited over `bg` if semi-transparent) and `bg`.
#[allow(dead_code)]
pub fn contrast_ratio(fg: Color, bg: Color) -> f32 {
    let fg_eff = if fg.a < 0.999 {
        composite_over(fg, bg)
    } else {
        fg
    };
    let l1 = relative_luminance(fg_eff);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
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
    pub release_consumed: bool,
}

#[derive(Clone, Debug)]
pub struct ButtonReg {
    pub id: String,
    pub rect: Rect,
    pub enabled: bool,
    pub label: String,
}

pub struct Ui {
    pub dpi: f32,
    pub theme: Theme,
    pub p: Pointer,
    warmed_dpi: f32,
    pub buttons: Vec<ButtonReg>,
    min_text_px: Cell<f32>,
}

const FONT_SIZES: [u16; 9] = [14, 15, 16, 18, 20, 24, 28, 32, 36];
const DESKTOP_SNAPS: [u16; 9] = [14, 15, 16, 18, 20, 24, 28, 32, 36];
const PROGGY_GLYPHS: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~äöåÄÖÅ·×";

impl Ui {
    pub const MIN_TEXT_PX: f32 = 14.0;

    pub fn new() -> Self {
        Ui {
            dpi: 1.0,
            theme: Theme::for_mode(true),
            p: Pointer::default(),
            warmed_dpi: -1.0,
            buttons: Vec::new(),
            min_text_px: Cell::new(f32::INFINITY),
        }
    }

    pub fn begin_frame(&mut self) {
        self.buttons.clear();
        self.min_text_px.set(f32::INFINITY);
    }

    pub fn min_text_px_frame(&self) -> f32 {
        let v = self.min_text_px.get();
        if v.is_finite() {
            v
        } else {
            Self::MIN_TEXT_PX
        }
    }

    pub fn warm_fonts(&mut self) {
        let dpi = macroquad::miniquad::window::dpi_scale();
        if (dpi - self.warmed_dpi).abs() < 0.005 {
            return;
        }
        self.warmed_dpi = dpi;
        unsafe {
            get_internal_gl().flush();
        }
        let chars: Vec<char> = PROGGY_GLYPHS.chars().collect();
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

    /// Map Unicode punctuation missing from ProggyClean (en-dash, minus, ellipsis, single chevrons)
    /// to crisp pre-warmed Latin-1 equivalents so the canvas never renders `.notdef` boxes.
    fn to_font_str(s: &str) -> std::borrow::Cow<'_, str> {
        if s.chars().all(|c| PROGGY_GLYPHS.contains(c)) {
            std::borrow::Cow::Borrowed(s)
        } else {
            let mut out = String::with_capacity(s.len() + 4);
            for c in s.chars() {
                match c {
                    '–' | '−' => out.push('-'),
                    '…' => out.push_str(".."),
                    '‹' => out.push('<'),
                    '›' => out.push('>'),
                    _ if PROGGY_GLYPHS.contains(c) => out.push(c),
                    _ => out.push('?'),
                }
            }
            std::borrow::Cow::Owned(out)
        }
    }

    fn font_px(&self, size: f32) -> (u16, f32) {
        let want = size.max(Self::MIN_TEXT_PX);
        if self.dpi <= 1.25 {
            // On 1x DPI desktop, snap >= 15.5 to >= 16px crisp integer bitmap stems, while still supporting 14/15.
            let min_snap = if want >= 15.5 { 16 } else { 14 };
            let fs = DESKTOP_SNAPS
                .into_iter()
                .filter(|&s| s >= min_snap)
                .min_by(|&a, &b| {
                    (a as f32 - want)
                        .abs()
                        .partial_cmp(&(b as f32 - want).abs())
                        .unwrap()
                })
                .unwrap_or(16);
            return (fs, 1.0);
        }
        let fs = FONT_SIZES
            .into_iter()
            .min_by(|&a, &b| {
                (a as f32 - want)
                    .abs()
                    .partial_cmp(&(b as f32 - want).abs())
                    .unwrap()
            })
            .unwrap_or(16);
        (fs, want / fs as f32)
    }

    fn use_integer_1x(&self, scale: f32) -> bool {
        (self.dpi - 1.0).abs() < 0.05 && (scale - 1.0).abs() < 0.01
    }

    fn char_adv_1x(fs: u16) -> f32 {
        measure_text("A", None, fs, 1.0).width.round().max(5.0)
    }

    pub fn text_size(&self, s: &str, size: f32) -> Vec2 {
        let size = size.max(Self::MIN_TEXT_PX);
        let s = Self::to_font_str(s);
        let (fs, scale) = self.font_px(size);
        if self.use_integer_1x(scale) {
            let w = s.chars().count() as f32 * Self::char_adv_1x(fs);
            return vec2(w, fs as f32);
        }
        let d = measure_text(s.as_ref(), None, fs, scale);
        vec2(d.width, size)
    }

    /// Truncate `s` with `…` so its measured width is `<= max_w`.
    pub fn ellipsize_with(s: &str, max_w: f32, measure: &dyn Fn(&str) -> f32) -> String {
        if max_w <= 0.0 || s.is_empty() {
            return String::new();
        }
        if measure(s) <= max_w {
            return s.to_string();
        }
        if measure("…") > max_w {
            return String::new();
        }
        let chars: Vec<char> = s.chars().collect();
        let mut lo = 0usize;
        let mut hi = chars.len();
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let prefix: String = chars[..mid].iter().collect();
            let cand = format!("{}…", prefix.trim_end());
            if measure(&cand) <= max_w {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        let prefix: String = chars[..lo].iter().collect();
        format!("{}…", prefix.trim_end())
    }

    pub fn ellipsize(&self, s: &str, size: f32, max_w: f32) -> String {
        let size = size.max(Self::MIN_TEXT_PX);
        Self::ellipsize_with(s, max_w, &|t| self.text_size(t, size).x)
    }

    /// Draw crisp text vertically centered on `cy`. Clamps size to `>= 14.0` CSS px.
    pub fn text(&self, s: &str, x: f32, cy: f32, size: f32, color: Color, align: Align) {
        let eff_size = size.max(Self::MIN_TEXT_PX);
        let s = Self::to_font_str(s);
        let s = s.as_ref();
        if s.trim().is_empty() && s.is_empty() {
            return;
        }
        if !s.trim().is_empty() {
            self.min_text_px
                .set(self.min_text_px.get().min(eff_size));
        }
        let (fs, scale) = self.font_px(eff_size);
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

    /// Fit text within `max_w` without ever shrinking below `MIN_TEXT_PX` (14.0); truncates with `…` if needed.
    #[allow(clippy::too_many_arguments)]
    pub fn text_fit(
        &self,
        s: &str,
        x: f32,
        cy: f32,
        max_size: f32,
        max_w: f32,
        color: Color,
        align: Align,
    ) {
        let cap = max_size.max(Self::MIN_TEXT_PX);
        if self.dpi <= 1.25 {
            for &cand in &[36.0f32, 32.0, 28.0, 24.0, 20.0, 18.0, 16.0, 15.0, 14.0] {
                if cand <= cap + 0.5 && self.text_size(s, cand).x <= max_w {
                    self.text(s, x, cy, cand, color, align);
                    return;
                }
            }
            let min_desk: f32 = if cap >= 15.5 { 16.0 } else { 14.0 };
            if self.text_size(s, 14.0).x <= max_w {
                self.text(s, x, cy, 14.0, color, align);
            } else {
                let trunc = self.ellipsize(s, min_desk.min(14.0), max_w);
                self.text(&trunc, x, cy, 14.0, color, align);
            }
            return;
        }

        let mut size = cap;
        for _ in 0..3 {
            let w = self.text_size(s, size).x;
            if w <= max_w || w <= 1.0 || size <= Self::MIN_TEXT_PX {
                break;
            }
            size = (size * (max_w / w) - 0.3).max(Self::MIN_TEXT_PX);
        }
        if self.text_size(s, size).x > max_w {
            let trunc = self.ellipsize(s, Self::MIN_TEXT_PX, max_w);
            self.text(&trunc, x, cy, Self::MIN_TEXT_PX, color, align);
        } else {
            self.text(s, x, cy, size, color, align);
        }
    }

    /// Word-wrapped left-aligned text (`>= 14 px`), returning the y center after the last line.
    #[allow(clippy::too_many_arguments)]
    pub fn text_wrap(
        &self,
        s: &str,
        x: f32,
        top_cy: f32,
        size: f32,
        max_w: f32,
        line_h: f32,
        max_lines: usize,
        color: Color,
    ) -> f32 {
        let size = size.max(Self::MIN_TEXT_PX);
        let mut lines: Vec<String> = Vec::with_capacity(max_lines);
        let mut cur = String::new();
        for word in s.split_whitespace() {
            let cand = if cur.is_empty() {
                word.to_string()
            } else {
                format!("{cur} {word}")
            };
            if !cur.is_empty()
                && self.text_size(&cand, size).x > max_w
                && lines.len() + 1 < max_lines
            {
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
            self.text_fit(
                line,
                x,
                top_cy + i as f32 * line_h,
                size,
                max_w,
                color,
                Align::Left,
            );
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

    /// Rounded backing plate for map labels and unit badges.
    pub fn plate(&self, r: Rect, fill: Color, outline: Option<Color>) {
        let rad = (r.h * 0.25).clamp(2.0, 5.0);
        draw_rectangle(r.x + rad, r.y, (r.w - rad * 2.0).max(0.0), r.h, fill);
        draw_rectangle(r.x, r.y + rad, r.w, (r.h - rad * 2.0).max(0.0), fill);
        draw_circle(r.x + rad, r.y + rad, rad, fill);
        draw_circle(r.right() - rad, r.y + rad, rad, fill);
        draw_circle(r.x + rad, r.bottom() - rad, rad, fill);
        draw_circle(r.right() - rad, r.bottom() - rad, rad, fill);
        if let Some(edge) = outline {
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, edge);
        }
    }

    fn hot(&self, r: Rect) -> bool {
        r.contains(self.p.pos)
    }

    pub fn register_target(&mut self, id: &str, r: Rect) {
        self.buttons.push(ButtonReg {
            id: id.to_string(),
            rect: r,
            enabled: true,
            label: String::new(),
        });
    }

    pub fn button_raw_labeled(
        &mut self,
        id: &str,
        r: Rect,
        enabled: bool,
        selected: bool,
        primary: bool,
        label: &str,
    ) -> bool {
        self.buttons.push(ButtonReg {
            id: id.to_string(),
            rect: r,
            enabled,
            label: label.to_string(),
        });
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
                if self.theme.dark { 0.30 } else { 0.20 },
            )
        } else if active || (hot && !self.p.down) {
            self.theme.btn_hot
        } else {
            self.theme.btn
        };
        draw_rectangle(r.x, r.y, r.w, r.h, fill);
        let edge = if !enabled {
            Color::new(
                self.theme.border.r,
                self.theme.border.g,
                self.theme.border.b,
                0.55,
            )
        } else if active {
            self.theme.gold
        } else if primary || selected || hot {
            self.theme.accent
        } else {
            self.theme.border
        };
        draw_rectangle_lines(
            r.x,
            r.y,
            r.w,
            r.h,
            if selected || primary { 2.5 } else { 1.5 },
            edge,
        );
        let clicked =
            !self.p.release_consumed && enabled && self.p.released && hot && pressed_inside;
        if clicked {
            self.p.consumed = true;
            self.p.release_consumed = true;
        }
        clicked
    }

    pub fn button_raw(
        &mut self,
        id: &str,
        r: Rect,
        enabled: bool,
        selected: bool,
        primary: bool,
    ) -> bool {
        self.button_raw_labeled(id, r, enabled, selected, primary, "")
    }

    pub fn button(&mut self, id: &str, r: Rect, label: &str, enabled: bool) -> bool {
        let clicked = self.button_raw_labeled(id, r, enabled, false, false, label);
        let col = if enabled {
            self.theme.ink
        } else {
            self.theme.ink_dim
        };
        let size = (r.h * 0.40).clamp(Self::MIN_TEXT_PX, 19.0);
        self.text_fit(
            label,
            r.x + r.w / 2.0,
            r.y + r.h / 2.0,
            size,
            (r.w - 10.0).max(16.0),
            col,
            Align::Center,
        );
        clicked
    }

    /// Button with an optional second line (e.g. narrow Trade buttons or `+1 Unit` with disabled reason).
    pub fn button_two_line(
        &mut self,
        id: &str,
        r: Rect,
        canonical_label: &str,
        line1: &str,
        line2: &str,
        enabled: bool,
    ) -> bool {
        let clicked = self.button_raw_labeled(id, r, enabled, false, false, canonical_label);
        let col1 = if enabled {
            self.theme.ink
        } else {
            self.theme.ink_dim
        };
        let col2 = self.theme.ink_dim;
        let max_w = (r.w - 8.0).max(16.0);
        let sz = if self.dpi <= 1.25 && r.h >= 50.0 {
            16.0
        } else {
            14.0
        };
        self.text_fit(
            line1,
            r.x + r.w * 0.5,
            r.y + r.h * 0.32,
            sz,
            max_w,
            col1,
            Align::Center,
        );
        self.text_fit(
            line2,
            r.x + r.w * 0.5,
            r.y + r.h * 0.70,
            14.0,
            max_w,
            col2,
            Align::Center,
        );
        clicked
    }

    pub fn button_toggle(&mut self, id: &str, r: Rect, label: &str, pressed: bool) -> bool {
        let clicked = self.button_raw_labeled(id, r, true, pressed, false, label);
        let col = if pressed {
            self.theme.ink
        } else {
            self.theme.ink_dim
        };
        let size = (r.h * 0.39).clamp(Self::MIN_TEXT_PX, 18.0);
        self.text_fit(
            label,
            r.x + r.w / 2.0,
            r.y + r.h / 2.0,
            size,
            (r.w - 8.0).max(16.0),
            col,
            Align::Center,
        );
        clicked
    }

    pub fn button_primary(&mut self, id: &str, r: Rect, label: &str, enabled: bool) -> bool {
        let clicked = self.button_raw_labeled(id, r, enabled, false, true, label);
        let col = if enabled {
            self.theme.accent_ink
        } else {
            self.theme.ink_dim
        };
        let size = (r.h * 0.42).clamp(Self::MIN_TEXT_PX, 20.0);
        self.text_fit(
            label,
            r.x + r.w / 2.0,
            r.y + r.h / 2.0,
            size,
            (r.w - 12.0).max(16.0),
            col,
            Align::Center,
        );
        clicked
    }

    pub fn pill(&self, label: &str, x: f32, cy: f32, size: f32, align: Align) -> Rect {
        let size = size.max(Self::MIN_TEXT_PX);
        let tw = self.text_size(label, size).x;
        let px = size * 0.55;
        let h = (size * 1.45).round();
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
        self.text(
            label,
            rx + w / 2.0,
            cy,
            size,
            self.theme.accent_ink,
            Align::Center,
        );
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
    draw_rectangle_lines(
        r.x - o - 2.0,
        r.y - o - 2.0,
        r.w + (o + 2.0) * 2.0,
        r.h + (o + 2.0) * 2.0,
        2.0,
        halo,
    );
    draw_rectangle_lines(r.x - o, r.y - o, r.w + o * 2.0, r.h + o * 2.0, 3.0, ring);
}

/// Resource icon (Tar barrel, Fish silhouette, Timber pine tree).
pub fn draw_good_icon(good: Good, cx: f32, cy: f32, r: f32, dark: bool) {
    match good {
        Good::Tar => {
            let fill = if dark {
                Color::new(0.86, 0.62, 0.28, 1.0)
            } else {
                Color::new(0.45, 0.28, 0.10, 1.0)
            };
            let hoop = if dark {
                Color::new(0.25, 0.16, 0.06, 1.0)
            } else {
                Color::new(0.92, 0.78, 0.55, 1.0)
            };
            draw_rectangle(cx - r * 0.65, cy - r * 0.78, r * 1.3, r * 1.56, fill);
            draw_line(
                cx - r * 0.68,
                cy - r * 0.32,
                cx + r * 0.68,
                cy - r * 0.32,
                1.8,
                hoop,
            );
            draw_line(
                cx - r * 0.68,
                cy + r * 0.32,
                cx + r * 0.68,
                cy + r * 0.32,
                1.8,
                hoop,
            );
        }
        Good::Fish => {
            let col = if dark {
                Color::new(0.38, 0.80, 0.98, 1.0)
            } else {
                Color::new(0.08, 0.44, 0.72, 1.0)
            };
            draw_poly(cx - r * 0.12, cy, 8, r * 0.68, 0.0, col);
            draw_triangle(
                vec2(cx + r * 0.32, cy),
                vec2(cx + r * 0.88, cy - r * 0.55),
                vec2(cx + r * 0.88, cy + r * 0.55),
                col,
            );
        }
        Good::Timber => {
            let pine = if dark {
                Color::new(0.28, 0.82, 0.50, 1.0)
            } else {
                Color::new(0.12, 0.50, 0.26, 1.0)
            };
            let trunk = Color::new(0.48, 0.32, 0.18, 1.0);
            draw_rectangle(cx - r * 0.18, cy + r * 0.32, r * 0.36, r * 0.55, trunk);
            draw_triangle(
                vec2(cx, cy - r * 0.95),
                vec2(cx - r * 0.78, cy + r * 0.08),
                vec2(cx + r * 0.78, cy + r * 0.08),
                pine,
            );
            draw_triangle(
                vec2(cx, cy - r * 0.42),
                vec2(cx - r * 0.88, cy + r * 0.45),
                vec2(cx + r * 0.88, cy + r * 0.45),
                pine,
            );
        }
    }
}

/// Vector crossed-swords icon for Attack lanes and Conquer dock hints.
pub fn draw_swords_icon(cx: f32, cy: f32, r: f32, col: Color) {
    // Two crossed diagonal blades + perpendicular crossguards
    draw_line(cx - r * 0.8, cy + r * 0.8, cx + r * 0.85, cy - r * 0.85, 2.2, col);
    draw_line(cx + r * 0.8, cy + r * 0.8, cx - r * 0.85, cy - r * 0.85, 2.2, col);
    // Crossguards near lower-left and lower-right hilts
    draw_line(cx - r * 0.72, cy + r * 0.18, cx - r * 0.18, cy + r * 0.72, 2.0, col);
    draw_line(cx + r * 0.72, cy + r * 0.18, cx + r * 0.18, cy + r * 0.72, 2.0, col);
}

/// Vector directional arrow icon for Move lanes and Conquer dock hints.
pub fn draw_arrow_icon(cx: f32, cy: f32, dir: Vec2, r: f32, col: Color) {
    let d = dir.normalize_or_zero();
    let d = if d.length_squared() < 0.01 {
        vec2(1.0, 0.0)
    } else {
        d
    };
    let p = vec2(-d.y, d.x);
    let tail = vec2(cx, cy) - d * (r * 0.85);
    let head = vec2(cx, cy) + d * (r * 0.85);
    draw_line(tail.x, tail.y, head.x - d.x * (r * 0.35), head.y - d.y * (r * 0.35), 2.3, col);
    draw_triangle(
        head,
        head - d * (r * 0.9) + p * (r * 0.65),
        head - d * (r * 0.9) - p * (r * 0.65),
        col,
    );
}

/// Vector magnifier-minus icon for the map `Fit` (`zoom_reset`) button.
pub fn draw_zoom_reset_icon(r: Rect, col: Color) {
    let cx = r.x + r.w * 0.45;
    let cy = r.y + r.h * 0.45;
    let rad = r.w.min(r.h) * 0.22;
    draw_circle_lines(cx, cy, rad, 2.2, col);
    draw_line(cx - rad * 0.55, cy, cx + rad * 0.55, cy, 2.2, col);
    draw_line(
        cx + rad * 0.70,
        cy + rad * 0.70,
        cx + rad * 1.35,
        cy + rad * 1.35,
        2.6,
        col,
    );
}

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

/// Crisp graphical die (1..=6) with high-contrast pips.
pub fn draw_die(rect: Rect, value: u8, fill: Color, pip_col: Color, border: Color) {
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, border);
    let pr = (rect.w.min(rect.h) * 0.105).max(2.5);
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
        _ => &[
            (-1.0, -1.0),
            (1.0, -1.0),
            (-1.0, 0.0),
            (1.0, 0.0),
            (-1.0, 1.0),
            (1.0, 1.0),
        ],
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
        draw_line(
            cx + s * 0.40,
            cy - s * 0.28,
            cx + s * 0.85,
            cy + s * 0.28,
            2.2,
            red,
        );
        draw_line(
            cx + s * 0.40,
            cy + s * 0.28,
            cx + s * 0.85,
            cy - s * 0.28,
            2.2,
            red,
        );
    } else {
        draw_line(
            cx + s * 0.42,
            cy - s * 0.22,
            cx + s * 0.42,
            cy + s * 0.22,
            2.0,
            c,
        );
        draw_line(
            cx + s * 0.66,
            cy - s * 0.38,
            cx + s * 0.66,
            cy + s * 0.38,
            2.0,
            c,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{island_outline, IslandSize};

    #[test]
    fn test_u_t1_contrast_ratio_basics() {
        let white = Color::new(1.0, 1.0, 1.0, 1.0);
        let black = Color::new(0.0, 0.0, 0.0, 1.0);
        let cr = contrast_ratio(white, black);
        assert!((cr - 21.0).abs() < 0.05, "white vs black = {cr}");
        assert!((contrast_ratio(white, white) - 1.0).abs() < 1e-5);
        let c = hex_rgba(0x336699, 1.0);
        assert!((contrast_ratio(c, c) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn test_u_t2_theme_contrast_pairs_light_and_dark() {
        for dark in [false, true] {
            let t = Theme::for_mode(dark);
            let mode = if dark { "dark" } else { "light" };
            let bg_base = t.sea_deep_top;
            let panel_solid = composite_over(t.panel, bg_base);
            let panel_alt_solid = composite_over(t.panel_alt, panel_solid);

            assert!(
                contrast_ratio(t.ink, panel_solid) >= 4.5,
                "{mode}: ink/panel < 4.5"
            );
            assert!(
                contrast_ratio(t.ink, panel_alt_solid) >= 4.5,
                "{mode}: ink/panel_alt < 4.5"
            );

            let plate_sea = composite_over(t.label_plate, t.sea_mid);
            let plate_granite = composite_over(t.label_plate, t.granite);
            assert!(
                contrast_ratio(t.ink, plate_sea) >= 4.5,
                "{mode}: ink/label_plate(sea) < 4.5"
            );
            assert!(
                contrast_ratio(t.ink, plate_granite) >= 4.5,
                "{mode}: ink/label_plate(granite) < 4.5"
            );

            assert!(
                contrast_ratio(t.ink_dim, panel_solid) >= 4.5,
                "{mode}: ink_dim/panel < 4.5"
            );
            assert!(
                contrast_ratio(t.ink_dim, panel_alt_solid) >= 4.5,
                "{mode}: ink_dim/panel_alt < 4.5"
            );

            assert!(
                contrast_ratio(t.accent_ink, t.accent) >= 4.5,
                "{mode}: accent_ink/accent < 4.5"
            );

            for p in [Some(0), Some(1), Some(2), Some(3), None] {
                let pc = t.player_color(p);
                let bi = t.player_badge_ink(p);
                let cr_badge = contrast_ratio(bi, pc);
                assert!(
                    cr_badge >= 4.5,
                    "{mode}: badge_ink/player_color({p:?}) = {cr_badge:.2} < 4.5"
                );
                if p.is_some() {
                    let cr_shoal = contrast_ratio(pc, t.sea_shoal);
                    let cr_sand = contrast_ratio(pc, t.sand);
                    assert!(
                        cr_shoal >= 3.0,
                        "{mode}: player_color({p:?})/sea_shoal = {cr_shoal:.2} < 3.0"
                    );
                    assert!(
                        cr_sand >= 3.0,
                        "{mode}: player_color({p:?})/sand = {cr_sand:.2} < 3.0"
                    );
                }
            }

            let cr_border = contrast_ratio(t.border, panel_solid);
            assert!(
                cr_border >= 3.0,
                "{mode}: border/panel = {cr_border:.2} < 3.0"
            );

            let dis_bg = composite_over(t.btn_disabled, panel_solid);
            let cr_dis = contrast_ratio(t.ink_dim, dis_bg);
            assert!(
                cr_dis >= 4.5,
                "{mode}: disabled_text/btn_disabled = {cr_dis:.2} < 4.5"
            );
        }
    }

    #[test]
    fn test_u_t5_island_outline_star_shaped_and_deterministic() {
        let cases = [
            (IslandSize::Skerry, 14),
            (IslandSize::Small, 22),
            (IslandSize::Medium, 30),
            (IslandSize::Large, 40),
        ];
        for (size, want_k) in cases {
            for seed in [1u32, 101, 2026, 99999] {
                let pts = island_outline(seed, size);
                assert_eq!(pts.len(), want_k);
                assert_eq!(pts, island_outline(seed, size));

                let mut prev_angle = -1.0f32;
                for &(x, y) in &pts {
                    let rho = x.hypot(y);
                    assert!(
                        rho >= 0.55 - 1e-4,
                        "{size:?} seed {seed} had rho {rho} < 0.55"
                    );
                    let mut ang = y.atan2(x).rem_euclid(std::f32::consts::TAU);
                    if ang < 1e-5 && prev_angle < 0.0 {
                        ang = 0.0;
                    }
                    assert!(
                        ang > prev_angle,
                        "angles not strictly increasing: {ang} <= {prev_angle}"
                    );
                    prev_angle = ang;
                }
            }
        }
    }

    #[test]
    fn test_u_t6_ellipsize_respects_max_w_and_suffix() {
        // Fake measure: 8 px per character
        let measure = |s: &str| -> f32 { s.chars().count() as f32 * 8.0 };

        assert_eq!(Ui::ellipsize_with("Korpo", 80.0, &measure), "Korpo");
        let t = Ui::ellipsize_with("Helsinki–Porvoo", 64.0, &measure);
        assert!(measure(&t) <= 64.0, "width {} > 64", measure(&t));
        assert!(t.ends_with('…'), "expected ellipsis suffix, got {t}");
        assert_eq!(Ui::ellipsize_with("Korpo", 4.0, &measure), "");
    }
}
