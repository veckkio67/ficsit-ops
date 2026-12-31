//! FICSIT OPS — planificateur d'automatisation Satisfactory.
//!
//! Application Tauri : le backend Rust porte toutes les donnees et le solveur,
//! le frontend (dist/index.html) n'est qu'un rendu.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod data;
mod docs;
mod engine;
mod game;
mod remote;
mod sav;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use tauri::State;

struct AppState {
    docs: Option<docs::DocsIndex>,
    game: Mutex<Option<game::GameState>>,
    /// choix utilisateur : article -> classe de recette
    choices: Mutex<HashMap<String, String>>,
    /// session SFTP ouverte vers le serveur dédié
    remote: tokio::sync::Mutex<Option<remote::Remote>>,
}

fn allowed_recipe(game: Option<&game::GameState>, filter: bool, idx: usize) -> bool {
    match game {
        Some(g) if filter => g.has_recipe(data::recipe_key(idx)),
        _ => true,
    }
}

/// Choisit la recette d'un article : choix utilisateur, puis standard
/// debloquee, puis premiere debloquee, puis standard.
fn pick_recipe(
    item: &str,
    game: Option<&game::GameState>,
    filter: bool,
    choices: &HashMap<String, String>,
) -> Option<&'static data::RecipeDef> {
    let ds = data::dataset();
    if let Some(key) = choices.get(item) {
        if let Some(i) = data::recipe_index_by_key(key) {
            if allowed_recipe(game, filter, i) {
                return ds.recipes.get(i);
            }
        }
    }
    let idxs = ds.recipe_by_out.get(item)?;
    if let Some(g) = game.filter(|_| filter) {
        if let Some(i) = idxs
            .iter()
            .copied()
            .find(|&i| !data::recipe_is_alt(i) && g.has_recipe(data::recipe_key(i)))
        {
            return ds.recipes.get(i);
        }
        if let Some(i) = idxs.iter().copied().find(|&i| g.has_recipe(data::recipe_key(i))) {
            return ds.recipes.get(i);
        }
        return None;
    }
    idxs.iter()
        .copied()
        .find(|&i| !data::recipe_is_alt(i))
        .or_else(|| idxs.first().copied())
        .and_then(|i| ds.recipes.get(i))
}

fn load_latest_valid(idx: &docs::DocsIndex) -> Option<game::GameState> {
    for entry in game::list_saves() {
        let path = PathBuf::from(&entry.path);
        if let Ok(g) = game::load(&path, idx) {
            return Some(g);
        }
    }
    None
}

#[tauri::command]
fn get_catalog(state: State<'_, AppState>) -> catalog::Catalog {
    let game = state.game.lock().unwrap();
    catalog::catalog(game.as_ref())
}

#[tauri::command]
fn solve(
    state: State<'_, AppState>,
    out: String,
    rate: f64,
    tier: i64,
    choices: Option<HashMap<String, String>>,
    filter: Option<bool>,
) -> Result<engine::Solution, String> {
    if !rate.is_finite() || rate <= 0.0 {
        return Err("débit cible invalide".into());
    }
    let game = state.game.lock().unwrap();
    let filter = filter.unwrap_or(game.is_some());
    let empty = HashMap::new();
    let choices = choices.as_ref().unwrap_or(&empty);
    let target = pick_recipe(&out, game.as_ref(), filter, choices);
    if target.is_none() && data::find_raw(&out).is_none() {
        return Err(if game.is_some() && filter {
            format!("recette non débloquée : {out}")
        } else {
            format!("produit inconnu : {out}")
        });
    }
    let pick = |item: &str| pick_recipe(item, game.as_ref(), filter, choices);
    Ok(engine::solution_with(&out, rate, tier.clamp(0, 9), &pick))
}

#[tauri::command]
fn plan_summary(
    state: State<'_, AppState>,
    out: String,
    qty: f64,
) -> Result<engine::PlanSummary, String> {
    if !qty.is_finite() || qty <= 0.0 {
        return Err("plan invalide".into());
    }
    let game = state.game.lock().unwrap();
    let choices = state.choices.lock().unwrap().clone();
    let pick = |item: &str| pick_recipe(item, game.as_ref(), false, &choices);
    if pick_recipe(&out, game.as_ref(), false, &choices).is_none() && data::find_raw(&out).is_none() {
        return Err(format!("produit inconnu : {out}"));
    }
    Ok(engine::plan_summary_with(&out, qty, &pick))
}

#[tauri::command]
fn list_saves() -> Vec<game::SaveEntry> {
    game::list_saves()
}

