//! The Controls page: the keys of the game, and the mouse.

use crate::bindings::{ACTIONS, Action, Center, Controls, Layout, When};
use crate::look::{self, BAD, RED, RED_LIGHT, TEXT, WARN, WEAK};
use crate::{App, keys, launch};
use eframe::egui::{self, RichText, Stroke, Vec2};
use std::time::Duration;

/// The name of the part with the mouse.
const MOUSE: &str = "Mouse and driving";

#[derive(Default)]
pub struct ControlsView {
    /// Read the file again before the next look.
    pub stale: bool,
    read: Option<Result<Controls, String>>,
    pub filter: String,
    /// The part of the page shown, from 0: the keys by when they count, then
    /// the mouse.
    part: usize,
    picking: Option<Picking>,
    /// "Back to Classic PC" was pressed once.
    asked: bool,
    /// A slider's new value, not saved until the mouse lets it go.
    sliding: Option<(&'static str, f32)>,
}

/// The key the player is choosing.
struct Picking {
    action: &'static Action,
    /// The key it takes the place of; `None` for one more.
    old: Option<u8>,
    reader: keys::Reader,
    /// Why the last press was not taken.
    wrong: Option<String>,
}

/// What a row's buttons ask for.
enum Ask {
    Pick(&'static Action, Option<u8>),
    Reset(&'static Action),
}

impl ControlsView {
    fn refresh(&mut self, root: &std::path::Path) {
        self.stale = false;
        self.asked = false;
        self.picking = None;
        let new = Controls::read(root).map_err(|e| format!("Could not read controls.ini: {e}"));
        // The same text keeps what Undo knows.
        if let (Some(Ok(old)), Ok(new)) = (&self.read, &new)
            && old.is_same(new)
        {
            return;
        }
        self.read = Some(new);
    }
}

/// A key as a cap to click.
fn cap(text: &str, color: egui::Color32) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(text)
            .font(egui::FontId::new(14.0, look::bold()))
            .color(color),
    )
    .min_size(Vec2::new(34.0, 28.0))
    .corner_radius(egui::CornerRadius::same(5))
}

impl App {
    pub fn controls_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.controls_view.stale {
            self.controls_view.refresh(&self.root);
        }
        look::title(
            ui,
            "Controls",
            "What each key does in the game. Click a key to change it. A controller needs nothing here.",
        );
        let running = self.engine_busy();
        if running {
            ui.colored_label(
                WARN,
                "The game is open: change the keys there (F10, Controls), or close it first.",
            );
            ui.add_space(6.0);
            self.controls_view.picking = None;
        }
        let view = &mut self.controls_view;
        let controls = match &mut view.read {
            Some(Ok(controls)) => controls,
            Some(Err(e)) => {
                look::card(ui, |ui| ui.colored_label(BAD, &*e));
                return;
            }
            None => return,
        };
        let mut said = None;
        ui.add_enabled_ui(!running, |ui| {
            if controls.layout() == Layout::Other {
                said = other_card(ui, controls);
                mouse_card(ui, controls, &mut view.sliding, &mut said);
                return;
            }
            bar(ui, controls, &mut view.filter, &mut view.asked, &mut said);
            let searching = !view.filter.trim().is_empty();
            if !searching {
                let parts: Vec<String> = When::ALL
                    .iter()
                    .map(|w| w.title())
                    .chain([MOUSE])
                    .map(str::to_owned)
                    .collect();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if let Some(part) = look::tabs(ui, "controls", &parts, view.part) {
                        view.part = part;
                    }
                });
                ui.add_space(8.0);
            }
            let ask = match When::ALL.get(view.part) {
                _ if searching => found(ui, controls, &view.filter),
                Some(&when) => keys_card(ui, controls, when, ""),
                None => {
                    mouse_card(ui, controls, &mut view.sliding, &mut said);
                    None
                }
            };
            match ask {
                Some(Ask::Pick(action, old)) => {
                    view.picking = Some(Picking {
                        action,
                        old,
                        reader: keys::Reader::default(),
                        wrong: None,
                    });
                }
                Some(Ask::Reset(action)) => said = Some(controls.reset(action)),
                None => {}
            }
        });
        if let Some(picking) = &mut view.picking
            && let Some(done) = pick(ctx, controls, picking)
        {
            view.picking = None;
            said = done.or(said);
        }
        if let Some(Ok(text) | Err(text)) = said {
            self.note = text;
        }
    }
}

