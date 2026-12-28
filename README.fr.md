<p align="center">
  <a href="https://trackleonida.pages.dev"><img src="docs/banner.webp" alt="Leonida Link" width="100%"></a>
</p>

<h3 align="center">Joue. Ta progression suit.</h3>

<p align="center">
  Le mod qui relie GTA VI à <a href="https://trackleonida.pages.dev"><b>Leonida Tracker</b></a>.<br>
  Tes objets, tes missions et ta carte se mettent à jour tout seuls pendant que tu joues.
</p>

<p align="center">
  <img alt="Version 1.4.1" src="https://img.shields.io/badge/Version-1.4.1-ff5a9f?style=for-the-badge&labelColor=1d1338">
  <img alt="Windows ViceHook" src="https://img.shields.io/badge/Windows-ViceHook-ff7f6b?style=for-the-badge&labelColor=1d1338">
  <img alt="Linux PengVIn" src="https://img.shields.io/badge/Linux-PengVIn-ffb37c?style=for-the-badge&labelColor=1d1338">
  <a href="LICENSE"><img alt="Licence GPL 3.0" src="https://img.shields.io/badge/Licence-GPL_3.0-ffe7a6?style=for-the-badge&labelColor=1d1338"></a>
</p>

<p align="center"><a href="README.md">English</a> · <b>Français</b></p>

<p align="center">
  <a href="#installer">Installer</a> ·
  <a href="#dans-le-jeu">Dans le jeu</a> ·
  <a href="#confidentialité">Confidentialité</a> ·
  <a href="#dépannage">Dépannage</a> ·
  <a href="#crédits">Crédits</a>
</p>

<br>

<p align="center"><img src="docs/flow-fr.webp" alt="Tu joues, Leonida Link lit ta progression, ta page est à jour" width="100%"></p>

- **Les objets que tu ramasses** (cartes, montres, météorites, street art et autres) s’affichent en quelques secondes. Pas besoin de sauvegarder.
- **Tout le reste** (missions, cascades, paniers de basket, courses) s’affiche après la sauvegarde suivante du jeu, automatique ou manuelle. Le jeu sauvegarde tout seul environ chaque minute.

## Installer

<img align="right" width="380" src="docs/guide-fr.webp" alt="Le guide d’installation sur Leonida Tracker">

Le site te guide aussi pas à pas : clique sur **Connecter le jeu**, en haut de la page.

### Windows

