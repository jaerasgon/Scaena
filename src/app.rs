use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use scaena::model::*;
use scaena::{images, install, store};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

// Warm, rounded palette: soft neutral greys with one muted orange accent.
const APP_BG: Color32 = Color32::from_rgb(0x16, 0x15, 0x14);
const HEADER: Color32 = Color32::from_rgb(0x1e, 0x1d, 0x1b);
const TAB_BAND: Color32 = Color32::from_rgb(0x22, 0x20, 0x1e);
const PANEL: Color32 = Color32::from_rgb(0x29, 0x27, 0x25);
const INSET: Color32 = Color32::from_rgb(0x1d, 0x1c, 0x1a);
const FIELD_BORDER: Color32 = Color32::from_rgb(0x3b, 0x38, 0x35);
const BTN_BG: Color32 = Color32::from_rgb(0x35, 0x32, 0x2f);
const BTN_HOVER: Color32 = Color32::from_rgb(0x3f, 0x3b, 0x38);
const BTN_PRESSED: Color32 = Color32::from_rgb(0x2d, 0x2a, 0x28);
const BTN_BORDER: Color32 = Color32::from_rgb(0x47, 0x43, 0x3f);
const HOVER: Color32 = Color32::from_rgb(0x33, 0x30, 0x2d);
const PRESSED: Color32 = Color32::from_rgb(0x3f, 0x3b, 0x37);
const SELECTION_FILL: Color32 = Color32::from_rgb(0x44, 0x37, 0x2c);
const ROW_ALT: Color32 = Color32::from_rgb(0x2d, 0x2b, 0x29);
const TEXT: Color32 = Color32::from_rgb(0xd2, 0xce, 0xc9);
const DIM: Color32 = Color32::from_rgb(0x9d, 0x97, 0x90);
const FAINT: Color32 = Color32::from_rgb(0x82, 0x7c, 0x75);
const TAB_ACTIVE: Color32 = Color32::from_rgb(0xee, 0xea, 0xe5);
const ACCENT: Color32 = Color32::from_rgb(0xd9, 0x86, 0x50);
const ACCENT_HOVER: Color32 = Color32::from_rgb(0xe2, 0x94, 0x62);
const ACCENT_PRESSED: Color32 = Color32::from_rgb(0xc7, 0x77, 0x44);
const FOCUS: Color32 = Color32::from_rgb(0xc9, 0x84, 0x52);
const HOT: Color32 = Color32::from_rgb(0xe8, 0xa4, 0x72);
const DANGER: Color32 = Color32::from_rgb(0xe0, 0x5a, 0x4c);
const HAIR: Color32 = FIELD_BORDER;
const R: u8 = 10; // panel / card radius
const GUTTER: i8 = 8;
const BODY_H: f32 = 187.0; // storyboard card body height

#[derive(PartialEq, Clone, Copy)]
enum View { Storyboard, Kanban, Table }

enum Act {
    Select(String),
    Delete(String),
    /// Move scene `id` before scene `before` (or to the end), optionally changing its stage.
    Move { id: String, before: Option<String>, stage: Option<String> },
    Add(Option<String>),
    CopyPrompt(String),
}

pub struct App {
    path: PathBuf,
    project: Project,
    view: View,
    filter: Filter,
    selected: Option<String>,
    textures: HashMap<String, (u64, egui::TextureHandle)>,
    dirty_since: Option<Instant>,
    last_mtime: Option<SystemTime>,
    last_poll: Instant,
    show_mcp: bool,
    mcp_msg: Vec<(bool, String)>,
    toast: Option<(String, Instant, bool)>,
    confirm_delete: Option<String>,
    new_stage_name: String,
    copy_request: Option<String>,
    shot: Option<Shot>,
}

/// `SCAENA_SHOT=/dir` renders each view to a PNG and exits (for README screenshots).
struct Shot { dir: PathBuf, frame: u32, step: usize }
const SHOT_VIEWS: [(View, &str); 3] = [(View::Storyboard, "storyboard"), (View::Kanban, "kanban"), (View::Table, "table")];

pub fn run() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(if std::env::var("SCAENA_SHOT").is_ok() { [1500.0, 940.0] } else { [1360.0, 820.0] })
            .with_min_inner_size([900.0, 560.0])
            .with_title("Scaena")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("icon")),
        ..Default::default()
    };
    eframe::run_native("Scaena", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

fn hex(c: &str) -> Color32 {
    let c = c.trim_start_matches('#');
    if c.len() == 6 {
        if let Ok(v) = u32::from_str_radix(c, 16) {
            return Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
        }
    }
    DIM
}

fn style_ctx(ctx: &egui::Context) {
    use egui::{FontData, FontDefinitions, FontFamily};
    use std::sync::Arc;
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("inter".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf"))));
    fonts.font_data.insert("inter-semibold".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Inter-SemiBold.ttf"))));
    fonts.font_data.insert("jbmono".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"))));
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "inter".into());
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "jbmono".into());
    fonts.families.insert(FontFamily::Name("semibold".into()), vec!["inter-semibold".into(), "inter".into()]);
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = INSET;
    v.faint_bg_color = ROW_ALT;
    v.window_stroke = Stroke::new(1.0, FIELD_BORDER);
    v.window_corner_radius = egui::CornerRadius::same(12);
    v.menu_corner_radius = egui::CornerRadius::same(8);
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = Color32::from_rgb(0x4d, 0x3b, 0x2d);
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.hyperlink_color = ACCENT;
    v.popup_shadow = egui::Shadow { offset: [0, 3], blur: 12, spread: 0, color: Color32::from_black_alpha(120) };
    v.window_shadow = egui::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(140) };
    let r = egui::CornerRadius::same(6);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x1c, 0x1b, 0x19));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.bg_fill = BTN_BG;
    v.widgets.inactive.weak_bg_fill = BTN_BG;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, FIELD_BORDER);
    v.widgets.hovered.bg_fill = HOVER;
    v.widgets.hovered.weak_bg_fill = HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, FIELD_BORDER);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, TAB_ACTIVE);
    v.widgets.active.bg_fill = PRESSED;
    v.widgets.active.weak_bg_fill = PRESSED;
    v.widgets.active.bg_stroke = Stroke::new(1.0, FOCUS);
    v.widgets.open.bg_fill = SELECTION_FILL;
    v.widgets.open.weak_bg_fill = SELECTION_FILL;
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(6.0, 4.0);
        s.spacing.button_padding = Vec2::new(8.0, 3.0);
        s.spacing.interact_size.y = 22.0;
        s.spacing.menu_margin = egui::Margin::same(5);
        s.animation_time = 0.1;
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.scroll.bar_width = 6.0;
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(11.5));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(11.5));
        s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(10.5));
        s.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(11.5));
        s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::new(14.0, FontFamily::Name("semibold".into())));
    });
}

