#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Wifi,
    Bluetooth,
}
impl Mode {
    pub fn parse(arg: &str) -> Option<Self> {
        match arg {
            "wifi" => Some(Self::Wifi),
            "bluetooth" => Some(Self::Bluetooth),
            _ => None,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Wifi => "Wi-Fi",
            Self::Bluetooth => "Bluetooth",
        }
    }
    pub fn section(self, connected: bool, saved: bool) -> &'static str {
        if connected {
            return "Connected";
        }
        match (self, saved) {
            (Self::Wifi, true) => "Saved networks",
            (Self::Wifi, false) => "Available networks",
            (Self::Bluetooth, true) => "Paired devices",
            (Self::Bluetooth, false) => "Nearby devices",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Radio(Mode),
    Calendar,
    Battery,
}
impl View {
    pub fn parse(arg: &str) -> Option<Self> {
        match arg {
            "calendar" => Some(Self::Calendar),
            "battery" => Some(Self::Battery),
            _ => Mode::parse(arg).map(Self::Radio),
        }
    }
}
pub fn next<T: Copy + Eq>(current: Option<T>, requested: T) -> Option<T> {
    (current != Some(requested)).then_some(requested)
}
// SSIDs and Bluetooth aliases are untrusted. GTK labels use plain text, not markup.
pub fn plain(raw: &str) -> String {
    raw.chars()
        .filter_map(|c| match c {
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => None,
            '\u{2028}' | '\u{2029}' => Some(' '),
            c if c.is_control() => Some(' '),
            _ => Some(c),
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn battery_switches_and_dismisses() {
        let power = View::parse("battery").expect("battery panel");
        assert_ne!(power, View::Calendar);
        assert_eq!(next(Some(View::Calendar), power), Some(power));
        assert_eq!(next(Some(power), power), None);
        assert!(View::parse("battery on").is_none());
    }
    #[test]
    fn calendar_toggles_and_switches() {
        let calendar = View::parse("calendar").unwrap();
        let wifi = View::parse("wifi").unwrap();
        assert_eq!(next(Some(wifi), calendar), Some(calendar));
        assert_eq!(next(Some(calendar), calendar), None);
        assert_eq!(next(Some(calendar), wifi), Some(wifi));
        assert!(View::parse("calendar today").is_none());
    }
    #[test]
    fn commands_are_strict() {
        assert_eq!(Mode::parse("wifi"), Some(Mode::Wifi));
        assert_eq!(Mode::parse("bluetooth"), Some(Mode::Bluetooth));
        for invalid in ["", "wifi on", "scan", "bluetooth;power"] {
            assert_eq!(Mode::parse(invalid), None);
        }
    }
    #[test]
    fn one_panel_at_a_time() {
        use Mode::*;
        assert_eq!(next(None, Wifi), Some(Wifi));
        assert_eq!(next(Some(Wifi), Wifi), None);
        assert_eq!(next(Some(Wifi), Bluetooth), Some(Bluetooth));
    }
    #[test]
    fn section_order_and_status() {
        for mode in [Mode::Wifi, Mode::Bluetooth] {
            assert_eq!(mode.section(true, true), "Connected");
            assert_eq!(mode.section(true, false), "Connected");
        }
        assert_eq!(Mode::Wifi.section(false, true), "Saved networks");
        assert_eq!(Mode::Bluetooth.section(false, true), "Paired devices");
        assert_eq!(Mode::Bluetooth.section(false, false), "Nearby devices");
    }
    #[test]
    fn device_names_cannot_spoof_other_lines() {
        assert_eq!(plain("a\n\u{202e}b\u{2066}\t\u{2028}東"), "a b  東");
        assert_eq!(plain("Coffee & <tea>"), "Coffee & <tea>");
    }
}
