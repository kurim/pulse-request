use crate::install::{self, Options};
use eframe::egui::{self, Color32, RichText};
use std::sync::{Arc, Mutex};

const BG: Color32 = Color32::from_rgb(0x17, 0x12, 0x1F);
const PANEL: Color32 = Color32::from_rgb(0x30, 0x25, 0x38);
const ACCENT: Color32 = Color32::from_rgb(0x79, 0x64, 0x87);
const SOFT: Color32 = Color32::from_rgb(0xB0, 0x9B, 0xB8);
const TEXT: Color32 = Color32::from_rgb(0xE8, 0xDD, 0xEB);

#[derive(Default)]
struct Work {
    frac: f32,
    text: String,
    done: Option<Result<(), String>>,
}

struct App {
    uninstall: bool,
    started: bool,
    desktop: bool,
    launch: bool,
    purge: bool,
    old_version: Option<String>,
    work: Arc<Mutex<Work>>,
}

pub fn run(uninstall: bool) {
    // wgpu (DX12) first; some machines (e.g. ARM64 without GPU driver) only manage OpenGL or fail entirely.
    let mut errors = Vec::new();
    // the default hook would pop up the global error box before the fallback gets its turn
    std::panic::set_hook(Box::new(|_| {}));
    for renderer in [eframe::Renderer::Wgpu, eframe::Renderer::Glow] {
        let opts = eframe::NativeOptions {
            renderer,
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([480.0, 360.0])
                .with_resizable(false)
                .with_icon(
                    eframe::icon_data::from_png_bytes(include_bytes!(
                        "../../src-tauri/icons/128x128.png"
                    ))
                    .unwrap_or_default(),
                )
                .with_maximize_button(false)
                .with_title(if uninstall {
                    "PulseRequest deinstallieren"
                } else {
                    "PulseRequest einrichten"
                }),
            ..Default::default()
        };
        // a failing backend can panic instead of returning Err
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            eframe::run_native(
                "PulseRequest Setup",
                opts,
                Box::new(move |cc| {
                    let mut v = egui::Visuals::dark();
                    v.panel_fill = BG;
                    v.window_fill = BG;
                    v.override_text_color = Some(TEXT);
                    for w in [
                        &mut v.widgets.noninteractive,
                        &mut v.widgets.inactive,
                        &mut v.widgets.hovered,
                        &mut v.widgets.active,
                    ] {
                        w.fg_stroke.color = TEXT;
                    }
                    v.selection.bg_fill = ACCENT;
                    v.widgets.inactive.weak_bg_fill = PANEL;
                    v.widgets.hovered.weak_bg_fill = ACCENT;
                    v.widgets.active.weak_bg_fill = ACCENT;
                    cc.egui_ctx.set_visuals(v);
                    Ok(Box::new(App {
                        uninstall,
                        started: false,
                        desktop: true,
                        launch: true,
                        purge: false,
                        old_version: install::installed_version(),
                        work: Arc::default(),
                    }))
                }),
            )
        }));
        match r {
            Ok(Ok(())) => return,
            Ok(Err(e)) => errors.push(format!("{renderer:?}: {e}")),
            Err(p) => errors.push(format!("{renderer:?}: {}", panic_text(&p))),
        }
    }
    crate::fail(&format!(
        "Das Setup-Fenster konnte nicht geöffnet werden.\n\n{}\n\nSilent-Installation: PulseRequest-Setup.exe /S",
        errors.join("\n")
    ));
}

impl App {
    fn start(&mut self, ctx: &egui::Context) {
        self.started = true;
        let (work, ctx, uninstall) = (self.work.clone(), ctx.clone(), self.uninstall);
        let o = Options {
            desktop: self.desktop,
            launch: self.launch,
            purge: self.purge,
        };
        std::thread::spawn(move || {
            let w = work.clone();
            let c = ctx.clone();
            let progress = move |frac: f32, text: &str| {
                let mut g = w.lock().unwrap();
                g.frac = frac;
                g.text = text.to_string();
                c.request_repaint();
            };
            let r = if uninstall {
                install::uninstall(&o, &progress)
            } else {
                install::install(&o, &progress)
            };
            work.lock().unwrap().done = Some(r);
            ctx.request_repaint();
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let (frac, text, done) = {
            let g = self.work.lock().unwrap();
            (g.frac, g.text.clone(), g.done.clone())
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(28.0))
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("PulseRequest")
                        .size(30.0)
                        .strong()
                        .color(TEXT),
                );
                ui.label(RichText::new(format!("Version {}", install::VERSION)).color(SOFT));
                ui.add_space(18.0);
                match (&done, self.started) {
                    (None, false) => self.welcome(ui, ctx),
                    (None, true) => {
                        ui.label(if self.uninstall {
                            "Wird deinstalliert …"
                        } else {
                            "Wird installiert …"
                        });
                        ui.add_space(10.0);
                        ui.add(egui::ProgressBar::new(frac).fill(ACCENT).animate(true));
                        ui.label(RichText::new(text).color(SOFT));
                    }
                    (Some(Ok(())), _) => {
                        ui.label(
                            RichText::new(if self.uninstall {
                                "PulseRequest wurde entfernt."
                            } else {
                                "PulseRequest ist installiert."
                            })
                            .size(18.0),
                        );
                        self.footer(ui, ctx, "Schließen", false);
                    }
                    (Some(Err(e)), _) => {
                        // WebView2 warnings come back as Err after a complete install; the text says what is missing.
                        ui.label(RichText::new("Es gab ein Problem:").size(18.0));
                        ui.add_space(6.0);
                        ui.label(RichText::new(e).color(SOFT));
                        self.footer(ui, ctx, "Schließen", false);
                    }
                }
            });
    }
}

impl App {
    fn welcome(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.uninstall {
            ui.label(RichText::new("PulseRequest wird von diesem Computer entfernt. Deine Collections bleiben erhalten, wenn du die Daten nicht mitlöschst.").color(TEXT));
            ui.add_space(12.0);
            ui.checkbox(
                &mut self.purge,
                RichText::new("Einstellungen und Daten ebenfalls löschen").color(TEXT),
            );
        } else {
            let msg = match &self.old_version {
                Some(v) => format!(
                    "Aktualisiert die vorhandene Version {v}. Deine Daten bleiben erhalten."
                ),
                None => "Installiert PulseRequest nur für dich, ohne Administratorrechte.".into(),
            };
            ui.label(RichText::new(msg).color(TEXT));
            ui.label(
                RichText::new(install::install_dir().display().to_string())
                    .color(SOFT)
                    .small(),
            );
            ui.add_space(12.0);
            ui.checkbox(
                &mut self.desktop,
                RichText::new("Verknüpfung auf dem Desktop").color(TEXT),
            );
            ui.checkbox(
                &mut self.launch,
                RichText::new("PulseRequest danach starten").color(TEXT),
            );
        }
        self.footer(
            ui,
            ctx,
            if self.uninstall {
                "Deinstallieren"
            } else if self.old_version.is_some() {
                "Aktualisieren"
            } else {
                "Installieren"
            },
            true,
        );
    }

    fn footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, label: &str, start: bool) {
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Max), |ui| {
            if ui
                .add_sized(
                    [140.0, 34.0],
                    egui::Button::new(RichText::new(label).strong()).fill(ACCENT),
                )
                .clicked()
            {
                if start {
                    self.start(ctx)
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close)
                }
            }
        });
    }
}

fn panic_text(p: &Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_else(|| "unbekannter Fehler".into())
}
