// ═══════════════════════════════════════════════════════════════
// Seven MapPoster CLI v0.1.0
// 把你心里的那座城，变成一眼惊艳的设计
// ═══════════════════════════════════════════════════════════════

use std::io::{self, Write};
use colored::*;
use tiny_skia::{Paint, PathBuilder, Pixmap, FillRule, Transform, Stroke, LineCap, LineJoin};
use tiny_skia::Color as SkColor;

// ─── 类型定义 ──────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct Theme {
    pub bg: String,
    pub text: String,
    pub gradient_color: String,
    pub poi_color: String,
    pub water: String,
    pub parks: String,
    pub road_motorway: String,
    pub road_primary: String,
    pub road_secondary: String,
    pub road_tertiary: String,
    pub road_residential: String,
    pub road_default: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RoadType { Motorway, Primary, Secondary, Tertiary, Residential, Default }

impl RoadType {
    pub fn to_u32(self) -> u32 {
        match self {
            Self::Motorway => 0, Self::Primary => 1, Self::Secondary => 2,
            Self::Tertiary => 3, Self::Residential => 4, Self::Default => 5,
        }
    }
    pub fn from_u32(val: u32) -> Self {
        match val { 0 => Self::Motorway, 1 => Self::Primary, 2 => Self::Secondary, 3 => Self::Tertiary, 4 => Self::Residential, _ => Self::Default }
    }
}

#[derive(Debug, Clone)]
pub struct Road { pub road_type: RoadType, pub coords: Vec<(f64, f64)> }

#[derive(Debug, Clone)]
pub struct PolyFeature { pub exterior: Vec<(f64, f64)>, pub interiors: Vec<Vec<(f64, f64)>> }

#[derive(Debug, Clone, Copy)]
pub struct BoundingBox { pub min_x: f64, pub max_x: f64, pub min_y: f64, pub max_y: f64 }

impl BoundingBox {
    pub fn width(&self) -> f64 { self.max_x - self.min_x }
    pub fn height(&self) -> f64 { self.max_y - self.min_y }
}

// ─── 工具函数 ──────────────────────────────────────────────────

fn parse_hex_color(hex: &str) -> SkColor {
    let hex = hex.trim_start_matches('#');
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).unwrap_or(0) * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).unwrap_or(0) * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).unwrap_or(0) * 17;
            SkColor::from_rgba8(r, g, b, 255)
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
            let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
            let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
            SkColor::from_rgba8(r, g, b, 255)
        }
        _ => SkColor::from_rgba8(0, 0, 0, 255),
    }
}

// ─── 渲染引擎 ──────────────────────────────────────────────────

pub struct MapRenderer {
    pixmap: Pixmap, theme: Theme, bounds: BoundingBox,
    width: u32, height: u32,
    x_factor: f32, y_factor: f32, render_scale: u32,
}

impl MapRenderer {
    pub fn new(width: u32, height: u32, theme: Theme, bounds: BoundingBox) -> Option<Self> {
        let rs = 2u32;
        let (rw, rh) = (width * rs, height * rs);
        let pm = Pixmap::new(rw, rh)?;
        Some(Self {
            pixmap: pm, theme, bounds, width, height,
            x_factor: rw as f32 / bounds.width() as f32,
            y_factor: rh as f32 / bounds.height() as f32,
            render_scale: rs,
        })
    }

    fn w2s(&self, (lon, lat): (f64, f64)) -> (f32, f32) {
        ((lon - self.bounds.min_x) as f32 * self.x_factor,
         (self.bounds.max_y - lat) as f32 * self.y_factor)
    }

    pub fn draw_bg(&mut self) {
        self.pixmap.fill(parse_hex_color(&self.theme.bg));
    }

    pub fn draw_poly(&mut self, poly: &PolyFeature, ch: &str) {
        if poly.exterior.len() < 3 { return; }
        let c = parse_hex_color(ch);
        let mut pb = PathBuilder::new();
        let (sx, sy) = self.w2s(poly.exterior[0]);
        pb.move_to(sx, sy);
        for &p in &poly.exterior[1..] { let (x, y) = self.w2s(p); pb.line_to(x, y); }
        pb.close();
        if let Some(path) = pb.finish() {
            let mut p = Paint::default();
            p.set_color(c); p.anti_alias = true;
            self.pixmap.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
        }
    }

