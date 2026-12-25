use std::rc::Rc;

use gtk::prelude::*;
use gtk4 as gtk;

use crate::accent::palette::PRESETS;
use crate::config::settings::AppSettings;
use crate::tabs::model::LineEnding;

pub fn show_preferences(
    parent: &impl IsA<gtk::Window>,
    settings: AppSettings,
    on_changed: Rc<dyn Fn()>,
) {
    let builder = gtk::Builder::from_resource("/io/github/retblast/rcode/ui/preferences.ui");
    let Some(win) = builder.object::<gtk::Window>("preferences_window") else {
        return;
    };
    win.set_transient_for(Some(parent));

    if let Some(mode_dd) = builder.object::<gtk::DropDown>("accent_mode_dropdown") {
        let cur = if settings.accent_mode() == "manual" {
            1
        } else {
            0
        };
        mode_dd.set_selected(cur);
        let s = settings.clone();
        let cb = on_changed.clone();
        mode_dd.connect_selected_notify(move |dd| {
            let mode = if dd.selected() == 1 {
                "manual"
            } else {
                "theme"
            };
            s.set_accent_mode(mode);
            cb();
        });
    }

    if let Some(swatches) = builder.object::<gtk::FlowBox>("accent_swatches") {
        let current_hex = settings.accent_color().to_ascii_lowercase();
        for preset in PRESETS {
            let btn = gtk::Button::with_label(preset.name);
            btn.add_css_class("rcode-swatch-btn");
            if current_hex == preset.hex {
                btn.add_css_class("selected");
            }
            let hex = preset.hex;
            let s = settings.clone();
            let cb = on_changed.clone();
            let sw_ref = swatches.clone();
            btn.connect_clicked(move |clicked| {
                s.set_accent_mode("manual");
                s.set_accent_color(hex);
                let mut child = sw_ref.first_child();
                while let Some(item) = child {
                    if let Some(b) = item
                        .first_child()
                        .and_then(|c| c.downcast::<gtk::Button>().ok())
                    {
                        b.remove_css_class("selected");
                    }
                    child = item.next_sibling();
                }
                clicked.add_css_class("selected");
                cb();
            });
            swatches.append(&btn);
        }
    }

    if let Some(spin) = builder.object::<gtk::SpinButton>("tab_width_spin") {
        spin.set_value(f64::from(settings.tab_width()));
        if settings.snippets.is_locked("tab-width") {
            spin.set_sensitive(false);
            if let Some(lock) = builder.object::<gtk::Label>("tab_width_lock") {
                lock.set_visible(true);
            }
        } else {
            let s = settings.clone();
            let cb = on_changed.clone();
            spin.connect_value_changed(move |sp| {
                s.set_tab_width(sp.value().round() as u32);
                cb();
            });
        }
    }

    wire_switch(
        &builder,
        "insert_spaces_switch",
        settings.insert_spaces(),
        {
            let s = settings.clone();
            let cb = on_changed.clone();
            move |v| {
                s.set_insert_spaces(v);
                cb();
            }
        },
    );
    wire_switch(
        &builder,
        "line_numbers_switch",
        settings.show_line_numbers(),
        {
            let s = settings.clone();
            let cb = on_changed.clone();
            move |v| {
                s.set_show_line_numbers(v);
                cb();
            }
        },
    );
    wire_switch(
        &builder,
        "reduced_motion_switch",
        settings.reduced_motion(),
        {
            let s = settings.clone();
            let cb = on_changed.clone();
            move |v| {
                s.set_reduced_motion(v);
                cb();
            }
        },
    );
    wire_switch(
        &builder,
        "reduced_transparency_switch",
        settings.reduced_transparency(),
        {
            let s = settings.clone();
            let cb = on_changed.clone();
            move |v| {
                s.set_reduced_transparency(v);
                cb();
            }
        },
    );
    wire_switch(
        &builder,
        "high_contrast_switch",
        settings.high_contrast(),
        {
            let s = settings.clone();
            let cb = on_changed.clone();
            move |v| {
                s.set_high_contrast(v);
                cb();
            }
        },
    );
    wire_switch(&builder, "power_saver_switch", settings.power_saver(), {
        let s = settings.clone();
        let cb = on_changed.clone();
        move |v| {
            s.set_power_saver(v);
            cb();
        }
    });

    if let Some(dd) = builder.object::<gtk::DropDown>("line_ending_dropdown") {
        let idx = match settings.line_ending() {
            LineEnding::Lf => 0,
            LineEnding::Crlf => 1,
            LineEnding::Cr => 2,
        };
        dd.set_selected(idx);
        let s = settings.clone();
        let cb = on_changed.clone();
        dd.connect_selected_notify(move |widget| {
            let ending = match widget.selected() {
                1 => LineEnding::Crlf,
                2 => LineEnding::Cr,
                _ => LineEnding::Lf,
            };
            s.set_line_ending(ending);
            cb();
        });
    }

    if let Some(summary) = builder.object::<gtk::Label>("snippets_summary") {
        let count = settings.snippets.values.len();
        let conflicts = settings.snippets.conflicts.len();
        let warnings = settings.snippets.warnings.len();
        if count == 0 && conflicts == 0 && warnings == 0 {
            summary.set_label("No snippet overrides loaded from conf.d.");
        } else {
            let mut text = format!("{count} snippet value(s) loaded.");
            if conflicts > 0 {
                text.push_str(&format!(
                    "\n{conflicts} conflict(s) resolved by load order."
                ));
            }
            for warn in &settings.snippets.warnings {
                text.push_str(&format!("\nWarning: {warn}"));
            }
            summary.set_label(&text);
        }
    }

    let win_esc = win.clone();
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            win_esc.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    win.add_controller(keys);

    win.present();
}

fn wire_switch(
    builder: &gtk::Builder,
    name: &str,
    initial: bool,
    on_toggle: impl Fn(bool) + 'static,
) {
    if let Some(sw) = builder.object::<gtk::Switch>(name) {
        sw.set_active(initial);
        sw.connect_state_set(move |_, state| {
            on_toggle(state);
            glib::Propagation::Proceed
        });
    }
}
