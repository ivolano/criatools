use crate::tools;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use tauri::AppHandle;

#[derive(Serialize, Clone)]
pub struct HwOption {
    /// cpu | nvenc | qsv | amf
    pub id: String,
    pub label: String,
}

/// Ordem de preferência no modo automático: NVIDIA, Intel, AMD
const GPU_ORDER: [&str; 3] = ["nvenc", "qsv", "amf"];

fn gpu_label(gpu: &str) -> &'static str {
    match gpu {
        "nvenc" => "NVIDIA (NVENC)",
        "qsv" => "Intel (Quick Sync)",
        "amf" => "AMD (AMF)",
        _ => "Processador (CPU)",
    }
}

/// Nome do codificador do ffmpeg para cada combinação de codec e GPU.
fn encoder_name(codec: &str, gpu: &str) -> Option<&'static str> {
    match (codec, gpu) {
        ("h264", "nvenc") => Some("h264_nvenc"),
        ("h264", "qsv") => Some("h264_qsv"),
        ("h264", "amf") => Some("h264_amf"),
        ("h265", "nvenc") => Some("hevc_nvenc"),
        ("h265", "qsv") => Some("hevc_qsv"),
        ("h265", "amf") => Some("hevc_amf"),
        _ => None,
    }
}

/// Resultado do teste de cada codificador, guardado para não repetir o teste.
static CACHE: OnceLock<Mutex<HashMap<&'static str, bool>>> = OnceLock::new();

/// Confere de verdade se a GPU codifica: primeiro se o ffmpeg foi compilado com o codificador,
/// depois com uma codificação de teste de um quadro (driver ausente ou GPU antiga falham aqui).
fn works(app: &AppHandle, enc: &'static str) -> bool {
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(v) = cache.lock().ok().and_then(|m| m.get(enc).copied()) {
        return v;
    }

    let ffmpeg = tools::resolve(app, "ffmpeg");
    let listed = tools::command(&ffmpeg)
        .args(["-hide_banner", "-encoders"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains(enc))
        .unwrap_or(false);

    let ok = listed
        && tools::command(&ffmpeg)
            .args([
                "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i",
                "color=c=black:s=320x240:d=0.2", "-frames:v", "1", "-c:v", enc, "-f", "null", "-",
            ])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);

    if let Ok(mut m) = cache.lock() {
        m.insert(enc, ok);
    }
    ok
}

/// GPUs que conseguem codificar o codec pedido, na ordem de preferência.
fn gpus_for(app: &AppHandle, codec: &str) -> Vec<&'static str> {
    GPU_ORDER
        .iter()
        .copied()
        .filter(|gpu| encoder_name(codec, gpu).map_or(false, |enc| works(app, enc)))
        .collect()
}

/// Opções exibidas ao usuário: sempre o processador, depois as GPUs encontradas.
pub fn options(app: &AppHandle, codec: &str) -> Vec<HwOption> {
    let mut list = vec![HwOption {
        id: "cpu".into(),
        label: gpu_label("cpu").into(),
    }];
    for gpu in gpus_for(app, codec) {
        list.push(HwOption {
            id: gpu.into(),
            label: gpu_label(gpu).into(),
        });
    }
    list
}

/// Decide qual codificador usar. `mode` é "auto", "cpu" ou o id de uma GPU.
/// Se a GPU escolhida não estiver disponível, usa o processador.
pub fn choose(app: &AppHandle, codec: &str, mode: &str) -> String {
    match mode {
        "cpu" => "cpu".into(),
        "auto" => gpus_for(app, codec)
            .first()
            .map(|g| g.to_string())
            .unwrap_or_else(|| "cpu".into()),
        gpu => {
            if gpus_for(app, codec).iter().any(|g| *g == gpu) {
                gpu.to_string()
            } else {
                "cpu".into()
            }
        }
    }
}
