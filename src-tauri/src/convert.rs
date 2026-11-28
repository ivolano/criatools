use crate::tools;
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

/// Argumentos de codec para cada formato de edição.
pub fn preset(codec: &str) -> Result<Vec<&'static str>, String> {
    match codec {
        "h264" => Ok(vec![
            "-c:v", "libx264", "-preset", "medium", "-crf", "17", "-pix_fmt", "yuv420p",
            "-c:a", "aac", "-b:a", "320k", "-movflags", "+faststart",
        ]),
        "h265" => Ok(vec![
            "-c:v", "libx265", "-preset", "medium", "-crf", "20", "-pix_fmt", "yuv420p",
            "-tag:v", "hvc1", "-c:a", "aac", "-b:a", "320k", "-movflags", "+faststart",
        ]),
        "prores" => Ok(vec![
            "-c:v", "prores_ks", "-profile:v", "3", "-pix_fmt", "yuv422p10le",
            "-c:a", "pcm_s16le",
        ]),
        "dnxhr" => Ok(vec![
            "-c:v", "dnxhd", "-profile:v", "dnxhr_hq", "-pix_fmt", "yuv422p",
            "-c:a", "pcm_s16le",
        ]),
        "mjpeg" => Ok(vec![
            "-c:v", "mjpeg", "-q:v", "2", "-pix_fmt", "yuvj422p", "-c:a", "pcm_s16le",
        ]),
        _ => Err("formato de saída desconhecido".to_string()),
    }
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

/// Codifica `src` em `out` com o codec pedido, opcionalmente cortando um trecho.
/// `copy` com corte vira H.264: copiar o stream só corta nos keyframes, então não seria exato.
/// `on_percent` recebe o progresso de 0 a 99; o chamador marca 100 ao final.
pub fn encode(
    app: &AppHandle,
    src: &Path,
    out: &Path,
    codec: &str,
    cut: Option<&Cut>,
    mut on_percent: impl FnMut(u32),
) -> Result<(), String> {
    let codec = if codec == "copy" { "h264" } else { codec };
    let args = preset(codec)?;
    let ffmpeg = tools::resolve(app, "ffmpeg");

    let total = match cut {
        Some(c) => c.length.unwrap_or_else(|| {
            (probe_duration(&ffmpeg, src).unwrap_or(0.0) - c.start).max(0.0)
        }),
        None => probe_duration(&ffmpeg, src).unwrap_or(0.0),
    };

    let mut cmd = tools::command(&ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostats", "-y"]);
    if let Some(c) = cut {
        // -ss antes do -i com recodificação é preciso ao frame
        cmd.arg("-ss").arg(format!("{:.3}", c.start));
    }
    cmd.arg("-i").arg(src);
    if let Some(len) = cut.and_then(|c| c.length) {
        cmd.arg("-t").arg(format!("{:.3}", len));
    }
    cmd.args(&args)
        // progresso legível em stdout, uma linha por atualização
        .args(["-progress", "pipe:1"])
        .arg(out)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("não consegui executar o ffmpeg: {e}"))?;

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

    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(err.lines().last().unwrap_or("falha na conversão").to_string());
    }
    Ok(())
}

/// Converte um arquivo local e salva o resultado na pasta escolhida.
fn run(app: &AppHandle, input: &str, folder: &str, codec: &str) -> Result<String, String> {
    let src = PathBuf::from(input);
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("video");
    let out = PathBuf::from(folder).join(format!("{stem}_{codec}.{}", extension(codec)));

    emit(app, 0, "Convertendo…");
    encode(app, &src, &out, codec, None, |p| emit(app, p, "Convertendo…"))?;
    emit(app, 100, "Concluído");
    Ok(out.display().to_string())
}

pub async fn convert_file(
    app: AppHandle,
    input: String,
    folder: String,
    codec: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || run(&app, &input, &folder, &codec))
        .await
        .map_err(|e| e.to_string())?
}