/// Aurora button: 26 px high, 7 px radius, matte. `primary` = solid accent, `danger` = red label.
fn btn(ui: &mut egui::Ui, label: &str, kind: BtnKind) -> egui::Response {
    let (fill, border, fg) = match kind {
        BtnKind::Primary => (ACCENT, Color32::from_rgb(0xc4, 0x78, 0x46), Color32::from_rgb(0x1f, 0x16, 0x0e)),
        BtnKind::Danger => (BTN_BG, BTN_BORDER, DANGER),
        BtnKind::Normal => (BTN_BG, BTN_BORDER, TAB_ACTIVE),
    };
    let text = RichText::new(label).color(fg).family(egui::FontFamily::Name("semibold".into())).size(12.0);
    let b = egui::Button::new(text).min_size(Vec2::new(64.0, 26.0)).corner_radius(9.0).fill(fill).stroke(Stroke::new(1.0, border));
    let r = ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        if kind == BtnKind::Primary {
            w.hovered.weak_bg_fill = ACCENT_HOVER;
            w.active.weak_bg_fill = ACCENT_PRESSED;
        } else {
            w.hovered.weak_bg_fill = BTN_HOVER;
            w.active.weak_bg_fill = BTN_PRESSED;
        }
        ui.add(b)
    });
    r.inner
}

#[derive(PartialEq, Clone, Copy)]
enum BtnKind { Normal, Primary, Danger }

