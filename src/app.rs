//! The main window.

use std::collections::{BTreeSet, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Area, Color32, ComboBox, Context, Frame, Id, Label, Layout, Margin, Modal,
    Order, Pos2, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit,
    TextureHandle, TextureOptions, Ui, Vec2, vec2,
};

use crate::config::{self, Config, entry, get_str, get_string_list};
use crate::display::{self, DisplayMode};
use crate::gpu::{self, GpuVendor};
use crate::hotkey::{self, DEFAULT_HOTKEY, HOTKEY_OPTIONS, HotkeyToggle};
use crate::resolution::{
    MAX_CUSTOM_RES, QUICK_LIST, Resolution, is_preset_key, label_for_key, parse_key,
    parse_resolution,
};
use crate::theme::{self, Palette, glyph, mix};
use crate::update::{self, UpdateCheck};
use crate::{APP_NAME, REPO_URL, VERSION, new_issue_url, releases_url, win};

const FAQ: [(&str, &str); 4] = [
    (
        "Why does it say \"Resolution not found\"?",
        "Windows can only switch to resolutions your GPU driver has registered, so the app \
         checks that list first. When a resolution is missing, the popup has a button for \
         your graphics software (NVIDIA Control Panel, AMD Software or Intel Graphics \
         Software, depending on the GPU in your PC). Add the resolution there as a custom \
         resolution:\n\n\
         NVIDIA: Display > Change Resolution > Customize > Create Custom Resolution\n\
         AMD: Display > Custom Resolutions > Create New\n\
         Intel: Display > General > Resolution > + (create custom profile)",
    ),
    (
        "Nothing happens when I click a button",
        "Try running the app as administrator.",
    ),
    (
        "The screen looks wrong after switching",
        "Check that Valorant's aspect ratio method is Fill, and wait until you're fully loaded \
         into the match before you switch to a stretched resolution. Switching too early gives \
         you black bars. You have to do this every match, because loading into a new game \
         resets your resolution. With a hotkey it's one keypress.",
    ),
    (
        "What does the hotkey do?",
        "After you press Start hotkey, the key you picked switches your display between the \
         native and stretched resolutions. Press it once you've loaded into the match to go \
         stretched, and again after the match to go back.",
    ),
];

const SETUP_STEPS: [&str; 3] = [
    "If you have more than one monitor, disable every monitor listed in Device Manager › Monitors.",
    "In Valorant's video settings, set the aspect ratio method to Fill.",
    "Stay on your native resolution in agent select and switch once you've loaded in.",
];

const POLL_INTERVAL: Duration = Duration::from_millis(1500);
const TOAST_TIME: Duration = Duration::from_millis(3800);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tab {
    Resolutions,
    Hotkey,
    Help,
    About,
}

const TABS: [(Tab, &str); 4] = [
    (Tab::Resolutions, "Resolutions"),
    (Tab::Hotkey, "Hotkey"),
    (Tab::Help, "Help"),
    (Tab::About, "About"),
];

/// Results sent back from background threads.
enum Event {
    Status(String),
    Gpus(BTreeSet<GpuVendor>),
    Update(UpdateCheck),
}

struct Toast {
    text: String,
    ok: bool,
    shown_at: Instant,
}

pub struct ResolutionChangerApp {
    ctx: Context,
    dark: bool,
    logo: TextureHandle,
    tab: Tab,

    supported: HashSet<Resolution>,
    current: Option<DisplayMode>,
    last_poll: Instant,

    customs: Vec<String>,
    custom_input: String,

    hotkey_key: String,
    native: String,
    stretched: String,
    native_options: Vec<String>,
    stretched_options: Vec<String>,
    hotkey: Option<HotkeyToggle>,

    tx: Sender<Event>,
    rx: Receiver<Event>,
    gpus: Option<BTreeSet<GpuVendor>>,
    missing: Option<Resolution>,
    toast: Option<Toast>,
    update_result: Option<UpdateCheck>,
    checking_update: bool,
}

