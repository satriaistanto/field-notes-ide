# Field Notes · desktop & IDE

A CachyOS / Hyprland setup built around warm Paper and green-black Midnight. Four prints, a wallpaper picker, three floating Waybar groups, Rust panels, a translucent Kitty and an optional transparent VSCodium build.

![Tidal Lines, Volcanic Haze, Ephemeris and Ginkgo](desktop/Pictures/Field-Notes/Proofs.jpg)

## Restore on a clean account

This is a configuration snapshot, not an OS image. Run the blocks in **Bash** from the repository root as your normal user. Review shell scripts and autostart commands first. On an existing machine work from a backup and merge manually: the copy commands below skip existing files, which can leave a mixed configuration. Avoid copying through symlinked configuration directories. Do not install while relying on your current session for unsaved work.

1. Install the packages you need. [packages.txt](packages.txt) records versions on the source machine, not a list to pass directly to pacman. Use Hyprland with **Lua** support and `hyprland-session.target`, Hyprlock, Hypridle, Waybar, SwayNC, Kitty, Fish, Fastfetch, Starship, Rofi with emoji, awww, ImageMagick, libnotify, util-linux, wl-clipboard, cliphist, hyprshot, brightnessctl, playerctl, WirePlumber, GNOME Keyring, Thunar and Zen Browser (or change the browser binding). Fonts: Adwaita Sans and JetBrainsMono Nerd Font. Qt palettes require qt5ct/qt6ct integration. CachyOS Fish defaults are optional.
2. Build [fn-shell](fn-shell/README.md) with Rust, pkg-config, GTK 4.12+ and gtk4-layer-shell. Wi-Fi and Bluetooth require NetworkManager and BlueZ. Optional launchers: nm-connection-editor, blueman, bluetui and nmtui.
3. Prepare a **temporary home tree**. The Qt palette paths and launcher templates need the destination home directory. These examples assume a conventional Linux home path without shell-special characters or spaces.

```bash
stage=$(mktemp -d) && echo "$stage"
cp -a desktop/. "$stage/"
python3 - "$stage" <<'PY'
from pathlib import Path
import sys
stage = Path(sys.argv[1])
for f in [*stage.glob('.config/qt*ct/*.conf'), *stage.glob('.local/share/applications/*.desktop')]:
    f.write_text(f.read_text().replace('@HOME@', str(Path.home())))
PY
cargo build --locked --release --manifest-path fn-shell/Cargo.toml
install -m755 fn-shell/target/release/fn-shell "$stage/.local/bin/fn-shell"
Hyprland --verify-config -c "$stage/.config/hypr/hyprland.lua"
```

4. Review `$stage/.config/hypr/hyprland.lua` (eDP-1, 90 Hz, 1.5×, mouse rules, shortcuts and autostart) and Waybar's `intel_backlight` before installing. Set up your own idle locking policy: **the optional laptop profile only turns the display off, not an automatic lock**. Hyprlock uses a blurred screenshot. Clipboard history is enabled by the Hyprland autostart. Disable both `cliphist store` lines if unsuitable. Only continue if the preceding steps succeeded.

```bash
cp -an "$stage/." "$HOME/"
```

Log into Hyprland, enable the dark app preference if desired and use **Super+Shift+P** to select the first wallpaper. **Super+Space** opens Rofi, **Super+Enter** opens Kitty, **Super+Shift+L** locks. Click the Waybar clock, network or Bluetooth icon for a panel. The [print generator](tools/field-prints.py) optionally writes `rendered-prints/` using Python, Pycairo, NumPy, Pillow and the font path at the bottom of the file. The four original PNGs are ready to use without rendering.

## Editor

Install VSCodium, Neovim, Fish and the fonts above. Close the editor before modifying settings. To restore the language extensions, review [the pinned list](ide/extensions.txt) first. Availability depends on the registry. If an old version is unavailable, select a compatible release manually. The two VSIX packages here contain only the local theme and Home extensions.

```bash
codium --install-extension "$PWD/ide/dist/field-notes-ide.vsix"
codium --install-extension "$PWD/ide/dist/field-notes-home.vsix"
mkdir -p "$HOME/.config/VSCodium/User"
cp -n ide/settings.json "$HOME/.config/VSCodium/User/settings.json"
# Optional: install Python, Jupyter, Neovim and StyLua extensions
while IFS= read -r ext; do codium --install-extension "$ext" || break; done < ide/extensions.txt
```

Merge [settings](ide/settings.json) manually if skipped. Change `fieldNotes.home.name` locally. **Ctrl+K, Ctrl+T** switches themes. [Theme sources](ide/README.md) and [Home sources](ide/dashboard/README.md) include development instructions. The optional LazyVim setup in `optional/neovim` contains a plugin lockfile; inspect its network bootstrap before merging. No plugin caches are included.

### Optional VSCodium Glass

This patches a **separate local copy**. Use the stock setup above when the installed build differs. The tested version is 1.143.17232 on Linux x86-64 under `/usr/share/vscodium`. The builder verifies the exact commit and main process hash. Never bypass the checks or downgrade just to enable Glass. Install Node.js, Python, NumPy and Pillow. Start from a fresh stock profile with plain JSON settings and trusted extensions only. Check the [Glass notes and rollback](ide/glass/README.md) first. Run this block in a new Bash shell; it refuses an existing install.

```bash
set -eu
root="$HOME/.local/opt/field-notes-glass"
launcher="$HOME/.local/bin/codium-glass"
entry="$HOME/.local/share/applications/field-notes-glass.desktop"
for f in "$root" "$launcher" "$entry"; do if [[ -e "$f" || -L "$f" ]]; then echo "Already present: $f"; exit 1; fi; done
/usr/bin/python3 ide/glass/build.py "$root"
GLASS_ROOT="$root/app" GLASS_EXT="$root/extensions" /usr/bin/python3 ide/glass/test_build.py
install -Dm755 ide/glass/codium-glass "$launcher"
mkdir -p "$(dirname "$entry")"
python3 - "$entry" <<'PY'
from pathlib import Path
import sys
with Path(sys.argv[1]).open('x') as output:
    output.write(Path('ide/glass/field-notes-glass.desktop').read_text().replace('@HOME@', str(Path.home())))
PY
```

Launch `~/.local/bin/codium-glass`. **Super+Shift+G** toggles solid and transparent themes in the editor. The launcher falls back to stock after incompatible updates. Keep both profiles separate. Do not push the installed application, its data, copied third-party extensions or project history.

## Hardware-specific files and recovery

`optional/yoga` has an idle rule, battery policy and SwayNC GPU override. Not installed by the steps above. Review ADP0, eDP-1, brightness and power-profile commands, PyGObject, UPower and systemd user dependencies first. On matching hardware merge the files under `optional/yoga/.config` into `~/.config`, then `systemctl --user daemon-reload` and `systemctl --user enable yoga-battery.service` for the next graphical session. Do not apply blindly to other machines.

To roll back, disable any optional service you enabled, move only the newly installed files aside and restore your own backups. Never delete entire config trees or editor profiles. This repository excludes account state, recent projects, clipboard data, network profiles, OS credentials, third-party application builds and unrelated shell integrations. Component licenses remain in their respective directories; this snapshot does not grant a blanket redistribution license.