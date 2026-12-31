use crate::{settings, tools};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Clone)]
struct Progress {
    percent: u32,
    stage: String,
}

fn emit(app: &AppHandle, percent: u32, stage: &str) {
    let _ = app.emit(
        "preview-progress",
        Progress {
            percent,
            stage: stage.to_string(),
        },
    );
}

/// Pasta de cache das pré-visualizações (fica fora da pasta de download).
fn cache_root(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_cache_dir()
        .map(|d| d.join("preview"))
        .map_err(|e| e.to_string())
}

/// Procura o proxy já baixado dentro da pasta do vídeo.
fn find_proxy(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
        name.starts_with("proxy.") && !name.ends_with(".part") && matches!(ext, "mp4" | "mkv" | "webm")
    })
}

/// Baixa uma versão leve (até 360p) do vídeo só para a pré-visualização.
/// Se já existe, devolve o caminho sem baixar de novo.
pub fn prepare(app: &AppHandle, url: &str, id: &str) -> Result<String, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("identificador de vídeo inválido".to_string());
    }

    let dir = cache_root(app)?.join(id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    if let Some(existing) = find_proxy(&dir) {
        emit(app, 100, "Pronta");
        return Ok(existing.display().to_string());
    }

    emit(app, 0, "Preparando pré-visualização…");

    let ytdlp = tools::resolve(app, "yt-dlp");
    let ffmpeg = tools::resolve(app, "ffmpeg");

    let mut cmd = tools::command(&ytdlp);
    cmd.args(["--no-playlist", "--newline", "--no-warnings", "--no-part"])
        .args(["-f", "bv*[height<=360]+ba/b[height<=360]/worst"])
        .args(["--merge-output-format", "mp4"])
        .args(settings::cookie_args(app))
        .arg("-o")
        .arg(dir.join("proxy.%(ext)s"));

    if ffmpeg.is_absolute() {
        if let Some(bin) = ffmpeg.parent() {
            cmd.arg("--ffmpeg-location").arg(bin);
        }
    }

    cmd.arg(url)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("não consegui executar o yt-dlp: {e}"))?;

    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if line.starts_with("[download]") {
                if let Some(p) = line
                    .split_whitespace()
                    .find(|t| t.ends_with('%'))
                    .and_then(|t| t.trim_end_matches('%').parse::<f64>().ok())
                {
                    emit(app, p.clamp(0.0, 99.0) as u32, "Preparando pré-visualização…");
                }
            }
        }
    }

    let mut err = String::new();
    if let Some(mut stderr) = child.stderr.take() {
        let _ = stderr.read_to_string(&mut err);
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(err.lines().last().unwrap_or("falha ao preparar a pré-visualização").to_string());
    }

    let proxy = find_proxy(&dir).ok_or("a pré-visualização não foi gerada")?;
    emit(app, 100, "Pronta");
    Ok(proxy.display().to_string())
}

/// Extrai um frame do proxy no tempo pedido e devolve como data URL JPEG.
pub fn frame_at(app: &AppHandle, path: &str, seconds: f64) -> Result<String, String> {
    let root = cache_root(app)?;
    // Só aceita arquivos do próprio cache. Os caminhos são resolvidos antes da comparação,
    // senão "pasta-do-cache\..\..\outro" passaria só por começar com a pasta do cache.
    let real_root = std::fs::canonicalize(&root).map_err(|e| e.to_string())?;
    let real_file = std::fs::canonicalize(PathBuf::from(path))
        .map_err(|_| "arquivo não encontrado no cache de pré-visualização".to_string())?;
    if !real_file.starts_with(&real_root) {
        return Err("arquivo fora do cache de pré-visualização".to_string());
    }
    let file = real_file;

    let ffmpeg = tools::resolve(app, "ffmpeg");
    let out = tools::command(&ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-ss"])
        .arg(format!("{:.3}", seconds.max(0.0)))
        .arg("-i")
        .arg(&file)
        .args([
            "-frames:v", "1", "-vf", "scale=960:-2", "-f", "image2pipe", "-vcodec", "mjpeg",
            "-q:v", "4", "pipe:1",
        ])
        .output()
        .map_err(|e| format!("não consegui executar o ffmpeg: {e}"))?;

    if !out.status.success() || out.stdout.is_empty() {
        return Err("não consegui extrair o frame".to_string());
    }
    Ok(format!("data:image/jpeg;base64,{}", STANDARD.encode(&out.stdout)))
}
