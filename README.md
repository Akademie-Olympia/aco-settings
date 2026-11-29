# ACO Einstellungen

The settings app of the ACO desktop: one native binary (Rust, GTK 4, libadwaita) that looks like the rest of the
desktop and follows profile, light/dark and accent automatically.

| Page | What it does |
| --- | --- |
| WLAN & Netzwerk | Wi-Fi on/off, current connection, nearby networks, joining (password through a private file, never on the command line) |
| Bluetooth | On/off, paired devices (connect, disconnect, remove), search and pair new devices |
| Ton | Output and input device, volume, mute |
| Bildschirme | Arrange monitors by dragging (they snap to each other's edges), resolution, scale, rotation, on/off, mirroring; a new layout reverts after 15 s unless confirmed; workspace mode and fixed circles |
| Darstellung | Profile (ACO, Graphit, Kühl, Warm), light/dark, accent colour, transparency, menu bar text and tint |
| Hintergrundbild | Every wallpaper as a preview tile |
| Fenster | Tile or float new windows |
| Default apps | Which app opens links, mail, calendar files, folders, music, videos, pictures, PDFs, text and archives; "Use the ACO apps" sets the ACO apps where installed. Written through GIO to `~/.config/mimeapps.list` (aco-hypr's `defaults.sh` only fills what is missing there) |
| Mitteilungen | Do not disturb, notification centre |
| Bildschirmfotos | Clipboard, folder or both; the folder; open the editor or not; preview notification |
| Energie | Battery charge, time left, draw, health; energy mode |
| Date & time | 24/12-hour clock for the whole desktop (`aco-theme clock`), time zone with search and automatic time (systemd-timedated over D-Bus; the polkit agent asks for the administrator password) |
| System | Device, system, processor, memory, graphics; copy a report |

```bash
aco-settings              # Super + I, the Arch menu, the control centre
aco-settings displays     # open a page directly: network bluetooth sound displays appearance
                          # wallpaper windows default-apps notifications screenshots power date-time about
```

The sidebar groups settings by connections, workspace and device. Press Ctrl+F to focus the search field,
type a page name or a term such as `Skalierung`, then press Enter to open the first result.
At narrow widths, use the back button to return to the sidebar.

## Languages

The app is moving to English with translations from PO files (`po/de.po`, aco-common `i18n`); pages that are not
converted yet still show German text.

## Design

- **Native and light**: no runtime besides GTK and libadwaita, which the desktop already has; started on demand, no
  daemon, nothing in the background. Pages are built the first time they are opened.
- **Safe**: Rust (memory safety); every system tool is started directly with an argument list, never through a
  shell, so no network name, path or password can become a command. Device addresses are checked before use.
  Monitor layouts go through `monitors.sh layout`, which validates every value again. Secrets never appear in
  process arguments.
- **One source of truth**: the app uses the same tools as the terminal and the menus (`aco-theme`, `monitors.sh`,
  `wallpaper.sh`, `wpctl`, `pactl`, `nmcli`, `bluetoothctl`, `busctl` for power-profiles-daemon, `swaync-client`)
  and the same small settings files in `~/.config/aco/` (`screenshot.conf`, `workspaces.conf`, `windows.conf`).

## Build

```bash
cargo build --release      # needs gtk4 and libadwaita development files (the normal packages on Arch)
```

The package recipe in `packaging/arch/PKGBUILD` builds from source with `cargo --frozen` (Arch Rust guidelines).
[MIT licence](LICENSE).
