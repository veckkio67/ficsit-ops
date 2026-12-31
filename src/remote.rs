//! Connexion au serveur dédié en SFTP.
//!
//! Gère l'authentification (mot de passe + code 2FA), l'exploration des
//! dossiers distants, le téléchargement des `.sav` dans la liste locale, et
//! l'enregistrement d'un « jeton » de connexion chiffré par DPAPI
//! (`%APPDATA%\com.veckio.ficsit-ops\server.json`).
//!
//! L'empreinte de la clé d'hôte est épinglée (trust on first use) : elle est
//! mémorisée au premier accord et vérifiée à chaque connexion.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use base64::engine::general_purpose::{STANDARD as B64, STANDARD_NO_PAD as B64_NOPAD};
use base64::Engine as _;
use russh::client;
use russh::keys::PublicKeyOrCertificate;
use russh_sftp::client::SftpSession;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const AUTH_TIMEOUT: Duration = Duration::from_secs(30);
const IO_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_SAVE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_SCAN_DIRS: usize = 600;
const MAX_SCAN_DEPTH: usize = 7;

// ------------------------------------------------------------------ erreurs

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RemoteError {
    /// `trust` : empreinte inconnue ou changée ; `auth` : refus d'identifiants ;
    /// `password` : aucun jeton ni mot de passe ; `network` ; `io`.
    pub code: String,
    pub message: String,
    pub fingerprint: Option<String>,
}

impl RemoteError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: message.into(), fingerprint: None }
    }
    fn trust(message: impl Into<String>, fp: Option<String>) -> Self {
        Self { code: "trust".into(), message: message.into(), fingerprint: fp }
    }
}

impl From<String> for RemoteError {
    fn from(message: String) -> Self {
        RemoteError::new("io", message)
    }
}

// ------------------------------------------------------------- structures vues

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ServerView {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub remote_dir: Option<String>,
    pub fingerprint: Option<String>,
    pub has_token: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RemoteEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<i64>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ServerListing {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub fingerprint: String,
    pub path: String,
    pub home: String,
    pub token_saved: bool,
    pub entries: Vec<RemoteEntry>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ServerScan {
    pub root: String,
    pub entries: Vec<RemoteEntry>,
    pub scanned_dirs: usize,
    pub truncated: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Downloaded {
    pub local_path: String,
    pub file_name: String,
    pub size: u64,
    pub save_name: String,
    pub session_name: String,
}

/// Résultat de la connexion automatique au démarrage.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AutoServer {
    pub connected: bool,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub fingerprint: String,
    pub remote_dir: String,
    pub entries: Vec<RemoteEntry>,
    pub scanned_dirs: usize,
    pub truncated: bool,
    /// Renseigné quand la connexion automatique n'est pas possible.
    pub reason: Option<String>,
}

impl AutoServer {
    pub fn disabled(reason: impl Into<String>) -> Self {
        AutoServer {
            connected: false,
            host: String::new(),
            port: 0,
            user: String::new(),
            fingerprint: String::new(),
            remote_dir: String::new(),
            entries: Vec::new(),
            scanned_dirs: 0,
            truncated: false,
            reason: Some(reason.into()),
        }
    }
}

/// Sauvegarde `.sav` la plus récente d'une liste (hors dossiers).
pub fn newest_sav(entries: &[RemoteEntry]) -> Option<RemoteEntry> {
    entries
        .iter()
        .filter(|e| !e.is_dir && e.name.to_lowercase().ends_with(".sav"))
        .max_by_key(|e| e.modified.unwrap_or(0))
        .cloned()
}

// ------------------------------------------------------------ jeton (config)

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Store {
    host: Option<String>,
    port: Option<u16>,
    user: Option<String>,
    /// mot de passe chiffré DPAPI, encodé base64
    token: Option<String>,
    fingerprint: Option<String>,
    remote_dir: Option<String>,
}

fn store_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("com.veckio.ficsit-ops").join("server.json"))
}

fn read_store() -> Store {
    let Some(p) = store_path() else { return Store::default() };
    let Ok(txt) = std::fs::read_to_string(&p) else { return Store::default() };
    serde_json::from_str(&txt).unwrap_or_default()
}

fn write_store(store: &Store) -> Result<(), String> {
    let p = store_path().ok_or("dossier APPDATA introuvable")?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("création du dossier de config : {e}"))?;
    }
    let txt = serde_json::to_string_pretty(store).map_err(|e| format!("sérialisation : {e}"))?;
    std::fs::write(&p, txt).map_err(|e| format!("écriture du jeton : {e}"))
}

