# Field Notes IDE

Paper and Midnight share syntax roles and a pair of matching SVG sets. No activation script, external resources or CSS patches. These are local packages, not a marketplace release. Start with the [VSCodium setup](../INSTALL.md#vscodium). For a see-through editor, use the separate [Glass build](../INSTALL.md#vscodium-glass).

Install `dist/field-notes-ide.vsix` with **Extensions: Install from VSIX…**. Choose **Field Notes — Paper** or **Field Notes — Midnight** under Preferences: Color Theme and **Field Notes** under Preferences: File Icon Theme. The desktop preset is separate: merge selected keys from `presets/settings.json`, never replace your settings wholesale. It expects JetBrainsMono Nerd Font and Fish on Linux. The UI uses the platform font. Language scopes depend on the grammar and semantic provider present; the theme does not install language tooling. ANSI whites are darkened on paper and blacks lightened on midnight for legibility. No window opacity changes.

Basic TOML highlighting is included as a static grammar for this installation. It is not a validator or language server. If switching to a dedicated TOML extension, remove the `languages` and `grammars` contributions before rebuilding to avoid competing grammars.

## Editing

Edit the two native theme JSON files directly. To change icon artwork or associations edit `tools/icons.py`, then run these from the project root:

```sh
python3 tools/icons.py
python3 tests/contrast.py
mkdir -p dist
vsce package --no-dependencies --allow-missing-repository -o dist/field-notes-ide.vsix
```

Use @vscode/vsce 4.1.1. Tests cover authored syntax and semantic text on the base, current line and selected backgrounds, plus explicit terminal and common UI text pairs. They are not a guarantee for arbitrary extension decorations, embedded colors, compounded transparency, or OS appearance settings.

## Optional Home and native glass

Install `dist/field-notes-home.vsix` separately and merge `presets/home.json`. Home is a local TypeScript webview with no external resources. See `dashboard/README.md` for its build and data sources. Use **Field Notes: Open Home** from the command palette, or open an empty new window. Existing projects and tabs are not replaced.

The desktop preset requests VSCodium's Modern UI and native frosted overlays at 88% opacity. In this build the Command Palette uses a 12 px backdrop blur with GPU compositing. Reduced transparency, high contrast or unavailable GPU compositing can suppress the effect. The dashboard also uses a frosted Quick Actions panel on wide layouts. There is no desktop bleed-through: the workbench sidebar, terminal, and editor are opaque. No system file edits, compositor rules or injected workbench CSS. To disable native glass set `workbench.modernUIFrostedGlass` to false. To revert this phase only, remove the unchanged keys from `presets/home.json` in User Settings and uninstall `field-notes-local.field-notes-home`. Keep the theme extension installed.

## Reverting

Close VSCodium. Restore the pre-install settings from the private Field Notes backup if you have not edited them since installation. Otherwise remove only unchanged keys from the preset, keeping unrelated settings. Then run `codium --uninstall-extension field-notes-local.field-notes-ide`. The installer does not modify keybindings or other extensions.