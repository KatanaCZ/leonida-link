<p align="center">
  <a href="https://trackleonida.pages.dev"><img src="docs/banner.webp" alt="Leonida Link" width="100%"></a>
</p>

<h3 align="center">Play. Your progress follows.</h3>

<p align="center">
  The mod that links GTA VI to <a href="https://trackleonida.pages.dev"><b>Leonida Tracker</b></a>.<br>
  Your items, missions and map update by themselves while you play.
</p>

<p align="center">
  <img alt="Version 1.4.1" src="https://img.shields.io/badge/Version-1.4.1-ff5a9f?style=for-the-badge&labelColor=1d1338">
  <img alt="Windows ViceHook" src="https://img.shields.io/badge/Windows-ViceHook-ff7f6b?style=for-the-badge&labelColor=1d1338">
  <img alt="Linux PengVIn" src="https://img.shields.io/badge/Linux-PengVIn-ffb37c?style=for-the-badge&labelColor=1d1338">
  <a href="LICENSE"><img alt="License GPL 3.0" src="https://img.shields.io/badge/License-GPL_3.0-ffe7a6?style=for-the-badge&labelColor=1d1338"></a>
</p>

<p align="center"><b>English</b> · <a href="README.fr.md">Français</a></p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#in-the-game">In the game</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="#troubleshooting">Troubleshooting</a> ·
  <a href="#credits">Credits</a>
</p>

<br>

<p align="center"><img src="docs/flow-en.webp" alt="You play, Leonida Link reads your progress, your page updates" width="100%"></p>

- **Items you pick up** (cards, watches, meteorites, street art and more) show within seconds. No need to save.
- **Everything else** (missions, stunts, hoops, races) shows after the game's next save, automatic or manual. The game saves by itself every minute or so.

## Install

<img align="right" width="380" src="docs/guide-en.webp" alt="The installation guide on Leonida Tracker">

The site also guides you step by step: click **Connect the game**, at the top of the page.

### Windows