fn hot_number(ui: &mut egui::Ui, v: &mut f32) -> bool {
    ui.scope(|ui| {
        ui.visuals_mut().override_text_color = Some(HOT);
        let w = &mut ui.visuals_mut().widgets;
        w.inactive.weak_bg_fill = Color32::TRANSPARENT;
        w.inactive.bg_fill = Color32::TRANSPARENT;
        w.inactive.bg_stroke = Stroke::NONE;
        ui.add(egui::DragValue::new(v).speed(0.5).range(0.0..=9999.0).suffix(" s")).changed()
    })
    .inner
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        style_ctx(&cc.egui_ctx);
        let path = store::active_path();
        let (project, err) = match store::load_or_create(&path) {
            Ok(p) => (p, None),
            Err(e) => (Project::default(), Some(e)),
        };
        let mut app = App {
            last_mtime: store::mtime(&path),
            path,
            project,
            view: View::Storyboard,
            filter: Filter::default(),
            selected: None,
            textures: HashMap::new(),
            dirty_since: None,
            last_poll: Instant::now(),
            show_mcp: false,
            mcp_msg: vec![],
            toast: None,
            confirm_delete: None,
            new_stage_name: String::new(),
            copy_request: None,
            shot: std::env::var("SCAENA_SHOT").ok().map(|d| Shot { dir: PathBuf::from(d), frame: 0, step: 0 }),
        };
        if let Some(e) = err {
            app.say(e, true);
        }
        app
    }

    fn drive_shots(&mut self, ctx: &egui::Context) {
        let Some(mut s) = self.shot.take() else { return };
        ctx.request_repaint();
        // A finished screenshot arrives as an event on a later frame.
        let img = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
        if let Some(img) = img {
            let (w, h) = (img.width() as u32, img.height() as u32);
            let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
            let name = SHOT_VIEWS[s.step].1;
            if let Some(buf) = image::RgbaImage::from_raw(w, h, rgba) {
                let _ = std::fs::create_dir_all(&s.dir);
                let _ = buf.save(s.dir.join(format!("{name}.png")));
            }
            s.step += 1;
            s.frame = 0;
            if s.step >= SHOT_VIEWS.len() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }
        if s.step < SHOT_VIEWS.len() {
            self.view = SHOT_VIEWS[s.step].0;
            if self.selected.is_none() {
                self.selected = self.project.scenes.get(2).map(|x| x.id.clone());
            }
            s.frame += 1;
            if s.frame == 20 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
        }
        self.shot = Some(s);
    }

    fn say(&mut self, m: impl Into<String>, err: bool) {
        self.toast = Some((m.into(), Instant::now(), err));
    }

    fn touch(&mut self) {
        self.dirty_since = Some(Instant::now());
    }

    fn save_now(&mut self) {
        if self.dirty_since.take().is_none() {
            return;
        }
        match store::save(&self.path, &self.project) {
            Ok(()) => self.last_mtime = store::mtime(&self.path),
            Err(e) => self.say(format!("Save failed: {e}"), true),
        }
    }

    /// Pick up changes made by the MCP server or another window.
    fn poll_external(&mut self) {
        if self.last_poll.elapsed() < Duration::from_millis(400) {
            return;
        }
        self.last_poll = Instant::now();
        // The pointer file may have moved (AI client opened another project).
        let active = store::active_path();
        if active != self.path && self.dirty_since.is_none() {
            self.open_path(active);
            return;
        }
        let m = store::mtime(&self.path);
        if m != self.last_mtime && self.dirty_since.is_none() {
            if let Ok(p) = store::load(&self.path) {
                self.project = p;
                self.last_mtime = m;
                if let Some(id) = &self.selected {
                    if self.project.scene(id).is_none() {
                        self.selected = None;
                    }
                }
            }
        }
    }

    fn open_path(&mut self, path: PathBuf) {
        self.save_now();
        match store::load_or_create(&path) {
            Ok(p) => {
                store::set_active_path(&path);
                self.last_mtime = store::mtime(&path);
                self.path = path;
                self.project = p;
                self.selected = None;
                self.textures.clear();
            }
            Err(e) => self.say(e, true),
        }
    }

    fn texture(&mut self, ctx: &egui::Context, s: &Scene) -> Option<egui::TextureId> {
        tex_for(&mut self.textures, ctx, s)
    }

    fn apply(&mut self, acts: Vec<Act>) {
        for a in acts {
            match a {
                Act::Select(id) => self.selected = Some(id),
                Act::CopyPrompt(id) => {
                    if let Some(s) = self.project.scene(&id) {
                        let p = s.prompt.clone();
                        self.copy_request = Some(p);
                        self.say("Prompt copied", false);
                    }
                }
                Act::Delete(id) => self.confirm_delete = Some(id),
                Act::Add(stage) => {
                    let mut s = self.project.blank_scene();
                    if let Some(st) = stage {
                        s.status = st;
                    }
                    s.title = "New scene".into();
                    self.selected = Some(s.id.clone());
                    self.project.scenes.push(s);
                    self.touch();
                }
                Act::Move { id, before, stage } => {
                    if before.as_deref() == Some(&id) {
                        if let (Some(st), Some(s)) = (stage, self.project.scene_mut(&id)) {
                            s.status = st;
                            self.touch();
                        }
                        continue;
                    }
                    let Some(i) = self.project.scenes.iter().position(|s| s.id == id) else { continue };
                    let mut sc = self.project.scenes.remove(i);
                    if let Some(st) = stage {
                        sc.status = st;
                    }
                    let at = before
                        .and_then(|b| self.project.scenes.iter().position(|s| s.id == b))
                        .unwrap_or(self.project.scenes.len());
                    self.project.scenes.insert(at, sc);
                    self.touch();
                }
            }
        }
    }

    // ---------- chrome ----------

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(RichText::new("Scaena").family(egui::FontFamily::Name("semibold".into())).size(13.0).color(TAB_ACTIVE));
            let r = ui.add(egui::TextEdit::singleline(&mut self.project.project).desired_width(180.0).frame(egui::Frame::NONE).font(egui::FontId::proportional(14.0)));
            if r.changed() {
                self.touch();
            }
            ui.separator();
            ui.add(egui::TextEdit::singleline(&mut self.filter.q).hint_text("Search").desired_width(150.0));
            egui::ComboBox::from_id_salt("fstage")
                .width(130.0)
                .selected_text(if self.filter.status.is_empty() { "All stages".to_string() } else { self.project.stage(&self.filter.status).label.clone() })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.filter.status, String::new(), "All stages");
                    for st in self.project.statuses.clone() {
                        ui.selectable_value(&mut self.filter.status, st.id, st.label);
                    }
                });
            egui::ComboBox::from_id_salt("fstyle")
                .width(80.0)
                .selected_text(if self.filter.style.is_empty() { "All styles" } else { &self.filter.style })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.filter.style, String::new(), "All styles");
                    for s in STYLES {
                        ui.selectable_value(&mut self.filter.style, s.to_string(), *s);
                    }
                });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if btn(ui, "Connect AI", BtnKind::Primary).on_hover_text("Add the Scaena MCP server to Claude").clicked() {
                    self.show_mcp = true;
                }
                if btn(ui, "Export CSV", BtnKind::Normal).clicked() {
                    self.export_csv();
                }
                if btn(ui, "Save As…", BtnKind::Normal).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Scaena project", &["json"]).set_file_name(format!("{}.scaena.json", self.project.project)).save_file() {
                        self.touch();
                        self.save_now();
                        if store::save(&p, &self.project).is_ok() {
                            self.open_path(p);
                        }
                    }
                }
                if btn(ui, "Open…", BtnKind::Normal).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Scaena project", &["json"]).pick_file() {
                        self.open_path(p);
                    }
                }
                if btn(ui, "New Scene", BtnKind::Normal).clicked() {
                    self.apply(vec![Act::Add(None)]);
                }
                ui.label(RichText::new(format!("{} scenes", self.project.scenes.len())).color(DIM));
            });
        });
    }

    fn tab_strip(&mut self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, egui::CornerRadius { nw: R, ne: R, sw: 0, se: 0 }, TAB_BAND);
        let mut x = rect.left() + 10.0;
        for (v, l) in [(View::Storyboard, "Storyboard"), (View::Kanban, "Kanban"), (View::Table, "Table")] {
            let galley = ui.painter().layout_no_wrap(l.to_string(), egui::FontId::new(12.0, egui::FontFamily::Name("semibold".into())), TEXT);
            let r = egui::Rect::from_min_size(egui::pos2(x, rect.top() + 5.0), Vec2::new(galley.size().x + 24.0, 24.0));
            let resp = ui.interact(r, egui::Id::new(("tab", l)), egui::Sense::click());
            let active = self.view == v;
            if active {
                ui.painter().rect_filled(r, 12.0, SELECTION_FILL);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, 12.0, HOVER);
            }
            let col = if active { HOT } else if resp.hovered() { TAB_ACTIVE } else { DIM };
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, l, egui::FontId::new(12.0, egui::FontFamily::Name("semibold".into())), col);
            if resp.clicked() {
                self.view = v;
            }
            x = r.right() + 4.0;
        }
    }

    fn export_csv(&mut self) {
        let Some(p) = rfd::FileDialog::new().add_filter("CSV", &["csv"]).set_file_name(format!("{}-shotlist.csv", self.project.project)).save_file() else { return };
        fn q(s: &str) -> String { format!("\"{}\"", s.replace('"', "\"\"")) }
        let mut out = String::from("#,Title,Characters,Style,Camera,Movement,Duration(s),Stage,VO,Music,SFX,Description,Prompt\n");
        for (i, s) in self.project.scenes.iter().enumerate() {
            let row = [
                (i + 1).to_string(), q(&s.title), q(&s.character), q(&s.style), q(&s.angle), q(&s.movement),
                s.dur.to_string(), q(&self.project.stage(&s.status).label), q(&s.vo), q(&s.music), q(&s.sfx),
                q(&s.desc), q(&s.prompt),
            ];
            out.push_str(&row.join(","));
            out.push('\n');
        }
        match std::fs::write(&p, out) {
            Ok(()) => self.say("Shot list exported", false),
            Err(e) => self.say(e.to_string(), true),
        }
    }

    // ---------- views ----------

    /// Full storyboard card: every field visible, like the original app.
    fn scene_card(&mut self, ui: &mut egui::Ui, s: &Scene, idx: usize, w: f32, acts: &mut Vec<Act>) {
        let ctx = ui.ctx().clone();
        let fh = (w * 9.0 / 16.0).round();
        let body_h = BODY_H;
        let sel = self.selected.as_deref() == Some(&s.id);
        let tex = self.texture(&ctx, s);
        let stage = self.project.stage(&s.status).clone();
        let semibold = egui::FontFamily::Name("semibold".into());
        let resp = ui.dnd_drag_source(egui::Id::new(("card", &s.id)), s.id.clone(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, fh + body_h), egui::Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, R, PANEL);
            let frame = egui::Rect::from_min_size(rect.min, Vec2::new(w, fh));
            let top = egui::CornerRadius { nw: R, ne: R, sw: 0, se: 0 };
            p.rect_filled(frame, top, INSET);
            if let Some(t) = tex {
                egui::Image::new(egui::load::SizedTexture::new(t, frame.size())).corner_radius(top).paint_at(ui, frame);
            } else {
                p.text(frame.center(), egui::Align2::CENTER_CENTER, "No frame", egui::FontId::proportional(11.0), FAINT);
            }
            // overlay badges
            let badge = |text: String, pos: egui::Pos2, anchor: egui::Align2, color: Color32, dot: Option<Color32>| {
                let g = p.layout_no_wrap(text, egui::FontId::new(10.5, semibold.clone()), color);
                let pad = Vec2::new(6.0, 3.0);
                let dot_w = if dot.is_some() { 12.0 } else { 0.0 };
                let size = g.size() + pad * 2.0 + Vec2::new(dot_w, 0.0);
                let r = anchor.anchor_size(pos, size);
                p.rect_filled(r, 8.0, Color32::from_black_alpha(165));
                if let Some(c) = dot {
                    p.circle_filled(egui::pos2(r.left() + pad.x + 3.5, r.center().y), 3.5, c);
                }
                p.galley(egui::pos2(r.left() + pad.x + dot_w, r.top() + pad.y), g, color);
            };
            badge(format!("#{}", idx + 1), frame.left_top() + Vec2::splat(6.0), egui::Align2::LEFT_TOP, Color32::WHITE, None);
            if s.dur > 0.0 {
                badge(format!("{}s", s.dur), frame.right_top() + Vec2::new(-6.0, 6.0), egui::Align2::RIGHT_TOP, Color32::WHITE, None);
            }
            badge(stage.label.clone(), frame.left_bottom() + Vec2::new(6.0, -6.0), egui::Align2::LEFT_BOTTOM, Color32::WHITE, Some(hex(&stage.color)));
            if !s.style.is_empty() {
                badge(s.style.clone(), frame.right_bottom() + Vec2::new(-6.0, -6.0), egui::Align2::RIGHT_BOTTOM, Color32::WHITE, None);
            }
            // body
            let x = rect.left() + 10.0;
            let iw = w - 20.0;
            let mut y = frame.bottom() + 8.0;
            let wrap = |text: &str, font: egui::FontId, color: Color32, rows: usize| {
                let mut job = egui::text::LayoutJob::simple(text.to_string(), font, color, iw);
                job.wrap.max_rows = rows;
                job.wrap.break_anywhere = false;
                job.wrap.overflow_character = Some('…');
                p.layout_job(job)
            };
            let title = if s.title.is_empty() { "Untitled" } else { &s.title };
            p.galley(egui::pos2(x, y), wrap(title, egui::FontId::new(12.5, semibold.clone()), TAB_ACTIVE, 1), TAB_ACTIVE);
            y += 22.0;
            p.galley(egui::pos2(x, y), wrap(&s.desc, egui::FontId::proportional(11.0), DIM, 3), DIM);
            y += 48.0;
            // chips: camera angle, movement, characters
            let mut cx = x;
            for (txt, tip) in [(s.angle.split(" - ").next().unwrap_or(""), "angle"), (s.movement.as_str(), "move"), (s.character.as_str(), "cast")] {
                if txt.is_empty() {
                    continue;
                }
                let _ = tip;
                let g = p.layout_no_wrap(txt.to_string(), egui::FontId::proportional(10.5), DIM);
                let cw = g.size().x + 12.0;
                if cx + cw > x + iw {
                    break;
                }
                let r = egui::Rect::from_min_size(egui::pos2(cx, y), Vec2::new(cw, 18.0));
                p.rect_stroke(r, 9.0, Stroke::new(1.0, FIELD_BORDER), egui::StrokeKind::Inside);
                p.galley(egui::pos2(cx + 6.0, y + 2.5), g, DIM);
                cx += cw + 4.0;
            }
            y += 26.0;
            // audio rows
            for (label, txt) in [("MUS", &s.music), ("VO", &s.vo), ("SFX", &s.sfx)] {
                p.text(egui::pos2(x, y + 7.0), egui::Align2::LEFT_CENTER, label, egui::FontId::monospace(9.5), FAINT);
                if txt.is_empty() {
                    p.text(egui::pos2(x + 30.0, y + 7.0), egui::Align2::LEFT_CENTER, "None", egui::FontId::proportional(10.5), Color32::from_rgb(0x5c, 0x5c, 0x5c));
                } else {
                    let mut job = egui::text::LayoutJob::simple(txt.to_string(), egui::FontId::proportional(10.5), TEXT, iw - 30.0);
                    job.wrap.max_rows = 1;
                    job.wrap.overflow_character = Some('…');
                    p.galley(egui::pos2(x + 30.0, y + 1.0), p.layout_job(job), TEXT);
                }
                y += 15.0;
            }
            y += 6.0;
            // footer: copy prompt
            if !s.prompt.is_empty() {
                let br = egui::Rect::from_min_size(egui::pos2(x, y), Vec2::new(iw, 22.0));
                let r = ui.interact(br, egui::Id::new(("copy", &s.id)), egui::Sense::click());
                p.rect_filled(br, 8.0, if r.hovered() { BTN_HOVER } else { BTN_BG });
                p.rect_stroke(br, 8.0, Stroke::new(1.0, BTN_BORDER), egui::StrokeKind::Inside);
                p.text(br.center(), egui::Align2::CENTER_CENTER, "Copy Prompt", egui::FontId::new(11.0, semibold.clone()), TAB_ACTIVE);
                if r.clicked() {
                    acts.push(Act::CopyPrompt(s.id.clone()));
                }
            }
            p.rect_stroke(rect, R, Stroke::new(if sel { 1.5 } else { 1.0 }, if sel { ACCENT } else { FIELD_BORDER }), egui::StrokeKind::Inside);
        });
        let r = resp.response;
        if r.clicked() || r.dragged() {
            acts.push(Act::Select(s.id.clone()));
        }
        r.context_menu(|ui| {
            if ui.button("Copy Prompt").clicked() {
                acts.push(Act::CopyPrompt(s.id.clone()));
                ui.close();
            }
            if ui.button("Delete Scene").clicked() {
                acts.push(Act::Delete(s.id.clone()));
                ui.close();
            }
        });
        if let Some(payload) = r.dnd_release_payload::<String>() {
            acts.push(Act::Move { id: (*payload).clone(), before: Some(s.id.clone()), stage: None });
        }
        if r.dnd_hover_payload::<String>().is_some() {
            let rr = r.rect;
            ui.painter().line_segment([rr.left_top() + Vec2::new(-4.0, 0.0), rr.left_bottom() + Vec2::new(-4.0, 0.0)], Stroke::new(2.0, ACCENT));
        }
    }

    fn stats_strip(&self, ui: &mut egui::Ui) {
        let total = self.project.total_seconds();
        let frac = (total / TARGET_SECONDS).clamp(0.0, 1.0);
        let over = total > TARGET_SECONDS;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), egui::Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, PANEL);
        p.text(rect.left_center() + Vec2::new(10.0, 0.0), egui::Align2::LEFT_CENTER, "Runtime", egui::FontId::proportional(11.0), DIM);
        let bar = egui::Rect::from_min_size(egui::pos2(rect.left() + 62.0, rect.center().y - 1.0), Vec2::new(140.0, 2.0));
        p.rect_filled(bar, 0.0, FIELD_BORDER);
        p.rect_filled(egui::Rect::from_min_size(bar.min, Vec2::new(bar.width() * frac, 2.0)), 0.0, if over { DANGER } else { ACCENT });
        p.text(egui::pos2(bar.right() + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, format!("{:.0} / {:.0} s", total, TARGET_SECONDS), egui::FontId::monospace(11.0), if over { DANGER } else { HOT });
        let mut x = bar.right() + 110.0;
        for st in &self.project.statuses {
            let n = self.project.scenes.iter().filter(|s| s.status == st.id).count();
            p.circle_filled(egui::pos2(x, rect.center().y), 3.5, hex(&st.color));
            let g = p.layout_no_wrap(format!("{} {}", st.label, n), egui::FontId::proportional(11.0), DIM);
            let w = g.size().x;
            p.galley(egui::pos2(x + 8.0, rect.center().y - g.size().y / 2.0), g, DIM);
            x += w + 28.0;
            if x > rect.right() - 20.0 {
                break;
            }
        }
    }

    fn storyboard(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let list: Vec<(usize, Scene)> = self.project.scenes.iter().cloned().enumerate().filter(|(_, s)| self.filter.matches(s)).collect();
        let (pad, gap) = (14.0_f32, 12.0_f32);
        let avail = ui.available_size();
        let n = list.len().max(1);
        let card_h = |w: f32| (w * 9.0 / 16.0).round() + BODY_H;
        // Largest cards that still fit every scene in view; fall back to scrolling.
        let mut cols = 1;
        let mut fits = false;
        for c in 1..=n {
            let w = ((avail.x - 2.0 * pad - gap * (c as f32 - 1.0)) / c as f32).floor();
            if w < 210.0 {
                break;
            }
            cols = c;
            let rows = n.div_ceil(c) as f32;
            if rows * card_h(w) + (rows - 1.0) * gap + 2.0 * pad <= avail.y {
                fits = true;
                break;
            }
        }
        let _ = fits;
        let w = (((avail.x - 2.0 * pad - gap * (cols as f32 - 1.0)) / cols as f32).floor()).clamp(210.0, 360.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.add_space(pad);
            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
            let mut cells: Vec<Option<(usize, Scene)>> = list.into_iter().map(Some).collect();
            if cells.len() % cols != 0 {
                cells.push(None); // Add tile only when it fits in the last row
            }
            for row in cells.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.add_space(pad - gap.min(pad));
                    for cell in row {
                        match cell {
                            Some((i, s)) => self.scene_card(ui, s, *i, w, acts),
                            None => {
                                let (r, resp) = ui.allocate_exact_size(Vec2::new(w, card_h(w)), egui::Sense::click());
                                let col = if resp.hovered() { HOT } else { FAINT };
                                ui.painter().rect_stroke(r, R, Stroke::new(1.0, if resp.hovered() { ACCENT } else { FIELD_BORDER }), egui::StrokeKind::Inside);
                                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "Add Scene", egui::FontId::new(12.0, egui::FontFamily::Name("semibold".into())), col);
                                if resp.clicked() {
                                    acts.push(Act::Add(None));
                                }
                            }
                        }
                    }
                });
            }
        });
    }

    /// Compact card for the kanban: frame, title, two lines of action, camera chips.
    fn compact_card(&mut self, ui: &mut egui::Ui, s: &Scene, idx: usize, w: f32, acts: &mut Vec<Act>) {
        let ctx = ui.ctx().clone();
        let th = (w * 9.0 / 16.0).round();
        let h = th + 8.0 + 16.0 + 2.0 + 27.0 + 4.0 + 18.0 + 8.0;
        let sel = self.selected.as_deref() == Some(&s.id);
        let tex = self.texture(&ctx, s);
        let semibold = egui::FontFamily::Name("semibold".into());
        let resp = ui.dnd_drag_source(egui::Id::new(("kcard", &s.id)), s.id.clone(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), egui::Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 8.0, BTN_BG);
            let frame = egui::Rect::from_min_size(rect.min, Vec2::new(w, th));
            let top = egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 };
            p.rect_filled(frame, top, INSET);
            if let Some(t) = tex {
                egui::Image::new(egui::load::SizedTexture::new(t, frame.size())).corner_radius(top).paint_at(ui, frame);
            }
            let badge = |text: String, pos: egui::Pos2, anchor: egui::Align2| {
                let g = p.layout_no_wrap(text, egui::FontId::new(10.0, semibold.clone()), Color32::WHITE);
                let r = anchor.anchor_size(pos, g.size() + Vec2::new(10.0, 4.0));
                p.rect_filled(r, 7.0, Color32::from_black_alpha(165));
                p.galley(r.min + Vec2::new(5.0, 2.0), g, Color32::WHITE);
            };
            badge(format!("#{}", idx + 1), frame.left_top() + Vec2::splat(5.0), egui::Align2::LEFT_TOP);
            if s.dur > 0.0 {
                badge(format!("{}s", s.dur), frame.right_top() + Vec2::new(-5.0, 5.0), egui::Align2::RIGHT_TOP);
            }
            let x = rect.left() + 8.0;
            let iw = w - 16.0;
            let mut y = frame.bottom() + 8.0;
            let wrap = |text: &str, font: egui::FontId, color: Color32, rows: usize| {
                let mut job = egui::text::LayoutJob::simple(text.to_string(), font, color, iw);
                job.wrap.max_rows = rows;
                job.wrap.overflow_character = Some('…');
                p.layout_job(job)
            };
            let title = if s.title.is_empty() { "Untitled" } else { &s.title };
            p.galley(egui::pos2(x, y), wrap(title, egui::FontId::new(11.5, semibold.clone()), TAB_ACTIVE, 1), TAB_ACTIVE);
            y += 18.0;
            p.galley(egui::pos2(x, y), wrap(&s.desc, egui::FontId::proportional(10.0), DIM, 2), DIM);
            y += 31.0;
            let mut cx = x;
            for txt in [s.angle.split(" - ").next().unwrap_or(""), s.movement.as_str(), s.character.as_str()] {
                if txt.is_empty() {
                    continue;
                }
                let g = p.layout_no_wrap(txt.to_string(), egui::FontId::proportional(10.0), DIM);
                let cw = g.size().x + 10.0;
                if cx + cw > x + iw {
                    break;
                }
                let r = egui::Rect::from_min_size(egui::pos2(cx, y), Vec2::new(cw, 16.0));
                p.rect_stroke(r, 8.0, Stroke::new(1.0, BTN_BORDER), egui::StrokeKind::Inside);
                p.galley(egui::pos2(cx + 5.0, y + 2.0), g, DIM);
                cx += cw + 3.0;
            }
            p.rect_stroke(rect, 8.0, Stroke::new(if sel { 1.5 } else { 1.0 }, if sel { ACCENT } else { Color32::TRANSPARENT }), egui::StrokeKind::Inside);
        });
        let r = resp.response;
        if r.clicked() || r.dragged() {
            acts.push(Act::Select(s.id.clone()));
        }
        r.context_menu(|ui| {
            if ui.button("Copy Prompt").clicked() {
                acts.push(Act::CopyPrompt(s.id.clone()));
                ui.close();
            }
            if ui.button("Delete Scene").clicked() {
                acts.push(Act::Delete(s.id.clone()));
                ui.close();
            }
        });
        if let Some(payload) = r.dnd_release_payload::<String>() {
            acts.push(Act::Move { id: (*payload).clone(), before: Some(s.id.clone()), stage: Some(s.status.clone()) });
        }
        if r.dnd_hover_payload::<String>().is_some() {
            let rr = r.rect;
            ui.painter().line_segment([rr.left_top() + Vec2::new(0.0, -3.0), rr.right_top() + Vec2::new(0.0, -3.0)], Stroke::new(2.0, ACCENT));
        }
    }

    fn kanban(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let stages = self.project.statuses.clone();
        let scenes: Vec<(usize, Scene)> = self.project.scenes.iter().cloned().enumerate().collect();
        let filter = self.filter.clone();
        let (pad, gap) = (10.0_f32, 8.0_f32);
        let n = stages.len().max(1) as f32;
        let add_w = 128.0;
        // As many columns in view as fit, narrow but never cramped.
        let col_w = ((ui.available_width() - 2.0 * pad - gap * n - add_w) / n).floor().clamp(176.0, 280.0);
        let col_h = ui.available_height() - 2.0 * pad;
        egui::ScrollArea::horizontal().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
            ui.add_space(pad);
            ui.horizontal_top(|ui| {
                ui.add_space(pad - gap);
                for st in &stages {
                    let (_, dropped) = ui.dnd_drop_zone::<String, _>(egui::Frame::new().fill(PANEL).inner_margin(8).corner_radius(R), |ui| {
                      ui.vertical(|ui| {
                        ui.set_width(col_w - 16.0);
                        ui.set_height((col_h - 16.0).max(200.0));
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                            ui.painter().circle_filled(r.center(), 4.5, hex(&st.color));
                            ui.label(RichText::new(&st.label).family(egui::FontFamily::Name("semibold".into())).size(12.0).color(TAB_ACTIVE));
                            let cnt = scenes.iter().filter(|(_, s)| s.status == st.id && filter.matches(s)).count();
                            ui.label(RichText::new(cnt.to_string()).color(FAINT));
                        });
                        egui::ScrollArea::vertical().id_salt(("col", &st.id)).auto_shrink([false, false]).show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            for (i, s) in scenes.iter() {
                                if s.status == st.id && filter.matches(s) {
                                    self.compact_card(ui, s, *i, col_w - 16.0 - 6.0, acts);
                                }
                            }
                            if ui.add_sized([col_w - 22.0, 26.0], egui::Button::new(RichText::new("Add Scene").color(DIM)).corner_radius(9.0)).clicked() {
                                acts.push(Act::Add(Some(st.id.clone())));
                            }
                        });
                      });
                    });
                    if let Some(id) = dropped {
                        acts.push(Act::Move { id: (*id).clone(), before: None, stage: Some(st.id.clone()) });
                    }
                }
                ui.vertical(|ui| {
                    ui.set_width(add_w - 8.0);
                    ui.add(egui::TextEdit::singleline(&mut self.new_stage_name).hint_text("New column"));
                    if btn(ui, "Add Column", BtnKind::Normal).clicked() && !self.new_stage_name.trim().is_empty() {
                        let color = PALETTE[self.project.statuses.len() % PALETTE.len()].to_string();
                        let label = std::mem::take(&mut self.new_stage_name);
                        self.project.statuses.push(Stage { id: format!("col_{}", new_id()), label, color });
                        self.touch();
                    }
                });
            });
        });
    }

    fn table(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        use egui_extras::{Column, TableBuilder};
        let ctx = ui.ctx().clone();
        let stages = self.project.statuses.clone();
        let filter = self.filter.clone();
        let sel = self.selected.clone();
        let vis: Vec<usize> = (0..self.project.scenes.len()).filter(|&i| filter.matches(&self.project.scenes[i])).collect();
        let texs: Vec<Option<egui::TextureId>> = vis.iter().map(|&i| tex_for(&mut self.textures, &ctx, &self.project.scenes[i])).collect();
        let mut changed = false;
        let scenes = &mut self.project.scenes;
        let head = |ui: &mut egui::Ui, s: &str| {
            ui.add_space(6.0);
            ui.label(RichText::new(s).color(DIM).size(11.0));
        };
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
            ui.spacing_mut().interact_size.y = 30.0;
            ui.spacing_mut().button_padding = Vec2::new(10.0, 6.0);
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .sense(egui::Sense::click())
                .auto_shrink([false, false])
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::exact(36.0))
                .column(Column::exact(64.0))
                .column(Column::initial(170.0).at_least(110.0))
                .column(Column::initial(110.0).at_least(70.0))
                .column(Column::initial(150.0).at_least(100.0))
                .column(Column::initial(120.0).at_least(90.0))
                .column(Column::exact(70.0))
                .column(Column::initial(140.0).at_least(110.0))
                .column(Column::exact(76.0))
                .column(Column::remainder().at_least(90.0))
                .header(34.0, |mut h| {
                    for s in ["#", "Frame", "Title", "Characters", "Camera", "Movement", "Dur", "Stage", "Style", "Music"] {
                        h.col(|ui| head(ui, s));
                    }
                })
                .body(|body| {
                    body.rows(58.0, vis.len(), |mut row| {
                        let k = row.index();
                        let i = vis[k];
                        let s = &mut scenes[i];
                        row.set_selected(sel.as_deref() == Some(&s.id));
                        row.col(|ui| {
                            ui.add_space(8.0);
                            ui.label(RichText::new((i + 1).to_string()).monospace().color(DIM));
                        });
                        row.col(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(54.0, 32.0), egui::Sense::hover());
                            ui.painter().rect_filled(r, 7.0, INSET);
                            if let Some(t) = texs[k] {
                                egui::Image::new(egui::load::SizedTexture::new(t, r.size())).corner_radius(7.0).paint_at(ui, r);
                            }
                        });
                        let edit = |ui: &mut egui::Ui, v: &mut String| {
                            ui.add(egui::TextEdit::singleline(v).desired_width(ui.available_width() - 6.0).margin(egui::Margin::symmetric(8, 6))).changed()
                        };
                        row.col(|ui| changed |= edit(ui, &mut s.title));
                        row.col(|ui| changed |= edit(ui, &mut s.character));
                        row.col(|ui| changed |= combo(ui, ("a", &s.id), &mut s.angle, ANGLES, ui.available_width() - 8.0));
                        row.col(|ui| changed |= combo(ui, ("m", &s.id), &mut s.movement, MOVES, ui.available_width() - 8.0));
                        row.col(|ui| changed |= hot_number(ui, &mut s.dur));
                        row.col(|ui| {
                            let w = ui.available_width() - 8.0;
                            egui::ComboBox::from_id_salt(("st", &s.id)).width(w).selected_text(stages.iter().find(|t| t.id == s.status).map(|t| t.label.as_str()).unwrap_or("")).show_ui(ui, |ui| {
                                for t in &stages {
                                    changed |= ui.selectable_value(&mut s.status, t.id.clone(), &t.label).changed();
                                }
                            });
                        });
                        row.col(|ui| changed |= combo(ui, ("sy", &s.id), &mut s.style, STYLES, ui.available_width() - 8.0));
                        row.col(|ui| changed |= edit(ui, &mut s.music));
                        if row.response().clicked() {
                            acts.push(Act::Select(scenes[i].id.clone()));
                        }
                    });
                });
        });
        if changed {
            self.touch();
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let Some(id) = self.selected.clone() else {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| ui.label(RichText::new("Select a scene to edit it.").color(DIM)));
            return;
        };
        let Some(idx) = self.project.scenes.iter().position(|s| s.id == id) else { return };
        let stages = self.project.statuses.clone();
        let snapshot = self.project.scenes[idx].clone();
        let tex = self.texture(&ctx, &snapshot);
        let mut changed = false;
        let mut pick_image = false;
        let mut remove_image = false;
        let mut delete = false;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let w = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, w * 9.0 / 16.0), egui::Sense::click());
            ui.painter().rect_filled(rect, 8.0, INSET);
            ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0, HAIR), egui::StrokeKind::Inside);
            if let Some(t) = tex {
                egui::Image::new(egui::load::SizedTexture::new(t, rect.size())).corner_radius(8.0).paint_at(ui, rect);
            } else {
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Click or drop an image to set the frame.", egui::FontId::proportional(11.0), DIM);
            }
            if resp.clicked() {
                pick_image = true;
            }
            if snapshot.img.is_some() && ui.small_button("Remove frame").clicked() {
                remove_image = true;
            }
            let s = &mut self.project.scenes[idx];
            field(ui, "Title", |ui| changed |= ui.add(egui::TextEdit::singleline(&mut s.title).desired_width(f32::INFINITY)).changed());
            field(ui, "Characters", |ui| changed |= ui.add(egui::TextEdit::singleline(&mut s.character).desired_width(f32::INFINITY)).changed());
            field(ui, "Description / action", |ui| changed |= ui.add(egui::TextEdit::multiline(&mut s.desc).desired_rows(4).desired_width(f32::INFINITY)).changed());
            field(ui, "Camera angle", |ui| changed |= combo(ui, "ia", &mut s.angle, ANGLES, w - 8.0));
            field(ui, "Movement", |ui| changed |= combo(ui, "im", &mut s.movement, MOVES, w - 8.0));
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Duration (s)").color(DIM).small());
                    changed |= hot_number(ui, &mut s.dur);
                });
                ui.vertical(|ui| {
                    ui.label(RichText::new("Style").color(DIM).small());
                    changed |= combo(ui, "isy", &mut s.style, STYLES, 80.0);
                });
                ui.vertical(|ui| {
                    ui.label(RichText::new("Stage").color(DIM).small());
                    egui::ComboBox::from_id_salt("ist").width(140.0).selected_text(stages.iter().find(|t| t.id == s.status).map(|t| t.label.as_str()).unwrap_or("")).show_ui(ui, |ui| {
                        for t in &stages {
                            changed |= ui.selectable_value(&mut s.status, t.id.clone(), &t.label).changed();
                        }
                    });
                });
            });
            field(ui, "VO / dialogue", |ui| changed |= ui.add(egui::TextEdit::singleline(&mut s.vo).desired_width(f32::INFINITY)).changed());
            field(ui, "Music cue", |ui| changed |= ui.add(egui::TextEdit::singleline(&mut s.music).desired_width(f32::INFINITY)).changed());
            field(ui, "SFX", |ui| changed |= ui.add(egui::TextEdit::singleline(&mut s.sfx).desired_width(f32::INFINITY)).changed());
            field(ui, "Generation prompt", |ui| changed |= ui.add(egui::TextEdit::multiline(&mut s.prompt).desired_rows(5).desired_width(f32::INFINITY)).changed());
            ui.add_space(8.0);
            if btn(ui, "Delete Scene", BtnKind::Danger).clicked() {
                delete = true;
            }
        });
        if changed {
            self.touch();
        }
        if remove_image {
            self.project.scenes[idx].img = None;
            self.touch();
        }
        if delete {
            self.confirm_delete = Some(id.clone());
        }
        if pick_image {
            if let Some(p) = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg"]).pick_file() {
                self.set_image(&id, &p);
            }
        }
        // Drag a file onto the window to set the selected scene's frame.
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if let Some(p) = dropped.first() {
            self.set_image(&id, p);
        }
    }

    fn set_image(&mut self, id: &str, p: &std::path::Path) {
        match images::file_to_thumb_data_url(p) {
            Ok(u) => {
                if let Some(s) = self.project.scene_mut(id) {
                    s.img = Some(u);
                }
                self.touch();
            }
            Err(e) => self.say(e, true),
        }
    }

    fn mcp_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_mcp;
        egui::Window::new("Connect AI").open(&mut open).collapsible(false).resizable(false).default_width(460.0).show(ctx, |ui| {
            ui.label("Let an AI assistant read and edit this shot list. It sees the same project you have open, and your window updates as it works.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let done = install::claude_desktop_installed();
                if btn(ui, if done { "Reinstall in Claude Desktop" } else { "Add to Claude Desktop" }, BtnKind::Primary).clicked() {
                    self.mcp_msg.push(match install::install_claude_desktop() { Ok(m) => (false, m), Err(e) => (true, e) });
                }
                if done {
                    ui.label(RichText::new("installed").color(HOT));
                }
            });
            ui.horizontal(|ui| {
                let has = install::claude_code_available();
                ui.add_enabled_ui(has, |ui| {
                    if btn(ui, "Add to Claude Code", BtnKind::Normal).clicked() {
                        self.mcp_msg.push(match install::install_claude_code() { Ok(m) => (false, m), Err(e) => (true, e) });
                    }
                });
                if !has {
                    ui.label(RichText::new("`claude` not found on PATH").color(DIM).small());
                }
            });
            ui.add_space(8.0);
            ui.separator();
            ui.label(RichText::new("Other clients").strong());
            ui.label(RichText::new("Cursor, Windsurf, Cline, Zed and anything that takes a standard MCP config:").color(DIM));
            let snippet = install::config_snippet();
            ui.add(egui::TextEdit::multiline(&mut snippet.as_str()).font(egui::TextStyle::Monospace).desired_rows(5).desired_width(f32::INFINITY));
            if btn(ui, "Copy Config", BtnKind::Normal).clicked() {
                ui.ctx().copy_text(snippet);
                self.mcp_msg.push((false, "Config copied".into()));
            }
            ui.add_space(6.0);
            ui.label(RichText::new("ChatGPT").strong());
            ui.label(RichText::new("ChatGPT needs an HTTPS URL. Run the command below, expose that port with a tunnel (for example cloudflared or ngrok), then add the tunnel URL + /mcp as a connector in ChatGPT developer mode.").color(DIM));
            let cmd = format!("{} mcp --http 8765", install::exe_path().display());
            ui.add(egui::TextEdit::singleline(&mut cmd.as_str()).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
            if btn(ui, "Copy Command", BtnKind::Normal).clicked() {
                ui.ctx().copy_text(cmd);
                self.mcp_msg.push((false, "Command copied".into()));
            }
            ui.add_space(6.0);
            for (err, m) in self.mcp_msg.iter().rev().take(3) {
                ui.label(RichText::new(m).color(if *err { DANGER } else { DIM }));
            }
            ui.add_space(4.0);
            ui.label(RichText::new(format!("Project: {}", self.path.display())).color(DIM).small());
        });
        self.show_mcp = open;
    }
}

