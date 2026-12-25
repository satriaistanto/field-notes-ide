//! BAT0 telemetry and privileged actions go through the system services.
use gio::DBusConnection as Bus;
use glib::{
    Variant,
    variant::{FromVariant, ToVariant},
};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicBool, Ordering},
};

pub const BAT: (&str, &str) = (
    "org.freedesktop.UPower",
    "/org/freedesktop/UPower/devices/battery_BAT0",
);
pub const PPD: (&str, &str) = (
    "org.freedesktop.UPower.PowerProfiles",
    "/org/freedesktop/UPower/PowerProfiles",
);
pub const PROPS: &str = "org.freedesktop.DBus.Properties";
const DEVICE: &str = "org.freedesktop.UPower.Device";
const FIRMWARE: &str = "/sys/bus/platform/drivers/ideapad_acpi/VPC2004:00/conservation_mode";
type Dict = HashMap<String, Variant>;
fn get<T: FromVariant>(d: &Dict, key: &str) -> Option<T> {
    d.get(key)?.get()
}
async fn call(
    bus: &Bus,
    target: (&str, &str),
    iface: &str,
    method: &str,
    args: Variant,
) -> Result<Variant, String> {
    bus.call_future(
        Some(target.0),
        target.1,
        iface,
        method,
        Some(&args),
        None,
        gio::DBusCallFlags::NONE,
        4000,
    )
    .await
    .map_err(|e| {
        eprintln!("{method}: {e}");
        if e.matches(gio::DBusError::AccessDenied) {
            "Permission denied by the system.".into()
        } else {
            format!(
                "{} unavailable or request denied.",
                if target == BAT {
                    "Battery control"
                } else {
                    "Power profiles"
                }
            )
        }
    })
}
async fn props(bus: &Bus, target: (&str, &str)) -> Result<Dict, String> {
    let iface = if target == BAT { DEVICE } else { PPD.0 };
    call(bus, target, PROPS, "GetAll", (iface,).to_variant())
        .await?
        .get::<(Dict,)>()
        .map(|d| d.0)
        .ok_or("Unreadable power data".into())
}
pub fn estimate(state: u32, empty: i64, full: i64) -> String {
    let (sec, label) = match state {
        1 => (full, "to full"),
        2 => (empty, "left"),
        3 => return "Empty".into(),
        4 => return "Fully charged".into(),
        5 => return "Charge paused".into(),
        6 => return "On AC power".into(),
        _ => return "Time unavailable".into(),
    };
    if sec <= 0 {
        return "Estimating…".into();
    }
    let mins = (sec / 60).max(1);
    if mins >= 60 {
        format!("{}h {:02}m {label}", mins / 60, mins % 60)
    } else {
        format!("{mins}m {label}")
    }
}
fn trace(values: Vec<(u32, f64, u32)>, now: u32) -> Vec<(u32, f64)> {
    let mut data: Vec<_> = values
        .into_iter()
        .filter(|&(t, w, state)| {
            state == 2 && t <= now && now - t <= 600 && w.is_finite() && w >= 0.
        })
        .map(|(t, w, _)| (t, w))
        .collect();
    data.sort_by_key(|v| v.0);
    data
}
fn history_samples(reply: Option<Variant>, now: u32) -> Option<Vec<(u32, f64)>> {
    let (values,) = reply?.get::<(Vec<(u32, f64, u32)>,)>()?;
    Some(trace(values, now))
}
fn limit(d: &Dict) -> Option<bool> {
    if !get::<bool>(d, "ChargeThresholdSupported")? {
        return None;
    }
    match std::fs::read_to_string(FIRMWARE) {
        Ok(raw) => match raw.trim() {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => get(d, "ChargeThresholdEnabled"),
        Err(_) => None,
    }
}
fn confirm(actual: Option<bool>, wanted: bool) -> Result<(), String> {
    if actual == Some(wanted) {
        Ok(())
    } else {
        Err("The charging limit did not change.".into())
    }
}
#[derive(Default)]
pub struct Data {
    pub percent: Option<f64>,
    pub state: u32,
    pub time: String,
    pub watts: Option<f64>,
    pub limit: Option<bool>,
    pub health: Option<f64>,
    pub energy: Option<f64>,
    pub full: Option<f64>,
    pub design: Option<f64>,
    pub cycles: Option<i32>,
    pub profiles: Vec<String>,
    pub profile: Option<String>,
    pub history: Option<Vec<(u32, f64)>>,
    pub now: u32,
}
fn profile_list(d: &Dict) -> Vec<String> {
    get::<Vec<Dict>>(d, "Profiles")
        .unwrap_or_default()
        .iter()
        .filter_map(|p| get::<String>(p, "Profile"))
        .filter(|s| matches!(s.as_str(), "power-saver" | "balanced" | "performance"))
        .collect()
}
pub async fn read(bus: &Bus) -> Result<Data, String> {
    let d = props(bus, BAT).await?;
    if get::<bool>(&d, "IsPresent") != Some(true) {
        return Err("No battery detected".into());
    }
    let profiles = props(bus, PPD).await.unwrap_or_default();
    let history = call(
        bus,
        BAT,
        DEVICE,
        "GetHistory",
        ("rate", 600u32, 120u32).to_variant(),
    )
    .await
    .ok();
    let now = (glib::real_time() / 1_000_000) as u32;
    let state = get(&d, "State").unwrap_or(0);
    let amount = |k| get::<f64>(&d, k).filter(|v| v.is_finite() && *v >= 0.);
    Ok(Data {
        state,
        percent: amount("Percentage").filter(|v| *v <= 100.),
        time: estimate(
            state,
            get(&d, "TimeToEmpty").unwrap_or(0),
            get(&d, "TimeToFull").unwrap_or(0),
        ),
        watts: amount("EnergyRate"),
        limit: limit(&d),
        health: amount("Capacity").filter(|v| *v > 0.),
        energy: amount("Energy"),
        full: amount("EnergyFull").filter(|v| *v > 0.),
        design: amount("EnergyFullDesign").filter(|v| *v > 0.),
        cycles: get(&d, "ChargeCycles").filter(|v| *v >= 0),
        profiles: profile_list(&profiles),
        profile: get(&profiles, "ActiveProfile"),
        history: history_samples(history, now),
        now,
    })
}
#[derive(Clone, Copy)]
pub enum Change {
    Limit(bool),
    Profile(&'static str),
    Rate(u32),
}
static APPLY_BUSY: AtomicBool = AtomicBool::new(false);
struct ApplyGuard;
impl ApplyGuard {
    fn acquire() -> Result<Self, String> {
        APPLY_BUSY
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .map(|_| Self)
            .map_err(|_| "Another power change is in progress. Try again.".into())
    }
}
impl Drop for ApplyGuard {
    fn drop(&mut self) {
        APPLY_BUSY.store(false, Ordering::Release);
    }
}
pub async fn apply(bus: &Bus, change: Change) -> Result<(), String> {
    let guard = ApplyGuard::acquire()?;
    match change {
        Change::Limit(on) => {
            let before = props(bus, BAT).await?;
            let old = limit(&before).ok_or("Charging limit unavailable")?;
            if old == on {
                return Ok(());
            }
            call(
                bus,
                BAT,
                DEVICE,
                "EnableChargeThreshold",
                (on,).to_variant(),
            )
            .await?;
            glib::timeout_future(std::time::Duration::from_millis(300)).await;
            let after = props(bus, BAT).await?;
            confirm(limit(&after), on)?;
            confirm(get(&after, "ChargeThresholdEnabled"), on)
        }
        Change::Profile(id) => {
            if !profile_list(&props(bus, PPD).await?)
                .iter()
                .any(|s| s == id)
            {
                return Err("Profile unavailable".into());
            }
            call(
                bus,
                PPD,
                PROPS,
                "Set",
                (PPD.0, "ActiveProfile", id.to_variant()).to_variant(),
            )
            .await?;
            if get::<String>(&props(bus, PPD).await?, "ActiveProfile").as_deref() != Some(id) {
                return Err("The system did not keep this profile.".into());
            }
            Ok(())
        }
        Change::Rate(hz) => gio::spawn_blocking(move || {
            // Keep the guard until the worker finishes even if the caller drops its future.
            let _guard = guard;
            crate::display::Display::change(hz)
        })
        .await
        .map_err(|_| "Display command failed")?,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlapping_power_write_is_rejected_until_guard_drops() {
        let first = ApplyGuard::acquire().unwrap();
        assert_eq!(
            std::thread::spawn(|| ApplyGuard::acquire().err())
                .join()
                .unwrap()
                .as_deref(),
            Some("Another power change is in progress. Try again.")
        );
        drop(first);
        assert!(ApplyGuard::acquire().is_ok());
    }
    #[test]
    fn estimate_depends_on_state() {
        assert_eq!(estimate(2, 15840, 0), "4h 24m left");
        assert_eq!(estimate(1, 0, 1200), "20m to full");
        assert_eq!(estimate(2, 0, 0), "Estimating…");
        assert_eq!(estimate(5, 0, 0), "Charge paused");
    }
    #[test]
    fn trace_is_recent_discharge_only() {
        let history = vec![
            (999, 15., 1),
            (990, 7., 2),
            (100, 55., 2),
            (800, 9., 2),
            (850, f64::NAN, 2),
            (1100, 22., 2),
        ];
        assert_eq!(trace(history, 1000), vec![(800, 9.), (990, 7.)]);
    }
    #[test]
    fn history_failure_is_not_a_successful_empty_sample_set() {
        let empty = (Vec::<(u32, f64, u32)>::new(),).to_variant();
        assert_eq!(history_samples(Some(empty), 1000), Some(vec![]));
        assert_eq!(history_samples(None, 1000), None);
        assert_eq!(history_samples(Some("bad reply".to_variant()), 1000), None);
    }
    #[test]
    fn charge_switch_never_assumes_success() {
        assert!(confirm(Some(false), true).is_err());
        assert!(confirm(None, false).is_err());
        assert!(confirm(Some(true), true).is_ok());
    }
}