    pub fn draw_roads(&mut self, roads: &[Road]) {
        let mut pbs: Vec<PathBuilder> = (0..6).map(|_| PathBuilder::new()).collect();
        let mut found = [false; 6];
        let bw = [2.4f32, 1.8, 1.4, 1.0, 0.6, 0.6];

        for r in roads {
            let t = r.road_type.to_u32() as usize;
            if t >= 6 || r.coords.len() < 2 { continue; }
            let (sx, sy) = self.w2s(r.coords[0]);
            pbs[t].move_to(sx, sy);
            for &c in &r.coords[1..] { let (x, y) = self.w2s(c); pbs[t].line_to(x, y); }
            found[t] = true;
        }

        for &idx in &[5, 4, 3, 2, 1, 0] {
            if !found[idx] { continue; }
            // Take ownership and finish
            let pb = std::mem::replace(&mut pbs[idx], PathBuilder::new());
            if let Some(path) = pb.finish() {
                let rt = RoadType::from_u32(idx as u32);
                let ch = match rt {
                    RoadType::Motorway => &self.theme.road_motorway,
                    RoadType::Primary => &self.theme.road_primary,
                    RoadType::Secondary => &self.theme.road_secondary,
                    RoadType::Tertiary => &self.theme.road_tertiary,
                    RoadType::Residential => &self.theme.road_residential,
                    RoadType::Default => &self.theme.road_default,
                };
                let mut paint = Paint::default();
                paint.set_color(parse_hex_color(ch));
                paint.anti_alias = true;
                let sw = bw[idx] * self.render_scale as f32;
                self.pixmap.stroke_path(&path, &paint,
                    &Stroke { width: sw, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() },
                    Transform::identity(), None);
            }
        }
    }

    pub fn encode_png(&self) -> Vec<u8> {
        let src = self.pixmap.data();
        let sw = (self.width * self.render_scale) as usize;
        let sh = (self.height * self.render_scale) as usize;
        let dw = self.width as usize;
        let dh = self.height as usize;
        let s = self.render_scale as usize;

        let mut out = vec![0u8; dw * dh * 4];
        for dy in 0..dh {
            for dx in 0..dw {
                let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
                for sy in 0..s { for sx in 0..s {
                    let i = ((dy * s + sy) * sw + (dx * s + sx)) * 4;
                    r += src[i] as u32; g += src[i+1] as u32;
                    b += src[i+2] as u32; a += src[i+3] as u32;
                }}
                let area = (s * s) as u32;
                let o = (dy * dw + dx) * 4;
                out[o] = (r / area) as u8; out[o+1] = (g / area) as u8;
                out[o+2] = (b / area) as u8; out[o+3] = (a / area) as u8;
            }
        }
        let mut png = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png, self.width, self.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&out).unwrap();
        }
        png
    }
}

// ─── 20 套主题 ──────────────────────────────────────────────────