impl ResolutionChangerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        let cfg = config::load_config();
        let dark = get_str(&cfg, "theme") != Some("light");
        theme::install_fonts(&ctx);
        theme::apply(&ctx, dark);

        let logo = ctx.load_texture(
            "logo",
            egui::ColorImage::from_rgba_unmultiplied([96, 96], &crate::icon::render(96)),
            TextureOptions::LINEAR,
        );
        let (tx, rx) = mpsc::channel();

        let mut app = Self {
            ctx,
            dark,
            logo,
            tab: Tab::Resolutions,
            supported: display::supported_resolutions(),
            current: display::current_mode(),
            last_poll: Instant::now(),
            customs: get_string_list(&cfg, "custom_resolutions"),
            custom_input: String::new(),
            hotkey_key: String::new(),
            native: String::new(),
            stretched: String::new(),
            native_options: Vec::new(),
            stretched_options: Vec::new(),
            hotkey: None,
            tx,
            rx,
            gpus: None,
            missing: None,
            toast: None,
            update_result: None,
            checking_update: false,
        };
        app.update_dropdowns();
        app.load_hotkey_settings(&cfg);
        // PowerShell takes a second or two, so find the GPU before anyone needs it.
        app.in_background(|| Event::Gpus(gpu::detect_gpu_vendors()));
        app
    }

    fn palette(&self) -> Palette {
        Palette::get(self.dark)
    }

    fn in_background(&self, work: impl FnOnce() -> Event + Send + 'static) {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
    }

    fn hotkey_running(&self) -> bool {
        self.hotkey.as_ref().is_some_and(HotkeyToggle::is_listening)
    }

    fn update_dropdowns(&mut self) {
        let mut all: Vec<String> = QUICK_LIST.iter().map(|r| r.key()).collect();
        for key in &self.customs {
            if !all.contains(key) {
                all.push(key.clone());
            }
        }
        self.native_options = all.clone();
        if let Some(native) = display::current_resolution()
            && !all.contains(&native.key())
        {
            self.native_options.insert(0, native.key());
        }
        self.stretched_options = all;
    }

    fn load_hotkey_settings(&mut self, cfg: &Config) {
        let key = get_str(cfg, "hotkey").unwrap_or(DEFAULT_HOTKEY);
        self.hotkey_key = if hotkey::is_known_key(key) {
            key
        } else {
            DEFAULT_HOTKEY
        }
        .into();

        let detected = display::current_resolution().unwrap_or(QUICK_LIST[0]).key();
        self.native = match get_str(cfg, "native_res") {
            Some(saved) if self.native_options.iter().any(|o| o == saved) => saved.into(),
            _ => detected,
        };
        self.stretched = match get_str(cfg, "stretched_res").unwrap_or("1568x1080") {
            saved if self.stretched_options.iter().any(|o| o == saved) => saved.into(),
            _ => QUICK_LIST[0].key(),
        };
    }

    fn refresh_current(&mut self) {
        if let Some(mode) = display::current_mode() {
            self.current = Some(mode);
        }
        self.last_poll = Instant::now();
    }

    fn show_toast(&mut self, text: impl Into<String>, ok: bool) {
        self.toast = Some(Toast {
            text: text.into(),
            ok,
            shown_at: Instant::now(),
        });
    }

    fn handle_events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Status(message) => {
                    let lower = message.to_lowercase();
                    let ok = !lower.starts_with("could not") && !lower.starts_with("error");
                    self.show_toast(message, ok);
                    self.refresh_current();
                }
                Event::Gpus(gpus) => self.gpus = Some(gpus),
                Event::Update(result) => {
                    self.update_result = Some(result);
                    self.checking_update = false;
                }
            }
        }
    }

    fn apply_resolution(&mut self, res: Resolution) {
        // The driver's list can change while the app is open (say the user just
        // added a custom resolution), so look again before calling it missing.
        if !self.supported.contains(&res) {
            self.supported = display::supported_resolutions();
        }
        if !self.supported.contains(&res) {
            self.missing = Some(res);
            return;
        }
        let outcome = display::set_resolution(res);
        self.show_toast(outcome.message, outcome.ok);
        self.refresh_current();
    }

    fn apply_custom(&mut self) {
        let Some(res) = parse_resolution(&self.custom_input) else {
            self.show_toast("Format like 1440x1080", false);
            return;
        };

        let key = res.key();
        if !is_preset_key(&key) {
            let mut customs = get_string_list(&config::load_config(), "custom_resolutions");
            customs.retain(|c| *c != key);
            customs.push(key);
            if customs.len() > MAX_CUSTOM_RES {
                customs.drain(..customs.len() - MAX_CUSTOM_RES);
            }
            config::update_config(entry("custom_resolutions", customs.clone()));
            self.customs = customs;
            self.update_dropdowns();
        }

        self.custom_input.clear();
        self.apply_resolution(res);
    }

    fn remove_custom(&mut self, key: &str) {
        let mut customs = get_string_list(&config::load_config(), "custom_resolutions");
        customs.retain(|c| c != key);
        config::update_config(entry("custom_resolutions", customs.clone()));
        self.customs = customs;
        self.update_dropdowns();
        self.show_toast(format!("Removed {key} from custom list"), true);
    }

    fn toggle_theme(&mut self) {
        self.dark = !self.dark;
        config::update_config(entry("theme", if self.dark { "dark" } else { "light" }));
        theme::apply(&self.ctx, self.dark);
    }

    fn toggle_hotkey(&mut self) {
        if let Some(hotkey) = self.hotkey.as_mut()
            && hotkey.is_listening()
        {
            hotkey.stop();
            self.show_toast("Hotkey stopped", true);
            return;
        }

        let (Some(native), Some(stretched)) = (
            parse_resolution(&self.native),
            parse_resolution(&self.stretched),
        ) else {
            self.show_toast("Native/Stretched must look like 1920x1080", false);
            return;
        };

        let mut settings = entry("hotkey", self.hotkey_key.clone());
        settings.extend(entry("native_res", self.native.clone()));
        settings.extend(entry("stretched_res", self.stretched.clone()));
        config::update_config(settings);

        // If the key can't be registered, the hotkey thread sends the reason
        // as a status message.
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        self.hotkey = Some(HotkeyToggle::start(
            &self.hotkey_key,
            native,
            stretched,
            move |message| {
                let _ = tx.send(Event::Status(message));
                ctx.request_repaint();
            },
        ));
    }

    fn check_for_updates(&mut self) {
        if !self.checking_update {
            self.checking_update = true;
            self.in_background(|| Event::Update(update::check_for_update()));
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        let p = self.palette();
        ui.horizontal(|ui| {
            logo(ui, &self.logo, 44.0);
            ui.vertical(|ui| {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(APP_NAME)
                        .font(theme::strong(18.0))
                        .color(p.text),
                );
                ui.add_space(-6.0);
                ui.label(
                    RichText::new("Display resolution switcher for Windows")
                        .font(theme::body(13.0))
                        .color(p.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (icon, tip) = if self.dark {
                    (glyph::SUN, "Light theme")
                } else {
                    (glyph::MOON, "Dark theme")
                };
                if icon_button(ui, &p, icon, tip).clicked() {
                    self.toggle_theme();
                }
            });
        });
    }

    fn status_bar(&self, ui: &mut Ui) {
        let p = self.palette();
        card(ui, &p, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Current display")
                            .font(theme::body(12.0))
                            .color(p.muted),
                    );
                    ui.add_space(-4.0);
                    ui.horizontal(|ui| match self.current {
                        Some(mode) => {
                            ui.label(
                                RichText::new(mode.resolution.label())
                                    .font(theme::strong(20.0))
                                    .color(p.text),
                            );
                            let mut details = mode.resolution.aspect_label();
                            if mode.refresh_hz > 1 {
                                details = format!("{} Hz  ·  {details}", mode.refresh_hz);
                            }
                            ui.label(
                                RichText::new(details)
                                    .font(theme::body(13.0))
                                    .color(p.muted),
                            );
                        }
                        None => {
                            ui.label(RichText::new("Detecting…").font(theme::strong(20.0)));
                        }
                    });
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (text, color) = if self.hotkey_running() {
                        (format!("{} hotkey on", self.hotkey_key), p.success)
                    } else {
                        ("Hotkey off".to_string(), p.muted)
                    };
                    // Right to left, so the text goes in before its dot.
                    ui.label(RichText::new(text).font(theme::body(13.0)).color(p.text));
                    dot(ui, color);
                });
            });
        });
    }

    fn tab_bar(&mut self, ui: &mut Ui) {
        let p = self.palette();
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
        let painter = ui.painter().clone();
        painter.rect(
            rect,
            10,
            p.surface_2,
            Stroke::new(1.0, p.border),
            StrokeKind::Inside,
        );

        let inner = rect.shrink(4.0);
        let width = inner.width() / TABS.len() as f32;
        let cell = |i: f32| {
            Rect::from_min_size(
                inner.min + vec2(i * width, 0.0),
                vec2(width, inner.height()),
            )
        };

        let index = TABS.iter().position(|(t, _)| *t == self.tab).unwrap_or(0);
        let x = ui
            .ctx()
            .animate_value_with_time(Id::unique("tab-indicator"), index as f32, 0.2);
        painter.rect(
            cell(x),
            6,
            p.surface,
            Stroke::new(1.0, p.border_strong),
            StrokeKind::Inside,
        );

        for (i, (tab, title)) in TABS.into_iter().enumerate() {
            let rect = cell(i as f32);
            let response = ui
                .interact(rect, Id::unique(("tab", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let color = if tab == self.tab || response.hovered() {
                p.text
            } else {
                p.muted
            };
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                title,
                theme::strong(13.0),
                color,
            );
            if response.clicked() {
                self.tab = tab;
            }
        }
    }

    fn resolutions_page(&mut self, ui: &mut Ui) {
        let p = self.palette();
        let current = self.current.map(|m| m.resolution);

        section(
            ui,
            &p,
            "Presets",
            Some("Common native and stretched resolutions"),
        );
        for (i, response) in chip_grid(ui, &p, &QUICK_LIST, current)
            .into_iter()
            .enumerate()
        {
            if response.clicked() {
                self.apply_resolution(QUICK_LIST[i]);
            }
        }

        ui.add_space(16.0);
        section(
            ui,
            &p,
            "Custom",
            Some("Any resolution your GPU driver knows about"),
        );
        let mut submit = false;
        ui.horizontal(|ui| {
            let input = TextEdit::singleline(&mut self.custom_input)
                .hint_text("e.g. 1440x1080")
                .desired_width(ui.available_width() - 104.0)
                .margin(Margin::symmetric(12, 9))
                .font(theme::body(14.0))
                .show(ui);
            submit = input.response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if button(ui, &p, None, "Apply", Kind::Primary, vec2(96.0, 36.0)).clicked() {
                submit = true;
            }
        });
        if submit {
            self.apply_custom();
        }

        let saved: Vec<(String, Resolution)> = self
            .customs
            .iter()
            .filter_map(|key| Some((key.clone(), parse_key(key)?)))
            .collect();
        if saved.is_empty() {
            return;
        }
        ui.add_space(4.0);
        let resolutions: Vec<Resolution> = saved.iter().map(|(_, res)| *res).collect();
        for (i, response) in chip_grid(ui, &p, &resolutions, current)
            .into_iter()
            .enumerate()
        {
            if response.clicked() {
                self.apply_resolution(resolutions[i]);
            } else if response.secondary_clicked() {
                self.remove_custom(&saved[i].0);
            }
        }
        ui.label(
            RichText::new("Right-click a saved resolution to remove it")
                .font(theme::body(12.0))
                .color(p.muted),
        );
    }

    fn hotkey_page(&mut self, ui: &mut Ui) {
        let p = self.palette();
        let running = self.hotkey_running();

        section(
            ui,
            &p,
            "Toggle hotkey",
            Some("Switch between two resolutions with one key, even in game"),
        );
        card(ui, &p, |ui| {
            ui.add_enabled_ui(!running, |ui| {
                form_row(ui, &p, "Toggle key", "Works in any window", |ui| {
                    ComboBox::from_id_salt("hotkey-key")
                        .selected_text(self.hotkey_key.as_str())
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            for (name, _) in HOTKEY_OPTIONS {
                                ui.selectable_value(&mut self.hotkey_key, name.to_string(), name);
                            }
                        });
                });
                ui.separator();
                form_row(ui, &p, "Native", "Your normal resolution", |ui| {
                    editable_combo(ui, "native", &mut self.native, &self.native_options);
                });
                form_row(ui, &p, "Stretched", "Used in game", |ui| {
                    editable_combo(
                        ui,
                        "stretched",
                        &mut self.stretched,
                        &self.stretched_options,
                    );
                });
            });
        });

        ui.add_space(4.0);
        let (label, kind) = if running {
            ("Stop hotkey", Kind::Secondary)
        } else {
            ("Start hotkey", Kind::Primary)
        };
        let width = ui.available_width();
        if button(
            ui,
            &p,
            Some(glyph::KEYBOARD),
            label,
            kind,
            vec2(width, 40.0),
        )
        .clicked()
        {
            self.toggle_hotkey();
        }

        ui.horizontal(|ui| {
            if running {
                dot(ui, p.success);
                let text = format!("Listening  ·  press {} to toggle", self.hotkey_key);
                ui.label(RichText::new(text).font(theme::body(13.0)).color(p.text));
            } else {
                dot(ui, p.muted);
                ui.label(
                    RichText::new("Hotkey is off")
                        .font(theme::body(13.0))
                        .color(p.muted),
                );
            }
        });

        ui.add_space(8.0);
        Frame::new()
            .fill(p.accent_soft)
            .corner_radius(8)
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    ui.label(
                        RichText::new(glyph::INFO)
                            .font(theme::icon(14.0))
                            .color(p.accent),
                    );
                    wrapped(
                        ui,
                        RichText::new(
                            "Press the key once you've loaded into the match to go stretched, \
                             then again after the match to go back to native.",
                        )
                        .font(theme::body(13.0))
                        .color(p.text),
                    );
                });
            });
    }

    fn help_page(&self, ui: &mut Ui) {
        let p = self.palette();
        section(ui, &p, "Valorant setup", None);
        card(ui, &p, |ui| {
            for (i, step) in SETUP_STEPS.iter().enumerate() {
                ui.horizontal_top(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                    ui.painter()
                        .circle_filled(rect.center(), 10.0, p.accent_soft);
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        (i + 1).to_string(),
                        theme::strong(12.0),
                        p.accent,
                    );
                    wrapped(
                        ui,
                        RichText::new(*step).font(theme::body(13.0)).color(p.text),
                    );
                });
            }
        });

        ui.add_space(16.0);
        section(ui, &p, "Common questions", None);
        for (i, (question, answer)) in FAQ.iter().enumerate() {
            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(8)
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| faq_item(ui, &p, i, question, answer));
        }
    }

    fn about_page(&mut self, ui: &mut Ui) {
        let p = self.palette();
        card(ui, &p, |ui| {
            ui.horizontal(|ui| {
                logo(ui, &self.logo, 56.0);
                ui.vertical(|ui| {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(APP_NAME)
                            .font(theme::strong(17.0))
                            .color(p.text),
                    );
                    ui.add_space(-6.0);
                    ui.label(
                        RichText::new(format!("Version {VERSION}  ·  MIT License"))
                            .font(theme::body(13.0))
                            .color(p.muted),
                    );
                });
            });
            wrapped(
                ui,
                RichText::new(
                    "Switches your screen resolution with one click or one key. It's made for \
                     stretched resolutions in Valorant, but works with any game or app.",
                )
                .font(theme::body(13.0))
                .color(p.text),
            );
        });

        ui.add_space(16.0);
        section(ui, &p, "Project", None);
        let half = vec2((ui.available_width() - 8.0) / 2.0, 36.0);
        ui.horizontal(|ui| {
            if button(
                ui,
                &p,
                Some(glyph::OPEN),
                "View on GitHub",
                Kind::Secondary,
                half,
            )
            .clicked()
            {
                win::open_url(REPO_URL);
            }
            if button(
                ui,
                &p,
                Some(glyph::BUG),
                "Report an issue",
                Kind::Secondary,
                half,
            )
            .clicked()
            {
                win::open_url(&new_issue_url());
            }
        });
        ui.horizontal(|ui| {
            let label = if self.checking_update {
                "Checking…"
            } else {
                "Check for updates"
            };
            if button(ui, &p, Some(glyph::REFRESH), label, Kind::Secondary, half).clicked() {
                self.check_for_updates();
            }
            if button(
                ui,
                &p,
                Some(glyph::FOLDER),
                "Open data folder",
                Kind::Secondary,
                half,
            )
            .clicked()
            {
                win::shell_open(&config::app_dir().to_string_lossy());
            }
        });

        if let Some(result) = &self.update_result {
            ui.horizontal(|ui| match result {
                UpdateCheck::Available(release) => {
                    dot(ui, p.accent);
                    let text = format!("{} is available", release.tag_name);
                    ui.label(RichText::new(text).font(theme::body(13.0)));
                    if link(ui, &p, "Download").clicked() {
                        win::open_url(&release.html_url);
                    }
                }
                UpdateCheck::UpToDate { latest } => {
                    dot(ui, p.success);
                    let text = format!("You have the latest version ({latest})");
                    ui.label(RichText::new(text).font(theme::body(13.0)));
                }
                UpdateCheck::Failed(message) => {
                    dot(ui, p.error);
                    ui.label(RichText::new(message).font(theme::body(13.0)));
                    if link(ui, &p, "Releases").clicked() {
                        win::open_url(&releases_url());
                    }
                }
            });
        }

        ui.add_space(16.0);
        section(ui, &p, "Credits", None);
        wrapped(
            ui,
            RichText::new(
                "Made by Moath. Based on QuickRes by lxzy (MIT). Not affiliated with or \
                 endorsed by Riot Games. Valorant is a trademark of Riot Games, Inc.",
            )
            .font(theme::body(12.0))
            .color(p.muted),
        );
    }

    fn footer(&self, ui: &mut Ui) {
        let p = self.palette();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("v{VERSION}  ·  MIT License"))
                    .font(theme::body(12.0))
                    .color(p.muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if link(ui, &p, "Report an issue").clicked() {
                    win::open_url(&new_issue_url());
                }
                if link(ui, &p, "GitHub").clicked() {
                    win::open_url(REPO_URL);
                }
            });
        });
    }

    fn missing_resolution_dialog(&mut self, ctx: &Context) {
        let Some(res) = self.missing else {
            return;
        };
        let p = self.palette();
        // Until detection finishes (or if it finds nothing), offer all three.
        let vendors: Vec<GpuVendor> = match &self.gpus {
            Some(found) if !found.is_empty() => found.iter().copied().collect(),
            _ => GpuVendor::ALL.to_vec(),
        };
        let mut close = false;

        let modal = Modal::new(Id::unique("missing-resolution"))
            .backdrop_color(Color32::from_black_alpha(140))
            .frame(
                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(12)
                    .inner_margin(Margin::same(20)),
            )
            .show(ctx, |ui| {
                ui.set_width(340.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(glyph::WARNING)
                            .font(theme::icon(16.0))
                            .color(p.error),
                    );
                    ui.label(RichText::new("Resolution not found").font(theme::strong(16.0)));
                });
                wrapped(
                    ui,
                    RichText::new(format!(
                        "Your GPU driver doesn't list {}. Open your graphics software to add it \
                         as a custom resolution?",
                        res.label()
                    ))
                    .font(theme::body(13.0))
                    .color(p.muted),
                );
                let size = vec2(ui.available_width(), 36.0);
                for vendor in vendors {
                    let response =
                        button(ui, &p, None, vendor.software_name(), Kind::Secondary, size)
                            .on_hover_text(vendor.custom_resolution_path());
                    if response.clicked() {
                        std::thread::spawn(move || vendor.open_software());
                        close = true;
                    }
                }
                if button(ui, &p, None, "Cancel", Kind::Ghost, vec2(size.x, 32.0)).clicked() {
                    close = true;
                }
            });

        if close || modal.should_close() {
            self.missing = None;
        }
    }

    fn toast(&self, ctx: &Context) {
        let Some(toast) = &self.toast else {
            return;
        };
        let p = self.palette();
        let elapsed = toast.shown_at.elapsed();
        let visible = elapsed < TOAST_TIME;
        if visible {
            ctx.request_repaint_after(TOAST_TIME - elapsed);
        }
        let t = ctx.animate_bool_with_time_and_easing(
            Id::unique("toast"),
            visible,
            0.25,
            egui::emath::easing::cubic_out,
        );
        if t == 0.0 {
            return;
        }

        let width = (ctx.content_rect().width() - 40.0).min(440.0);
        Area::new(Id::unique("toast-area"))
            .order(Order::Foreground)
            .interactable(false)
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -48.0 + (1.0 - t) * 12.0))
            .show(ctx, |ui| {
                ui.multiply_opacity(t);
                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0, p.border_strong))
                    .corner_radius(12)
                    .inner_margin(Margin::symmetric(16, 12))
                    .shadow(egui::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(if self.dark { 120 } else { 40 }),
                    })
                    .show(ui, |ui| {
                        ui.set_width(width - 32.0);
                        ui.horizontal(|ui| {
                            dot(ui, if toast.ok { p.success } else { p.error });
                            wrapped(
                                ui,
                                RichText::new(&toast.text)
                                    .font(theme::body(13.0))
                                    .color(p.text),
                            );
                        });
                    });
            });
    }
}

