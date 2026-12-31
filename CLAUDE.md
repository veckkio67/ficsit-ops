# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Vue d'ensemble

FICSIT OPS est un planificateur de chaînes de production Satisfactory. Application
**Tauri 2** : tout est côté Rust (catalogue, solveur, lecture de la partie) ; le
frontend est une page HTML unique (`dist/index.html`), sans bundler ni build JS.
L'interface ne contient **aucune donnée de jeu ni calcul**.

Depuis la version dynamique, l'application combine deux sources :

1. **Docs du jeu** (`CommunityResources/Docs/<langue>.json`, UTF-16) : catalogue
   complet et localisé, recettes alternatives incluses.
2. **Sauvegarde `.sav`** : déblocages réels, tier, usine, nœuds, générateurs.
3. **`src/data.rs`** : jeu intégré (52 articles, 41 recettes) servant de repli
   quand les Docs sont absentes.

Le bouton **SERVEUR** du panneau « Partie » ouvre une connexion SFTP vers le
serveur dédié (mot de passe + code 2FA), explore les dossiers distants et
télécharge les `.sav` dans `Saved/SaveGames/server/`. La connexion est en
lecture seule ; le mot de passe peut être mémorisé chiffré par DPAPI.

## Commandes

```bat
cargo test                                   :: 9 tests (hors tests locaux ignorés)
cargo build --release                        :: binaire target\release\ficsit-ops.exe
cargo run --release                          :: lancement (console masquée en release)
cargo tauri build                            :: installateur NSIS (tauri-cli à installer)
```

Tests qui dépendent de l'installation locale (jeu + sauvegardes) :

```bat
cargo test parse_local_save -- --ignored --nocapture     :: parseur .sav
cargo test load_local_docs  -- --ignored --nocapture     :: Docs -> catalogue
cargo test load_local_game  -- --ignored --nocapture     :: Docs + .sav -> GameState
cargo test solves_all_plans -- --ignored --nocapture     :: résout tous les plans (anti-cycle)
cargo test dump_ui_fixture  -- --ignored                 :: tools/preview/*.json
cargo test probe_remote_sftp -- --ignored --nocapture    :: connexion SFTP (SFTP_HOST/PORT/USER/PASS/OTP)
```

Aperçu navigateur (backend remplacé par des réponses JSON réelles) :

```bat
cargo test dump_ui_fixture -- --ignored
py -I tools/make_preview.py solve ironPlate
start tools\preview\preview.html
```

Capture de la fenêtre :
`powershell -ExecutionPolicy Bypass -File tools\screenshot.ps1 -Exe target\release\ficsit-ops.exe -Out tools\shot.png`

## Architecture

```
src/main.rs     AppState (docs, game, choices) + commandes Tauri
src/docs.rs     find_docs(), load() : Docs UTF-16 -> Dataset + DocsIndex
src/data.rs     Dataset actif (OnceLock), alias de clés, find_*(), machine_power()
src/sav.rs      parseur natif des .sav (en-tête, chunks, niveaux, TOC, propriétés)
src/game.rs     découverte des sauvegardes + jointure Docs/save -> GameState
src/engine.rs   solveur (build_graph_with -> totals -> Solution) + tests
src/catalog.rs  catalogue envoyé au frontend, avec état de partie
src/remote.rs   client SFTP (russh/ring) : 2FA, exploration, téléchargement, jeton DPAPI
dist/index.html UI (CSS + JS inline), onglets route / schéma / recettes
tools/          génération de la référence, icône, aperçu, capture
tests/expected.json  51 cas figés de l'ancien moteur Python
```

### Flux de démarrage

1. `main()` appelle `docs::find_docs()` puis `docs::load()` ; `load()` installe le
   `Dataset` actif via `data::set_active()`.
2. `game::latest_save()` liste les `.sav` (en-tête seul) et `game::load()` construit
   le `GameState` (schémas, recherche, recettes disponibles, bâtiments, nœuds…).
3. `get_catalog` renvoie le catalogue avec `game` inclus ; le frontend démarre
   dessus, coche « recettes débloquées seules » et résout un produit débloqué.

### Contrat de données

- Le JSON est en **camelCase** (`serde(rename_all = "camelCase")`) : `nMach`,
  `unlockedRecipes`, `installedPower`, `defaultTarget`, `outQty`… Le JS y est
  littéralement couplé.
- Les clés d'articles sont ASCII (`motor`, `HMF`, `RIP`, `EIB`, `HOR`) ; le
  français n'apparaît que dans `label`/`name`/`desc`.
