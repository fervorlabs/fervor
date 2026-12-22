//! The Play page's card after a game that did not close normally.

use crate::crash::{self, Crash, End};
use crate::look::{self, TEXT, WARN, WEAK};
use crate::{App, TABS, Tab, launch};
use eframe::egui::{self, RichText};
use std::fs;
use std::path::Path;

fn page_name(tab: Tab) -> &'static str {
    TABS.iter()
        .find(|(t, _)| *t == tab)
        .map_or("page", |(_, name)| name)
}

/// The last run's log (the engine's error lines are at its end).
fn log_text(root: &Path) -> String {
    fs::read(root.join("logs").join("play.log"))
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

impl App {
    /// What the last run's end was, if it was a crash.
    pub fn explain_end(&self, end: End) -> Option<Crash> {
        let mods: Vec<String> = self.mods.iter().map(|m| m.name.clone()).collect();
        crash::explain(end, &log_text(&self.root), &mods)
    }

    /// Notes how the game ended: a crash is kept for the Play page.
    pub fn game_ended(&mut self, end: End) {
        self.crash = self.explain_end(end);
        self.note = match &self.crash {
            Some(crash) => match crash::remember(&self.root, end) {
                Ok(()) => format!("{}: see the Play tab.", crash.title),
                Err(e) => format!("{} (not noted in the logs folder: {e})", crash.title),
            },
            None => "The game closed.".to_owned(),
        };
    }

    pub fn crash_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(crash) = self.crash.clone() else {
            return;
        };
        let mut open = None;
        let mut dismiss = false;
        let mut copy = false;
        look::card(ui, |ui| {
            look::section(ui, "The last session ended early");
            ui.label(
                RichText::new(&crash.title)
                    .font(egui::FontId::new(20.0, look::bold()))
                    .color(WARN),
            );
            ui.label(RichText::new(&crash.why).color(TEXT));
            if !crash.fixes.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new("What to try").small().color(WEAK));
                for (i, fix) in crash.fixes.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{}", i + 1))
                                .font(egui::FontId::new(14.5, look::bold()))
                                .color(look::RED_LIGHT),
                        );
                        // Room for the button on the right.
                        let width = (ui.available_width() - 170.0).max(200.0);
                        ui.scope(|ui| {
                            ui.set_max_width(width);
                            ui.add(egui::Label::new(&fix.text).wrap());
                        });
                        if let Some(page) = fix.page
                            && page != Tab::Play
                        {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button(format!("Open {}", page_name(page))).clicked() {
                                        open = Some(page);
                                    }
                                },
                            );
                        }
                    });
                }
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                copy = ui
                    .button("Copy report")
                    .on_hover_text(
                        "A short text for a chat or an issue: this PC, the crash and the last warnings. Your Windows name is left out.",
                    )
                    .clicked();
                self.zip_button(ui, ctx);
                dismiss = ui.button("Dismiss").clicked();
                ui.label(RichText::new(crash.details()).small().color(WEAK));
            });
        });
        if copy {
            ctx.copy_text(crash::report(&crash, &log_text(&self.root)));
            self.note = "Report copied: paste it where you ask for help.".to_owned();
        }
        if dismiss {
            crash::forget(&self.root);
            self.crash = None;
        }
        if let Some(tab) = open {
            self.select(tab);
        }
    }

    /// The button that packs the logs and settings for a bug report.
    pub fn zip_button(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let engine = launch::engine(&self.root);
        let enabled = engine.is_some() && !self.busy() && !self.engine_busy();
        let clicked = ui
            .add_enabled(enabled, egui::Button::new("Make a report (.zip)"))
            .on_hover_text(
                "Packs the logs and settings into one file in the logs folder, without your Windows name. Look through it before you share it.",
            )
            .clicked();
        if clicked && let Some(engine) = engine {
            let root = self.root.clone();
            self.spawn(ctx, "Packing the logs...", move |_| {
                let zip = crash::make_zip(&engine, &root)?;
                // The folder not opening leaves the file all the same.
                let _ = launch::open(&root.join("logs"));
                let name = zip.file_name().unwrap_or_default().to_string_lossy();
                Ok(format!("Report made: logs\\{name}"))
            });
        }
    }
}