pub fn view() -> ServerView {
    let s = read_store();
    ServerView {
        host: s.host.unwrap_or_default(),
        port: s.port.unwrap_or(2225),
        user: s.user.unwrap_or_default(),
        remote_dir: s.remote_dir,
        fingerprint: s.fingerprint,
        has_token: s.token.is_some(),
    }
}

/// Enregistre le jeton (mot de passe chiffré) et les paramètres du serveur.
pub fn remember(
    host: &str,
    port: u16,
    user: &str,
    password: Option<&str>,
    fingerprint: Option<&str>,
    remote_dir: Option<&str>,
) -> Result<(), String> {
    let mut s = read_store();
    s.host = Some(host.to_string());
    s.port = Some(port);
    s.user = Some(user.to_string());
    if let Some(pw) = password.filter(|p| !p.is_empty()) {
        let enc = dpapi(true, pw.as_bytes())?;
        s.token = Some(B64.encode(enc));
    }
    if let Some(fp) = fingerprint {
        s.fingerprint = Some(fp.to_string());
    }
    if let Some(dir) = remote_dir {
        s.remote_dir = Some(dir.to_string());
    }
    write_store(&s)
}

pub fn update_dir(dir: &str) {
    let mut s = read_store();
    if s.host.is_some() {
        s.remote_dir = Some(dir.to_string());
        let _ = write_store(&s);
    }
}

/// Mot de passe enregistré, déchiffré via DPAPI.
pub fn saved_password() -> Result<Option<String>, String> {
    let s = read_store();
    let Some(tok) = s.token else { return Ok(None) };
    let raw = B64.decode(tok.trim()).map_err(|_| "jeton illisible".to_string())?;
    let plain = dpapi(false, &raw)?;
    String::from_utf8(plain).map(Some).map_err(|_| "jeton invalide".to_string())
}

/// Supprime le jeton et les paramètres mémorisés.
pub fn forget() -> Result<(), String> {
    if let Some(p) = store_path() {
        match std::fs::remove_file(&p) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("suppression du jeton : {e}")),
        }
    }
    Ok(())
}

#[cfg(windows)]
fn dpapi(protect: bool, data: &[u8]) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
    };
    const UI_FORBIDDEN: u32 = 0x1;
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    let ok = unsafe {
        if protect {
            CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if ok == 0 {
        return Err(format!(
            "chiffrement Windows impossible ({})",
            std::io::Error::last_os_error()
        ));
    }
    let bytes = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe { LocalFree(output.pbData as _) };
    Ok(bytes)
}

#[cfg(not(windows))]
fn dpapi(_protect: bool, _data: &[u8]) -> Result<Vec<u8>, String> {
    Err("le stockage du jeton nécessite Windows (DPAPI)".into())
}

// --------------------------------------------------------------- clé d'hôte

fn fingerprint(key: &PublicKeyOrCertificate) -> String {
    let blob = match key {
        PublicKeyOrCertificate::PublicKey { key, .. } => key.to_bytes().unwrap_or_default(),
        PublicKeyOrCertificate::Certificate(cert) => cert.to_bytes().unwrap_or_default(),
    };
    let digest = Sha256::digest(&blob);
    format!("SHA256:{}", B64_NOPAD.encode(digest))
}

struct SshHandler {
    /// empreinte présentée par le serveur, relevée quoi qu'il arrive
    seen: Arc<StdMutex<Option<String>>>,
    expected: Option<String>,
    accept_any: bool,
}

impl client::Handler for SshHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let fp = fingerprint(server_public_key);
        if let Ok(mut slot) = self.seen.lock() {
            *slot = Some(fp.clone());
        }
        Ok(match &self.expected {
            Some(want) => want == &fp,
            None => self.accept_any,
        })
    }
}

// ------------------------------------------------------------------- session

pub struct Remote {
    handle: client::Handle<SshHandler>,
    sftp: SftpSession,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub fingerprint: String,
    pub home: String,
}

