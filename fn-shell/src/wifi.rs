use crate::model::*;
use glib::{
    Variant,
    variant::{FromVariant, ObjectPath, ToVariant},
};
use std::{
    collections::{BTreeMap, HashMap},
    net::IpAddr,
};

const NM: &str = "org.freedesktop.NetworkManager";
const ROOT: &str = "/org/freedesktop/NetworkManager";
const PROPS: &str = "org.freedesktop.DBus.Properties";
const DEV: &str = "org.freedesktop.NetworkManager.Device";
const WLAN: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const AP: &str = "org.freedesktop.NetworkManager.AccessPoint";
const ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";
const SETTINGS: &str = "org.freedesktop.NetworkManager.Settings";
const SETTINGS_PATH: &str = "/org/freedesktop/NetworkManager/Settings";
const PROFILE: &str = "org.freedesktop.NetworkManager.Settings.Connection";
const WIFI_SETTING: &str = "802-11-wireless";
const SEC_SETTING: &str = "802-11-wireless-security";

type Dict = HashMap<String, Variant>;
type Settings = HashMap<String, Dict>;

fn get<T: FromVariant>(dict: &Dict, key: &str) -> Option<T> {
    dict.get(key)?.get()
}

fn path(dict: &Dict, key: &str) -> Option<ObjectPath> {
    get::<ObjectPath>(dict, key).filter(|p| p.as_str() != "/")
}

fn label(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
                '\u{fffd}'
            } else {
                c
            }
        })
        .collect()
}

fn ssid_label(ssid: &[u8]) -> String {
    if ssid.is_empty() {
        "Hidden network".into()
    } else {
        label(&String::from_utf8_lossy(ssid))
    }
}

// NM80211ApFlags and NM80211ApSecurityFlags.
const PRIVACY: u32 = 1;
const PSK: u32 = 0x100;
const EAP: u32 = 0x200;
const SAE: u32 = 0x400;
const OWE: u32 = 0x800;
const OWE_TRANSITION: u32 = 0x1000;
const SUITE_B: u32 = 0x2000;

#[derive(Clone, PartialEq, Eq)]
struct ApKey {
    ssid: Vec<u8>,
    mode: u32,
    flags: u32,
    wpa: u32,
    rsn: u32,
}

impl ApKey {
    fn id(&self) -> String {
        let hex: String = self.ssid.iter().map(|byte| format!("{byte:02x}")).collect();
        format!(
            "ap:{hex}:{}:{:x}:{:x}:{:x}",
            self.mode, self.flags, self.wpa, self.rsn
        )
    }

    fn secured(&self) -> bool {
        self.flags & PRIVACY != 0 || self.wpa | self.rsn != 0
    }

    fn personal(&self) -> Option<&'static str> {
        if self.rsn & SAE != 0 {
            Some("sae")
        } else if (self.wpa | self.rsn) & PSK != 0 {
            Some("wpa-psk")
        } else {
            None
        }
    }

    fn access(&self) -> Access {
        if self.mode != 2 || (self.wpa | self.rsn) & (EAP | SUITE_B | OWE | OWE_TRANSITION) != 0 {
            Access::Settings
        } else if self.personal().is_some() {
            Access::Password
        } else if !self.secured() {
            Access::Ready
        } else {
            Access::Settings
        }
    }
}

struct Ap {
    path: ObjectPath,
    key: ApKey,
    strength: u8,
    bssid: String,
    freq: u32,
}

struct Profile {
    path: ObjectPath,
    uuid: String,
    name: String,
    ssid: Vec<u8>,
    mode: String,
    auth: String,
    settings: Settings,
}

impl Profile {
    fn parse(path: ObjectPath, settings: Settings) -> Option<Self> {
        let connection = settings.get("connection")?;
        let wifi = settings.get(WIFI_SETTING)?;
        if get::<String>(connection, "type")?.as_str() != WIFI_SETTING {
            return None;
        }
        let uuid: String = get(connection, "uuid")?;
        let ssid: Vec<u8> = get(wifi, "ssid")?;
        if uuid.is_empty() || ssid.is_empty() || ssid.len() > 32 {
            return None;
        }
        Some(Self {
            path,
            uuid,
            ssid,
            mode: get(wifi, "mode").unwrap_or_else(|| "infrastructure".into()),
            name: get(connection, "id").unwrap_or_default(),
            auth: settings.get(SEC_SETTING).map_or_else(String::new, |sec| {
                get(sec, "key-mgmt").unwrap_or_else(|| "unknown".into())
            }),
            settings,
        })
    }

