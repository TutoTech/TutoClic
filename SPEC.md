# Cahier des charges — TutoClic

**Version 2.0 (finale) — 3 août 2026**
Remplace : `Cahier_des_charges_TutoSnap_v1.md`
Dépôt : `github.com/TutoTech/TutoClic`
Licence du document : CC BY-SA 4.0

---

## 0. Notes de révision : ce qui change par rapport à la v1, et pourquoi

Cette section existe pour une raison : la v1 contenait trois paris techniques qui ne
tiennent pas sur la plateforme cible. Ils ont été vérifiés, pas supposés. Un développeur
qui reprend la v1 sans lire cette section perdra deux à trois semaines sur des API qui
ne délivrent rien.

### 0.1 Corrections bloquantes

| Point v1 | Réalité vérifiée | Décision v2 |
|---|---|---|
| §3.2, §4.3 : extension GNOME Shell notifiant les clics gauche/droit/central | Les événements branchés sur `global.stage` ne se déclenchent que pour l'UI de GNOME Shell, jamais pour les fenêtres clientes. La piste AT-SPI est fermée aussi : les événements souris ne sont pas livrés sous Wayland faute de *device controller* exposé par Mutter, ce qui est précisément pourquoi le « mouse review » d'Orca est cassé sous Wayland. | **L'extension GNOME Shell sort du périmètre.** Remplacée par le moteur curseur + différence de frames (§4). |
| §4.3, §3.3 : « raccourci global si disponible » | Le portail `org.freedesktop.portal.GlobalShortcuts` n'est **pas implémenté sur GNOME**. KDE et Hyprland l'ont, GNOME non. | Raccourci global via un `custom-keybinding` GSettings, écrit uniquement sur action explicite de l'utilisateur et retirable en un clic (§4.3.2). |
| §3.1 : Tauri 2 + Svelte + ProseMirror | WebKitGTK + pilote NVIDIA propriétaire donne une fenêtre blanche au lancement ; le contournement documenté par Tauri lui-même est `WEBKIT_DISABLE_DMABUF_RENDERER=1`, au prix du chemin de rendu rapide. La machine de référence du projet a une GTX 1060. | **GTK4 + libadwaita + Rust.** ProseMirror tombe, remplacé par CommonMark (§6). |
| §9.3 : Typst « sous réserve de validation de licence » | Typst est sous Apache-2.0, que la FSF liste comme compatible GPLv3. Le risque réel n'est pas la licence, c'est la volatilité de l'API d'intégration. | Typst retenu, version épinglée, `World` minimal maison (§9.3). |
| §11.1 : WCAG 2.2 AA pour l'interface | WCAG s'applique au contenu web. Une app GTK4 se mesure au GNOME HIG et à la conformité AT-SPI, testée avec Orca. | WCAG 2.2 AA reste la cible **de l'export HTML**, qui est du vrai contenu web. L'interface visée le HIG + Orca (§11). |

### 0.2 Pistes évaluées et écartées, avec la raison

- **Portail `InputCapture`** (implémenté dans `xdg-desktop-portal-gnome`) : son seul
  déclencheur défini est le franchissement d'une barrière de pointeur, et il **saisit**
  l'entrée au lieu de l'observer. Le bureau cesse de la recevoir. Inutilisable pour de
  l'observation passive pendant que l'utilisateur travaille.
- **Lecture directe de libinput par un helper privilégié** (motif `showmethekey`) :
  fonctionne, mais crée par construction un canal capable de lire toutes les entrées,
  impossible à distribuer en Flatpak, et à l'opposé de la promesse produit. Documenté
  en §17 comme extension V2 explicitement optionnelle, jamais activée par défaut.
- **Appartenance au groupe `input`** : équivaut à donner à toute application lancée par
  l'utilisateur la capacité de lire le clavier. Refusé.

### 0.3 L'ouverture qui rend le produit possible

L'instant de l'appui bouton n'est pas ce qu'on veut pour un tutoriel : on veut la frame où
l'interface **a répondu**. La détection de changement de frame, calculable gratuitement sur
un flux déjà reçu, est donc un meilleur signal que le clic lui-même, et elle résout au
passage tout le problème de délai post-clic que la v1 traitait en §4.4 par des
temporisations empiriques.

**Différence de frames = capture automatique réelle, sans extension, sans helper
privilégié, sans keylogger.** C'est la contrainte Wayland retournée en avantage de
conception, et c'est le cœur technique de TutoClic.

#### La moitié de cette thèse qui est tombée à la mesure

La rédaction initiale ajoutait une seconde moitié : `cursor_mode = metadata` du portail
ScreenCast devait livrer la position exacte du pointeur pour chaque frame, en métadonnée
PipeWire `SPA_META_Cursor`, sans privilège.

**Mesuré le 2026-08-03 sur la machine de référence : ça ne fonctionne pas.**
`xdg-desktop-portal-gnome` annonce bien le mode `Metadata` dans `AvailableCursorModes`, et
Mutter n'attache jamais `SPA_META_Cursor`. Démontré par témoin de contrôle : dans la même
liste de paramètres, au même instant, `VideoCrop` demandé est livré et `Cursor` demandé ne
l'est pas. 1326 frames observées, pointeur sur la zone capturée. Détail complet dans
`docs/phase0-results.md`, exécution 6.

Ce que cela change, et ce que cela ne change pas :

- **le déclencheur survit intact.** Décider QUAND capturer ne dépend pas du curseur, et
  repose sur des tampons `MemFd` dont la disponibilité est confirmée. C'était la moitié
  difficile ;
- **le repère de clic n'est plus calculable exactement.** Décider OÙ poser le badge
  numéroté passe désormais par l'heuristique de §4.3.3 point 6.

Le mode automatique reste donc constructible. C'est la précision du repère qui se dégrade,
pas la capture automatique. La sonde continue de tester `Metadata` à chaque exécution, pour
qu'une version future de GNOME qui corrigerait la lacune soit détectée sans rien changer au
code.

### 0.4 Corrections issues de la revue d'architecture

Un premier jet de cette v2 a été relu en revue d'ingénierie. Treize trouvailles, dont
quatre étaient des contradictions internes plutôt que des oublis, ce qui est le mode
d'échec normal d'un document écrit d'un seul jet. Les corrections sont intégrées ; ce
tableau existe pour qu'elles soient traçables.

| Trouvaille | Problème | Section corrigée |
|---|---|---|
| Fenêtre flottante « toujours au-dessus » | Impossible sur GNOME Wayland : `set_keep_above` retiré en GTK4, aucun protocole standard, layer-shell non pris en charge par GNOME. Le premier jet en faisait le chemin principal. | §3.3 réécrit, raccourci clavier primaire |
| Mode confidentiel vs index de recherche | Ne pas écrire l'image ne suffit pas : le texte OCR partait dans l'index FTS5, donc sur le disque. | §7.3 |
| Coordonnées après recapture | Le premier jet affirmait que les annotations « restent valides ». Faux dès que le rapport d'image change. | §5.2, §5.3 |
| Frontière CLI / D-Bus / verrou | `tutoclic capture` doit parler à une instance vivante, `tutoclic export` doit tourner en CI sans bureau. La même commande était les deux. | §3.4 ajouté, §9.5 réécrit |
| Markdown dans un champ JSON | §6 promettait un format « diffable » que l'encodage JSON annulait. | §6, §8.1, §8.2, §5.1 |
| Flux mort en pleine session | Aucune politique sur les étapes déjà capturées. | §4.3.3 |
| Conversion de coordonnées décrite deux fois | Quatre repères, un seul module autorisé à convertir. | §4.5, §5.2 |
| Dégradation explicite non outillée | Un principe sans type d'erreur est un vœu. | §2.5 |
| Capacités sondées sans consommateur | Cinq des neuf servent des fonctions de Phase 2. | §3.2 |
| « Reconstructible » sans commande | Propriété non vérifiable sans point d'entrée. | §8.1, §9.5 |
| Six seuils sans corpus | Calibrer sans jeu de référence n'est pas mesurable. | §15.5, Phase 0 |
| Recherche plein texte sans mécanisme | FTS5 est intégré à SQLite. | §3.1 |
| `derived/` sans clé de cache | Un export après édition réaplatissait 200 images. | §8.1 |

La Phase 1 a par ailleurs été découpée en 1a et 1b (§16). Rien n'a été retiré du
périmètre : un point de contrôle a été ajouté au milieu.

### 0.5 Ce que la v1 avait juste, conservé sans modification

Le local-first sans télémétrie, le modèle d'annotation non destructif à coordonnées
normalisées, le manifeste JSON versionné à écritures atomiques et assets adressés par
empreinte, le durcissement de l'import d'archive, le principe de dégradation
fonctionnelle explicite (§2.4, devenu load-bearing), la détection de capacités plutôt
qu'une liste de versions, la copie assainie, la détection de données sensibles présentée
comme suggestion seulement, et le refus du keylogging.

---

## 1. Présentation

### 1.1 Nom et identifiants

**TutoClic.** Un seul nom pour tout. Ce tableau est normatif : chaque identifiant y est
figé, parce qu'un renommage ultérieur impose une migration du format de fichier chez les
utilisateurs.

| Élément | Valeur |
|---|---|
| Nom produit | TutoClic |
| Application ID (Flatpak, `.desktop`, GSettings) | `org.tutotech.TutoClic` |
| Nom de bus D-Bus | `org.tutotech.TutoClic` |
| Chemin d'objet D-Bus | `/org/tutotech/TutoClic` |
| Binaire | `tutoclic` |
| Répertoire de projet | `<Titre>.tutoclic-project/` |
| Archive portable | `<Titre>.tutoclic` |
| Type MIME | `application/vnd.tutotech.tutoclic+zip` |
| Paquet Debian | `tutoclic` |
| ID Flathub | `org.tutotech.TutoClic` |
| `format` du manifeste | `org.tutotech.tutoclic.project` |
| Dépôt | `github.com/TutoTech/TutoClic` |

Le nom « Snap » a été écarté : c'est le nom du format de paquet de Canonical sur la
plateforme cible exacte, ce qui garantissait une confusion permanente en support et en
recherche web.

### 1.2 Objet

TutoClic est une application de bureau libre qui transforme une manipulation réelle en
document pas-à-pas illustré. L'utilisateur démarre une session, effectue sa procédure,
et TutoClic produit une suite d'étapes numérotées, annotées et exportables.

Cas d'usage visés :

- tutoriels et modes opératoires ;
- procédures internes et documentation de support ;
- guides illustrés et supports pédagogiques ;
- captures de reproduction de bug destinées à un ticket.

### 1.3 Plateformes cibles

**Référence, testée et garantie :**

- Ubuntu Desktop 24.04 LTS, GNOME 46, session Wayland ;
- Ubuntu Desktop 26.04 LTS, GNOME 48 ou ultérieur, session Wayland.

**Supportées sans garantie équivalente :**

- autres distributions à bureau GNOME récent ;
- autres bureaux implémentant correctement `xdg-desktop-portal` (KDE Plasma, Sway via
  `xdg-desktop-portal-wlr`) ;
- session GNOME sur X11, uniquement en mode dégradé.

Wayland est la plateforme de référence. X11 ne dicte aucune décision d'architecture, et
aucune fonctionnalité n'est conçue d'abord pour X11 puis portée.

#### Ce que « mode dégradé sur X11 » signifie exactement

La v1 mentionnait X11 sans dire ce qui change. Sur une session GNOME X11 :

- la capture passe par le même chemin portail plus PipeWire, `xdg-desktop-portal-gnome`
  servant les deux sessions ; le mode automatique fonctionne donc identiquement ;
- `SPA_META_Cursor` doit être vérifié séparément sur X11 (voir annexe B) ; si absent,
  le mode automatique fonctionne sans repère de clic ;
- les coordonnées d'écran sont en pixels physiques, sans échelle fractionnaire par
  moniteur : la conversion de §4.5 est plus simple, jamais plus complexe ;
- aucune fonctionnalité X11 spécifique n'est ajoutée. En particulier, TutoClic n'utilise
  jamais `XRecord`, `XTest` ni la capture directe du root window, même quand ils sont
  disponibles et plus simples. Une base de code qui a deux moteurs de capture en a un
  qui n'est pas testé.

#### Emplacements de données

| Contenu | Chemin |
|---|---|
| Préférences | `$XDG_CONFIG_HOME/tutoclic/` et GSettings sous `/org/tutotech/TutoClic/` |
| Projets, dossier par défaut | `$XDG_DOCUMENTS_DIR/TutoClic/` |
| Caches applicatifs, modèles OCR téléchargés par l'utilisateur | `$XDG_CACHE_HOME/tutoclic/` |
| Journaux | `$XDG_STATE_HOME/tutoclic/logs/`, rotation à 5 Mo, 3 générations |
| Jetons de session et clés API | Secret Service uniquement, jamais sur disque en clair |

### 1.4 Licence et conformité

- Application : **GPL-3.0-or-later**.
- Documentation : CC BY-SA 4.0.
- Chaque dépendance doit être libre et compatible GPL-3.0-or-later.
- Un SBOM au format CycloneDX est généré à chaque release et publié avec l'artefact.
- La CI échoue si une dépendance introduit une licence non listée dans
  `deny.toml` (via `cargo-deny`).