/// Se connecte, s'authentifie, ouvre le sous-système SFTP et revient au
/// dossier personnel distant.
#[allow(clippy::too_many_arguments)]
pub async fn connect(
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    otp: &str,
    expected: Option<&str>,
    accept_any: bool,
) -> Result<Remote, RemoteError> {
    let mut cfg = client::Config::default();
    cfg.inactivity_timeout = Some(Duration::from_secs(180));
    let seen = Arc::new(StdMutex::new(None));
    let handler = SshHandler {
        seen: seen.clone(),
        expected: expected.map(str::to_string),
        accept_any,
    };

    let handle = match tokio::time::timeout(
        CONNECT_TIMEOUT,
        client::connect(Arc::new(cfg), (host, port), handler),
    )
    .await
    {
        Err(_) => {
            return Err(RemoteError::new(
                "network",
                format!("le serveur {host}:{port} ne répond pas (délai dépassé)"),
            ))
        }
        Ok(Err(e)) => {
            let fp = seen.lock().ok().and_then(|s| s.clone());
            return match fp {
                Some(fp) => Err(RemoteError::trust(
                    format!("clé d'hôte refusée par russh ({e})"),
                    Some(fp),
                )),
                None => Err(RemoteError::new(
                    "network",
                    format!("connexion à {host}:{port} impossible : {e}"),
                )),
            };
        }
        Ok(Ok(h)) => h,
    };

    let presented = seen.lock().ok().and_then(|s| s.clone()).unwrap_or_default();

    let mut handle = handle;
    match tokio::time::timeout(AUTH_TIMEOUT, authenticate(&mut handle, user, password, otp)).await {
        Err(_) => {
            return Err(RemoteError::new(
                "auth",
                "le serveur n'a pas terminé l'authentification (délai dépassé)",
            ))
        }
        Ok(Err(e)) => return Err(e),
        Ok(Ok(())) => {}
    }

    let channel = handle
        .channel_open_session()
        .await
        .map_err(|e| RemoteError::new("network", format!("ouverture du canal SSH : {e}")))?;
    channel
        .request_subsystem(true, "sftp")
        .await
        .map_err(|e| RemoteError::new("network", format!("sous-système SFTP refusé : {e}")))?;
    let sftp = SftpSession::new(channel.into_stream())
        .await
        .map_err(|e| RemoteError::new("network", format!("initialisation SFTP : {e}")))?;
    let home = sftp
        .canonicalize(".")
        .await
        .map_err(|e| RemoteError::new("io", format!("dossier personnel distant : {e}")))?;

    Ok(Remote {
        handle,
        sftp,
        host: host.to_string(),
        port,
        user: user.to_string(),
        fingerprint: presented,
        home,
    })
}

/// Mot de passe puis, si le serveur le réclame, code 2FA
/// (keyboard-interactive). Dernier recours : mot de passe concaténé au code.
async fn authenticate(
    session: &mut client::Handle<SshHandler>,
    user: &str,
    password: &str,
    otp: &str,
) -> Result<(), RemoteError> {
    let res = session
        .authenticate_password(user, password)
        .await
        .map_err(|e| RemoteError::new("network", format!("authentification : {e}")))?;
    if res.success() {
        return Ok(());
    }

    // Certains serveurs (PAM/2FA) passent par keyboard-interactive.
    let mut response = session
        .authenticate_keyboard_interactive_start(user, None::<String>)
        .await
        .map_err(|e| RemoteError::new("network", format!("2FA : {e}")))?;
    let mut round = 0;
    loop {
        round += 1;
        if round > 8 {
            break;
        }
        match response {
            client::KeyboardInteractiveAuthResponse::Success => return Ok(()),
            client::KeyboardInteractiveAuthResponse::Failure { .. } => break,
            client::KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } => {
                let answers: Vec<String> = prompts
                    .iter()
                    .enumerate()
                    .map(|(i, p)| answer_for(&p.prompt, i, password, otp))
                    .collect();
                response = session
                    .authenticate_keyboard_interactive_respond(answers)
                    .await
                    .map_err(|e| RemoteError::new("network", format!("2FA : {e}")))?;
            }
        }
    }

    if !otp.trim().is_empty() {
        for combo in [format!("{password}{otp}"), format!("{password} {otp}")] {
            if let Ok(r) = session.authenticate_password(user, combo).await {
                if r.success() {
                    return Ok(());
                }
            }
        }
    }

    Err(RemoteError::new(
        if otp.trim().is_empty() {
            "auth"
        } else {
            "otp"
        },
        "identifiants ou code 2FA refusés par le serveur",
    ))
}

fn answer_for(prompt: &str, index: usize, password: &str, otp: &str) -> String {
    let p = prompt.to_lowercase();
    let looks_pw = p.contains("password") || p.contains("mot de passe") || p.contains("passphrase");
    let looks_otp = p.contains("code")
        || p.contains("otp")
        || p.contains("verif")
        || p.contains("token")
        || p.contains("2fa")
        || p.contains("authenticator");
    if looks_pw {
        password.to_string()
    } else if looks_otp {
        otp.to_string()
    } else if index == 0 {
        password.to_string()
    } else {
        otp.to_string()
    }
}