#[tauri::command]
fn load_save(state: State<'_, AppState>, path: String) -> Result<game::GameState, String> {
    let docs = state.docs.as_ref().ok_or("Docs du jeu introuvables")?;
    let p = PathBuf::from(&path);
    if p.extension().map(|x| x != "sav").unwrap_or(true) {
        return Err("fichier de sauvegarde attendu (.sav)".into());
    }
    let g = game::load(&p, docs)?;
    *state.game.lock().unwrap() = Some(g.clone());
    Ok(g)
}

#[tauri::command]
fn refresh_save(state: State<'_, AppState>) -> Result<game::GameState, String> {
    let docs = state.docs.as_ref().ok_or("Docs du jeu introuvables")?;
    let current = state
        .game
        .lock()
        .unwrap()
        .as_ref()
        .map(|g| PathBuf::from(&g.save_path));
    // Sur une sauvegarde automatique, on suit la plus recente ; sur une
    // sauvegarde choisie manuellement, on la conserve.
    let follow_latest = current
        .as_ref()
        .map(|p| p.file_name().map(|n| n.to_string_lossy().contains("autosave")).unwrap_or(true))
        .unwrap_or(true);
    let target = if follow_latest {
        game::latest_save().or(current).filter(|p| p.is_file())
    } else {
        current.filter(|p| p.is_file())
    };
    let g = match target {
        Some(p) => game::load(&p, docs)
            .or_else(|_| load_latest_valid(docs).ok_or("aucune sauvegarde lisible".to_string()))?,
        None => load_latest_valid(docs).ok_or("aucune sauvegarde lisible")?,
    };
    *state.game.lock().unwrap() = Some(g.clone());
    Ok(g)
}

#[tauri::command]
fn get_game_state(state: State<'_, AppState>) -> Option<game::GameState> {
    state.game.lock().unwrap().clone()
}

#[tauri::command]
fn set_choices(state: State<'_, AppState>, choices: HashMap<String, String>) {
    *state.choices.lock().unwrap() = choices;
}

// ------------------------------------------------------------ serveur (SFTP)

#[tauri::command]
fn server_config() -> remote::ServerView {
    remote::view()
}

fn listing(remote: &remote::Remote, path: String, entries: Vec<remote::RemoteEntry>, token_saved: bool) -> remote::ServerListing {
    remote::ServerListing {
        host: remote.host.clone(),
        port: remote.port,
        user: remote.user.clone(),
        fingerprint: remote.fingerprint.clone(),
        path,
        home: remote.home.clone(),
        token_saved,
        entries,
    }
}

#[tauri::command]
async fn server_connect(
    state: State<'_, AppState>,
    host: String,
    port: u16,
    user: String,
    password: Option<String>,
    otp: Option<String>,
    remember: Option<bool>,
    trust: Option<String>,
) -> Result<remote::ServerListing, remote::RemoteError> {
    let host = host.trim().to_string();
    let user = user.trim().to_string();
    if host.is_empty() || user.is_empty() {
        return Err(remote::RemoteError::new("network", "hôte et utilisateur requis"));
    }
    let password = match password.filter(|p| !p.is_empty()) {
        Some(p) => p,
        None => remote::saved_password()
            .map_err(remote::RemoteError::from)?
            .ok_or_else(|| {
                remote::RemoteError::new("password", "mot de passe ou jeton de connexion requis")
            })?,
    };
    let otp = otp.unwrap_or_default();
    let remember = remember.unwrap_or(true);

    let saved = remote::view();
    let expected = trust.clone().or(saved.fingerprint.clone());
    let remote = remote::connect(
        &host,
        port,
        &user,
        &password,
        &otp,
        expected.as_deref(),
        false,
    )
    .await?;

    let start = saved
        .remote_dir
        .clone()
        .filter(|d| !d.trim().is_empty())
        .unwrap_or_else(|| remote.home.clone());
    let (path, entries) = match remote.list(&start).await {
        Ok(list) => (start, list),
        Err(_) => (remote.home.clone(), remote.list(&remote.home).await?),
    };

    let token_saved = if remember {
        remote::remember(
            &remote.host,
            remote.port,
            &remote.user,
            Some(&password),
            Some(&remote.fingerprint),
            None,
        )
        .is_ok()
    } else {
        false
    };

    let out = listing(&remote, path, entries, token_saved);
    if let Some(mut old) = state.remote.lock().await.take() {
        old.close().await;
    }
    *state.remote.lock().await = Some(remote);
    Ok(out)
}

#[tauri::command]
async fn server_list(
    state: State<'_, AppState>,
    path: String,
) -> Result<remote::ServerListing, remote::RemoteError> {
    let guard = state.remote.lock().await;
    let remote = guard.as_ref().ok_or_else(|| {
        remote::RemoteError::new("network", "aucune connexion au serveur — reconnecte-toi")
    })?;
    let target = if path.trim().is_empty() { remote.home.clone() } else { path };
    let entries = remote.list(&target).await?;
    Ok(listing(remote, target, entries, false))
}