1. Installe le dernier [ViceHook](https://github.com/0x000NULL/vicehook/releases/latest) (**0.35.0 ou plus récent**), même si ton lanceur ou ton portage en fournit un : c’est souvent une version plus ancienne. Remplace le `ViceHook.dll` du dossier `mods`.
2. Télécharge [leonida-link-vicehook-1.4.1.zip](https://trackleonida.pages.dev/mod/leonida-link-vicehook-1.4.1.zip).
3. Ferme le jeu et copie `LeonidaLink.asi` à côté de `ViceHook.dll`, dans le dossier `mods`.
4. Lance le jeu.

### Linux avec PengVIn

1. Télécharge [leonida-link-pengvin-1.4.1.zip](https://trackleonida.pages.dev/mod/leonida-link-pengvin-1.4.1.zip).
2. Ferme le jeu et décompresse le ZIP.
3. Dans le lanceur PengVIn, ouvre l’onglet **Mods** et clique sur **Open folder**. Copie le dossier `leonida-link` entier dans le dossier qui s’ouvre (par défaut `~/.local/share/PengVIn/mods`).
4. Dans l’onglet **Mods**, active Leonida Link, puis lance le jeu. S’il n’est pas dans la liste, change d’onglet puis reviens.

N’utilise pas **Add mod** : ce bouton n’accepte qu’un fichier `.so`, et le mod a besoin de tout son dossier.

Il faut une version de PengVIn compatible avec les mods ABI 1.4.

### Connecter le jeu

Jeu lancé, ouvre [Leonida Tracker](https://trackleonida.pages.dev) et clique sur **Connecter le jeu**. Si ton navigateur demande l’accès à ton appareil ou au réseau local, accepte. C’est à faire une seule fois.

<br clear="right">

## Dans le jeu

`F8` ouvre le menu, au clavier ou à la manette. Il est identique sous Windows et sous Linux.

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/map-fr.webp" alt="Onglet Repères : un interrupteur par catégorie, pour la carte du menu et pour la mini-carte" width="100%"><br><b>Repères</b><br>Choisis ce que montre chaque carte du jeu.</td>
    <td width="50%" valign="top"><img src="docs/details-fr.webp" alt="Détail des cascades : les contre-la-montre sont cachés, le reste est affiché" width="100%"><br><b>Détail</b><br>Va plus loin, objet par objet : les cascades sans les contre-la-montre, par exemple.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/ingame-fr.webp" alt="Onglet Notifications, avec une notification sous le menu" width="100%"><br><b>Notifications</b><br>Actives ou non, leur durée, leur position et leur taille.</td>
    <td width="50%" valign="top"><img src="docs/display-fr.webp" alt="Onglet Affichage : position, taille, fond et animations du menu" width="100%"><br><b>Affichage</b><br>Mets le menu où tu veux, à la taille que tu veux.</td>
  </tr>
</table>

L’onglet **Général** contient la langue, un lien vers Leonida Tracker et une réinitialisation.

### Les repères sur les cartes

Les cartes du jeu peuvent montrer ce qu’il te reste à trouver ou à faire : cartes, magazines, trésors, météorites, cascades, labos et plus. Ni missions, ni rencontres aléatoires.

- **Carte du menu** : tous les lieux restants, partout en Leonida.
- **Mini-carte** : seulement les lieux les plus proches de toi, jusqu’à 250, avec une distance maximale si tu veux.

Les repères sont désactivés au départ. La liste vient de Leonida Tracker : connecte la page une fois. Un repère disparaît quand la page affiche l’objet comme trouvé.

Sous Windows, les repères demandent ViceHook 0.35.0 ou plus récent. Avec une version plus ancienne, ils peuvent perdre leurs couleurs, faire saccader le jeu ou ne pas marcher du tout.

### Les notifications

Quand Leonida Tracker affiche un nouvel objet, une notification te le dit dans le jeu. Elle arrive quelques secondes après le ramassage, si la page est ouverte et connectée.

### Déplacer le menu ou les notifications

Sur une ligne **Position**, les flèches gauche et droite passent d’un coin à l’autre. Appuie sur Entrée pour le déplacer où tu veux avec les flèches, puis encore sur Entrée pour le garder là.

### Changer la touche du menu

- **Windows** : modifie la ligne `menu_key` de `leonida-link.ini`, à côté du mod, puis relance le jeu.
- **Linux** : va dans les paramètres du jeu, **PengVIn** puis **Mods**. Les notifications s’y coupent aussi.

## Confidentialité

| Garantie | En pratique |
|---|---|
| **Lecture seule** | Le mod ne modifie jamais ta sauvegarde. Il n’écrit que ses propres fichiers : `leonida-link.ini` (réglages), `leonida-places.txt` (ce qu’il reste à trouver) et `leonida-watch.txt` (les objets à suivre). Quand une page est connectée, il demande au jeu quels objets tu as trouvés. Il ne change quelque chose dans le jeu que pour les repères sur les cartes, et seulement quand tu les actives. |
| **Sur ton ordinateur** | Il écoute sur `127.0.0.1`, port `47621`. Aucun autre appareil ne peut le joindre. |
| **Un seul site** | Il ne donne la sauvegarde qu’à Leonida Tracker. Les autres sites sont refusés. |
| **Code ouvert** | Chaque téléchargement contient le code source complet. |

## Dépannage

<details>
<summary><b>Aucun repère sur les cartes</b></summary>
<br>

Ouvre Leonida Tracker pendant que le jeu tourne, pour que le mod reçoive la liste. Vérifie ensuite dans le menu `F8` que la carte que tu regardes est activée, ainsi que **Afficher les repères**.

Les repères de la mini-carte disparaissent un instant quand tu appuies sur Échap ou `M` : le mod les retire pour qu’ils n’apparaissent pas sur la carte du menu.

</details>

<details>
<summary><b>Le jeu ne répond pas</b></summary>
<br>

Cherche cette ligne dans le journal, qui est dans le dossier des mods : `ViceHook.log` sous Windows, `.pengvin/logs/leonida-link.log` sous PengVIn (le dossier `.pengvin` est caché).

```text
Leonida Link 1.4.1: ready on 127.0.0.1:47621
```

- **La ligne manque** : le mod n’est pas dans le bon dossier, ou n’est pas activé dans PengVIn.
- **La ligne est là** : un bloqueur de publicités, Brave ou une permission refusée bloque la connexion. Safari ne la permet pas.
- **Zen ou Firefox** : le navigateur attend ta réponse près de la barre d’adresse. Coche l’option pour retenir ton choix, puis accepte.

</details>

<details>
<summary><b>Pas de menu dans le jeu</b></summary>
<br>

- **Windows** : vérifie que `LeonidaLink.asi` est dans le dossier `mods` de la version que tu lances : après une mise à jour du portage, il peut manquer. La première ligne de `ViceHook.log` donne ta version de ViceHook : il faut la 0.35.0 ou plus récente. Si un autre mod utilise `F8`, choisis une autre touche dans `leonida-link.ini`.
- **Linux** : le menu demande Leonida Link 1.3.0 ou plus récent. Si un autre mod utilise `F8`, choisis une autre touche dans les paramètres du jeu, **PengVIn** puis **Mods**.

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
| [Leonida-Map-Tracker](https://github.com/dimouch-design/Leonida-Map-Tracker) (MIT) | Dimouch-Mod | Le modèle d’un mod qui marche avec ViceHook et PengVIn, le style des repères sur la carte du jeu, et la façon de demander au jeu quels objets sont trouvés. |
| [hidden-map-blips](https://github.com/wuruoye/GTA6-Mods) (MIT) | wuruoye | Le réglage qui garde les repères visibles quand la carte est dézoomée. |
| [XEL](https://github.com/xel-framework/xel) (LGPL 3.0) | xel-framework | La liste des icônes de carte du jeu, pour choisir celles qui correspondent au site. |
| [VISE](https://github.com/letilav0/VISE) (MIT) | letilav0 | L’endroit où le jeu compte ses repères, pour toujours laisser de la place aux siens. |
| [LootGoblin Tracker](https://github.com/Matotoru/LootGoblinTracker) | Matotoru | L’idée d’un tracker qui suit la sauvegarde en jeu. Aucun code repris. |
| [ViceHook](https://github.com/0x000NULL/vicehook) (MIT) | Ethan Aldrich | Le chargement du mod dans le jeu, et la façon de placer les repères, reprise sous Linux. |
| PengVIn (GPL 3.0) | PengVIn | L’interface des mods natifs sous Linux, `sdk/pengvin_mod.h`. |
| [Archivo](https://github.com/Omnibus-Type/Archivo) (OFL 1.1) | Omnibus-Type | Les lettres du menu sous Linux. Sa licence est dans `assets/ARCHIVO-LICENSE.txt`. |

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