- Les recettes des Docs sont stockées **par fabrication** ; elles sont converties
  en débit/minute (`quantité × 60 / durée`) et les fluides sont divisés par 1000.
- Alias obligatoires pour conserver les clés historiques de `data.rs` :
  `oreIron→ironOre`, `oreCopper→copperOre`, `stone→limestone`, `liquidOil→crudeOil`,
  `oreBauxite→bauxite`, `oreCaterium→caterium`, `reinforcedIronPlate→RIP`,
  `encasedIndustrialBeam→EIB`, `modularFrameHeavy→HMF`, `heavyOilResidue→HOR`.
- `find_recipe(out)` renvoie la recette standard (priorité : non alternative,
  non emballage/déballage, sans cycle direct).
- Plusieurs recettes par article : `data::recipes_for()`, `recipe_keys`,
  `recipe_alts`, `recipe_by_out`. Le solveur reçoit un `Picker`
  (`&dyn Fn(&str) -> Option<&'static RecipeDef>`) construit par `main::pick_recipe`.
- Cycles : `Build::req` coupe la récursion (`visiting`) et marque l'article en
  entrée externe ; `Build::mk` ne déploie pas la recette d'un article externe ;
  `depth_of` ignore les cycles résiduels. Sans ces trois gardes : stack overflow.
- `solve` clampe le tier sur `0..=9` ; `plan_summary` ignore le tier (`totals(..., 99)`).

## Parseur de sauvegarde (`sav.rs`)

Validé sur Satisfactory 1.2.6 : en-tête 14, version de sauvegarde 60.

- En-tête v14 : version, build, nom de sauvegarde, map, session, durée, date,
  éditeur, metadata mods, identifiant, partition, hash MD5 (flag int32 + 16 octets),
  creative. v13 n'a pas le nom de sauvegarde.
- Chunks : tag `0x9E2A83C1`, en-tête v1 = 48 octets / v2 = 49, tailles int32 à
  `+24/+32` (v1) ou `+25/+33` (v2), corps zlib (`flate2`).
- Corps 1.2 : taille, int32 additionnel, `FSaveObjectVersionData`, validation de
  grilles (`SaveBodyValidation`), nombre de niveaux, puis pour chaque niveau
  `nom + TOC + data`.
- Seul le niveau persistant est réellement parsé ; les sous-niveaux sont sautés
  via leurs tailles et leurs listes de références.
- TOC : `type` (0 composant / 1 acteur), chemin de classe, référence, nom
  d'instance, flags u32, puis **transformation toujours sérialisée** (10 floats)
  même si `needTransform` vaut 0.
- Data : version custom, migration, taille, payload. Payload acteur = référence
  parente + composants + propriétés UObject. Les tags de propriété sont au format
  « complete type name » (UE5 ≥ 1012) : nom, arbre de type, taille, flags,
  index/GUID optionnels, puis valeur.
