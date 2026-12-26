# Leonida Link

**Français** · [English](#english)

Relie GTA VI à [Leonida Tracker](https://trackleonida.pages.dev) : quand le jeu sauvegarde, ta progression se met à jour
toute seule dans ton navigateur.

- Le mod **lit** la sauvegarde du mode Histoire. Il ne la modifie jamais et n'appelle aucune fonction du jeu.
- Il répond seulement à Leonida Tracker, sur ton ordinateur (`127.0.0.1`, port 47621). Rien ne part sur Internet.
- Il suit les sauvegardes : un objet ramassé apparaît après la sauvegarde automatique ou manuelle suivante.

## Installer

**Windows, ou Linux avec Proton ou Wine.** Il faut [ViceHook](https://github.com/0x000NULL/vicehook/releases/latest).
Jeu fermé, copie `LeonidaLink.asi` dans le dossier qui contient `ViceHook.dll`, puis lance le jeu. `ViceHook.log` doit
contenir `Leonida Link 1.0.0: ready on 127.0.0.1:47621`.

**Linux avec PengVIn.** Copie le dossier `leonida-link` dans le dossier des mods de PengVIn, puis active Leonida Link dans
l'onglet **Mods** du lanceur. Il faut une version de PengVIn qui prend en charge les mods ABI 1.4.

Ensuite, sur Leonida Tracker : **Ma sauvegarde**, **Mise à jour automatique**, **Connecter le jeu**.

**Sauvegarde introuvable ?** Crée un fichier `leonida-link.txt` à côté du mod, avec le chemin de ton dossier `saves` sur la
première ligne, puis relance le jeu.

**Désinstaller** : supprime `LeonidaLink.asi`, ou le dossier `leonida-link`.

## English

Links GTA VI to [Leonida Tracker](https://trackleonida.pages.dev): when the game saves, your progress updates by itself in
your browser.

- The mod **reads** the Story Mode save. It never changes it, and calls no function of the game.
- It only answers Leonida Tracker, on your computer (`127.0.0.1`, port 47621). Nothing goes to the Internet.
- It follows the saves: an item you pick up shows after the next autosave or manual save.

### Install

**Windows, or Linux with Proton or Wine.** You need [ViceHook](https://github.com/0x000NULL/vicehook/releases/latest).
With the game closed, copy `LeonidaLink.asi` to the folder that holds `ViceHook.dll`, then start the game. `ViceHook.log`
should say `Leonida Link 1.0.0: ready on 127.0.0.1:47621`.

**Linux with PengVIn.** Copy the `leonida-link` folder to PengVIn's mods folder, then turn on Leonida Link in the
launcher's **Mods** tab. It needs a PengVIn that supports ABI 1.4 mods.

Then, on Leonida Tracker: **My save**, **Automatic updates**, **Connect the game**.

**Save not found?** Create a file named `leonida-link.txt` beside the mod, with the path of your `saves` folder on its
first line, then restart the game.

**Uninstall**: delete `LeonidaLink.asi`, or the `leonida-link` folder.

## Credits

By KatanaCZ. Thanks to:

- [Leonida-Map-Tracker](https://github.com/dimouch-design/Leonida-Map-Tracker) by Dimouch-Mod (MIT). It showed how one mod
  can run under both ViceHook and PengVIn. It also puts the collectibles on the game's own map.
- [LootGoblin Tracker](https://github.com/Matotoru/LootGoblinTracker) by Matotoru. The idea of a tracker that follows the
  save while you play. None of its code is used.
- [ViceHook](https://github.com/0x000NULL/vicehook) by Ethan Aldrich (MIT), which loads the plugin.
- PengVIn. `sdk/pengvin_mod.h` is its mod interface, under GPL-3.0-or-later.

Not affiliated with Rockstar Games or Take-Two Interactive.

## Build

Rust, no other dependency. `cargo build --release` makes `leonida_link.dll` (rename it to `LeonidaLink.asi`) or
`libleonida_link.so` and `leonida-link-server`. `cargo test` runs the tests, `tests/pengvin.sh` and `tests/wine.sh` the
Linux ones. `src/server.rs` describes what the page and the mod say to each other.

## License

GPL-3.0-or-later, see `LICENSE`. The source comes with each download.