    fn id(&self) -> String {
        format!("profile:{}:{}", self.path.as_str(), self.uuid)
    }

    fn access(&self) -> Access {
        if self.mode != "infrastructure" || !matches!(self.auth.as_str(), "" | "sae" | "wpa-psk") {
            Access::Settings
        } else if self
            .settings
            .get(SEC_SETTING)
            .and_then(|sec| get::<u32>(sec, "psk-flags"))
            .is_some_and(|flags| flags & 2 != 0)
        {
            Access::Password
        } else {
            Access::Ready
        }
    }

    fn matches(&self, ap: &Ap) -> bool {
        let wifi = &self.settings[WIFI_SETTING];
        if self.ssid != ap.key.ssid
            || !matches!(
                (self.mode.as_str(), ap.key.mode),
                ("infrastructure", 2) | ("adhoc", 1) | ("mesh", 4)
            )
        {
            return false;
        }
        if let Some(bssid) = get::<Vec<u8>>(wifi, "bssid") {
            let mac = bssid
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<Vec<_>>()
                .join(":");
            if bssid.len() != 6 || !mac.eq_ignore_ascii_case(&ap.bssid) {
                return false;
            }
        }
        if let Some(band) = get::<String>(wifi, "band") {
            let matches = match band.as_str() {
                "bg" => (2400..=2500).contains(&ap.freq),
                "a" => (4900..=5900).contains(&ap.freq),
                "6GHz" => (5925..=7125).contains(&ap.freq),
                _ => false,
            };
            if !matches {
                return false;
            }
        }
        if let Some(channel) = get::<u32>(wifi, "channel").filter(|&n| n != 0) {
            let actual = match ap.freq {
                2484 => 14,
                2412..=2472 => (ap.freq - 2407) / 5,
                4910..=4980 => (ap.freq - 4000) / 5,
                5005..=5895 => (ap.freq - 5000) / 5,
                5935 => 2,
                5955..=7115 => (ap.freq - 5950) / 5,
                _ => 0,
            };
            if channel != actual {
                return false;
            }
        }
        let (mut wpa, mut rsn) = (ap.key.wpa, ap.key.rsn);
        if let Some(protocols) = self
            .settings
            .get(SEC_SETTING)
            .and_then(|sec| get::<Vec<String>>(sec, "proto"))
            && !protocols.is_empty()
        {
            if !protocols.iter().any(|p| p == "wpa") {
                wpa = 0;
            }
            if !protocols.iter().any(|p| p == "rsn") {
                rsn = 0;
            }
        }
        let authentication_matches = |flags| match self.auth.as_str() {
            "wpa-psk" => flags & (PSK | SAE) != 0,
            "sae" => flags & SAE != 0,
            "wpa-eap" => flags & EAP != 0,
            "wpa-eap-suite-b-192" => flags & SUITE_B != 0,
            "owe" => flags & (OWE | OWE_TRANSITION) != 0,
            _ => false,
        };
        let cipher_matches = |flags, property, shift| {
            let Some(ciphers) = self
                .settings
                .get(SEC_SETTING)
                .and_then(|sec| get::<Vec<String>>(sec, property))
            else {
                return true;
            };
            ciphers.is_empty()
                || ciphers.iter().any(|cipher| {
                    let flag: u32 = match cipher.as_str() {
                        "wep40" => 1,
                        "wep104" => 2,
                        "tkip" => 4,
                        "ccmp" => 8,
                        _ => 0,
                    };
                    (flag << shift) & flags != 0u32
                })
        };
        match self.auth.as_str() {
            "" => !ap.key.secured(),
            "none" | "ieee8021x" => ap.key.flags & PRIVACY != 0 && ap.key.wpa | ap.key.rsn == 0,
            _ => [wpa, rsn].into_iter().any(|flags| {
                authentication_matches(flags)
                    && cipher_matches(flags, "pairwise", 0)
                    && cipher_matches(flags, "group", 4)
            }),
        }
    }
}

