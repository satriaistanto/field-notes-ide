use crate::model::*;
use gio::{DBusCallFlags, DBusConnection, DBusError};
use glib::variant::{FromVariant, ObjectPath, ToVariant};
use glib::{Error, Variant, VariantTy};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

const BLUEZ: &str = "org.bluez";
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";
const OBJECT_MANAGER: &str = "org.freedesktop.DBus.ObjectManager";
const TIMEOUT: i32 = 10_000;

type Props = HashMap<String, Variant>;
type Interfaces = HashMap<String, Props>;
type Objects = HashMap<ObjectPath, Interfaces>;
type Details = Vec<(String, String)>;

async fn objects(bus: &DBusConnection, name: &str) -> Result<Objects, String> {
    let reply = bus
        .call_future(
            Some(name),
            "/",
            OBJECT_MANAGER,
            "GetManagedObjects",
            None,
            None,
            DBusCallFlags::NO_AUTO_START,
            TIMEOUT,
        )
        .await
        .map_err(|e| message(&e, "Could not read Bluetooth devices"))?;
    let (objects,) = reply
        .get::<(Objects,)>()
        .ok_or("Invalid Bluetooth device list")?;
    Ok(objects)
}

pub async fn snapshot(bus: &DBusConnection) -> Result<Snapshot, String> {
    let owner = bluez_owner(bus).await?;
    Ok(snapshot_from(&objects(bus, &owner).await?))
}

fn property<T: FromVariant>(props: &Props, key: &str) -> Option<T> {
    props.get(key)?.get()
}

fn adapter(objects: &Objects) -> Option<(&ObjectPath, &Props)> {
    objects
        .iter()
        .filter_map(|(path, interfaces)| Some((path, interfaces.get(ADAPTER)?)))
        .min_by_key(|(path, _)| *path)
}

fn devices<'a>(
    objects: &'a Objects,
    adapter: &'a ObjectPath,
) -> impl Iterator<Item = (&'a ObjectPath, &'a Props)> {
    objects.iter().filter_map(move |(path, interfaces)| {
        let props = interfaces.get(DEVICE)?;
        (property::<ObjectPath>(props, "Adapter").as_ref() == Some(adapter))
            .then_some((path, props))
    })
}

fn batteries(objects: &Objects) -> HashMap<ObjectPath, Details> {
    let mut batteries = HashMap::<ObjectPath, Details>::new();
    for (path, interfaces) in objects {
        let Some(props) = interfaces.get(BATTERY) else {
            continue;
        };
        let Some(percent) = property::<u8>(props, "Percentage").filter(|p| *p <= 100) else {
            continue;
        };
        let (device, label) = if interfaces.contains_key(DEVICE) {
            (path.clone(), "Battery".into())
        } else {
            let Some(device) = property::<ObjectPath>(props, "Device") else {
                continue;
            };
            let Some(label) = property::<String>(props, "Identifier").filter(|s| !s.is_empty())
            else {
                continue;
            };
            (device, format!("Battery ({label})"))
        };
        batteries
            .entry(device)
            .or_default()
            .push((label, format!("{percent}%")));
    }
    for details in batteries.values_mut() {
        details.sort_unstable();
    }
    batteries
}

