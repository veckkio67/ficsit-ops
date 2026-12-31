# FICSIT OPS — version Rust / Tauri

Planificateur d'automatisation pour **Satisfactory**, réécrit en Rust.
Le backend porte toutes les données de jeu et le solveur ; l'interface
est une page HTML unique affichée dans une fenêtre native par Tauri.

## Fonctionnalités

- **Partie détectée** : lit la dernière sauvegarde (`%LOCALAPPDATA%\FactoryGame\Saved\SaveGames`)
  et affiche session, date, temps de jeu, tier courant, schémas achetés,
  recherches MAM, nœuds (pureté), usine existante, générateurs et stockages.
- **Feuille de route** : les 10 Tiers, déblocages, phases de l'ascenseur spatial,
  plans prioritaires avec coût machines / énergie déjà calculé.
- **Schéma de production** : choix du produit final et du débit cible, résolution
  complète de l'arbre de recettes (machines, ratios, matières premières,
  sous-produits, entrées externes, puissance totale). Seules les recettes
  débloquées dans la partie sont proposées par défaut.
- **Recettes alternatives** : les Docs du jeu fournissent les 109 alternatives ;
  un sélecteur permet de choisir la recette utilisée pour chaque étape.
- **Base de recettes** : toutes les recettes de production issues des Docs,
  groupées par bâtiment, avec cadence de référence et état de déblocage.
- **Serveur dédié** : le bouton **SERVEUR** ouvre une fenêtre de connexion SFTP
  (mot de passe + code 2FA facultatif), explore les dossiers distants, cherche
  les `.sav` et les télécharge dans la partie locale. Un **jeton de connexion**
  chiffré par Windows (DPAPI) évite de ressaisir le mot de passe. Au démarrage,
  l'app se connecte automatiquement si un jeton est mémorisé et propose la
  sauvegarde distante la plus récente (bannière « TÉLÉCHARGER ET CHARGER »).

## Sources de données

| Source | Contenu | Usage |
|---|---|---|
| `CommunityResources/Docs/<langue>.json` | 155 articles, 268 recettes de production (109 alternatives), 216 schémas, 575 bâtiments | catalogue, libellés, puissances, tiers |
| `Saved/SaveGames/<steamid>/*.sav` | schémas achetés, recherche, recettes disponibles, bâtiments, `mCurrentRecipe`, nœuds, générateurs, stocks | état réel de la partie |
| serveur dédié (SFTP) | save officielle de la partie multijoueur | téléchargée dans `Saved/SaveGames/server/` |
| `src/data.rs` | 52 articles, 41 recettes, tiers et plans éditoriaux | repli si les Docs sont absentes |

Le `.sav` est un **instantané de la dernière sauvegarde**, pas un flux temps réel.
Sans mod, le rafraîchissement suit les autosaves (toutes les ~5 min).

## Architecture

```
src/
  data.rs      Dataset actif (Docs ou repli intégré), alias de clés, accès
  docs.rs      lecture des Docs du jeu (UTF-16) -> catalogue complet
  sav.rs       parseur natif : en-tête v13/v14, chunks zlib, niveaux, TOC, propriétés UE
  game.rs      jointure Docs + sauvegarde -> GameState, découverte des sauvegardes
  engine.rs    solveur : build_graph(), totals(), assemblage JSON + tests
  catalog.rs   catalogue envoyé au frontend (recettes, machines, plans, partie)
  remote.rs    client SFTP (russh/ring) : 2FA, exploration, téléchargement, jeton DPAPI
  main.rs      application Tauri, état partagé et commandes
dist/
  index.html   interface (aucune donnée ni calcul en dur : tout vient de Rust)
tools/
  gen_expected.py  régénère la référence Python historique
  make_icon.py     génère icons/icon.ico (hexagone FICSIT)
  make_preview.py  aperçu navigateur à partir des données réelles
  screenshot.ps1   capture la fenêtre de l'app
tests/
  expected.json  51 cas de référence de l'ancien moteur Python
```

Les commandes exposées au frontend :

| Commande | Rôle |
|---|---|
| `get_catalog` | articles, recettes, machines, tiers, plans + état de partie |
| `solve` | graphe complet, filtré par les déblocages et les recettes choisies |
| `plan_summary` | coût « à terme » d'un plan |
| `list_saves` | sauvegardes détectées (en-tête seul) |
| `load_save` | charge une sauvegarde choisie |
| `refresh_save` | recharge la plus récente (autosave) |
| `get_game_state` | état de partie courant |
| `set_choices` | mémorise les recettes alternatives choisies |
| `server_config` | paramètres du serveur mémorisés (sans le mot de passe) |
| `server_auto` | connexion automatique au démarrage (jeton DPAPI) et liste des `.sav` |
| `server_connect` | connexion SFTP (mot de passe + 2FA), empreinte de clé, liste |
| `server_list` | contenu d'un dossier distant |
| `server_discover` | recherche bornée des `.sav` sur le serveur |
| `server_download` | télécharge un `.sav` dans `SaveGames/server` et vérifie l'en-tête |
| `server_disconnect` | ferme la session SFTP |
| `server_forget` | supprime le jeton et les paramètres du serveur |