fn get_themes() -> Vec<(&'static str, &'static str, Theme)> {
    vec![
        ("Nordic-Frost", "Nordic Frost", Theme {
            bg: "#F0F4F7".into(), text: "#2C3E50".into(), gradient_color: "#F0F4F7".into(),
            poi_color: "#00A8E8".into(), water: "#D1EAF0".into(), parks: "#E2E9E1".into(),
            road_motorway: "#2C3E50".into(), road_primary: "#5D6D7E".into(), road_secondary: "#85929E".into(),
            road_tertiary: "#AEB6BF".into(), road_residential: "#D6DBDF".into(), road_default: "#AEB6BF".into(),
        }),
        ("Desert-Rose", "Desert Rose", Theme {
            bg: "#F9F1ED".into(), text: "#8E5B4A".into(), gradient_color: "#F9F1ED".into(),
            poi_color: "#006D77".into(), water: "#D8E2DC".into(), parks: "#EAE2CF".into(),
            road_motorway: "#D67D61".into(), road_primary: "#B07D62".into(), road_secondary: "#D4A373".into(),
            road_tertiary: "#E2BCA4".into(), road_residential: "#EAD7D1".into(), road_default: "#E2BCA4".into(),
        }),
        ("Cyberpunk-Neon", "Cyberpunk Neon", Theme {
            bg: "#0D0221".into(), text: "#00F2FF".into(), gradient_color: "#0D0221".into(),
            poi_color: "#CCFF00".into(), water: "#0F0535".into(), parks: "#1A1B41".into(),
            road_motorway: "#FF00FF".into(), road_primary: "#00F2FF".into(), road_secondary: "#7000FF".into(),
            road_tertiary: "#4B0082".into(), road_residential: "#241744".into(), road_default: "#4B0082".into(),
        }),
        ("Sulfur-Slate", "Sulfur & Slate", Theme {
            bg: "#222222".into(), text: "#FFD700".into(), gradient_color: "#222222".into(),
            poi_color: "#FFFFFF".into(), water: "#1A1A1A".into(), parks: "#2A2A2A".into(),
            road_motorway: "#FFD700".into(), road_primary: "#C0C0C0".into(), road_secondary: "#808080".into(),
            road_tertiary: "#505050".into(), road_residential: "#333333".into(), road_default: "#505050".into(),
        }),
        ("Vintage-Nautical", "Vintage Nautical", Theme {
            bg: "#E8DCC4".into(), text: "#1B3B5A".into(), gradient_color: "#E8DCC4".into(),
            poi_color: "#A61C1C".into(), water: "#B4C4D0".into(), parks: "#C8D1B7".into(),
            road_motorway: "#1B3B5A".into(), road_primary: "#3E5C76".into(), road_secondary: "#748CAB".into(),
            road_tertiary: "#A2ABB5".into(), road_residential: "#C5CCD3".into(), road_default: "#A2ABB5".into(),
        }),
        ("Lavender-Mist", "Lavender Mist", Theme {
            bg: "#F5F3F7".into(), text: "#5B4D84".into(), gradient_color: "#F5F3F7".into(),
            poi_color: "#312651".into(), water: "#E0E1F0".into(), parks: "#E8F0E8".into(),
            road_motorway: "#5B4D84".into(), road_primary: "#7B6E9F".into(), road_secondary: "#9D92BD".into(),
            road_tertiary: "#BEB7D8".into(), road_residential: "#DFDBED".into(), road_default: "#BEB7D8".into(),
        }),
        ("Carbon-Fiber", "Carbon Fiber", Theme {
            bg: "#000000".into(), text: "#FFFFFF".into(), gradient_color: "#000000".into(),
            poi_color: "#39FF14".into(), water: "#080808".into(), parks: "#111111".into(),
            road_motorway: "#E63946".into(), road_primary: "#FFFFFF".into(), road_secondary: "#B0B0B0".into(),
            road_tertiary: "#606060".into(), road_residential: "#303030".into(), road_default: "#606060".into(),
        }),
        ("Mediterranean-Summer", "Mediterranean Summer", Theme {
            bg: "#FFFFFF".into(), text: "#005F73".into(), gradient_color: "#FFFFFF".into(),
            poi_color: "#FFD100".into(), water: "#008BB9".into(), parks: "#94D2BD".into(),
            road_motorway: "#EE9B00".into(), road_primary: "#CA6702".into(), road_secondary: "#BB3E03".into(),
            road_tertiary: "#AE2012".into(), road_residential: "#9B2226".into(), road_default: "#AE2012".into(),
        }),
        ("Royal-Velvet", "Royal Velvet", Theme {
            bg: "#2D1B33".into(), text: "#E0E0E0".into(), gradient_color: "#2D1B33".into(),
            poi_color: "#E0115F".into(), water: "#1F1224".into(), parks: "#3A2B42".into(),
            road_motorway: "#C0C0C0".into(), road_primary: "#A8A8A8".into(), road_secondary: "#888888".into(),
            road_tertiary: "#666666".into(), road_residential: "#4A3B52".into(), road_default: "#666666".into(),
        }),
        ("Forest-Moss", "Forest Moss", Theme {
            bg: "#0B1A13".into(), text: "#D4AF37".into(), gradient_color: "#0B1A13".into(),
            poi_color: "#FF595E".into(), water: "#050F0B".into(), parks: "#0F261B".into(),
            road_motorway: "#F9D067".into(), road_primary: "#D4AF37".into(), road_secondary: "#A68930".into(),
            road_tertiary: "#7A6424".into(), road_residential: "#4D3F16".into(), road_default: "#7A6424".into(),
        }),
        ("Cotton-Candy", "Cotton Candy", Theme {
            bg: "#FFF5F8".into(), text: "#6E5A7E".into(), gradient_color: "#FFF5F8".into(),
            poi_color: "#FF9EC7".into(), water: "#D0EFFF".into(), parks: "#E0FBEF".into(),
            road_motorway: "#B39DDB".into(), road_primary: "#CE93D8".into(), road_secondary: "#F48FB1".into(),
            road_tertiary: "#FCE4EC".into(), road_residential: "#FFFFFF".into(), road_default: "#FCE4EC".into(),
        }),
        ("Brutalist-Concrete", "Brutalist Concrete", Theme {
            bg: "#D6D6D6".into(), text: "#1A1A1A".into(), gradient_color: "#D6D6D6".into(),
            poi_color: "#FFD700".into(), water: "#A0A0A0".into(), parks: "#C0C0C0".into(),
            road_motorway: "#FF4500".into(), road_primary: "#2D2D2D".into(), road_secondary: "#555555".into(),
            road_tertiary: "#888888".into(), road_residential: "#B0B0B0".into(), road_default: "#888888".into(),
        }),
        ("Solarized-Dark", "Solarized Dark", Theme {
            bg: "#002B36".into(), text: "#839496".into(), gradient_color: "#002B36".into(),
            poi_color: "#268BD2".into(), water: "#073642".into(), parks: "#586E75".into(),
            road_motorway: "#CB4B16".into(), road_primary: "#B58900".into(), road_secondary: "#859900".into(),
            road_tertiary: "#93A1A1".into(), road_residential: "#073642".into(), road_default: "#93A1A1".into(),
        }),
        ("Matcha-Latte", "Matcha Latte", Theme {
            bg: "#F1F5E8".into(), text: "#3E4C33".into(), gradient_color: "#F1F5E8".into(),
            poi_color: "#81B622".into(), water: "#C8D9B6".into(), parks: "#DCE5D1".into(),
            road_motorway: "#597D35".into(), road_primary: "#719554".into(), road_secondary: "#A1C181".into(),
            road_tertiary: "#BFD8AF".into(), road_residential: "#FFFFFF".into(), road_default: "#BFD8AF".into(),
        }),
        ("Red-Alert", "Red Alert", Theme {
            bg: "#0A0A0A".into(), text: "#FF0000".into(), gradient_color: "#0A0A0A".into(),
            poi_color: "#FFFFFF".into(), water: "#000000".into(), parks: "#151515".into(),
            road_motorway: "#FF0000".into(), road_primary: "#B30000".into(), road_secondary: "#800000".into(),
            road_tertiary: "#4D0000".into(), road_residential: "#2A2A2A".into(), road_default: "#4D0000".into(),
        }),
        ("Gilded-Noir", "Gilded Noir", Theme {
            bg: "#121212".into(), text: "#E5C100".into(), gradient_color: "#121212".into(),
            poi_color: "#FFFAF0".into(), water: "#0D0D0D".into(), parks: "#1F1F1F".into(),
            road_motorway: "#FFD700".into(), road_primary: "#C5A059".into(), road_secondary: "#8E793E".into(),
            road_tertiary: "#635634".into(), road_residential: "#3D3728".into(), road_default: "#635634".into(),
        }),
        ("Ocean-Abyss", "Ocean Abyss", Theme {
            bg: "#020817".into(), text: "#00D1FF".into(), gradient_color: "#020817".into(),
            poi_color: "#FFFFFF".into(), water: "#01050D".into(), parks: "#04142B".into(),
            road_motorway: "#00E5FF".into(), road_primary: "#00A3B5".into(), road_secondary: "#007A8A".into(),
            road_tertiary: "#004D57".into(), road_residential: "#00282E".into(), road_default: "#004D57".into(),
        }),
        ("Sakura-Branch", "Sakura Branch", Theme {
            bg: "#FFFFFF".into(), text: "#4A4A4A".into(), gradient_color: "#FFFFFF".into(),
            poi_color: "#FF1493".into(), water: "#F0F8FF".into(), parks: "#F5F5F5".into(),
            road_motorway: "#FFB7C5".into(), road_primary: "#8E8E8E".into(), road_secondary: "#B0B0B0".into(),
            road_tertiary: "#D3D3D3".into(), road_residential: "#F0F0F0".into(), road_default: "#D3D3D3".into(),
        }),
        ("Terra-Clay", "Terra Clay", Theme {
            bg: "#FFF8F2".into(), text: "#7A3E3E".into(), gradient_color: "#FFF8F2".into(),
            poi_color: "#D2691E".into(), water: "#E0DAD5".into(), parks: "#E8E2DD".into(),
            road_motorway: "#A0522D".into(), road_primary: "#BC8F8F".into(), road_secondary: "#CD853F".into(),
            road_tertiary: "#D2B48C".into(), road_residential: "#EADBC8".into(), road_default: "#D2B48C".into(),
        }),
        ("Glitch-Purple", "Glitch Purple", Theme {
            bg: "#2B0032".into(), text: "#32FF7E".into(), gradient_color: "#2B0032".into(),
            poi_color: "#FF0055".into(), water: "#1A0020".into(), parks: "#3B0045".into(),
            road_motorway: "#32FF7E".into(), road_primary: "#7158E2".into(), road_secondary: "#CD84F1".into(),
            road_tertiary: "#4B0082".into(), road_residential: "#1A0020".into(), road_default: "#4B0082".into(),
        }),
    ]
}

