# Field Notes Home

Run **Field Notes: Open Home** from the Command Palette. For empty startup windows, set `workbench.startupEditor` to `none` and leave `fieldNotes.home.showOnStartup` enabled. Set `fieldNotes.home.name` to customize the greeting. Existing tabs, folders and workspaces take precedence. The page follows the current theme.

The local UI extension reads VSCodium’s recent folders and saved workspaces via `_workbench.getRecentlyOpened` (internal, may change), skips remote and missing entries, then fills remaining places from immediate, visible directories under `~/Projects`, in alphabetical order. Only history entries are tagged Recent. **Open Recent** uses the native picker. Close and reopen the page to refresh projects. No recursive indexing, telemetry, remote assets, or shell commands. Clone uses the built-in Git UI only when selected. The webview uses a nonce policy and only accepts known actions and listed project indexes.

Build from `dashboard/` with `npm ci --ignore-scripts` and `npm run package`. The resulting `../dist/field-notes-home.vsix` is independent of the color extension. To undo, uninstall `field-notes-local.field-notes-home` and restore previous values for the five startup and glass keys plus the greeting in `../presets/home.json`.
