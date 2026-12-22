//! The Saves page.

use crate::look::{self, WARN, WEAK};
use crate::saves::{self, Backup, Found, Plan, Save, Why};
use crate::{App, launch, pick_folder};
use eframe::egui::{self, RichText};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// The most saves and backups listed; the rest are counted.
const LISTED: usize = 8;

/// What the page shows, read when the page opens and after each change.
#[derive(Default)]
pub struct SavesView {
    /// Read everything again before the next look.
    pub stale: bool,
    saves: Vec<Save>,
    backups: Vec<Backup>,
    /// Other folders with saves, and what bringing each in would do; `None`
    /// while they are looked for.
    found: Arc<Mutex<Option<Vec<(Found, Plan)>>>>,
    /// The folder the player picked.
    picked: Option<(Found, Plan)>,
    /// The backup whose Restore was pressed once.
    asked: Option<PathBuf>,
}

/// `1 save`, `3 saves`.
fn count(n: usize) -> String {
    format!("{n} save{}", if n == 1 { "" } else { "s" })
}

impl App {
    fn read_saves(&mut self, ctx: &egui::Context) {
        let view = &mut self.saves_view;
        view.stale = false;
        view.asked = None;
        view.backups = saves::backups(&self.root);
        view.saves.clear();
        let Some(folder) = saves::folder(self.game_path.as_deref()) else {
            return;
        };
        view.saves = saves::list(&folder);
        if let Some((found, plan)) = &mut view.picked {
            *plan = saves::plan(&folder, &found.saves);
        }
        // A new slot, so that an older search does not fill this one.
        view.found = Arc::default();
        let slot = Arc::clone(&view.found);
        let (root, ctx) = (self.root.clone(), ctx.clone());
        std::thread::spawn(move || {
            let found = saves::search(&root, &folder, &saves::usual_places())
                .into_iter()
                .map(|f| {
                    let plan = saves::plan(&folder, &f.saves);
                    (f, plan)
                })
                .collect();
            if let Ok(mut slot) = slot.lock() {
                *slot = Some(found);
            }
            ctx.request_repaint();
        });
    }

