#![cfg_attr(windows, windows_subsystem = "windows")]

use ab_glyph::{point, Font, FontVec, PxScale, ScaleFont};
use base64::Engine;
use eframe::egui::{self, pos2, vec2, Color32, Rect, Rounding, Sense, Stroke, TextureHandle};
use image::{imageops, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::mpsc,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Serialize, Deserialize)]
struct TextData {
    s: String,
    size: f32,
    color: [u8; 3],
    outline: bool,
    font: usize,
    locked: bool,
}

struct Item {
    img: RgbaImage,
    tex: Option<TextureHandle>,
    x: f32,
    y: f32,
    sx: f32,
    sy: f32,
    text: Option<TextData>,
}

impl Item {
    fn new(img: RgbaImage, text: Option<TextData>) -> Self {
        Self {
            img,
            tex: None,
            x: 20.0,
            y: 20.0,
            sx: 1.0,
            sy: 1.0,
            text,
        }
    }

    fn size(&self) -> egui::Vec2 {
        vec2(
            (self.img.width() as f32 * self.sx).max(1.0),
             (self.img.height() as f32 * self.sy).max(1.0),
        )
    }
}

#[derive(Serialize, Deserialize)]
struct SavedItem {
    x: f32,
    y: f32,
    sx: f32,
    sy: f32,
    png_b64: String,
    text: Option<TextData>,
}

#[derive(Serialize, Deserialize)]
struct SavedProject {
    id: u64,
    title: String,
    w: u32,
    h: u32,
    bg_color: [u8; 3],
    bg_png_b64: Option<String>,
    thumb_png_b64: String,
    items: Vec<SavedItem>,
}

struct ProjectCard {
    meta: SavedProject,
    thumb_tex: Option<TextureHandle>,
}

enum Screen {
    Home,
    Editor,
}

struct App {
    screen: Screen,
    w: u32,
    h: u32,
    bg_color: [u8; 3],
    bg: Option<RgbaImage>,
    bg_tex: Option<TextureHandle>,
    items: Vec<Item>,
    sel: Option<usize>,
    drag: u8,
    fonts: Vec<(String, FontVec)>,
    dir: PathBuf,
    projects: Vec<ProjectCard>,
    active_project_id: Option<u64>,
    hide_warn: bool,
    ask: Option<usize>,
    dont_show: bool,
    key: String,
    model: String,
    prompt: String,
    status: String,
    rx: Option<mpsc::Receiver<Result<Vec<Value>, String>>>,
    agent_open: bool,
}

fn now_id() -> u64 {
    SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|d| d.as_millis() as u64)
    .unwrap_or(0)
}

fn encode_png_b64(img: &RgbaImage) -> String {
    let mut buf = std::io::Cursor::new(Vec::new());
    if image::DynamicImage::ImageRgba8(img.clone())
        .write_to(&mut buf, image::ImageFormat::Png)
        .is_ok()
        {
            base64::engine::general_purpose::STANDARD.encode(buf.into_inner())
        } else {
            String::new()
        }
}

fn decode_png_b64(b64: &str) -> Option<RgbaImage> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
    .ok()
    .map(|d| d.to_rgba8())
}

fn load_fonts(dir: &PathBuf) -> Vec<(String, FontVec)> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir.join("fonts"))
    .into_iter()
    .flatten()
    .flatten()
    .map(|e| e.path())
    .collect();
    paths.sort();

    for p in [
        "/usr/share/fonts/truetype/msttcorefonts/Impact.ttf",
        "/usr/share/fonts/truetype/msttcorefonts/impact.ttf",
        "C:\\Windows\\Fonts\\impact.ttf",
    ] {
        paths.insert(0, p.into());
    }

    let mut out: Vec<(String, FontVec)> = Vec::new();
    for p in paths {
        let name = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("font")
        .to_string();
        if out.iter().any(|f| f.0.eq_ignore_ascii_case(&name)) {
            continue;
        }
        if let Ok(bytes) = fs::read(&p) {
            if let Ok(f) = FontVec::try_from_vec(bytes) {
                out.push((name, f));
            }
        }
    }

    let def = egui::FontDefinitions::default();
    if let Some(d) = def.font_data.get("Ubuntu-Light") {
        if let Ok(f) = FontVec::try_from_vec(d.font.to_vec()) {
            out.push(("Ubuntu".into(), f));
        }
    }
    out
}

