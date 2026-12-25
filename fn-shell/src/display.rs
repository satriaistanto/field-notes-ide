//! Read the real Hyprland mode list, never construct custom timings.
use std::process::Command;

pub struct Display {
    pub current: u32,
    current_hz: f64,
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    scale: f64,
    modes: Vec<f64>,
}
fn query(args: &[&str]) -> Option<String> {
    let out = Command::new("/usr/bin/timeout")
        .args(["2", "/usr/bin/hyprctl"])
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8(out.stdout).ok())
        .flatten()
}
impl Display {
    pub fn read() -> Option<Self> {
        Self::parse(&query(&["monitors"])?)
    }
    fn parse(raw: &str) -> Option<Self> {
        let section = raw
            .split("Monitor ")
            .find(|s| s.starts_with("eDP-1 (ID "))?;
        let field = |key: &str| section.lines().find_map(|s| s.trim().strip_prefix(key));
        let (mode, position) = section.lines().nth(1)?.trim().split_once(" at ")?;
        let (resolution, hz) = mode.split_once('@')?;
        let (w, h) = resolution.split_once('x')?;
        let (x, y) = position.split_once('x')?;
        let current_hz = hz.parse::<f64>().ok()?;
        let scale = field("scale: ")?.parse::<f64>().ok()?;
        if !current_hz.is_finite()
            || current_hz <= 0.
            || field("transform: ")? != "0"
            || !(0.25..=8.).contains(&scale)
        {
            return None;
        }
        let modes = field("availableModes: ")?
            .split_whitespace()
            .filter_map(|m| {
                let (size, rate) = m.split_once('@')?;
                if size != resolution {
                    return None;
                }
                rate.strip_suffix("Hz")?.parse::<f64>().ok()
            })
            .collect();
        Some(Self {
            width: w.parse().ok()?,
            height: h.parse().ok()?,
            x: x.parse().ok()?,
            y: y.parse().ok()?,
            scale,
            current: current_hz.round() as u32,
            current_hz,
            modes,
        })
    }
    pub fn mode(&self, hz: u32) -> Option<String> {
        Some(self.mode_command(self.advertised_rate(hz)?))
    }

    fn advertised_rate(&self, hz: u32) -> Option<f64> {
        if !matches!(hz, 60 | 90) {
            return None;
        }
        self.modes
            .iter()
            .copied()
            .find(|&r| (r - hz as f64).abs() < 0.2)
    }

    fn mode_command(&self, rate: f64) -> String {
        // Check the snapshot inside the same compositor eval as the write.
        format!(
            "local m=hl.get_monitor(\"eDP-1\"); \
             if m and m.name==\"eDP-1\" and m.width=={width} and m.height=={height} \
             and m.x=={x} and m.y=={y} and m.scale=={scale} and m.transform==0 \
             and math.abs(m.refresh_rate-{current_hz})<0.0001 then \
             hl.monitor({{output=\"eDP-1\", mode=\"{width}x{height}@{rate}\", \
             position=\"{x}x{y}\", scale=\"{scale}\"}}) end",
            width = self.width,
            height = self.height,
            x = self.x,
            y = self.y,
            scale = self.scale,
            current_hz = self.current_hz,
        )
    }

    fn matches_rate(&self, rate: f64) -> bool {
        // Advertised rates are rounded to 0.01 Hz; allow half a step plus float error.
        (self.current_hz - rate).abs() <= 0.005_000_001
    }

    pub fn change(hz: u32) -> Result<(), String> {
        Self::change_with(hz, Self::read, |cmd| {
            query(&["eval", cmd]);
            std::thread::sleep(std::time::Duration::from_millis(500));
        })
    }