Licences des dépendances majeures, vérifiées : GTK4 et libadwaita LGPL-2.1+, `ashpd` MIT,
`pipewire-rs` MIT, Typst Apache-2.0 (compatible GPLv3 selon la FSF), Tesseract Apache-2.0,
`pulldown-cmark` MIT.

---

## 2. Principes fondamentaux

Ces principes sont des contraintes de conception, pas des arguments de communication.
Une fonctionnalité qui en viole un est refusée, même si elle est utile.

### 2.1 Local-first

Toutes les fonctions principales fonctionnent sans compte, sans serveur et sans
connexion Internet : capture, édition, annotation, sauvegarde, OCR, recherche, export,
et l'intégralité des fonctions IA quand un moteur local est présent.

### 2.2 Aucun privilège élevé

**TutoClic ne demande jamais de privilège root, ne s'installe jamais setuid, et
n'exige jamais l'appartenance de l'utilisateur au groupe `input` ou `video`.**

Ce point est ce qui distingue TutoClic de la plupart des outils de capture sous Linux,
et c'est ce qui rend le Flatpak possible. Toute fonctionnalité qui exigerait un
privilège est soit abandonnée, soit isolée dans un composant séparé, opt-in, hors du
paquet principal (voir §17).

### 2.3 Vie privée par défaut

Par défaut, et sans réglage à faire :

- aucune télémétrie, aucun ping de version, aucun rapport d'erreur distant ;
- aucune capture envoyée à un service externe ;
- aucune frappe clavier lue, jamais, par aucun chemin de code ;
- les titres de fenêtres et noms de fichiers ne sont pas enregistrés (option, désactivée
  par défaut) ;
- aucune donnée dans les journaux au-delà de ce que §12.2 autorise.

### 2.4 Consentement par les portails

TutoClic passe exclusivement par les interfaces prévues : `xdg-desktop-portal`,
PipeWire, GSettings avec confirmation explicite. Aucune tentative de contournement du
modèle de sécurité Wayland, y compris quand un contournement est techniquement possible.

### 2.5 Dégradation fonctionnelle explicite

Toute capacité absente est affichée, nommée, et accompagnée d'une action. Aucun échec
silencieux, aucun bouton grisé sans explication.

Exemples de messages exigés :

> « Le mode automatique est indisponible : le portail de partage d'écran a refusé la
> session. Utilise le bouton Capturer ou le raccourci clavier. [Réessayer] »

> « Les métadonnées de curseur ne sont pas fournies par ce bureau. Le mode automatique
> capturera les changements d'écran mais ne pourra pas placer le repère de clic.
> [En savoir plus] »

Un écran **Diagnostic** (§12.4) liste chaque capacité détectée avec son état et la
raison, pour que l'utilisateur puisse comprendre et rapporter un problème sans lire
un journal.

#### Ce principe est outillé, pas seulement affiché

Un principe qui dépend de la discipline du développeur au moment d'écrire chaque message
n'est pas un principe, c'est un vœu. Contrainte de code correspondante :

- chaque frontière de module expose **une énumération d'erreurs** (`thiserror`), jamais
  un type d'erreur opaque en chaîne de caractères ;
- chaque variante porte son message utilisateur et une **action proposée** typée
  (`Retry`, `OpenSettings`, `OpenHelp(url)`, `InstallPackage(nom)`, `None`) ;
- la couche interface lit l'action et construit le bouton. Elle ne devine jamais l'action
  en inspectant le texte du message.

Sans ça, le `[Réessayer]` des exemples ci-dessus ne peut pas être décidé par le code, et
§2.5 devient une intention.

---

## 3. Architecture technique

### 3.1 Pile retenue

#### Application

| Couche | Choix | Version minimale |
|---|---|---|
| Langage | Rust stable, édition 2021 | 1.86 (mesuré, voir note) |
| Interface | GTK 4 via `gtk4-rs` | GTK 4.14 |
| Widgets et style | libadwaita via `libadwaita-rs` | 1.5 |
| Description d'UI | Blueprint (`.blp`) compilé par `blueprint-compiler`, ou `.ui` XML | — |
| Boucle principale | GLib main loop, `async` via `glib::spawn_future_local` | — |
| Build | Meson pour l'intégration GNOME, Cargo pour Rust | Meson 1.0 |

**Note sur le MSRV.** La version 1.86 est mesurée, pas souhaitée. Le plancher est
fixé par l'arbre de dépendances et non par le code de TutoClic : `ashpd` tire
`zbus`, puis `url`, `idna` et la famille `icu_*`, qui exige rustc 1.86. Le code de
`tutoclic-coords` compile dès 1.80. Un job de CI construit et teste le workspace
à la version exacte annoncée ici, parce qu'un job sur `stable` laisserait passer
l'usage d'une API stabilisée plus tard et rendrait cette ligne fausse sans que
personne ne le voie.

Le patron d'architecture est **composants avec état explicite** : `relm4` est autorisé
mais non imposé. La décision finale est prise à la fin de la Phase 0 sur la base du PoC,
et documentée dans un ADR.

Justification du choix GTK4 plutôt que Tauri :

1. Aucun WebKitGTK, donc aucune exposition au bug de rendu DMA-BUF sur pilote NVIDIA
   propriétaire que Tauri documente lui-même.
2. Accessibilité native : GTK expose directement AT-SPI, testable avec Orca sans
   couche intermédiaire.
3. Les frames de capture restent dans le processus qui les traite, sans traversée de
   frontière IPC vers une webview.