fn render_text(t: &TextData, font: &FontVec) -> RgbaImage {
    let px = PxScale::from(t.size.max(8.0));
    let f = font.as_scaled(px);
    let o = if t.outline {
        (t.size / 18.0).ceil().max(1.0) as i32
    } else {
        0
    };
    let line_h = (f.height() + f.line_gap()).max(1.0);
    let mut glyphs = Vec::new();
    let mut width = 1.0f32;
    let lines: Vec<&str> = t.s.split('\n').collect();

    for (n, line) in lines.iter().enumerate() {
        let (mut x, mut prev, mut row) = (0.0f32, None, Vec::new());
        for c in line.chars() {
            let id = f.glyph_id(c);
            if let Some(p) = prev {
                x += f.kern(p, id);
            }
            row.push(id.with_scale_and_position(px, point(x, f.ascent() + n as f32 * line_h)));
            x += f.h_advance(id);
            prev = Some(id);
        }
        width = width.max(x);
        glyphs.push((x, row));
    }

    let w = (width.ceil() as u32 + 2 * o as u32 + 2).max(1);
    let h = ((line_h * lines.len().max(1) as f32).ceil() as u32 + 2 * o as u32).max(1);
    let mut mask = vec![0f32; (w * h) as usize];

    for (lw, row) in glyphs {
        for mut g in row {
            g.position.x += (width - lw) / 2.0 + o as f32;
            g.position.y += o as f32;
            if let Some(q) = font.outline_glyph(g) {
                let b = q.px_bounds();
                q.draw(|gx, gy, c| {
                    let (x, y) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                    if x >= 0 && y >= 0 && x < w as i32 && y < h as i32 {
                        let m = &mut mask[(y as u32 * w + x as u32) as usize];
                        *m = m.max(c.min(1.0));
                    }
                });
            }
        }
    }

    let ring: Vec<(i32, i32)> = (-o..=o)
    .flat_map(|y| (-o..=o).map(move |x| (x, y)))
    .filter(|(x, y)| x * x + y * y <= o * o)
    .collect();

    RgbaImage::from_fn(w, h, |x, y| {
        let at = |dx: i32, dy: i32| {
            let (a, b) = (x as i32 + dx, y as i32 + dy);
            if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 {
                0.0
            } else {
                mask[(b as u32 * w + a as u32) as usize]
            }
        };
        let fill = at(0, 0);
        let edge = if o > 0 {
            ring.iter().fold(0f32, |m, &(dx, dy)| m.max(at(dx, dy)))
        } else {
            fill
        };
        let dark = if t.color.iter().map(|&c| c as u32).sum::<u32>() < 200 {
            255.0
        } else {
            0.0
        };
        let k = if edge > 0.0 { fill / edge } else { 0.0 };
        let mix = |c: u8| (c as f32 * k + dark * (1.0 - k)) as u8;
        Rgba([
            mix(t.color[0]),
             mix(t.color[1]),
             mix(t.color[2]),
             (edge * 255.0) as u8,
        ])
    })
}

fn upload(ctx: &egui::Context, img: &RgbaImage) -> TextureHandle {
    let c = egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
                                                     img.as_raw(),
    );
    ctx.load_texture("tex", c, Default::default())
}

fn pick_image() -> Option<RgbaImage> {
    let p = rfd::FileDialog::new()
    .add_filter(
        "img",
        &["png", "jpg", "jpeg", "webp", "bmp", "gif"],
    )
    .pick_file()?;
    let img = image::open(p).ok()?;
    Some(if img.width() > 4096 || img.height() > 4096 {
        img.thumbnail(4096, 4096).to_rgba8()
    } else {
        img.to_rgba8()
    })
}

