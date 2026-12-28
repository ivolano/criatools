use crate::{settings, tools};
use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;
use tauri::AppHandle;

#[derive(Serialize)]
pub struct VideoInfo {
    pub id: String,
    pub title: String,
    pub uploader: String,
    pub duration: f64,
    pub thumbnail: String,
    /// Alturas disponíveis (ex.: 2160, 1080, 720), da maior para a menor
    pub heights: Vec<u32>,
    /// Alturas que já vêm em H.264 dentro de MP4 (compatível com editores, sem conversão)
    pub compatible: Vec<u32>,
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_string()
}

/// Lê os metadados do vídeo sem baixá-lo (`yt-dlp -J`).
pub fn analyze(app: &AppHandle, url: &str) -> Result<VideoInfo, String> {
    let bin = tools::resolve(app, "yt-dlp");

    let out = tools::command(&bin)
        .args(["-J", "--no-playlist", "--no-warnings"])
        .args(settings::cookie_args(app))
        .arg(url)
        .output()
        .map_err(|e| format!("não consegui executar o yt-dlp: {e}"))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.lines().last().unwrap_or("falha ao analisar o link").to_string());
    }

    let v: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;

    let mut heights: Vec<u32> = v["formats"]
        .as_array()
        .map(|formats| {
            formats
                .iter()
                .filter(|f| f["vcodec"].as_str().map_or(false, |c| c != "none"))
                .filter_map(|f| f["height"].as_u64().map(|h| h as u32))
                .collect()
        })
        .unwrap_or_default();
    heights.sort_unstable_by(|a, b| b.cmp(a));
    heights.dedup();

    // H.264 (avc1) dentro de MP4: o yt-dlp consegue entregar isso sem recodificar.
    // O áudio pode vir em AAC ou em outro codec; se não for AAC, o app converte só o áudio.
    let mut compatible: Vec<u32> = v["formats"]
        .as_array()
        .map(|formats| {
            formats
                .iter()
                .filter(|f| f["vcodec"].as_str().map_or(false, |c| c.starts_with("avc1")))
                .filter(|f| f["ext"].as_str() == Some("mp4"))
                .filter_map(|f| f["height"].as_u64().map(|h| h as u32))
                .collect()
        })
        .unwrap_or_default();
    compatible.sort_unstable_by(|a, b| b.cmp(a));
    compatible.dedup();

    Ok(VideoInfo {
        id: text(&v, "id"),
        title: text(&v, "title"),
        uploader: text(&v, "uploader"),
        duration: v["duration"].as_f64().unwrap_or(0.0),
        thumbnail: text(&v, "thumbnail"),
        heights,
        compatible,
    })
}

/// Salva a thumbnail do vídeo na pasta escolhida, usando o próprio yt-dlp.
/// A conversão para JPG depende do ffmpeg; sem ele, a imagem fica no formato original (webp).
pub fn save_thumbnail(app: &AppHandle, url: &str, folder: &str) -> Result<(), String> {
    let bin = tools::resolve(app, "yt-dlp");
    let template: PathBuf = PathBuf::from(folder).join("%(title).100B [%(id)s].%(ext)s");

    let out = tools::command(&bin)
        .args([
            "--skip-download",
            "--write-thumbnail",
            "--convert-thumbnails",
            "jpg",
            "--no-playlist",
            "--no-warnings",
        ])
        .args(settings::cookie_args(app))
        .arg("-o")
        .arg(&template)
        .arg(url)
        .output()
        .map_err(|e| format!("não consegui executar o yt-dlp: {e}"))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.lines().last().unwrap_or("falha ao salvar a thumbnail").to_string());
    }
    Ok(())
}
