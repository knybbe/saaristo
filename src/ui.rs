//! Screen-space UI primitives, embedded antialiased sans-serif typography,
//! Nordic summer/white-night theme tokens, WCAG contrast utilities, and vector pictograms.

use std::borrow::Cow;
use std::cell::Cell;

use macroquad::prelude::*;

use crate::map::{Good, VALID_GLYPHS};
use crate::sim::PriceTrend;

#[allow(dead_code)]
pub const GLYPHS: &str = VALID_GLYPHS;

const UI_FONT_REGULAR: &[u8] = include_bytes!("fonts/ui-regular.ttf");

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
                label_plate: hex_rgba(0x0A1626, 0.93),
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
                label_plate: hex_rgba(0xFFFFFF, 0.94),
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

    /// Saturated, high-contrast seat colour used for shore bands, pennants, badges, and standings bars.
    pub fn player_color(&self, owner: Option<u8>) -> Color {
        match (owner, self.dark) {
            (Some(0), true) => hex_rgba(0x4DA8FF, 1.0),  // You: Vivid Cobalt Sky Blue
            (Some(0), false) => hex_rgba(0x0057D9, 1.0), // You: Saturated Cobalt Blue
            (Some(1), true) => hex_rgba(0xFF6E6A, 1.0),  // Kari: Vivid Coral Crimson
            (Some(1), false) => hex_rgba(0xD4143A, 1.0), // Kari: Saturated Crimson Red
            (Some(2), true) => hex_rgba(0xFFB824, 1.0),  // Signe: Vivid Golden Amber
            (Some(2), false) => hex_rgba(0xA36600, 1.0), // Signe: Rich Amber-Ochre
            (Some(3), true) => hex_rgba(0xD980FF, 1.0),  // Olof: Vivid Orchid Purple
            (Some(3), false) => hex_rgba(0x8A18C8, 1.0), // Olof: Royal Magenta-Purple
            (_, true) => hex_rgba(0x9BA9BA, 1.0),        // Neutral Granite
            (_, false) => hex_rgba(0x4D5B6B, 1.0),       // Neutral Dark Granite
        }
    }

    /// Semi-transparent saturated land tint (~44-48% alpha) making owned islands unmistakable at a glance.
    pub fn player_tint(&self, owner: Option<u8>) -> Color {
        match (owner, self.dark) {
            (Some(0), true) => hex_rgba(0x2E94FF, 0.44),
            (Some(0), false) => hex_rgba(0x1A75FF, 0.45),
            (Some(1), true) => hex_rgba(0xFF4747, 0.44),
            (Some(1), false) => hex_rgba(0xF2264B, 0.44),
            (Some(2), true) => hex_rgba(0xFFB014, 0.44),
            (Some(2), false) => hex_rgba(0xFFB000, 0.48),
            (Some(3), true) => hex_rgba(0xC45EFF, 0.44),
            (Some(3), false) => hex_rgba(0xAD3BFF, 0.45),
            _ => Color::new(0.0, 0.0, 0.0, 0.0),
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

/// Perceptual OkLab Euclidean distance between two opaque sRGB colours.
#[allow(dead_code)]
pub fn oklab_distance(a: Color, b: Color) -> f32 {
    fn lin(v: f32) -> f32 {
        let v = v.clamp(0.0, 1.0);
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    fn to_oklab(c: Color) -> (f32, f32, f32) {
        let (r, g, b) = (lin(c.r), lin(c.g), lin(c.b));
        let l = (0.41222147 * r + 0.53633255 * g + 0.051445995 * b).cbrt();
        let m = (0.2119035 * r + 0.6806995 * g + 0.10739696 * b).cbrt();
        let s = (0.08830246 * r + 0.28171885 * g + 0.6299787 * b).cbrt();
        (
            0.21045426 * l + 0.7936178 * m - 0.004072047 * s,
            1.9779985 * l - 2.4285922 * m + 0.4505937 * s,
            0.025904037 * l + 0.78277177 * m - 0.80867577 * s,
        )
    }
    let (l1, a1, b1) = to_oklab(a);
    let (l2, a2, b2) = to_oklab(b);
    ((l1 - l2).powi(2) + (a1 - a2).powi(2) + (b1 - b2).powi(2)).sqrt()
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
    font_reg: Option<Font>,
    warmed_dpi: f32,
    pub buttons: Vec<ButtonReg>,
    hover_tips: Vec<(Rect, String)>,
    min_text_px: Cell<f32>,
}

const FONT_SIZES: [u16; 7] = [14, 16, 18, 20, 24, 28, 36];

impl Ui {
    pub const MIN_TEXT_PX: f32 = 14.0;

    pub fn new() -> Self {
        Ui {
            dpi: 1.0,
            theme: Theme::for_mode(true),
            p: Pointer::default(),
            font_reg: None,
            warmed_dpi: -1.0,
            buttons: Vec::new(),
            hover_tips: Vec::new(),
            min_text_px: Cell::new(f32::INFINITY),
        }
    }

    pub fn begin_frame(&mut self) {
        self.buttons.clear();
        self.hover_tips.clear();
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
        if self.font_reg.is_none() {
            let mut reg =
                load_ttf_font_from_bytes(UI_FONT_REGULAR).expect("embedded UI regular font valid");
            reg.set_filter(FilterMode::Linear);
            set_default_font(reg.clone());
            self.font_reg = Some(reg);
        }

        let dpi = macroquad::miniquad::window::dpi_scale();
        if (dpi - self.warmed_dpi).abs() < 0.005 {
            return;
        }
        self.warmed_dpi = dpi;
        unsafe {
            get_internal_gl().flush();
        }
        let chars: Vec<char> = VALID_GLYPHS.chars().collect();
        if let Some(reg) = &self.font_reg {
            for fs in FONT_SIZES {
                let actual = (fs as f32 * dpi).ceil() as u16;
                reg.populate_font_cache(&chars, actual);
            }
            draw_text_ex(
                " ",
                -9999.0,
                -9999.0,
                TextParams {
                    font: Some(reg),
                    font_size: FONT_SIZES[0],
                    font_scale: 1.0,
                    color: Color::new(0.0, 0.0, 0.0, 0.0),
                    ..Default::default()
                },
            );
        }
        unsafe {
            get_internal_gl().flush();
        }
    }

    /// Pass all pre-warmed `VALID_GLYPHS` (incl. Finnish diacritics and real typographic dashes/ellipsis)
    /// straight through to the antialiased font; only replace unexpected out-of-set codepoints.
    fn sanitize_str(s: &str) -> Cow<'_, str> {
        if s.chars().all(|c| VALID_GLYPHS.contains(c)) {
            Cow::Borrowed(s)
        } else {
            let mut out = String::with_capacity(s.len());
            for c in s.chars() {
                if VALID_GLYPHS.contains(c) {
                    out.push(c);
                } else if c.is_whitespace() {
                    out.push(' ');
                } else {
                    out.push('?');
                }
            }
            Cow::Owned(out)
        }
    }

    fn font_px(&self, size: f32) -> (u16, f32) {
        let want = size.max(Self::MIN_TEXT_PX);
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

    fn bold_shift(size: f32, bold: bool) -> f32 {
        if bold {
            (size * 0.036).clamp(0.5, 0.95)
        } else {
            0.0
        }
    }

    fn snap_px(&self, v: f32) -> f32 {
        let d = self.dpi.max(1.0);
        (v * d).round() / d
    }

    fn text_size_weight(&self, s: &str, size: f32, bold: bool) -> Vec2 {
        let size = size.max(Self::MIN_TEXT_PX);
        let s = Self::sanitize_str(s);
        let (fs, scale) = self.font_px(size);
        let d = measure_text(s.as_ref(), self.font_reg.as_ref(), fs, scale);
        let extra = if s.is_empty() {
            0.0
        } else {
            Self::bold_shift(size, bold)
        };
        vec2(d.width + extra, size)
    }

    pub fn text_size(&self, s: &str, size: f32) -> Vec2 {
        self.text_size_weight(s, size, false)
    }

    pub fn text_size_bold(&self, s: &str, size: f32) -> Vec2 {
        self.text_size_weight(s, size, true)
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

    pub fn ellipsize_weight(&self, s: &str, size: f32, max_w: f32, bold: bool) -> String {
        let size = size.max(Self::MIN_TEXT_PX);
        Self::ellipsize_with(s, max_w, &|t| self.text_size_weight(t, size, bold).x)
    }

    #[allow(dead_code)]
    pub fn ellipsize(&self, s: &str, size: f32, max_w: f32) -> String {
        self.ellipsize_weight(s, size, max_w, false)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text_weight(
        &self,
        s: &str,
        x: f32,
        cy: f32,
        size: f32,
        color: Color,
        align: Align,
        bold: bool,
    ) {
        let eff_size = size.max(Self::MIN_TEXT_PX);
        let s = Self::sanitize_str(s);
        let s = s.as_ref();
        if s.is_empty() {
            return;
        }
        if !s.trim().is_empty() {
            self.min_text_px
                .set(self.min_text_px.get().min(eff_size));
        }
        let (fs, scale) = self.font_px(eff_size);
        let font_opt = self.font_reg.as_ref();
        let d = measure_text(s, font_opt, fs, scale);
        let cap = measure_text("H", font_opt, fs, scale);
        let shift = Self::bold_shift(eff_size, bold);
        let total_w = d.width + shift;
        let dx = match align {
            Align::Left => x,
            Align::Center => x - total_w * 0.5,
            Align::Right => x - total_w,
        };
        let x0 = self.snap_px(dx);
        let y0 = self.snap_px(cy + cap.offset_y - cap.height * 0.5);
        let params = TextParams {
            font: font_opt,
            font_size: fs,
            font_scale: scale,
            color,
            ..Default::default()
        };
        draw_text_ex(s, x0, y0, params.clone());
        if bold {
            draw_text_ex(s, x0 + shift, y0, params);
        }
    }

    /// Draw crisp antialiased text vertically centered on `cy`. Clamps size to `>= 14.0` CSS px.
    pub fn text(&self, s: &str, x: f32, cy: f32, size: f32, color: Color, align: Align) {
        self.draw_text_weight(s, x, cy, size, color, align, false);
    }

    /// Draw bold antialiased text vertically centered on `cy`. Clamps size to `>= 14.0` CSS px.
    pub fn text_bold(&self, s: &str, x: f32, cy: f32, size: f32, color: Color, align: Align) {
        self.draw_text_weight(s, x, cy, size, color, align, true);
    }

    #[allow(clippy::too_many_arguments)]
    fn text_fit_weight(
        &self,
        s: &str,
        x: f32,
        cy: f32,
        max_size: f32,
        max_w: f32,
        color: Color,
        align: Align,
        bold: bool,
    ) {
        let cap = max_size.max(Self::MIN_TEXT_PX);
        let mut size = cap;
        for _ in 0..3 {
            let w = self.text_size_weight(s, size, bold).x;
            if w <= max_w || w <= 1.0 || size <= Self::MIN_TEXT_PX {
                break;
            }
            size = (size * (max_w / w) - 0.3).max(Self::MIN_TEXT_PX);
        }
        if self.text_size_weight(s, size, bold).x > max_w {
            let trunc = self.ellipsize_weight(s, Self::MIN_TEXT_PX, max_w, bold);
            self.draw_text_weight(&trunc, x, cy, Self::MIN_TEXT_PX, color, align, bold);
        } else {
            self.draw_text_weight(s, x, cy, size, color, align, bold);
        }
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
        self.text_fit_weight(s, x, cy, max_size, max_w, color, align, false);
    }

    /// Fit bold text within `max_w` without ever shrinking below `MIN_TEXT_PX` (14.0).
    #[allow(clippy::too_many_arguments)]
    pub fn text_fit_bold(
        &self,
        s: &str,
        x: f32,
        cy: f32,
        max_size: f32,
        max_w: f32,
        color: Color,
        align: Align,
    ) {
        self.text_fit_weight(s, x, cy, max_size, max_w, color, align, true);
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

    pub fn add_hover_tip(&mut self, r: Rect, label: impl Into<String>) {
        self.hover_tips.push((r, label.into()));
    }

    /// Draw a resource pictogram paired with `label` (e.g. `"4"` or `"+2 Tar"`), registering an optional hover tooltip.
    /// Returns the total horizontal width drawn.
    #[allow(clippy::too_many_arguments)]
    pub fn good_pair(
        &mut self,
        good: Good,
        label: &str,
        x: f32,
        cy: f32,
        font_sz: f32,
        icon_r: f32,
        color: Color,
        bold: bool,
        tip: Option<String>,
    ) -> f32 {
        let font_sz = font_sz.max(Self::MIN_TEXT_PX);
        draw_good_icon(good, x + icon_r, cy, icon_r, self.theme.dark);
        let tx = x + icon_r * 2.0 + 3.0;
        let tw = if bold {
            self.text_bold(label, tx, cy, font_sz, color, Align::Left);
            self.text_size_bold(label, font_sz).x
        } else {
            self.text(label, tx, cy, font_sz, color, Align::Left);
            self.text_size(label, font_sz).x
        };
        let total_w = icon_r * 2.0 + 3.0 + tw;
        if let Some(t) = tip {
            let hr = Rect::new(x - 2.0, cy - icon_r - 4.0, total_w + 4.0, icon_r * 2.0 + 8.0);
            self.hover_tips.push((hr, t));
        }
        total_w
    }

    /// Render any active desktop mouse-hover tooltip on top of HUD/dock controls.
    pub fn draw_hover_tips(&self, allow: bool) {
        if !allow || self.p.down {
            return;
        }
        let Some((hr, txt)) = self
            .hover_tips
            .iter()
            .rev()
            .find(|(r, _)| r.contains(self.p.pos))
        else {
            return;
        };
        let sz = 14.0;
        let tw = self.text_size_bold(txt, sz).x + 14.0;
        let th = 24.0;
        let sw = screen_width();
        let sh = screen_height();
        let tx = (hr.center().x - tw * 0.5).clamp(6.0, (sw - tw - 6.0).max(6.0));
        let ty = if hr.bottom() + 6.0 + th <= sh - 4.0 {
            hr.bottom() + 6.0
        } else {
            (hr.y - th - 6.0).max(4.0)
        };
        let tr = Rect::new(tx.round(), ty.round(), tw.round(), th);
        self.plate(tr, self.theme.panel, Some(self.theme.accent));
        self.text_bold(
            txt,
            tr.x + tr.w * 0.5,
            tr.y + tr.h * 0.5,
            sz,
            self.theme.ink,
            Align::Center,
        );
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

    /// Owner-distinct unit badge plate with per-seat secondary shape cues for colour-blind players.
    pub fn seat_badge_plate(&self, r: Rect, owner: Option<u8>, fill: Color, halo: Color) {
        match owner {
            Some(0) => {
                // You (Y): Full rounded capsule pill + crisp inner border
                let rad = (r.h * 0.48).min(r.w * 0.45);
                draw_rectangle(
                    r.x + rad - 1.0,
                    r.y - 1.0,
                    (r.w - rad * 2.0 + 2.0).max(0.0),
                    r.h + 2.0,
                    halo,
                );
                draw_circle(r.x + rad, r.y + r.h * 0.5, rad + 1.0, halo);
                draw_circle(r.right() - rad, r.y + r.h * 0.5, rad + 1.0, halo);

                draw_rectangle(r.x + rad, r.y, (r.w - rad * 2.0).max(0.0), r.h, fill);
                draw_circle(r.x + rad, r.y + r.h * 0.5, rad, fill);
                draw_circle(r.right() - rad, r.y + r.h * 0.5, rad, fill);
            }
            Some(1) => {
                // Kari (K): Chamfered octagonal tag
                let c = (r.h * 0.28).clamp(3.0, 5.5);
                let draw_oct = | pad: f32, col: Color | {
                    let x0 = r.x - pad;
                    let y0 = r.y - pad;
                    let x1 = r.right() + pad;
                    let y1 = r.bottom() + pad;
                    let cc = c + pad * 0.4;
                    draw_rectangle(x0 + cc, y0, (x1 - x0 - cc * 2.0).max(0.0), y1 - y0, col);
                    draw_rectangle(x0, y0 + cc, x1 - x0, (y1 - y0 - cc * 2.0).max(0.0), col);
                    draw_triangle(vec2(x0, y0 + cc), vec2(x0 + cc, y0), vec2(x0 + cc, y0 + cc), col);
                    draw_triangle(vec2(x1 - cc, y0), vec2(x1, y0 + cc), vec2(x1 - cc, y0 + cc), col);
                    draw_triangle(vec2(x0, y1 - cc), vec2(x0 + cc, y1), vec2(x0 + cc, y1 - cc), col);
                    draw_triangle(vec2(x1 - cc, y1), vec2(x1, y1 - cc), vec2(x1 - cc, y1 - cc), col);
                };
                draw_oct(1.2, halo);
                draw_oct(0.0, fill);
            }
            Some(2) => {
                // Signe (S): Rounded shield plate with top & bottom accent rule
                self.plate(
                    Rect::new(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0),
                    halo,
                    None,
                );
                self.plate(r, fill, None);
                let bi = self.theme.player_badge_ink(owner);
                let pip = Color::new(bi.r, bi.g, bi.b, 0.55);
                draw_line(r.x + 3.0, r.y + 1.5, r.right() - 3.0, r.y + 1.5, 1.4, pip);
                draw_line(
                    r.x + 3.0,
                    r.bottom() - 1.5,
                    r.right() - 3.0,
                    r.bottom() - 1.5,
                    1.4,
                    pip,
                );
            }
            Some(3) => {
                // Olof (O): Squared plate with bold vertical side-bars
                draw_rectangle(r.x - 1.2, r.y - 1.2, r.w + 2.4, r.h + 2.4, halo);
                draw_rectangle(r.x, r.y, r.w, r.h, fill);
                let bi = self.theme.player_badge_ink(owner);
                let bar = Color::new(bi.r, bi.g, bi.b, 0.55);
                draw_rectangle(r.x + 1.2, r.y + 2.0, 2.2, (r.h - 4.0).max(2.0), bar);
                draw_rectangle(r.right() - 3.4, r.y + 2.0, 2.2, (r.h - 4.0).max(2.0), bar);
            }
            _ => {
                // Neutral (·): Muted stone rectangle with crisp 1px border
                self.plate(r, fill, Some(halo));
            }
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
                if self.theme.dark { 0.32 } else { 0.22 },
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
        let size = (r.h * 0.39).clamp(Self::MIN_TEXT_PX, 18.0);
        self.text_fit_bold(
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
        let sz = if r.h >= 50.0 { 15.0 } else { 14.0 };
        self.text_fit_bold(
            line1,
            r.x + r.w * 0.5,
            r.y + r.h * 0.31,
            sz,
            max_w,
            col1,
            Align::Center,
        );
        self.text_fit(
            line2,
            r.x + r.w * 0.5,
            r.y + r.h * 0.72,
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
        let size = (r.h * 0.38).clamp(Self::MIN_TEXT_PX, 17.0);
        self.text_fit_weight(
            label,
            r.x + r.w / 2.0,
            r.y + r.h / 2.0,
            size,
            (r.w - 8.0).max(16.0),
            col,
            Align::Center,
            pressed,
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
        let size = (r.h * 0.41).clamp(Self::MIN_TEXT_PX, 19.0);
        self.text_fit_bold(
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
        let tw = self.text_size_bold(label, size).x;
        let px = size * 0.55;
        let h = (size * 1.48).round();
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
        self.text_bold(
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

/// Procedural resource pictogram (`r` = half-size, e.g. `8.0..9.5` -> `16..19` CSS px):
/// - `Tar`: bulging dark-brown/charcoal tar barrel with curved sides, lid, and metal hoops.
/// - `Fish`: sleek blue fish silhouette with forked V-tail, dorsal fin, and eye.
/// - `Timber`: three-tier green Nordic spruce/pine with brown log trunk.
pub fn draw_good_icon(good: Good, cx: f32, cy: f32, r: f32, dark: bool) {
    let center = vec2(cx, cy);
    match good {
        Good::Tar => {
            let rim = if dark {
                hex_rgba(0xE8BA78, 0.90)
            } else {
                hex_rgba(0x160C05, 0.95)
            };
            let body = if dark {
                hex_rgba(0x4A2C14, 1.0)
            } else {
                hex_rgba(0x2E1A0C, 1.0)
            };
            let tar_top = hex_rgba(0x120A05, 1.0);
            let hoop = if dark {
                hex_rgba(0xF6C768, 1.0)
            } else {
                hex_rgba(0xE5A93C, 1.0)
            };

            // 8-vertex bulging barrel polygon
            let mk_pts = |pad: f32| -> [Vec2; 8] {
                let wt = r * 0.54 + pad;
                let wm = r * 0.78 + pad;
                let ht = r * 0.88 + pad;
                let hm = r * 0.36 + pad * 0.3;
                [
                    vec2(cx - wt, cy - ht),
                    vec2(cx + wt, cy - ht),
                    vec2(cx + wm, cy - hm),
                    vec2(cx + wm, cy + hm),
                    vec2(cx + wt, cy + ht),
                    vec2(cx - wt, cy + ht),
                    vec2(cx - wm, cy + hm),
                    vec2(cx - wm, cy - hm),
                ]
            };
            let outer = mk_pts(0.9);
            for i in 0..8 {
                draw_triangle(center, outer[i], outer[(i + 1) % 8], rim);
            }
            let inner = mk_pts(0.0);
            for i in 0..8 {
                draw_triangle(center, inner[i], inner[(i + 1) % 8], body);
            }
            // Dark tar lid sheen + vertical stave groove
            draw_rectangle(cx - r * 0.44, cy - r * 0.82, r * 0.88, r * 0.22, tar_top);
            draw_line(
                cx,
                cy - r * 0.60,
                cx,
                cy + r * 0.82,
                1.1,
                Color::new(0.06, 0.03, 0.01, 0.65),
            );
            // Two bright barrel hoops across the bilge
            let hw = r * 0.77;
            let hy = r * 0.34;
            draw_line(cx - hw, cy - hy, cx + hw, cy - hy, 2.0, hoop);
            draw_line(cx - hw, cy + hy, cx + hw, cy + hy, 2.0, hoop);
        }
        Good::Fish => {
            let col = if dark {
                hex_rgba(0x4CC4FF, 1.0)
            } else {
                hex_rgba(0x0A64C4, 1.0)
            };
            let eye = if dark {
                hex_rgba(0x071320, 1.0)
            } else {
                hex_rgba(0xFFFFFF, 1.0)
            };
            // Sleek almond fish body facing left
            let bc = vec2(cx - r * 0.20, cy);
            let body_pts = [
                vec2(cx - r * 0.98, cy),
                vec2(cx - r * 0.56, cy - r * 0.44),
                vec2(cx - r * 0.10, cy - r * 0.56),
                vec2(cx + r * 0.36, cy - r * 0.20),
                vec2(cx + r * 0.36, cy + r * 0.20),
                vec2(cx - r * 0.10, cy + r * 0.56),
                vec2(cx - r * 0.56, cy + r * 0.44),
            ];
            for i in 0..body_pts.len() {
                draw_triangle(bc, body_pts[i], body_pts[(i + 1) % body_pts.len()], col);
            }
            // Dorsal fin
            draw_triangle(
                vec2(cx - r * 0.20, cy - r * 0.48),
                vec2(cx + r * 0.06, cy - r * 0.82),
                vec2(cx + r * 0.18, cy - r * 0.36),
                col,
            );
            // Forked V-tail fin (two lobes leaving a clear V notch)
            let tail_root = vec2(cx + r * 0.28, cy);
            let notch = vec2(cx + r * 0.66, cy);
            draw_triangle(tail_root, vec2(cx + r * 0.98, cy - r * 0.64), notch, col);
            draw_triangle(tail_root, notch, vec2(cx + r * 0.98, cy + r * 0.64), col);
            // Eye dot
            draw_circle(cx - r * 0.56, cy - r * 0.08, (r * 0.15).max(1.2), eye);
        }
        Good::Timber => {
            let pine = if dark {
                hex_rgba(0x36D96E, 1.0)
            } else {
                hex_rgba(0x136A32, 1.0)
            };
            let pine_top = if dark {
                hex_rgba(0x56E888, 1.0)
            } else {
                hex_rgba(0x1B803F, 1.0)
            };
            let trunk = if dark {
                hex_rgba(0xB5794A, 1.0)
            } else {
                hex_rgba(0x6E4323, 1.0)
            };
            // Brown log trunk
            draw_rectangle(cx - r * 0.20, cy + r * 0.44, r * 0.40, r * 0.52, trunk);
            // Three layered evergreen tiers
            draw_triangle(
                vec2(cx, cy - r * 0.18),
                vec2(cx - r * 0.92, cy + r * 0.52),
                vec2(cx + r * 0.92, cy + r * 0.52),
                pine,
            );
            draw_triangle(
                vec2(cx, cy - r * 0.60),
                vec2(cx - r * 0.76, cy + r * 0.12),
                vec2(cx + r * 0.76, cy + r * 0.12),
                pine,
            );
            draw_triangle(
                vec2(cx, cy - r * 0.98),
                vec2(cx - r * 0.56, cy - r * 0.28),
                vec2(cx + r * 0.56, cy - r * 0.28),
                pine_top,
            );
        }
    }
}

/// Vector crossed-swords icon for Attack lanes and Conquer dock hints.
pub fn draw_swords_icon(cx: f32, cy: f32, r: f32, col: Color) {
    draw_line(cx - r * 0.8, cy + r * 0.8, cx + r * 0.85, cy - r * 0.85, 2.2, col);
    draw_line(cx + r * 0.8, cy + r * 0.8, cx - r * 0.85, cy - r * 0.85, 2.2, col);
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
    draw_line(
        tail.x,
        tail.y,
        head.x - d.x * (r * 0.35),
        head.y - d.y * (r * 0.35),
        2.3,
        col,
    );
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
    fn test_owner_colors_pairwise_distinguishable_and_tinted() {
        for dark in [false, true] {
            let t = Theme::for_mode(dark);
            let mode = if dark { "dark" } else { "light" };
            let rings: Vec<Color> = (0..4).map(|s| t.player_color(Some(s))).collect();
            let tinted_lands: Vec<Color> = (0..4)
                .map(|s| composite_over(t.player_tint(Some(s)), t.granite))
                .collect();

            for i in 0..4 {
                let d_neut = oklab_distance(tinted_lands[i], t.granite);
                assert!(
                    d_neut >= 0.09,
                    "{mode}: seat {i} tinted land too close to neutral granite ({d_neut:.3})"
                );
                for j in (i + 1)..4 {
                    let d_ring = oklab_distance(rings[i], rings[j]);
                    assert!(
                        d_ring >= 0.13,
                        "{mode}: seat {i} vs {j} ring colours too close ({d_ring:.3})"
                    );
                    let d_land = oklab_distance(tinted_lands[i], tinted_lands[j]);
                    assert!(
                        d_land >= 0.095,
                        "{mode}: seat {i} vs {j} tinted land too close ({d_land:.3})"
                    );
                }
            }
        }
    }

    #[test]
    fn test_embedded_fonts_preserve_nordic_and_typographic_glyphs() {
        // TrueType `0x00010000` sfnt version header check + compact subset size
        assert!(UI_FONT_REGULAR.len() > 4000 && UI_FONT_REGULAR.len() < 16000);
        assert_eq!(&UI_FONT_REGULAR[0..4], &[0x00, 0x01, 0x00, 0x00]);

        // Ensure Finnish diacritics and punctuation are preserved verbatim without ASCII fallback
        for sample in [
            "Åland",
            "Emäsalo",
            "Vähä-Pellinki",
            "Björnholma",
            "Buy 1 Tar −8 mk",
            "Next ›",
            "‹ Back",
            "Korpo…",
        ] {
            assert_eq!(Ui::sanitize_str(sample).as_ref(), sample);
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
        let measure = |s: &str| -> f32 { s.chars().count() as f32 * 8.0 };

        assert_eq!(Ui::ellipsize_with("Korpo", 80.0, &measure), "Korpo");
        let t = Ui::ellipsize_with("Helsinki–Porvoo", 64.0, &measure);
        assert!(measure(&t) <= 64.0, "width {} > 64", measure(&t));
        assert!(t.ends_with('…'), "expected ellipsis suffix, got {t}");
        assert_eq!(Ui::ellipsize_with("Korpo", 4.0, &measure), "");
    }
}