fn gemini(key: String, model: String, prompt: String, png: Vec<u8>) -> Result<Vec<Value>, String> {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
    );
    let ask = format!(
        "You help make memes. The image is the current canvas. Request: {prompt}\nReply with a JSON array of captions: {{\"text\":string,\"x\":0..1,\"y\":0..1,\"size\":0.05..0.2}}. x,y is the caption center, size is font height relative to canvas height."
    );
    let body = json!({
        "contents": [{
            "parts": [
                {"text": ask},
                {"inline_data": {"mime_type": "image/png", "data": base64::engine::general_purpose::STANDARD.encode(png)}}
            ]
        }],
        "generationConfig": {"responseMimeType": "application/json"}
    });
    let v: Value = ureq::post(&url)
    .set("x-goog-api-key", &key)
    .send_json(body)
    .map_err(|e| e.to_string())?
    .into_json()
    .map_err(|e| e.to_string())?;
    let s = v["candidates"][0]["content"]["parts"][0]["text"]
    .as_str()
    .ok_or("пустой ответ")?;
    serde_json::from_str(s).map_err(|e| e.to_string())
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        let dir = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("brochacho-paint");
        let _ = fs::create_dir_all(dir.join("fonts"));

        let cfg: Value = fs::read(dir.join("config.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();

        let mut v = egui::Visuals::dark();
        let c = Color32::from_rgb;
        v.panel_fill = c(33, 27, 46);
        v.window_fill = c(43, 35, 61);
        v.extreme_bg_color = c(24, 19, 35);
        v.selection.bg_fill = c(125, 100, 180);
        v.window_rounding = Rounding::same(28.0);
        v.menu_rounding = Rounding::same(16.0);
        for (w, col) in [
            (&mut v.widgets.inactive, c(74, 60, 104)),
            (&mut v.widgets.hovered, c(103, 84, 145)),
            (&mut v.widgets.active, c(139, 112, 196)),
            (&mut v.widgets.open, c(74, 60, 104)),
        ] {
            w.rounding = Rounding::same(14.0);
            w.weak_bg_fill = col;
            w.bg_fill = col;
            w.fg_stroke = Stroke::new(1.5_f32, c(234, 221, 255));
        }
        cc.egui_ctx.set_visuals(v);
        cc.egui_ctx.style_mut(|s| {
            s.spacing.button_padding = vec2(14.0, 8.0);
            s.spacing.item_spacing = vec2(10.0, 10.0);
            s.spacing.interact_size.y = 32.0;
        });

        let projects_path = dir.join("projects.json");
        let saved: Vec<SavedProject> = fs::read(&projects_path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();

        let projects = saved
        .into_iter()
        .map(|meta| ProjectCard {
            meta,
            thumb_tex: None,
        })
        .collect();

        Self {
            screen: Screen::Home,
            w: 1080,
            h: 1080,
            bg_color: [255; 3],
            bg: None,
            bg_tex: None,
            items: Vec::new(),
            sel: None,
            drag: 0,
            fonts: load_fonts(&dir),
            projects,
            active_project_id: None,
            hide_warn: cfg["hide_warn"].as_bool().unwrap_or(false),
            ask: None,
            dont_show: false,
            key: cfg["key"].as_str().unwrap_or("").into(),
            model: cfg["model"].as_str().unwrap_or("gemini-flash-latest").into(),
            prompt: String::new(),
            status: String::new(),
            rx: None,
            agent_open: false,
            dir,
        }
    }

    fn save_cfg(&self) {
        let v = json!({
            "hide_warn": self.hide_warn,
            "key": self.key,
            "model": self.model
        });
        let _ = fs::write(self.dir.join("config.json"), v.to_string());
    }

    fn persist_projects(&self) {
        let list: Vec<&SavedProject> = self.projects.iter().map(|p| &p.meta).collect();
        if let Ok(json_bytes) = serde_json::to_vec_pretty(&list) {
            let _ = fs::write(self.dir.join("projects.json"), json_bytes);
        }
    }

    fn sync_current_project_to_gallery(&mut self) {
        let composed = self.compose();
        let thumb = image::DynamicImage::ImageRgba8(composed.clone())
        .thumbnail(420, 420)
        .to_rgba8();

        let saved_items: Vec<SavedItem> = self
        .items
        .iter()
        .map(|item| SavedItem {
            x: item.x,
            y: item.y,
            sx: item.sx,
            sy: item.sy,
            png_b64: encode_png_b64(&item.img),
             text: item.text.clone(),
        })
        .collect();

        let id = self.active_project_id.unwrap_or_else(now_id);
        self.active_project_id = Some(id);

        let meta = SavedProject {
            id,
            title: "мем".into(),
            w: self.w,
            h: self.h,
            bg_color: self.bg_color,
            bg_png_b64: self.bg.as_ref().map(encode_png_b64),
            thumb_png_b64: encode_png_b64(&thumb),
            items: saved_items,
        };

        if let Some(existing) = self.projects.iter_mut().find(|p| p.meta.id == id) {
            existing.meta = meta;
            existing.thumb_tex = None;
        } else {
            self.projects.insert(
                0,
                ProjectCard {
                    meta,
                    thumb_tex: None,
                },
            );
        }
        self.persist_projects();
    }

    fn open_project(&mut self, idx: usize) {
        let Some(card) = self.projects.get(idx) else {
            return;
        };
        let p = &card.meta;
        self.active_project_id = Some(p.id);
        self.w = p.w.clamp(16, 4096);
        self.h = p.h.clamp(16, 4096);
        self.bg_color = p.bg_color;
        self.bg = p.bg_png_b64.as_deref().and_then(decode_png_b64);
        self.bg_tex = None;
        self.sel = None;
        self.drag = 0;
        self.items = p
        .items
        .iter()
        .filter_map(|si| {
            let img = decode_png_b64(&si.png_b64)?;
            Some(Item {
                img,
                tex: None,
                x: si.x,
                y: si.y,
                sx: si.sx,
                sy: si.sy,
                text: si.text.clone(),
            })
        })
        .collect();
        self.screen = Screen::Editor;
    }

    fn start_blank_canvas(&mut self) {
        self.active_project_id = Some(now_id());
        self.w = 1080;
        self.h = 1080;
        self.bg_color = [255; 3];
        self.bg = None;
        self.bg_tex = None;
        self.items.clear();
        self.sel = None;
        self.drag = 0;
        self.screen = Screen::Editor;
    }

    fn start_from_photo(&mut self) {
        if let Some(img) = pick_image() {
            self.active_project_id = Some(now_id());
            self.w = img.width().clamp(16, 4096);
            self.h = img.height().clamp(16, 4096);
            self.bg_color = [255; 3];
            self.bg = Some(img);
            self.bg_tex = None;
            self.items.clear();
            self.sel = None;
            self.drag = 0;
            self.screen = Screen::Editor;
        }
    }

    fn add_text(&mut self, s: String, size: f32) {
        if self.fonts.is_empty() {
            self.status = "нет доступных шрифтов".into();
            return;
        }
        let t = TextData {
            s,
            size,
            color: [255; 3],
            outline: true,
            font: 0,
            locked: false,
        };
        let img = render_text(&t, &self.fonts[0].1);
        self.items.push(Item::new(img, Some(t)));
        self.sel = Some(self.items.len() - 1);
    }

    fn compose(&self) -> RgbaImage {
        let [r, g, b] = self.bg_color;
        let mut out = RgbaImage::from_pixel(self.w, self.h, Rgba([r, g, b, 255]));
        let f = imageops::FilterType::Triangle;
        if let Some(bg) = &self.bg {
            imageops::overlay(&mut out, &imageops::resize(bg, self.w, self.h, f), 0, 0);
        }
        for i in &self.items {
            let s = i.size();
            let img = imageops::resize(&i.img, s.x.max(1.0) as u32, s.y.max(1.0) as u32, f);
            imageops::overlay(&mut out, &img, i.x as i64, i.y as i64);
        }
        out
    }

    fn wave_title(&self, ui: &mut egui::Ui, time: f64) {
        let word = "BROCHACHO";
        let chars: Vec<char> = word.chars().collect();
        let font_id = egui::FontId::new(56.0, egui::FontFamily::Proportional);
        let color = Color32::from_rgb(208, 188, 255);

        let total_w = chars.len() as f32 * 38.0;
        let (rect, _) = ui.allocate_exact_size(vec2(total_w.max(360.0), 96.0), Sense::hover());
        let painter = ui.painter_at(rect);

        let mut cursor_x = rect.left() + 6.0;
        for (idx, ch) in chars.iter().enumerate() {
            let phase = time * 4.4 - idx as f64 * 0.45;
            let dy = (phase.sin() as f32) * 9.0;
            let s = ch.to_string();
            let galley = painter.layout_no_wrap(s, font_id.clone(), color);
            let pos = pos2(cursor_x, rect.center().y - galley.size().y * 0.5 + dy);
            painter.galley(pos, galley, color);
            cursor_x += 38.0;
        }

        ui.add_space(2.0);
        ui.label(
            egui::RichText::new("paint")
            .size(28.0)
            .italics()
            .color(Color32::from_rgb(179, 157, 219)),
        );
    }

    fn home_screen(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let time = ctx.input(|i| i.time);
        ctx.request_repaint();

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(24.0);
            ui.horizontal(|ui| {
                ui.add_space(32.0);
                egui::Frame::none()
                .fill(Color32::from_rgb(196, 174, 240))
                .rounding(Rounding::same(26.0))
                .inner_margin(egui::Margin::symmetric(28.0, 20.0))
                .show(ui, |ui| {
                    self.wave_title(ui, time);
                });
            });

            ui.add_space(28.0);
            ui.horizontal(|ui| {
                ui.add_space(32.0);
                if ui
                    .add_sized([150.0, 48.0], egui::Button::new("+ холст"))
                    .clicked()
                    {
                        self.start_blank_canvas();
                    }
                    if ui
                        .add_sized([150.0, 48.0], egui::Button::new("🖼 из фото"))
                        .clicked()
                        {
                            self.start_from_photo();
                        }
            });

            ui.add_space(28.0);
            egui::ScrollArea::horizontal().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(32.0);
                    let mut open_idx = None;
                    let mut delete_idx = None;

                    for (idx, card) in self.projects.iter_mut().enumerate() {
                        let frame_resp = egui::Frame::none()
                        .fill(Color32::from_rgb(47, 37, 68))
                        .rounding(Rounding::same(26.0))
                        .inner_margin(egui::Margin::same(16.0))
                        .show(ui, |ui| {
                            ui.set_width(220.0);
                            let thumb_rect_size = vec2(220.0, 240.0);
                            let (rect, resp) =
                            ui.allocate_exact_size(thumb_rect_size, Sense::click());
                            if resp.clicked() {
                                open_idx = Some(idx);
                            }
                            let p = ui.painter_at(rect);
                            p.rect_filled(rect, Rounding::same(14.0), Color32::from_rgb(24, 19, 35));

                            if card.thumb_tex.is_none() {
                                if let Some(img) = decode_png_b64(&card.meta.thumb_png_b64) {
                                    card.thumb_tex = Some(upload(ctx, &img));
                                }
                            }
                            if let Some(tex) = &card.thumb_tex {
                                p.image(
                                    tex.id(),
                                        rect,
                                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                        Color32::WHITE,
                                );
                            }

                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                ui.label(&card.meta.title);
                                if ui.button("🗑").clicked() {
                                    delete_idx = Some(idx);
                                }
                            });
                        });
                        let _ = frame_resp;
                        ui.add_space(12.0);
                    }

                    if let Some(i) = delete_idx {
                        self.projects.remove(i);
                        self.persist_projects();
                    }
                    if let Some(i) = open_idx {
                        self.open_project(i);
                    }
                });
            });
        });
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("🏠").on_hover_text("В меню").clicked() {
                self.sync_current_project_to_gallery();
                self.screen = Screen::Home;
                return;
            }
            ui.separator();
            ui.add(egui::DragValue::new(&mut self.w).clamp_range(16..=4096));
            ui.label("×");
            ui.add(egui::DragValue::new(&mut self.h).clamp_range(16..=4096));
            ui.separator();
            ui.color_edit_button_srgb(&mut self.bg_color).on_hover_text("Цвет фона");
            if ui.button("🖼 фон").clicked() {
                if let Some(img) = pick_image() {
                    self.w = img.width();
                    self.h = img.height();
                    self.bg = Some(img);
                    self.bg_tex = None;
                }
            }
            if self.bg.is_some() && ui.button("✖").on_hover_text("Убрать фон").clicked() {
                self.bg = None;
                self.bg_tex = None;
            }
            ui.separator();
            if ui.button("➕ T").on_hover_text("Текст").clicked() {
                self.add_text("ТЕКСТ".into(), self.h as f32 / 10.0);
            }
            if ui.button("➕ 🖼").on_hover_text("Картинка").clicked() {
                if let Some(img) = pick_image() {
                    let k = (self.w as f32 * 0.6 / img.width().max(1) as f32).min(1.0);
                    let mut item = Item::new(img, None);
                    item.sx = k;
                    item.sy = k;
                    self.items.push(item);
                    self.sel = Some(self.items.len() - 1);
                }
            }
            if ui.button("💾").on_hover_text("Сохранить PNG").clicked() {
                self.sync_current_project_to_gallery();
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("PNG", &["png"])
                    .set_file_name("meme.png")
                    .save_file()
                    {
                        self.status = self
                        .compose()
                        .save(p.with_extension("png"))
                        .err()
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "Сохранено".into());
                    }
            }
            if ui.button("✨").on_hover_text("ИИ-агент").clicked() {
                self.agent_open = !self.agent_open;
            }
            ui.label(&self.status);
        });
    }

    fn props(&mut self, ui: &mut egui::Ui) {
        let Some(n) = self.sel else {
            return;
        };
        if n >= self.items.len() {
            self.sel = None;
            return;
        }
        let mut changed = false;
        if let Some(t) = &mut self.items[n].text {
            ui.add_enabled_ui(!t.locked, |ui| {
                changed |= ui.text_edit_multiline(&mut t.s).changed();
                changed |= ui.add(egui::Slider::new(&mut t.size, 10.0..=400.0)).changed();
                if !self.fonts.is_empty() {
                    let font_idx = t.font.min(self.fonts.len() - 1);
                    t.font = font_idx;
                    egui::ComboBox::from_id_source("font")
                    .selected_text(&self.fonts[font_idx].0)
                    .show_ui(ui, |ui| {
                        for (i, f) in self.fonts.iter().enumerate() {
                            changed |= ui.selectable_value(&mut t.font, i, &f.0).changed();
                        }
                    });
                }
                ui.horizontal(|ui| {
                    changed |= ui.color_edit_button_srgb(&mut t.color).changed();
                    changed |= ui.checkbox(&mut t.outline, "обводка").changed();
                });
            });
        }
        if changed && !self.fonts.is_empty() {
            let item = &mut self.items[n];
            if let Some(t) = &item.text {
                let f = &self.fonts[t.font.min(self.fonts.len() - 1)].1;
                item.img = render_text(t, f);
                item.tex = None;
            }
        }
        ui.horizontal(|ui| {
            if ui.button("⬆").clicked() && n + 1 < self.items.len() {
                self.items.swap(n, n + 1);
                self.sel = Some(n + 1);
            }
            if ui.button("⬇").clicked() && n > 0 {
                self.items.swap(n, n - 1);
                self.sel = Some(n - 1);
            }
            if ui.button("🗑").clicked() {
                self.items.remove(n);
                self.sel = None;
            }
        });
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let (area, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let size = vec2(self.w as f32, self.h as f32);
        let z = (area.width() / size.x.max(1.0))
        .min(area.height() / size.y.max(1.0))
        .min(1.0);
        let view = Rect::from_center_size(area.center(), size * z);
        let p = ui.painter_at(area);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let [r, g, b] = self.bg_color;
        p.rect_filled(view, 0.0, Color32::from_rgb(r, g, b));

        if let Some(bg) = &self.bg {
            let t = self.bg_tex.get_or_insert_with(|| upload(&ctx, bg));
            p.image(t.id(), view, uv, Color32::WHITE);
        }

        let rect = |i: &Item| Rect::from_min_size(view.min + vec2(i.x, i.y) * z, i.size() * z);
        let handles = |r: Rect| [r.right_center(), r.center_bottom(), r.right_bottom()];

        if resp.drag_started() || resp.clicked() {
            if let Some(m) = ctx.input(|i| i.pointer.press_origin().or(i.pointer.interact_pos())) {
                let valid_sel = self.sel.filter(|&n| n < self.items.len());
                let hit = valid_sel
                .and_then(|n| handles(rect(&self.items[n])).iter().position(|h| h.distance(m) < 12.0));
                if let Some(h) = hit {
                    self.sel = valid_sel;
                    self.drag = h as u8 + 2;
                } else {
                    self.sel = self.items.iter().rposition(|i| rect(i).contains(m));
                    self.drag = self.sel.is_some() as u8;
                }
            }
            if let (Some(n), 2 | 3) = (self.sel, self.drag) {
                let hide = self.hide_warn;
                if let Some(t) = self.items.get_mut(n).and_then(|i| i.text.as_mut()) {
                    if !t.locked {
                        if hide {
                            t.locked = true;
                        } else {
                            self.ask = Some(n);
                            self.drag = 0;
                        }
                    }
                }
            }
        }

        if resp.dragged() {
            if let Some(n) = self.sel.filter(|&n| n < self.items.len()) {
                let d = resp.drag_delta() / z.max(0.001);
                let i = &mut self.items[n];
                let s = i.size();
                let (iw, ih) = (i.img.width().max(1) as f32, i.img.height().max(1) as f32);
                match self.drag {
                    1 => {
                        i.x += d.x;
                        i.y += d.y;
                    }
                    2 => i.sx = (s.x + d.x).clamp(10.0, 8192.0) / iw,
                    3 => i.sy = (s.y + d.y).clamp(10.0, 8192.0) / ih,
                    4 => {
                        let k = (s.x + d.x).clamp(10.0, 8192.0) / s.x.max(1.0);
                        i.sx *= k;
                        i.sy *= k;
                    }
                    _ => {}
                }
            }
        }
        if resp.drag_stopped() {
            self.drag = 0;
        }

        for i in &mut self.items {
            let r = Rect::from_min_size(view.min + vec2(i.x, i.y) * z, i.size() * z);
            let t = i.tex.get_or_insert_with(|| upload(&ctx, &i.img));
            p.with_clip_rect(view).image(t.id(), r, uv, Color32::WHITE);
        }
        if let Some(n) = self.sel.filter(|&n| n < self.items.len()) {
            let r = rect(&self.items[n]);
            let col = Color32::from_rgb(208, 188, 255);
            p.rect_stroke(r, 4.0, Stroke::new(2.0_f32, col));
            for h in handles(r) {
                p.circle_filled(h, 7.0, col);
            }
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(n) = self.ask {
            egui::Window::new("warn")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(360.0);
                ui.label("Вы уверены, что хотите растянуть текст? После растяга редактирование текста не будет представляться возможным. Продолжить?");
                let mut answer = None;
                ui.horizontal(|ui| {
                    if ui.button("да").clicked() {
                        answer = Some(true);
                    }
                    if ui.button("нет").clicked() {
                        answer = Some(false);
                    }
                });
                ui.checkbox(&mut self.dont_show, "больше не показывать это предупреждение");
                if let Some(yes) = answer {
                    if yes {
                        if let Some(t) = self.items.get_mut(n).and_then(|i| i.text.as_mut()) {
                            t.locked = true;
                        }
                        if self.dont_show {
                            self.hide_warn = true;
                            self.save_cfg();
                        }
                    }
                    self.ask = None;
                }
            });
        }

        if let Some(res) = self