fn temporary(
    profile: Option<&Profile>,
    ap: &ApKey,
    password: Option<&str>,
) -> Result<(Settings, Dict), String> {
    let auth = profile
        .map(|p| p.auth.as_str())
        .unwrap_or_else(|| ap.personal().unwrap_or(""));
    if !matches!(auth, "" | "sae" | "wpa-psk") {
        return Err("Open Wi-Fi settings to connect to this network.".into());
    }
    if auth.is_empty() && password.is_some() {
        return Err("This network does not use a password.".into());
    }
    let mut settings = profile.map_or_else(Settings::new, |p| p.settings.clone());
    let connection = settings.entry("connection".into()).or_default();
    // A new UUID leaves the original profile and its secrets untouched.
    connection.remove("uuid");
    connection.insert("autoconnect".into(), false.to_variant());
    let wireless = settings.entry(WIFI_SETTING.into()).or_default();
    wireless.insert("ssid".into(), ap.ssid.to_variant());
    if !auth.is_empty() {
        let password = password.ok_or("Enter the Wi-Fi password.")?;
        let valid = !password.contains('\0')
            && match auth {
                "sae" => !password.is_empty(),
                _ => {
                    (8..=63).contains(&password.len())
                        || (password.len() == 64 && password.bytes().all(|b| b.is_ascii_hexdigit()))
                }
            };
        if !valid {
            return Err("Invalid Wi-Fi password length or format.".into());
        }
        let security = settings.entry(SEC_SETTING.into()).or_default();
        security.insert("key-mgmt".into(), auth.to_variant());
        security.insert("psk".into(), password.to_variant());
        security.insert("psk-flags".into(), 2u32.to_variant()); // NM_SETTING_SECRET_FLAG_NOT_SAVED
    }
    Ok((
        settings,
        Dict::from([("persist".into(), "volatile".to_variant())]),
    ))
}

struct Active {
    path: ObjectPath,
    profile: Option<ObjectPath>,
    uuid: String,
    name: String,
    state: u32,
    ap: Option<ObjectPath>,
    ip4: Option<ObjectPath>,
    ip6: Option<ObjectPath>,
}

struct Device {
    path: ObjectPath,
    iface: String,
    mac: String,
    state: u32,
    bitrate: u32,
    available: Vec<ObjectPath>,
    aps: Vec<Ap>,
    active: Option<Active>,
}

impl Device {
    fn usable(&self) -> bool {
        (30..=100).contains(&self.state)
    }
}

struct Row<'a> {
    id: String,
    profile: Option<&'a Profile>,
    candidate: Option<(&'a Device, &'a Ap)>,
    active: Option<(&'a Device, &'a Active)>,
}

impl Row<'_> {
    fn shown_ap(&self) -> Option<&Ap> {
        if let Some((device, active)) = self.active {
            return device
                .aps
                .iter()
                .find(|ap| active.ap.as_ref() == Some(&ap.path));
        }
        self.candidate.map(|(_, ap)| ap)
    }

    fn access(&self) -> Access {
        self.profile
            .map(Profile::access)
            .or_else(|| self.shown_ap().map(|ap| ap.key.access()))
            .unwrap_or(Access::Settings)
    }

    fn connected(&self) -> bool {
        self.active.is_some_and(|(_, active)| active.state == 2)
    }
}

