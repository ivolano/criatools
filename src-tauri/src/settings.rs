use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

const SETTINGS_FILE: &str = "settings.json";
const COOKIE_FILE: &str = "cookies.txt";
/// Um cookies.txt real tem poucos KB; isso evita abrir arquivos grandes por engano
const MAX_COOKIE_BYTES: u64 = 5 * 1024 * 1024;

/// Navegadores que o yt-dlp consegue ler diretamente: (identificador, nome exibido)
pub const BROWSERS: [(&str, &str); 6] = [
    ("chrome", "Google Chrome"),
    ("edge", "Microsoft Edge"),
    ("brave", "Brave"),
    ("vivaldi", "Vivaldi"),
    ("opera", "Opera"),
    ("firefox", "Firefox"),
];

/// Configuração salva em settings.json
#[derive(Serialize, Deserialize, Clone)]
pub struct Settings {
    /// none | browser | file
    pub cookie_mode: String,
    /// Identificador do navegador quando cookie_mode = browser
    pub browser: String,
    /// Canal de atualização: "oficial" (releases) ou "dev" (pré-lançamentos da branch dev)
    #[serde(default = "default_update_channel")]
    pub update_channel: String,
}

fn default_update_channel() -> String {
    "oficial".into()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            cookie_mode: "none".into(),
            browser: String::new(),
            update_channel: default_update_channel(),
        }
    }
}

/// O que o frontend precisa para desenhar a tela de configurações
#[derive(Serialize)]
pub struct View {
    pub cookie_mode: String,
    pub browser: String,
    pub file_present: bool,
    pub update_channel: String,
}

#[derive(Serialize)]
pub struct BrowserInfo {
    pub id: String,
    pub label: String,
    /// Perfil do navegador encontrado neste computador
    pub found: bool,
}

fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_config_dir().map_err(|e| e.to_string())
}

fn cookie_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(config_dir(app)?.join(COOKIE_FILE))
}

fn load(app: &AppHandle) -> Settings {
    config_dir(app)
        .ok()
        .and_then(|d| fs::read_to_string(d.join(SETTINGS_FILE)).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn store(app: &AppHandle, s: &Settings) -> Result<(), String> {
    let dir = config_dir(app)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    fs::write(dir.join(SETTINGS_FILE), text).map_err(|e| e.to_string())
}

pub fn get(app: &AppHandle) -> View {
    let s = load(app);
    let file_present = cookie_path(app).map(|p| p.exists()).unwrap_or(false);
    View {
        cookie_mode: s.cookie_mode,
        browser: s.browser,
        file_present,
        update_channel: s.update_channel,
    }
}

pub fn save(app: &AppHandle, mut s: Settings) -> Result<(), String> {
    // Canal inválido/ausente não apaga o canal guardado.
    if s.update_channel != "oficial" && s.update_channel != "dev" {
        s.update_channel = load(app).update_channel;
    }
    match s.cookie_mode.as_str() {
        "none" => {}
        "browser" => {
            if !BROWSERS.iter().any(|(id, _)| *id == s.browser) {
                return Err("escolha um navegador da lista".to_string());
            }
        }
        "file" => {
            if !cookie_path(app)?.exists() {
                return Err("envie um arquivo cookies.txt primeiro".to_string());
            }
        }
        _ => return Err("modo de cookies desconhecido".to_string()),
    }
    store(app, &s)
}

/// Pasta de perfil de cada navegador no Windows; existir a pasta indica que ele foi usado aqui.
fn browser_found(id: &str) -> bool {
    let local = env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
    let roaming = env::var("APPDATA").map(PathBuf::from).unwrap_or_default();
    let dir = match id {
        "chrome" => local.join("Google").join("Chrome").join("User Data"),
        "edge" => local.join("Microsoft").join("Edge").join("User Data"),
        "brave" => local.join("BraveSoftware").join("Brave-Browser").join("User Data"),
        "vivaldi" => local.join("Vivaldi").join("User Data"),
        "opera" => roaming.join("Opera Software").join("Opera Stable"),
        "firefox" => roaming.join("Mozilla").join("Firefox").join("Profiles"),
        _ => return false,
    };
    dir.is_dir()
}

pub fn detect() -> Vec<BrowserInfo> {
    BROWSERS
        .iter()
        .map(|(id, label)| BrowserInfo {
            id: id.to_string(),
            label: label.to_string(),
            found: browser_found(id),
        })
        .collect()
}

/// Confere se o texto parece um cookies.txt do formato Netscape com cookies de sites de vídeo ou do Google.
fn validate(text: &str) -> Result<(), String> {
    let has_header = text
        .lines()
        .next()
        .map_or(false, |l| l.starts_with("# Netscape") || l.starts_with("# HTTP Cookie File"));

    // Cookies marcados como HttpOnly começam com "#HttpOnly_" e ainda são linhas válidas
    let rows = text
        .lines()
        .map(|l| l.trim_start_matches("#HttpOnly_"))
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter(|l| l.split('\t').count() >= 7)
        .count();

    if rows == 0 && !has_header {
        return Err("o arquivo não está no formato cookies.txt (Netscape)".to_string());
    }
    if !(text.contains("youtube.com") || text.contains("google.com")) {
        return Err("o arquivo não tem cookies de sites de vídeo ou do Google".to_string());
    }
    Ok(())
}

pub fn import(app: &AppHandle, path: &str) -> Result<(), String> {
    let size = fs::metadata(path).map(|m| m.len()).map_err(|e| e.to_string())?;
    if size > MAX_COOKIE_BYTES {
        return Err("o arquivo é grande demais para ser um cookies.txt".to_string());
    }
    let text = fs::read_to_string(path)
        .map_err(|_| "não consegui ler o arquivo; confira se ele é um .txt".to_string())?;
    validate(&text)?;

    let dir = config_dir(app)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(dir.join(COOKIE_FILE), text).map_err(|e| e.to_string())?;

    let mut s = load(app);
    s.cookie_mode = "file".into();
    store(app, &s)
}

pub fn remove(app: &AppHandle) -> Result<(), String> {
    let path = cookie_path(app)?;
    if path.exists() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    let mut s = load(app);
    if s.cookie_mode == "file" {
        s.cookie_mode = "none".into();
    }
    store(app, &s)
}

/// Argumentos de cookies para o yt-dlp, conforme a escolha do usuário.
/// Vazio quando o usuário não quer usar cookies.
pub fn cookie_args(app: &AppHandle) -> Vec<String> {
    let s = load(app);
    match s.cookie_mode.as_str() {
        "browser" if BROWSERS.iter().any(|(id, _)| *id == s.browser) => {
            vec!["--cookies-from-browser".into(), s.browser]
        }
        "file" => match cookie_path(app) {
            Ok(p) if p.exists() => vec!["--cookies".into(), p.display().to_string()],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// Troca só o canal de atualização, sem mexer no resto das configurações.
pub fn set_update_channel(app: &AppHandle, channel: &str) -> Result<(), String> {
    if channel != "oficial" && channel != "dev" {
        return Err("canal de atualização desconhecido".to_string());
    }
    let mut s = load(app);
    s.update_channel = channel.to_string();
    store(app, &s)
}

/// Canal de atualização escolhido ("oficial" quando nada foi salvo).
pub fn update_channel(app: &AppHandle) -> String {
    if load(app).update_channel == "dev" {
        "dev".to_string()
    } else {
        "oficial".to_string()
    }
}
