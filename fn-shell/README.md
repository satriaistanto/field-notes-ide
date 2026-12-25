# Field Notes Shell

Four on-demand GTK 4 panels for Hyprland. The first click starts a single GTK application. A second invocation switches panels or dismisses the current one. Escape backs out of a detail screen or closes the panel. Clicking outside consumes that click. No autostart service or closed-state polling.

## Battery

Set Waybar’s `battery.on-click` to `GSK_RENDERER=cairo "$HOME/.local/bin/fn-shell" battery`. BAT0 data and historical discharge samples come from UPower. The ten-minute graph omits charging samples; the average is over available samples, not a full-system AC wattmeter. Expand the bottom row for health, energy, full and design capacities and cycles.

The charge limit switch calls UPower’s `EnableChargeThreshold`, then checks the result against UPower and the Lenovo firmware flag when available. On this Yoga the firmware decides the cutoff. Other systems may use UPower thresholds. Power profile buttons use `org.freedesktop.UPower.PowerProfiles`. The existing Yoga policy can override a manual profile when the power source changes. System authorization applies. No direct privileged writes or extra service.

The 60/90 Hz selector reads the built-in eDP-1 display with `hyprctl monitors` and offers only advertised rates at the current resolution and normal orientation. It uses temporary Hyprland Lua settings and checks the resulting mode. If verification fails, check your display settings. The panel avoids overwriting changes from other display tools. It does not edit the saved monitor config. This Yoga exposes only 90 Hz. Test the read-only UI with `cargo test --locked battery_interaction -- --ignored --nocapture` in a Hyprland session.

## Build and run

Requires Rust/Cargo, pkg-config, GTK 4.12+, gtk4-layer-shell, a layer-shell Wayland compositor, the session and system buses, NetworkManager, and BlueZ. Advanced settings launch `nm-connection-editor` or `blueman-manager`. These are not substitutes for the network services. The CSS is compiled into the app, so rebuild after changing it.

```sh
cargo build --locked --release -j 4
install -Dm755 target/release/fn-shell ~/.local/bin/fn-shell
~/.local/bin/fn-shell --check
~/.local/bin/fn-shell wifi
~/.local/bin/fn-shell bluetooth
~/.local/bin/fn-shell calendar
~/.local/bin/fn-shell battery
```

`--check` reads both services, reporting aggregate counts without printing device or network names. Opening a panel reads current state. Scan is manual. While open, D-Bus signals trigger coalesced refreshes instead of a polling loop. Bluetooth discovery requests are bounded to 15 seconds and can be stopped early. Power off and Forget need confirmation. Pressing Disconnect or Connect is immediate and can interrupt an active connection.

## Calendar

Set the Waybar clock's `on-click` to `GSK_RENDERER=cairo $HOME/.local/bin/fn-shell calendar`, with `tooltip` false. The calendar uses the same blurred surface as the radio panels, centered under the clock. It reads the local date, not online accounts. Weeks start Monday. Click a day or use arrows to change the selection; Page Up/Down moves a month, Shift + Page Up/Down moves a year. Home or Today resets to the local date. Escape, an outside click or clicking the clock again closes it.

## Desktop integration

Set `network.on-click` to `GSK_RENDERER=cairo $HOME/.local/bin/fn-shell wifi` and `bluetooth.on-click` to `GSK_RENDERER=cairo $HOME/.local/bin/fn-shell bluetooth` in Waybar. This selects GTK's CPU renderer for the panels to avoid GPU startup overhead; Hyprland still handles blur. Wi-Fi networks out of range are collapsed. New connections use volatile NetworkManager profiles: use Network settings to save one permanently. With iwd running, password entry through this panel is refused because iwd may independently store the secret. Bluetooth uses one adapter and a temporary pairing agent, not a new system default. Retain `kitty -e nmtui` and `kitty -e bluetui` on right click. The `fn-connectivity` layer uses the same blur policy as the launcher. Do not blur `fn-dismiss`, the transparent click target below the bar. The compositor supplies the entrance and exit fades.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
# Run only from an active Wayland session; briefly opens the test panel.
cargo test --locked panel_navigation_and_confirmation -- --ignored
cargo test --locked calendar_interaction -- --ignored
```

`src/main.rs` routes commands and provides read-only diagnostics. `src/ui.rs` owns GTK widgets, lifecycle and signal subscriptions. `src/model.rs` is the shared interface. The Wi-Fi and Bluetooth modules own their respective service calls. `assets/style.css` is app-local. Do not enable D-Bus message debugging while handling credentials.

## Revert just the calendar

To disable only the clock binding, remove `clock.on-click` and `clock.tooltip`, restore `clock.tooltip-format` to `{calendar}`, and reload Waybar.

## Revert the original connectivity installation

To keep later edits, restore just the two original `on-click` entries, remove the two matching `on-click-right` entries and remove `|fn-connectivity` from the Hyprland controls rule. Reload Waybar with SIGUSR2 on its verified PID. No service to disable. You can then remove the binary; keep the source if you want to rebuild.