fn rows<'a>(owner: &str, profiles: &'a [Profile], devices: &'a [Device]) -> Vec<Row<'a>> {
    let mut rows = BTreeMap::new();
    for profile in profiles {
        let id = profile.id();
        rows.insert(
            id.clone(),
            Row {
                id,
                profile: Some(profile),
                candidate: None,
                active: None,
            },
        );
    }
    // Only an exact active Settings path + UUID can mark a saved row as connected.
    for device in devices {
        if let Some(active) = &device.active {
            let profile = profiles
                .iter()
                .find(|p| active.profile.as_ref() == Some(&p.path) && active.uuid == p.uuid);
            if let Some(row) = profile.and_then(|p| rows.get_mut(&p.id()))
                && row.active.is_none()
            {
                row.active = Some((device, active));
            } else {
                let id = format!(
                    "active:{owner}:{}:{}",
                    active.path.as_str(),
                    device.path.as_str()
                );
                rows.insert(
                    id.clone(),
                    Row {
                        id,
                        profile,
                        candidate: None,
                        active: Some((device, active)),
                    },
                );
            }
        }
    }
    let mut active_keys = Vec::new();
    for row in rows.values().filter(|row| row.active.is_some()) {
        if let Some(ap) = row.shown_ap() {
            active_keys.push(ap.key.id());
        }
    }
    for device in devices.iter().filter(|d| d.usable()) {
        for ap in device.aps.iter().filter(|ap| !ap.key.ssid.is_empty()) {
            let update = |row: &mut Row<'a>| {
                if row.candidate.is_none_or(|(_, old)| {
                    (ap.strength, ap.path.as_str()) > (old.strength, old.path.as_str())
                }) {
                    row.candidate = Some((device, ap));
                }
            };
            let mut mapped = false;
            for profile in profiles
                .iter()
                .filter(|p| device.available.contains(&p.path) && p.matches(ap))
            {
                mapped = true;
                update(
                    rows.get_mut(&profile.id())
                        .expect("saved profile has a row"),
                );
            }
            if !mapped {
                let id = ap.key.id();
                if !active_keys.contains(&id) {
                    update(rows.entry(id.clone()).or_insert(Row {
                        id,
                        profile: None,
                        candidate: None,
                        active: None,
                    }));
                }
            }
        }
    }
    rows.into_values().collect()
}

fn addresses(props: &Dict, ipv4: bool) -> Vec<String> {
    get::<Vec<Dict>>(props, "AddressData")
        .unwrap_or_default()
        .iter()
        .filter_map(|entry| {
            let ip: IpAddr = get::<String>(entry, "address")?.parse().ok()?;
            let prefix: u32 = get(entry, "prefix")?;
            (ip.is_ipv4() == ipv4 && prefix <= if ipv4 { 32 } else { 128 })
                .then(|| format!("{ip}/{prefix}"))
        })
        .collect()
}

struct Wire<'a> {
    bus: &'a gio::DBusConnection,
    owner: String,
}

impl<'a> Wire<'a> {
    async fn open(bus: &'a gio::DBusConnection) -> Result<Self, String> {
        let reply = bus
            .call_future(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "GetNameOwner",
                Some(&(NM,).to_variant()),
                None,
                gio::DBusCallFlags::NO_AUTO_START,
                5_000,
            )
            .await
            .map_err(|_| "NetworkManager is unavailable.")?;
        let (owner,): (String,) = reply.get().ok_or("NetworkManager is unavailable.")?;
        Ok(Self { bus, owner })
    }

    async fn call<T: FromVariant>(
        &self,
        object: &str,
        interface: &str,
        method: &str,
        args: Option<Variant>,
        failure: &'static str,
    ) -> Result<T, String> {
        self.bus
            .call_future(
                Some(&self.owner),
                object,
                interface,
                method,
                args.as_ref(),
                None,
                gio::DBusCallFlags::NO_AUTO_START,
                10_000,
            )
            .await
            .map_err(|error| {
                // NetworkManager's diagnostics can contain SSIDs, MACs or supplied settings.
                let remote = gio::DBusError::remote_error(&error);
                if remote.as_ref().is_some_and(|name| {
                    name.ends_with(".PermissionDenied")
                        || name.ends_with(".AccessDenied")
                        || name.ends_with(".NotAuthorized")
                }) {
                    "Not authorized to change Wi-Fi settings.".to_string()
                } else {
                    failure.to_string()
                }
            })?
            .get()
            .ok_or_else(|| failure.to_string())
    }

