# Install Field Notes

[Overview](README.md) · [Desktop](#desktop) · [VSCodium](#vscodium) · [Glass](#vscodium-glass) · [Yoga laptops](#yoga-laptops) · [Rollback](#rollback)

Choose the sections you need. The desktop and editor work independently. For Glass, install the standard editor setup first.

Run commands from the repository root in **Bash** as your normal user. Save your work, back up your settings and review scripts and autostart commands first. The examples assume a Linux home path without spaces or shell-special characters.

## Desktop

These steps assume a clean account. If you already have dotfiles, merge them by hand instead of copying the whole folder. The copy command skips existing files, so you could end up with a mix of old and new settings. Avoid copying through symlinked config directories.

### 1. Check dependencies

[packages.txt](packages.txt) records the versions I used. Don’t pass it directly to pacman.

| Component | What you need |
| --- | --- |
| Session | Hyprland with Lua support and `hyprland-session.target`, Hyprlock, Hypridle, GNOME Keyring |
| Desktop | Waybar, SwayNC, Rofi with emoji, Thunar and Zen Browser (or change the browser shortcut) |
| Terminal | Kitty, Fish, Fastfetch and Starship. CachyOS Fish defaults are optional. |
| Fonts and colors | Adwaita Sans, JetBrainsMono Nerd Font and qt5ct/qt6ct for Qt palettes |
| Wallpaper and shortcuts | Python 3, awww, ImageMagick, libnotify, util-linux, wl-clipboard, cliphist, hyprshot, brightnessctl, playerctl and WirePlumber |
| [Waybar panels](fn-shell/README.md) | Rust with Cargo, pkg-config, GTK 4.12+, gtk4-layer-shell, NetworkManager and BlueZ. The battery panel uses UPower, power-profiles-daemon and `timeout` from coreutils. Optional: nm-connection-editor, blueman, bluetui and nmtui. |

### 2. Build and preview the files

Keep this Bash session open. The next steps use `$stage`, a temporary folder. This block fills in your home path for Qt and the launchers, builds the panels and checks the Hyprland config.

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

### 3. Check your hardware and privacy settings

Stop if any step failed. Before copying, check these files in `$stage/.config/`:

- `hypr/hyprland.lua`: adjust the display (`eDP-1`, 90 Hz, 1.5×), mouse rules, shortcuts and startup commands. Remove both `cliphist store` lines if you don’t want clipboard history.
- `waybar/config.jsonc`: check that `intel_backlight` matches your device.
- `hypr/hyprlock.conf`: the lock screen uses a blurred screenshot. Set up automatic locking separately. The optional Yoga idle rule only turns the screen off.

### 4. Copy the files and sign in to Hyprland

```bash
cp -an "$stage/." "$HOME/"
```

| Shortcut | Action |
| --- | --- |
| Super+Shift+P | Choose a wallpaper |
| Super+Space | Open Rofi |
| Super+Enter | Open Kitty |
| Super+Shift+L | Lock the screen |

Click the clock, network, Bluetooth or battery icon in Waybar to open its panel. In [Battery](fn-shell/README.md#battery), expand **Battery health & cycles** for capacity details. On this Yoga, firmware controls the charge limit. A grayed-out refresh rate means it isn’t available at the current resolution. You can also enable the dark app preference.

The [four PNGs](desktop/Pictures/Field-Notes/) are ready to use. To generate them again, the [print script](tools/field-prints.py) needs Python, Pycairo, NumPy, Pillow and the font path near the end of the file. It writes to `rendered-prints/`.

## VSCodium

For the full editor setup, install VSCodium, Neovim, Fish, Adwaita Sans and JetBrainsMono Nerd Font. Close the editor before changing settings. The two bundled VSIX files contain the [themes and icons](ide/README.md) and [Home dashboard](ide/dashboard/README.md).

```bash
codium --install-extension "$PWD/ide/dist/field-notes-ide.vsix"
codium --install-extension "$PWD/ide/dist/field-notes-home.vsix"
mkdir -p "$HOME/.config/VSCodium/User"
cp -n ide/settings.json "$HOME/.config/VSCodium/User/settings.json"
```

If you already have a settings file, `cp -n` leaves it alone. Merge [the preset](ide/settings.json) manually. Set `fieldNotes.home.name` for the greeting. Press **Ctrl+K**, then **Ctrl+T** to pick Paper or Midnight.

### Optional language tools

Review the [pinned extensions](ide/extensions.txt) before installing. If a version is no longer available from the registry, choose a compatible release manually and continue with the remaining entries.

```bash
# Optional: install Python, Jupyter, Neovim and StyLua extensions
while IFS= read -r ext; do codium --install-extension "$ext" || break; done < ide/extensions.txt
```

The [LazyVim setup](optional/neovim/) includes a plugin lockfile but no plugin cache. Review what it downloads before merging.

## VSCodium Glass

Glass patches a separate copy of VSCodium. It was tested with **1.143.17232** on Linux x86-64 at `/usr/share/vscodium`. The builder checks the exact commit and main process hash. If either differs, use standard VSCodium. Don’t bypass the checks or downgrade.

Install Node.js, Python, NumPy and Pillow. Start with a fresh stock profile, plain JSON settings and trusted extensions only. Read the [Glass notes and rollback instructions](ide/glass/README.md) first. Run this block in a new Bash shell from the repository root. It stops if an installation already exists.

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

Launch `~/.local/bin/codium-glass`. Press **Super+Shift+G** in the editor to switch between solid and transparent themes. The launcher falls back to stock after incompatible updates. Keep the profiles separate. Don’t publish the installed app, user data, copied third-party extensions or project history.

## Yoga laptops

The [optional Yoga files](optional/yoga/) include an idle rule, battery policy and SwayNC GPU override. The desktop steps skip them. Check `ADP0`, `eDP-1`, brightness and power-profile commands, PyGObject, UPower and systemd user dependencies before using them.

On matching hardware only, merge `optional/yoga/.config` into `~/.config`, then run these commands for the next graphical session:

```bash
systemctl --user daemon-reload
systemctl --user enable yoga-battery.service
```

## Rollback

Disable any optional service you enabled. Move only the files you installed aside and restore your backups. Don’t delete entire config folders or editor profiles.

This snapshot excludes account state, recent projects, clipboard data, network profiles, OS credentials, third-party application builds and unrelated shell integrations. Component licenses remain in their respective directories. The snapshot grants no blanket redistribution license.