- Propriétés utiles extraites : `mPurchasedSchematics`, `mUnlockedResearchTrees`,
  `mAvailableRecipes` (tableaux d'ObjectProperty), `mCurrentRecipe`,
  `mPurityOverride`, `mResourcesLeft`. Les autres types sont sautés via
  `binarySize`.
- Les nœuds de ressource n'exposent **ni type ni composant** : position et pureté
  seulement.

## Serveur dédié (`remote.rs`)

- `russh` + `ring` (pur Rust, pas d'OpenSSL natif) avec `russh-sftp` ; les
  commandes Tauri sont `async` et prennent le `tokio::sync::Mutex<Option<Remote>>`
  de `AppState`.
- Authentification : `authenticate_password`, puis si le serveur l'exige
  keyboard-interactive pour le code 2FA ; dernier recours mot de passe + code
  concaténé. Les prompts sont triés par mots-clés (password / code / otp).
- Clé d'hôte épinglée : `check_server_key` relève l'empreinte SHA256 et la
  compare à celle du jeton. Sans empreinte connue, la connexion est refusée et
  renvoie `RemoteError { code:"trust", fingerprint }` ; le frontend affiche
  l'empreinte puis rappelle `server_connect` avec `trust`.
- Jeton : `%APPDATA%\com.veckio.ficsit-ops\server.json`, mot de passe chiffré par
  `CryptProtectData` (DPAPI, `CRYPTPROTECT_UI_FORBIDDEN`, entropie nulle) et
  encodé base64. `server_forget` supprime le fichier. Rien en clair.
- `server_discover` : parcours borné (600 dossiers, profondeur 7), lancé depuis
  le dossier personnel ou le dernier dossier mémorisé, plafonné à 120 s.
- `server_auto` : connexion automatique au démarrage si un serveur et un jeton
  sont mémorisés (mot de passe DPAPI, aucun 2FA demandé). Réutilise la session
  ouverte, parcourt le dossier mémorisé (sinon le dossier personnel) et renvoie
  la liste triée des `.sav`. Ne bloque pas le démarrage : le frontend l'appelle
  après le premier rendu et ignore silencieusement les échecs.
- `server_download` : écrit dans `SaveGames\server\` (dossier vu par
  `list_saves`), vérifie `sav::read_header` avant de garder le fichier et
  mémorise le dossier distant parent. Taille max 512 Mo.
- Erreurs sérialisées `{ code, message, fingerprint? }` avec les codes `trust`,
  `password`, `auth`, `otp`, `network`, `io`.

## Frontend (`dist/index.html`)

- Fichier unique, CSS + JS inline, aucune étape de build. Ne jamais y dupliquer
  des données ou calculs : le backend reste la source de vérité.
- `state = { tier, tab, current, game, choices, filterUnlocked, saves }` ;
  `solveArgs()` ajoute `choices` et `filter` à chaque appel.
- Panneau « Partie » (`#gamepanel`) : sauvegarde détectée, tier, compteurs,
  usine, nœuds purs/normaux/impurs, puissance installée/estimée, sélecteur de
  sauvegarde, case « recettes débloquées seules », bouton rafraîchir.
- `#autosrv` (vue route) : bannière de connexion automatique au serveur
  (`server_auto`), affiche la sauvegarde distante la plus récente et un bouton
  « TÉLÉCHARGER ET CHARGER » (`server_download` puis `load_save`, puis
  `reloadCatalog()`). Masquée si aucun serveur n'est mémorisé ou en cas d'échec.
- Panneau « RECETTES UTILISÉES » dans la vue schéma : un `<select>` par article
  ayant plusieurs recettes débloquées ; la valeur est une **clé de recette**
  (`Recipe_*_C`), envoyée dans `choices`.
- Fenêtre serveur (`#srvModal`) : état `SRV = { view, listing, scan, busy }`,
  formulaire de connexion, carte de confiance d'empreinte, explorateur distant
  et bouton télécharger. Tout texte venu du serveur passe par `esc()` avant
  `innerHTML` (noms de fichiers, chemins, hôte, utilisateur, empreinte).
- `tools/make_preview.py` est fragile : il injecte un stub `window.__TAURI__`
  avant le marqueur `<script>` + `/* ====...` et remplace la chaîne exacte
  `render(state.current);` + `switchTab('route');` dans `boot()`. Modifier ces
  lignes casse l'aperçu.
- `tools/preview/` est gitignoré (artefacts).

## Modifier les données

- **Catalogue** : il vient des Docs du jeu ; ne pas éditer `data.rs` pour ajouter
  une recette. `data.rs` ne sert que de repli et de source des tiers/plans.
- **Plans / textes éditoriaux** : `data.rs` (`TIERS`, `PLANS`). Les plans dont la
  recette n'existe pas sont filtrés ; les clés doivent respecter les alias.
- **Référence Python historique** : après modification des recettes intégrées,
  `py -I tools/gen_expected.py` puis `cargo test` (tolérance relative 1e-9,
  51 cas).
- Le test `data_integrity` vérifie les compteurs du jeu intégré (52 items,
  41 recettes, 10 raws, 10 tiers, 23 plans) : les mettre à jour si `data.rs` change.

## Notes de build / limites

- `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` : pas de
  console en release ; `cargo run` en debug affiche les erreurs de démarrage.
- Profil release : `lto`, `strip`, `codegen-units = 1`, `panic = "abort"`.
- `russh` est compilé avec le backend `ring` (pas d'OpenSSL, cmake ni NASM) ;
  features limitées à AES-CTR/CBC, SHA-1, RSA, ECDSA pour rester compatible
  avec les serveurs OpenSSH/Go.
- La version est dupliquée dans `Cargo.toml` et `tauri.conf.json` (1.2.0).
- Une seule fenêtre (`label: "main"`), permissions `core:default`, CSP nulle.
- Limites assumées : pas de type de ressource par nœud (seulement pureté +
  position), stocks comptés en bâtiments, sur/sous-cadence non modélisée,
  télémétrie temps réel non incluse (FRM non requis), format validé sur 1.2.6.