impl Remote {
    pub async fn list(&self, path: &str) -> Result<Vec<RemoteEntry>, RemoteError> {
        let dir = if path.trim().is_empty() { self.home.as_str() } else { path };
        let entries = self
            .sftp
            .read_dir(dir)
            .await
            .map_err(|e| RemoteError::new("io", format!("lecture de {dir} : {e}")))?;
        let mut out: Vec<RemoteEntry> = entries
            .map(|e| {
                let md = e.metadata();
                RemoteEntry {
                    name: e.file_name(),
                    path: e.path(),
                    is_dir: e.file_type().is_dir(),
                    size: md.size.unwrap_or(0),
                    modified: md.mtime.map(i64::from),
                }
            })
            .filter(|e| !e.name.is_empty())
            .collect();
        out.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(out)
    }

    /// Parcours borné à la recherche des `.sav` (le serveur dédié peut cacher
    /// ses sauvegardes dans un sous-dossier de l'instance, p. ex. `.ampdata`).
    pub async fn discover(&self, start: &str) -> Result<ServerScan, RemoteError> {
        let root = if start.trim().is_empty() { self.home.clone() } else { start.to_string() };
        let mut queue = vec![(root.clone(), 0usize)];
        let mut found = Vec::new();
        let mut scanned = 0usize;
        let mut truncated = false;
        while let Some((dir, depth)) = queue.pop() {
            if scanned >= MAX_SCAN_DIRS {
                truncated = true;
                break;
            }
            let Ok(entries) = self.sftp.read_dir(&dir).await else { continue };
            scanned += 1;
            for e in entries {
                let name = e.file_name();
                if name == "." || name == ".." {
                    continue;
                }
                let ft = e.file_type();
                let path = e.path();
                if ft.is_dir() {
                    if depth < MAX_SCAN_DEPTH && !skip_dir(&name) {
                        queue.push((path, depth + 1));
                    }
                } else if name.to_lowercase().ends_with(".sav") {
                    let md = e.metadata();
                    found.push(RemoteEntry {
                        name,
                        path,
                        is_dir: false,
                        size: md.size.unwrap_or(0),
                        modified: md.mtime.map(i64::from),
                    });
                }
            }
        }
        found.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));
        Ok(ServerScan { root, entries: found, scanned_dirs: scanned, truncated })
    }

    /// Télécharge une sauvegarde dans `<SaveGames>\server` puis vérifie son
    /// en-tête avant de la conserver.
    pub async fn download(&self, remote: &str) -> Result<Downloaded, RemoteError> {
        let dir = crate::game::server_save_dir()
            .ok_or_else(|| RemoteError::new("io", "dossier des sauvegardes introuvable"))?;
        let file = self
            .sftp
            .open(remote)
            .await
            .map_err(|e| RemoteError::new("io", format!("ouverture distante de {remote} : {e}")))?;
        let meta = file
            .metadata()
            .await
            .map_err(|e| RemoteError::new("io", format!("taille distante : {e}")))?;
        let size = meta.size.unwrap_or(0);
        if size > MAX_SAVE_BYTES {
            return Err(RemoteError::new(
                "io",
                format!("sauvegarde trop volumineuse ({size} octets)"),
            ));
        }
        let bytes = tokio::time::timeout(IO_TIMEOUT, read_all(file))
            .await
            .map_err(|_| RemoteError::new("io", "téléchargement interrompu (délai dépassé)"))?
            .map_err(|e| RemoteError::new("io", format!("téléchargement : {e}")))?;

        std::fs::create_dir_all(&dir).map_err(|e| format!("création de {} : {e}", dir.display()))?;
        let file_name = safe_file_name(remote);
        let local = dir.join(&file_name);
        std::fs::write(&local, &bytes).map_err(|e| format!("écriture de {} : {e}", local.display()))?;

        let header = match crate::sav::read_header(&local) {
            Ok(h) => h,
            Err(e) => {
                let _ = std::fs::remove_file(&local);
                return Err(RemoteError::new(
                    "io",
                    format!("{file_name} n'est pas une sauvegarde Satisfactory lisible ({e})"),
                ));
            }
        };
        if let Some(parent) = Path::new(remote).parent() {
            let parent = parent.to_string_lossy();
            if !parent.is_empty() {
                update_dir(&parent);
            }
        }
        Ok(Downloaded {
            local_path: local.to_string_lossy().into_owned(),
            file_name,
            size: bytes.len() as u64,
            save_name: header.save_name,
            session_name: header.session_name,
        })
    }

    pub async fn close(&mut self) {
        let _ = self.sftp.close().await;
        let _ = self
            .handle
            .disconnect(russh::Disconnect::ByApplication, "", "fr")
            .await;
    }
}

