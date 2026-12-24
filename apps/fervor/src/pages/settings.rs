//! The Settings page: the launcher's own settings, a search that also finds
//! those of the Graphics and Controls pages, and the profiles.

use crate::bindings::ACTIONS;
use crate::config::{Cores, DENSITIES, Overlay, RESOLUTIONS, Settings};
use crate::look::{self, RED_LIGHT, WARN, WEAK};
use crate::profiles::{self, Profile};
use crate::{App, Tab, config, game_settings};
use eframe::egui::{self, RichText};

/// The most results of each other page listed.
const LISTED: usize = 8;

#[derive(Default)]
pub struct SettingsView {
    /// Read the profiles again before the next look.
    pub stale: bool,
    find: String,
    profiles: Vec<Profile>,
    name: String,
    /// The profile whose Delete was pressed once.
    asked: Option<String>,
    /// What the last profile used took the place of.
    before: Option<Profile>,
}

/// What the profiles' buttons ask for.
enum Ask {
    Use(Profile),
    Save(String),
    Delete(String),
}

/// The rows of the page that the search leaves, each under its group's name.
struct Rows<'a> {
    find: &'a str,
    /// The group whose name is still to write.
    group: Option<&'static str>,
    any: bool,
}

impl Rows<'_> {
    fn group(&mut self, name: &'static str) {
        self.group = Some(name);
    }

    fn row<R>(
        &mut self,
        ui: &mut egui::Ui,
        title: &str,
        about: &str,
        control: impl FnOnce(&mut egui::Ui) -> R,
    ) {
        if !has(&[title, about], self.find) {
            return;
        }
        self.any = true;
        if let Some(name) = self.group.take() {
            look::group(ui, name);
        }
        look::row(ui, title, about, control);
    }
}

/// Whether one of the texts has the one typed (lowercase).
fn has(texts: &[&str], find: &str) -> bool {
    find.is_empty() || texts.iter().any(|t| t.to_lowercase().contains(find))
}

