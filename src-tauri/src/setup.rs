use crate::tools;
use serde::Serialize;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};

// Fontes oficiais. yt-dlp publica um executável único a cada versão.
const YTDLP_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
// Build "release essentials" do gyan.dev, com H.264 e H.265 incluídos.
const FFMPEG_URL: &str = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";

#[derive(Serialize, Clone)]
struct InstallProgress {
    tool: String,
    percent: u32,
    stage: String,
}

fn emit(app: &AppHandle, tool: &str, percent: u32, stage: &str) {
    let _ = app.emit(
        "install-progress",
        InstallProgress {
            tool: tool.to_string(),
            percent,
            stage: stage.to_string(),
        },
    );
}

/// Baixa `url` para `dest`, gravando em um `.part` que só vira o arquivo final ao terminar.
async fn download(
    app: &AppHandle,
    client: &reqwest::Client,
    tool: &str,
    url: &str,
    dest: &Path,
) -> Result<(), String> {
    emit(app, tool, 0, "Conectando…");

    let mut resp = client
        .get(url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("não consegui baixar ({e}). Verifique a conexão ou use a instalação manual."))?;

    let total = resp.content_length().unwrap_or(0);
    let part = PathBuf::from(format!("{}.part", dest.display()));
    let mut file = File::create(&part).map_err(|e| e.to_string())?;

    let mut received: u64 = 0;
    let mut last_percent = 0;
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        received += chunk.len() as u64;

        if total > 0 {
            let percent = (received * 100 / total) as u32;
            if percent != last_percent {
                last_percent = percent;
                emit(app, tool, percent, "Baixando…");
            }
        }
    }
    drop(file);

    fs::rename(&part, dest).map_err(|e| e.to_string())?;
    Ok(())
}

/// Procura `bin/ffmpeg.exe` dentro do zip e copia para o destino.
fn extract_ffmpeg(zip_path: &Path, target: &Path) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.name().ends_with("/bin/ffmpeg.exe") {
            let part = PathBuf::from(format!("{}.part", target.display()));
            let mut out = File::create(&part).map_err(|e| e.to_string())?;
            io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            drop(out);
            fs::rename(&part, target).map_err(|e| e.to_string())?;
            return Ok(());
        }
    }
    Err("o pacote baixado não contém o ffmpeg.exe".to_string())
}

/// Instala a ferramenta pedida na pasta do app. Não exige administrador.
pub async fn install(app: AppHandle, tool: String) -> Result<(), String> {
    let dir = tools::tools_dir(&app)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let client = reqwest::Client::builder()
        .user_agent("CRIATOOLS")
        .build()
        .map_err(|e| e.to_string())?;

    let result = match tool.as_str() {
        "ytdlp" => download(&app, &client, "ytdlp", YTDLP_URL, &dir.join("yt-dlp.exe")).await,
        "ffmpeg" => {
            let zip_path = dir.join("ffmpeg-release.zip");
            download(&app, &client, "ffmpeg", FFMPEG_URL, &zip_path).await?;

            emit(&app, "ffmpeg", 100, "Extraindo…");
            let target = dir.join("ffmpeg.exe");
            let zip_for_task = zip_path.clone();
            let extracted = tauri::async_runtime::spawn_blocking(move || {
                extract_ffmpeg(&zip_for_task, &target)
            })
            .await
            .map_err(|e| e.to_string())?;

            let _ = fs::remove_file(&zip_path);
            extracted
        }
        _ => Err("ferramenta desconhecida".to_string()),
    };

    match &result {
        Ok(()) => emit(&app, &tool, 100, "Instalado"),
        Err(e) => emit(&app, &tool, 0, e),
    }
    result
}
