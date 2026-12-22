//! The PC check page's Health card.

use crate::health::{self, Check, Remedy, State};
use crate::look::{self, GOOD, WARN, WEAK};
use crate::{App, launch, pc, setup};
use eframe::egui::{self, RichText};
use std::sync::Arc;

impl App {
    pub fn health_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, pc: &pc::Pc) {
        let facts = self.health.lock().ok().and_then(|h| h.clone());
        // The engine's own lines show at once, Windows' when they are read.
        let known = facts.clone().and_then(Result::ok).unwrap_or_default();
        let checks = health::checks(pc, &known, self.gpu_pref);
        let engine = launch::engine(&self.root);
        let enabled = engine.is_some() && !self.busy() && !self.engine_busy();
        let mut wanted: Vec<Remedy> = Vec::new();
        look::card(ui, |ui| {
            look::section(ui, "Health");
            let wrong = checks.iter().filter(|c| c.state == State::Warn).count();
            ui.horizontal(|ui| {
                match (wrong, &facts) {
                    (0, None) => {
                        ui.spinner();
                        ui.label("Looking at Windows...");
                    }
                    (0, _) => look::chip(ui, GOOD, "Nothing to put right"),
                    (n, _) => look::chip(
                        ui,
                        WARN,
                        &format!("{n} thing{} to look at", if n == 1 { "" } else { "s" }),
                    ),
                }
                let fixable: Vec<Remedy> = checks.iter().filter_map(|c| c.remedy).collect();
                if fixable.len() > 1 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let label = format!("Fix all {}", fixable.len());
                        if ui
                            .add_enabled(enabled, look::primary(&label, 14.5))
                            .on_hover_text("Asks for administrator once.")
                            .clicked()
                        {
                            wanted.clone_from(&fixable);
                        }
                    });
                }
            });
            if self.job.lock().is_ok_and(|j| j.restart) {
                look::chip(ui, WARN, "Restart the PC to finish what was set");
            }
            if let Some(Err(e)) = &facts {
                ui.label(RichText::new(format!("Could not read Windows: {e}")).color(WARN));
            }
            ui.add_space(6.0);
            for check in &checks {
                if let Some(remedy) = line(ui, check, enabled) {
                    wanted.push(remedy);
                }
            }
        });
        if !wanted.is_empty()
            && let Some(engine) = engine
        {
            self.rescan = true;
            let start = if wanted.iter().any(|r| r.for_all_users()) {
                "Waiting for the administrator prompt..."
            } else {
                "Setting it..."
            };
            let job = Arc::clone(&self.job);
            self.spawn(ctx, start, move |_| {
                let said = setup::make_remedies(&engine, &wanted)?;
                if wanted.iter().any(|r| r.restart())
                    && let Ok(mut job) = job.lock()
                {
                    job.restart = true;
                }
                Ok(said)
            });
        }
    }
}

/// One line of the card; the remedy whose button was pressed.
fn line(ui: &mut egui::Ui, check: &Check, enabled: bool) -> Option<Remedy> {
    look::row(ui, check.name, &check.about, |ui| {
        let mut wanted = None;
        if let Some(remedy) = check.remedy
            && ui
                .add_enabled(enabled, egui::Button::new("Fix"))
                .on_hover_text(if remedy.for_all_users() {
                    "Asks for administrator."
                } else {
                    "Sets it for your Windows account."
                })
                .clicked()
        {
            wanted = Some(remedy);
        }
        if let Some((label, address)) = check.link {
            ui.hyperlink_to(label, address);
        }
        ui.add_space(4.0);
        let color = match check.state {
            State::Good => GOOD,
            State::Note => WEAK,
            State::Warn => WARN,
        };
        // Right to left: the words, then the dot before them.
        ui.label(RichText::new(&check.now).color(color));
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(9.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 4.5, color);
        wanted
    })
}
