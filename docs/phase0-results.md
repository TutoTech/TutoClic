# Phase 0 — mesures

Ce fichier enregistre ce que la sonde a réellement mesuré, machine par machine.
Il n'enregistre pas d'hypothèse. Une ligne n'entre ici qu'après une exécution.

SPEC.md §16 définit la Phase 0 et §15.2 ses douze portes. L'annexe B liste les
points à confirmer. Tant qu'une porte n'a pas de chiffre en face, elle n'est pas
franchie.

---

## Exécution 1 — 2026-08-03, session X11, non concluante pour la Phase 0

**Environnement**

| | |
|---|---|
| `XDG_SESSION_TYPE` | `x11` |
| Portails présents | `gnome.portal`, `gtk.portal`, `gnome-keyring.portal` |
| GTK4 | 4.14.5 |
| libadwaita | 1.5.0 |
| libpipewire | 1.0.5 |
| Rust | 1.97.1 |

**Résultat brut**

```
[1/3] Portail ScreenCast — jeton de restauration : absent, premier passage
      CursorMode::Metadata accepté par le portail : OUI
      jeton de restauration reçu et enregistré
      flux : node id 98, taille Some((1920, 1080)), position Some((0, 98))

[2/3] Flux PipeWire — observation de 30 frames au plus

[3/3] Verdict
      frames observées : 30
      format négocié : 1920x1080
      métadonnées sur la 1re frame : 1

      QUESTION 1 — type de tampon
      types vus : ["DataType::MemFd"]
      -> CHEMIN PRÉFÉRÉ DISPONIBLE

      QUESTION 2 — SPA_META_Cursor
      frames portant la métadonnée : 0 sur 30
      -> AUCUNE MÉTADONNÉE DE CURSEUR
```

**Ce que ça établit**

La chaîne complète fonctionne de bout en bout : portail joignable, session
créée, `CursorMode::Metadata` accepté sans erreur, jeton de restauration
délivré, flux PipeWire connecté au node du portail, format négocié, et
30 frames livrées et inspectées. Le code de la sonde est donc juste, et
`ashpd` plus `pipewire-rs` suffisent à parler au portail sans GStreamer.

**Ce que ça n'établit pas, et c'est l'essentiel**

Cette exécution a eu lieu sur une **session X11**, alors que la plateforme de
référence est Wayland (SPEC.md §1.3). Aucune des deux questions de l'annexe B
n'est donc tranchée :

- **Tampon `MemFd`** : encourageant, mais le backend X11 du portail passe par un
  chemin différent de celui de Mutter en Wayland. Sur une vraie session Wayland
  avec pilote NVIDIA propriétaire, le DMA-BUF est le résultat le plus probable.
  Annexe B point 1 **reste ouvert**.
- **`SPA_META_Cursor` absent sur les 30 frames** alors que le portail a accepté
  `CursorMode::Metadata` : c'est exactement le scénario que l'annexe B point 3
  redoutait, mais le mesurer sur X11 ne conclut rien pour Wayland. Le compteur
  de métadonnées valait 1 sur la première frame, donc une métadonnée est bien
  livrée, vraisemblablement `SPA_META_Header`. Annexe B point 3 **reste ouvert**.
- Aucun dialogue de consentement n'est apparu. Cet environnement approuve donc
  automatiquement, ce qui veut dire que le critère de consentement de
  §15.2 point 5 **n'a pas été testé**.
- `position` vaut `Some((0, 98))`, avec une ordonnée égale au numéro de node.
  À revérifier sur Wayland avant d'en tirer quoi que ce soit.

**Verdict** : la sonde est validée, la Phase 0 ne l'est pas.

---

## Exécution 2 — à faire sur Ubuntu 24.04 GNOME Wayland

C'est celle qui compte. Sur la machine de référence, en session Wayland :

```bash
cargo run -p tutoclic-probe
```

Bouger la souris pendant l'exécution, pour que la position du curseur change
et que l'on distingue « métadonnée présente mais figée » de « métadonnée
présente et vivante ».

Puis relancer une seconde fois sans rien changer : le dialogue de consentement
ne doit plus apparaître, ce qui vérifie §15.2 point 4.

À reporter ici, puis dans l'annexe B de SPEC.md :

- [ ] type de tampon négocié sur Wayland (annexe B pt 1) ;
- [ ] `SPA_META_Cursor` présent, et sur combien de frames (annexe B pt 3) ;
- [ ] la position suit-elle réellement le pointeur ;
- [ ] le second lancement se passe-t-il sans dialogue ;
- [ ] comportement avec le pilote NVIDIA propriétaire.