impl App {
    pub fn settings_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.settings_view.stale {
            self.settings_view.stale = false;
            self.settings_view.asked = None;
            self.settings_view.profiles = profiles::list(&self.root);
        }
        look::title(
            ui,
            "Settings",
            "Saved as you change them and used at the next start. Upscaler, frame generation and the game's own options are on the Graphics tab.",
        );
        ui.horizontal(|ui| {
            ui.label(RichText::new("Find").color(WEAK));
            let find = &mut self.settings_view.find;
            ui.add(
                egui::TextEdit::singleline(find)
                    .hint_text("In Settings, Graphics and Controls")
                    .desired_width(280.0),
            );
            if !find.is_empty() && ui.button("Clear").clicked() {
                find.clear();
            }
        });
        ui.add_space(8.0);
        let find = self.settings_view.find.trim().to_lowercase();
        if find.is_empty() {
            self.profiles_card(ui);
        }
        let any = self.settings_rows(ui, &find);
        if !find.is_empty() {
            self.elsewhere(ui, ctx, &find, any);
            return;
        }
        ui.add_space(10.0);
        if ui.button("Reset to defaults").clicked() {
            self.settings = Settings {
                console: self.settings.console,
                ..Settings::default()
            };
        }
    }

    /// The launcher's own settings; whether the search left any.
    fn settings_rows(&mut self, ui: &mut egui::Ui, find: &str) -> bool {
        let mut rows = Rows {
            find,
            group: None,
            any: false,
        };
        let s = &mut self.settings;
        rows.group("Display");
        rows.row(
            ui,
            "Output resolution",
            "The size of the picture sent to the screen. Game setting keeps the game's own.",
            |ui| {
                let shown = s
                    .resolution
                    .as_deref()
                    .and_then(|r| RESOLUTIONS.iter().find(|(v, _)| *v == r).map(|(_, l)| *l))
                    .unwrap_or("Game setting");
                egui::ComboBox::from_id_salt("resolution")
                    .selected_text(shown)
                    .width(190.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.resolution, None, "Game setting");
                        for (value, label) in RESOLUTIONS {
                            ui.selectable_value(&mut s.resolution, Some(value.to_owned()), label);
                        }
                    });
            },
        );
        rows.row(
            ui,
            "Render scale",
            "The share of the output the game draws before upscaling. Game setting follows its menu (F10).",
            |ui| {
                if let Some(f) = &mut s.render_scale {
                    ui.add(egui::Slider::new(f, 0.33..=1.0).fixed_decimals(2));
                }
                let mut custom = s.render_scale.is_some();
                if look::segmented(
                    ui,
                    &mut custom,
                    &[(false, "Game setting"), (true, "Override")],
                )
                .changed()
                {
                    s.render_scale = custom.then_some(0.5);
                }
            },
        );
        rows.row(
            ui,
            "Performance panel",
            "The frame rate panel in game. F9 shows or hides it.",
            |ui| {
                look::segmented(
                    ui,
                    &mut s.overlay,
                    &[
                        (Overlay::Off, "Off"),
                        (Overlay::Small, "Small"),
                        (Overlay::Medium, "Detailed"),
                    ],
                );
            },
        );
        rows.row(
            ui,
            "HDR output",
            "HDR10, for HDR screens with HDR turned on in Windows.",
            |ui| look::switch(ui, &mut s.hdr),
        );

        rows.group("Performance");
        rows.row(
            ui,
            "Frame rate cap",
            "The most frames a second the game runs at.",
            |ui| {
                look::segmented(
                    ui,
                    &mut s.frame_rate,
                    &[(30, "30 fps"), (40, "40 fps"), (60, "60 fps")],
                );
            },
        );
        rows.row(
            ui,
            "Even frame pacing",
            "Spaces frames evenly after a slow one, so motion judders less, most of all with frame generation. It does not raise the frame rate. New: not measured yet.",
            |ui| look::switch(ui, &mut s.even_pacing),
        );
        let custom_budget = &mut self.custom_budget;
        rows.row(
            ui,
            "Streaming budget",
            "Card memory for the game's textures. On Series S, 4000 MB keeps every texture sharp.",
            |ui| {
                if let Some(mb) = &mut s.stream_budget_mb {
                    ui.add(
                        egui::DragValue::new(mb)
                            .range(1000..=8000)
                            .speed(50)
                            .suffix(" MB"),
                    );
                    *custom_budget = *mb;
                }
                let mut fixed = s.stream_budget_mb.is_some();
                if look::segmented(ui, &mut fixed, &[(false, "Automatic"), (true, "Fixed")])
                    .changed()
                {
                    s.stream_budget_mb = fixed.then_some(*custom_budget);
                }
            },
        );
        rows.row(
            ui,
            "CPU cores",
            match s.cores {
                Cores::Performance => {
                    "The game's threads stay on the performance cores. Best on Intel CPUs with E-cores."
                }
                Cores::All => {
                    "Windows may also use the efficiency cores: slower on Intel CPUs with E-cores."
                }
                Cores::Console => {
                    "One core for each of the console's cores, as the game places them."
                }
            },
            |ui| {
                let shown = match s.cores {
                    Cores::Performance => "Performance cores (default)",
                    Cores::All => "All cores",
                    Cores::Console => "Console layout",
                };
                egui::ComboBox::from_id_salt("cores")
                    .selected_text(shown)
                    .width(230.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut s.cores,
                            Cores::Performance,
                            "Performance cores (default)",
                        );
                        ui.selectable_value(&mut s.cores, Cores::All, "All cores");
                        ui.selectable_value(&mut s.cores, Cores::Console, "Console layout");
                    });
            },
        );

        rows.group("World");
        for (label, id, value) in [
            ("Crowd density", "crowd", &mut s.crowd),
            ("Traffic density", "traffic", &mut s.traffic),
        ] {
            rows.row(
                ui,
                label,
                "Lower is easier on the CPU in busy streets. Game setting follows its menu (F10).",
                |ui| {
                    let shown =
                        value.map_or_else(|| "Game setting".to_owned(), |n| format!("{n}%"));
                    egui::ComboBox::from_id_salt(id)
                        .selected_text(shown)
                        .width(190.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(value, None, "Game setting");
                            for n in DENSITIES {
                                ui.selectable_value(value, Some(n), format!("{n}%"));
                            }
                        });
                },
            );
        }

        rows.group("Extras");
        rows.row(
            ui,
            "Intro video",
            "Plays the game's intro films at the start.",
            |ui| look::switch(ui, &mut s.intro),
        );
        rows.row(
            ui,
            "Discord status",
            "Shows \"Playing Fervor\" on your Discord profile, with the console, the frame rate and the time played. Discord must be open on this PC.",
            |ui| look::switch(ui, &mut s.discord),
        );
        rows.row(
            ui,
            "Mods",
            "Loads the mods in the mods folder (Mods tab) when the game starts.",
            |ui| look::switch(ui, &mut s.mods),
        );
        rows.any
    }

    /// What the search finds on the Graphics and Controls pages, with a way
    /// there.
    fn elsewhere(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, find: &str, mut any: bool) {
        let mut open = None;
        let options: Vec<&game_settings::GameOption> = self
            .game_sections
            .iter()
            .flat_map(|s| &s.options)
            .filter(|o| has(&[&o.title, &o.about, &o.key], find))
            .collect();
        if !options.is_empty() {
            any = true;
            look::group(ui, "On the Graphics tab");
            for option in options.iter().take(LISTED) {
                look::row(ui, &option.title, &option.about, |ui| {
                    if ui.button("Open").clicked() {
                        open = Some((Tab::Graphics, option.title.clone()));
                    }
                    ui.label(RichText::new(&option.value).color(WEAK));
                });
            }
            more(ui, options.len());
        }
        let actions: Vec<_> = ACTIONS.iter().filter(|a| a.matches(find)).collect();
        if !actions.is_empty() {
            any = true;
            look::group(ui, "On the Controls tab");
            for action in actions.iter().take(LISTED) {
                look::row(ui, action.name, action.when.title(), |ui| {
                    if ui.button("Open").clicked() {
                        open = Some((Tab::Controls, action.name.to_owned()));
                    }
                });
            }
            more(ui, actions.len());
        }
        if !any {
            ui.label("No setting has that in its name or description.");
        }
        if let Some((tab, name)) = open {
            match tab {
                Tab::Graphics => self.graphics_filter = name,
                _ => self.controls_view.filter = name,
            }
            self.select(tab);
            ctx.request_repaint();
        }
    }

    fn profiles_card(&mut self, ui: &mut egui::Ui) {
        let now = profiles::values(&self.game_sections);
        // The game writes its settings file as it runs.
        let free = !self.engine_busy() && self.game_edits.is_empty();
        let mut ask = None;
        let mut undo = false;
        look::card(ui, |ui| {
            look::section(ui, "Profiles");
            ui.label(
                RichText::new("A profile keeps everything on the Settings and Graphics tabs under a name, to change between setups with one click.")
                    .small()
                    .color(WEAK),
            );
            ui.add_space(4.0);
            let view = &mut self.settings_view;
            for profile in &view.profiles {
                let n = profile.differences(&self.settings, &now);
                let about = match n {
                    0 => "In use now".to_owned(),
                    1 => "Changes 1 setting".to_owned(),
                    n => format!("Changes {n} settings"),
                };
                let asked = view.asked.as_deref() == Some(&*profile.name);
                look::row(ui, &profile.name, &about, |ui| {
                    if asked {
                        if ui.button("Cancel").clicked() {
                            view.asked = None;
                        }
                        if ui.add(look::primary("Delete", 14.5)).clicked() {
                            ask = Some(Ask::Delete(profile.name.clone()));
                        }
                        ui.label(RichText::new("Delete this profile?").color(WARN));
                        return;
                    }
                    if ui.button("Delete").clicked() {
                        view.asked = Some(profile.name.clone());
                    }
                    if ui
                        .add_enabled(n > 0 && free, egui::Button::new("Update"))
                        .on_hover_text("Saves the settings as they are now in this profile.")
                        .clicked()
                    {
                        ask = Some(Ask::Save(profile.name.clone()));
                    }
                    if ui
                        .add_enabled(n > 0 && free, look::primary("Use", 14.5))
                        .clicked()
                    {
                        ask = Some(Ask::Use(profile.clone()));
                    }
                });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let typed = ui.add(
                    egui::TextEdit::singleline(&mut view.name)
                        .hint_text("Best picture, most frames...")
                        .desired_width(240.0),
                );
                let entered = typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let pressed = ui
                    .add_enabled(free, egui::Button::new("Save as a new profile"))
                    .clicked();
                if free && (pressed || entered) {
                    ask = Some(Ask::Save(view.name.clone()));
                }
                if let Some(before) = &view.before {
                    undo = ui
                        .add_enabled(free, egui::Button::new("Undo"))
                        .on_hover_text(format!(
                            "Puts back the settings from before \"{}\".",
                            before.name
                        ))
                        .clicked();
                }
            });
            if !self.game_edits.is_empty() {
                ui.label(
                    RichText::new("Save or undo your changes on the Graphics tab first.")
                        .small()
                        .color(RED_LIGHT),
                );
            }
        });
        match ask {
            Some(Ask::Use(profile)) => {
                // Under the new one's name, for the button that takes it back.
                let before = Profile {
                    name: profile.name.clone(),
                    settings: self.settings.clone(),
                    game: now,
                };
                let n = profile.differences(&self.settings, &before.game);
                if self.use_profile(&profile) {
                    self.note = format!(
                        "\"{}\" is on: {n} setting{} changed, used at the next start.",
                        profile.name,
                        if n == 1 { "" } else { "s" }
                    );
                    self.settings_view.before = Some(before);
                }
            }
            Some(Ask::Save(typed)) => self.save_profile(&typed, &now),
            Some(Ask::Delete(name)) => {
                self.note = match profiles::delete(&self.root, &name) {
                    Ok(()) => format!("Deleted \"{name}\". Your settings stay as they are."),
                    Err(e) => e,
                };
                self.settings_view.stale = true;
            }
            None => {}
        }
        if undo
            && let Some(before) = self.settings_view.before.take()
            && self.use_profile(&before)
        {
            self.note = "The settings are as they were before the profile.".to_owned();
        }
    }

    /// Puts a profile's settings on. False, with the reason in the status
    /// line, if they could not be saved.
    fn use_profile(&mut self, profile: &Profile) -> bool {
        let changes = profile.changes(&profiles::values(&self.game_sections));
        if !changes.is_empty()
            && let Some(path) = &self.game_path
            && let Err(e) = game_settings::write(path, &changes)
        {
            self.note = format!("Could not write {}: {e}", path.display());
            return false;
        }
        self.settings = profile.launcher(&self.settings);
        self.saved = self.settings.clone();
        if let Err(e) = config::save(&self.root, &self.settings) {
            self.note = format!("Could not save fervor.ini: {e}");
            return false;
        }
        self.load_game_settings();
        self.shaders = None;
        true
    }

    fn save_profile(&mut self, typed: &str, game: &[(String, String)]) {
        let saved = profiles::check_name(typed).and_then(|name| {
            profiles::save(&self.root, &name, &self.settings, game)?;
            Ok(name)
        });
        self.note = match saved {
            Ok(name) => {
                self.settings_view.name.clear();
                self.settings_view.stale = true;
                format!("Saved the settings as \"{name}\".")
            }
            Err(e) => e,
        };
    }
}

/// How many results were left out.
fn more(ui: &mut egui::Ui, found: usize) {
    if found > LISTED {
        ui.label(
            RichText::new(format!("and {} more", found - LISTED))
                .small()
                .color(WEAK),
        );
    }
}