/// The mouse's speed and the options of driving.
fn mouse_card(
    ui: &mut egui::Ui,
    controls: &mut Controls,
    sliding: &mut Option<(&'static str, f32)>,
    said: &mut Option<Result<String, String>>,
) {
    let mut failed = None;
    let mut save = |result: Result<(), String>| {
        if let Err(e) = result {
            failed = Some(e);
        }
    };
    look::card(ui, |ui| {
        look::section(ui, MOUSE);
        look::row(
            ui,
            "Mouse speed",
            "The [ and ] keys change it in the game too.",
            |ui| {
                save(speed(
                    ui,
                    controls,
                    sliding,
                    ("sensitivity", &["mouse_sensitivity"]),
                    0.05..=10.0,
                ));
            },
        );
        look::row(
            ui,
            "Mouse speed while aiming",
            "A share of the mouse speed: 0.50 is half.",
            |ui| {
                save(speed(
                    ui,
                    controls,
                    sliding,
                    ("ads_sensitivity", &[]),
                    0.1..=2.0,
                ));
            },
        );
        for (name, title, about) in [
            (
                "invert_y",
                "Invert up and down",
                "Moving the mouse up looks down.",
            ),
            (
                "wheel_invert",
                "Reverse the mouse wheel",
                "It goes through the weapons the other way.",
            ),
        ] {
            look::row(ui, title, about, |ui| {
                let mut on = controls.switch(name).unwrap_or(false);
                if look::switch(ui, &mut on).changed() {
                    save(controls.set(name, &[], if on { "1" } else { "0" }));
                }
            });
        }
        look::row(
            ui,
            "Drive with the keyboard",
            "Move forward and back are the gas and the brake. Off: the mouse buttons are, and the keys under \"At the wheel\" do nothing.",
            |ui| {
                let mut on = controls.keyboard_driving();
                if look::switch(ui, &mut on).changed() {
                    save(controls.set("keyboard_driving", &[], if on { "1" } else { "0" }));
                }
            },
        );
        look::row(
            ui,
            "Center the camera behind the vehicle",
            "F8 changes it in the game too.",
            |ui| {
                let mut center = controls.center();
                if look::segmented(
                    ui,
                    &mut center,
                    &[
                        (Center::Always, "Always"),
                        (Center::Later, "After a moment"),
                        (Center::Never, "Never"),
                    ],
                )
                .changed()
                {
                    save(controls.set_center(center));
                }
            },
        );
    });
    if let Some(e) = failed {
        *said = Some(Err(e));
    }
}

/// A slider for a number of the file, saved when the mouse lets it go.
fn speed(
    ui: &mut egui::Ui,
    controls: &mut Controls,
    sliding: &mut Option<(&'static str, f32)>,
    (name, aliases): (&'static str, &[&str]),
    range: std::ops::RangeInclusive<f32>,
) -> Result<(), String> {
    let mut value = match *sliding {
        Some((n, value)) if n == name => value,
        _ => controls.number(name, aliases).unwrap_or(1.0),
    };
    let slider = egui::Slider::new(&mut value, range)
        .logarithmic(true)
        .fixed_decimals(2);
    if ui.add(slider).changed() {
        *sliding = Some((name, value));
    }
    if ui.input(|i| i.pointer.any_down()) {
        return Ok(());
    }
    match sliding.take_if(|(n, _)| *n == name) {
        Some((_, value)) => controls.set(name, aliases, &format!("{value:.2}")),
        None => Ok(()),
    }
}

/// A file for the game's other controller layout: its buttons do other things
/// than the ones named here.
fn other_card(ui: &mut egui::Ui, controls: &mut Controls) -> Option<Result<String, String>> {
    let mut said = None;
    look::card(ui, |ui| {
        look::section(ui, "Keys");
        ui.label("You play with the Modern PC layout, or one made from it. Its keys can be changed in the game: F10, then Controls.");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui
                .add(look::primary("Use the Classic PC layout", 15.0))
                .on_hover_text("Shift runs, Space jumps, R reloads and Ctrl crouches.")
                .clicked()
            {
                said = Some(controls.reset_all());
            }
            if ui.button("Open the file").clicked() {
                let _ = launch::open(controls.path());
            }
        });
    });
    said
}

/// The search, what the layout is, and the way back.
fn bar(
    ui: &mut egui::Ui,
    controls: &mut Controls,
    filter: &mut String,
    asked: &mut bool,
    said: &mut Option<Result<String, String>>,
) {
    look::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Find").color(WEAK));
            ui.add(
                egui::TextEdit::singleline(filter)
                    .hint_text("jump, horn, phone...")
                    .desired_width(200.0),
            );
            if !filter.is_empty() && ui.button("Clear").clicked() {
                filter.clear();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let changed = ACTIONS.iter().filter(|a| controls.is_changed(a)).count();
                if *asked {
                    if ui.button("Cancel").clicked() {
                        *asked = false;
                    }
                    if ui.add(look::primary("Yes, go back", 14.5)).clicked() {
                        *asked = false;
                        *said = Some(controls.reset_all());
                    }
                    ui.label(RichText::new("Lose your own keys?").color(WARN));
                    return;
                }
                if ui
                    .add_enabled(changed > 0, egui::Button::new("Back to Classic PC"))
                    .clicked()
                {
                    *asked = true;
                }
                if ui
                    .add_enabled(controls.can_undo(), egui::Button::new("Undo"))
                    .on_hover_text("Takes back the last change.")
                    .clicked()
                {
                    *said = Some(controls.undo());
                }
                ui.label(
                    RichText::new(match changed {
                        0 => "Classic PC layout".to_owned(),
                        1 => "Classic PC, 1 change of yours".to_owned(),
                        n => format!("Classic PC, {n} changes of yours"),
                    })
                    .color(WEAK),
                );
            });
        });
    });
}

