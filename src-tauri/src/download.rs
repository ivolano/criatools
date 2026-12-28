use crate::{cancel, convert, settings, tools};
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
    /// native (H.264 em MP4 vindo do YouTube) | copy | h264 | h265 | prores | dnxhr | mjpeg
    pub codec: String,
    pub start: f64,
    /// None = até o fim do vídeo
    pub end: Option<f64>,
    pub folder: String,
    /// auto | cpu | nvenc | qsv | amf (só vale quando há recodificação)
    #[serde(default = "default_hw")]
    pub hw: String,
    /// true = recodifica e corta no quadro exato; false = corta sem recodificar, nos keyframes.
    /// Só vale para native e copy, que não convertem o vídeo.
    #[serde(default = "default_true")]
    pub exact_cut: bool,
}

fn default_hw() -> String {
    "auto".to_string()
}

fn default_true() -> bool {
    true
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
    let format = if req.codec == "native" {
        // H.264 em MP4 é entregue pelo próprio yt-dlp, sem recodificar; o áudio prefere AAC
        format!(
            "bv*[vcodec^=avc1][ext=mp4]{limit}+ba[acodec^=mp4a]/bv*[vcodec^=avc1][ext=mp4]{limit}+ba/b[vcodec^=avc1][ext=mp4]{limit}"
        )
    } else {
        format!("bv*{limit}+ba/b{limit}")
    };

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
    let pid = child.id();
    cancel::track(pid);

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

    let status = child.wait();
    cancel::untrack(pid);
    let status = status.map_err(|e| e.to_string())?;
    if cancel::is_cancelled() {
        return Err(cancel::CANCELLED_MSG.to_string());
    }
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
    // "native" já vem em H.264/MP4 do yt-dlp: só recodifica se houver corte (corte exige quadro exato)
    let native = req.codec == "native";
    let encode_codec = if native { "h264" } else { req.codec.as_str() };
    let passthrough = native || req.codec == "copy";

    // Corte aproximado: copia o vídeo nos keyframes, sem recodificar
    if let (true, Some(c)) = (cut.is_some() && !req.exact_cut && passthrough, cut.as_ref()) {
        let temp = stage.join("corte.mp4");
        emit(app, 0, "Cortando…");
        convert::cut_keyframes(app, &source, &temp, c)?;
        let dest = unique_destination(folder, &format!("{stem}_recorte.mp4"));
        fs::rename(&temp, &dest).map_err(|e| e.to_string())?;
        emit(app, 100, "Concluído");
        return Ok(dest.display().to_string());
    }

    let needs_encode = cut.is_some() || (!native && req.codec != "copy");

    // Sem recodificar e sem corte: o arquivo baixado já é o resultado
    if !needs_encode {
        let mut final_src = source.clone();
        if native {
            // Se o áudio não for AAC, troca só o áudio; o vídeo continua sem recodificar
            let ffmpeg = tools::resolve(app, "ffmpeg");
            if convert::audio_codec(&ffmpeg, &source).as_deref() != Some("aac") {
                emit(app, 0, "Ajustando o áudio…");
                let fixed = stage.join("audio_aac.mp4");
                convert::remux_audio_aac(app, &source, &fixed)?;
                final_src = fixed;
            }
        }
        let ext = final_src.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
        let dest = unique_destination(folder, &format!("{stem}.{ext}"));
        fs::rename(&final_src, &dest).map_err(|e| e.to_string())?;
        emit(app, 100, "Concluído");
        return Ok(dest.display().to_string());
    }

    let suffix = match (cut.is_some(), encode_codec) {
        (true, "copy") => "_recorte".to_string(),
        (true, codec) => format!("_recorte_{codec}"),
        (false, codec) => format!("_{codec}"),
    };
    let name = format!("{stem}{suffix}.{}", convert::extension(encode_codec));

    let temp_out = stage.join(format!("saida.{}", convert::extension(encode_codec)));
    emit(app, 0, "Convertendo…");
    convert::encode(app, &source, &temp_out, encode_codec, &req.hw, cut.as_ref(), |p| {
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
    cancel::begin();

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