fn snapshot_from(objects: &Objects) -> Snapshot {
    let Some((adapter, props)) = adapter(objects) else {
        return Snapshot {
            status: "No Bluetooth adapter".into(),
            ..Snapshot::default()
        };
    };
    let powered = property(props, "Powered").unwrap_or(false);
    let discovering = property(props, "Discovering").unwrap_or(false);
    let status = match (powered, discovering) {
        (false, _) => "Bluetooth is off",
        (_, true) => "Scanning…",
        _ => "Bluetooth is on",
    }
    .into();
    let mut batteries = batteries(objects);
    let mut items: Vec<_> = devices(objects, adapter)
        .map(|(path, props)| {
            let connected = property(props, "Connected").unwrap_or(false);
            let saved = property(props, "Paired").unwrap_or(false);
            let title = property::<String>(props, "Alias")
                .filter(|s| !s.trim().is_empty())
                .or_else(|| property::<String>(props, "Name").filter(|s| !s.trim().is_empty()))
                .unwrap_or_else(|| "Unknown device".into());
            let mut details = batteries.remove(path).unwrap_or_default();
            let category = property::<String>(props, "Icon").unwrap_or_default();
            let icon = match category.as_str() {
                "audio-card" => "audio-speakers-symbolic".into(),
                "audio-headphones" | "audio-headset" | "audio-speakers" | "input-keyboard"
                | "input-mouse" | "input-gaming" | "input-tablet" | "phone" | "computer"
                | "camera-photo" | "printer" | "video-display" => format!("{category}-symbolic"),
                _ => "bluetooth-symbolic".into(),
            };
            let mut subtitle = if connected {
                "Connected"
            } else if saved {
                "Paired"
            } else {
                "Discovered"
            }
            .to_string();
            if !details.is_empty() {
                let levels = details
                    .iter()
                    .map(|(_, level)| level.as_str())
                    .collect::<Vec<_>>();
                subtitle.push_str(&format!(" · Battery {}", levels.join(" / ")));
            }
            if let Some(rssi) = property::<i16>(props, "RSSI") {
                details.push(("Signal".into(), format!("{rssi} dBm")));
            }
            Item {
                id: path.to_string(),
                title,
                subtitle,
                icon,
                out_of_range: false,
                connected,
                saved,
                secured: saved,
                access: if saved { Access::Ready } else { Access::Pair },
                details,
            }
        })
        .collect();
    items.sort_by(|a, b| {
        (!a.connected, !a.saved, a.title.to_lowercase(), &a.id).cmp(&(
            !b.connected,
            !b.saved,
            b.title.to_lowercase(),
            &b.id,
        ))
    });
    Snapshot {
        powered,
        items,
        status,
    }
}

fn has_error(error: &Error, expected: &str) -> bool {
    DBusError::remote_error(error).as_deref() == Some(expected)
}

fn discovery_stopped(error: &Error) -> bool {
    has_error(error, "org.bluez.Error.NotReady")
        || (has_error(error, "org.bluez.Error.Failed")
            && error.message().ends_with(": No discovery started"))
}

fn message(error: &Error, fallback: &str) -> String {
    match DBusError::remote_error(error).as_deref() {
        Some(
            "org.freedesktop.DBus.Error.NameHasNoOwner"
            | "org.freedesktop.DBus.Error.ServiceUnknown",
        ) => "Bluetooth service is unavailable",
        Some("org.freedesktop.DBus.Error.AccessDenied" | "org.bluez.Error.NotAuthorized") => {
            "Bluetooth permission denied"
        }
        Some("org.bluez.Error.NotReady") => "Bluetooth is not ready",
        Some("org.bluez.Error.InProgress") => "Bluetooth operation already in progress",
        Some("org.bluez.Error.AuthenticationCanceled") => "Bluetooth pairing canceled",
        Some("org.bluez.Error.AuthenticationRejected" | "org.bluez.Error.AuthenticationFailed") => {
            "Bluetooth pairing was rejected"
        }
        Some("org.bluez.Error.AuthenticationTimeout") => "Bluetooth pairing timed out",
        _ if error.matches(gio::IOErrorEnum::TimedOut) => "Bluetooth operation timed out",
        _ => fallback,
    }
    .into()
}

async fn bluez_owner(bus: &DBusConnection) -> Result<String, String> {
    let reply = bus
        .call_future(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "GetNameOwner",
            Some(&(BLUEZ,).to_variant()),
            Some(VariantTy::new("(s)").expect("owner signature")),
            DBusCallFlags::NO_AUTO_START,
            TIMEOUT,
        )
        .await
        .map_err(|e| message(&e, "Could not reach Bluetooth service"))?;
    reply
        .get::<(String,)>()
        .map(|(owner,)| owner)
        .filter(|owner| gio::dbus_is_unique_name(owner))
        .ok_or_else(|| "Invalid Bluetooth service owner".into())
}

fn device_target(
    objects: &Objects,
    adapter: &ObjectPath,
    id: &str,
) -> Result<(ObjectPath, bool), String> {
    let path = ObjectPath::try_from(id).map_err(|_| "Invalid Bluetooth device")?;
    let props = objects
        .get(&path)
        .and_then(|interfaces| interfaces.get(DEVICE))
        .filter(|props| property::<ObjectPath>(props, "Adapter").as_ref() == Some(adapter))
        .ok_or("Bluetooth device is no longer available")?;
    Ok((path, property(props, "Paired").unwrap_or(false)))
}

fn power_arguments(powered: bool) -> Variant {
    (ADAPTER, "Powered", powered.to_variant()).to_variant()
}

