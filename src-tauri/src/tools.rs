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
pub struct ToolsStatus {
    pub ytdlp: bool,
    pub ffmpeg: bool,
    pub ytdlp_path: String,
    pub ffmpeg_path: String,
}

/// Localiza um binário empacotado no instalador (pasta `binaries` dos recursos).
/// Se não existir, usa o nome puro e deixa o sistema procurar no PATH (útil em desenvolvimento).
pub fn resolve(app: &AppHandle, name: &str) -> PathBuf {
    let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };

    if let Ok(dir) = app.path().resource_dir() {
        let packaged = dir.join("binaries").join(&file);
        if packaged.exists() {
            return packaged;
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

pub fn status(app: &AppHandle) -> ToolsStatus {
    let ytdlp = resolve(app, "yt-dlp");
    let ffmpeg = resolve(app, "ffmpeg");

    ToolsStatus {
        ytdlp: command(&ytdlp).arg("--version").output().map(|o| o.status.success()).unwrap_or(false),
        ffmpeg: command(&ffmpeg).arg("-version").output().map(|o| o.status.success()).unwrap_or(false),
        ytdlp_path: ytdlp.display().to_string(),
        ffmpeg_path: ffmpeg.display().to_string(),
    }
}