/// Every action whose name or place has the text typed.
fn found(ui: &mut egui::Ui, controls: &Controls, filter: &str) -> Option<Ask> {
    let mut ask = None;
    let mut any = false;
    for when in When::ALL {
        if ACTIONS.iter().any(|a| a.when == when && a.matches(filter)) {
            any = true;
            ask = keys_card(ui, controls, when, filter).or(ask);
        }
    }
    if !any {
        look::card(ui, |ui| ui.label("Nothing here has that name."));
    }
    ask
}

/// The keys that count at one time.
fn keys_card(ui: &mut egui::Ui, controls: &Controls, when: When, filter: &str) -> Option<Ask> {
    let mut ask = None;
    look::card(ui, |ui| {
        look::section(ui, when.title());
        if !when.about().is_empty() {
            ui.label(RichText::new(when.about()).small().color(WEAK));
            ui.add_space(4.0);
        }
        for action in ACTIONS
            .iter()
            .filter(|a| a.when == when && a.matches(filter))
        {
            look::row(ui, action.name, action.about, |ui| {
                if let Some(asked) = action_keys(ui, controls, action) {
                    ask = Some(asked);
                }
            });
        }
    });
    ask
}

/// An action's keys, laid out from the right edge.
fn action_keys(ui: &mut egui::Ui, controls: &Controls, action: &'static Action) -> Option<Ask> {
    let mut ask = None;
    let list = controls.keys(action);
    let changed = controls.is_changed(action);
    if !list.is_empty()
        && list.len() < action.most()
        && ui
            .add(cap("+", WEAK).fill(egui::Color32::TRANSPARENT))
            .on_hover_text("One more key for this.")
            .clicked()
    {
        ask = Some(Ask::Pick(action, None));
    }
    for &key in list.iter().rev() {
        let mut button = cap(&keys::shown(key), TEXT);
        if changed && !action.classic().contains(&key) {
            button = button.stroke(Stroke::new(1.0, RED));
        }
        if ui.add(button).clicked() {
            ask = Some(Ask::Pick(action, Some(key)));
        }
    }
    if list.is_empty() && ui.add(cap("No key", WEAK)).clicked() {
        ask = Some(Ask::Pick(action, None));
    }
    if changed {
        ui.add_space(4.0);
        let classic = action.classic();
        let was = if classic.is_empty() {
            "no key".to_owned()
        } else {
            crate::bindings::shown(&classic)
        };
        if ui
            .add(egui::Button::new(RichText::new("Reset").small().color(WEAK)).frame(false))
            .on_hover_text(format!("Classic PC: {was}"))
            .clicked()
        {
            ask = Some(Ask::Reset(action));
        }
    }
    ask
}

/// The window that waits for a key. `Some` once it is done, with what it did.
fn pick(
    ctx: &egui::Context,
    controls: &mut Controls,
    picking: &mut Picking,
) -> Option<Option<Result<String, String>>> {
    // The keys pressed here are the answer: they must not also press the
    // buttons behind, or move between them.
    ctx.input_mut(|i| {
        i.events
            .retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)));
    });
    ctx.request_repaint_after(Duration::from_millis(15));

    let action = picking.action;
    let mut done = None;
    if ctx.input(|i| i.focused)
        && let Some(key) = picking.reader.poll(ctx)
    {
        if key == keys::ESC && !action.takes_esc() {
            return Some(None);
        }
        match controls.put(action, picking.old, key) {
            Ok(said) => return Some(Some(Ok(said))),
            Err(why) => picking.wrong = Some(why),
        }
    }
    let window = egui::Modal::new(egui::Id::unique("pick-key"))
        .frame(egui::Frame::popup(&ctx.global_style()).inner_margin(16.0));
    let modal = window.show(ctx, |ui| {
        ui.set_width(380.0);
        ui.vertical_centered(|ui| {
            ui.add_space(8.0);
            ui.label(
                RichText::new(action.name)
                    .font(egui::FontId::new(20.0, look::bold()))
                    .color(TEXT),
            );
            ui.add_space(10.0);
            ui.label(
                RichText::new("Press the new key")
                    .size(16.0)
                    .color(RED_LIGHT),
            );
            ui.label(
                RichText::new("Or the middle button or a side button of the mouse.")
                    .small()
                    .color(WEAK),
            );
            if let Some(old) = picking.old {
                ui.add_space(6.0);
                ui.label(format!("Now: {}", keys::shown(old)));
            }
            if let Some(why) = &picking.wrong {
                ui.add_space(8.0);
                ui.colored_label(WARN, why);
            }
            ui.add_space(14.0);
        });
        ui.horizontal(|ui| {
            if let Some(old) = picking.old
                && ui.button("Take this key off").clicked()
            {
                done = Some(Some(controls.remove(action, old)));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let cancel = if action.takes_esc() {
                    "Cancel"
                } else {
                    "Cancel (Esc)"
                };
                if ui.button(cancel).clicked() {
                    done = Some(None);
                }
            });
        });
    });
    if done.is_none() && modal.backdrop_response.clicked() {
        done = Some(None);
    }
    done
}
