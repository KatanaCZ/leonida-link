<p align="center">
  <a href="https://trackleonida.pages.dev"><img src="docs/banner.webp" alt="Leonida Link" width="100%"></a>
</p>

<h3 align="center">Joue. Ta progression suit.</h3>

<p align="center">
  Le mod qui relie GTA VI à <a href="https://trackleonida.pages.dev"><b>Leonida Tracker</b></a>.<br>
  Quand le jeu sauvegarde, tes missions, tes objets et ta carte se mettent à jour tout seuls.
</p>

<p align="center">
  <img alt="Version 1.2.0" src="https://img.shields.io/badge/Version-1.2.0-ff5a9f?style=for-the-badge&labelColor=1d1338">
  <img alt="Windows ViceHook" src="https://img.shields.io/badge/Windows-ViceHook-ff7f6b?style=for-the-badge&labelColor=1d1338">
  <img alt="Linux PengVIn" src="https://img.shields.io/badge/Linux-PengVIn-ffb37c?style=for-the-badge&labelColor=1d1338">
  <a href="LICENSE"><img alt="Licence GPL 3.0" src="https://img.shields.io/badge/Licence-GPL_3.0-ffe7a6?style=for-the-badge&labelColor=1d1338"></a>
</p>

<p align="center"><a href="README.md">English</a> · <b>Français</b></p>

<p align="center">
  <a href="#installer">Installer</a> ·
  <a href="#confidentialité">Confidentialité</a> ·
  <a href="#dépannage">Dépannage</a> ·
  <a href="#crédits">Crédits</a>
</p>

<br>

<p align="center"><img src="docs/flow-fr.webp" alt="Le jeu sauvegarde, Leonida Link lit la sauvegarde, ta page est à jour" width="100%"></p>

Leonida Link suit les **sauvegardes** : un objet ramassé apparaît après la sauvegarde suivante du jeu, automatique ou manuelle.

## Installer

<img align="right" width="380" src="docs/guide-fr.webp" alt="Le guide d’installation sur Leonida Tracker">

Le site te guide aussi pas à pas : clique sur **Connecter le jeu**, en haut de la page.

### Windows

