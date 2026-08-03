# Phase 0 — mesures

Ce fichier enregistre ce que la sonde a réellement mesuré, machine par machine.
Il n'enregistre pas d'hypothèse. Une ligne n'entre ici qu'après une exécution.

SPEC.md §16 définit la Phase 0 et §15.2 ses douze portes. L'annexe B liste les
points à confirmer. Tant qu'une porte n'a pas de chiffre en face, elle n'est pas
franchie.

---

## État des questions de l'annexe B

| # | Question | État | Réponse |
|---|---|---|---|
| 1 | type de tampon PipeWire négociable | **TRANCHÉE** | `MemFd`, lisible par le CPU. **GStreamer reste hors des dépendances.** |
| 3 | `SPA_META_Cursor` présent | **TRANCHÉE, NÉGATIVEMENT** | annoncé par le portail, jamais livré par Mutter. Démontré par témoin de contrôle. |
| 2, 4, 5, 6, 7, 8 | — | ouvertes | pas encore mesurées |

Portes de §15.2 franchies au niveau du portail :

| Porte | État | Preuve |
|---|---|---|
| pt 5, rien avant consentement | **franchie** | sans jeton enregistré, le dialogue du portail apparaît et doit être accepté. Deux exécutions, deux dialogues. |
| pt 4, captures sans nouvelle autorisation | **franchie au niveau du portail** | avec jeton, aucun dialogue, session restaurée silencieusement. Le décompte littéral des dix étapes relève de la Phase 1b. |
| pt 1, 2, 3 | franchies | source sélectionnée, flux reçu, 30 frames décodées |

---

## Exécution 1 — 2026-08-03, environnement de développement

À ignorer. `XDG_SESSION_TYPE` a rapporté `x11` puis `wayland` au cours de la même
séance, et le portail a fini par refuser `CreateSession`. Environnement non
fiable, aucune conclusion n'en est tirée.

---

## Exécution 2 — 2026-08-03, `pc-fixe`, session Wayland

**Environnement** : Ubuntu, GNOME, `XDG_SESSION_TYPE=wayland`, moniteur capturé
2560x1440 à la position logique (1920, 0), donc second écran d'une configuration
multi-moniteurs.

**Résultat brut**, deux lancements consécutifs, sorties identiques :

```
[1/3] Portail ScreenCast — jeton de restauration : présent, on tente la restauration
      CursorMode::Metadata accepté par le portail : OUI
      jeton de restauration reçu et enregistré
      flux : node id 111, taille Some((2560, 1440)), position Some((1920, 0))

[2/3] Flux PipeWire — observation de 30 frames au plus

[3/3] Verdict
      frames observées : 30
      format négocié : 2560x1440
      métadonnées sur la 1re frame : 1

      QUESTION 1 — type de tampon
      types vus : ["DataType::MemFd"]
      -> CHEMIN PRÉFÉRÉ DISPONIBLE

      QUESTION 2 — SPA_META_Cursor
      frames portant la métadonnée : 0 sur 30
```

### Question 1 : tranchée

**`MemFd`, sur une vraie session Wayland, en 2560x1440.** Les tampons sont
lisibles directement par le CPU. Le chemin préféré de SPEC.md §3.1 est
disponible :

- **GStreamer n'entre pas dans les dépendances.** Le repli documenté en §3.1
  point 2 n'a pas à être activé.
- `ashpd` plus `pipewire-rs` suffisent à consommer le flux.
- La liste de dépendances de §13.1 tient telle quelle.

C'était le premier point de la Phase 0 et celui qui changeait la liste des
dépendances. Il est réglé.

### Question 2 : mesure invalide, c'était un bug de la sonde

Le verdict « aucune métadonnée de curseur » n'était **pas** un refus de la
plateforme. La sonde ne demandait jamais la métadonnée.

PipeWire n'attache à un tampon que les métadonnées qu'un client a explicitement
réclamées, via des paramètres `SPA_PARAM_Meta` poussés avec `update_params` une
fois le format fixé. La première version de la sonde n'envoyait qu'un paramètre
`EnumFormat`. Le serveur n'avait donc aucune raison d'attacher `SPA_META_Cursor`,
et il ne signale pas l'omission.

Le compteur « métadonnées sur la 1re frame : 1 » le confirmait déjà, sans que
ce soit lisible : une métadonnée était bien livrée, vraisemblablement
`SPA_META_Header`, mais pas le curseur. La sonde nomme désormais les types
livrés, pour qu'un « 0 sur 30 » ne soit plus ambigu.

Ce que ça veut dire : **`cursor_mode = metadata` n'est ni confirmé ni infirmé.**
Le portail l'a accepté sans erreur, ce qui est de bon augure, mais le seul test
qui compte reste à faire.

