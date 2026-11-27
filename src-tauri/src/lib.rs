mod tools;
mod ytdlp;

use tauri::AppHandle;

#[tauri::command]
fn tools_status(app: AppHandle) -> tools::ToolsStatus {
    tools::status(&app)
}

#[tauri::command]
async fn analyze(app: AppHandle, url: String) -> Result<ytdlp::VideoInfo, String> {
    // yt-dlp bloqueia; roda fora da thread principal para a janela não travar
    tauri::async_runtime::spawn_blocking(move || ytdlp::analyze(&app, &url))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn save_thumbnail(app: AppHandle, url: String, folder: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || ytdlp::save_thumbnail(&app, &url, &folder))
        .await
        .map_err(|e| e.to_string())?
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![tools_status, analyze, save_thumbnail])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o CRIATOOLS");
}