#[tauri::command]
async fn server_discover(state: State<'_, AppState>) -> Result<remote::ServerScan, remote::RemoteError> {
    let guard = state.remote.lock().await;
    let remote = guard.as_ref().ok_or_else(|| {
        remote::RemoteError::new("network", "aucune connexion au serveur — reconnecte-toi")
    })?;
    let start = remote::view()
        .remote_dir
        .filter(|d| !d.trim().is_empty())
        .unwrap_or_else(|| remote.home.clone());
    match tokio::time::timeout(std::time::Duration::from_secs(120), remote.discover(&start)).await {
        Err(_) => Err(remote::RemoteError::new(
            "io",
            "recherche des sauvegardes interrompue (délai dépassé) — précise le dossier distant",
        )),
        Ok(r) => r,
    }
}

#[tauri::command]
async fn server_download(
    state: State<'_, AppState>,
    path: String,
) -> Result<remote::Downloaded, remote::RemoteError> {
    let guard = state.remote.lock().await;
    let remote = guard.as_ref().ok_or_else(|| {
        remote::RemoteError::new("network", "aucune connexion au serveur — reconnecte-toi")
    })?;
    remote.download(&path).await
}

/// Connexion automatique au démarrage : réutilise le jeton DPAPI, sans mot de
/// passe ni 2FA, puis liste les `.sav` du dossier mémorisé.
#[tauri::command]
async fn server_auto(state: State<'_, AppState>) -> Result<remote::AutoServer, remote::RemoteError> {
    let mut guard = state.remote.lock().await;
    if guard.is_none() {
        let saved = remote::view();
        if saved.host.trim().is_empty() {
            return Ok(remote::AutoServer::disabled("aucun serveur mémorisé"));
        }
        let password = match remote::saved_password()? {
            Some(p) => p,
            None => {
                return Ok(remote::AutoServer::disabled(
                    "aucun jeton de connexion enregistré",
                ))
            }
        };
        let remote = remote::connect(
            &saved.host,
            saved.port,
            &saved.user,
            &password,
            "",
            saved.fingerprint.as_deref(),
            false,
        )
        .await?;
        *guard = Some(remote);
    }
    let remote = guard.as_ref().expect("session ouverte");

    let saved = remote::view();
    let dir = saved.remote_dir.filter(|d| !d.trim().is_empty());
    let (entries, scanned_dirs, truncated, root) = match dir {
        Some(d) => {
            let scan = remote.discover(&d).await?;
            (scan.entries, scan.scanned_dirs, scan.truncated, d)
        }
        None => {
            let list = remote.list(&remote.home).await?;
            (list, 1, false, remote.home.clone())
        }
    };
    let mut entries: Vec<remote::RemoteEntry> = entries
        .into_iter()
        .filter(|e| !e.is_dir && e.name.to_lowercase().ends_with(".sav"))
        .collect();
    entries.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));

    Ok(remote::AutoServer {
        connected: true,
        host: remote.host.clone(),
        port: remote.port,
        user: remote.user.clone(),
        fingerprint: remote.fingerprint.clone(),
        remote_dir: root,
        entries,
        scanned_dirs,
        truncated,
        reason: None,
    })
}

#[tauri::command]
async fn server_disconnect(state: State<'_, AppState>) -> Result<(), String> {
    if let Some(mut remote) = state.remote.lock().await.take() {
        remote.close().await;
    }
    Ok(())
}

#[tauri::command]
fn server_forget() -> Result<(), String> {
    remote::forget()
}

fn main() {
    let docs_idx = match docs::find_docs() {
        Some(p) => match docs::load(&p) {
            Ok(idx) => Some(idx),
            Err(e) => {
                eprintln!("Docs du jeu non chargées ({e}) — repli sur les données intégrées.");
                None
            }
        },
        None => {
            eprintln!("Docs du jeu introuvables — repli sur les données intégrées.");
            None
        }
    };
    let initial_game = docs_idx.as_ref().and_then(load_latest_valid);
    let state = AppState {
        docs: docs_idx,
        game: Mutex::new(initial_game),
        choices: Mutex::new(HashMap::new()),
        remote: tokio::sync::Mutex::new(None),
    };

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_catalog,
            solve,
            plan_summary,
            list_saves,
            load_save,
            refresh_save,
            get_game_state,
            set_choices,
            server_config,
            server_connect,
            server_list,
            server_discover,
            server_download,
            server_auto,
            server_disconnect,
            server_forget
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de FICSIT OPS");
}