impl eframe::App for ResolutionChangerApp {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.handle_events();
        if self.last_poll.elapsed() >= POLL_INTERVAL {
            self.refresh_current();
        }
        ctx.request_repaint_after(POLL_INTERVAL.saturating_sub(self.last_poll.elapsed()));
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = self.palette();

        egui::Panel::top("header")
            .show_separator_line(false)
            .frame(Frame::new().fill(p.bg).inner_margin(Margin {
                left: 20,
                right: 20,
                top: 16,
                bottom: 8,
            }))
            .show(ui, |ui| {
                self.header(ui);
                ui.add_space(8.0);
                self.status_bar(ui);
                ui.add_space(8.0);
                self.tab_bar(ui);
            });

        egui::Panel::bottom("footer")
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(p.bg)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::symmetric(20, 8)),
            )
            .show(ui, |ui| self.footer(ui));

        egui::CentralPanel::no_frame()
            .frame(Frame::new().fill(p.bg).inner_margin(Margin {
                left: 20,
                right: 20,
                top: 8,
                bottom: 0,
            }))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt(self.tab)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        match self.tab {
                            Tab::Resolutions => self.resolutions_page(ui),
                            Tab::Hotkey => self.hotkey_page(ui),
                            Tab::Help => self.help_page(ui),
                            Tab::About => self.about_page(ui),
                        }
                        // Room for the toast so it never covers the last row.
                        ui.add_space(64.0);
                    });
            });

        self.missing_resolution_dialog(&ctx);
        self.toast(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Don't leave the user stuck on the stretched resolution.
        if let Some(hotkey) = self.hotkey.as_mut() {
            if hotkey.is_stretched() {
                display::set_resolution(hotkey.native());
            }
            hotkey.stop();
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Primary,
    Secondary,
    Ghost,
}

fn card<R>(ui: &mut Ui, p: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(12)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn section(ui: &mut Ui, p: &Palette, title: &str, caption: Option<&str>) {
    ui.label(RichText::new(title).font(theme::strong(14.0)).color(p.text));
    if let Some(caption) = caption {
        ui.add_space(-6.0);
        ui.label(
            RichText::new(caption)
                .font(theme::body(12.0))
                .color(p.muted),
        );
    }
}

fn wrapped(ui: &mut Ui, text: RichText) {
    ui.add(Label::new(text).wrap());
}

fn logo(ui: &mut Ui, texture: &TextureHandle, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui.painter().image(texture.id(), rect, uv, Color32::WHITE);
}

fn dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0, 16.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

fn button(
    ui: &mut Ui,
    p: &Palette,
    icon: Option<&str>,
    label: &str,
    kind: Kind,
    size: Vec2,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let hovered = ui.is_enabled() && response.hovered();
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), hovered, 0.12);

    let (fill, fill_hover, border, text) = match kind {
        Kind::Primary => (p.accent, p.accent_hover, Color32::TRANSPARENT, p.on_accent),
        Kind::Secondary => (p.surface_2, p.hover, p.border, p.text),
        Kind::Ghost => (
            Color32::TRANSPARENT,
            p.surface_2,
            Color32::TRANSPARENT,
            mix(p.muted, p.text, hover),
        ),
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        8,
        mix(fill, fill_hover, hover),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );

    // Center the icon and label together as one line.
    let label = painter.layout_no_wrap(label.to_string(), theme::strong(13.0), text);
    let icon = icon.map(|g| painter.layout_no_wrap(g.to_string(), theme::icon(13.0), text));
    let gap = 8.0;
    let total = label.size().x + icon.as_ref().map_or(0.0, |i| i.size().x + gap);
    let mut x = rect.center().x - total / 2.0;
    if let Some(icon) = icon {
        let width = icon.size().x;
        painter.galley(
            Pos2::new(x, rect.center().y - icon.size().y / 2.0),
            icon,
            text,
        );
        x += width + gap;
    }
    painter.galley(
        Pos2::new(x, rect.center().y - label.size().y / 2.0),
        label,
        text,
    );

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn icon_button(ui: &mut Ui, p: &Palette, icon: &str, tooltip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
    let painter = ui.painter();
    painter.rect(
        rect,
        8,
        mix(p.surface, p.hover, hover),
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        theme::icon(14.0),
        p.text,
    );
    response
        .on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn link(ui: &mut Ui, p: &Palette, label: &str) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), theme::body(12.0), p.muted);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::click());
    let color = if response.hovered() { p.text } else { p.muted };
    ui.painter().galley(rect.min, galley, color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn chip(ui: &mut Ui, p: &Palette, res: Resolution, selected: bool, width: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 48.0), Sense::click());
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
    let sel = ui
        .ctx()
        .animate_bool_with_time(response.id.with("selected"), selected, 0.2);

    let fill = mix(mix(p.surface_2, p.hover, hover), p.accent_soft, sel);
    let border = mix(mix(p.border, p.border_strong, hover), p.accent, sel);
    let painter = ui.painter();
    painter.rect(rect, 8, fill, Stroke::new(1.0, border), StrokeKind::Inside);
    painter.text(
        rect.center() - vec2(0.0, 7.0),
        Align2::CENTER_CENTER,
        res.label(),
        theme::strong(14.0),
        p.text,
    );
    painter.text(
        rect.center() + vec2(0.0, 11.0),
        Align2::CENTER_CENTER,
        res.aspect_label(),
        theme::body(11.0),
        p.muted,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Lays resolutions out three to a row. Returns one response per resolution.
fn chip_grid(
    ui: &mut Ui,
    p: &Palette,
    items: &[Resolution],
    current: Option<Resolution>,
) -> Vec<Response> {
    let gap = 8.0;
    let width = ((ui.available_width() - gap * 2.0) / 3.0).floor();
    let mut responses = Vec::new();
    for row in items.chunks(3) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &res in row {
                responses.push(chip(ui, p, res, current == Some(res), width));
            }
        });
    }
    responses
}