fn pairing_intent(access: Access, paired: bool) -> Result<bool, &'static str> {
    match access {
        Access::Pair => Ok(true),
        Access::Ready if paired => Ok(false),
        Access::Ready => Err("Bluetooth device is no longer paired"),
        _ => Err("Unsupported Bluetooth connection action"),
    }
}

async fn command(
    bus: &DBusConnection,
    owner: &str,
    path: &str,
    interface: &str,
    method: &str,
    args: Option<&Variant>,
    timeout: i32,
) -> Result<(), Error> {
    bus.call_future(
        Some(owner),
        path,
        interface,
        method,
        args,
        Some(VariantTy::UNIT),
        DBusCallFlags::NO_AUTO_START,
        timeout,
    )
    .await
    .map(|_| ())
}

const CONNECTION_TIMEOUT: i32 = 40_000;
const PAIR_TIMEOUT: i32 = 125_000;

pub async fn execute(bus: &DBusConnection, action: Action, ask: Ask) -> Result<(), String> {
    let owner = bluez_owner(bus).await?;
    let objects = objects(bus, &owner).await?;
    let adapter = match adapter(&objects) {
        Some((adapter, _)) => adapter,
        None if matches!(action, Action::StopScan) => return Ok(()),
        None => return Err("No Bluetooth adapter".into()),
    };
    match action {
        Action::Power(powered) => command(
            bus,
            &owner,
            adapter,
            "org.freedesktop.DBus.Properties",
            "Set",
            Some(&power_arguments(powered)),
            TIMEOUT,
        )
        .await
        .map_err(|e| message(&e, "Could not change Bluetooth power")),
        Action::Scan => command(
            bus,
            &owner,
            adapter,
            ADAPTER,
            "StartDiscovery",
            None,
            TIMEOUT,
        )
        .await
        .map_err(|e| message(&e, "Could not start Bluetooth scan")),
        Action::StopScan => {
            match command(
                bus,
                &owner,
                adapter,
                ADAPTER,
                "StopDiscovery",
                None,
                TIMEOUT,
            )
            .await
            {
                Ok(()) => Ok(()),
                Err(e) if discovery_stopped(&e) => Ok(()),
                Err(e) => Err(message(&e, "Could not stop Bluetooth scan")),
            }
        }
        Action::Connect(item, _) => {
            let (path, paired) = device_target(&objects, adapter, &item.id)?;
            if pairing_intent(item.access, paired)? {
                pair_and_connect(bus, owner, path, paired, ask).await
            } else {
                connect(bus, &owner, &path).await
            }
        }
        Action::Disconnect(item) => {
            let (path, _) = device_target(&objects, adapter, &item.id)?;
            match command(
                bus,
                &owner,
                &path,
                DEVICE,
                "Disconnect",
                None,
                CONNECTION_TIMEOUT,
            )
            .await
            {
                Ok(()) => Ok(()),
                Err(e) if has_error(&e, "org.bluez.Error.NotConnected") => Ok(()),
                Err(e) => Err(message(&e, "Could not disconnect Bluetooth device")),
            }
        }
        Action::Forget(item) => {
            let (path, _) = device_target(&objects, adapter, &item.id)?;
            command(
                bus,
                &owner,
                adapter,
                ADAPTER,
                "RemoveDevice",
                Some(&(path,).to_variant()),
                TIMEOUT,
            )
            .await
            .map_err(|e| message(&e, "Could not forget Bluetooth device"))
        }
    }
}

async fn connect(bus: &DBusConnection, owner: &str, device: &ObjectPath) -> Result<(), String> {
    match command(
        bus,
        owner,
        device,
        DEVICE,
        "Connect",
        None,
        CONNECTION_TIMEOUT,
    )
    .await
    {
        Ok(()) => Ok(()),
        Err(e) if has_error(&e, "org.bluez.Error.AlreadyConnected") => Ok(()),
        Err(e) => Err(message(&e, "Could not connect Bluetooth device")),
    }
}

