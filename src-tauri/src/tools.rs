use serde::Serialize;
use std::path::PathBuf;
use std::process::Command;
use tauri::{AppHandle, Manager};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

// Evita abrir uma janela de terminal para cada chamada do yt-dlp/ffmpeg no Windows
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Serialize)]
pub struct Requirement {
    /// Identificador usado pelo frontend: "ytdlp" ou "ffmpeg"
    pub id: String,
    pub name: String,
    pub ok: bool,
    /// Texto curto: versão encontrada ou o motivo do problema
    pub detail: String,
    /// Se o próprio app consegue baixar e instalar esta ferramenta
    pub can_install: bool,
}

#[derive(Serialize)]
pub struct RequirementsReport {
    /// Pasta onde o app instala as ferramentas (aberta pelo botão "Abrir pasta")
    pub tools_dir: String,
    pub items: Vec<Requirement>,
}

/// Pasta do app onde as ferramentas baixadas ficam: %LOCALAPPDATA%\com.criatools.app\bin
pub fn tools_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|d| d.join("bin"))
        .map_err(|e| e.to_string())
}

fn exe_name(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// Ordem de busca: 1) pasta de recursos do instalador, 2) pasta do app, 3) PATH do sistema.
pub fn resolve(app: &AppHandle, name: &str) -> PathBuf {
    let file = exe_name(name);

    if let Ok(dir) = app.path().resource_dir() {
        let bundled = dir.join("binaries").join(&file);
        if bundled.exists() {
            return bundled;
        }
    }
    if let Ok(dir) = tools_dir(app) {
        let installed = dir.join(&file);
        if installed.exists() {
            return installed;
        }
    }
    PathBuf::from(file)
}

/// Cria um comando sem janela extra no Windows.
pub fn command(bin: &PathBuf) -> Command {
    #[cfg(windows)]
    {
        let mut cmd = Command::new(bin);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(windows))]
    Command::new(bin)
}

fn check_ytdlp(app: &AppHandle) -> Requirement {
    let bin = resolve(app, "yt-dlp");
    let (ok, detail) = match command(&bin).arg("--version").output() {
        Ok(o) if o.status.success() => (
            true,
            format!("versão {}", String::from_utf8_lossy(&o.stdout).trim()),
        ),
        _ => (false, "não encontrado".to_string()),
    };

    Requirement {
        id: "ytdlp".into(),
        name: "yt-dlp".into(),
        ok,
        detail,
        can_install: true,
    }
}

fn check_ffmpeg(app: &AppHandle) -> Requirement {
    let bin = resolve(app, "ffmpeg");
    let (ok, detail) = match command(&bin).args(["-hide_banner", "-encoders"]).output() {
        Ok(o) if o.status.success() => {
            let list = String::from_utf8_lossy(&o.stdout);
            if list.contains("libx264") {
                (true, "com H.264 (libx264)".to_string())
            } else {
                // Build sem x264: a conversão H.264 e H.265 não funcionaria
                (false, "versão sem o codificador H.264; é preciso a versão completa".to_string())
            }
        }
        _ => (false, "não encontrado".to_string()),
    };

    Requirement {
        id: "ffmpeg".into(),
        name: "ffmpeg".into(),
        ok,
        detail,
        can_install: true,
    }
}

pub fn check(app: &AppHandle) -> RequirementsReport {
    let tools_dir = tools_dir(app)
        .map(|d| d.display().to_string())
        .unwrap_or_default();

    RequirementsReport {
        tools_dir,
        items: vec![check_ytdlp(app), check_ffmpeg(app)],
    }
}
