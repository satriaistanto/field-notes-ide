use super::{Horizontal, Stack, Vertical, button, glyph, icon, panel_surfaces, paragraph, text};
use crate::{
    display::Display,
    power::{self, Change, Data},
};
use gtk::{gdk, prelude::*};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
};

const PROFILES: [(&str, &str); 3] = [
    ("power-saver", "Saver"),
    ("balanced", "Balanced"),
    ("performance", "Performance"),
];
const RATES: [u32; 2] = [60, 90];
pub struct Battery {
    outside: gtk::ApplicationWindow,
    window: gtk::ApplicationWindow,
    percent: gtk::Label,
    status: gtk::Label,
    eta: gtk::Label,
    level: gtk::ProgressBar,
    summary: gtk::Label,
    graph: gtk::DrawingArea,
    caption: gtk::Label,
    controls: Stack,
    limit: gtk::Switch,
    limit_hint: gtk::Label,
    rates: [gtk::Button; 2],
    profiles: [gtk::Button; 3],
    expand: gtk::Button,
    details: gtk::Label,
    note: gtk::Label,
    write_error: RefCell<Option<String>>,
    bus: OnceCell<gio::DBusConnection>,
    subs: RefCell<Vec<gio::SignalSubscription>>,
    closed: Cell<bool>,
    busy: Cell<bool>,
    syncing: Cell<bool>,
    dirty: Cell<bool>,
}
fn segments<const N: usize>(parent: &Stack, names: [&str; N]) -> [gtk::Button; N] {
    let row = Stack::new(Horizontal, 3);
    row.add_css_class("segments");
    row.set_homogeneous(true);
    let buttons = names.map(|name| {
        let b = button(name, "segment");
        row.append(&b);
        b
    });
    parent.append(&row);
    buttons
}
fn choose(b: &gtk::Button, on: bool) {
    if on {
        b.add_css_class("primary")
    } else {
        b.remove_css_class("primary")
    }
}
fn wh(v: Option<f64>) -> String {
    v.map_or_else(|| "—".into(), |n| format!("{n:.2} Wh"))
}
fn refresh_notice(write_error: Option<&str>, read_error: Option<&str>) -> Option<String> {
    match (write_error, read_error) {
        (Some(write), Some(read)) => Some(format!("{write}\nRefresh failed: {read}")),
        _ => write_error.or(read_error).map(str::to_owned),
    }
}
impl Battery {
    pub fn open(app: &gtk::Application) -> Rc<Self> {
        let (outside, window) = panel_surfaces(app, false);
        window.set_title(Some("Field Notes · Battery"));
        let sheet = Stack::new(Vertical, 10);
        sheet.add_css_class("sheet");
        sheet.add_css_class("battery-sheet");
        sheet.set_size_request(380, -1);
        let top = Stack::new(Horizontal, 10);
        top.add_css_class("header");
        let mark = icon("battery-symbolic", 22);
        mark.add_css_class("logo");
        top.append(&mark);
        top.append(&text("Battery", "title"));
        let close = glyph("window-close-symbolic", "Close (Esc)");
        top.append(&close);
        sheet.append(&top);
        let hero = Stack::new(Vertical, 6);
        hero.add_css_class("energy-card");
        let row = Stack::new(Horizontal, 10);
        let percent = text("—", "charge");
        row.append(&percent);
        let meta = Stack::new(Vertical, 1);
        meta.set_valign(gtk::Align::Center);
        let eta = text("Reading…", "name");
        let status = text("", "secondary");
        for l in [&eta, &status] {
            l.set_xalign(1.);
            meta.append(l)
        }
        row.append(&meta);
        hero.append(&row);
        let level = gtk::ProgressBar::new();
        hero.append(&level);
        sheet.append(&hero);
        let controls = Stack::new(Vertical, 8);
        controls.set_sensitive(false);
        let row = Stack::new(Horizontal, 8);
        row.set_margin_top(3);
        row.set_margin_bottom(3);
        let label = Stack::new(Vertical, 2);
        label.append(&text("Charge limit", "name"));
        let limit_hint = text("Checking charge limit…", "secondary");
        limit_hint.set_max_width_chars(37);
        label.append(&limit_hint);
        row.append(&label);
        let limit = gtk::Switch::builder()
            .valign(gtk::Align::Center)
            .tooltip_text("Enable or disable the charge limit")
            .build();
        row.append(&limit);
        controls.append(&row);
        let rate = Stack::new(Horizontal, 6);
        rate.append(&text("Refresh rate", "name"));
        let rates = segments(&rate, ["60 Hz", "90 Hz"]);
        controls.append(&rate);
        let caption = text("Checking display…", "secondary");
        caption.set_max_width_chars(46);
        controls.append(&caption);
        controls.append(&text("Power profile", "name"));
        let profiles = segments(&controls, PROFILES.map(|(_, label)| label));
        sheet.append(&controls);
        let note = paragraph("", "notice");
        note.set_visible(false);
        sheet.append(&note);
        let chart = Stack::new(Vertical, 4);
        chart.add_css_class("energy-card");
        let labels = Stack::new(Horizontal, 6);
        labels.append(&text("Battery draw", "name"));
        let range = text("Last 10 min", "secondary");
        range.set_xalign(1.);
        labels.append(&range);
        chart.append(&labels);
        let graph = gtk::DrawingArea::new();
        graph.set_content_height(58);
        chart.append(&graph);
        let summary = text("Reading history…", "secondary");
        summary.set_max_width_chars(45);
        chart.append(&summary);
        sheet.append(&chart);
        let expand = button("Battery health", "link");
        sheet.append(&expand);
        let details = gtk::Label::builder().xalign(0.).visible(false).build();
        details.add_css_class("value");
        details.set_margin_start(10);
        sheet.append(&details);
        window.set_child(Some(&sheet));
        let b = Rc::new(Self {
            outside,
            window,
            percent,
            status,
            eta,
            level,
            summary,
            graph,
            caption,
            controls,
            limit,
            limit_hint,
            rates,
            profiles,
            expand,
            details,
            note,
            write_error: RefCell::default(),
            bus: OnceCell::new(),
            subs: RefCell::default(),
            closed: Cell::new(false),
            busy: Cell::new(false),
            syncing: Cell::new(false),
            dirty: Cell::new(false),
        });
        close.connect_clicked(callback!(b, p, p.dismiss()));
        b.expand.connect_clicked(callback!(b, p, {
            p.details.set_visible(!p.details.is_visible());
            p.disclosure();
        }));
        for (btn, (id, _)) in b.profiles.iter().zip(PROFILES) {
            btn.connect_clicked(callback!(b, p, p.update(Some(Change::Profile(id)))));
        }
        for (btn, hz) in b.rates.iter().zip(RATES) {
            btn.connect_clicked(callback!(b, p, p.update(Some(Change::Rate(hz)))));
        }
        let weak = Rc::downgrade(&b);
        b.limit.connect_state_set(move |s, on| {
            if let Some(p) = weak.upgrade() {
                if p.syncing.get() {
                    return glib::Propagation::Proceed;
                }
                let old = s.state();
                p.switch(old);
                if old != on {
                    p.update(Some(Change::Limit(on)));
                }
            }
            glib::Propagation::Stop
        });
        let click = gtk::GestureClick::new();
        click.set_button(0);
        let weak = Rc::downgrade(&b);
        click.connect_pressed(move |_, _, _, _| {
            if let Some(p) = weak.upgrade() {
                p.dismiss();
            }
        });
        b.outside.add_controller(click);
        let key = gtk::EventControllerKey::new();
        let weak = Rc::downgrade(&b);
        key.connect_key_pressed(move |_, k, _, _| {
            if k == gdk::Key::Escape
                && let Some(p) = weak.upgrade()
            {
                p.dismiss();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        b.window.add_controller(key);
        let weak = Rc::downgrade(&b);
        b.window.connect_close_request(move |_| {
            if let Some(p) = weak.upgrade() {
                p.dismiss();
            }
            glib::Propagation::Stop
        });
        b.outside.present();
        b.window.present();
        close.grab_focus();
        let p = b.clone();
        glib::spawn_future_local(async move {
            let bus = gio::bus_get_future(gio::BusType::System).await;
            if p.closed.get() {
                return;
            }
            let Ok(bus) = bus else {
                p.finish_refresh(Err("Cannot reach the system bus".into()), None);
                return;
            };
            for (service, path) in [power::BAT, power::PPD] {
                let weak = Rc::downgrade(&p);
                let sub = bus.subscribe_to_signal(
                    Some(service),
                    Some(power::PROPS),
                    Some("PropertiesChanged"),
                    Some(path),
                    None,
                    gio::DBusSignalFlags::NONE,
                    move |_| {
                        if let Some(p) = weak.upgrade() {
                            p.update(None);
                        }
                    },
                );
                p.subs.borrow_mut().push(sub);
            }
            let _ = p.bus.set(bus);
            p.update(None);
        });
        b
    }
    pub fn dismiss(&self) {
        if self.closed.replace(true) {
            return;
        }
        self.subs.borrow_mut().clear();
        self.outside.destroy();
        self.window.destroy();
    }
    fn disclosure(&self) {
        self.expand.set_label(if self.details.is_visible() {
            "Hide battery details  ▴"
        } else {
            "Battery health & cycles  ▾"
        });
    }

    fn switch(&self, state: bool) {
        self.syncing.set(true);
        self.limit.set_state(state);
        self.limit.set_active(state);
        self.syncing.set(false);
    }
    fn update(self: &Rc<Self>, change: Option<Change>) {
        if self.closed.get() {
            return;
        }
        if self.busy.replace(true) {
            self.dirty.set(true);
            return;
        }
        self.controls.set_sensitive(false);
        if change.is_some() {
            self.note.set_visible(false);
        }
        let p = self.clone();
        glib::spawn_future_local(async move {
            let bus = p.bus.get().unwrap();
            let _hold = p.window.application().map(|a| a.hold());
            if let Some(c) = change {
                let error = power::apply(bus, c).await.err();
                p.write_error.replace(error);
            }
            let data = power::read(bus).await;
            let display = if data.is_ok() {
                gio::spawn_blocking(Display::read).await.ok().flatten()
            } else {
                None
            };
            if p.closed.get() {
                return;
            }
            p.finish_refresh(data, display);
            p.busy.set(false);
            if p.dirty.replace(false) {
                p.update(None);
            }
        });
    }
    fn finish_refresh(&self, data: Result<Data, String>, display: Option<Display>) {
        let notice = refresh_notice(
            self.write_error.borrow().as_deref(),
            data.as_ref().err().map(String::as_str),
        );
        self.note.set_label(notice.as_deref().unwrap_or_default());
        self.note.set_visible(notice.is_some());
        self.controls.set_sensitive(data.is_ok());
        match data {
            Ok(d) => self.render(d, display),
            Err(_) => {
                self.render(Data::default(), None);
                self.eta.set_label("Unavailable");
                self.status.set_label("No live data");
            }
        }
    }
    fn render(&self, d: Data, screen: Option<Display>) {
        self.percent
            .set_label(&d.percent.map_or_else(|| "—".into(), |p| format!("{p:.0}%")));
        self.eta.set_label(&d.time);
        let state = match d.state {
            1 => "Charging",
            2 => "Discharging",
            3 => "Empty",
            4..=6 => "Plugged in",
            _ => "Unknown",
        };
        self.status.set_label(
            &d.watts
                .map_or_else(|| state.to_string(), |w| format!("{state} · {w:.1} W")),
        );
        let value = d.percent.unwrap_or(0.);
        self.level.set_fraction(value / 100.);
        let tone = match d.state {
            1 => "charging",
            _ if value <= 15. => "critical",
            _ if value <= 30. => "warning",
            _ => "normal",
        };
        self.level.set_css_classes(&[tone]);
        self.level.set_visible(d.percent.is_some());
        self.switch(d.limit.unwrap_or(false));
        self.limit_hint.set_label(match d.limit {
            Some(true) => "Charge limit enabled",
            Some(false) => "Charge limit disabled",
            None => "Charge control unavailable",
        });
        self.limit.set_sensitive(d.limit.is_some());
        self.limit.set_tooltip_text(Some(if d.limit.is_some() {
            "Enable or disable the charge limit"
        } else {
            "Charge control unavailable"
        }));
        for (btn, hz) in self.rates.iter().zip(RATES) {
            choose(btn, screen.as_ref().is_some_and(|s| s.current == hz));
            btn.set_sensitive(
                screen
                    .as_ref()
                    .is_some_and(|s| s.mode(hz).is_some() && s.mode(s.current).is_some()),
            );
        }
        self.caption.set_label(&match screen {
            None => "Built-in display unavailable".into(),
            Some(s) if RATES.iter().all(|hz| s.mode(*hz).is_some()) => {
                format!("Internal display · {} Hz", s.current)
            }
            Some(s) if s.current == 90 => "60 Hz unavailable at this resolution".into(),
            Some(s) => format!("{} Hz now · other rates unavailable", s.current),
        });
        for (b, (id, _)) in self.profiles.iter().zip(PROFILES) {
            b.set_visible(d.profiles.is_empty() || d.profiles.iter().any(|s| s == id));
            b.set_sensitive(!d.profiles.is_empty());
            choose(b, d.profile.as_deref() == Some(id));
        }
        let health = d.health.map_or_else(|| "—".into(), |v| format!("{v:.1}%"));
        let cycles = d.cycles.map_or_else(|| "—".into(), |v| v.to_string());
        self.details.set_label(&format!("Health  {health}      ·      Cycles  {cycles}\nRemaining  {}     /     Full  {}\nDesign capacity  {}",wh(d.energy),wh(d.full),wh(d.design)));
        self.disclosure();
        self.draw(d.history, d.now);
    }
    fn draw(&self, points: Option<Vec<(u32, f64)>>, now: u32) {
        self.graph
            .set_visible(points.as_ref().is_some_and(|p| !p.is_empty()));
        let Some(points) = points else {
            self.summary.set_label("Battery history unavailable");
            return;
        };
        if points.is_empty() {
            self.summary.set_label("No recent discharge samples");
            return;
        }
        let peak = points.iter().map(|p| p.1).fold(0., f64::max);
        let mean = points.iter().map(|p| p.1).sum::<f64>() / points.len() as f64;
        self.summary.set_label(&format!(
            "Average  {mean:.1} W      ·      Peak  {peak:.1} W"
        ));
        self.graph.set_draw_func(move |_, cr, w, h| {
            let (w, h) = (f64::from(w) - 6., f64::from(h) - 8.);
            cr.translate(3., 4.);
            cr.set_source_rgba(0.18, 0.32, 0.25, 0.15);
            cr.set_line_width(1.);
            for y in [0., h / 2., h] {
                cr.move_to(0., y);
                cr.line_to(w, y);
                let _ = cr.stroke();
            }
            cr.set_line_width(2.2);
            cr.set_line_join(gtk::cairo::LineJoin::Round);
            cr.set_source_rgb(0.19, 0.37, 0.27);
            let mut last = None;
            for &(t, v) in &points {
                let x = w * (1. - f64::from(now - t) / 600.);
                let y = h * (1. - v / peak.max(1.));
                if last.is_some_and(|prev| t - prev <= 75) {
                    cr.line_to(x, y)
                } else {
                    cr.move_to(x, y)
                }
                last = Some(t);
            }
            let _ = cr.stroke();
            for &(t, v) in &points {
                let x = w * (1. - f64::from(now - t) / 600.);
                let y = h * (1. - v / peak.max(1.));
                cr.arc(x, y, 2.3, 0., std::f64::consts::TAU);
                let _ = cr.fill();
            }
        });
        self.graph.queue_draw();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refresh_failure_does_not_hide_write_failure() {
        let write = "Permission denied by the system.";
        let read = "No battery detected";
        let both = refresh_notice(Some(write), Some(read)).unwrap();
        assert!(both.contains(write));
        assert!(both.contains(read));
        assert_eq!(refresh_notice(Some(write), None).as_deref(), Some(write));
        assert_eq!(refresh_notice(None, Some(read)).as_deref(), Some(read));
        assert_eq!(refresh_notice(None, None), None);
    }
    #[test]
    #[ignore = "needs Wayland and a real UPower device"]
    fn battery_interaction() {
        gtk::init().unwrap();
        let app = gtk::Application::builder()
            .application_id("io.fieldnotes.TestBattery")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        app.register(None::<&gio::Cancellable>).unwrap();
        super::super::style();
        let b = Battery::open(&app);
        let ctx = glib::MainContext::default();
        ctx.block_on(glib::timeout_future(std::time::Duration::from_millis(900)));
        assert!(b.percent.text().contains('%'));
        assert!(!b.note.is_visible(), "{}", b.note.text());
        println!(
            "{} {} {} | {} | {} | {}",
            b.percent.text(),
            b.status.text(),
            b.eta.text(),
            b.caption.text(),
            b.summary.text(),
            b.details.text()
        );
        assert!(!b.details.is_visible());
        b.expand.emit_clicked();
        assert!(b.details.is_visible());
        assert!(b.details.text().contains("Wh"));
        b.expand.emit_clicked();
        assert!(!b.details.is_visible());
        b.dismiss();
        assert!(!b.window.is_visible());
        assert!(!b.outside.is_visible());
    }
}