fn tex_for(cache: &mut HashMap<String, (u64, egui::TextureHandle)>, ctx: &egui::Context, s: &Scene) -> Option<egui::TextureId> {
    let url = s.img.as_ref()?;
    let sig = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        url.len().hash(&mut h);
        url.as_bytes().iter().rev().take(96).collect::<Vec<_>>().hash(&mut h);
        h.finish()
    };
    if let Some((k, t)) = cache.get(&s.id) {
        if *k == sig {
            return Some(t.id());
        }
    }
    let bytes = images::data_url_to_bytes(url)?;
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let t = ctx.load_texture(&s.id, egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), egui::TextureOptions::LINEAR);
    let id = t.id();
    cache.insert(s.id.clone(), (sig, t));
    Some(id)
}

fn field(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(4.0);
    ui.label(RichText::new(label).color(DIM).small());
    add(ui);
}

fn combo(ui: &mut egui::Ui, id: impl std::fmt::Debug + std::hash::Hash, val: &mut String, opts: &[&str], w: f32) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt(id).width(w).selected_text(if val.is_empty() { "None" } else { val.as_str() }).show_ui(ui, |ui| {
        for o in opts {
            changed |= ui.selectable_value(val, o.to_string(), if o.is_empty() { "None" } else { o }).changed();
        }
    });
    changed
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_external();
        ctx.request_repaint_after(Duration::from_millis(400));
        self.drive_shots(&ctx);

        let mut acts: Vec<Act> = vec![];
        egui::Panel::top("top").exact_size(40.0).frame(egui::Frame::new().fill(HEADER).inner_margin(egui::Margin::symmetric(14, 6))).show(ui, |ui| self.top_bar(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(APP_BG).inner_margin(GUTTER)).show(ui, |ui| {
            egui::Panel::right("inspector").default_size(320.0).min_size(260.0).resizable(true)
                .frame(egui::Frame::new().fill(PANEL).corner_radius(R).inner_margin(egui::Margin::same(12)).outer_margin(egui::Margin { left: GUTTER, ..Default::default() }))
                .show(ui, |ui| self.inspector(ui));
            egui::CentralPanel::default().frame(egui::Frame::new().fill(PANEL).corner_radius(R)).show(ui, |ui| {
                self.tab_strip(ui);
                self.stats_strip(ui);
                egui::Frame::new().fill(INSET).corner_radius(egui::CornerRadius { nw: 0, ne: 0, sw: R, se: R }).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    let bg = ui.interact(ui.max_rect(), egui::Id::new("canvas-bg"), egui::Sense::click());
                    bg.context_menu(|ui| {
                        if ui.button("New Scene").clicked() {
                            acts.push(Act::Add(None));
                            ui.close();
                        }
                        if ui.button("Export Shot List as CSV…").clicked() {
                            self.export_csv();
                            ui.close();
                        }
                    });
                    if self.project.scenes.is_empty() {
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.add_space(14.0);
                            ui.label(RichText::new("No scenes yet. Right-click, or use Add Scene.").color(FAINT));
                        });
                    }
                    match self.view {
                        View::Storyboard => self.storyboard(ui, &mut acts),
                        View::Kanban => self.kanban(ui, &mut acts),
                        View::Table => self.table(ui, &mut acts),
                    }
                });
            });
        });
        self.apply(acts);
        if let Some(txt) = self.copy_request.take() {
            ctx.copy_text(txt);
        }

        if self.show_mcp {
            self.mcp_window(&ctx);
        }

        if let Some(id) = self.confirm_delete.clone() {
            let title = self.project.scene(&id).map(|s| s.title.clone()).unwrap_or_default();
            egui::Window::new("Delete scene").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(&ctx, |ui| {
                ui.label(format!("Delete \"{title}\"? This cannot be undone."));
                ui.horizontal(|ui| {
                    if btn(ui, "Cancel", BtnKind::Normal).clicked() {
                        self.confirm_delete = None;
                    }
                    if btn(ui, "Delete", BtnKind::Danger).clicked() {
                        self.project.scenes.retain(|s| s.id != id);
                        if self.selected.as_deref() == Some(&id) {
                            self.selected = None;
                        }
                        self.confirm_delete = None;
                        self.touch();
                    }
                });
            });
        }

        if let Some((m, t, err)) = &self.toast {
            if t.elapsed() < Duration::from_secs(4) {
                egui::Area::new(egui::Id::new("toast")).anchor(egui::Align2::LEFT_BOTTOM, [12.0, -12.0]).show(&ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| ui.label(RichText::new(m).color(if *err { DANGER } else { TEXT })));
                });
            } else {
                self.toast = None;
            }
        }

        if let Some(t) = self.dirty_since {
            if t.elapsed() > Duration::from_millis(350) {
                self.save_now();
            }
        }
    }

    fn on_exit(&mut self) {
        self.save_now();
    }
}