const AGENT: &str = "org.bluez.Agent1";
const AGENT_MANAGER: &str = "org.bluez.AgentManager1";
const AGENT_MANAGER_PATH: &str = "/org/bluez";
const AGENT_XML: &str = r#"<node><interface name="org.bluez.Agent1">
    <method name="Release"/>
    <method name="Cancel"/>
    <method name="RequestPinCode"><arg type="o" direction="in"/><arg type="s" direction="out"/></method>
    <method name="DisplayPinCode"><arg type="o" direction="in"/><arg type="s" direction="in"/></method>
    <method name="RequestPasskey"><arg type="o" direction="in"/><arg type="u" direction="out"/></method>
    <method name="DisplayPasskey"><arg type="o" direction="in"/><arg type="u" direction="in"/><arg type="q" direction="in"/></method>
    <method name="RequestConfirmation"><arg type="o" direction="in"/><arg type="u" direction="in"/></method>
    <method name="RequestAuthorization"><arg type="o" direction="in"/></method>
    <method name="AuthorizeService"><arg type="o" direction="in"/><arg type="s" direction="in"/></method>
</interface></node>"#;

const REJECTED: &str = "org.bluez.Error.Rejected";
const CANCELED: &str = "org.bluez.Error.Canceled";
type AgentResult = Result<Option<Variant>, &'static str>;
type AgentReply = Box<dyn FnOnce(AgentResult)>;
type PendingReply = Rc<RefCell<Option<AgentReply>>>;

struct Agent {
    owner: String,
    device: ObjectPath,
    ask: Ask,
    released: Cell<bool>,
    pending: RefCell<Option<PendingReply>>,
}

impl Agent {
    fn new(owner: String, device: ObjectPath, ask: Ask) -> Self {
        Self {
            owner,
            device,
            ask,
            released: Cell::new(false),
            pending: RefCell::new(None),
        }
    }

    fn cancel(&self) {
        let pending = self.pending.borrow_mut().take();
        if let Some(pending) = pending {
            let reply = pending.borrow_mut().take();
            if let Some(reply) = reply {
                reply(Err(CANCELED));
            }
        }
    }

    fn handle(&self, sender: Option<&str>, method: &str, params: &Variant, reply: AgentReply) {
        if sender != Some(self.owner.as_str()) {
            return reply(Err(REJECTED));
        }
        if matches!(method, "Cancel" | "Release") && params.is_type(VariantTy::UNIT) {
            if method == "Release" {
                self.released.set(true);
            }
            self.cancel();
            return reply(Ok(None));
        }
        if self.released.get()
            || params
                .try_child_get::<ObjectPath>(0)
                .ok()
                .flatten()
                .as_ref()
                != Some(&self.device)
            || self
                .pending
                .borrow()
                .as_ref()
                .is_some_and(|pending| pending.borrow().is_some())
        {
            return reply(Err(REJECTED));
        }
        let (kind, message) = match method {
            "RequestPinCode" if params.get::<(ObjectPath,)>().is_some() => (
                PromptKind::Pin,
                "Enter the PIN for this Bluetooth device.".into(),
            ),
            "RequestPasskey" if params.get::<(ObjectPath,)>().is_some() => (
                PromptKind::Passkey,
                "Enter the passkey shown on the Bluetooth device.".into(),
            ),
            "RequestConfirmation" => {
                let Some((_, key)) = params
                    .get::<(ObjectPath, u32)>()
                    .filter(|(_, key)| *key <= 999_999)
                else {
                    return reply(Err(REJECTED));
                };
                (
                    PromptKind::Confirm,
                    format!("Does the Bluetooth device show {key:06}?"),
                )
            }
            "RequestAuthorization" if params.get::<(ObjectPath,)>().is_some() => (
                PromptKind::Confirm,
                "Allow this Bluetooth device to pair?".into(),
            ),
            "AuthorizeService" if params.get::<(ObjectPath, String)>().is_some() => (
                PromptKind::Confirm,
                "Allow this Bluetooth device to connect to a service?".into(),
            ),
            "DisplayPinCode" => {
                let Some((_, pin)) = params
                    .get::<(ObjectPath, String)>()
                    .filter(|(_, pin)| valid_pin(pin))
                else {
                    return reply(Err(REJECTED));
                };
                (
                    PromptKind::Display,
                    format!("Enter {pin} on the Bluetooth device."),
                )
            }
            "DisplayPasskey" => {
                let Some((_, key, entered)) = params
                    .get::<(ObjectPath, u32, u16)>()
                    .filter(|(_, key, entered)| *key <= 999_999 && *entered <= 6)
                else {
                    return reply(Err(REJECTED));
                };
                (
                    PromptKind::Display,
                    format!("Enter {key:06} on the Bluetooth device ({entered}/6 entered)."),
                )
            }
            _ => return reply(Err(REJECTED)),
        };
        let response: fn(String) -> AgentResult = match kind {
            PromptKind::Display => {
                reply(Ok(None));
                (self.ask)(Prompt {
                    kind,
                    message,
                    reply: Box::new(|_| {}),
                });
                return;
            }
            PromptKind::Pin => pin_response as fn(String) -> AgentResult,
            PromptKind::Passkey => passkey_response,
            PromptKind::Confirm => |answer| {
                if answer.is_empty() {
                    Ok(None)
                } else {
                    Err(REJECTED)
                }
            },
        };
        let pending = Rc::new(RefCell::new(Some(reply)));
        let weak = Rc::downgrade(&pending);
        *self.pending.borrow_mut() = Some(pending);
        (self.ask)(Prompt {
            kind,
            message,
            reply: Box::new(move |answer| {
                let Some(pending) = weak.upgrade() else {
                    return;
                };
                let reply = pending.borrow_mut().take();
                if let Some(reply) = reply {
                    reply(answer.ok_or(CANCELED).and_then(response));
                }
            }),
        });
    }
}

