<p align="center">
  <a href="https://trackleonida.pages.dev"><img src="docs/banner.webp" alt="Leonida Link" width="100%"></a>
</p>

<h3 align="center">Play. Your progress follows.</h3>

<p align="center">
  The mod that links GTA VI to <a href="https://trackleonida.pages.dev"><b>Leonida Tracker</b></a>.<br>
  When the game saves, your missions, items and map update by themselves.
</p>

<p align="center">
  <img alt="Version 1.1.0" src="https://img.shields.io/badge/Version-1.1.0-ff5a9f?style=for-the-badge&labelColor=1d1338">
  <img alt="Windows ViceHook" src="https://img.shields.io/badge/Windows-ViceHook-ff7f6b?style=for-the-badge&labelColor=1d1338">
  <img alt="Linux PengVIn" src="https://img.shields.io/badge/Linux-PengVIn-ffb37c?style=for-the-badge&labelColor=1d1338">
  <a href="LICENSE"><img alt="License GPL 3.0" src="https://img.shields.io/badge/License-GPL_3.0-ffe7a6?style=for-the-badge&labelColor=1d1338"></a>
</p>

<p align="center"><b>English</b> · <a href="README.fr.md">Français</a></p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="#troubleshooting">Troubleshooting</a> ·
  <a href="#credits">Credits</a>
</p>

<br>

<p align="center"><img src="docs/flow-en.webp" alt="The game saves, Leonida Link reads the save, your page updates" width="100%"></p>

Leonida Link follows the **saves**: an item you pick up shows after the game's next save, automatic or manual.

## Install

<img align="right" width="380" src="docs/guide-en.webp" alt="The installation guide on Leonida Tracker">

The site also guides you step by step: **My save**, then **Automatic reading**.

### Windows

1. Install [ViceHook](https://github.com/0x000NULL/vicehook/releases/latest) if you don't have it yet.
2. Download [leonida-link-vicehook-1.1.0.zip](https://trackleonida.pages.dev/mod/leonida-link-vicehook-1.1.0.zip).
3. Close the game and copy `LeonidaLink.asi` next to `ViceHook.dll`, in the `mods` folder.
4. Start the game.

### Linux with PengVIn

1. Download [leonida-link-pengvin-1.1.0.zip](https://trackleonida.pages.dev/mod/leonida-link-pengvin-1.1.0.zip).
2. Close the game and copy the `leonida-link` folder to PengVIn's mods folder.
3. Turn on Leonida Link in the launcher's **Mods** tab, then start the game.

You need a PengVIn that supports ABI 1.4 mods.

### Connect the game

With the game running, open [Leonida Tracker](https://trackleonida.pages.dev) and click **Connect the game**. If your browser asks for access to your device or local network, allow it. You only do this once.

<br clear="right">

## In the game

<img align="right" width="380" src="docs/ingame-en.webp" alt="The Leonida Link menu and its notification in the game">

When Leonida Tracker shows a new item, a notification says so in the game. It comes after the game's save, while the page is open and connected.

- **Windows**: `F11` opens the menu. It shows if the page is connected, turns the notifications on or off, and changes the language. It works with the arrows and Enter, or with a pad.
- **Linux**: the switch for the notifications is in the mod's settings, in PengVIn.

To change the key, edit the `key` line of `leonida-link.ini`, next to the mod, then restart the game.

<br clear="right">

## Privacy

| Guarantee | In practice |
|---|---|
| **Read only** | The mod never changes your save and calls no function of the game. It only writes its own settings, `leonida-link.ini`. |
| **On your computer** | It listens on `127.0.0.1`, port `47621`. No other device can reach it. |
| **One site only** | It gives the save to Leonida Tracker only. Other sites are refused. |
| **Open code** | Each download holds the full source code. |

## Troubleshooting

<details>
<summary><b>The game isn’t answering</b></summary>
<br>

Look for this line in `ViceHook.log` (`mods` folder), or in PengVIn's log:

```text
Leonida Link 1.1.0: ready on 127.0.0.1:47621
```

- **The line is missing**: the mod isn't in the right folder.
- **The line is there**: an ad blocker, Brave or a refused permission is blocking the connection. Safari doesn't allow it.
- **Zen or Firefox**: the browser waits for your answer near the address bar. Tick the option to remember your choice, then accept.

</details>

<details>
<summary><b>No menu in the game</b></summary>
<br>

The menu needs ViceHook 0.16.0 or newer. If another mod uses `F11`, choose another key in `leonida-link.ini`.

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
| [Leonida-Map-Tracker](https://github.com/dimouch-design/Leonida-Map-Tracker) (MIT) | Dimouch-Mod | The model of a mod that works with both ViceHook and PengVIn. It also shows the collectibles on the game's own map. |
| [LootGoblin Tracker](https://github.com/Matotoru/LootGoblinTracker) | Matotoru | The idea of a tracker that follows the save during play. None of its code is used. |
| [ViceHook](https://github.com/0x000NULL/vicehook) (MIT) | Ethan Aldrich | Loading the mod in the game. |
| PengVIn (GPL 3.0) | PengVIn | The interface for native mods on Linux, `sdk/pengvin_mod.h`. |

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
