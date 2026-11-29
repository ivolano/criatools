use crate::{convert, settings, tools};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

#[derive(Deserialize)]
pub struct Request {
    pub url: String,
    /// Altura máxima em pixels; 0 = melhor disponível
    pub height: u32,
    /// copy | h264 | h265 | prores | dnxhr | mjpeg
    pub codec: String,
    pub start: f64,
    /// None = até o fim do vídeo
    pub end: Option<f64>,
    pub folder: String,
    /// auto | cpu | nvenc | qsv | amf (só vale quando há recodificação)
    #[serde(default = "default_hw")]
    pub hw: String,
}

fn default_hw() -> String {
    "auto".to_string()
}

#[derive(Serialize, Clone)]
struct Progress {
    percent: u32,
    stage: String,
}

fn emit(app: &AppHandle, percent: u32, stage: &str) {
    let _ = app.emit(
        "download-progress",
        Progress {
            percent,
            stage: stage.to_string(),
        },
    );
}

fn timestamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Extrai a porcentagem de uma linha "[download]  42.3% of ...".
fn parse_percent(line: &str) -> Option<u32> {
    line.split_whitespace()
        .find(|t| t.ends_with('%'))
        .and_then(|t| t.trim_end_matches('%').parse::<f64>().ok())
        .map(|p| p.clamp(0.0, 99.0) as u32)
}

/// Encontra o vídeo baixado na pasta de trabalho, ignorando arquivos parciais.
fn find_source(stage: &Path) -> Result<PathBuf, String> {
    let entries = fs::read_dir(stage).map_err(|e| e.to_string())?;
    for entry in entries.flatten() {
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if matches!(ext.as_str(), "mp4" | "mkv" | "webm" | "mov") {
            return Ok(path);
        }
    }
    Err("o download terminou, mas o arquivo não foi encontrado".to_string())
}

/// Evita sobrescrever um arquivo que já existe na pasta de destino.
fn unique_destination(folder: &Path, name: &str) -> PathBuf {
    let direct = folder.join(name);
    if !direct.exists() {
        return direct;
    }
    folder.join(format!("{}_{name}", timestamp()))
}

fn download(app: &AppHandle, req: &Request, stage: &Path) -> Result<PathBuf, String> {
    let ytdlp = tools::resolve(app, "yt-dlp");
    let ffmpeg = tools::resolve(app, "ffmpeg");

    let limit = if req.height > 0 {
        format!("[height<={}]", req.height)
    } else {
        String::new()
    };
    let format = format!("bv*{limit}+ba/b{limit}");

    emit(app, 0, "Conectando ao YouTube…");

    let mut cmd = tools::command(&ytdlp);
    cmd.args(["--no-playlist", "--newline", "--no-warnings", "--no-part", "-f"])
        .arg(&format)
        .args(["--merge-output-format", "mp4"])
        .args(settings::cookie_args(app))
        .arg("-o")
        .arg(stage.join("%(title).100B [%(id)s].%(ext)s"));

    // Se o ffmpeg está num caminho próprio (instalado pelo app), o yt-dlp precisa saber onde ele está
    if ffmpeg.is_absolute() {
        if let Some(dir) = ffmpeg.parent() {
            cmd.arg("--ffmpeg-location").arg(dir);
        }
    }

    cmd.arg(&req.url)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("não consegui executar o yt-dlp: {e}"))?;

    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if line.starts_with("[download]") {
                if let Some(p) = parse_percent(&line) {
                    emit(app, p, "Baixando vídeo…");
                }
            } else if line.contains("[Merger]") {
                emit(app, 99, "Juntando vídeo e áudio…");
            }
        }
    }

    let mut err = String::new();
    if let Some(mut stderr) = child.stderr.take() {
        let _ = stderr.read_to_string(&mut err);
    }

    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(err
            .lines()
            .last()
            .unwrap_or("falha no download")
            .to_string());
    }

    find_source(stage)
}

fn process(app: &AppHandle, req: &Request, folder: &Path, stage: &Path) -> Result<String, String> {
    let source = download(app, req, stage)?;

    let stem = source
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("video")
        .to_string();

    let cut = if req.start > 0.0 || req.end.is_some() {
        Some(convert::Cut {
            start: req.start,
            length: req.end.map(|e| e - req.start),
        })
    } else {
        None
    };
    let needs_encode = cut.is_some() || req.codec != "copy";

    // Sem recodificar e sem corte: o arquivo baixado já é o resultado
    if !needs_encode {
        let ext = source.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
        let dest = unique_destination(folder, &format!("{stem}.{ext}"));
        fs::rename(&source, &dest).map_err(|e| e.to_string())?;
        emit(app, 100, "Concluído");
        return Ok(dest.display().to_string());
    }

    let suffix = match (cut.is_some(), req.codec.as_str()) {
        (true, "copy") => "_recorte".to_string(),
        (true, codec) => format!("_recorte_{codec}"),
        (false, codec) => format!("_{codec}"),
    };
    let name = format!("{stem}{suffix}.{}", convert::extension(&req.codec));

    let temp_out = stage.join(format!("saida.{}", convert::extension(&req.codec)));
    emit(app, 0, "Convertendo…");
    convert::encode(app, &source, &temp_out, &req.codec, &req.hw, cut.as_ref(), |p| {
        emit(app, p, "Convertendo…")
    })?;

    let dest = unique_destination(folder, &name);
    fs::rename(&temp_out, &dest).map_err(|e| e.to_string())?;
    emit(app, 100, "Concluído");
    Ok(dest.display().to_string())
}

/// Executa o download completo: baixa, corta/converte se preciso e salva na pasta escolhida.
/// Tudo que é intermediário fica numa pasta `.tmp-` dentro do destino e é apagado no fim.
pub fn run(app: &AppHandle, req: Request) -> Result<String, String> {
    if req.start < 0.0 {
        return Err("o início do trecho não pode ser negativo".to_string());
    }
    if let Some(end) = req.end {
        if end <= req.start {
            return Err("o fim do trecho precisa ser depois do início".to_string());
        }
    }

    let folder = PathBuf::from(&req.folder);
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;

    let stage = folder.join(format!(".tmp-{}", timestamp()));
    fs::create_dir_all(&stage).map_err(|e| e.to_string())?;

    let result = process(app, &req, &folder, &stage);
    let _ = fs::remove_dir_all(&stage);
    result
}
