use super::{button, glyph, panel_surfaces, text};
use glib::DateTime;
use gtk::{
    Box as Stack,
    Orientation::{Horizontal, Vertical},
    gdk,
    prelude::*,
};
use std::{cell::RefCell, rc::Rc};

fn local_day() -> DateTime {
    let (y, m, d) = DateTime::now_local().unwrap().ymd();
    DateTime::from_utc(y, m, d, 12, 0, 0.).unwrap()
}

pub struct Calendar {
    window: gtk::ApplicationWindow,
    outside: gtk::ApplicationWindow,
    heading: gtk::Label,
    caption: gtk::Label,
    detail: gtk::Label,
    back: gtk::Button,
    forward: gtk::Button,
    today: gtk::Button,
    days: Vec<gtk::Button>,
    selected: RefCell<DateTime>,
}
impl Calendar {
    pub fn open(app: &gtk::Application) -> Rc<Self> {
        let (outside, window) = panel_surfaces(app, true);
        window.set_title(Some("Field Notes · Calendar"));
        let sheet = Stack::new(Vertical, 12);
        sheet.add_css_class("sheet");
        sheet.add_css_class("calendar-sheet");
        sheet.set_size_request(380, -1);
        let header = Stack::new(Horizontal, 4);
        let heading = text("", "title");
        heading.set_margin_start(7);
        let back = glyph("go-previous-symbolic", "Previous month (Page Up)");
        let forward = glyph("go-next-symbolic", "Next month (Page Down)");
        let close = glyph("window-close-symbolic", "Close calendar (Esc)");
        header.append(&heading);
        header.append(&back);
        header.append(&forward);
        header.append(&close);
        sheet.append(&header);
        let grid = gtk::Grid::builder()
            .column_homogeneous(true)
            .row_spacing(3)
            .column_spacing(3)
            .hexpand(true)
            .build();
        for (col, name) in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
            .iter()
            .enumerate()
        {
            let label = gtk::Label::new(Some(name));
            label.add_css_class("weekday");
            if col >= 5 {
                label.add_css_class("weekend");
            }
            grid.attach(&label, col as i32, 0, 1, 1);
        }
        let days = (0..42)
            .map(|i| {
                let b = button("", "day");
                if i % 7 >= 5 {
                    b.add_css_class("weekend");
                }
                grid.attach(&b, i % 7, i / 7 + 1, 1, 1);
                b
            })
            .collect();
        sheet.append(&grid);
        let footer = Stack::new(Horizontal, 8);
        footer.add_css_class("footer");
        let summary = Stack::new(Vertical, 2);
        summary.set_margin_start(7);
        let caption = text("", "name");
        let detail = text("", "secondary");
        summary.append(&caption);
        summary.append(&detail);
        footer.append(&summary);
        let today = button("Today", "action");
        today.set_tooltip_text(Some("Jump to today (Home)"));
        footer.append(&today);
        sheet.append(&footer);
        window.set_child(Some(&sheet));
        let c = Rc::new(Self {
            window,
            outside,
            heading,
            back,
            forward,
            today,
            caption,
            detail,
            days,
            selected: RefCell::new(local_day()),
        });
        close.connect_clicked(callback!(c, p, p.dismiss()));
        c.today
            .connect_clicked(callback!(c, p, p.select(local_day())));
        c.back.connect_clicked(callback!(c, p, p.shift(-1, 0)));
        c.forward.connect_clicked(callback!(c, p, p.shift(1, 0)));
        for (i, b) in c.days.iter().enumerate() {
            b.connect_clicked(callback!(c, p, {
                let date = month_days(&p.selected.borrow())[i].clone();
                p.select(date);
            }));
        }
        let pointer = gtk::GestureClick::new();
        pointer.set_button(0);
        let weak = Rc::downgrade(&c);
        pointer.connect_pressed(move |_, _, _, _| {
            if let Some(p) = weak.upgrade() {
                p.dismiss();
            }
        });
        c.outside.add_controller(pointer);
        let weak = Rc::downgrade(&c);
        c.window.connect_close_request(move |_| {
            if let Some(p) = weak.upgrade() {
                p.dismiss();
            }
            glib::Propagation::Stop
        });
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&c);
        keys.connect_key_pressed(move |_, key, _, mods| {
            let Some(p) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let step = if mods.contains(gdk::ModifierType::SHIFT_MASK) {
                12
            } else {
                1
            };
            match key {
                gdk::Key::Escape => p.dismiss(),
                gdk::Key::Home => p.select(local_day()),
                gdk::Key::Left => p.shift(0, -1),
                gdk::Key::Right => p.shift(0, 1),
                gdk::Key::Up => p.shift(0, -7),
                gdk::Key::Down => p.shift(0, 7),
                gdk::Key::Page_Up => p.shift(-step, 0),
                gdk::Key::Page_Down => p.shift(step, 0),
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        c.window.add_controller(keys);
        c.select(local_day());
        c.outside.present();
        c.window.present();
        let weak = Rc::downgrade(&c);
        let mut previous = local_day();
        glib::timeout_add_seconds_local(30, move || {
            let Some(p) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let now = local_day();
            if now.ymd() != previous.ymd() {
                let selection = p.selected.borrow().clone();
                p.select(if selection.ymd() == previous.ymd() {
                    now.clone()
                } else {
                    selection
                });
                previous = now;
            }
            glib::ControlFlow::Continue
        });
        c
    }
    pub fn dismiss(&self) {
        self.outside.destroy();
        self.window.destroy();
    }
    fn shift(&self, months: i32, days: i32) {
        let date = self.selected.borrow().clone();
        if let Ok(d) = date.add_months(months).and_then(|v| v.add_days(days)) {
            self.select(d);
        }
    }
    fn select(&self, date: DateTime) {
        if !(2..=9998).contains(&date.year()) {
            return;
        }
        let now = local_day();
        self.heading.set_text(&date.format("%B %Y").unwrap());
        self.caption.set_text(&date.format("%A, %-d %B").unwrap());
        self.detail.set_text(&format!(
            "Week {}  ·  Day {} of {}",
            date.week_of_year(),
            date.day_of_year(),
            date.year()
        ));
        for (b, d) in self.days.iter().zip(month_days(&date)) {
            let chosen = d.ymd() == date.ymd();
            let today = d.ymd() == now.ymd();
            b.set_label(&d.day_of_month().to_string());
            for (class, apply) in [
                ("other-month", d.month() != date.month()),
                ("current-day", today),
                ("selected", chosen),
            ] {
                if apply {
                    b.add_css_class(class);
                } else {
                    b.remove_css_class(class);
                }
            }
            let mut name = d.format("%A, %-d %B %Y").unwrap().to_string();
            if today {
                name.push_str(", today");
            }
            if chosen {
                name.push_str(", selected");
            }
            b.update_property(&[gtk::accessible::Property::Label(&name)]);
            b.set_focusable(chosen);
            if chosen {
                b.grab_focus();
            }
        }
        self.selected.replace(date);
    }
}

// Dates are civil days, not instants. Use UTC noon for DST-free day arithmetic.
fn month_days(date: &DateTime) -> Vec<DateTime> {
    let first = date.add_days(1 - date.day_of_month()).unwrap();
    let offset = 1 - first.day_of_week();
    (0..42)
        .map(|i| first.add_days(offset + i).unwrap())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn month_grid_starts_on_monday_and_includes_leap_day() {
        let feb = glib::DateTime::from_utc(2024, 2, 29, 12, 0, 0.).unwrap();
        let dates = month_days(&feb);
        assert_eq!(dates.len(), 42);
        assert_eq!(dates[0].ymd(), (2024, 1, 29));
        assert_eq!(dates[31].ymd(), (2024, 2, 29));
        assert_eq!(dates[32].ymd(), (2024, 3, 1));
        assert_eq!(dates[41].day_of_week(), 7);
    }
    #[test]
    #[ignore = "requires a running Wayland layer-shell session"]
    fn calendar_interaction() {
        gtk::init().unwrap();
        let app = gtk::Application::builder()
            .application_id("io.fieldnotes.DateTest")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        app.register(gio::Cancellable::NONE).unwrap();
        super::super::style();
        let c = Calendar::open(&app);
        let date = DateTime::from_utc(2024, 1, 31, 12, 0, 0.).unwrap();
        c.select(date);
        c.forward.emit_clicked();
        assert_eq!(c.selected.borrow().ymd(), (2024, 2, 29));
        c.days[32].emit_clicked();
        assert_eq!(c.selected.borrow().ymd(), (2024, 3, 1));
        c.back.emit_clicked();
        assert_eq!(c.selected.borrow().ymd(), (2024, 2, 1));
        c.today.emit_clicked();
        assert_eq!(c.selected.borrow().ymd(), local_day().ymd());
        assert_eq!(
            c.days
                .iter()
                .filter(|b| b.has_css_class("selected"))
                .count(),
            1
        );
        c.dismiss();
        assert!(app.windows().is_empty());
    }
    #[test]
    fn january_crosses_calendar_year_and_iso_week() {
        let jan = glib::DateTime::from_utc(2027, 1, 1, 12, 0, 0.).unwrap();
        let dates = month_days(&jan);
        assert_eq!(dates[0].ymd(), (2026, 12, 28));
        assert_eq!(dates[4].week_of_year(), 53);
        assert_eq!(dates[7].week_of_year(), 1);
    }
}