fn valid_pin(pin: &str) -> bool {
    (1..=16).contains(&pin.len()) && pin.bytes().all(|c| c.is_ascii_graphic())
}

fn pin_response(pin: String) -> AgentResult {
    if valid_pin(&pin) {
        Ok(Some((pin,).to_variant()))
    } else {
        Err(REJECTED)
    }
}

fn passkey_response(passkey: String) -> AgentResult {
    if (1..=6).contains(&passkey.len()) && passkey.bytes().all(|c| c.is_ascii_digit()) {
        passkey
            .parse::<u32>()
            .map(|key| Some((key,).to_variant()))
            .map_err(|_| REJECTED)
    } else {
        Err(REJECTED)
    }
}

struct AgentRegistration<'a> {
    bus: &'a DBusConnection,
    agent: Rc<Agent>,
    path: ObjectPath,
    id: Option<gio::RegistrationId>,
    unregister: bool,
    cancel_pairing: bool,
}

impl AgentRegistration<'_> {
    fn send_cleanup(&self, path: &str, iface: &str, method: &str, args: &Variant) {
        let message =
            gio::DBusMessage::new_method_call(Some(&self.agent.owner), path, Some(iface), method);
        message.set_flags(
            gio::DBusMessageFlags::NO_REPLY_EXPECTED | gio::DBusMessageFlags::NO_AUTO_START,
        );
        message.set_body(args);
        let _ = self
            .bus
            .send_message(&message, gio::DBusSendMessageFlags::NONE);
    }
}

impl Drop for AgentRegistration<'_> {
    fn drop(&mut self) {
        self.agent.released.set(true);
        self.agent.cancel();
        if self.cancel_pairing {
            self.send_cleanup(
                &self.agent.device,
                DEVICE,
                "CancelPairing",
                &().to_variant(),
            );
        }
        if self.unregister {
            self.send_cleanup(
                AGENT_MANAGER_PATH,
                AGENT_MANAGER,
                "UnregisterAgent",
                &(self.path.clone(),).to_variant(),
            );
        }
        if let Some(id) = self.id.take() {
            let _ = self.bus.unregister_object(id);
        }
    }
}