### Ce qui n'a pas été testé

- **Le consentement.** Les deux lancements ont réutilisé un jeton de
  restauration, donc le dialogue du portail n'est apparu à aucun des deux, et
  §15.2 point 5 (« rien n'est capturé avant consentement ») n'est pas vérifié.
  À tester en supprimant `~/.local/state/tutoclic/probe-restore-token`.
- **Le pilote NVIDIA propriétaire.** Le résultat `MemFd` peut dépendre du pilote.
  Confirmer que la machine de référence tournait bien sur le pilote propriétaire
  au moment de la mesure.

---

## Exécution 3 — 2026-08-03, `pc-fixe`, sonde avec demande de métadonnées

Trois lancements. Les deux premiers après suppression du jeton, le troisième avec
le jeton en place.

```
      métadonnées sur la 1re frame : 2 ["Busy", "Header"]
      paramètres SPA_PARAM_Meta acceptés : OUI
      types vus : ["DataType::MemFd"]
      frames portant la métadonnée : 0 sur 30
```

**Consentement, confirmé par observation directe de l'utilisateur** : un dialogue
de partage d'écran est apparu aux deux premiers lancements, sans jeton, et pas au
troisième, avec jeton. Le mécanisme de §4.2 fonctionne comme spécifié.

**Le mécanisme de demande de métadonnées fonctionne** : `update_params` accepté, et
`Header`, que la sonde demandait, est bien apparu. `Busy` a été ajouté par le
serveur sans avoir été demandé.

**`Cursor` a été ignoré en silence.** Deux causes restent possibles, et la
différence entre les deux décide du produit :

1. le portail n'annonce pas le mode `Metadata`, et la sonde ne l'a jamais vérifié.
   Elle affichait « accepté par le portail : OUI » sur la seule base d'un
   `SelectSources` sans erreur, ce qui ne prouve que « pas rejeté » ;
2. la taille demandée pour `SPA_META_Cursor` était une `Choice::Range` alors que
   `Header`, honoré, utilisait une taille fixe. C'est la seule variable qui
   différait entre le paramètre honoré et le paramètre ignoré.

Un indice pousse vers la cause 2 : la spécification du portail précise que demander
un mode de curseur non annoncé **ferme la session**. Or la session n'a pas été
fermée et a livré 30 frames, trois fois de suite.

---

## Exécution 4 — 2026-08-03, `pc-fixe`, sonde interrogeant AvailableCursorModes

```
      modes de curseur ANNONCÉS par le portail : ["Hidden", "Embedded", "Metadata"]
      types de source annoncés : Monitor | Window | Virtual
      métadonnées sur la 1re frame : 2 ["Busy", "Header"]
      paramètres SPA_PARAM_Meta acceptés : OUI
      frames portant la métadonnée : 0 sur 30
```

**`Metadata` EST annoncé par le portail.** La cause « ce bureau ne l'implémente
pas » est écartée. La taille fixe au lieu de la plage n'a rien changé non plus :
la cause « paramètre mal formé » est écartée aussi.

Trois causes écartées à ce stade : métadonnée non demandée, mode non supporté,
taille mal formée.

**Mais le protocole de test était vicié, et c'est un défaut de la sonde.** Le
moniteur capturé est celui à la position logique (1920, 0), soit l'écran
secondaire. Le terminal d'où la sonde est lancée est sur l'écran principal.
Mutter n'a de position de curseur à rapporter que si le curseur se trouve **sur
la zone capturée**. Et la fenêtre d'observation valait 30 frames, soit environ une
seconde : la consigne « bouge la souris » était matériellement inapplicable.

Ce « 0 sur 30 » ne dit donc toujours rien de la plateforme.

---

## Exécution 5 — à faire, protocole corrigé

La fenêtre d'observation passe de 30 frames à **15 secondes**, et la sonde
affiche la géométrie exacte de la zone capturée avec une consigne explicite avant
de commencer à observer. Elle sort plus tôt dès que 5 frames portent la
métadonnée, donc une réponse positive est immédiate.

**Non exécuté** : l'environnement de développement ne fournit plus de portail
fonctionnel. Compile, passe clippy en `-D warnings`, jamais tourné.

```bash
git pull && cargo run -p tutoclic-probe
```

Puis, pendant les 15 secondes, **amener le pointeur sur la zone dont la sonde
affiche la géométrie**, et le bouger dessus. Si cette zone n'est pas l'écran où
se trouve le terminal, supprimer
`~/.local/state/tutoclic/probe-restore-token` et relancer pour choisir un autre
écran au dialogue du portail.

À lire dans la sortie :

- [ ] la liste des types de métadonnées contient-elle `Cursor` ;
- [ ] `frames portant la métadonnée` sur le total ;
- [ ] les positions première et dernière diffèrent-elles.

C'est la dernière cause instrumentale possible. Si le pointeur était bien sur la
zone capturée et que `Cursor` n'apparaît toujours pas, alors c'est une anomalie
en amont, et il faut basculer sur les replis.

### Si `Cursor` n'apparaît toujours pas

Alors c'est un vrai refus de la plateforme, et §0.3 de SPEC.md perd son
fondement. Le mode automatique produirait des étapes sans repère de clic. Il
faudra renégocier le périmètre avant d'écrire l'application, et les options
seraient : accepter des étapes sans repère de clic, déduire la position du
pointeur de la boîte englobante du changement de frame, ou remonter d'un cran
vers le helper libinput de §17 avec tout ce que ça coûte.

---

## Exécution 6 — 2026-08-03, `pc-fixe`, avec témoin de contrôle. CONCLUANTE.

```
      modes de curseur ANNONCÉS par le portail : ["Hidden", "Embedded", "Metadata"]
      flux : 1920x1080 à la position logique (0, 228)   <- écran du terminal
      frames observées : 1326
      métadonnées sur la 1re frame : 2 ["Busy", "VideoCrop"]
      demandées par la sonde : ["VideoCrop", "Cursor"], PAS "Header"
      -> OPÉRANT
      frames portant la métadonnée : 0 sur 1326
```

### Le raisonnement, cette fois complet

| Fait mesuré | Ce qu'il élimine |
|---|---|
| Le portail annonce `Metadata` dans `AvailableCursorModes` | « ce bureau n'implémente pas le mode » |
| `Header`, non demandé cette fois, a **disparu** des métadonnées reçues | « `Header` arrivait tout seul, donc la sonde ne prouvait rien » |
| `VideoCrop`, demandé, a **apparu** | « `update_params` n'a aucun effet » |
| Taille demandée en `Int` fixe comme `VideoCrop`, qui passe | « le paramètre `Cursor` est malformé » |
| 1326 frames sur l'écran où se trouve le terminal | « le pointeur n'était pas sur la zone capturée » |
| `Cursor` absent sur les 1326 frames | — |

Le témoin de contrôle est ce qui rend cette exécution concluante et les cinq
précédentes non concluantes. `VideoCrop` a été demandé et livré dans la même
liste de paramètres, par le même code, au même instant que `Cursor`. La seule
variable qui diffère entre le paramètre honoré et le paramètre ignoré est le type
de métadonnée.

### Conclusion

**`xdg-desktop-portal-gnome` annonce le mode `Metadata` et Mutter ne livre jamais
`SPA_META_Cursor`.** Sur cette version, sur cette machine, la position du curseur
n'est pas obtenable par ce chemin.

Aucune explication instrumentale ne subsiste. C'est une lacune en amont, et
§0.3 de SPEC.md perd la moitié de son fondement.

### Ce que la thèse de §0.3 perd, et ce qu'elle garde

Elle avait deux moitiés. Une seule tombe.

- **Le déclencheur survit intact.** La détection de changement de frame, qui
  décide QUAND capturer, ne dépend pas du curseur. C'était la moitié difficile,
  et elle repose sur des frames `MemFd` dont on a confirmé la disponibilité.
- **Le repère de clic tombe.** On ne sait plus OÙ placer le badge numéroté par
  le calcul.

Le mode automatique reste donc constructible. C'est la précision du repère qui
se dégrade, pas la capture automatique elle-même.

### Contournements, à trancher

1. **`cursor_mode = Embedded`.** Le curseur est composité dans l'image. La
   position n'est plus connue du programme, mais elle est visible du lecteur du
   tutoriel, ce qui est déjà ce que font la plupart des guides écrits à la main.
   Coût : changer une constante.
2. **Centre ou coin de la boîte de changement.** Le moteur de §4.3.3 la calcule
   déjà pour déclencher la capture. Un menu ou un dialogue s'ouvre vers le bas à
   droite du point cliqué, donc son coin haut-gauche approche le clic. Coût nul,
   la donnée existe.
3. **Les deux.** Curseur composité pour la vérité visuelle, boîte de changement
   pour placer automatiquement le badge, et l'utilisateur le déplace quand
   l'heuristique se trompe.
4. **Helper libinput de §17.** Parité complète, au prix du privilège, de
   l'impossibilité en Flatpak et d'une contradiction avec §2.2 et §2.3.

### À faire en amont

Signaler la lacune à Mutter, avec cette sonde comme cas de reproduction minimal :
le portail annonce `Metadata`, le mécanisme `SPA_PARAM_Meta` est démontré opérant
par un témoin, et `SPA_META_Cursor` n'est jamais attaché.
