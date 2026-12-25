use crate::{
    logic::{Mode, plain},
    model::*,
};
use gtk::{
    Box as Stack,
    Orientation::{Horizontal, Vertical},
    gdk,
    prelude::*,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
    time::Duration,
};

#[cfg(test)]
#[path = "ui_test.rs"]
mod tests;

pub fn style() {
    let css = gtk::CssProvider::new();
    css.load_from_string(include_str!("../assets/style.css"));
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().unwrap(),
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_USER + 1,
    );
}
fn text(s: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::builder()
        .label(plain(s))
        .xalign(0.)
        .hexpand(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .max_width_chars(28)
        .build();
    label.add_css_class(class);
    label
}
fn paragraph(s: &str, class: &str) -> gtk::Label {
    let l = text(s, class);
    l.set_ellipsize(gtk::pango::EllipsizeMode::None);
    l.set_wrap(true);
    l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    l
}
fn icon(name: &str, size: i32) -> gtk::Image {
    gtk::Image::builder()
        .icon_name(name)
        .pixel_size(size)
        .build()
}
fn button(label: &str, class: &str) -> gtk::Button {
    let b = gtk::Button::with_label(label);
    b.add_css_class(class);
    b
}
fn glyph(name: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(name);
    b.set_tooltip_text(Some(tip));
    b.add_css_class("glyph");
    b
}
fn surface(app: &gtk::Application, ns: &str) -> gtk::ApplicationWindow {
    let w = gtk::ApplicationWindow::builder()
        .application(app)
        .decorated(false)
        .resizable(false)
        .title("Field Notes")
        .build();
    w.add_css_class(ns);
    w.init_layer_shell();
    w.set_namespace(Some(ns));
    w.set_layer(Layer::Overlay);
    w.set_exclusive_zone(0);
    w.set_anchor(Edge::Top, true);
    w.set_anchor(Edge::Right, true);
    w
}
fn panel_surfaces(
    app: &gtk::Application,
    center: bool,
) -> (gtk::ApplicationWindow, gtk::ApplicationWindow) {
    let outside = surface(app, "fn-dismiss");
    // Let the compositor stretch the dismiss target below the bar. Keep it
    // below the panel even if the surfaces attach buffers out of order.
    outside.set_resizable(true);
    outside.set_layer(Layer::Top);
    outside.set_anchor(Edge::Left, true);
    outside.set_anchor(Edge::Bottom, true);
    outside.set_keyboard_mode(KeyboardMode::None);
    let w = surface(app, "fn-connectivity");
    w.set_margin(Edge::Top, 8);
    if center {
        w.set_anchor(Edge::Right, false);
    } else {
        w.set_margin(Edge::Right, 12);
    }
    w.set_keyboard_mode(KeyboardMode::Exclusive);
    (outside, w)
}
// Weak handles keep removed rows and dismissed panels from retaining their windows.
macro_rules! callback {
    ($p:ident,$this:ident,$body:expr) => {{
        let weak = Rc::downgrade(&$p);
        move |_| {
            if let Some($this) = weak.upgrade() {
                $body;
            }
        }
    }};
}

#[path = "battery.rs"]
pub mod battery;
#[path = "calendar.rs"]
pub mod calendar;

pub struct Panel {
    pub mode: Mode,
    window: gtk::ApplicationWindow,
    outside: gtk::ApplicationWindow,
    status: gtk::Label,
    note: gtk::Label,
    power: gtk::Switch,
    scan: gtk::Button,
    body: Stack,
    footer: Stack,
    settings: gtk::Button,
    bus: OnceCell<gio::DBusConnection>,
    subscriptions: RefCell<Vec<gio::SignalSubscription>>,
    snapshot: RefCell<Option<Snapshot>>,
    detail: Cell<bool>,
    expanded: Cell<bool>,
    busy: Cell<bool>,
    closed: Cell<bool>,
    reading: Cell<bool>,
    changed: Cell<bool>,
    queued: Cell<bool>,
    scanning: Cell<bool>,
    timer: RefCell<Option<glib::SourceId>>,
    pending: RefCell<Option<Prompt>>,
}
impl Panel {
    pub fn open(app: &gtk::Application, mode: Mode) -> Rc<Self> {
        let (outside, w) = panel_surfaces(app, false);
        let root = Stack::new(Vertical, 10);
        root.add_css_class("sheet");
        root.set_size_request(380, -1);
        let header = Stack::new(Horizontal, 11);
        header.add_css_class("header");
        let logo = icon(
            if mode == Mode::Wifi {
                "network-wireless-symbolic"
            } else {
                "bluetooth-symbolic"
            },
            22,
        );
        logo.add_css_class("logo");
        header.append(&logo);
        let titles = Stack::new(Vertical, 1);
        titles.append(&text(mode.title(), "title"));
        let status = text("Loading…", "secondary");
        titles.append(&status);
        header.append(&titles);
        let power = gtk::Switch::builder()
            .valign(gtk::Align::Center)
            .sensitive(false)
            .tooltip_text(format!("Toggle {}", mode.title()))
            .build();
        header.append(&power);
        let close = glyph("window-close-symbolic", "Close (Esc)");
        header.append(&close);
        root.append(&header);
        let note = paragraph("", "notice");
        note.set_visible(false);
        root.append(&note);
        let body = Stack::new(Vertical, 4);
        root.append(&body);
        let footer = Stack::new(Horizontal, 6);
        footer.add_css_class("footer");
        let settings = button(
            if mode == Mode::Wifi {
                "Network settings"
            } else {
                "Bluetooth settings"
            },
            "link",
        );
        let spacer = Stack::new(Horizontal, 0);
        spacer.set_hexpand(true);
        let scan = button("Scan", "action");
        scan.set_sensitive(false);
        footer.append(&settings);
        footer.append(&spacer);
        footer.append(&scan);
        root.append(&footer);
        w.set_child(Some(&root));
        let p = Rc::new(Self {
            mode,
            window: w,
            outside,
            status,
            note,
            power,
            scan,
            body,
            footer,
            settings,
            bus: OnceCell::new(),
            subscriptions: RefCell::default(),
            snapshot: RefCell::default(),
            detail: Cell::default(),
            expanded: Cell::default(),
            busy: Cell::default(),
            closed: Cell::default(),
            reading: Cell::default(),
            changed: Cell::default(),
            queued: Cell::default(),
            scanning: Cell::default(),
            timer: RefCell::default(),
            pending: RefCell::default(),
        });
        close.connect_clicked(callback!(p, s, s.dismiss()));
        p.settings.connect_clicked(callback!(p, s, s.advanced()));
        p.scan.connect_clicked(callback!(
            p,
            s,
            if s.scanning.get() {
                s.stop_scan()
            } else {
                s.run(Action::Scan)
            }
        ));
        let weak = Rc::downgrade(&p);
        p.power.connect_state_set(move |_, on| {
            if let Some(s) = weak.upgrade()
                && s.snapshot
                    .borrow()
                    .as_ref()
                    .is_some_and(|v| v.powered != on)
                && !s.busy.get()
            {
                if on {
                    s.run(Action::Power(true));
                } else {
                    s.confirm(None);
                }
            }
            glib::Propagation::Stop
        });
        let click = gtk::GestureClick::new();
        click.set_button(0);
        let weak = Rc::downgrade(&p);
        click.connect_pressed(move |_, _, _, _| {
            if let Some(s) = weak.upgrade() {
                s.dismiss();
            }
        });
        p.outside.add_controller(click);
        let key = gtk::EventControllerKey::new();
        let weak = Rc::downgrade(&p);
        key.connect_key_pressed(move |_, k, _, _| {
            if k == gdk::Key::Escape
                && let Some(s) = weak.upgrade()
            {
                if s.pending.borrow().is_some() {
                    s.reply(None);
                } else if s.detail.get() && !s.busy.get() {
                    s.back();
                } else {
                    s.dismiss();
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        p.window.add_controller(key);
        let weak = Rc::downgrade(&p);
        p.window.connect_close_request(move |_| {
            if let Some(s) = weak.upgrade() {
                s.dismiss();
            }
            glib::Propagation::Stop
        });
        p.outside.present();
        p.window.present();
        close.grab_focus();
        let s = p.clone();
        glib::spawn_future_local(async move {
            let Ok(bus) = gio::bus_get_future(gio::BusType::System).await else {
                s.notify("System bus unavailable.");
                return;
            };
            if s.closed.get() {
                return;
            }
            let weak = Rc::downgrade(&s);
            let sub = bus.subscribe_to_signal(
                Some(mode.service()),
                None,
                None,
                None,
                None,
                gio::DBusSignalFlags::NONE,
                move |_| {
                    if let Some(s) = weak.upgrade() {
                        s.schedule();
                    }
                },
            );
            let weak = Rc::downgrade(&s);
            let owner = bus.subscribe_to_signal(
                Some("org.freedesktop.DBus"),
                Some("org.freedesktop.DBus"),
                Some("NameOwnerChanged"),
                Some("/org/freedesktop/DBus"),
                Some(mode.service()),
                gio::DBusSignalFlags::NONE,
                move |_| {
                    if let Some(s) = weak.upgrade() {
                        s.schedule();
                    }
                },
            );
            s.subscriptions.replace(vec![sub, owner]);
            let _ = s.bus.set(bus);
            s.refresh();
        });
        p
    }
    pub fn dismiss(self: &Rc<Self>) {
        if self.closed.replace(true) {
            return;
        }
        self.subscriptions.borrow_mut().clear();
        self.stop_scan();
        self.reply(None);
        self.outside.destroy();
        self.window.destroy();
    }
    fn advanced(self: &Rc<Self>) {
        let name = if self.mode == Mode::Wifi {
            "nm-connection-editor"
        } else {
            "blueman-manager"
        };
        match std::process::Command::new(name).spawn() {
            Ok(_) => self.dismiss(),
            Err(_) => self.notify("Could not open system settings."),
        }
    }
    fn notify(&self, msg: &str) {
        self.note.set_text(&plain(msg));
        self.note.set_visible(!msg.is_empty());
    }
    fn schedule(self: &Rc<Self>) {
        if self.closed.get() || self.queued.replace(true) {
            return;
        }
        let s = self.clone();
        glib::timeout_add_local_once(Duration::from_millis(350), move || {
            s.queued.set(false);
            s.refresh();
        });
    }
    fn refresh(self: &Rc<Self>) {
        if self.closed.get() {
            return;
        }
        if self.reading.replace(true) {
            self.changed.set(true);
            return;
        }
        let s = self.clone();
        glib::spawn_future_local(async move {
            let state = s.mode.read(s.bus.get().unwrap()).await;
            s.reading.set(false);
            if s.closed.get() {
                return;
            }
            match state {
                Ok(view) => {
                    if s.snapshot.borrow().as_ref() != Some(&view) {
                        s.snapshot.replace(Some(view));
                        if !s.detail.get() {
                            s.list();
                        }
                    }
                }
                Err(msg) => {
                    s.snapshot.take();
                    s.status.set_text("Unavailable");
                    s.power.set_sensitive(false);
                    s.scan.set_sensitive(false);
                    if !s.detail.get() {
                        s.clear();
                        s.notify(&msg);
                    }
                }
            }
            if s.changed.replace(false) {
                s.schedule();
            }
        });
    }
    fn clear(&self) {
        while let Some(child) = self.body.first_child() {
            self.body.remove(&child);
        }
    }
    fn controls(&self) {
        let state = self.snapshot.borrow();
        let ready = !self.busy.get() && !self.detail.get();
        self.power.set_sensitive(ready && state.is_some());
        self.scan.set_sensitive(
            ready
                && (!self.scanning.get() || self.mode == Mode::Bluetooth)
                && state.as_ref().is_some_and(|v| v.powered),
        );
        self.settings.set_sensitive(!self.busy.get());
        self.body
            .set_sensitive(!self.busy.get() || self.pending.borrow().is_some());
    }
    fn back(self: &Rc<Self>) {
        self.notify("");
        self.list();
    }
    fn list(self: &Rc<Self>) {
        let offset = self
            .body
            .first_child()
            .and_then(|w| w.downcast::<gtk::ScrolledWindow>().ok())
            .map(|sw| sw.vadjustment().value())
            .unwrap_or(0.);
        self.clear();
        self.detail.set(false);
        self.footer.set_visible(true);
        self.controls();
        let state = self.snapshot.borrow();
        let Some(view) = state.as_ref() else { return };
        self.power.set_state(view.powered);
        self.power.set_active(view.powered);
        self.status.set_text(&plain(&view.status));
        let rows = Stack::new(Vertical, 3);
        if !view.powered || view.items.is_empty() {
            let msg = if !view.powered {
                format!("Turn on {} to get started.", self.mode.title())
            } else if self.scanning.get() {
                "Looking for nearby devices…".into()
            } else if self.mode == Mode::Wifi {
                "No networks found. Scan to look again.".into()
            } else {
                "No devices yet. Put a device in pairing mode, then scan.".into()
            };
            rows.append(&paragraph(&msg, "empty"));
        } else {
            let offline = Stack::new(Vertical, 3);
            let mut hidden = 0;
            for group in 0..4 {
                let mut first = true;
                for item in view.items.iter().filter(|i| {
                    if i.connected {
                        group == 0
                    } else if i.out_of_range {
                        group == 3
                    } else if i.saved {
                        group == 1
                    } else {
                        group == 2
                    }
                }) {
                    if first && group != 3 {
                        rows.append(&text(
                            self.mode.section(item.connected, item.saved),
                            "section",
                        ));
                        first = false;
                    }
                    let b = gtk::Button::new();
                    b.add_css_class("row");
                    if item.connected {
                        b.add_css_class("connected");
                    }
                    let line = Stack::new(Horizontal, 11);
                    line.append(&icon(&item.icon, 20));
                    let labels = Stack::new(Vertical, 2);
                    labels.append(&text(&item.title, "name"));
                    if !item.subtitle.is_empty() {
                        labels.append(&text(&item.subtitle, "secondary"));
                    }
                    line.append(&labels);
                    if item.connected {
                        line.append(&icon("object-select-symbolic", 17));
                    } else if item.secured && self.mode == Mode::Wifi {
                        line.append(&icon("changes-prevent-symbolic", 14));
                    }
                    line.append(&icon("go-next-symbolic", 13));
                    b.set_child(Some(&line));
                    let item = item.clone();
                    b.connect_clicked(callback!(self, p, p.show_item(&item)));
                    if group == 3 {
                        hidden += 1;
                        offline.append(&b);
                    } else {
                        rows.append(&b);
                    }
                }
            }
            if hidden > 0 {
                let saved = gtk::Expander::builder()
                    .expanded(self.expanded.get())
                    .child(&offline)
                    .build();
                saved.set_label_widget(Some(&text(
                    &format!("Out of range · {hidden} saved"),
                    "section",
                )));
                let weak = Rc::downgrade(self);
                saved.connect_expanded_notify(move |e| {
                    if let Some(s) = weak.upgrade() {
                        s.expanded.set(e.is_expanded());
                    }
                });
                rows.append(&saved);
            }
        }
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(440)
            .child(&rows)
            .build();
        if offset > 0. {
            scroll.connect_map(move |sw| {
                let adj = sw.vadjustment();
                glib::idle_add_local_once(move || adj.set_value(offset));
            });
        }
        self.body.append(&scroll);
    }
    fn page(self: &Rc<Self>, title: &str) {
        self.clear();
        self.notify("");
        self.footer.set_visible(false);
        self.detail.set(true);
        self.controls();
        let h = Stack::new(Horizontal, 8);
        let back = glyph("go-previous-symbolic", "Back");
        back.connect_clicked(callback!(self, p, p.back()));
        if !self.busy.get() {
            h.append(&back);
        }
        h.append(&paragraph(title, "name"));
        self.body.append(&h);
    }
    fn show_item(self: &Rc<Self>, item: &Item) {
        self.page(&item.title);
        let info = Stack::new(Vertical, 6);
        info.add_css_class("info");
        info.append(&paragraph(&item.subtitle, "secondary"));
        for (key, value) in &item.details {
            let l = Stack::new(Horizontal, 8);
            let k = text(key, "secondary");
            k.set_hexpand(false);
            l.append(&k);
            let v = paragraph(value, "value");
            v.set_xalign(1.);
            v.set_selectable(true);
            l.append(&v);
            info.append(&l);
        }
        if self.mode == Mode::Wifi
            && !item.connected
            && item.access != Access::Settings
            && (!item.saved || item.access == Access::Password)
        {
            info.append(&paragraph(
                "This connection lasts until you disconnect. Use Network settings to save it.",
                "secondary",
            ));
        }
        self.body.append(&info);
        let actions = Stack::new(Horizontal, 8);
        actions.add_css_class("buttons");
        if item.saved {
            let b = button("Forget…", "danger");
            let i = item.clone();
            b.connect_clicked(callback!(self, p, p.confirm(Some(i.clone()))));
            actions.append(&b);
        }
        let label = if item.connected {
            "Disconnect"
        } else {
            match item.access {
                Access::Pair => "Pair",
                Access::Settings => "Open settings",
                _ => "Connect",
            }
        };
        let b = button(label, "primary");
        b.set_hexpand(true);
        let pass = if !item.connected && item.access == Access::Password {
            Some(self.secret("Wi-Fi password", &b))
        } else {
            None
        };
        let i = item.clone();
        b.connect_clicked(callback!(self, p, {
            if i.connected {
                p.run(Action::Disconnect(i.clone()));
            } else if i.access == Access::Settings {
                p.advanced();
            } else {
                let key = pass.as_ref().map(|e| e.text().to_string());
                p.run(Action::Connect(i.clone(), key));
            }
        }));
        actions.append(&b);
        self.body.append(&actions);
    }
    fn secret(&self, title: &str, submit: &gtk::Button) -> gtk::PasswordEntry {
        let e = gtk::PasswordEntry::builder()
            .placeholder_text(title)
            .show_peek_icon(true)
            .build();
        let weak = submit.downgrade();
        e.connect_activate(move |_| {
            if let Some(b) = weak.upgrade() {
                b.emit_clicked();
            }
        });
        self.body.append(&e);
        e.grab_focus();
        e
    }
    fn confirm(self: &Rc<Self>, item: Option<Item>) {
        let (title, message, label) = if let Some(i) = &item {
            (
                format!("Forget {}?", plain(&i.title)),
                "This removes the saved connection and may disconnect it.",
                "Forget",
            )
        } else {
            (
                format!("Turn off {}?", self.mode.title()),
                "Current connections will be disconnected.",
                "Turn off",
            )
        };
        self.page(&title);
        self.body.append(&paragraph(message, "empty"));
        let row = Stack::new(Horizontal, 8);
        let cancel = button("Cancel", "action");
        cancel.connect_clicked(callback!(self, p, p.back()));
        row.append(&cancel);
        let yes = button(label, "danger");
        yes.set_hexpand(true);
        yes.connect_clicked(callback!(
            self,
            p,
            p.run(match &item {
                Some(i) => Action::Forget(i.clone()),
                None => Action::Power(false),
            })
        ));
        row.append(&yes);
        self.body.append(&row);
        cancel.grab_focus();
    }
    fn reply(&self, result: Option<String>) {
        let prev = self.pending.take();
        if let Some(q) = prev {
            (q.reply)(result);
            self.body.set_sensitive(false);
        }
    }
    fn prompt(self: &Rc<Self>, q: Prompt) {
        if self.closed.get() {
            (q.reply)(None);
            return;
        }
        self.reply(None);
        self.page("Pair device");
        self.body.set_sensitive(true);
        self.body.append(&paragraph(&q.message, "info"));
        let row = Stack::new(Horizontal, 8);
        let cancel = button("Cancel", "action");
        cancel.connect_clicked(callback!(self, p, p.reply(None)));
        row.append(&cancel);
        let yes = button("Confirm", "primary");
        yes.set_hexpand(true);
        let entry = match q.kind {
            PromptKind::Pin => Some(self.secret("PIN", &yes)),
            PromptKind::Passkey => Some(self.secret("Passkey", &yes)),
            PromptKind::Confirm => None,
            PromptKind::Display => return,
        };
        self.pending.replace(Some(q));
        yes.connect_clicked(callback!(
            self,
            p,
            p.reply(Some(
                entry
                    .as_ref()
                    .map(|e| e.text().to_string())
                    .unwrap_or_default()
            ))
        ));
        row.append(&yes);
        self.body.append(&row);
    }
    fn stop_scan(self: &Rc<Self>) {
        if let Some(t) = self.timer.take() {
            t.remove();
        }
        if !self.scanning.replace(false) {
            return;
        }
        self.scan.set_label("Scan");
        if self.mode == Mode::Bluetooth
            && let Some(bus) = self.bus.get()
        {
            let bus = bus.clone();
            let app = self.window.application().map(|a| a.hold());
            let s = self.clone();
            glib::spawn_future_local(async move {
                let _guard = app;
                if let Err(e) = s
                    .mode
                    .apply(&bus, Action::StopScan, Rc::new(|q| (q.reply)(None)))
                    .await
                    && !s.closed.get()
                {
                    s.notify(&e);
                }
            });
        }
        if !self.detail.get() && !self.closed.get() {
            self.list();
        }
    }
    fn run(self: &Rc<Self>, action: Action) {
        if self.closed.get() || self.busy.replace(true) {
            return;
        }
        let scan = matches!(action, Action::Scan);
        if !scan {
            self.stop_scan();
        }
        self.back();
        self.notify(match action {
            Action::Scan => "Starting scan…",
            Action::Connect(..) => "Connecting…",
            Action::Forget(_) => "Forgetting…",
            Action::Disconnect(_) => "Disconnecting…",
            _ => "Updating…",
        });
        let s = self.clone();
        let weak = Rc::downgrade(self);
        let ask: Ask = Rc::new(move |q| {
            if let Some(p) = weak.upgrade() {
                p.prompt(q);
            } else {
                (q.reply)(None);
            }
        });
        glib::spawn_future_local(async move {
            let result = s.mode.apply(s.bus.get().unwrap(), action, ask).await;
            if s.closed.get() {
                if scan && result.is_ok() {
                    s.scanning.set(true);
                    s.stop_scan();
                }
                return;
            }
            s.reply(None);
            s.busy.set(false);
            s.back();
            match result {
                Ok(()) if scan => {
                    s.scanning.set(true);
                    let bt = s.mode == Mode::Bluetooth;
                    s.scan.set_label(if bt { "Stop scan" } else { "Scanning…" });
                    s.scan.set_sensitive(bt);
                    let weak = Rc::downgrade(&s);
                    let timeout = Duration::from_secs(if bt { 15 } else { 5 });
                    s.timer
                        .replace(Some(glib::timeout_add_local_once(timeout, move || {
                            if let Some(p) = weak.upgrade() {
                                p.timer.take();
                                p.stop_scan();
                                p.refresh();
                            }
                        })));
                    s.list();
                }
                Err(e) => s.notify(&e),
                _ => {}
            }
            s.refresh();
            s.schedule();
        });
    }
}