    async fn all(&self, object: &str, interface: &str) -> Result<Dict, String> {
        let (props,) = self
            .call(
                object,
                PROPS,
                "GetAll",
                Some((interface,).to_variant()),
                "Couldn't read Wi-Fi state.",
            )
            .await?;
        Ok(props)
    }

    async fn verify_temporary_password_storage(&self) -> Result<(), String> {
        // IWD can persist credentials independently of NetworkManager's volatile profile.
        let reply = self
            .bus
            .call_future(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "NameHasOwner",
                Some(&("net.connman.iwd",).to_variant()),
                None,
                gio::DBusCallFlags::NO_AUTO_START,
                5_000,
            )
            .await
            .map_err(|_| "Couldn't verify temporary password storage.")?;
        match reply.get::<(bool,)>() {
            Some((false,)) => Ok(()),
            Some((true,)) => Err("Temporary Wi-Fi passwords aren't supported while iwd is running. Use Wi-Fi settings.".into()),
            None => Err("Couldn't verify temporary password storage.".into()),
        }
    }

    async fn devices(&self, manager: &Dict, include_aps: bool) -> Result<Vec<Device>, String> {
        let mut devices = Vec::new();
        let paths =
            get::<Vec<ObjectPath>>(manager, "Devices").ok_or("Couldn't list Wi-Fi adapters.")?;
        for object in paths {
            let Ok(props) = self.all(&object, DEV).await else {
                continue;
            };
            if get::<u32>(&props, "DeviceType") != Some(2)
                || get::<bool>(&props, "Managed") != Some(true)
            {
                continue;
            }
            let Some(state) = get(&props, "State") else {
                continue;
            };
            let mut device = Device {
                path: object,
                state,
                iface: get(&props, "Interface").unwrap_or_default(),
                mac: get(&props, "HwAddress").unwrap_or_default(),
                available: get(&props, "AvailableConnections").unwrap_or_default(),
                bitrate: 0,
                aps: Vec::new(),
                active: None,
            };
            if include_aps && let Ok(wireless) = self.all(&device.path, WLAN).await {
                device.bitrate = get(&wireless, "Bitrate").unwrap_or_default();
                if device.mac.is_empty() {
                    device.mac = get(&wireless, "HwAddress").unwrap_or_default();
                }
                if let Some(active_path) = path(&props, "ActiveConnection")
                    && let Ok(active) = self.all(&active_path, ACTIVE).await
                    && get::<Vec<ObjectPath>>(&active, "Devices")
                        .is_some_and(|ds| ds.contains(&device.path))
                    && let Some(state @ (1 | 2)) = get(&active, "State")
                {
                    device.active = Some(Active {
                        path: active_path,
                        profile: path(&active, "Connection"),
                        state,
                        name: get(&active, "Id").unwrap_or_default(),
                        uuid: get(&active, "Uuid").unwrap_or_default(),
                        ap: path(&wireless, "ActiveAccessPoint"),
                        ip4: path(&active, "Ip4Config"),
                        ip6: path(&active, "Ip6Config"),
                    });
                }
                let mut aps = get::<Vec<ObjectPath>>(&wireless, "AccessPoints").unwrap_or_default();
                if let Some(active_ap) = device.active.as_ref().and_then(|a| a.ap.as_ref())
                    && !aps.contains(active_ap)
                {
                    aps.push(active_ap.clone());
                }
                for ap in aps {
                    if let Ok(props) = self.all(&ap, AP).await
                        && let Some(ap) = parse_ap(ap, &props)
                    {
                        device.aps.push(ap);
                    }
                }
            }
            devices.push(device);
        }
        Ok(devices)
    }

    async fn profiles(&self) -> Result<Vec<Profile>, String> {
        let (paths,): (Vec<ObjectPath>,) = self
            .call(
                SETTINGS_PATH,
                SETTINGS,
                "ListConnections",
                None,
                "Couldn't list saved Wi-Fi profiles.",
            )
            .await?;
        let mut profiles = Vec::new();
        for path in paths {
            let Ok((settings,)) = self
                .call(
                    &path,
                    PROFILE,
                    "GetSettings",
                    None,
                    "Couldn't read a saved Wi-Fi profile.",
                )
                .await
            else {
                continue;
            };
            let Some(profile) = Profile::parse(path, settings) else {
                continue;
            };
            let Ok(props) = self.all(&profile.path, PROFILE).await else {
                continue;
            };
            let flags: u32 = get(&props, "Flags").unwrap_or_default();
            // Generated, volatile and external profiles are not saved user profiles.
            if flags & (2 | 4 | 8) == 0 && get::<bool>(&props, "Unsaved") == Some(false) {
                profiles.push(profile);
            }
        }
        Ok(profiles)
    }
}