// ─── 海报尺寸 ──────────────────────────────────────────────────

struct PosterSize { name: &'static str, width: u32, height: u32 }

const SIZES: &[PosterSize] = &[
    PosterSize { name: "📱 手机壁纸 (9:16)", width: 2160, height: 3840 },
    PosterSize { name: "🖥️ 桌面壁纸 HD (16:9)", width: 3840, height: 2160 },
    PosterSize { name: "📐 A4 竖版 (1:1.414)", width: 2480, height: 3508 },
    PosterSize { name: "📐 A4 横版 (1.414:1)", width: 3508, height: 2480 },
    PosterSize { name: "📱 Instagram 方形 (1:1)", width: 3000, height: 3000 },
    PosterSize { name: "🖥️ 4K 壁纸 (16:9)", width: 3840, height: 2160 },
    PosterSize { name: "📱 长海报 (3:4)", width: 2400, height: 3200 },
];

// ─── 样本数据 ──────────────────────────────────────────────────

fn sample_roads() -> Vec<Road> {
    vec![
        Road { road_type: RoadType::Motorway, coords: vec![
            (120.17,30.22),(120.18,30.25),(120.19,30.27),(120.20,30.28),
            (120.22,30.29),(120.23,30.30),(120.24,30.30),(120.25,30.29),
        ]},
        Road { road_type: RoadType::Primary, coords: vec![
            (120.15,30.24),(120.17,30.25),(120.19,30.26),(120.21,30.26),(120.23,30.25),(120.25,30.24),
        ]},
        Road { road_type: RoadType::Primary, coords: vec![
            (120.16,30.22),(120.17,30.24),(120.18,30.26),(120.19,30.28),(120.20,30.30),
        ]},
        Road { road_type: RoadType::Secondary, coords: vec![
            (120.14,30.26),(120.16,30.27),(120.18,30.28),(120.20,30.28),(120.22,30.27),
        ]},
        Road { road_type: RoadType::Tertiary, coords: vec![
            (120.13,30.28),(120.15,30.28),(120.17,30.29),(120.19,30.30),
        ]},
        Road { road_type: RoadType::Residential, coords: vec![
            (120.19,30.24),(120.20,30.24),(120.20,30.25),(120.19,30.25),(120.19,30.24),
        ]},
        Road { road_type: RoadType::Residential, coords: vec![
            (120.21,30.26),(120.22,30.26),(120.22,30.27),(120.21,30.27),(120.21,30.26),
        ]},
    ]
}

fn sample_water() -> Vec<PolyFeature> {
    vec![
        PolyFeature { exterior: vec![(120.10,30.28),(120.12,30.30),(120.15,30.30),(120.14,30.28),(120.12,30.27),(120.10,30.28)], interiors: vec![] },
        PolyFeature { exterior: vec![(120.24,30.23),(120.26,30.25),(120.28,30.24),(120.27,30.22),(120.25,30.22),(120.24,30.23)], interiors: vec![] },
    ]
}

fn sample_parks() -> Vec<PolyFeature> {
    vec![
        PolyFeature { exterior: vec![(120.18,30.26),(120.19,30.27),(120.20,30.27),(120.20,30.26),(120.19,30.25),(120.18,30.26)], interiors: vec![] },
    ]
}

// ─── 主程序 ────────────────────────────────────────────────────

fn main() {
    println!("\n{}\n{}\n{}\n{}",
        "╔══════════════════════════════════════════════════╗".bright_blue(),
        "║          🗺️  Seven MapPoster CLI v0.1.0          ║".bright_blue().bold(),
        "║      把你心里的那座城，变成一眼惊艳的设计        ║".bright_blue(),
        "╚══════════════════════════════════════════════════╝".bright_blue());

    let themes = get_themes();

    loop {
        println!("\n{}", "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━".bright_yellow());
        let city = prompt("🏙️  城市名 (City): ");
        let country = prompt("🌍 国家名 (Country): ");
        if city.trim().is_empty() { println!("{}", "❌ 城市名不能为空".red()); if !go() { break; } continue; }

        println!("\n{}", "🌐 选择语言 / Language:".bright_green());
        println!("  1. 中文\n  2. English");
        prompt("请输入 (1/2): ");

        println!("\n{}", "🎨 选择主题:".bright_green());
        for (i, (id, name, _)) in themes.iter().enumerate() {
            println!(" {:>2}. {} ({})", i + 1, name, id);
        }
        println!("  0. 全部主题 (All)");
        let ti: usize = prompt("请输入编号 (0-20): ").trim().parse().unwrap_or(1);

        println!("\n{}", "📐 选择海报尺寸:".bright_green());
        for (i, s) in SIZES.iter().enumerate() {
            println!("  {}. {} ({}x{})", i + 1, s.name, s.width, s.height);
        }
        let si: usize = prompt("请输入编号 (1-7): ").trim().parse().unwrap_or(1);
        let size = &SIZES[(si - 1).min(SIZES.len() - 1)];

        println!("\n{}", "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━".bright_yellow());
        println!("  📍 {} / {}", city.trim().bright_white(), country.trim().bright_white());
        println!("  📐 {}x{}px", size.width.to_string().bright_white(), size.height.to_string().bright_white());

        if ti == 0 {
            println!("  🎨 全部主题 ({})", themes.len().to_string().bright_green());
            for e in &themes { render_one(city.trim(), e, size); }
        } else if ti > 0 && ti <= themes.len() {
            let e = &themes[ti - 1];
            println!("  🎨 {} ({})", e.1.bright_green(), e.0);
            render_one(city.trim(), e, size);
        }
        if !go() { break; }
    }
    println!("\n{}", "👋 谢谢使用！❤️ Seven MapPoster CLI".bright_blue());
}

fn prompt(m: &str) -> String {
    print!("{}", m); io::stdout().flush().ok();
    let mut s = String::new(); io::stdin().read_line(&mut s).ok(); s.trim().to_string()
}

fn go() -> bool { prompt("\n🔄 继续生成？(Y/n): ").to_lowercase() != "n" }

fn render_one(city: &str, e: &(&str, &str, Theme), size: &PosterSize) {
    let (id, name, theme) = e;
    println!("\n⏳ {} {} - {}...", "⏳".bright_yellow(), name, city);

    let bounds = BoundingBox { min_x: 120.1, max_x: 120.3, min_y: 30.2, max_y: 30.35 };
    let mut r = match MapRenderer::new(size.width, size.height, theme.clone(), bounds) {
        Some(r) => r, None => { println!("{}", "❌ 渲染失败".red()); return; }
    };

    r.draw_bg();
    r.draw_roads(&sample_roads());
    for p in &sample_water() { r.draw_poly(p, &theme.water); }
    for p in &sample_parks() { r.draw_poly(p, &theme.parks); }

    let png = r.encode_png();
    std::fs::create_dir_all("outputs").ok();
    let path = format!("outputs/{}_{}_{}x{}.png", city, id, size.width, size.height);
    match std::fs::write(&path, &png) {
        Ok(_) => println!("  {} {} ({} KB)", "✅".bright_green(), path.bright_white(), png.len() / 1024),
        Err(e) => println!("  {} {}", "❌".red(), e),
    }
}
