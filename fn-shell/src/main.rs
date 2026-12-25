mod bluetooth;
mod display;
mod logic;
mod model;
mod power;
mod ui;
mod wifi;
use gtk::prelude::*;
use logic::{Mode, View, next};
use model::{Action, Ask, Snapshot};
use std::cell::RefCell;

struct Open {
    view: View,
    dismiss: Box<dyn FnOnce()>,
}

impl Mode {
    fn service(self) -> &'static str {
        match self {
            Self::Wifi => "org.freedesktop.NetworkManager",
            Self::Bluetooth => "org.bluez",
        }
    }
    async fn read(self, bus: &gio::DBusConnection) -> Result<Snapshot, String> {
        match self {
            Self::Wifi => wifi::snapshot(bus).await,
            Self::Bluetooth => bluetooth::snapshot(bus).await,
        }
    }
    async fn apply(self, bus: &gio::DBusConnection, a: Action, ask: Ask) -> Result<(), String> {
        match self {
            Self::Wifi => wifi::execute(bus, a, ask).await,
            Self::Bluetooth => bluetooth::execute(bus, a, ask).await,
        }
    }
}
fn main() -> glib::ExitCode {
    let args: Vec<_> = std::env::args().collect();
    if args.len() == 2 && args[1] == "--check" {
        return glib::MainContext::default().block_on(async {
            let Ok(bus) = gio::bus_get_future(gio::BusType::System).await else {
                return glib::ExitCode::FAILURE;
            };
            let mut code = glib::ExitCode::SUCCESS;
            for mode in [Mode::Wifi, Mode::Bluetooth] {
                match mode.read(&bus).await {
                    Ok(s) => println!(
                        "{}: powered={}, {} items, {} connected, {} saved",
                        mode.title(),
                        s.powered,
                        s.items.len(),
                        s.items.iter().filter(|i| i.connected).count(),
                        s.items.iter().filter(|i| i.saved).count()
                    ),
                    Err(e) => {
                        eprintln!("{}: {}", mode.title(), e);
                        code = glib::ExitCode::FAILURE;
                    }
                }
            }
            code
        });
    }
    if args.len() != 2 || View::parse(&args[1]).is_none() {
        eprintln!("Usage: fn-shell wifi | bluetooth | calendar | battery | --check");
        return glib::ExitCode::FAILURE;
    }
    let app = gtk::Application::builder()
        .application_id("io.fieldnotes.Connectivity")
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    app.connect_startup(|_| ui::style());
    let current: RefCell<Option<Open>> = RefCell::new(None);
    app.connect_command_line(move |app, cmd| {
        let Some(mode) = cmd
            .arguments()
            .get(1)
            .and_then(|v| v.to_str())
            .and_then(View::parse)
        else {
            return glib::ExitCode::FAILURE;
        };
        if !gtk4_layer_shell::is_supported() {
            eprintln!("Requires a Wayland compositor with layer shell");
            return glib::ExitCode::FAILURE;
        }
        let previous = current.take();
        let requested = next(previous.as_ref().map(|p| p.view), mode);
        if let Some(p) = previous {
            (p.dismiss)();
        }
        if let Some(view) = requested {
            let dismiss: Box<dyn FnOnce()> = match view {
                View::Battery => {
                    let b = ui::battery::Battery::open(app);
                    Box::new(move || b.dismiss())
                }
                View::Radio(mode) => {
                    let p = ui::Panel::open(app, mode);
                    Box::new(move || p.dismiss())
                }
                View::Calendar => {
                    let c = ui::calendar::Calendar::open(app);
                    Box::new(move || c.dismiss())
                }
            };
            current.replace(Some(Open { view, dismiss }));
        }
        glib::ExitCode::SUCCESS
    });
    app.run()
}
