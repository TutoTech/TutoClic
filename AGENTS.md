# AGENTS.md — Contrat de développement de `TutoClic`

> **Source unique de vérité** pour tous les agents IA (`Architecte`, `Codeur`, `Relecteur`) et les humains intervenant sur `TutoTech/TutoClic`.
>
> **Règles d'or :**
> 1. **Toujours en français** : commits, descriptions de PR, commentaires de revue et documentation.
> 2. **Mode 100 % non-interactif** : toutes les commandes ci-dessous tournent sans prompt utilisateur ni mode `watch`.
> 3. **Zéro secret en clair** : jamais de clé/token dans le code ou les logs.

---

## 1. Vue d'ensemble & Stack technique

* **Description :** Application bureau Linux native (clone libre de Folge pour créer des guides pas à pas à partir de captures d'écran), écrite en Rust + GTK4.
* **Branche principale :** `main` (spécification d'architecture de référence dans `SPEC.md`).
* **Stack :** Rust (Cargo workspace dans `crates/`, MSRV `1.86` vérifié en CI), GTK4, PipeWire / Wayland / X11.
* **UI :** Application bureau GTK4 native — **pas d'interface web** (`playwright-mcp` non applicable sur ce dépôt).
* **CI :** `.github/workflows/ci.yml` (tests sans dépendance système pour `tutoclic-coords`, MSRV 1.86, `rustfmt`, `clippy -D warnings`, `proptest`).

---

## 2. Cartographie du dépôt

```text
.
├── Cargo.toml, Cargo.lock    # Workspace Rust (MSRV déclaré dans Cargo.toml)
├── crates/                   # Crates du workspace (ex. tutoclic-coords, …)
├── docs/                     # Documentation technique
├── SPEC.md                   # Spécification produit et architecture
├── .github/workflows/ci.yml  # Pipeline CI [PROTÉGÉ]
└── AGENTS.md                 # Ce fichier [PROTÉGÉ]
```

* **Dossiers générés (NE PAS commiter) :** `target/`.

---

## 3. Commandes canoniques (Non-interactives & Locales d'abord)

> **Économie de minutes GitHub Actions :** valider **100 % des vérifications Cargo en local** avant tout `git push`. Si `cargo`/`rustc` n'est pas installé dans le runner distant, basculer le ticket en `Blocked` en précisant le prérequis manquant.

| Étape | Commande exacte | Notes |
|---|---|---|
| **Formatage (check)** | `cargo fmt --all -- --check` | Correction : `cargo fmt --all` |
| **Linter (Clippy)** | `RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets -- -D warnings` | `0` warning toléré |
| **Tests ciblés (`coords`)** | `cargo test -p tutoclic-coords` | Doit tourner sans bureau ni PipeWire (`SPEC.md §16`) |
| **Tests de propriété** | `PROPTEST_CASES=20000 cargo test -p tutoclic-coords` | Identique à la CI |
| **Tests complets** | `cargo test --workspace` | Obligatoire avant tout push |
| **Build de vérification** | `cargo check --workspace --all-targets` | Vérifie la compilation complète |

---

## 4. Conventions Rust, Garde-fous & Rôles Multica

* **Qualité Rust :** idiomatique, gestion d'erreurs propre (`Result`/`thiserror`/`anyhow`), pas d'`unsafe` sans commentaire `// SAFETY:` justifié dans la spec, tests couvrant cas nominal + limites + erreurs.
* **Fichiers protégés (modification interdite sans autorisation explicite dans la spec) :** `.github/workflows/*`, `AGENTS.md`, `SPEC.md`, `Cargo.toml` (MSRV / nouvelles crates non validées).
* **Anti-contournement (*Anti-Reward-Hacking*) :**
  * Interdiction absolue d'ajouter `#[allow(clippy::...)]`, `#[allow(warnings)]` ou `#[ignore]` pour masquer un défaut.
  * Interdiction de supprimer ou d'affaiblir un test existant ou de réduire `PROPTEST_CASES`.
* **Git & PR :**
  * Worktree isolé, branche `feat/<ticket-id>-<slug>` ou `fix/<ticket-id>-<slug>`, jamais de push direct sur `main`, jamais de `git push --force` (`--force-with-lease` uniquement après rebase).
  * Commits *Conventional Commits* en français ; PR `< 400` lignes de diff hors `Cargo.lock` ; inclure `Closes <TICKET-ID>`.
* **Issues GitHub :** un agent qui crée une issue (`gh issue create`, API) suit le formulaire de son type dans `.github/ISSUE_TEMPLATE/` (`bug.yml`, `evolution.yml` ou `entretien.yml`) : mêmes étiquettes (`labels`), et chaque rubrique obligatoire sous un titre `### <label exact>`. Pour une liste, recopier une des options telle quelle. Une rubrique dont l'information manque reste vide : l'import Multica marque alors le ticket `a-completer`.
* **Rôles Multica :**
  * **`Architecte` (Spec) :** lit `AGENTS.md` + `SPEC.md`, vérifie le respect du MSRV `1.86` et l'isolation de `tutoclic-coords`, rédige la spec sans modifier de code.
  * **`Codeur` (Build) :** code en worktree isolé, exécute toute la Section 3 en local (max 5 essais sinon `Blocked`), ouvre la PR. Ne fusionne jamais.
  * **`Relecteur` (Code Review & Merge auto) :** aucun commit de code, vérifie CI verte + diff des tests + absence de `#[allow(...)]` abusifs, publie `[Review #N/3]`. Si `≥ 1 [Blocker]` et `N < 3` → `Build` ; si `N >= 3` → `Blocked` ; si `0 [Blocker]` et CI verte → `gh pr merge --squash --delete-branch` (webhook GitHub → `Done`).

---

## 5. Pièges connus (*Gotchas*)

* **MSRV 1.86 :** ne pas utiliser d'API Rust stabilisée après la 1.86 (le job CI `msrv` casserait même si `stable` passe).
* **`tutoclic-coords` sans dépendance système :** cette crate ne doit jamais dépendre de GTK4, Wayland, X11 ni PipeWire (`SPEC.md §16`).
* **`RUSTFLAGS="-D warnings"` :** tout warning de compilation fait échouer la CI.
