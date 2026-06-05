use tiny_skia::*;
use crate::types::{BoundingBox, TextPosition, Theme, RoadType, Road, PolyFeature};
use crate::utils::parse_hex_color;

pub struct MapRenderer {
    pixmap: Pixmap,
    theme: Theme,
    bounds: BoundingBox,
    width: u32,
    height: u32,
    x_factor: f64,
    y_factor: f64,
    render_scale: u32,
}

impl MapRenderer {
    pub fn new(width: u32, height: u32, theme: Theme, bounds: BoundingBox) -> Option<Self> {
        let render_scale = 2u32;
        let render_width = width * render_scale;
        let render_height = height * render_scale;
        let pixmap = Pixmap::new(render_width, render_height)?;
        let x_factor = render_width as f64 / bounds.width();
        let y_factor = render_height as f64 / bounds.height();

        Some(Self { pixmap, theme, bounds, width, height, x_factor, y_factor, render_scale })
    }

    pub fn get_theme(&self) -> &Theme { &self.theme }

    fn world_to_screen(&self, (lon, lat): (f64, f64)) -> (f32, f32) {
        let x = (lon - self.bounds.min_x) * self.x_factor;
        let y = (self.bounds.max_y - lat) * self.y_factor;
        (x as f32, y as f32)
    }

    fn road_color_hex(&self, road_type: RoadType) -> &str {
        match road_type {
            RoadType::Motorway => &self.theme.road_motorway,
            RoadType::Primary => &self.theme.road_primary,
            RoadType::Secondary => &self.theme.road_secondary,
            RoadType::Tertiary => &self.theme.road_tertiary,
            RoadType::Residential => &self.theme.road_residential,
            RoadType::Default => &self.theme.road_default,
        }
    }

    pub fn draw_background(&mut self) {
        let color = parse_hex_color(&self.theme.bg);
        self.pixmap.fill(color);
    }

    pub fn draw_polygon(&mut self, poly: &PolyFeature, color_hex: &str) {
        if poly.exterior.is_empty() { return; }
        let color = parse_hex_color(color_hex);
        let mut pb = PathBuilder::new();
        let (sx, sy) = self.world_to_screen(poly.exterior[0]);
        pb.move_to(sx, sy);
        for &(lon, lat) in &poly.exterior[1..] {
            let (x, y) = self.world_to_screen((lon, lat));
            pb.line_to(x, y);
        }
        pb.close();
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.set_color(color);
            paint.anti_alias = true;
            self.pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }

    pub fn draw_roads(&mut self, roads: &[Road]) {
        let mut pbs: Vec<PathBuilder> = (0..6).map(|_| PathBuilder::new()).collect();
        let mut found = vec![false; 6];

        for road in roads {
            let t = road.road_type.to_u32() as usize;
            if t >= 6 { continue; }
            if road.coords.len() < 2 { continue; }
            let pb = &mut pbs[t];
            let (sx, sy) = self.world_to_screen(road.coords[0]);
            pb.move_to(sx, sy);
            for &(lon, lat) in &road.coords[1..] {
                let (x, y) = self.world_to_screen((lon, lat));
                pb.line_to(x, y);
            }
            found[t] = true;
        }

        let draw_order = [5usize, 4, 3, 2, 1, 0];
        let base_width = [1.8, 1.4, 1.0, 0.7, 0.4, 0.4];

        // Casing pass
        let paths: Vec<Option<tiny_skia::Path>> = pbs.iter_mut().enumerate()
            .map(|(i, pb)| if found[i] { pb.finish() } else { None })
            .collect();

        for &idx in &draw_order {
            if let Some(ref path) = paths[idx] {
                let road_type = RoadType::from_u32(idx as u32);
                let mut paint = Paint::default();
                paint.set_color(parse_hex_color(self.road_color_hex(road_type)));
                paint.anti_alias = true;
                let sw = base_width[idx] * 2.0 * self.render_scale as f32;
                self.pixmap.stroke_path(path, &paint, &Stroke { width: sw, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }, Transform::identity(), None);
            }
        }

        // Fill pass
        let bg_color = parse_hex_color(&self.theme.bg);
        for &idx in &draw_order {
            if let Some(ref path) = paths[idx] {
                let mut paint = Paint::default();
                paint.set_color(bg_color);
                paint.anti_alias = true;
                let sw = base_width[idx] * 1.2 * self.render_scale as f32;
                self.pixmap.stroke_path(path, &paint, &Stroke { width: sw, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }, Transform::identity(), None);
            }
        }
    }

    pub fn encode_png(&self) -> Vec<u8> {
        let render_data = self.pixmap.data();
        let src_w = self.render_width() as usize;
        let src_h = self.render_height() as usize;
        let dst_w = self.width as usize;
        let dst_h = self.height as usize;
        let scale = self.render_scale as usize;

        let mut output = vec![0u8; dst_w * dst_h * 4];
        for dy in 0..dst_h {
            for dx in 0..dst_w {
                let mut r = 0u32; let mut g = 0u32; let mut b = 0u32; let mut a = 0u32;
                for sy in 0..scale {
                    for sx in 0..scale {
                        let src_idx = ((dy * scale + sy) * src_w + (dx * scale + sx)) * 4;
                        r += render_data[src_idx] as u32;
                        g += render_data[src_idx + 1] as u32;
                        b += render_data[src_idx + 2] as u32;
                        a += render_data[src_idx + 3] as u32;
                    }
                }
                let area = (scale * scale) as u32;
                let dst_idx = (dy * dst_w + dx) * 4;
                output[dst_idx] = (r / area) as u8;
                output[dst_idx + 1] = (g / area) as u8;
                output[dst_idx + 2] = (b / area) as u8;
                output[dst_idx + 3] = (a / area) as u8;
            }
        }

        let mut png_data = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png_data, self.width, self.height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&output).unwrap();
        }
        png_data
    }

    fn render_width(&self) -> u32 { self.width * self.render_scale }
    fn render_height(&self) -> u32 { self.height * self.render_scale }
}
