use std::rc::Rc;

use gtk::prelude::*;
use gtk4 as gtk;

use crate::tabs::model::LineEnding;

pub fn build_line_ending_popover(
    current: LineEnding,
    on_select: Rc<dyn Fn(LineEnding)>,
) -> gtk::Popover {
    let pop = gtk::Popover::new();
    pop.set_has_arrow(false);
    pop.set_position(gtk::PositionType::Top);

    let body = gtk::Box::new(gtk::Orientation::Vertical, 2);
    body.set_width_request(210);

    let header = gtk::Label::new(Some("Line endings"));
    header.set_halign(gtk::Align::Start);
    header.add_css_class("rcode-menu-header");
    body.append(&header);

    let choices = [
        (LineEnding::Lf, "LF", "Unix & macOS"),
        (LineEnding::Crlf, "CRLF", "Windows"),
        (LineEnding::Cr, "CR", "Classic Mac OS"),
    ];

    for (ending, title, hint) in choices {
        let btn = gtk::Button::new();
        btn.add_css_class("rcode-menu-item");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let check = gtk::Image::from_icon_name("rcode-check");
        check.set_pixel_size(14);
        check.set_opacity(if ending == current { 1.0 } else { 0.0 });
        row.append(&check);

        let lbl = gtk::Label::new(Some(title));
        lbl.set_hexpand(true);
        lbl.set_halign(gtk::Align::Start);
        row.append(&lbl);

        let desc = gtk::Label::new(Some(hint));
        desc.add_css_class("rcode-menu-shortcut");
        row.append(&desc);

        btn.set_child(Some(&row));
        let cb = on_select.clone();
        let pop_ref = pop.clone();
        btn.connect_clicked(move |_| {
            pop_ref.popdown();
            cb(ending);
        });
        body.append(&btn);
    }

    pop.set_child(Some(&body));
    pop
}