fn parse_ap(path: ObjectPath, props: &Dict) -> Option<Ap> {
    let ssid: Vec<u8> = get(props, "Ssid")?;
    if ssid.len() > 32 {
        return None;
    }
    Some(Ap {
        path,
        key: ApKey {
            ssid,
            mode: get(props, "Mode")?,
            flags: get(props, "Flags")?,
            wpa: get(props, "WpaFlags")?,
            rsn: get(props, "RsnFlags")?,
        },
        strength: get::<u8>(props, "Strength").unwrap_or_default().min(100),
        bssid: get(props, "HwAddress").unwrap_or_default(),
        freq: get(props, "Frequency").unwrap_or_default(),
    })
}

async fn to_item(wire: &Wire<'_>, row: Row<'_>) -> Item {
    let provisioned = row.profile.is_some();
    let connected = row.connected();
    let ap = row.shown_ap();
    let title = row
        .profile
        .map(|p| ssid_label(&p.ssid))
        .or_else(|| {
            ap.filter(|a| !a.key.ssid.is_empty())
                .map(|a| ssid_label(&a.key.ssid))
        })
        .or_else(|| {
            row.active
                .map(|(_, a)| label(&a.name))
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| "Hidden network".into());
    let secured =
        ap.is_some_and(|a| a.key.secured()) || row.profile.is_some_and(|p| !p.auth.is_empty());
    let mut details = Vec::new();
    let mut tags = Vec::new();
    if !connected && row.active.is_some() {
        tags.push("Connecting".to_string());
    }
    if let Some(ap) = ap {
        let security = match ap.key.personal() {
            Some("sae") => "WPA3",
            Some("wpa-psk") if ap.key.rsn != 0 => "WPA2",
            Some("wpa-psk") => "WPA",
            _ if !secured => "Open",
            _ if (ap.key.rsn | ap.key.wpa) & (EAP | SUITE_B) != 0 => "Enterprise",
            _ => "Secured",
        };
        tags.push(security.to_string());
    }
    let out_of_range = ap.is_none() && row.active.is_none();
    if out_of_range {
        tags.push("Not in range".to_string());
    }
    if let Some(p) = row
        .profile
        .as_ref()
        .filter(|p| !p.name.is_empty() && label(&p.name) != title)
    {
        let name = label(&p.name);
        tags.push(name.clone());
        details.push(("Profile".into(), name));
    }
    if let Some(ap) = ap {
        let strength = format!("{}%", ap.strength);
        tags.push(strength.clone());
        details.push(("Signal".into(), strength));
        if ap.freq != 0 {
            details.push(("Frequency".into(), format!("{} MHz", ap.freq)));
        }
        if !ap.bssid.is_empty() {
            details.push(("Access point".into(), label(&ap.bssid)));
        }
    }
    if let Some((device, active)) = row.active {
        if !device.iface.is_empty() {
            details.push(("Interface".into(), label(&device.iface)));
        }
        if !device.mac.is_empty() {
            details.push(("Hardware address".into(), label(&device.mac)));
        }
        if device.bitrate != 0 {
            details.push((
                "Link speed".into(),
                format!("{} Mb/s", f64::from(device.bitrate) / 1000.0),
            ));
        }
        for (object, key, interface, v4) in [
            (
                &active.ip4,
                "IPv4",
                "org.freedesktop.NetworkManager.IP4Config",
                true,
            ),
            (
                &active.ip6,
                "IPv6",
                "org.freedesktop.NetworkManager.IP6Config",
                false,
            ),
        ] {
            if let Some(object) = object
                && let Ok(props) = wire.all(object, interface).await
            {
                let values = addresses(&props, v4);
                if !values.is_empty() {
                    details.push((key.into(), values.join(", ")));
                }
                if let Some(gateway) =
                    get::<String>(&props, "Gateway").and_then(|s| s.parse::<IpAddr>().ok())
                    && gateway.is_ipv4() == v4
                {
                    details.push((format!("{key} gateway"), gateway.to_string()));
                }
            }
        }
    }
    let icon = match ap.map(|ap| ap.strength) {
        Some(80..) => "network-wireless-signal-excellent-symbolic",
        Some(60..=79) => "network-wireless-signal-good-symbolic",
        Some(40..=59) => "network-wireless-signal-ok-symbolic",
        Some(20..=39) => "network-wireless-signal-weak-symbolic",
        Some(_) => "network-wireless-signal-none-symbolic",
        None => "network-wireless-symbolic",
    };
    let access = row.access();
    Item {
        id: row.id,
        title,
        subtitle: tags.join(" · "),
        icon: icon.into(),
        connected,
        saved: provisioned,
        out_of_range,
        secured,
        access,
        details,
    }
}

pub async fn snapshot(bus: &gio::DBusConnection) -> Result<Snapshot, String> {
    let wire = Wire::open(bus).await?;
    let manager = wire.all(ROOT, NM).await?;
    let (enabled, hardware) = radio(&manager)?;
    let powered = enabled && hardware;
    let devices = wire.devices(&manager, powered).await?;
    let profiles = wire.profiles().await?;
    let mut items = Vec::new();
    for row in rows(&wire.owner, &profiles, &devices) {
        items.push(to_item(&wire, row).await);
    }
    items.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then_with(|| b.saved.cmp(&a.saved))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
    let status = if !hardware {
        "Wi-Fi blocked by hardware"
    } else if !powered {
        "Wi-Fi off"
    } else if devices.is_empty() {
        "No managed Wi-Fi adapter"
    } else if items.iter().any(|i| i.connected) {
        "Wi-Fi connected"
    } else if devices.iter().any(|d| d.active.is_some()) {
        "Wi-Fi connecting"
    } else if !devices.iter().any(Device::usable) {
        "Wi-Fi adapter unavailable"
    } else {
        "Wi-Fi on"
    };
    Ok(Snapshot {
        powered,
        items,
        status: status.into(),
    })
}

fn radio(manager: &Dict) -> Result<(bool, bool), String> {
    Ok((
        get(manager, "WirelessEnabled").ok_or("Couldn't read Wi-Fi power.")?,
        get(manager, "WirelessHardwareEnabled").ok_or("Couldn't read Wi-Fi hardware state.")?,
    ))
}

pub async fn execute(bus: &gio::DBusConnection, action: Action, _ask: Ask) -> Result<(), String> {
    if matches!(action, Action::StopScan) {
        return Ok(());
    }
    let wire = Wire::open(bus).await?;
    let manager = wire.all(ROOT, NM).await?;
    let (enabled, hardware) = radio(&manager)?;
    let powered = enabled && hardware;
    if let Action::Power(on) = action {
        if on && !hardware {
            return Err("Wi-Fi is blocked by hardware.".into());
        }
        if on == enabled {
            return Ok(());
        }
        return wire
            .call(
                ROOT,
                PROPS,
                "Set",
                Some((NM, "WirelessEnabled", on.to_variant()).to_variant()),
                "Couldn't change Wi-Fi power.",
            )
            .await;
    }
    if !powered && matches!(action, Action::Scan | Action::Connect(..)) {
        return Err("Turn on Wi-Fi first.".into());
    }
    if matches!(action, Action::Scan) {
        let devices = wire.devices(&manager, false).await?;
        let mut last_error = "No available Wi-Fi adapter.".to_string();
        let mut requested = false;
        for device in devices.iter().filter(|d| d.usable()) {
            match wire
                .call::<()>(
                    &device.path,
                    WLAN,
                    "RequestScan",
                    Some((Dict::new(),).to_variant()),
                    "Couldn't scan Wi-Fi now. Try again shortly.",
                )
                .await
            {
                Ok(()) => requested = true,
                Err(err) => last_error = err,
            }
        }
        return if requested { Ok(()) } else { Err(last_error) };
    }
    let devices = wire.devices(&manager, powered).await?;
    let profiles = wire.profiles().await?;
    let rows = rows(&wire.owner, &profiles, &devices);
    let find = |item: &Item| {
        rows.iter()
            .find(|row| row.id == item.id)
            .ok_or_else(|| "This Wi-Fi target is no longer available.".to_string())
    };
    match action {
        Action::Connect(item, password) => {
            let row = find(&item)?;
            if row.active.is_some() {
                return Ok(());
            }
            connect(&wire, row, &devices, password.as_deref()).await
        }
        Action::Forget(item) => {
            let p = find(&item)?
                .profile
                .ok_or("This is not a saved Wi-Fi profile.")?;
            wire.call(
                &p.path,
                PROFILE,
                "Delete",
                None,
                "Couldn't forget the Wi-Fi profile.",
            )
            .await
        }
        Action::Disconnect(item) => {
            let (_, active) = find(&item)?
                .active
                .ok_or("This Wi-Fi connection is no longer active.")?;
            wire.call(
                ROOT,
                NM,
                "DeactivateConnection",
                Some((&active.path,).to_variant()),
                "Couldn't disconnect Wi-Fi.",
            )
            .await
        }
        Action::Power(_) | Action::Scan | Action::StopScan => unreachable!(),
    }
}

async fn connect(
    wire: &Wire<'_>,
    row: &Row<'_>,
    devices: &[Device],
    password: Option<&str>,
) -> Result<(), String> {
    let access = row.access();
    if access == Access::Settings {
        return Err("Open Wi-Fi settings to connect to this network.".into());
    }
    if access == Access::Password && password.is_none() {
        return Err("Enter the Wi-Fi password.".into());
    }
    let profile = row.profile;
    let root = ObjectPath::try_from("/").expect("root is an object path");
    let (device, ap, key) = if let Some((device, ap)) = row.candidate {
        (&device.path, &ap.path, ap.key.clone())
    } else if let Some(profile) =
        profile.filter(|p| get(&p.settings[WIFI_SETTING], "hidden") == Some(true))
    {
        let device = devices
            .iter()
            .find(|d| d.usable() && d.available.contains(&profile.path))
            .ok_or("No available Wi-Fi adapter for this profile.")?;
        (
            &device.path,
            &root,
            ApKey {
                ssid: profile.ssid.clone(),
                mode: 2,
                flags: 0,
                wpa: 0,
                rsn: 0,
            },
        )
    } else {
        return Err("This Wi-Fi network is not in range.".into());
    };
    let active = if let Some(profile) = profile.filter(|_| password.is_none()) {
        let (active,): (ObjectPath,) = wire
            .call(
                ROOT,
                NM,
                "ActivateConnection",
                Some((&profile.path, device, ap).to_variant()),
                "Couldn't activate the saved Wi-Fi profile.",
            )
            .await?;
        active
    } else {
        let (settings, options) = temporary(profile, &key, password)?;
        if password.is_some() {
            wire.verify_temporary_password_storage().await?;
        }
        let (_, active, _): (ObjectPath, ObjectPath, Dict) = wire
            .call(
                ROOT,
                NM,
                "AddAndActivateConnection2",
                Some((settings, device, ap, options).to_variant()),
                "Couldn't start the Wi-Fi connection.",
            )
            .await?;
        active
    };
    // D-Bus acknowledges queuing before association; report quick failures without holding the UI indefinitely.
    for _ in 0..16 {
        let props = wire
            .all(&active, ACTIVE)
            .await
            .map_err(|_| "Wi-Fi could not connect. Check the password or Wi-Fi settings.")?;
        match get::<u32>(&props, "State") {
            Some(2) => return Ok(()),
            Some(1) => glib::timeout_future(std::time::Duration::from_millis(500)).await,
            _ => {
                return Err(
                    "Wi-Fi could not connect. Check the password or Wi-Fi settings.".into(),
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
