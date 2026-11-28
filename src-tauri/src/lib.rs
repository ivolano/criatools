mod convert;
mod download;
mod preview;
mod setup;
mod tools;
mod ytdlp;

use tauri::AppHandle;

#[tauri::command]
fn check_requirements(app: AppHandle) -> tools::RequirementsReport {
    tools::check(&app)
}

#[tauri::command]
async fn install_tool(app: AppHandle, tool: String) -> Result<(), String> {
    setup::install(app, tool).await
}

/// Abre uma pasta ou página no Windows (pasta no Explorer, URL no navegador padrão).
#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(&path)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("abrir pastas e páginas está disponível apenas no Windows".to_string())
    }
}

#[tauri::command]
async fn analyze(app: AppHandle, url: String) -> Result<ytdlp::VideoInfo, String> {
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

#[tauri::command]
async fn convert_file(
    app: AppHandle,
    input: String,
    folder: String,
    codec: String,
) -> Result<String, String> {
    convert::convert_file(app, input, folder, codec).await
}

#[tauri::command]
async fn download_video(app: AppHandle, req: download::Request) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || download::run(&app, req))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn prepare_preview(app: AppHandle, url: String, id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || preview::prepare(&app, &url, &id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn frame_at(app: AppHandle, path: String, seconds: f64) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || preview::frame_at(&app, &path, seconds))
        .await
        .map_err(|e| e.to_string())?
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            check_requirements,
            install_tool,
            open_path,
            analyze,
            save_thumbnail,
            convert_file,
            download_video,
            prepare_preview,
            frame_at
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o CRIATOOLS");
}
