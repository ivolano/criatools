mod cancel;
mod convert;
mod download;
mod hw;
mod premiere;
mod preview;
mod settings;
mod setup;
mod tools;
mod update;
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

/// Abre o Explorer dentro da pasta do arquivo, com o próprio arquivo selecionado (Windows).
#[tauri::command]
fn reveal_file(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // raw_arg evita que o Rust envolva o caminho em aspas de forma que o Explorer não entende
        std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", path))
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("mostrar arquivos no Explorer está disponível apenas no Windows".to_string())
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
    hw: String,
) -> Result<String, String> {
    convert::convert_file(app, input, folder, codec, hw).await
}

/// Cancela o download em andamento: encerra o yt-dlp e o ffmpeg; os arquivos parciais são apagados
#[tauri::command]
fn cancel_download() {
    cancel::cancel();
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

#[tauri::command]
fn get_settings(app: AppHandle) -> settings::View {
    settings::get(&app)
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: settings::Settings) -> Result<(), String> {
    settings::save(&app, settings)
}

#[tauri::command]
fn detect_browsers() -> Vec<settings::BrowserInfo> {
    settings::detect()
}

#[tauri::command]
async fn import_cookies(app: AppHandle, path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || settings::import(&app, &path))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn remove_cookies(app: AppHandle) -> Result<(), String> {
    settings::remove(&app)
}

/// Canal de atualização escolhido: "oficial" ou "dev"
#[tauri::command]
fn get_update_channel(app: AppHandle) -> String {
    settings::update_channel(&app)
}

#[tauri::command]
fn set_update_channel(app: AppHandle, channel: String) -> Result<(), String> {
    settings::set_update_channel(&app, &channel)
}

/// Verifica versão nova no canal escolhido; None = já está na versão do canal
#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<update::UpdateInfo>, String> {
    update::check(&app).await
}

/// Baixa e instala a atualização encontrada por check_update
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    update::install(&app).await
}

/// Enfileira um arquivo para o painel do Premiere importar na bin "Criatools".
/// Se o Premiere estiver fechado, o pedido espera na fila enquanto o app estiver aberto.
#[tauri::command]
fn send_to_premiere(file: String) -> String {
    premiere::enqueue("Criatools", vec![file])
}

/// Opções de processador/GPU para o codec pedido (testa os codificadores na primeira vez)
#[tauri::command]
async fn hardware_options(app: AppHandle, codec: String) -> Result<Vec<hw::HwOption>, String> {
    tauri::async_runtime::spawn_blocking(move || hw::options(&app, &codec))
        .await
        .map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Painel do Premiere: instala/atualiza a extensão CEP e sobe a
            // ponte local. Nada aqui pode impedir o app de abrir.
            let handle = app.handle().clone();
            std::thread::spawn(move || premiere::install_extension(&handle));
            premiere::start(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            check_requirements,
            install_tool,
            open_path,
            reveal_file,
            analyze,
            save_thumbnail,
            convert_file,
            download_video,
            cancel_download,
            prepare_preview,
            frame_at,
            get_settings,
            save_settings,
            detect_browsers,
            import_cookies,
            remove_cookies,
            hardware_options,
            get_update_channel,
            set_update_channel,
            check_update,
            install_update,
            send_to_premiere
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o CRIATOOLS");
}