4. Aspect natif GNOME, thème clair/sombre et adaptation automatiques via libadwaita.
5. La chaîne portail + PipeWire + GTK4 + Rust est prouvée par
   [Kooha](https://github.com/SeaDve/Kooha), enregistreur d'écran GNOME sous GPL-3.0,
   dont le code est lisible et réutilisable en tant que référence.

#### Intégration Linux

| Fonction | Bibliothèque | Notes |
|---|---|---|
| Portails XDG | `ashpd` | ScreenCast, Screenshot, FileChooser, Settings |
| Flux vidéo | `pipewire-rs` | consommation directe, sans GStreamer |
| D-Bus | `zbus` | service propre + interrogation de `org.gnome.Shell.Introspect` |
| Secrets | `oo7` ou `libsecret` via GI | jetons de session et clés API |
| Images | `image` + `fast_image_resize` | miniatures, redimensionnement, hachage perceptuel |
| Rendu d'annotations | GTK Snapshot / Cairo | pas de moteur externe |

#### Consommation du flux : la vraie question de faisabilité

TutoClic n'encode pas de vidéo. Il consomme des frames brutes et n'en retient qu'une à la
fois. La tentation est donc d'écarter GStreamer et de consommer `pipewire-rs` directement.

Le point dur est le type de tampon négocié. PipeWire peut livrer les frames en
`SPA_DATA_MemFd` ou `MemPtr`, lisibles directement par le CPU, ou en `SPA_DATA_DmaBuf`,
qui vit sur le GPU et demande un import EGL ou GL pour être lu. Kooha passe par
`pipewiresrc` de GStreamer précisément parce que GStreamer gère cette négociation.

Décision, à confirmer en Phase 0 :

1. **Chemin préféré** : négocier explicitement des tampons CPU (`MemFd` ou `MemPtr`) avec
   `pipewire-rs`. Mutter sait produire ce format. Aucune dépendance GStreamer, aucun
   import EGL, code de lecture trivial.
2. **Repli si seul le DMA-BUF est offert** : `pipewiresrc` plus `videoconvert` plus
   `appsink` de GStreamer, en acceptant la chaîne de plugins. C'est le chemin prouvé.
3. **Non retenu** : écrire un import EGL maison. Trop de code sensible au pilote pour le
   gain, et c'est exactement le genre de chemin qui casse sur NVIDIA propriétaire.

Ce point est un critère de sortie de Phase 0 (§15.2) et non une hypothèse. GStreamer
redevient de toute façon nécessaire si l'export vidéo entre au périmètre (hors V1, §18).

#### Édition et persistance

| Besoin | Choix |
|---|---|
| Contenu textuel d'étape | CommonMark, **un fichier `.md` par étape** (§6, §8.1) |
| Parsing Markdown | `pulldown-cmark` |
| Édition | `GtkSourceView` 5 avec barre d'outils de formatage |
| Annotations | modèle vectoriel sérialisé en JSON (§7.2) |
| Manifeste | JSON versionné, schéma JSON publié (§8.2) |
| Index de recherche | SQLite via `rusqlite`, **table virtuelle FTS5**, entièrement reconstructible |
| Assets | fichiers adressés par SHA-256 |

La recherche plein texte utilise **FTS5**, la table virtuelle de recherche intégrée à
SQLite. Ce point est normatif parce que l'alternative par défaut, un balayage `LIKE` sur
les colonnes de texte OCR, se dégrade linéairement et sera écrite par quiconque ne trouve
pas la consigne ici.

### 3.2 Détection de capacités

Aucun test de numéro de version. TutoClic sonde les capacités au démarrage et à chaque
ouverture de session, met le résultat en cache pour la session, et l'expose dans
l'écran Diagnostic.

| Capacité | Test | Si absente |
|---|---|---|
| `portal.screencast` | présence de l'interface, `version` ≥ 4 | mode automatique et session persistante indisponibles ; repli sur le portail Screenshot |
| `portal.screencast.persist` | `PersistMode::ExplicitlyRevoked` accepté et `restore_token` retourné | reconsentement à chaque session, message explicite |
| `portal.screencast.cursor_metadata` | `cursor_mode` accepte la valeur `metadata` | mode automatique sans repère de clic |
| `portal.screenshot` | présence de l'interface | capture ponctuelle indisponible |
| `shell.introspect` | `org.gnome.Shell.Introspect.GetWindows` répond | métadonnées d'application et de fenêtre absentes, ce qui est sans conséquence : elles sont désactivées par défaut |
| `atspi.query` | bus a11y joignable, `Atspi` interrogeable au point | pas de contexte accessible pour l'aide à la rédaction |
| `gsettings.custom_keybinding` | schéma `org.gnome.settings-daemon.plugins.media-keys` accessible | raccourci global non proposé |
| `ocr.tesseract` | binaire ou bibliothèque présente, langues installées | OCR indisponible |
| `ai.local` | endpoint local répond | fonctions IA masquées, pas grisées |

**Phasage du sondage.** Cette table est la cible finale, pas le périmètre de la première
tranche. Sonder une capacité sans consommateur produit du code mort qu'il faut quand même
tester. La Phase 1a ne sonde que `gsettings.custom_keybinding` ; la Phase 1b ajoute les
quatre capacités de portail ; la Phase 2 ajoute `atspi.query`, `shell.introspect`,
`ocr.tesseract` et `ai.local`. L'écran Diagnostic grandit avec les fonctionnalités.

**À valider en Phase 0 :** la disponibilité de `org.gnome.Shell.Introspect` pour une
application non sandboxée puis sous Flatpak n'a pas été vérifiée pour ce document. Elle
est traitée comme une capacité optionnelle et son absence ne dégrade aucune
fonctionnalité principale.

### 3.3 Contrôles de session : le raccourci clavier est le chemin principal

GNOME n'affiche pas les icônes de zone de notification héritées, et **aucune application
ne peut se maintenir au-dessus des autres sur GNOME Wayland**. `gtk_window_set_keep_above`
a été retiré en GTK4, il n'existe aucun protocole Wayland standard pour ça, et
`gtk4-layer-shell`, la seule alternative, ne fonctionne pas sur GNOME Wayland (annexe A).

Une fenêtre flottante ne peut donc pas être le chemin principal : elle passe derrière
précisément quand tu documentes une application en plein écran, soit le cas normal. Ordre
de priorité corrigé :

1. **Raccourci clavier global** (§4.3.2). Chemin principal. Proposé au démarrage de la
   première session, pas enterré dans les préférences. Fonctionne quelle que soit la
   fenêtre au premier plan, ce qu'aucun autre chemin ne garantit.
2. **Notification persistante** avec boutons d'action Pause et Stop, via `GNotification`
   avec `set_priority(HIGH)` et des actions enregistrées sur l'application. Reste
   accessible depuis le centre de notifications pendant toute la session.
3. **Fenêtre de contrôle flottante** : petite fenêtre `AdwWindow` déplaçable, contenant
   Capturer, Pause, Stop, le compteur d'étapes et la vignette de la dernière capture.
   Présente, utile sur un grand écran, mais **sans promesse de rester au-dessus**. Une
   aide contextuelle explique le clic droit sur la barre de titre puis « Toujours au
   premier plan », qui est une action de l'utilisateur et fonctionne, elle.
4. **Fenêtre principale**, quand elle est visible.
5. **D-Bus et CLI** (§3.4, §9.5), pour un script ou une touche de macro clavier.

En mode automatique, tu n'as besoin que de Pause et Stop pendant la session, donc les deux
premiers chemins suffisent. La fenêtre flottante s'exclut elle-même de toute capture
(§4.7), comme toutes les fenêtres de TutoClic.

### 3.4 Interface D-Bus

Le nom de bus et le chemin d'objet sont figés en §1.1. L'interface elle-même est une
**API publique** : la CLI de session en est un client (§9.5), donc elle se versionne et se
documente comme le format de fichier, pas comme un détail interne.

Interface `org.tutotech.TutoClic.Session` sur `/org/tutotech/TutoClic` :

| Membre | Type | Rôle |
|---|---|---|
| `InterfaceVersion` | propriété, `u` | version de l'interface, incrémentée sur tout changement incompatible |
| `IsSessionActive` | propriété, `b` | une session de capture est en cours |
| `StepCount` | propriété, `u` | nombre d'étapes capturées dans la session en cours |
| `Capture()` | méthode | déclenche une capture immédiate ; échoue si aucune session n'est active |
| `CaptureImmediate()` | méthode | capture sans attendre la stabilisation (§4.3.3, menus fugaces) |
| `Pause()` / `Resume()` | méthodes | suspend et reprend le flux |
| `Stop()` | méthode | termine la session et libère le flux |
| `Panic()` | méthode | arrêt d'urgence (§4.7) : jette la frame en cours avant écriture |
| `StepAdded(u id)` | signal | une étape a été validée sur disque |
| `SessionEnded(s reason)` | signal | fin de session, avec la cause |

L'application est activable par D-Bus via un fichier `.service`, pour que
`tutoclic capture` fonctionne même si l'interface graphique n'est pas déjà lancée. Elle
démarre alors sans session active et la méthode échoue avec un message explicite plutôt
que de lancer une capture non consentie.

---

## 4. Moteur de capture

C'est la partie la plus risquée du produit et la seule qui doit être validée avant
tout développement d'interface.

### 4.1 Configuration d'une session

Avant de démarrer, l'utilisateur choisit :

- **Source** : écran entier, moniteur précis, ou fenêtre, selon ce que le portail
  propose. La sélection réelle est faite par le dialogue du portail, pas par TutoClic.
- **Mode** : manuel, automatique, ou minuterie.
- **Curseur** : `hidden` (défaut, images propres, repère de clic placé par l'heuristique
  de §4.3.3 point 6) ou `embedded` (curseur système composité dans l'image par le
  compositeur). Le mode `metadata` est demandé en premier et retombe automatiquement sur
  `hidden` : il est annoncé par GNOME mais jamais honoré (§0.3).

  `hidden` est le défaut parce qu'un curseur composité est **cuit dans les pixels de
  l'original**, ce qui contredit le modèle non destructif de §7.2. `embedded` reste un
  choix par session, jamais imposé.
- **Régions et applications exclues** (§4.7).
- **Sensibilité de détection** en mode automatique (§4.4), trois presets plus un mode
  expert.
- **Conserver l'image avant action** : oui/non.

### 4.2 Session ScreenCast persistante

Une session de capture ouvre **un seul** flux PipeWire et le garde jusqu'à l'arrêt.

1. `ScreenCast.CreateSession`.
2. `SelectSources` avec `multiple = false`, `persist_mode = ExplicitlyRevoked`, et le
   `cursor_mode` choisi en §4.1. L'application demande `Metadata` d'abord, vérifie sur la
   première frame si `SPA_META_Cursor` arrive réellement, et bascule silencieusement sur le
   mode retenu par l'utilisateur sinon. Ne jamais se fier à `AvailableCursorModes` seul :
   GNOME y annonce `Metadata` sans le livrer (§0.3).
3. `Start` : l'utilisateur voit le dialogue du portail et choisit sa source. C'est le
   seul moment où il est sollicité.
4. Le `restore_token` retourné est enregistré dans le Secret Service, jamais dans le
   manifeste ni dans un fichier de configuration en clair.
5. Le flux PipeWire est consommé jusqu'à `Session.Close`, appelé sur arrêt normal,
   sur fermeture de l'application, et depuis un gestionnaire de panique.

Le portail Screenshot reste utilisé pour une capture ponctuelle hors session, où ouvrir
un flux serait disproportionné.

**Robustesse du jeton, vérifiée :** pendant que la session est verrouillée, Mutter refuse
de créer ou de restaurer un screencast, et chaque tentative pendant le verrouillage tend
à consommer le jeton enregistré. Conséquences normatives :

**Mesuré le 2026-08-03 sur la machine de référence, Ubuntu GNOME Wayland.** Le mécanisme
fonctionne comme spécifié ici :

- session sans jeton enregistré : le dialogue du portail apparaît, l'utilisateur doit
  accorder le partage. Deux exécutions, deux dialogues ;
- session avec jeton enregistré : **aucun dialogue**, la session est restaurée
  silencieusement ;
- `PersistMode::ExplicitlyRevoked` renvoie bien un `restore_token` exploitable.

Cela confirme §15.2 point 5 au niveau du portail (rien ne démarre avant consentement) et
la faisabilité de §15.2 point 4. Le décompte littéral des dix captures relève de la
Phase 1b : la sonde observe des frames, elle n'écrit pas d'étapes.

Le comportement reste malgré tout traité comme révocable :

- le jeton est traité comme révocable à tout moment, jamais comme acquis ;
- une tentative de restauration qui échoue déclenche un reconsentement, avec un message
  qui explique pourquoi et ne culpabilise pas l'utilisateur ;
- TutoClic n'essaie pas de restaurer une session tant que `logind` indique la session
  verrouillée ; il attend le déverrouillage.

### 4.3 Déclencheurs

#### 4.3.1 Manuels

- Bouton **Capturer** de la fenêtre flottante.
- Minuterie configurable, de 1 à 60 secondes.
- `tutoclic capture` en CLI, ou la méthode D-Bus équivalente. Ce chemin est de première
  classe : il rend TutoClic scriptable et pilotable par une touche de macro clavier.

#### 4.3.2 Raccourci clavier global

Le portail GlobalShortcuts n'existant pas sur GNOME, le seul chemin fonctionnel est
d'écrire un `custom-keybinding` dans
`org.gnome.settings-daemon.plugins.media-keys`, pointant sur `tutoclic capture`.

Puisque ce raccourci est le **chemin principal** des contrôles de session (§3.3) et non
un confort optionnel, il est proposé au bon moment : **au démarrage de la première
session de capture**, pas enterré dans les préférences où personne ne le trouvera avant
d'en avoir eu besoin.

C'est malgré tout une modification des réglages de l'utilisateur, donc elle reste
encadrée :

- jamais faite au premier lancement de l'application, jamais implicite, jamais silencieuse ;
- proposée une fois, avec le **texte exact** de ce qui sera écrit et où, plus un bouton
  « Continuer sans raccourci » qui n'est pas un piège : la session démarre quand même et
  la notification persistante de §3.3 prend le relais ;
- retirable par un seul interrupteur des préférences, qui supprime réellement l'entrée ;
- si un raccourci identique existe déjà, TutoClic le signale, propose une combinaison
  libre, et n'écrase jamais ;
- si le schéma GSettings est inaccessible (cas du Flatpak, §13.2), la fonction est masquée
  et l'écran Diagnostic explique pourquoi. La notification persistante devient alors le
  chemin principal, et c'est écrit dans le message.

Ce compromis assume une tension avec §13.2 (« TutoClic ne doit pas modifier
automatiquement les paramètres de GNOME »). Elle est résolue par le mot
**automatiquement** : rien n'est écrit sans une action explicite de l'utilisateur devant
le texte exact du changement. La proposer plus tôt qu'en v1 change le moment, pas le
consentement.

#### 4.3.3 Automatique : le moteur curseur + différence de frames

C'est le mode qui reproduit l'expérience Folge, et il ne demande aucun privilège.

Boucle, exécutée sur le thread de traitement, jamais sur le thread UI :

1. Chaque frame arrivant de PipeWire est réduite à une vignette de travail (largeur
   cible 320 px, niveaux de gris) dans un tampon réutilisé, sans allocation par frame.
2. La position du curseur est lue depuis `SPA_META_Cursor` de la même frame.
3. La vignette est comparée à la vignette de référence : différence absolue par bloc de
   16 × 16, agrégée en un score et en une **boîte englobante de la zone modifiée**.
4. Si le score dépasse le seuil, la frame est marquée *candidate* et l'horloge de
   stabilisation démarre.
5. Quand deux vignettes consécutives séparées d'au moins 120 ms ne diffèrent plus au-delà
   du seuil de repos, l'écran est considéré stable : **c'est cette frame-là qui devient
   l'étape**, en pleine résolution.
6. **Le repère de clic est placé par heuristique**, la position réelle du pointeur n'étant
   pas obtenable (§0.3). Règle : le coin haut-gauche de la boîte englobante de la zone
   modifiée de la **première** frame candidate, parce qu'un menu, une liste déroulante ou
   un dialogue s'ouvre vers le bas à droite du point cliqué. Si la boîte couvre plus de
   40 % de l'image, le changement est trop global pour dire quoi que ce soit du point
   cliqué : aucun repère n'est placé, et l'étape est marquée comme ayant besoin d'un
   placement manuel plutôt que de recevoir un badge faux.

   Si une version future de GNOME livre `SPA_META_Cursor`, la position exacte remplace
   l'heuristique sans autre changement.
7. La boîte englobante de la zone modifiée est enregistrée dans les métadonnées d'étape :
   elle sert à proposer automatiquement un recadrage, à placer un rectangle de mise en
   évidence, et à alimenter les fonctions IA (§10).
8. La référence est remplacée par la nouvelle vignette. Un délai de garde
   (500 ms par défaut) empêche deux étapes pour une seule action.

Réglages exposés :

| Réglage | Défaut | Plage |
|---|---|---|
| Seuil de changement | 2,0 % des blocs modifiés | 0,2 à 20 % |
| Seuil de repos | 0,3 % | 0,05 à 5 % |
| Fenêtre de stabilisation | 120 ms | 50 à 1000 ms |
| Délai maximal d'attente de stabilité | 2000 ms | 500 à 10000 ms |
| Délai de garde entre étapes | 500 ms | 100 à 5000 ms |
| Images par seconde demandées au flux | 10 | 2 à 30 |

Cas particuliers traités explicitement :

- **Animations et contenu vidéo** : un changement continu qui ne se stabilise jamais ne
  doit pas produire une étape par frame. Au bout du délai maximal, une étape unique est
  créée et un avertissement s'affiche : « Zone en mouvement continu détectée. Le mode
  automatique est peu fiable ici. »
- **Curseur clignotant, horloge, notifications** : les blocs dont le changement est
  périodique et de faible surface sont ignorés par un filtre de surface minimale
  (0,05 % de l'écran par défaut).
- **Menus qui disparaissent** : un mode « capture immédiate » désactive la stabilisation
  pour la prochaine capture, accessible par un raccourci de la fenêtre flottante.
- **Ce que le mode automatique ne peut pas savoir** : le type de bouton (gauche, droit,
  milieu) et le fait qu'un clic ait eu lieu plutôt qu'un raccourci clavier. L'interface
  ne prétend pas le contraire ; le type d'action est un champ éditable de l'étape, vide
  par défaut, et non une valeur inventée.
- **Le flux meurt en pleine session** : l'utilisateur révoque le partage d'écran depuis
  les Réglages GNOME, le portail ferme la session, ou PipeWire tombe. Règle normative :
  **chaque étape est validée sur disque avant que la frame suivante soit traitée.** Un
  flux qui meurt ne perd alors jamais plus que la frame en cours, et le projet reste
  cohérent avec les N étapes déjà capturées. L'application affiche ce qui a été conservé
  et propose de reprendre sur une nouvelle session.

Ce dernier point doit être dit dans l'interface, une fois, au premier usage du mode
automatique. C'est la ligne honnête entre TutoClic et Folge, et la cacher produirait
des guides faux.

### 4.4 Mémoire et débit

Contraintes normatives, vérifiables en test :

- **Une seule frame pleine résolution est conservée à la fois**, plus une seconde
  uniquement si « conserver l'image avant action » est actif. Aucun tampon circulaire
  d'historique.
- Les vignettes de travail sont deux tampons préalloués, échangés, jamais réalloués.
- Les frames PipeWire arrivant en DMA-BUF ne sont mappées en mémoire CPU que lorsqu'une
  étape est effectivement produite, ou pour la vignette de travail réduite.
- L'écriture disque de la capture pleine résolution est asynchrone et ne bloque jamais
  la boucle de détection.
- Objectif mesuré : **RSS stable sous 400 Mo** pendant une session automatique de
  30 minutes sur deux écrans 1920 × 1080, sans croissance monotone.

### 4.5 Multi-écrans et mise à l'échelle

Le moteur manipule **quatre** repères et ne les confond jamais dans le code : coordonnées
logiques du bureau, coordonnées physiques du moniteur, coordonnées en pixels de l'image
capturée, et coordonnées normalisées sur l'asset original (§5.2). La conversion est
centralisée dans un seul module, avec des types distincts (`LogicalPoint`,
`PhysicalPoint`, `ImagePoint`, `NormalizedPoint`) pour que le compilateur refuse un
mélange.

**Ce module est le seul endroit du code où une conversion existe.** Règle explicite parce
que l'alternative se produit toute seule : des divisions par largeur et hauteur
éparpillées dans le rendu d'annotations, les quatre backends d'export et le comparateur de
dérive, chacune avec son propre arrondi. Aucun autre module n'a le droit de diviser une
coordonnée par une dimension d'image.

Cas obligatoirement gérés :

- facteurs d'échelle différents par moniteur, y compris fractionnaires (125 %, 150 %) ;
- moniteurs à coordonnées négatives ;
- rotation d'écran ;
- branchement et débranchement d'un moniteur pendant une session ;
- changement de résolution pendant une session ;
- le moniteur capturé disparaît : la session se met en pause avec un message clair, ne
  plante pas, et propose de reprendre sur une autre source.

### 4.6 Métadonnées d'étape

Enregistrées quand disponibles, et **chacune désactivable individuellement** :

| Champ | Défaut | Source |
|---|---|---|
| horodatage | activé | horloge locale |
| géométrie du moniteur, facteur d'échelle | activé | portail / Mutter |
| région capturée | activé | flux |
| boîte de la zone modifiée, origine du repère | activé | moteur de détection |
| position exacte du curseur | **indisponible** | `SPA_META_Cursor`, annoncé par GNOME mais jamais livré (§0.3) |
| boîte de la zone modifiée | activé | moteur de détection |
| provenance du déclencheur | activé | interne |
| délais appliqués | activé | interne |
| identifiant d'application | **désactivé** | `org.gnome.Shell.Introspect` |
| titre de fenêtre | **désactivé** | `org.gnome.Shell.Introspect` |
| nom et rôle accessibles au point | **désactivé** | `Atspi`, en interrogation ponctuelle |

Les trois derniers champs sont désactivés par défaut parce qu'ils fuient le contexte de
travail de l'utilisateur. Une bannière non modale, affichée à la première activation,
explique exactement ce qui sera enregistré.

Le nom accessible obtenu par **interrogation** ponctuelle d'AT-SPI au point du curseur
fonctionne sous Wayland ; c'est l'écoute d'événements et le contrôleur de périphérique
qui ne fonctionnent pas. Cette distinction est la raison pour laquelle AT-SPI reste
utile ici alors qu'il est inutilisable comme déclencheur.

### 4.7 Exclusions et bouton d'urgence

L'utilisateur peut exclure des applications, des titres correspondant à une expression,
et des régions rectangulaires de l'écran (masquées avant toute écriture disque).

Exclusions **appliquées d'office, non désactivables** :

- la fenêtre flottante et toutes les fenêtres de TutoClic ;
- l'écran de verrouillage : la capture est suspendue dès que `logind` signale le
  verrouillage, et ne reprend qu'après déverrouillage plus confirmation ;
- les dialogues du portail et les invites d'authentification polkit.

Une liste embarquée de gestionnaires de mots de passe connus (par identifiant
d'application) est **proposée** en exclusion à la création de session, cochée par défaut,
et modifiable. Elle est présentée comme une commodité, jamais comme une garantie : elle
ne peut pas être exhaustive, et le dire évite une fausse confiance.

**Bouton d'urgence :** un raccourci unique et un bouton de la fenêtre flottante
suspendent immédiatement le flux, jettent la frame en cours avant écriture, et affichent
un panneau permettant de supprimer les N dernières étapes. Le chemin doit être
inconditionnel : il fonctionne même si le reste de l'interface est occupé.

---

## 5. Gestion des étapes

### 5.1 Modèle

Chaque étape porte au minimum :

- `id` : UUID v4 ;
- `order` : entier, position dans la section ;
- `title` : chaîne courte ;
- `bodyFile` : chemin relatif vers `content/<id>.md`, le corps de l'étape en CommonMark
  (§6, §8.1). **Le texte ne vit pas dans le manifeste** ;
- `asset` : référence SHA-256 vers l'image originale, ou `null` pour une étape textuelle ;
- `crop` : rectangle en coordonnées normalisées sur l'original, ou `null` ;
- `annotations` : tableau (§7.2) ;
- `alt_text` : texte alternatif, plus un drapeau `alt_text_source` valant
  `human`, `ai_suggested` ou `intentionally_empty` ;
- `capture_meta` : métadonnées (§4.6) ;
- `visible` : booléen ;
- `needs_review` : booléen, posé par la détection de dérive (§10.6) ;
- `created_at`, `updated_at`.

### 5.2 Contrat de coordonnées (normatif)

**Toutes les coordonnées d'annotation sont normalisées entre 0 et 1 par rapport à
l'image originale non recadrée.** Le recadrage est un rectangle stocké séparément. Le
moteur de rendu compose : il applique le recadrage, puis projette les annotations.

Cette règle existe parce que l'alternative (normaliser sur la zone recadrée) fait dériver
toutes les annotations au premier changement de recadrage. La v1 spécifiait des
coordonnées normalisées sans dire par rapport à quoi ; c'était une ambiguïté suffisante
pour produire un bug difficile à diagnostiquer.

`NormalizedPoint` est le quatrième type du module de conversion de §4.5, et ce module est
le seul autorisé à passer d'un repère à l'autre.

**Limite du repère normalisé, à dire clairement.** Normaliser préserve les proportions, pas
les cibles. Un badge à (0,82 ; 0,14) désignait un bouton en haut à droite ; si la même
étape est recapturée sur un moniteur de rapport différent ou avec une fenêtre
redimensionnée, le badge reste en haut à droite mais ne désigne plus rien. Le repère
normalisé absorbe un changement de résolution à rapport constant, et rien de plus. Voir
la règle de §5.3.

### 5.3 Opérations

Ajout manuel, duplication, suppression avec annulation, réorganisation par glisser-déposer
**et au clavier** (Ctrl+Shift+Flèches, avec annonce accessible du déplacement), fusion de
deux étapes, séparation d'une étape, masquage sans suppression, sections, recherche,
remplacement d'image, recadrage non destructif, historique annuler/rétablir sur au moins
100 opérations.

Deux opérations que la v1 n'avait pas et qui sont indispensables à l'usage réel :

- **Recapturer cette étape** : rouvre une session de capture ciblée sur une seule étape et
  remplace l'image, en conservant titre, texte et annotations. Sans ça, corriger une
  capture ratée sur 40 impose de tout refaire.
- **Insérer une étape ici** pendant une session en cours, sans sortir du mode capture.

**Règle normative après tout remplacement d'image** (recapture ou remplacement manuel) :

1. si le rapport largeur/hauteur de la nouvelle image est identique à l'ancien à 1 % près,
   les annotations sont conservées telles quelles ;
2. sinon, elles sont conservées **et** l'étape est marquée `needs_review`, le même drapeau
   que celui posé par la détection de dérive (§5.1, §10.6) ;
3. dans les deux cas, l'éditeur affiche les annotations en surbrillance « à revérifier »
   jusqu'à ce que l'utilisateur valide ou les déplace.

Ce que le logiciel ne fait jamais : affirmer que les annotations restent valides. Elles
restent **positionnées**, ce qui n'est pas la même chose (§5.2).

La hiérarchie est volontairement plate : `section → étapes`. Pas d'imbrication
arbitraire, parce qu'aucun format d'export cible ne la rend proprement.

---

## 6. Contenu textuel : CommonMark

Le contenu d'une étape est stocké en **Markdown CommonMark**, dans **un fichier `.md` par
étape**, sous `content/<id>.md` (§8.1). Le manifeste ne contient qu'une référence.

Ce choix découle du choix de pile, et il est meilleur pour ce produit :

- l'export Markdown devient sans perte et sans conversion ;
- toute la surface d'attaque « assainir le HTML importé » disparaît, avec elle une
  bonne partie de §12.1 de la v1 ;
- le format est lisible, diffable et versionnable dans Git, ce qui compte pour un
  outil de documentation ;
- un utilisateur peut éditer un projet à la main si l'application casse.

**Pourquoi un fichier par étape plutôt qu'un champ du manifeste.** Du Markdown dans une
chaîne JSON donne `"body": "Étape 1\n\n- clique sur **Fichier**\n"`. Techniquement
diffable, illisible en pratique : `git diff` affiche une seule ligne modifiée de plusieurs
centaines de caractères pleine de `\n` échappés. Les deux dernières puces ci-dessus
seraient alors fausses. Avec un fichier par étape, `git diff` montre le texte réel, étape
par étape, ce qui sert directement le cas d'usage de régénération en CI de §9.5.

Contrepartie assumée : deux sources à garder synchronisées. Le manifeste est la source de
vérité pour la liste des étapes ; `content/` en est le contenu. La validation
(`tutoclic validate`) détecte les deux dérives possibles : un `bodyFile` référencé mais
absent, et un fichier de `content/` qu'aucune étape ne référence. Le second est réparable
sans perte, le premier est signalé comme corruption.

Sous-ensemble supporté en V1 : paragraphes, gras, italique, code inline, blocs de code
avec langage, listes ordonnées et non ordonnées, listes de tâches, liens, citations.

Deux extensions locales, syntaxiquement valides en CommonMark et dégradant proprement
chez un lecteur qui ne les connaît pas :

- **Encarts** : `> [!NOTE]`, `> [!AVERTISSEMENT]`, `> [!ATTENTION]`, la syntaxe
  d'alerte GitHub.
- **Touches clavier** : `<kbd>Ctrl</kbd>+<kbd>S</kbd>`, rendues comme des touches dans
  tous les exports.

Les touches clavier méritent une note : TutoClic ne lit pas le clavier, par conception.
Une étape « appuyez sur Ctrl+S » est donc **toujours** rédigée par l'utilisateur.
L'interface propose un bouton d'insertion de touche pour rendre ça rapide, et ne
prétend jamais l'avoir détecté.

**Variables** : `{{nom_variable}}`, résolues à l'export depuis un dictionnaire du projet.
Sert à produire le même guide pour plusieurs clients ou environnements.

Édition dans `GtkSourceView` 5 avec coloration Markdown, barre d'outils de formatage,
raccourcis standards (Ctrl+B, Ctrl+I, Ctrl+K), collage nettoyé en texte, et aperçu du
rendu final dans un panneau latéral.

---

## 7. Annotations

### 7.1 Outils

Flèche, ligne, rectangle, ellipse, texte, badge numéroté à numérotation automatique,
surbrillance, recadrage, loupe, flou, pixelisation, **occultation opaque**, et
**caviardage définitif**.

Le badge numéroté se place automatiquement selon l'heuristique de §4.3.3 point 6
(§4.3.3, point 6) quand elle existe, et se déplace ensuite librement.

### 7.2 Modèle non destructif

Chaque annotation porte : `id`, `type`, géométrie en coordonnées normalisées sur
l'original (§5.2), `style`, `color`, `opacity`, `stroke_width`, `rotation`, `z_order`,
et `text` le cas échéant. L'image originale n'est jamais modifiée, sauf par la commande
explicite de caviardage définitif.

### 7.3 Données sensibles : dire la vérité

Trois primitives, présentées avec une hiérarchie de garantie claire dans l'interface,
pas seulement dans la documentation :

| Primitive | Garantie | Présentation |
|---|---|---|
| **Occultation opaque** | rectangle plein, pixels d'origine toujours présents dans le projet | choix par défaut de l'outil de masquage |
| **Flou / pixelisation** | cosmétique, potentiellement réversible | étiqueté « effet visuel, ne protège pas » dans l'infobulle |
| **Caviardage définitif** | pixels détruits dans l'asset original, opération irréversible | confirmation explicite, badge visible sur l'étape |

Le flou est très largement utilisé et très largement mal compris. L'infobulle doit le
dire en une phrase, pas renvoyer à une page d'aide.

#### Mode confidentiel

Option de session : **l'original n'est jamais écrit sur disque**. Les zones exclues sont
masquées et les caviardages appliqués en mémoire, avant la première écriture. C'est la
seule configuration où une capture d'écran contenant un secret ne laisse pas de trace,
et c'est pour ça qu'elle est une option de session et pas un traitement après coup.

**Le mode confidentiel désactive aussi l'OCR et l'indexation.** Ce point est normatif et
non évident : ne pas écrire l'image ne suffit pas. L'OCR de §10.4 alimente la recherche
plein texte, donc l'index FTS5 de `cache/` (§3.1). Un mot de passe visible dans un terminal
capturé finirait en clair dans la base d'index alors que l'image n'a jamais touché le
disque. En mode confidentiel :

- aucun texte OCR n'est produit ni indexé pour les étapes de la session ;
- aucune miniature n'est écrite dans `thumbnails/` ;
- aucune variante n'est écrite dans `derived/` avant un export explicite ;
- aucune suggestion IA n'est envoyée à un fournisseur, même local, sans confirmation par
  étape.

Ces quatre conséquences sont affichées dans le dialogue d'activation du mode, avec ce que
l'utilisateur perd en échange : pas de recherche dans les captures de cette session.

#### Commande « Créer une copie assainie »

1. Applique définitivement tous les caviardages.
2. Supprime les assets originaux correspondants.
3. Purge `derived/`, `thumbnails/` et `cache/` de toute variante dérivée d'un asset
   caviardé. **C'est l'étape que la plupart des outils oublient**, et c'est par là que
   les pixels fuient.
4. Nettoie les métadonnées : EXIF, `tEXt` et `iTXt` PNG, XMP, et les champs de
   métadonnées d'étape marqués sensibles (titre de fenêtre, identifiant d'application,
   nom accessible).
5. Recalcule toutes les empreintes et réécrit le manifeste.
6. Produit un **rapport** listant nommément ce qui a été supprimé, affiché avant
   confirmation et enregistré dans la copie.

La commande refuse de s'exécuter en place : elle produit toujours une nouvelle copie,
et l'original reste intact tant que l'utilisateur ne le supprime pas lui-même.

---

## 8. Format de projet

### 8.1 Répertoire de travail

```text
MonGuide.tutoclic-project/
├── manifest.json               # structure : sections, étapes, annotations, métadonnées
├── manifest.json.lock          # verrou d'ouverture, PID + horodatage
├── content/                    # <uuid>.md, un corps d'étape par fichier (§6)
├── assets/
│   ├── original/               # <sha256>.png, jamais modifiés
│   ├── derived/                # aplatis, reconstructibles, nommés par clé de cache
│   └── thumbnails/             # reconstructibles
├── templates/
├── cache/                      # index FTS5, OCR, hachages — reconstructible
└── backups/                    # sauvegardes tournantes du manifeste
```

Tout ce qui est sous `cache/`, `derived/` et `thumbnails/` est reconstructible à partir
de `manifest.json`, `content/` et `assets/original/`. Supprimer ces trois répertoires ne
perd aucune donnée : c'est une propriété testée (§15.3), pas une intention.

Le point d'entrée de reconstruction est explicite : **`tutoclic rebuild <projet>`**
(§9.5). C'est aussi la commande que le test de §15.3 appelle. Une propriété qui n'a pas de
commande n'est pas vérifiable.

#### Clé de cache de `derived/`

Chaque image aplatie est nommée par l'empreinte du triplet **(empreinte de l'asset
original, empreinte du jeu d'annotations de l'étape, rectangle de recadrage)**.

Sans cette clé, modifier une annotation sur une seule étape invalide tout `derived/`, et
le prochain export PDF réaplatit les 200 images au lieu d'une. Avec elle, l'objectif
« export PDF de 200 étapes < 30 s » de §14 tient aussi au deuxième export. `derived/`
étant entièrement reconstructible, ce choix ne crée aucune contrainte de compatibilité.

### 8.2 Manifeste

```json
{
  "format": "org.tutotech.tutoclic.project",
  "schemaVersion": 1,
  "projectId": "uuid-v4",
  "title": "Titre du guide",
  "uiLanguage": "fr",
  "contentLanguage": "fr",
  "createdAt": "2026-08-03T18:00:00Z",
  "updatedAt": "2026-08-03T18:42:00Z",
  "guideVersion": "1.0",
  "variables": {},
  "sections": [],
  "steps": [
    {
      "id": "8f1c…",
      "order": 1,
      "title": "Ouvrir les paramètres réseau",
      "bodyFile": "content/8f1c….md",
      "asset": "sha256:a91b…",
      "crop": null,
      "annotations": [],
      "altText": "",
      "altTextSource": "intentionally_empty",
      "captureMeta": {},
      "visible": true,
      "needsReview": false,
      "createdAt": "2026-08-03T18:10:00Z",
      "updatedAt": "2026-08-03T18:10:00Z"
    }
  ],
  "assets": {},
  "exportSettings": {},
  "privacySettings": {}
}
```

Le corps de l'étape est dans `content/`, pas dans le manifeste (§6). Le manifeste reste
donc de taille modeste et lisible même sur un guide de 200 étapes, et un `git diff` sur un
projet montre séparément ce qui a changé dans la structure et ce qui a changé dans le
texte.

`contentLanguage` est distinct de `uiLanguage` : un utilisateur francophone doit pouvoir
produire un guide en anglais sans changer la langue de son bureau. La v1 ne traitait que
la langue de l'interface.

`guideVersion` sert au versionnement du guide lui-même, pas du format. Une procédure
change ; les captures se périment. Voir §10.6.

Un schéma JSON officiel accompagne chaque `schemaVersion` et est publié dans le dépôt.
La CI valide chaque projet de test contre son schéma.

### 8.3 Sauvegarde et intégrité

- Sauvegarde automatique, intervalle configurable, désactivable.
- Écriture dans un fichier temporaire du même système de fichiers, `fsync`, puis
  `rename` atomique. Jamais d'écriture en place sur `manifest.json`.
- Sauvegardes tournantes dans `backups/`, 10 générations par défaut.
- Récupération après plantage : au démarrage, si un manifeste est illisible, TutoClic
  propose la dernière sauvegarde valide en nommant sa date, et ne l'applique pas seul.
- Détection de modification externe par horodatage plus empreinte.
- Verrou d'ouverture : à l'ouverture d'un projet déjà verrouillé, TutoClic vérifie si le
  PID est vivant. Si non, il propose de récupérer. Si oui, il ouvre en lecture seule.

### 8.4 Archive portable

Extension `.tutoclic`, archive ZIP contenant le manifeste, les assets nécessaires, les
informations de version, les empreintes d'intégrité et les modèles utilisés.

L'import se protège contre : Zip Slip (chemins remontants), chemins absolus, liens
symboliques, bombes de décompression (ratio et taille décompressée totale plafonnés),
fichiers individuels excessivement volumineux, noms en doublon différant par la casse,
JSON malformé, et `schemaVersion` supérieure à celle supportée. Chaque refus produit un
message qui nomme la cause.

---

## 9. Exports

### 9.1 Markdown

```text
guide/
├── README.md
└── images/
```

Options : CommonMark strict ou GitHub Flavored Markdown, numérotation des étapes, texte
alternatif, images aplaties, liens relatifs, front matter YAML optionnel, résolution des
variables.

L'export est **sans perte** dans le sens inverse aussi : un `README.md` produit par
TutoClic et réimporté redonne les mêmes étapes. C'est possible parce que le stockage
interne est déjà du Markdown.

### 9.2 HTML autonome

Dossier autonome sans aucune ressource distante, ou fichier unique avec images en
data-URI. HTML sémantique, navigation entre étapes, mise en page imprimable, CSS
personnalisable, thème clair et sombre.

Aucun JavaScript quand il n'est pas nécessaire, et il ne l'est que pour la recherche dans
le guide, qui est optionnelle.

**C'est ici que WCAG 2.2 AA s'applique**, parce que c'est du vrai contenu web : structure
de titres correcte, texte alternatif sur chaque image, contraste suffisant, navigation
au clavier, aucune information portée par la seule couleur. L'export accessible refuse
de s'exécuter si une image manque de texte alternatif, sauf si l'étape est marquée
`intentionally_empty`.

Le CSS personnalisé est traité comme une donnée : il est écrit dans un fichier, jamais
interprété par l'application.

### 9.3 PDF

Moteur : le crate **Typst**, Apache-2.0, compatible GPLv3.

Le risque réel est la volatilité de l'API d'intégration, pas la licence. Mitigations
normatives :

- version de `typst` et `typst-pdf` épinglée exactement dans `Cargo.lock` ;
- implémentation `World` minimale et isolée dans un seul module, avec ses propres tests
  de rendu ;
- un test de non-régression compare l'empreinte du PDF produit pour un projet de
  référence, ce qui rend visible tout changement de rendu à la mise à jour ;
- repli documenté : si l'intégration Typst devient intenable, la surface PDF est
  réimplémentée sur la surface PDF de Cairo, déjà liée via GTK. Le coût est la
  pagination et la table des matières, à écrire à la main.

Fonctions : A4 et Letter, marges configurables, couverture, logo, auteur et métadonnées,
table des matières, en-tête et pied de page, pagination, choix de police, contrôle des
coupures d'étape, profil d'export accessible, texte sélectionnable, rendu identique à
partir des mêmes entrées.

Les polices embarquées doivent avoir une licence de redistribution. Par défaut : une
famille libre embarquée dans le paquet, plus les polices système détectées.

### 9.4 JSON

Export stable et documenté, distinct du manifeste interne, destiné aux intégrations, aux
migrations et aux générateurs externes. Schéma versionné indépendamment de
`schemaVersion`.

### 9.5 CLI : deux familles de sous-commandes, à ne pas confondre

La CLI n'est pas un extra. Elle permet de régénérer la documentation dans une CI à chaque
modification du guide, ce qui est la façon dont la documentation reste vivante. Mais elle
recouvre deux natures de commandes que le document doit distinguer, sous peine de
spécifier une commande qui ne peut pas fonctionner.

**Famille A, documentaires. Autonomes, sans affichage, sans D-Bus.**

```bash
tutoclic export mon-guide.tutoclic --format md --out ./docs/
tutoclic export mon-guide.tutoclic --format pdf --profile accessible
tutoclic validate mon-guide.tutoclic
tutoclic rebuild mon-guide.tutoclic-project     # reconstruit cache/, derived/, thumbnails/
tutoclic drift mon-guide.tutoclic               # voir §10.6
```

Elles ouvrent le projet elles-mêmes, prennent un **verrou partagé en lecture** (donc
fonctionnent même si l'interface graphique tient le projet ouvert, §8.3), et ne requièrent
ni `WAYLAND_DISPLAY` ni `DISPLAY`. `tutoclic drift` est la seule exception partielle : sa
comparaison est autonome, mais la recapture qui l'alimente exige une session.

**Famille B, session. Clients D-Bus de l'instance qui tourne.**

```bash
tutoclic capture        # équivaut à org.tutotech.TutoClic.Session.Capture()
tutoclic pause
tutoclic resume
tutoclic stop
tutoclic panic
```

Elles n'ouvrent aucun projet et ne prennent aucun verrou : elles envoient un message à
l'instance qui détient la session (§3.4). Si aucune instance ne tourne, l'activation D-Bus
démarre l'application sans session active, et la commande échoue avec un message explicite
plutôt que de déclencher une capture non consentie.

Cette séparation est normative parce qu'elle décide de choses observables : `tutoclic
export` doit tourner dans un conteneur de CI sans bureau, et `tutoclic capture` ne peut
pas. Un binaire unique dont le comportement dépend de la sous-commande, avec `--help`
qui le dit.

### 9.6 Exports ultérieurs

SCORM 1.2, ODT et ODP, DOCX et PPTX, paquet de site statique, intégration MkDocs,
Docusaurus et Hugo. LibreOffice peut servir de convertisseur externe optionnel ; son
absence ne doit jamais empêcher un export de base.

---

## 10. Fonctions IA

L'IA est un accélérateur de rédaction, jamais une autorité. Toute sortie est une
suggestion, éditable, refusable, et le module entier est désactivable.

### 10.1 Moteur local prioritaire

Connexion HTTP à un endpoint local : Ollama, `llama.cpp`, ou tout serveur exposant une
API documentée. Aucun téléchargement automatique de modèle. Taille, licence et provenance
affichées avant installation.

**Cadrage matériel.** La machine de référence a une GTX 1060 6 Go. Règle de
dimensionnement retenue : les poids doivent tenir sous **5 Go** pour laisser du contexte
et du cache. En pratique, cela signifie un modèle texte de 7 à 8 milliards de paramètres
en quantification Q4, ou un modèle vision de 3 à 4 milliards en Q4. TutoClic affiche la
VRAM détectée et signale un modèle qui n'y tiendra pas, plutôt que de laisser
l'utilisateur découvrir le débordement par la lenteur.

Un mode CPU est fonctionnel mais lent ; il est signalé comme tel, pas masqué.

### 10.2 Fonctions texte

Reformulation professionnelle, correction orthographique, résumé, traduction du guide
vers `contentLanguage`, génération de titre, homogénéisation du ton sur tout le guide,
détection de formulations ambiguës, regroupement suggéré des étapes.

Une fonction spécifique au produit : **homogénéiser l'impératif**. Un guide écrit en
plusieurs sessions mélange « cliquez sur », « on clique sur », « cliquer sur ». Un passage
sur tout le document règle ça en une action.

### 10.3 Vision locale : le texte alternatif et les titres

C'est la fonction IA à la plus forte valeur du produit, et la raison pour laquelle un
modèle vision entre au périmètre.

Un modèle vision local lit la capture et produit :

- un **texte alternatif** décrivant ce que montre l'image ;
- un **titre d'étape** proposé ;
- une **description de l'élément** situé dans la boîte de changement (§4.3.3, point 7).

Pourquoi ça compte : un export accessible exige un texte alternatif sur chaque image.
Sur un guide de 200 étapes, l'écrire à la main ne se fait pas. Sans cette fonction,
l'exigence d'accessibilité de §9.2 reste théorique. Avec elle, elle devient atteignable.

Le résultat est **toujours** marqué `ai_suggested` dans `alt_text_source`, visible dans
l'interface, et l'export accessible peut être configuré pour exiger une relecture
humaine de chaque suggestion avant de passer.

La boîte de changement et le contexte accessible (§4.6) sont fournis au modèle en même
temps que l'image : ils ancrent la description sur l'élément réellement concerné plutôt
que sur l'écran entier.

### 10.4 OCR local

Tesseract, avec les paquets linguistiques installés localement (`tesseract-ocr-fra`,
`tesseract-ocr-eng` au minimum). Usages : recherche plein texte dans les captures,
proposition de titre, aide au texte alternatif, et détection de données sensibles.

Le résultat OCR est toujours une suggestion et n'est jamais écrit dans un journal
(§12.2).

### 10.5 Détection de données sensibles

Détection locale, optionnelle, activée par défaut en analyse **sans action** :

- adresses électroniques, numéros de téléphone, adresses IP privées et publiques ;
- jetons et clés à motif connu (préfixes de fournisseurs courants, JWT, clés SSH) ;
- numéros de carte bancaire, avec validation de Luhn pour limiter les faux positifs ;
- IBAN ;
- motifs personnalisables par expression régulière, définis par l'utilisateur.

TutoClic **propose** des rectangles à vérifier et ne caviarde jamais tout seul. Une
suppression irréversible déclenchée par une heuristique est un bug par conception, pas
une fonctionnalité.

Les deux sources se combinent : OCR pour les motifs textuels, modèle vision pour les
zones qui ressemblent à un champ de mot de passe, un panneau de configuration ou une
fenêtre de terminal.

### 10.6 Détection de dérive

Fonction que Folge n'a pas, et qui répond au vrai problème des procédures : elles
pourrissent.

`tutoclic drift mon-guide.tutoclic` rejoue le guide, recapture chaque étape, et compare :

1. empreinte perceptuelle de la nouvelle capture contre celle enregistrée ;
2. si l'écart dépasse un seuil, le modèle vision décrit **ce qui a changé** ;
3. l'étape est marquée `needs_review` avec la description.

L'interface affiche alors une liste « 6 étapes sur 40 ont probablement changé », avec un
avant/après. L'utilisateur recapture les six (§5.3) au lieu de refaire le guide entier.

Deux limites à dire clairement : le rejeu ne peut pas être automatique, puisque TutoClic
n'injecte pas d'entrée ; c'est l'utilisateur qui refait la manipulation, TutoClic ne fait
que comparer. Et le seuil produira des faux positifs sur un simple changement de thème.
La fonction se présente donc comme une aide à la relecture, pas comme un test.

### 10.7 Fournisseurs distants

Un fournisseur distant n'est utilisable qu'après, dans cet ordre :

1. activation explicite dans les préférences ;
2. configuration de la clé, stockée dans le Secret Service via `libsecret`, jamais dans
   le manifeste, ni dans un fichier de configuration, ni dans un journal ;
3. affichage du contenu exact qui sera envoyé, avant chaque envoi ;
4. confirmation de l'utilisateur ;
5. affichage du fournisseur et de son adresse dans l'interface pendant l'envoi.

Une option « ne jamais envoyer d'image » reste disponible et permet d'utiliser un
fournisseur distant pour le texte seul.

### 10.8 Limites

- Aucune modification destructive sans confirmation.
- Aucune publication automatique.
- Toute sortie marquée comme suggestion, avec sa provenance.
- Module entièrement désactivable, et alors **masqué** plutôt que grisé.
- Aucun téléchargement automatique de modèle.

---

## 11. Accessibilité et internationalisation

### 11.1 Accessibilité de l'application

Cible : **GNOME Human Interface Guidelines** et conformité AT-SPI, pas WCAG. Une
application GTK4 n'est pas du contenu web, et se mesurer à WCAG produirait des critères
inapplicables tout en manquant les vrais.

Exigences vérifiables :

- navigation complète au clavier, sans exception, y compris la réorganisation d'étapes
  et l'outil d'annotation ;
- ordre de focus cohérent, pas de piège de focus ;
- libellés accessibles sur chaque contrôle, vérifiés avec `accerciser` ;
- alternative clavier documentée pour chaque geste de glisser-déposer ;
- contraste suffisant, respect du thème à contraste élevé du système ;
- aucune information transmise par la seule couleur ;
- annonces accessibles pour les opérations longues (export, OCR, IA) ;
- respect du réglage système de réduction des animations.

**Test obligatoire à chaque release** : parcours complet de création d'un guide de trois
étapes avec Orca activé et sans souris. C'est un critère d'acceptation, pas une
recommandation.

### 11.2 Accessibilité du contenu produit

Distincte de la précédente, et c'est là que WCAG 2.2 AA s'applique (§9.2). Le profil
d'export accessible impose le texte alternatif, une structure de titres correcte, et un
contraste vérifié sur les annotations de texte.

### 11.3 Langues

Architecture i18n dès la première version, via `gettext`, fichiers `.po` versionnés dans
le dépôt et compatibles avec une plateforme libre de traduction (Weblate).

Langues initiales : **français** et **anglais**, les deux maintenues par le projet.
Ensuite : allemand, espagnol, italien, portugais, par contribution.

Rappel de §8.2 : la langue de l'interface et la langue du guide produit sont deux
réglages indépendants.

---

## 12. Sécurité

### 12.1 Surface d'attaque

Le choix de GTK4 supprime la surface web entière de la v1 : pas de CSP, pas de
webview, pas de HTML à assainir, pas de script provenant d'un projet. Ce qui reste :

- **Fichiers de projet non fiables** : un `.tutoclic` reçu par courriel est une entrée
  hostile. Validation stricte du manifeste contre le schéma, refus de tout chemin
  d'asset qui n'est pas un nom de fichier simple sous `assets/`, plafonds de taille et
  de nombre d'éléments, durcissement ZIP de §8.4.
- **Images non fiables** : le décodage passe par le crate `image`, en Rust, sans
  `unsafe` ajouté par le projet. Les dimensions sont plafonnées avant allocation.
- **Modèles d'export** : traités comme des données. Un modèle Typst provenant d'un projet
  importé n'est pas exécuté sans confirmation explicite, parce que Typst est un langage.
  Par défaut, les modèles embarqués dans un projet importé sont **ignorés**.
- **Endpoint IA** : l'URL est limitée à `localhost` et aux adresses de boucle locale
  tant qu'un fournisseur distant n'a pas été explicitement activé.
- **Toute entrée validée côté Rust**, avec des types qui rendent l'état invalide non
  représentable plutôt que des vérifications dispersées.

### 12.2 Journaux

Les journaux ne contiennent par défaut **jamais** : contenu OCR, texte des étapes,
titres de fenêtres, chemins personnels complets, clés d'API, captures, et évidemment
aucun événement clavier puisque aucun n'est lu.

Un paquet de diagnostic est générable, **inspectable avant partage** dans un visualiseur
intégré, et expurgé par défaut. Il liste ce qu'il contient.

### 12.3 Chaîne de dépendances

La CI exécute, et échoue en cas d'échec :

- `cargo audit` pour les vulnérabilités connues ;
- `cargo deny` pour les licences et les doublons ;
- génération et publication du SBOM CycloneDX ;
- détection de secrets sur le diff ;
- une suite de fichiers de projet malveillants (Zip Slip, bombe, chemins absolus, liens
  symboliques, JSON malformé, dimensions d'image aberrantes) qui doivent **tous** être
  refusés proprement, sans panique du processus.

### 12.4 Écran Diagnostic

Page des préférences listant chaque capacité de §3.2 avec son état, la raison quand elle
est absente, et une action quand il y en a une. C'est le pendant concret du principe de
§2.5, et le premier endroit où regarder quand un utilisateur ouvre un ticket.

---

## 13. Distribution

Une application que personne ne peut installer n'existe pas. Cette section est un
livrable, pas une intention.

### 13.1 Paquet Debian, chemin principal

- Construit **en CI** par GitHub Actions, pas à la main, pour Ubuntu 24.04 et 26.04.
- Publié en artefact de GitHub Release, signé.
- Dépendances déclarées : `libgtk-4-1`, `libadwaita-1-0`, `libpipewire-0.3-0`,
  `xdg-desktop-portal`, `xdg-desktop-portal-gnome`, `libsecret-1-0`,
  `tesseract-ocr` recommandé, `tesseract-ocr-fra` suggéré.
- Un dépôt APT hébergé sur GitHub Pages est ajouté dès que la cadence de release le
  justifie, pour que la mise à jour ne soit pas manuelle.

### 13.2 Flatpak et Flathub

Cible dès la V1.1. Les permissions demandées sont **minimales et justifiées une par une**
dans le manifeste Flatpak :

| Permission | Justification |
|---|---|
| `--socket=wayland` | affichage |
| `--socket=pipewire` | flux de capture, après consentement du portail |
| `--talk-name=org.freedesktop.secrets` | jeton de session et clés API |
| `--filesystem=xdg-documents` ou portail de fichiers | ouverture et sauvegarde de projets |
| `--share=network` | **non demandé** ; ajouté seulement si l'utilisateur active un fournisseur IA distant |

L'accès à `org.gnome.settings-daemon` pour le raccourci global n'est pas demandé : sous
Flatpak, la capacité est simplement absente et l'écran Diagnostic l'explique. C'est une
dégradation acceptable, pas une raison d'élargir le bac à sable.

Le fait que TutoClic n'exige aucun privilège élevé (§2.2) est ce qui rend ce paquet
Flatpak possible. C'est la contrepartie concrète du refus du helper libinput.

### 13.3 Snap

Non planifié. Le nom du produit a été choisi en partie pour éviter la confusion, et
Flatpak plus `.deb` couvre la cible.

### 13.4 Mises à jour

Paquets signés, notes de version publiées, migrations de schéma réversibles quand
possible, sauvegarde automatique du projet avant toute migration, et aucun mécanisme de
mise à jour propriétaire ou obligatoire. TutoClic ne vérifie pas les mises à jour sur
le réseau ; le gestionnaire de paquets s'en charge.

---

## 14. Performances

Objectifs mesurés sur la machine de référence, à valider et ajuster en fin de Phase 0.

| Métrique | Objectif |
|---|---|
| Démarrage à froid, hors premier lancement | < 1,5 s |
| Interface réactive pendant un export | oui, aucun blocage du thread UI > 50 ms |
| RSS pendant une session automatique de 30 min, deux écrans 1080p | < 400 Mo, stable |
| Frames pleine résolution conservées simultanément | 1, ou 2 si « avant action » actif |
| Latence de détection d'un changement d'écran | < 200 ms |
| Projet de 200 étapes : édition | aucun ralentissement perceptible |
| Historique annuler/rétablir | ≥ 100 opérations |
| Export Markdown de 200 étapes | < 5 s |
| Export PDF de 200 étapes | < 30 s |
| Arrêt de session après erreur PipeWire | flux libéré en < 1 s, dans tous les cas |

Les miniatures et l'OCR sont traités en arrière-plan, jamais sur le thread UI, avec
progression annoncée de façon accessible.

---

## 15. Tests et critères d'acceptation

### 15.1 Matrice

| Axe | Valeurs |
|---|---|
| OS | Ubuntu 24.04 (GNOME 46), Ubuntu 26.04 (GNOME 48+) |
| Session | Wayland (référence), X11 (dégradé) |
| Écrans | un écran ; deux écrans ; deux écrans à échelles différentes |
| Échelle | 100 %, 125 %, 150 %, 200 % |
| Pilote graphique | Mesa, NVIDIA propriétaire |
| Portail | accordé ; refusé ; révoqué en cours de session |
| Verrouillage | verrouillé pendant une session, puis déverrouillé |
| Moniteur | débranché pendant une session |
| IA | absente ; locale ; distante |
| OCR | absent ; présent sans `fra` ; présent avec `fra` |

Le pilote NVIDIA propriétaire est dans la matrice **parce que** c'est le chemin qui a
disqualifié la pile de la v1. Un test de rendu au démarrage sur cette configuration est
un test de non-régression permanent.

### 15.2 Critères du moteur de capture (portes de la Phase 0)

Le PoC est accepté si, et seulement si :

1. l'utilisateur sélectionne une source via le dialogue du portail ;
2. le flux PipeWire est reçu et lisible **par le chemin préféré de §3.1** (tampons CPU),
   ou, à défaut, par le repli GStreamer, la décision étant documentée dans un ADR ;
3. ~~`cursor_mode = metadata` fournit une position par frame.~~ **MESURÉ NÉGATIF, porte
   levée** : GNOME annonce le mode et ne livre jamais la métadonnée (§0.3). Le critère
   devient : le repère heuristique de §4.3.3 point 6 tombe dans l'élément actionné sur un
   scénario d'ouverture de menu, de dialogue et de changement d'onglet. Critère historique,
   conservé pour mémoire : `SPA_META_Cursor` fournissait une position par
   frame. Critère de précision : après conversion vers le repère de l'image, l'écart avec
   le pointeur réel est mesuré, documenté, et **inférieur à 24 px logiques**, soit la
   taille minimale d'une cible cliquable au sens du GNOME HIG. Un écart plus grand
   placerait le repère de clic sur le mauvais élément ;
4. **dix captures successives sont produites sans nouvelle demande d'autorisation** ;
5. rien n'est capturé avant consentement, vérifié par l'absence de toute écriture disque
   et de toute frame reçue avant `Start` ;
6. la détection de changement produit une étape par action sur un scénario scripté de
   dix actions, sans doublon et sans manque ;
7. la position du curseur retenue tombe dans l'élément d'interface effectivement
   actionné, sur les quatre facteurs d'échelle ;
8. la conversion de coordonnées est correcte sur deux écrans à échelles différentes,
   y compris avec un écran à coordonnées négatives ;
9. pause et arrêt prennent effet en moins de 200 ms ;
10. la session est libérée après arrêt, après plantage contrôlé, et après `SIGTERM` ;
11. le RSS reste stable sur 30 minutes de session automatique ;
12. le verrouillage d'écran suspend la capture, et le déverrouillage soit restaure la
    session, soit explique pourquoi il faut reconsentir.

**Aucun développement de l'éditeur ne commence avant que ces douze points passent.**

### 15.3 Critères de persistance

Aucune corruption après `SIGKILL` pendant une sauvegarde, vérifié par un test qui tue le
processus à intervalles aléatoires pendant 100 sauvegardes. Récupération de la dernière
version valide. Migration testée depuis chaque `schemaVersion` antérieure. Refus propre
de chaque archive malveillante de §12.3. Intégrité vérifiée par empreinte. Ouverture
possible sans réseau. Suppression de `cache/`, `derived/` et `thumbnails/` sans perte.

### 15.4 Critères d'export

Rendu reproductible (même entrée, même empreinte de sortie). **Aucun pixel original
d'un asset caviardé présent dans un export aplati**, vérifié par recherche d'empreinte
sur l'arborescence produite. Liens relatifs valides en Markdown. HTML utilisable hors
ligne, fichier par fichier, sans requête réseau (vérifié en coupant le réseau).
PDF à texte sélectionnable et cherchable. Texte alternatif conservé. Caractères
français et accents corrects dans les quatre formats. Métadonnées privées exclues par
défaut. Aller-retour Markdown sans perte.

### 15.5 Corpus et tests unitaires obligatoires

Les sections précédentes décrivent des tests de scénario. Deux composants ne peuvent pas
être couverts correctement par des scénarios, et ce sont les deux où une erreur produit
silencieusement un guide faux au lieu d'un plantage visible.

#### Corpus de fixtures du détecteur de changement

§4.3.3 expose six seuils réglables et l'annexe B admet qu'aucun n'est mesuré. Régler six
nombres sans jeu de référence n'est pas de l'ingénierie, et le détecteur est le composant
dont dépend toute la valeur du mode automatique.

Le corpus est constitué en Phase 0, au moment où des flux sont de toute façon capturés
pour tester le portail. Dix séquences d'images enregistrées d'interactions GNOME réelles,
chacune accompagnée du **nombre d'étapes attendu** et des positions de curseur attendues :

| # | Séquence | Ce qu'elle piège |
|---|---|---|
| 1 | ouvrir un menu déroulant | apparition rapide, doit produire 1 étape |
| 2 | changer d'onglet | changement de grande surface, 1 étape |
| 3 | cocher une case | changement de très faible surface, 1 étape, ne doit pas être filtré |
| 4 | taper du texte dans un champ | changements répétés et minuscules, doit produire 0 étape |
| 5 | animation continue (barre de progression) | ne doit jamais produire une étape par frame |
| 6 | changement de fenêtre active | 1 étape, pas deux |
| 7 | ouvrir un dialogue modal | 1 étape, la boîte doit être dans la boîte englobante |
| 8 | faire défiler une liste | mouvement continu puis arrêt, 1 étape à l'arrêt |
| 9 | redimensionner une fenêtre | changement de géométrie, 1 étape |
| 10 | notification qui apparaît puis disparaît | 0 étape, doit être filtré comme périphérique |

Le réglage des seuils devient alors une optimisation mesurable, et tout changement de seuil
se régresse automatiquement. Limite connue : les fixtures se périment quand GNOME change
d'animations ou de thème par défaut. Elles sont donc datées, versionnées avec la version de
GNOME sur laquelle elles ont été enregistrées, et rafraîchies à chaque version majeure
d'Ubuntu prise en charge.

#### Test de propriété sur la conversion de coordonnées

§15.2 point 8 teste la conversion sur un scénario manuel à deux écrans. C'est un point de
l'espace. Le module de §4.5 reçoit en plus un test de propriété (`proptest`) qui génère des
configurations d'écran aléatoires (nombre de moniteurs, échelles fractionnaires,
coordonnées négatives, rotations, rapports d'image variés) et vérifie l'invariant
d'aller-retour `LogicalPoint → PhysicalPoint → ImagePoint → NormalizedPoint → ImagePoint`,
à la tolérance d'arrondi près, documentée.

#### Quatre tests dérivés des règles ajoutées

| Test | Vérifie la règle de |
|---|---|
| révocation du partage d'écran en pleine session, 12 étapes déjà capturées | §4.3.3, validation par étape avant la frame suivante |
| session en mode confidentiel puis inspection de `cache/` et de l'index FTS5 | §7.3, aucun texte OCR indexé |
| copie assainie puis recherche d'empreinte dans `derived/` et `thumbnails/` | §7.3, purge des variantes dérivées |
| `tutoclic export` et `tutoclic validate` sans `DISPLAY` ni `WAYLAND_DISPLAY` en CI | §9.5, autonomie de la famille A |

---

## 16. Phases de développement

### Phase 0 — Validation technique (bloquante)

Objectif unique : répondre par oui ou non aux douze points de §15.2.

**Dans cet ordre, le premier point d'abord.**

1. **PoC `pipewire-rs` : quel type de tampon Mutter accepte-t-il de négocier ?**
   `MemFd` ou `MemPtr` lisibles par le CPU, ou DMA-BUF imposé (§3.1). Ce point décide si
   GStreamer entre dans les dépendances, donc il vient avant tout le reste. Une
   soixantaine de lignes suffisent pour l'établir.
2. PoC `ashpd` : session ScreenCast persistante avec `restore_token`, `persist_mode`
   `ExplicitlyRevoked`, et lecture de `SPA_META_Cursor` en `cursor_mode = metadata`.
3. Vérification du rendu GTK4 sur pilote NVIDIA propriétaire. Rapide, et c'est le point
   qui a disqualifié la pile de la v1 : le vérifier tôt évite de le découvrir tard.
4. PoC conversion de coordonnées multi-écrans multi-échelles, avec le test de propriété
   de §15.5.
5. **Constitution du corpus de fixtures** de §15.5, les dix séquences. À faire ici parce
   que des flux sont de toute façon capturés à cette étape : le coût marginal est faible
   et tout le réglage du détecteur en dépend.
6. PoC détection de changement, calibré contre le corpus : seuils, boîte englobante,
   mesure de latence.
7. Mesure mémoire sur 30 minutes, cible RSS de §14.
8. Vérification de la disponibilité de `org.gnome.Shell.Introspect`, hors puis sous
   Flatpak.
9. ADR sur chaque décision restée ouverte : `relm4` ou composants maison, GStreamer ou
   pas, Typst ou surface PDF de Cairo.

**Aucune ligne d'éditeur, aucune interface au-delà d'une fenêtre de test, avant que
cette phase passe.** Si le point 2 échoue sur les métadonnées de curseur, le mode
automatique perd le repère de clic et le périmètre doit être renégocié avant d'aller plus
loin. Si le point 1 impose le DMA-BUF, GStreamer entre dans les dépendances et la liste
de §13.1 est mise à jour avant la Phase 1a.

### Phase 1a — Le premier outil utilisable

Le plus petit ensemble qui produit déjà un guide. Rien n'est retiré du périmètre : ce
découpage ajoute un point de contrôle, il ne coupe pas de fonctionnalité.

- format de projet complet : manifeste, `content/`, verrou, écriture atomique,
  sauvegardes tournantes, migrations, `tutoclic validate`, `tutoclic rebuild` ;
- **import de captures existantes** ;
- capture manuelle par le portail Screenshot, sans session persistante ;
- liste d'étapes avec réorganisation à la souris **et au clavier** ;
- éditeur Markdown avec aperçu ;
- export Markdown, et la famille A de la CLI (§9.5) ;
- français et anglais ;
- fonctionnement intégral hors ligne.

L'import de captures existantes est ici, et non en phase ultérieure comme dans la v1 :
c'est le chemin le moins cher vers de la valeur, et c'est par là que la plupart des
utilisateurs commencent.

Propriété utile de cette tranche : **elle ne dépend ni du portail ScreenCast ni de
PipeWire**. Elle avance donc même si la Phase 0 révèle un problème sur le type de tampon
ou sur les métadonnées de curseur, et elle est testable intégralement sans bureau.

### Phase 1b — La capture automatique et la sortie complète

- session ScreenCast persistante et `restore_token` (§4.2) ;
- **mode automatique** curseur plus différence de frames (§4.3.3), calibré contre le
  corpus de §15.5 ;
- raccourci clavier global, notification persistante, fenêtre flottante (§3.3) ;
- service et interface D-Bus, famille B de la CLI (§3.4, §9.5) ;
- annotations essentielles : flèche, rectangle, texte, badge numéroté, occultation opaque,
  recadrage ;
- **recapturer une étape** et insérer une étape en cours de session ;
- exports HTML, PDF et JSON ;
- écran Diagnostic ;
- paquet `.deb` construit en CI et publié en GitHub Release.

C'est la fin de ce que la v1 appelait « Phase 1 ». Le produit est alors complet au sens du
périmètre d'origine.

### Phase 2 — V1.1

OCR local et recherche plein texte, IA locale texte, **IA vision pour texte alternatif
et titres**, détection de données sensibles, mode confidentiel, copie assainie, modèles
d'export, Flatpak sur Flathub, rapport d'accessibilité, raccourci global GSettings,
variables de projet, langue de contenu distincte de la langue d'interface.

### Phase 3 — V2

Détection de dérive (§10.6), SCORM, formats bureautiques, greffons contrôlés, imports
depuis d'autres outils, helper d'entrée privilégié optionnel (§17) si et seulement si
la demande le justifie, collaboration avec verrouillage et gestion de conflits.

---

## 17. Extension optionnelle hors paquet principal : helper d'entrée

Documentée ici pour que la décision soit tracée, **pas planifiée pour la V1**.

Un binaire séparé, `tutoclic-input-helper`, autorisé par polkit, lisant libinput et ne
transmettant que les événements de bouton de pointeur sur une socket Unix locale,
donnerait l'horodatage exact du clic et le type de bouton, donc la parité fonctionnelle
complète avec Folge.

Conditions non négociables si ce composant est un jour développé :

1. binaire séparé, dépôt séparé, revue de sécurité séparée ;
2. filtrage des codes d'événement **dans le helper**, avant toute sortie de processus,
   avec un test qui échoue si un événement clavier peut sortir ;
3. jamais installé par défaut, jamais suggéré au premier lancement ;
4. actif uniquement pendant une session de capture, arrêté avec elle ;
5. absent du Flatpak, par construction ;
6. l'interface indique visiblement quand il est actif.

Raison de ne pas le faire en V1 : il crée un canal capable de lire toutes les entrées,
ce qui contredit §2.2 et §2.3, et il rend le Flatpak impossible pour la fonctionnalité
concernée. Le moteur de §4.3.3 couvre le besoin réel sans cette contrepartie.

---

## 18. Hors périmètre

- Collaboration simultanée en temps réel.
- Stockage cloud TutoClic, sous quelque forme que ce soit.
- Application mobile.
- Enregistrement vidéo complet, et donc GStreamer dans le chemin de capture.
- Lecture du clavier, par quelque mécanisme que ce soit.
- Injection d'entrée, et donc rejeu automatique d'une procédure.
- Contournement des permissions Wayland.
- Publication automatique sur Internet.
- Compatibilité garantie avec tous les environnements Linux.
- Import des fichiers propriétaires de Folge.
- DOCX et PPTX parfaits dès la première version.
- Extension GNOME Shell, écartée sur base technique (§0.1) et non par manque de temps.
  Une extension minimale limitée à un indicateur de barre et à l'enregistrement du
  raccourci reste la seule solution complète au problème des contrôles de session (§3.3),
  et elle est écartée pour éviter la matrice de compatibilité GNOME, pas parce qu'elle
  serait impossible.
- `gtk4-layer-shell` pour maintenir la fenêtre flottante au-dessus : ne fonctionne pas sur
  GNOME Wayland (annexe A).
- Évaluation notée de la qualité du texte alternatif généré par IA : nécessaire dès que
  §10.3 devient load-bearing pour l'export accessible, donc en Phase 2, pas avant que la
  fonction existe.
- Cible de performance en 4K : §14 ne chiffre que deux écrans 1080p. Le coût du chemin
  vignette en 4K est en annexe B point 5 et sera chiffré en Phase 0 avant d'être promu en
  objectif.
- Framework de migration de schéma : remplacé par une liste ordonnée de fonctions de
  transformation (annexe C).

---

## 19. Instructions pour l'agent de développement

1. **Commencer par la Phase 0 et rien d'autre.** Produire un registre des risques et un
   ADR par décision structurante avant d'écrire du code d'application.
2. Livrer les mesures de §15.2 sous forme de chiffres, pas d'affirmations. Un critère
   sans mesure n'est pas passé.
3. Faire valider les limites techniques trouvées avant de contourner quoi que ce soit.
4. Implémenter le format de projet et ses migrations avant l'éditeur : le format est ce
   qui a une compatibilité à préserver.
5. Puis le moteur de capture, puis l'éditeur, puis les exports, puis seulement l'OCR
   et l'IA.
6. Écrire les tests d'archive malveillante en même temps que le code d'import, pas après.
7. Documenter chaque dépendance ajoutée : licence, raison, et ce qu'on ferait sans elle.
8. Ne jamais remplacer une fonction impossible sous Wayland par une solution intrusive.
   Toute limitation est remontée avec au moins une solution de repli, et affichée dans
   l'écran Diagnostic.
9. Quand une contrainte de la plateforme bloque une fonctionnalité, chercher d'abord si
   la contrainte peut devenir une meilleure conception. C'est ce qui a produit §4.3.3.

---

## Annexe A — Sources vérifiées

Les affirmations techniques de §0 s'appuient sur ces sources, consultées le 3 août 2026.

- Portée des événements du `global.stage` d'une extension GNOME Shell :
  [GNOME Discourse](https://discourse.gnome.org/t/how-to-bind-modifier-mousebutton-in-gjs/3743)
- Absence d'événements souris AT-SPI sous Wayland, et « mouse review » d'Orca cassé :
  [Fedora Project Wiki, Wayland features](https://fedoraproject.org/wiki/Wayland_features),
  [documentation Ubuntu, org.a11y.atspi.DeviceEventController](https://documentation.ubuntu.com/desktop/en/latest/reference/accessibility/dbus/org.a11y.atspi.DeviceEventController/)
- Portail GlobalShortcuts non implémenté sur GNOME :
  [spécification du portail](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html),
  [discussion Fedora](https://discussion.fedoraproject.org/t/xdg-global-keybinds-portal-in-gnome/121019)
- WebKitGTK, DMA-BUF et pilote NVIDIA :
  [Tauri, Linux Graphics Issues](https://v2.tauri.app/develop/debug/linux-graphics/),
  [tauri-apps/tauri#9394](https://github.com/tauri-apps/tauri/issues/9394),
  [bug Ubuntu webkit2gtk 2041664](https://bugs.launchpad.net/bugs/2041664)
- `cursor_mode = metadata` et `SPA_META_Cursor` :
  [documentation du portail ScreenCast](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.ScreenCast.html)
- Persistance de session et `restore_token` :
  [ashpd, PersistMode](https://bilelmoussaoui.github.io/ashpd/ashpd/desktop/enum.PersistMode.html),
  [ashpd, module screencast](https://docs.rs/ashpd/latest/ashpd/desktop/screencast/index.html)
- Portail InputCapture, déclenchement par barrière et saisie exclusive :
  [documentation du portail InputCapture](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.InputCapture.html)
- Lecture privilégiée de libinput, motif de référence :
  [showmethekey](https://github.com/AlynxZhou/showmethekey)
- Référence d'implémentation GTK4 + Rust + portail + PipeWire :
  [Kooha](https://github.com/SeaDve/Kooha)
- Impossibilité de maintenir une fenêtre au-dessus sur GNOME Wayland, retrait de
  `set_keep_above` en GTK4, et non-prise en charge de layer-shell par GNOME :
  [GNOME Discourse](https://discourse.gnome.org/t/any-way-to-set-window-always-on-top-programmatically/31579),
  [gtk4-layer-shell](https://wmww.github.io/gtk4-layer-shell/gtk4-layer-shell-GTK4-Layer-Shell.html)

## Annexe B — Points à confirmer en Phase 0

Ces points n'ont pas été vérifiés pour ce document et ne doivent pas être traités comme
acquis. Les mesures sont consignées dans `docs/phase0-results.md`.

1. ~~**Type de tampon négociable** avec `pipewire-rs` sur Mutter des versions cibles.~~
   **TRANCHÉ le 2026-08-03 : `MemFd`**, mesuré sur Ubuntu GNOME Wayland, moniteur
   2560x1440, trois exécutions identiques. Les tampons sont lisibles par le CPU, donc le
   chemin préféré de §3.1 s'applique et **GStreamer n'entre pas dans les dépendances**.
   Le repli §3.1 point 2 n'a pas à être activé et la liste de §13.1 tient telle quelle.
2. Disponibilité de `org.gnome.Shell.Introspect.GetWindows` pour une application non
   sandboxée sur GNOME 46 et 48, puis sous Flatpak. Impact si absent : nul sur les
   fonctions principales, les métadonnées concernées étant désactivées par défaut.
3. ~~Comportement exact de `SPA_META_Cursor`.~~ **TRANCHÉ NÉGATIVEMENT le 2026-08-03** :
   annoncé dans `AvailableCursorModes`, jamais attaché aux tampons. Témoin de contrôle et
   détail dans `docs/phase0-results.md` exécution 6, rapport amont dans
   `docs/upstream-mutter-cursor-meta.md`. Question historique : comportement sur les versions
   cibles, en session Wayland **et** en session X11 : fréquence de mise à jour, présence
   sur chaque frame, précision.
4. Seuils réels de détection de changement sur du contenu d'interface GNOME. Les valeurs
   de §4.3.3 sont des points de départ à calibrer, pas des mesures.
5. Coût CPU du chemin vignette plus comparaison à 10 images par seconde en 4K.
6. Volatilité de l'API du crate Typst sur la durée du projet, et coût réel du `World`
   minimal.
7. Empreinte VRAM effective d'un modèle vision 3B en Q4 avec le contexte nécessaire pour
   une capture 1080p, sur 6 Go.
8. Licence de Satty, en vue de réutiliser son modèle d'annotation plutôt que de le
   réécrire. Non vérifiée pour ce document.

---

## Annexe C — Ce qui existe déjà et que ce document réutilise

Distinction utile : une **référence** se lit, une **dépendance** se compile dans le
binaire, un **candidat** demande une vérification avant de trancher.

| Existant | Licence | Statut | Ce qu'il couvre |
|---|---|---|---|
| `ashpd` | MIT | dépendance | portails XDG : ScreenCast, Screenshot, FileChooser, Settings |
| `pipewire-rs` | MIT | dépendance | consommation du flux, `SPA_META_Cursor` |
| `gtk4-rs`, `libadwaita-rs` | LGPL-2.1+ | dépendance | interface, rendu d'annotations via Snapshot/Cairo |
| `pulldown-cmark` | MIT | dépendance | parsing CommonMark |
| `rusqlite` + FTS5 | MIT | dépendance | index de recherche plein texte |
| `image`, `fast_image_resize` | MIT/Apache-2.0 | dépendance | décodage, miniatures, redimensionnement |
| `typst`, `typst-pdf` | Apache-2.0 | dépendance | rendu PDF paginé (§9.3) |
| Tesseract | Apache-2.0 | dépendance externe | OCR (§10.4) |
| `img_hash` ou `blockhash` | MIT | dépendance | empreinte perceptuelle pour la détection de dérive (§10.6). **Ne pas écrire de hachage perceptuel maison** |
| `thiserror` | MIT/Apache-2.0 | dépendance | taxonomie d'erreurs de §2.5 |
| `proptest` | MIT/Apache-2.0 | dépendance de test | test de propriété de §15.5 |
| [Kooha](https://github.com/SeaDve/Kooha) | GPL-3.0 | **référence et code adaptable** | gestion de session ScreenCast et consommation PipeWire en GTK4 + Rust. Même licence que TutoClic, donc adaptable et pas seulement lisible |
| Satty | à vérifier | **candidat** | modèle d'annotation : flèche, rectangle, flou, texte, badges numérotés. Vérifier la licence avant de s'appuyer dessus (annexe B pt 8) |
| GStreamer `pipewiresrc` | LGPL-2.1+ | **repli conditionnel** | uniquement si la Phase 0 montre que le DMA-BUF est imposé (§3.1) |

Ce qui est délibérément **écrit à la main** plutôt que repris : le détecteur de changement
de frame (une comparaison par blocs sur vignette réduite, quelques dizaines de lignes, dont
la valeur est dans le corpus de calibration de §15.5 et non dans l'algorithme), et les
migrations de schéma, qui sont une liste ordonnée de fonctions de transformation, une par
incrément de `schemaVersion`, chacune testée sur un fichier figé. **Pas de framework de
migration** : la complexité y serait entièrement auto-infligée.

---

## Annexe D — Parallélisation de l'implémentation

Deux couloirs sont réellement indépendants après la Phase 0.

| Étape | Modules touchés | Dépend de |
|---|---|---|
| P0 validation technique | poc/ | — |
| Format de projet | store/, cli/ (famille A) | — |
| Éditeur et liste d'étapes | ui/, store/ | Format de projet |
| Moteur de capture | capture/, coords/ | P0 |
| Contrôles de session | ui/, dbus/, cli/ (famille B) | Moteur de capture |
| Annotations | annot/, coords/ | Éditeur, Format de projet |
| Exports | export/ | Format de projet |
| OCR et IA | ai/, ocr/ | Format de projet |

**Couloir A** : Format de projet → Éditeur → Annotations (séquentiel, `store/` et `ui/`
partagés).
**Couloir B** : Moteur de capture → Contrôles de session (séquentiel, dépend de P0).
**Couloir C** : Exports (indépendant dès que le format existe).

Ordre d'exécution : P0 seul d'abord. Puis A et C en parallèle. B démarre en parallèle de A
dès que P0 passe. Fusionner A et B avant les Contrôles de session.

**Conflit à surveiller :** les couloirs A et B touchent tous les deux `coords/`, A par les
annotations et B par la conversion de capture. C'est voulu, `coords/` étant le module
unique de §4.5, mais deux couloirs parallèles qui l'éditent produiront un conflit de
fusion. Écrire `coords/` en premier, dans P0, et le figer avant d'ouvrir A et B.

---

## GSTACK REVIEW REPORT

| Review | Trigger | Why | Runs | Status | Findings |
|--------|---------|-----|------|--------|----------|
| CEO Review | `/plan-ceo-review` | Scope & strategy | 0 | — | — |
| Codex Review | `/codex review` | Independent 2nd opinion | 0 | — | — |
| Eng Review | `/plan-eng-review` | Architecture & tests (required) | 1 | ISSUES_FOLDED | 17 trouvailles, 0 lacune critique |
| Design Review | `/plan-design-review` | UI/UX gaps | 0 | — | — |
| DX Review | `/plan-devex-review` | Developer experience gaps | 0 | — | — |

Détail de la revue d'ingénierie du 2026-08-03, mode SCOPE_REDUCED (Phase 1 découpée en
1a et 1b) :

| Section | Trouvailles | Résultat |
|---|---|---|
| Étape 0, défi de périmètre | 4 | fenêtre toujours-au-dessus impossible, Phase 1 découpée, réutilisations promues en dépendances, pas de framework de migration |
| 1. Architecture | 5 | 3 P1, 2 P2, toutes intégrées |
| 2. Qualité de structure | 4 | 2 P2, 2 P3, toutes intégrées |
| 3. Tests | 2 | corpus de fixtures et test de propriété ajoutés en §15.5 |
| 4. Performance | 2 | FTS5 et clé de cache `derived/` |

Couverture de test planifiée après correctifs : 22 chemins sur 22 ont un test défini, dont
1 corpus de fixtures, 1 test de propriété et 1 évaluation IA repoussée en Phase 2.
Lacunes critiques (aucun test **et** aucune gestion d'erreur **et** échec silencieux) : 0.
Les deux qui en étaient (fuite du mode confidentiel par l'index, flux mort en pleine
session) ont désormais une règle normative et un test.

**VERDICT :** ENG REVIEW PASSÉE — les 17 trouvailles sont intégrées au document, aucune
lacune critique ne subsiste. Prêt pour la Phase 0. Le document n'est pas prêt pour un
développement au-delà de la Phase 0 tant que les douze portes de §15.2 ne sont pas
franchies avec des chiffres.

**UNRESOLVED DECISIONS:**
- Voix extérieure non exécutée. Codex n'est pas installé sur cette machine et le repli par
  sous-agent est désactivé par consigne utilisateur. Ce document n'a donc reçu qu'une seule
  perspective de modèle. Pour l'obtenir : `npm install -g @openai/codex` puis relancer
  `/plan-eng-review`, ou demander explicitement un sous-agent.
- Quatre TODO proposés n'ont pas de `TODOS.md` où atterrir, le dépôt local n'existant pas
  encore : évaluation de la qualité du texte alternatif IA (Phase 2) ; extension GNOME
  minimale pour un indicateur de barre, écartée en faveur du raccourci clavier mais
  toujours la seule solution complète ; vérification de la licence de Satty ; cible de
  performance 4K absente de §14.
