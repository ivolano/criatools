use crate::{cancel, hw, tools};
use serde::Serialize;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tauri::{AppHandle, Emitter};

/// Trecho a ser cortado: início em segundos e duração (None = até o fim).
pub struct Cut {
    pub start: f64,
    pub length: Option<f64>,
}

#[derive(Serialize, Clone)]
struct ConvertProgress {
    percent: u32,
    stage: String,
}

fn emit(app: &AppHandle, percent: u32, stage: &str) {
    let _ = app.emit(
        "convert-progress",
        ConvertProgress {
            percent,
            stage: stage.to_string(),
        },
    );
}

/// Argumentos de vídeo para H.264 e H.265 conforme o codificador escolhido.
/// `hw` é "cpu", "nvenc" (NVIDIA), "qsv" (Intel) ou "amf" (AMD).
/// Os valores de qualidade miram no mesmo nível visual do CPU; a GPU costuma gerar arquivo maior.
fn hevc_or_avc(codec: &str, hw: &str) -> Vec<&'static str> {
    match (codec, hw) {
        ("h264", "nvenc") => vec!["-c:v", "h264_nvenc", "-preset", "p5", "-rc", "vbr", "-cq", "19", "-b:v", "0"],
        ("h264", "qsv") => vec!["-c:v", "h264_qsv", "-global_quality", "19"],
        ("h264", "amf") => vec!["-c:v", "h264_amf", "-quality", "quality", "-rc", "cqp", "-qp_i", "18", "-qp_p", "20"],
        ("h264", _) => vec!["-c:v", "libx264", "-preset", "medium", "-crf", "17"],
        ("h265", "nvenc") => vec!["-c:v", "hevc_nvenc", "-preset", "p5", "-rc", "vbr", "-cq", "22", "-b:v", "0"],
        ("h265", "qsv") => vec!["-c:v", "hevc_qsv", "-global_quality", "22"],
        ("h265", "amf") => vec!["-c:v", "hevc_amf", "-quality", "quality", "-rc", "cqp", "-qp_i", "20", "-qp_p", "22"],
        _ => vec!["-c:v", "libx265", "-preset", "medium", "-crf", "20"],
    }
}

/// Argumentos de codec para cada formato de edição.
pub fn preset(codec: &str, hw: &str) -> Result<Vec<String>, String> {
    let mut args: Vec<&str> = match codec {
        "h264" => hevc_or_avc(codec, hw),
        "h265" => {
            let mut v = hevc_or_avc(codec, hw);
            v.extend(["-tag:v", "hvc1"]);
            v
        }
        "prores" => vec!["-c:v", "prores_ks", "-profile:v", "3", "-pix_fmt", "yuv422p10le", "-c:a", "pcm_s16le"],
        "dnxhr" => vec!["-c:v", "dnxhd", "-profile:v", "dnxhr_hq", "-pix_fmt", "yuv422p", "-c:a", "pcm_s16le"],
        "mjpeg" => vec!["-c:v", "mjpeg", "-q:v", "2", "-pix_fmt", "yuvj422p", "-c:a", "pcm_s16le"],
        _ => return Err("formato de saída desconhecido".to_string()),
    };
    if codec == "h264" || codec == "h265" {
        args.extend(["-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "320k", "-movflags", "+faststart"]);
    }
    Ok(args.into_iter().map(String::from).collect())
}

/// Extensão de arquivo para cada formato de saída.
pub fn extension(codec: &str) -> &'static str {
    match codec {
        "prores" | "dnxhr" | "mjpeg" => "mov",
        _ => "mp4",
    }
}

/// Lê a duração pela linha "Duration:" que o próprio ffmpeg imprime.
pub fn probe_duration(ffmpeg: &PathBuf, src: &Path) -> Option<f64> {
    let out = tools::command(ffmpeg)
        .args(["-hide_banner", "-i"])
        .arg(src)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stderr);
    let line = text.lines().find(|l| l.contains("Duration:"))?;
    let raw = line.split("Duration:").nth(1)?.split(',').next()?.trim();

    let mut parts = raw.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let s: f64 = parts.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + s)
}

/// Codec do primeiro stream de áudio, lido da saída do ffmpeg (ex.: "aac", "opus").
pub fn audio_codec(ffmpeg: &PathBuf, src: &Path) -> Option<String> {
    let out = tools::command(ffmpeg)
        .args(["-hide_banner", "-i"])
        .arg(src)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stderr);
    let line = text.lines().find(|l| l.contains("Audio:"))?;
    let codec = line.split("Audio:").nth(1)?.trim();
    codec
        .split(|c: char| c == ',' || c == '(' || c.is_whitespace())
        .next()
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase())
}