1. Installe [ViceHook](https://github.com/0x000NULL/vicehook/releases/latest), si tu ne l’as pas déjà.
2. Télécharge [leonida-link-vicehook-1.2.0.zip](https://trackleonida.pages.dev/mod/leonida-link-vicehook-1.2.0.zip).
3. Ferme le jeu et copie `LeonidaLink.asi` à côté de `ViceHook.dll`, dans le dossier `mods`.
4. Lance le jeu.

### Linux avec PengVIn

1. Télécharge [leonida-link-pengvin-1.2.0.zip](https://trackleonida.pages.dev/mod/leonida-link-pengvin-1.2.0.zip).
2. Ferme le jeu et copie le dossier `leonida-link` dans le dossier des mods de PengVIn.
3. Active Leonida Link dans l’onglet **Mods** du lanceur, puis lance le jeu.

Il faut une version de PengVIn compatible avec les mods ABI 1.4.

### Connecter le jeu

Jeu lancé, ouvre [Leonida Tracker](https://trackleonida.pages.dev) et clique sur **Connecter le jeu**. Si ton navigateur demande l’accès à ton appareil ou au réseau local, accepte. C’est à faire une seule fois.

<br clear="right">

## Dans le jeu

<img align="right" width="380" src="docs/ingame-fr.webp" alt="Le menu de Leonida Link et sa notification dans le jeu">

Quand Leonida Tracker affiche un nouvel objet, une notification te le dit dans le jeu. Elle arrive après la sauvegarde du jeu, si la page est ouverte et connectée.

- **Windows** : `F8` ouvre le menu. Il indique si la page est connectée, active ou coupe les notifications, règle les repères sur les cartes et change la langue. Il se contrôle avec les flèches et Entrée, ou à la manette.
- **Linux** : les notifications s’activent dans les réglages du mod, dans PengVIn.

Pour changer la touche, modifie la ligne `menu_key` de `leonida-link.ini`, à côté du mod, puis relance le jeu.

<br clear="right">

## Les repères sur les cartes du jeu

<img align="right" width="380" src="docs/map-fr.webp" alt="La page du menu qui règle les repères sur les cartes">

Sous Windows, les cartes du jeu peuvent montrer ce qu’il te reste à trouver ou à faire : cartes, magazines, trésors, météorites, cascades, labos et plus. Ni missions, ni rencontres aléatoires.

Appuie sur `F8`, puis choisis **Repères sur les cartes**. Tu décides pour chaque type et chaque carte :

- **Carte du menu** : tous les lieux restants, partout en Leonida.
- **Mini-carte** : seulement les lieux les plus proches de toi, d’aucun à 250.

Les repères sont désactivés au départ. La liste vient de Leonida Tracker : connecte la page une fois. Un repère disparaît quand le jeu a sauvegardé et que la page affiche l’objet comme trouvé.

Les repères demandent ViceHook 0.16.0 ou plus récent. Le mod pour PengVIn ne les a pas.

<br clear="right">

## Confidentialité

| Garantie | En pratique |
|---|---|
| **Lecture seule** | Le mod ne modifie jamais ta sauvegarde. Il n’écrit que ses propres fichiers : `leonida-link.ini` (réglages) et `leonida-places.txt` (ce qu’il reste à trouver). Il n’appelle des fonctions du jeu que pour les repères sur les cartes, et seulement quand tu les actives. |
| **Sur ton ordinateur** | Il écoute sur `127.0.0.1`, port `47621`. Aucun autre appareil ne peut le joindre. |
| **Un seul site** | Il ne donne la sauvegarde qu’à Leonida Tracker. Les autres sites sont refusés. |
| **Code ouvert** | Chaque téléchargement contient le code source complet. |

## Dépannage

<details>
<summary><b>Aucun repère sur les cartes</b></summary>
<br>

Ouvre Leonida Tracker pendant que le jeu tourne, pour que le mod reçoive la liste. Vérifie ensuite dans le menu `F8` que la carte que tu regardes est sur **Oui**.

Les repères de la mini-carte disparaissent un instant quand tu appuies sur Échap ou `M` : le mod les retire pour qu’ils n’apparaissent pas sur la carte du menu.

</details>

<details>
<summary><b>Le jeu ne répond pas</b></summary>
<br>

Cherche cette ligne dans `ViceHook.log` (dossier `mods`), ou dans le journal de PengVIn :

```text
Leonida Link 1.2.0: ready on 127.0.0.1:47621
```

- **La ligne manque** : le mod n’est pas dans le bon dossier.
- **La ligne est là** : un bloqueur de publicités, Brave ou une permission refusée bloque la connexion. Safari ne la permet pas.
- **Zen ou Firefox** : le navigateur attend ta réponse près de la barre d’adresse. Coche l’option pour retenir ton choix, puis accepte.

</details>

<details>
<summary><b>Pas de menu dans le jeu</b></summary>
<br>

Le menu demande ViceHook 0.16.0 ou plus récent. Si un autre mod utilise `F8`, choisis une autre touche dans `leonida-link.ini`.

</details>

<details>
<summary><b>Sauvegarde introuvable</b></summary>
<br>

Crée un fichier `leonida-link.txt` à côté du mod. Écris le chemin de ton dossier `saves` sur la première ligne, puis relance le jeu.

</details>

<details>
<summary><b>Désinstaller</b></summary>
<br>

Jeu fermé, supprime `LeonidaLink.asi`, ou le dossier `leonida-link` sous PengVIn.

</details>

## Crédits

Conçu et développé par **KatanaCZ**, grâce au travail de :

| Projet | Auteur | Apport |
|---|---|---|
| [Leonida-Map-Tracker](https://github.com/dimouch-design/Leonida-Map-Tracker) (MIT) | Dimouch-Mod | Le modèle d’un mod qui marche avec ViceHook et PengVIn, et le style des repères sur la carte du jeu. |
| [hidden-map-blips](https://github.com/wuruoye/GTA6-Mods) (MIT) | wuruoye | Le réglage qui garde les repères visibles quand la carte est dézoomée. |
| [XEL](https://github.com/xel-framework/xel) (LGPL 3.0) | xel-framework | La liste des icônes de carte du jeu, pour choisir celles qui correspondent au site. |
| [VISE](https://github.com/letilav0/VISE) (MIT) | letilav0 | L’endroit où le jeu compte ses repères, pour toujours laisser de la place aux siens. |
| [LootGoblin Tracker](https://github.com/Matotoru/LootGoblinTracker) | Matotoru | L’idée d’un tracker qui suit la sauvegarde en jeu. Aucun code repris. |
| [ViceHook](https://github.com/0x000NULL/vicehook) (MIT) | Ethan Aldrich | Le chargement du mod dans le jeu. |
| PengVIn (GPL 3.0) | PengVIn | L’interface des mods natifs sous Linux, `sdk/pengvin_mod.h`. |

## Compiler

Rust suffit, sans autre dépendance.

```sh
cargo build --release
cargo test
```

| Système | Fichiers produits |
|---|---|
| Windows | `leonida_link.dll`, à renommer en `LeonidaLink.asi` |
| PengVIn | `libleonida_link.so`, `leonida-link-server` |

`tests/pengvin.sh` teste la version Linux, `tests/menu.rs` le menu dans le jeu. `src/server.rs` décrit les échanges entre la page et le mod.

---

<p align="center"><sub>Projet de fan sous licence GPL 3.0 ou ultérieure, non affilié à Rockstar Games ni à Take-Two Interactive.</sub></p>