async fn read_all(mut file: russh_sftp::client::fs::File) -> Result<Vec<u8>, String> {
    use tokio::io::AsyncReadExt;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).await.map_err(|e| e.to_string())?;
    Ok(buf)
}

fn skip_dir(name: &str) -> bool {
    matches!(
        name,
        "proc" | "sys" | "dev" | "run" | "snap" | "node_modules" | "__pycache__" | "Cache"
    )
}

/// Nom de fichier local sûr, toujours en `.sav`.
fn safe_file_name(remote: &str) -> String {
    let base = remote
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("serveur.sav")
        .trim();
    let mut name: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\0' => '_',
            c if (c as u32) < 32 => '_',
            c => c,
        })
        .collect();
    if name.is_empty() || name == "." || name == ".." {
        name = "serveur.sav".into();
    }
    if !name.to_lowercase().ends_with(".sav") {
        name.push_str(".sav");
    }
    name
}

// --------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_names() {
        assert_eq!(safe_file_name("/home/amp/save.sav"), "save.sav");
        assert_eq!(safe_file_name("C:\\x\\VECKIO.sav"), "VECKIO.sav");
        assert_eq!(safe_file_name("/home/amp/"), "serveur.sav");
        assert_eq!(safe_file_name("a:b.sav"), "a_b.sav");
        assert_eq!(safe_file_name(".."), "serveur.sav");
        assert_eq!(safe_file_name("sans_extension"), "sans_extension.sav");
    }

    #[test]
    fn dpapi_roundtrip() {
        let secret = b"jeton-de-test-2fa";
        let enc = dpapi(true, secret).expect("chiffrement");
        assert_ne!(enc, secret);
        let dec = dpapi(false, &enc).expect("dechiffrement");
        assert_eq!(dec, secret);
    }

    #[test]
    fn newest_sav_picks_latest() {
        let sav = |name: &str, modified: Option<i64>| RemoteEntry {
            name: name.into(),
            path: format!("/{name}"),
            is_dir: false,
            size: 1,
            modified,
        };
        let entries = vec![
            sav("a.sav", Some(10)),
            sav("b.sav", Some(30)),
            sav("notes.txt", Some(99)),
            RemoteEntry {
                name: "dossier.sav".into(),
                path: "/dossier.sav".into(),
                is_dir: true,
                size: 0,
                modified: Some(100),
            },
        ];
        assert_eq!(newest_sav(&entries).unwrap().name, "b.sav");
        assert!(newest_sav(&[]).is_none());
    }

    #[test]
    fn answers_prompts() {
        assert_eq!(answer_for("Password:", 0, "pw", "123456"), "pw");
        assert_eq!(answer_for("Verification code:", 0, "pw", "123456"), "123456");
        assert_eq!(answer_for("", 0, "pw", "123456"), "pw");
        assert_eq!(answer_for("", 1, "pw", "123456"), "123456");
    }

    /// Enregistre le jeton (mot de passe chiffré DPAPI), l'empreinte et le
    /// dossier distant à partir de SFTP_HOST/PORT/USER/PASS/TRUST/DIR.
    #[test]
    #[ignore]
    fn store_saved_server() {
        let host = std::env::var("SFTP_HOST").expect("SFTP_HOST");
        let port: u16 = std::env::var("SFTP_PORT").expect("SFTP_PORT").parse().unwrap();
        let user = std::env::var("SFTP_USER").expect("SFTP_USER");
        let pass = std::env::var("SFTP_PASS").expect("SFTP_PASS");
        let fp = std::env::var("SFTP_TRUST").ok();
        let dir = std::env::var("SFTP_DIR").ok();
        remember(&host, port, &user, Some(&pass), fp.as_deref(), dir.as_deref())
            .expect("enregistrement du jeton");
        let v = view();
        assert!(v.has_token, "jeton non enregistré");
        println!(
            "jeton enregistré pour {}@{}:{} — dossier {}",
            v.user,
            v.host,
            v.port,
            v.remote_dir.unwrap_or_else(|| "(non défini)".into())
        );
    }

    /// Connexion via le jeton mémorisé par l'application (mot de passe chiffré
    /// DPAPI), avec un code 2FA frais dans SFTP_OTP. Ne ressaisit jamais le
    /// mot de passe. `SFTP_DOWNLOAD=1` récupère la sauvegarde la plus récente
    /// (ou `SFTP_REMOTE=/chemin/fichier.sav`).
    #[test]
    #[ignore]
    fn probe_saved_server() {
        let view = view();
        assert!(!view.host.is_empty(), "aucun serveur mémorisé dans server.json");
        let pass = saved_password()
            .expect("jeton illisible")
            .expect("aucun jeton : connecte-toi une fois dans l'application");
        let otp = std::env::var("SFTP_OTP").unwrap_or_default();
        let trust = std::env::var("SFTP_TRUST").ok().or(view.fingerprint.clone());
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let remote = match connect(
                &view.host,
                view.port,
                &view.user,
                &pass,
                &otp,
                trust.as_deref(),
                false,
            )
            .await
            {
                Ok(r) => r,
                Err(e) => {
                    println!("ERREUR {:?} : {}", e.code, e.message);
                    if let Some(fp) = e.fingerprint {
                        println!("empreinte présentée : {fp}");
                        println!("relance avec SFTP_TRUST={fp}");
                    }
                    return;
                }
            };
            println!("connecté   : {}@{}:{}", remote.user, remote.host, remote.port);
            println!("empreinte  : {}", remote.fingerprint);
            println!("dossier    : {}", remote.home);
            let start = view.remote_dir.clone().unwrap_or_else(|| remote.home.clone());
            println!("-- liste de {start}");
            let list = remote.list(&start).await.unwrap_or_default();
            for e in list.iter().take(80) {
                println!("{} {:>10} {}", if e.is_dir { "d" } else { "-" }, e.size, e.path);
            }
            let scan = remote.discover(&start).await.expect("scan");
            println!("-- {} dossier(s) parcouru(s), {} .sav", scan.scanned_dirs, scan.entries.len());
            for e in &scan.entries {
                println!("SAV {:>10} {} {:?}", e.size, e.path, e.modified);
            }
            if std::env::var("SFTP_DOWNLOAD").is_ok() {
                let target = std::env::var("SFTP_REMOTE").ok().or_else(|| {
                    list.iter()
                        .filter(|e| !e.is_dir && e.name.to_lowercase().ends_with(".sav"))
                        .max_by_key(|e| e.modified)
                        .map(|e| e.path.clone())
                });
                match target {
                    Some(path) => match remote.download(&path).await {
                        Ok(d) => println!(
                            "TÉLÉCHARGÉ {} -> {} ({} o, partie « {} »)",
                            path, d.local_path, d.size, d.session_name
                        ),
                        Err(e) => println!("échec du téléchargement : {}", e.message),
                    },
                    None => println!("aucune sauvegarde .sav à télécharger dans {start}"),
                }
            }
        });
    }

    /// Test manuel : SFTP_HOST / SFTP_PORT / SFTP_USER / SFTP_PASS / SFTP_OTP
    /// (SFTP_TRUST = empreinte à accepter pour une première connexion).
    #[test]
    #[ignore]
    fn probe_remote_sftp() {
        let host = std::env::var("SFTP_HOST").expect("SFTP_HOST");
        let port: u16 = std::env::var("SFTP_PORT").unwrap_or_else(|_| "2223".into()).parse().unwrap();
        let user = std::env::var("SFTP_USER").expect("SFTP_USER");
        let pass = std::env::var("SFTP_PASS").expect("SFTP_PASS");
        let otp = std::env::var("SFTP_OTP").unwrap_or_default();
        let trust = std::env::var("SFTP_TRUST").ok();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let remote = connect(&host, port, &user, &pass, &otp, trust.as_deref(), false)
                .await
                .expect("connexion");
            println!("empreinte : {}", remote.fingerprint);
            println!("dossier   : {}", remote.home);
            for e in remote.list(&remote.home).await.expect("liste") {
                println!("{} {:>10} {}", if e.is_dir { "d" } else { "-" }, e.size, e.path);
            }
            let scan = remote.discover(&remote.home).await.expect("scan");
            println!("-- {} dossier(s) parcouru(s)", scan.scanned_dirs);
            for e in &scan.entries {
                println!("SAV {:>10} {} {:?}", e.size, e.path, e.modified);
            }
        });
    }
}