/// Mantém o vídeo como está (sem recodificar) e converte só o áudio para AAC, o formato de áudio mais compatível.
pub fn remux_audio_aac(app: &AppHandle, src: &Path, out: &Path) -> Result<(), String> {
    let ffmpeg = tools::resolve(app, "ffmpeg");
    let result = tools::command(&ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(src)
        .args(["-c:v", "copy", "-c:a", "aac", "-b:a", "320k", "-movflags", "+faststart"])
        .arg(out)
        .output()
        .map_err(|e| format!("não consegui executar o ffmpeg: {e}"))?;
    if !result.status.success() {
        let err = String::from_utf8_lossy(&result.stderr);
        return Err(err.lines().last().unwrap_or("falha ao ajustar o áudio").to_string());
    }
    Ok(())
}

/// Corte sem recodificar o vídeo: rápido e sem perda, mas começa no keyframe anterior ao início pedido.
/// O áudio vai para AAC para que o arquivo seja compatível com editores.
pub fn cut_keyframes(app: &AppHandle, src: &Path, out: &Path, cut: &Cut) -> Result<(), String> {
    let ffmpeg = tools::resolve(app, "ffmpeg");
    let mut cmd = tools::command(&ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-ss"])
        .arg(format!("{:.3}", cut.start))
        .arg("-i")
        .arg(src);
    if let Some(len) = cut.length {
        cmd.arg("-t").arg(format!("{:.3}", len));
    }
    let result = cmd
        .args(["-c:v", "copy", "-c:a", "aac", "-b:a", "320k", "-movflags", "+faststart"])
        .arg(out)
        .output()
        .map_err(|e| format!("não consegui executar o ffmpeg: {e}"))?;
    if !result.status.success() {
        let err = String::from_utf8_lossy(&result.stderr);
        return Err(err.lines().last().unwrap_or("falha no corte").to_string());
    }
    Ok(())
}

/// Uma execução do ffmpeg com os argumentos dados.
fn run_ffmpeg(
    ffmpeg: &PathBuf,
    src: &Path,
    out: &Path,
    args: &[String],
    cut: Option<&Cut>,
    total: f64,
    on_percent: &mut dyn FnMut(u32),
) -> Result<(), String> {
    let mut cmd = tools::command(ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostats", "-y"]);
    if let Some(c) = cut {
        // -ss antes do -i com recodificação é preciso ao frame
        cmd.arg("-ss").arg(format!("{:.3}", c.start));
    }
    cmd.arg("-i").arg(src);
    if let Some(len) = cut.and_then(|c| c.length) {
        cmd.arg("-t").arg(format!("{:.3}", len));
    }
    cmd.args(args)
        // progresso legível em stdout, uma linha por atualização
        .args(["-progress", "pipe:1"])
        .arg(out)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("não consegui executar o ffmpeg: {e}"))?;
    let pid = child.id();
    cancel::track(pid);

    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(us) = line.strip_prefix("out_time_us=") {
                if let Ok(us) = us.trim().parse::<f64>() {
                    if total > 0.0 {
                        on_percent(((us / 1e6) / total * 100.0).clamp(0.0, 99.0) as u32);
                    }
                }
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
        return Err(err.lines().last().unwrap_or("falha na conversão").to_string());
    }
    Ok(())
}

/// Codifica `src` em `out` com o codec pedido, opcionalmente cortando um trecho.
/// `copy` com corte vira H.264: copiar o stream só corta nos keyframes, então não seria exato.
/// `hw_mode` é "auto", "cpu" ou o id de uma GPU; só vale para H.264 e H.265.
/// No modo automático, se a GPU falhar, a conversão é refeita na CPU.
/// `on_percent` recebe o progresso de 0 a 99; o chamador marca 100 ao final.
pub fn encode(
    app: &AppHandle,
    src: &Path,
    out: &Path,
    codec: &str,
    hw_mode: &str,
    cut: Option<&Cut>,
    mut on_percent: impl FnMut(u32),
) -> Result<(), String> {
    if cancel::is_cancelled() {
        return Err(cancel::CANCELLED_MSG.to_string());
    }
    let codec = if codec == "copy" { "h264" } else { codec };
    let ffmpeg = tools::resolve(app, "ffmpeg");

    let total = match cut {
        Some(c) => c.length.unwrap_or_else(|| {
            (probe_duration(&ffmpeg, src).unwrap_or(0.0) - c.start).max(0.0)
        }),
        None => probe_duration(&ffmpeg, src).unwrap_or(0.0),
    };

    let uses_hw = codec == "h264" || codec == "h265";
    let hw = if uses_hw {
        hw::choose(app, codec, hw_mode)
    } else {
        "cpu".to_string()
    };

    let args = preset(codec, &hw)?;
    match run_ffmpeg(&ffmpeg, src, out, &args, cut, total, &mut on_percent) {
        Ok(()) => Ok(()),
        // Cancelado não é falha da GPU: não tenta de novo no processador
        Err(_) if hw != "cpu" && hw_mode == "auto" && !cancel::is_cancelled() => {
            let args = preset(codec, "cpu")?;
            run_ffmpeg(&ffmpeg, src, out, &args, cut, total, &mut on_percent)
        }
        Err(e) => Err(e),
    }
}

/// Converte um arquivo local e salva o resultado na pasta escolhida.
fn run(app: &AppHandle, input: &str, folder: &str, codec: &str, hw_mode: &str) -> Result<String, String> {
    cancel::begin();
    let src = PathBuf::from(input);
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("video");
    let out = PathBuf::from(folder).join(format!("{stem}_{codec}.{}", extension(codec)));

    emit(app, 0, "Convertendo…");
    encode(app, &src, &out, codec, hw_mode, None, |p| emit(app, p, "Convertendo…"))?;
    emit(app, 100, "Concluído");
    Ok(out.display().to_string())
}

pub async fn convert_file(
    app: AppHandle,
    input: String,
    folder: String,
    codec: String,
    hw: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || run(&app, &input, &folder, &codec, &hw))
        .await
        .map_err(|e| e.to_string())?
}