1. Install the latest [ViceHook](https://github.com/0x000NULL/vicehook/releases/latest) (**0.35.0 or newer**), even if your launcher or port came with one: it is often an older version. Replace the `ViceHook.dll` in the `mods` folder.
2. Download [leonida-link-vicehook-1.4.1.zip](https://trackleonida.pages.dev/mod/leonida-link-vicehook-1.4.1.zip).
3. Close the game and copy `LeonidaLink.asi` next to `ViceHook.dll`, in the `mods` folder.
4. Start the game.

### Linux with PengVIn

1. Download [leonida-link-pengvin-1.4.1.zip](https://trackleonida.pages.dev/mod/leonida-link-pengvin-1.4.1.zip).
2. Close the game and extract the ZIP.
3. In the PengVIn launcher, open the **Mods** tab and click **Open folder**. Copy the whole `leonida-link` folder into the folder that opens (`~/.local/share/PengVIn/mods` by default).
4. In the **Mods** tab, turn on Leonida Link, then start the game. If it isn't in the list, switch to another tab and come back.

Don't use **Add mod**: it only takes a single `.so` file, and the mod needs its whole folder.

You need a PengVIn that supports ABI 1.4 mods.

### Connect the game

With the game running, open [Leonida Tracker](https://trackleonida.pages.dev) and click **Connect the game**. If your browser asks for access to your device or local network, allow it. You only do this once.

<br clear="right">

## In the game

`F8` opens the menu, with the keyboard or a pad. It is the same on Windows and Linux.

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/map-en.webp" alt="Markers tab: a switch for each category, for the pause map and for the minimap" width="100%"><br><b>Markers</b><br>Choose what each map of the game shows.</td>
    <td width="50%" valign="top"><img src="docs/details-en.webp" alt="Details of the stunts: time trials are hidden, the rest is shown" width="100%"><br><b>Details</b><br>Go further, item by item: stunts without time trials, for example.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/ingame-en.webp" alt="Notifications tab, with a notification under the menu" width="100%"><br><b>Notifications</b><br>On or off, how long, where and how big.</td>
    <td width="50%" valign="top"><img src="docs/display-en.webp" alt="Display tab: position, size, background and animations of the menu" width="100%"><br><b>Display</b><br>Put the menu where you want, at the size you want.</td>
  </tr>
</table>

The **General** tab has the language, a link to Leonida Tracker, and a reset.

### Markers on the maps

The game's own maps can show what you have left to find or do: cards, magazines, treasures, meteorites, stunts, labs and more. No missions and no random encounters.

- **Pause menu map**: every place left, all over Leonida.
- **Minimap**: only the places nearest to you, up to 250, with a maximum distance if you want one.

The markers are off until you turn them on. The list comes from Leonida Tracker, so connect the page once. A marker goes away when the page shows the item as found.

On Windows, the markers need ViceHook 0.35.0 or newer. With an older one they can lose their colors, make the game stutter, or not work at all.

### Notifications

When Leonida Tracker shows a new item, a notification says so in the game. It comes within seconds of picking the item up, while the page is open and connected.

### Move the menu or the notifications

On a **Position** line, the left and right arrows go from corner to corner. Press Enter to move it anywhere with the arrows, then Enter again to keep it there.

### Change the menu's key

- **Windows**: edit the `menu_key` line of `leonida-link.ini`, next to the mod, then restart the game.
- **Linux**: go to the game's settings, **PengVIn** then **Mods**. You can also turn the notifications off there.

## Privacy

| Guarantee | In practice |
|---|---|
| **Read only** | The mod never changes your save. It only writes its own files: `leonida-link.ini` (settings), `leonida-places.txt` (what is left to find) and `leonida-watch.txt` (the items to follow). While a page is connected, it asks the game which items you have found. It changes something in the game only to put the markers on the maps, and only while you have them switched on. |
| **On your computer** | It listens on `127.0.0.1`, port `47621`. No other device can reach it. |
| **One site only** | It gives the save to Leonida Tracker only. Other sites are refused. |
| **Open code** | Each download holds the full source code. |

## Troubleshooting

<details>
<summary><b>No markers on the maps</b></summary>
<br>

Open Leonida Tracker with the game running, so the mod gets the list. Then check in the `F8` menu that the map you look at is switched on, and **Show the markers** too.

Markers of the minimap disappear for a moment when you press Escape or `M`: the mod takes them away so they don't show on the pause menu map.

</details>

<details>
<summary><b>The game isn’t answering</b></summary>
<br>

Look for this line in the log, which is in the mods folder: `ViceHook.log` on Windows, `.pengvin/logs/leonida-link.log` on PengVIn (the `.pengvin` folder is hidden).

```text
Leonida Link 1.4.1: ready on 127.0.0.1:47621
```

- **The line is missing**: the mod isn't in the right folder, or isn't turned on in PengVIn.
- **The line is there**: an ad blocker, Brave or a refused permission is blocking the connection. Safari doesn't allow it.
- **Zen or Firefox**: the browser waits for your answer near the address bar. Tick the option to remember your choice, then accept.

</details>

<details>
<summary><b>No menu in the game</b></summary>
<br>

- **Windows**: check that `LeonidaLink.asi` is in the `mods` folder of the version you play: after an update of the game's port, it may be missing. The first line of `ViceHook.log` gives your ViceHook version: it must be 0.35.0 or newer. If another mod uses `F8`, choose another key in `leonida-link.ini`.
- **Linux**: the menu needs Leonida Link 1.3.0 or newer. If another mod uses `F8`, choose another key in the game's settings, **PengVIn** then **Mods**.

</details>

<details>
<summary><b>Save not found</b></summary>
<br>

Create a file named `leonida-link.txt` next to the mod. Write the path of your `saves` folder on the first line, then restart the game.

</details>

<details>
<summary><b>Uninstall</b></summary>
<br>

With the game closed, delete `LeonidaLink.asi`, or the `leonida-link` folder on PengVIn.

</details>

## Credits

Designed and built by **KatanaCZ**, thanks to the work of:

| Project | Author | What it brought |
|---|---|---|
| [Leonida-Map-Tracker](https://github.com/dimouch-design/Leonida-Map-Tracker) (MIT) | Dimouch-Mod | The model of a mod that works with both ViceHook and PengVIn, the style of the markers on the game's map, and how to ask the game which items are found. |
| [hidden-map-blips](https://github.com/wuruoye/GTA6-Mods) (MIT) | wuruoye | The setting that keeps the markers visible when the map is zoomed out. |
| [XEL](https://github.com/xel-framework/xel) (LGPL 3.0) | xel-framework | The list of the game's map icons, to choose those that match the site's. |
| [VISE](https://github.com/letilav0/VISE) (MIT) | letilav0 | Where the game counts its markers, so the mod always leaves room for the game's own. |
| [LootGoblin Tracker](https://github.com/Matotoru/LootGoblinTracker) | Matotoru | The idea of a tracker that follows the save during play. None of its code is used. |
| [ViceHook](https://github.com/0x000NULL/vicehook) (MIT) | Ethan Aldrich | Loading the mod in the game, and how to place the markers, reused on Linux. |
| PengVIn (GPL 3.0) | PengVIn | The interface for native mods on Linux, `sdk/pengvin_mod.h`. |
| [Archivo](https://github.com/Omnibus-Type/Archivo) (OFL 1.1) | Omnibus-Type | The letters of the menu on Linux. Its license is in `assets/ARCHIVO-LICENSE.txt`. |

## Build

Rust is all you need.

```sh
cargo build --release
cargo test
```

| System | Files made |
|---|---|
| Windows | `leonida_link.dll`, to rename to `LeonidaLink.asi` |
| PengVIn | `libleonida_link.so`, `leonida-link-server` |

`tests/pengvin.sh` tests the Linux version, `tests/menu.rs` the menu in the game. `src/server.rs` describes what the page and the mod say to each other.

---

<p align="center"><sub>Fan project under the GPL 3.0 or later, not affiliated with Rockstar Games or Take-Two Interactive.</sub></p>