fn form_row(ui: &mut Ui, p: &Palette, label: &str, hint: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(vec2(128.0, 36.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(128.0);
            ui.label(RichText::new(label).font(theme::strong(13.0)).color(p.text));
            ui.add_space(-6.0);
            ui.label(RichText::new(hint).font(theme::body(12.0)).color(p.muted));
        });
        ui.vertical(add);
    });
}

/// A text box with a dropdown of suggestions next to it. Any typed value works too.
fn editable_combo(ui: &mut Ui, id: &str, text: &mut String, options: &[String]) {
    ui.horizontal(|ui| {
        TextEdit::singleline(text)
            .id_salt(id)
            .desired_width(ui.available_width() - 44.0)
            .margin(Margin::symmetric(12, 9))
            .font(theme::body(14.0))
            .show(ui);
        ui.menu_button(
            RichText::new(glyph::CHEVRON_DOWN).font(theme::icon(12.0)),
            |ui| {
                ui.set_min_width(180.0);
                ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for option in options {
                        if ui
                            .selectable_label(option == text, label_for_key(option))
                            .clicked()
                        {
                            text.clone_from(option);
                            ui.close();
                        }
                    }
                });
            },
        );
    });
}

fn faq_item(ui: &mut Ui, p: &Palette, index: usize, question: &str, answer: &str) {
    ui.set_width(ui.available_width());
    let id = Id::unique(("faq", index));
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);

    let header = ui.horizontal(|ui| {
        wrapped(
            ui,
            RichText::new(question)
                .font(theme::strong(13.0))
                .color(p.text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let sign = if state.is_open() { "−" } else { "+" };
            ui.label(RichText::new(sign).font(theme::strong(16.0)).color(p.muted));
        });
    });
    let click = ui
        .interact(header.response.rect, id.with("click"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if click.clicked() {
        state.toggle(ui);
    }
    state.show_body_unindented(ui, |ui| {
        wrapped(
            ui,
            RichText::new(answer).font(theme::body(13.0)).color(p.muted),
        );
    });
    state.store(ui.ctx());
}