## Prérequis

- Rust stable avec la cible MSVC (installé : 1.100).
- WebView2 (préinstallé sur Windows 11).
- Pour un installateur : `cargo install tauri-cli --version "^2"`.

## Lancer

Le plus simple : double-cliquer sur **`lancer.bat`** (compile au premier lancement,
puis ouvre l'application).

```bat
cargo run --release
```

Pour un installateur NSIS :

```bat
cargo tauri build
```

## Vérifier

```bat
cargo test
```

9 tests couvrent les données intégrées, le moteur, les dates et le module
serveur (noms de fichiers, DPAPI, réponses 2FA, choix de la sauvegarde la plus récente). Cinq tests supplémentaires
lisent l'installation locale (Docs + sauvegarde) ou un serveur distant :

```bat
cargo test parse_local_save -- --ignored --nocapture
cargo test load_local_docs -- --ignored --nocapture
cargo test load_local_game -- --ignored --nocapture
cargo test solves_all_plans -- --ignored --nocapture
cargo test probe_remote_sftp -- --ignored --nocapture   :: connexion SFTP (variables SFTP_*)
```

Pour régénérer la référence Python historique après une modification des
recettes intégrées :

```bat
py -I tools/gen_expected.py
cargo test
```

## Aperçu navigateur

```bat
cargo test dump_ui_fixture -- --ignored
py -I tools/make_preview.py solve ironPlate
start tools\preview\preview.html
```

La capture de fenêtre :

```bat
powershell -ExecutionPolicy Bypass -File tools\screenshot.ps1 ^
  -Exe target\release\ficsit-ops.exe -Out tools\shot.png
```

## Serveur dédié (SFTP)

Le bouton **SERVEUR** (panneau « Partie ») ouvre une fenêtre de connexion :

1. hôte, port, utilisateur, mot de passe et code 2FA (TOTP) ;
2. le code n'est demandé qu'à l'ouverture d'une session : une fois connecté,
   explorer, chercher les `.sav` et télécharger ne le redemandent pas
   (SSH/SFTP n'a pas de session persistante : un redémarrage de l'app exige un
   nouveau code) ;
3. à la première connexion, l'empreinte SHA256 de la clé d'hôte est affichée et
   doit être acceptée ; elle est ensuite vérifiée à chaque connexion (épinglage,
   trust on first use) ;
4. la case « Enregistrer un jeton » chiffre le mot de passe avec DPAPI Windows
   dans `%APPDATA%\com.veckio.ficsit-ops\server.json` — aucun secret en clair ;
5. **CHERCHER LES .SAV** parcourt les dossiers distants à partir du dossier
   personnel (600 dossiers max, 7 niveaux) et liste les sauvegardes trouvées ;
6. **TÉLÉCHARGER** copie le `.sav` dans `SaveGames\server\`, vérifie son en-tête,
   puis le charge comme une partie locale.

Hôte, port, utilisateur et dernier dossier distant sont mémorisés ; le mot de
passe n'est conservé que si la case est cochée. **OUBLIER LE JETON** supprime le
fichier de configuration. La connexion est en lecture seule : rien n'est envoyé
ni modifié sur le serveur.

Test manuel (sans passer par l'interface) :

```bat
set SFTP_HOST=amp.exemple.org
set SFTP_PORT=2225
set SFTP_USER=moncompte
set SFTP_PASS=motdepasse
set SFTP_OTP=123456
cargo test probe_remote_sftp -- --ignored --nocapture
```

`SFTP_TRUST=SHA256:...` accepte l'empreinte à la première connexion.

## Limites connues

- Le `.sav` ne contient pas le **type de ressource** d'un nœud (seulement
  position et pureté) : le panneau compte les nœuds purs/normaux/impurs, sans
  les typer.
- Les **stocks** sont comptés en nombre de bâtiments, pas en quantités.
- Le sur/sous-cadence et les Somersloops ne sont pas modélisés.
- Le format de sauvegarde est validé sur Satisfactory 1.2.6 (en-tête 14,
  version de sauvegarde 60) ; un changement de format fera échouer la lecture
  avec un message explicite.
- La télémétrie temps réel (production instantanée) nécessiterait le mod
  Ficsit Remote Monitoring, volontairement non requis.
- Serveur dédié : lecture et téléchargement seulement (pas d'envoi de
  sauvegarde) ; authentification par mot de passe + code 2FA, pas par clé SSH ;
  le serveur doit exposer un SFTP joignable depuis le PC.
