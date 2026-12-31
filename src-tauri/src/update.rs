//! Atualização automática por canal.
//!
//! - **Oficial:** `latest.json` da última release publicada (branch main).
//! - **Dev:** `latest-dev.json` da pré-release fixa `dev-latest`, gerada a cada
//!   push na branch dev pelo workflow `dev-release.yml` (versões
//!   `0.4.0-dev.N`). Como é pré-lançamento, ela nunca vira a "latest" do
//!   GitHub e não interfere no canal oficial.
//!
//! A checagem e a instalação rodam no Rust porque o endpoint e o
//! comparador de versão só podem ser trocados em tempo de execução por
//! aqui. No canal oficial o comparador aceita qualquer versão diferente
//! da instalada: é o que permite voltar de uma build dev (número maior,
//! ex. 0.4.0-dev.12) para a oficial (ex. 0.3.0) pelo próprio app. No
//! canal dev vale a regra normal: só oferece se for mais nova.

use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::{Update, UpdaterExt};

const OFFICIAL_ENDPOINT: &str =
    "https://github.com/ivolano/criatools/releases/latest/download/latest.json";
const DEV_ENDPOINT: &str =
    "https://github.com/ivolano/criatools/releases/download/dev-latest/latest-dev.json";

/// Atualização encontrada na última checagem, esperando o clique em
/// "Atualizar agora".
static PENDING: Mutex<Option<Update>> = Mutex::new(None);

#[derive(Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    pub channel: String,
}

fn endpoint(channel: &str) -> &'static str {
    if channel == "dev" {
        DEV_ENDPOINT
    } else {
        OFFICIAL_ENDPOINT
    }
}

/// Verifica se há versão nova no canal escolhido nas configurações.
/// Devolve `None` quando já está na versão do canal.
pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let channel = crate::settings::update_channel(app);
    let url = url::Url::parse(endpoint(&channel)).map_err(|e| e.to_string())?;

    let mut builder = app
        .updater_builder()
        .endpoints(vec![url])
        .map_err(|e| e.to_string())?;
    if channel != "dev" {
        // Canal oficial: oferece a versão publicada mesmo se o número for
        // menor que o da build dev instalada (volta ao oficial pelo app).
        builder = builder.version_comparator(|current, update| update.version != current);
    }

    let update = builder
        .build()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;

    match update {
        Some(update) => {
            let info = UpdateInfo {
                version: update.version.clone(),
                current_version: update.current_version.clone(),
                channel,
            };
            *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(update);
            Ok(Some(info))
        }
        None => {
            *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = None;
            Ok(None)
        }
    }
}

/// Baixa e instala a atualização encontrada por `check`, emitindo o
/// progresso para a interface pelo evento `update-progress`
/// ({percent} durante o download, {finished:true} ao instalar).
/// No Windows o instalador fecha o app e abre de novo sozinho.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let update = PENDING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .ok_or_else(|| "nenhuma atualização esperando instalação".to_string())?;

    let app_progress = app.clone();
    let app_finished = app.clone();
    let mut received: u64 = 0;
    update
        .download_and_install(
            move |chunk_length, content_length| {
                received += chunk_length as u64;
                if let Some(total) = content_length {
                    if total > 0 {
                        let percent = (received * 100 / total).min(100);
                        let _ = app_progress
                            .emit("update-progress", serde_json::json!({ "percent": percent }));
                    }
                }
            },
            move || {
                let _ = app_finished.emit(
                    "update-progress",
                    serde_json::json!({ "percent": 100, "finished": true }),
                );
            },
        )
        .await
        .map_err(|e| e.to_string())
}