    fn change_with(
        hz: u32,
        mut read: impl FnMut() -> Option<Self>,
        write: impl FnOnce(&str),
    ) -> Result<(), String> {
        let d = read().ok_or("Display unavailable")?;
        let desired = d
            .advertised_rate(hz)
            .ok_or("Rate not advertised at this resolution")?;
        if d.matches_rate(desired) {
            return Ok(());
        }
        write(&d.mode_command(desired));
        if read().is_some_and(|s| {
            s.matches_rate(desired)
                && (s.width, s.height, s.x, s.y, s.scale) == (d.width, d.height, d.x, d.y, d.scale)
        }) {
            Ok(())
        } else {
            // Readback cannot establish ownership; restoring could overwrite another change.
            Err("Display change could not be verified. Check display settings.".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PANEL: &str = "Monitor eDP-1 (ID 0):\n\t2880x1800@90.00700 at 0x0\n\tscale: 1.5\n\ttransform: 0\n\tavailableModes: 2880x1800@90.01Hz 1920x1080@60.00Hz\n";
    fn change_with_observations(
        observations: &[Option<&str>],
    ) -> (Result<(), String>, Vec<String>) {
        let mut reads = observations.iter().copied();
        let mut writes = Vec::new();
        let result = Display::change_with(
            60,
            || reads.next().flatten().and_then(Display::parse),
            |cmd| writes.push(cmd.to_owned()),
        );
        (result, writes)
    }

    #[test]
    fn mode_command_guards_against_stale_snapshot() {
        let initial = PANEL.replace("1920x1080@60.00", "2880x1800@59.94");
        let command = Display::parse(&initial).unwrap().mode(60).unwrap();
        let script = format!(
            r#"
            local calls = 0
            local m = {{name="eDP-1", width=2880, height=1800, x=0, y=0,
                        scale=1.5, transform=0, refresh_rate=90.007}}
            local hl = {{
                get_monitor = function(name) assert(name == "eDP-1"); return m end,
                monitor = function(rule)
                    assert(rule.output == "eDP-1" and rule.mode == "2880x1800@59.94")
                    calls = calls + 1
                end,
            }}
            local function apply() {command} end
            for key, value in pairs({{name="DP-1", width=1920, height=1080, x=100, y=100,
                                     scale=2, transform=1, refresh_rate=90.01}}) do
                local original = m[key]
                m[key] = value
                apply()
                assert(calls == 0, "wrote over changed " .. key)
                m[key] = original
            end
            apply()
            assert(calls == 1, "did not apply with unchanged snapshot")
            m = nil
            apply()
            assert(calls == 1, "wrote with monitor missing")
            "#,
        );
        let output = match Command::new("lua").args(["-E", "-e", &script]).output() {
            Ok(output) => output,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("skipping guard test: lua not installed");
                return;
            }
            Err(err) => panic!("could not run lua: {err}"),
        };
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn concurrent_layout_change_is_not_overwritten() {
        let initial = PANEL.replace("1920x1080@60.00", "2880x1800@59.94");
        let concurrent = initial.replace("90.00700 at 0x0", "59.941 at 100x0");
        let (result, writes) = change_with_observations(&[Some(&initial), Some(&concurrent)]);
        assert_eq!(writes.len(), 1, "must never reapply the old mode");
        assert!(result.unwrap_err().contains("Check display settings"));
    }

    #[test]
    fn same_rounded_rate_does_not_confirm_a_different_mode() {
        let initial = PANEL.replace("1920x1080@60.00", "2880x1800@59.94Hz 2880x1800@60.00");
        let wrong = initial.replace("90.00700 at", "60.000 at");
        let (result, _) = change_with_observations(&[Some(&initial), Some(&wrong)]);
        assert!(result.is_err());
    }

    #[test]
    fn unavailable_readback_does_not_trigger_rollback() {
        let initial = PANEL.replace("1920x1080@60.00", "2880x1800@59.94");
        let (result, writes) = change_with_observations(&[Some(&initial), None]);
        assert_eq!(writes.len(), 1);
        assert!(result.unwrap_err().contains("Check display settings"));
    }

    #[test]
    fn same_rounded_rate_is_not_a_noop_if_mode_differs() {
        let initial = PANEL
            .replace("1920x1080@60.00", "2880x1800@59.94Hz 2880x1800@60.00")
            .replace("90.00700 at", "60.000 at");
        let selected = initial.replace("60.000 at", "59.94499 at");
        let (result, writes) = change_with_observations(&[Some(&initial), Some(&selected)]);
        assert_eq!(writes.len(), 1);
        assert!(writes[0].contains("2880x1800@59.94"));
        assert_eq!(result, Ok(()));

        let (result, writes) = change_with_observations(&[Some(&selected)]);
        assert!(writes.is_empty());
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn only_native_advertised_rates() {
        let info = Display::parse(PANEL).unwrap();
        assert_eq!(info.current, 90);
        assert!(info.mode(60).is_none());
        assert!(info.mode(120).is_none());
        assert!(Display::parse(&PANEL.replace("eDP-1", "DP-1")).is_none());
        let both = Display::parse(&PANEL.replace("1920x1080@60.00", "2880x1800@59.94")).unwrap();
        let change = both.mode(60).unwrap();
        assert!(change.contains("2880x1800@59.94"));
        assert!(change.contains("1.5"));
    }
}