    pub fn saves_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.saves_view.stale {
            self.read_saves(ctx);
        }
        look::title(
            ui,
            "Saves",
            "Your progress in the game, its backups, and saves from another folder.",
        );
        let Some(folder) = saves::folder(self.game_path.as_deref()) else {
            look::card(ui, |ui| {
                ui.colored_label(WARN, "Pick the game folder on the Setup tab first.");
            });
            return;
        };
        let running = self.engine_busy();
        let free = !running && !self.busy();
        if running {
            ui.colored_label(
                WARN,
                "Close the game to restore a backup or bring in saves.",
            );
            ui.add_space(6.0);
        }
        self.current_card(ui, ctx, &folder);
        self.backups_card(ui, ctx, &folder, free);
        self.bring_in_card(ui, ctx, &folder, free);
    }

    fn current_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, folder: &std::path::Path) {
        let mut back_up = false;
        look::card(ui, |ui| {
            look::section(ui, "Your saves");
            let list = &self.saves_view.saves;
            if list.is_empty() {
                ui.label("No saves yet: the game makes the first one as you play.");
                return;
            }
            let now = SystemTime::now();
            for save in list.iter().take(LISTED) {
                look::row(ui, save.title(), &saves::ago(save.written, now), |ui| {
                    ui.label(RichText::new(saves::size(save.bytes)).color(WEAK));
                });
            }
            if list.len() > LISTED {
                ui.label(
                    RichText::new(format!("and {} more", list.len() - LISTED))
                        .small()
                        .color(WEAK),
                );
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                back_up = ui
                    .add_enabled(!self.busy(), look::primary("Back up now", 15.0))
                    .clicked();
                if ui.button("Open the folder").clicked() {
                    let _ = launch::open(folder);
                }
            });
        });
        if back_up {
            let (root, folder) = (self.root.clone(), folder.to_owned());
            self.spawn(ctx, "Backing up the saves...", move |_| {
                Ok(match saves::back_up(&root, &folder, Why::ByHand)? {
                    Some(b) => format!("Backed up {}.", count(b.saves)),
                    None => "There are no saves to back up.".to_owned(),
                })
            });
        }
    }

    fn backups_card(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        folder: &std::path::Path,
        free: bool,
    ) {
        let mut restore = None;
        look::card(ui, |ui| {
            look::section(ui, "Backups");
            ui.label(
                RichText::new("Fervor makes one on days you played, and before each update. It keeps its newest 10; the ones you make stay.")
                    .small()
                    .color(WEAK),
            );
            ui.add_space(4.0);
            let view = &mut self.saves_view;
            if view.backups.is_empty() {
                ui.label("None yet.");
                return;
            }
            let now = SystemTime::now();
            for backup in view.backups.iter().take(LISTED) {
                let about = format!(
                    "{}  ·  {}  ·  {}",
                    backup.why.label(),
                    count(backup.saves),
                    saves::size(backup.bytes)
                );
                let asked = view.asked.as_deref() == Some(&*backup.dir);
                let mut when = saves::ago(backup.made, now);
                // As a heading: "Just now".
                if let Some(first) = when.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                look::row(ui, &when, &about, |ui| {
                    if asked {
                        if ui.button("Cancel").clicked() {
                            view.asked = None;
                        }
                        if ui
                            .add_enabled(free, look::primary("Restore", 14.5))
                            .clicked()
                        {
                            restore = Some(backup.clone());
                            view.asked = None;
                        }
                        ui.label(RichText::new("Replace your saves with these?").color(WARN));
                    } else if ui
                        .add_enabled(free, egui::Button::new("Restore"))
                        .on_hover_text("Your saves as they are now are backed up first.")
                        .clicked()
                    {
                        view.asked = Some(backup.dir.clone());
                    }
                });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Open the backups folder").clicked() {
                    let _ = launch::open(&saves::backups_folder(&self.root));
                }
                if view.backups.len() > LISTED {
                    ui.label(
                        RichText::new(format!("and {} older", view.backups.len() - LISTED))
                            .small()
                            .color(WEAK),
                    );
                }
            });
        });
        if let Some(backup) = restore {
            let (root, folder) = (self.root.clone(), folder.to_owned());
            self.spawn(ctx, "Restoring the backup...", move |_| {
                saves::restore(&root, &folder, &backup)?;
                Ok(format!(
                    "Restored {}. The ones replaced are in a backup of their own.",
                    count(backup.saves)
                ))
            });
        }
    }

    fn bring_in_card(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        folder: &std::path::Path,
        free: bool,
    ) {
        let mut bring = None;
        let mut pick = false;
        look::card(ui, |ui| {
            look::section(ui, "Bring in saves");
            ui.label(
                RichText::new("From another folder on this PC where you played this game. That folder is only read, and your saves here are backed up first.")
                    .small()
                    .color(WEAK),
            );
            ui.add_space(4.0);
            let view = &self.saves_view;
            let found = view.found.lock().ok().and_then(|f| f.clone());
            match &found {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Looking for saves on this PC...");
                    });
                }
                Some(list) if list.is_empty() && view.picked.is_none() => {
                    ui.label(
                        "None found in the usual places. If you have some, choose their folder.",
                    );
                }
                Some(_) => {}
            }
            for (found, plan) in view.picked.iter().chain(found.iter().flatten()) {
                if offer(ui, found, *plan, free) {
                    bring = Some(found.clone());
                }
            }
            ui.add_space(6.0);
            pick = ui
                .add_enabled(free, egui::Button::new("Choose a folder..."))
                .clicked();
        });
        if pick && let Some(dir) = pick_folder("The folder with the other saves") {
            let title = folder
                .parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            match saves::find_in(&dir, &title) {
                Some(found) if found.dir == folder => {
                    self.note = "Those are the saves Fervor uses now.".to_owned();
                }
                Some(found) => {
                    let plan = saves::plan(folder, &found.saves);
                    self.saves_view.picked = Some((found, plan));
                }
                None => {
                    self.note = format!("No saves of this game in {}.", dir.display());
                }
            }
        }
        if let Some(found) = bring {
            let (root, folder) = (self.root.clone(), folder.to_owned());
            self.spawn(ctx, "Bringing in the saves...", move |_| {
                let plan = saves::import(&root, &folder, &found)?;
                Ok(format!(
                    "Brought in {}. Pick yours in the game's menu.",
                    count(plan.new + plan.replaced)
                ))
            });
        }
    }
}

/// One folder with other saves: whether its button was pressed.
fn offer(ui: &mut egui::Ui, found: &Found, plan: Plan, free: bool) -> bool {
    let newest = found
        .saves
        .first()
        .map_or_else(String::new, |s| saves::ago(s.written, SystemTime::now()));
    let mut about = format!(
        "{}, the newest from {newest}  ·  ",
        count(found.saves.len())
    );
    about.push_str(&match (plan.new, plan.replaced) {
        (_, 0) => "all new here".to_owned(),
        (0, n) => format!("takes the place of {n} here"),
        (new, n) => format!("{new} new here, {n} in place of yours"),
    });
    let mut pressed = false;
    look::row(ui, &found.dir.display().to_string(), &about, |ui| {
        pressed = ui
            .add_enabled(free, egui::Button::new("Bring in"))
            .clicked();
    });
    if plan.newer_here > 0 {
        look::chip(
            ui,
            WARN,
            &if plan.newer_here == 1 {
                "1 save here is newer than the one there".to_owned()
            } else {
                format!(
                    "{} saves here are newer than the ones there",
                    plan.newer_here
                )
            },
        );
        ui.add_space(4.0);
    }
    pressed
}
