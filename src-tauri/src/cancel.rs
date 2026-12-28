//! Cancelamento de downloads e conversões: guarda os processos em andamento para poder encerrá-los.
#[cfg(windows)]
use crate::tools;
#[cfg(windows)]
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Mensagem devolvida quando a operação foi cancelada pelo usuário
pub const CANCELLED_MSG: &str = "cancelado pelo usuário";

static CANCELLED: AtomicBool = AtomicBool::new(false);
static RUNNING: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// Início de uma nova operação: limpa qualquer cancelamento anterior.
pub fn begin() {
    CANCELLED.store(false, Ordering::SeqCst);
    if let Ok(mut running) = RUNNING.lock() {
        running.clear();
    }
}

pub fn is_cancelled() -> bool {
    CANCELLED.load(Ordering::SeqCst)
}

/// Registra um processo recém-iniciado. Se o cancelamento já foi pedido, ele é encerrado na hora.
pub fn track(pid: u32) {
    if let Ok(mut running) = RUNNING.lock() {
        running.push(pid);
    }
    if is_cancelled() {
        kill(pid);
    }
}

/// Remove da lista um processo que já terminou.
pub fn untrack(pid: u32) {
    if let Ok(mut running) = RUNNING.lock() {
        running.retain(|p| *p != pid);
    }
}

/// Pede o cancelamento e encerra os processos em andamento.
pub fn cancel() {
    CANCELLED.store(true, Ordering::SeqCst);
    let pids: Vec<u32> = RUNNING.lock().map(|r| r.clone()).unwrap_or_default();
    for pid in pids {
        kill(pid);
    }
}

fn kill(pid: u32) {
    #[cfg(windows)]
    {
        // /T encerra também os processos filhos (ex.: o ffmpeg que o yt-dlp inicia para juntar áudio e vídeo)
        let _ = tools::command(&PathBuf::from("taskkill"))
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .output();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("kill")
            .args(["-9", &pid.to_string()])
            .output();
    }
}