async fn pair_and_connect(
    bus: &DBusConnection,
    owner: String,
    device: ObjectPath,
    paired: bool,
    ask: Ask,
) -> Result<(), String> {
    let agent = Rc::new(Agent::new(owner, device, ask));
    static NEXT_AGENT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT_AGENT.fetch_add(1, Ordering::Relaxed);
    let path = ObjectPath::try_from(format!("/org/fieldnotes/BluetoothAgent/a{sequence}"))
        .map_err(|_| "Could not create Bluetooth pairing agent")?;
    let info = gio::DBusNodeInfo::for_xml(AGENT_XML)
        .ok()
        .and_then(|node| node.lookup_interface(AGENT))
        .ok_or("Could not create Bluetooth pairing agent")?;
    let handler = Rc::clone(&agent);
    let id = bus
        .register_object(&path, &info)
        .method_call(move |_, sender, _, _, method, params, invocation| {
            handler.handle(
                sender,
                method,
                &params,
                Box::new(move |result| match result {
                    Ok(value) => invocation.return_value(value.as_ref()),
                    Err(CANCELED) => invocation.return_dbus_error(CANCELED, "Pairing canceled"),
                    Err(_) => invocation.return_dbus_error(REJECTED, "Pairing request rejected"),
                }),
            );
        })
        .build()
        .map_err(|_| "Could not export Bluetooth pairing agent")?;
    let mut registration = AgentRegistration {
        bus,
        agent: Rc::clone(&agent),
        path,
        id: Some(id),
        unregister: true,
        cancel_pairing: false,
    };
    // BlueZ uses the caller's registered agent for Pair, without making it the default.
    command(
        bus,
        &agent.owner,
        AGENT_MANAGER_PATH,
        AGENT_MANAGER,
        "RegisterAgent",
        Some(&(registration.path.clone(), "KeyboardDisplay").to_variant()),
        TIMEOUT,
    )
    .await
    .map_err(|e| message(&e, "Could not register Bluetooth pairing agent"))?;
    let result = async {
        if !paired {
            registration.cancel_pairing = true;
            let pairing = command(
                bus,
                &agent.owner,
                &agent.device,
                DEVICE,
                "Pair",
                None,
                PAIR_TIMEOUT,
            )
            .await;
            // A local timeout leaves the remote operation's state unknown.
            if !pairing
                .as_ref()
                .is_err_and(|e| e.matches(gio::IOErrorEnum::TimedOut))
            {
                registration.cancel_pairing = false;
            }
            match pairing {
                Ok(()) => (),
                Err(e) if has_error(&e, "org.bluez.Error.AlreadyExists") => (),
                Err(e) => return Err(message(&e, "Could not pair Bluetooth device")),
            }
        }
        connect(bus, &agent.owner, &agent.device).await
    }
    .await;
    agent.released.set(true);
    agent.cancel();
    if registration.cancel_pairing {
        registration.send_cleanup(&agent.device, DEVICE, "CancelPairing", &().to_variant());
        registration.cancel_pairing = false;
    }
    let cleanup = command(
        bus,
        &agent.owner,
        AGENT_MANAGER_PATH,
        AGENT_MANAGER,
        "UnregisterAgent",
        Some(&(registration.path.clone(),).to_variant()),
        TIMEOUT,
    )
    .await;
    match cleanup {
        Ok(()) => registration.unregister = false,
        Err(e) if has_error(&e, "org.bluez.Error.DoesNotExist") => registration.unregister = false,
        Err(e) if result.is_ok() => {
            return Err(message(&e, "Could not remove Bluetooth pairing agent"));
        }
        Err(_) => (),
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_groups_devices_on_the_selected_adapter() {
        let path = |value| ObjectPath::try_from(value).unwrap();
        let adapter = path("/org/bluez/hci0");
        let other = path("/org/bluez/hci1");
        let mut objects = Objects::new();
        objects.insert(
            adapter.clone(),
            [(
                ADAPTER.into(),
                [
                    ("Powered".into(), true.to_variant()),
                    ("Discovering".into(), true.to_variant()),
                ]
                .into(),
            )]
            .into(),
        );
        objects.insert(other.clone(), [(ADAPTER.into(), Props::new())].into());
        for (suffix, name, connected, paired, owner) in [
            ("1", "Headset", true, true, &adapter),
            ("2", "Mouse", false, true, &adapter),
            ("3", "Keyboard", false, false, &adapter),
            ("4", "Other adapter", true, true, &other),
            ("5", "Peripheral", true, false, &adapter),
        ] {
            objects.insert(
                ObjectPath::try_from(format!("/org/bluez/dev_{suffix}")).unwrap(),
                [
                    (
                        DEVICE.into(),
                        [
                            ("Adapter".into(), owner.to_variant()),
                            ("Alias".into(), name.to_variant()),
                            ("Icon".into(), "audio-headset".to_variant()),
                            ("Connected".into(), connected.to_variant()),
                            ("Paired".into(), paired.to_variant()),
                        ]
                        .into(),
                    ),
                    (
                        BATTERY.into(),
                        if suffix == "1" {
                            [("Percentage".into(), 73u8.to_variant())].into()
                        } else {
                            Props::new()
                        },
                    ),
                ]
                .into(),
            );
        }
        let (objects,): (Objects,) = (objects,).to_variant().get().unwrap();
        let view = snapshot_from(&objects);
        assert!(view.powered);
        assert_eq!(view.status, "Scanning…");
        assert_eq!(
            view.items
                .iter()
                .map(|item| item.title.as_str())
                .collect::<Vec<_>>(),
            ["Headset", "Peripheral", "Mouse", "Keyboard"]
        );
        assert_eq!(view.items[0].details, [("Battery".into(), "73%".into())]);
        assert_eq!(view.items[0].icon, "audio-headset-symbolic");
        assert!(view.items[0].subtitle.contains("73%"));
        assert_eq!(view.items[1].access, Access::Pair);
        assert_eq!(view.items[2].access, Access::Ready);
        assert!(view.items[3].details.is_empty());
    }

    #[test]
    fn missing_discovery_session_is_benign_but_other_failures_are_not() {
        let no_session =
            DBusError::new_for_dbus_error("org.bluez.Error.Failed", "No discovery started");
        let other_failure =
            DBusError::new_for_dbus_error("org.bluez.Error.Failed", "Input/output error");
        assert!(discovery_stopped(&no_session));
        assert!(!discovery_stopped(&other_failure));
    }

    #[test]
    fn component_batteries_follow_device_property_and_skip_unknown_levels() {
        let adapter = ObjectPath::try_from("/org/bluez/hci0").unwrap();
        let device = ObjectPath::try_from("/org/bluez/hci0/dev_11").unwrap();
        let mut objects = Objects::from([
            (adapter.clone(), [(ADAPTER.into(), Props::new())].into()),
            (
                device.clone(),
                [(
                    DEVICE.into(),
                    [("Adapter".into(), adapter.to_variant())].into(),
                )]
                .into(),
            ),
        ]);
        for (label, percent) in [("right", 1u8), ("left", 80), ("case", 255)] {
            let opaque = ObjectPath::try_from(format!("/component_{label}")).unwrap();
            objects.insert(
                opaque,
                [(
                    BATTERY.into(),
                    [
                        ("Device".into(), device.to_variant()),
                        ("Identifier".into(), label.to_variant()),
                        ("Percentage".into(), percent.to_variant()),
                    ]
                    .into(),
                )]
                .into(),
            );
        }
        assert_eq!(
            snapshot_from(&objects).items[0].details,
            [
                ("Battery (left)".into(), "80%".into()),
                ("Battery (right)".into(), "1%".into()),
            ]
        );
    }

    #[test]
    fn stale_ready_item_cannot_start_pairing_without_pair_intent() {
        assert!(pairing_intent(Access::Ready, false).is_err());
        assert_eq!(pairing_intent(Access::Ready, true), Ok(false));
        assert_eq!(pairing_intent(Access::Pair, false), Ok(true));
        assert!(pairing_intent(Access::Password, true).is_err());
    }

    #[test]
    fn device_actions_validate_object_path_and_adapter() {
        let adapter = ObjectPath::try_from("/org/bluez/hci0").unwrap();
        let target_path = "/org/bluez/hci0/dev_11";
        let objects = [(
            ObjectPath::try_from(target_path).unwrap(),
            [(
                DEVICE.into(),
                [
                    ("Adapter".into(), adapter.to_variant()),
                    ("Paired".into(), true.to_variant()),
                ]
                .into(),
            )]
            .into(),
        )]
        .into();
        assert!(device_target(&objects, &adapter, target_path).unwrap().1);
        assert!(device_target(&objects, &adapter, "untrusted label").is_err());
        assert!(device_target(&objects, &adapter, &adapter).is_err());
        assert!(
            device_target(
                &objects,
                &ObjectPath::try_from("/org/bluez/hci1").unwrap(),
                target_path
            )
            .is_err()
        );
        assert_eq!(
            power_arguments(false).get::<(String, String, Variant)>(),
            Some((ADAPTER.into(), "Powered".into(), false.to_variant()))
        );
    }

    fn fixture_agent() -> (Agent, Rc<RefCell<Vec<Prompt>>>) {
        let prompts = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&prompts);
        let agent = Agent::new(
            ":1.8".into(),
            ObjectPath::try_from("/org/bluez/hci0/dev_11").unwrap(),
            Rc::new(move |p| sink.borrow_mut().push(p)),
        );
        (agent, prompts)
    }

    fn request(
        agent: &Agent,
        sender: Option<&str>,
        method: &str,
        params: Variant,
    ) -> Rc<RefCell<Option<AgentResult>>> {
        let result = Rc::new(RefCell::new(None));
        let sink = Rc::clone(&result);
        agent.handle(
            sender,
            method,
            &params,
            Box::new(move |r| {
                assert!(sink.borrow_mut().replace(r).is_none());
            }),
        );
        result
    }

    #[test]
    fn agent_rejects_other_senders_and_devices() {
        let (agent, prompts) = fixture_agent();
        let other = ObjectPath::try_from("/org/bluez/hci0/dev_22").unwrap();
        for (sender, device) in [
            (Some(":1.9"), &agent.device),
            (Some(BLUEZ), &agent.device),
            (None, &agent.device),
            (Some(":1.8"), &other),
        ] {
            let result = request(
                &agent,
                sender,
                "RequestPinCode",
                (device.clone(),).to_variant(),
            );
            assert_eq!(result.borrow_mut().take(), Some(Err(REJECTED)));
        }
        assert!(prompts.borrow().is_empty());
    }

    #[test]
    fn agent_defers_confirmation_and_validates_typed_credentials() {
        let (agent, prompts) = fixture_agent();
        let sender = Some(":1.8");
        let target = (agent.device.clone(),).to_variant();
        let confirm = request(
            &agent,
            sender,
            "RequestConfirmation",
            (agent.device.clone(), 42u32).to_variant(),
        );
        assert!(confirm.borrow().is_none());
        let prompt = prompts.borrow_mut().pop().unwrap();
        assert!(matches!(prompt.kind, PromptKind::Confirm));
        assert!(prompt.message.contains("000042"));
        (prompt.reply)(Some(String::new()));
        assert_eq!(confirm.borrow_mut().take(), Some(Ok(None)));
        let pin = request(&agent, sender, "RequestPinCode", target.clone());
        let prompt = prompts.borrow_mut().pop().unwrap();
        assert!(matches!(prompt.kind, PromptKind::Pin));
        (prompt.reply)(Some("A9".into()));
        assert_eq!(
            pin.borrow_mut().take(),
            Some(Ok(Some(("A9",).to_variant())))
        );
        let passkey = request(&agent, sender, "RequestPasskey", target.clone());
        let prompt = prompts.borrow_mut().pop().unwrap();
        assert!(matches!(prompt.kind, PromptKind::Passkey));
        (prompt.reply)(Some("000042".into()));
        assert_eq!(
            passkey.borrow_mut().take(),
            Some(Ok(Some((42u32,).to_variant())))
        );
        let invalid = request(&agent, sender, "RequestPasskey", target);
        (prompts.borrow_mut().pop().unwrap().reply)(Some("+123".into()));
        assert_eq!(invalid.borrow_mut().take(), Some(Err(REJECTED)));
    }

    #[test]
    fn display_replies_immediately_and_cancel_invalidates_late_reply() {
        let (agent, prompts) = fixture_agent();
        let sender = Some(":1.8");
        let display = request(
            &agent,
            sender,
            "DisplayPasskey",
            (agent.device.clone(), 5u32, 2u16).to_variant(),
        );
        assert_eq!(display.borrow_mut().take(), Some(Ok(None)));
        let prompt = prompts.borrow_mut().pop().unwrap();
        assert!(matches!(prompt.kind, PromptKind::Display));
        assert!(prompt.message.contains("000005"));
        drop(prompt);
        let target = (agent.device.clone(),).to_variant();
        let first = request(&agent, sender, "RequestPasskey", target.clone());
        let stale = prompts.borrow_mut().pop().unwrap();
        let spoof = request(&agent, Some(":1.9"), "Cancel", ().to_variant());
        assert_eq!(spoof.borrow_mut().take(), Some(Err(REJECTED)));
        assert!(first.borrow().is_none());
        let cancel = request(&agent, sender, "Cancel", ().to_variant());
        assert_eq!(cancel.borrow_mut().take(), Some(Ok(None)));
        assert_eq!(first.borrow_mut().take(), Some(Err(CANCELED)));
        let next = request(&agent, sender, "RequestPasskey", target.clone());
        (stale.reply)(Some("123".into()));
        assert!(first.borrow().is_none() && next.borrow().is_none());
        let release = request(&agent, sender, "Release", ().to_variant());
        assert_eq!(release.borrow_mut().take(), Some(Ok(None)));
        assert_eq!(next.borrow_mut().take(), Some(Err(CANCELED)));
        assert_eq!(
            request(&agent, sender, "RequestPasskey", target)
                .borrow_mut()
                .take(),
            Some(Err(REJECTED))
        );
    }

    #[test]
    fn snapshot_without_an_adapter_is_off() {
        let view = snapshot_from(&Objects::new());
        assert!(!view.powered);
        assert_eq!(view.status, "No Bluetooth adapter");
        assert!(view.items.is_empty());
    }
}
