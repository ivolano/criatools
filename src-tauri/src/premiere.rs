//! Ponte com o painel do Premiere Pro (CEP, em `premiere-cep/`).
//!
//! O painel roda dentro do Premiere e fala com o Criatools por HTTP local,
//! sempre em 127.0.0.1:47831 e com o cabeçalho `X-Criatools-Token`:
//!
//! | Método | Rota                  | Resposta                                        |
//! |--------|-----------------------|-------------------------------------------------|
//! | GET    | /api/ping             | 200 {"app":"criatools","version":"..."}         |
//! | GET    | /api/jobs/next        | 204 sem pedido, ou 200 {"id","bin","files"}     |
//! | POST   | /api/jobs/{id}/result | 200; corpo {"ok":true,"imported":N} ou erro     |
//!
//! O token é gerado por instalação e fica em
//! `%APPDATA%\com.criatools.app\bridge-token.txt`, de onde o painel o lê.
//! Sem o token a resposta é 401. Nada aqui pode impedir o app de abrir:
//! se a porta estiver ocupada ou a cópia do painel falhar, o Criatools
//! segue funcionando e só a ponte com o Premiere fica indisponível.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub const PORT: u16 = 47831;
const TOKEN_FILE: &str = "bridge-token.txt";
#[cfg(windows)]
const EXTENSION_ID: &str = "com.local.criatools";
/// Tamanho máximo aceito de uma requisição do painel (o corpo é pequeno).
const MAX_REQUEST_BYTES: usize = 64 * 1024;

/// Um pedido de importação esperando o painel buscar.
#[derive(Serialize, Clone)]
struct Job {
    id: String,
    bin: String,
    files: Vec<String>,
}

/// Resultado que o painel devolve depois de importar (ou falhar).
#[derive(Deserialize)]
struct JobResult {
    ok: bool,
    #[serde(default)]
    imported: Option<u32>,
    #[serde(default)]
    error: Option<String>,
}

/// Fila de pedidos + contador de ids. Um job sai da fila quando o painel
/// busca em /api/jobs/next; o resultado volta em /api/jobs/{id}/result e
/// é repassado à interface pelo evento `premiere-result`.
static QUEUE: Mutex<VecDeque<Job>> = Mutex::new(VecDeque::new());
static NEXT_ID: Mutex<u64> = Mutex::new(1);

/// Enfileira arquivos para o painel importar na bin indicada.
/// Devolve o id do pedido. Se o Premiere estiver fechado, o pedido fica
/// na fila e é entregue quando o painel abrir (enquanto o app estiver aberto).
pub fn enqueue(bin: &str, files: Vec<String>) -> String {
    let id = {
        let mut next = NEXT_ID.lock().unwrap_or_else(|e| e.into_inner());
        let id = *next;
        *next += 1;
        id.to_string()
    };
    let job = Job {
        id: id.clone(),
        bin: if bin.trim().is_empty() {
            "Criatools".to_string()
        } else {
            bin.to_string()
        },
        files,
    };
    QUEUE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push_back(job);
    id
}

fn config_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok()
}

/// Token da instalação: lê o arquivo existente ou gera um novo (32 bytes
/// aleatórios em hexadecimal) e grava para o painel ler.
fn load_or_create_token(app: &AppHandle) -> Option<String> {
    let dir = config_dir(app)?;
    let path = dir.join(TOKEN_FILE);
    if let Ok(existing) = fs::read_to_string(&path) {
        let existing = existing.trim().to_string();
        if existing.len() >= 32 {
            return Some(existing);
        }
    }
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).ok()?;
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    fs::create_dir_all(&dir).ok()?;
    fs::write(&path, &token).ok()?;
    Some(token)
}

/// Compara tokens sem sair no primeiro byte diferente.
fn token_matches(given: &str, expected: &str) -> bool {
    let (a, b) = (given.as_bytes(), expected.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

/// Sobe o servidor local numa thread própria. Falha em silêncio (porta
/// ocupada por outra instância, por exemplo) sem afetar o app.
pub fn start(app: AppHandle) {
    let Some(token) = load_or_create_token(&app) else {
        return;
    };
    let version = app.package_info().version.to_string();
    std::thread::spawn(move || {
        let Ok(listener) = TcpListener::bind(("127.0.0.1", PORT)) else {
            return;
        };
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let app = app.clone();
            let token = token.clone();
            let version = version.clone();
            std::thread::spawn(move || handle(stream, &app, &token, &version));
        }
    });
}

struct Request {
    method: String,
    path: String,
    token: Option<String>,
    body: String,
}

/// Lê uma requisição HTTP/1.1 simples (cabeçalhos + corpo por Content-Length).
fn read_request(stream: &mut TcpStream) -> Option<Request> {
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        if let Some(pos) = find(&buf, b"\r\n\r\n") {
            break pos + 4;
        }
        if buf.len() > MAX_REQUEST_BYTES {
            return None;
        }
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    };

    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = head.lines();
    let mut first = lines.next()?.split_whitespace();
    let method = first.next()?.to_string();
    let path = first.next()?.to_string();

    let mut token = None;
    let mut content_length = 0usize;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            match name.trim().to_ascii_lowercase().as_str() {
                "x-criatools-token" => token = Some(value.trim().to_string()),
                "content-length" => content_length = value.trim().parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    if content_length > MAX_REQUEST_BYTES {
        return None;
    }

    let mut body = buf[header_end..].to_vec();
    while body.len() < content_length {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(content_length);

    Some(Request {
        method,
        path,
        token,
        body: String::from_utf8_lossy(&body).to_string(),
    })
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn respond(stream: &mut TcpStream, status: u16, body: Option<&str>) {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "Error",
    };
    let body = body.unwrap_or("");
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn handle(mut stream: TcpStream, app: &AppHandle, token: &str, version: &str) {
    let Some(req) = read_request(&mut stream) else {
        return;
    };
    let authorized = req
        .token
        .as_deref()
        .map(|given| token_matches(given, token))
        .unwrap_or(false);
    if !authorized {
        respond(&mut stream, 401, Some(r#"{"error":"token inválido"}"#));
        return;
    }

    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/ping") => {
            let body = serde_json::json!({ "app": "criatools", "version": version });
            respond(&mut stream, 200, Some(&body.to_string()));
        }
        ("GET", "/api/jobs/next") => {
            let job = QUEUE.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
            match job {
                Some(job) => {
                    let body = serde_json::to_string(&job).unwrap_or_else(|_| "{}".into());
                    respond(&mut stream, 200, Some(&body));
                }
                None => respond(&mut stream, 204, None),
            }
        }
        ("POST", path) if path.starts_with("/api/jobs/") && path.ends_with("/result") => {
            let id = path
                .trim_start_matches("/api/jobs/")
                .trim_end_matches("/result")
                .to_string();
            match serde_json::from_str::<JobResult>(&req.body) {
                Ok(result) => {
                    let _ = app.emit(
                        "premiere-result",
                        serde_json::json!({
                            "id": id,
                            "ok": result.ok,
                            "imported": result.imported,
                            "error": result.error,
                        }),
                    );
                    respond(&mut stream, 200, Some(r#"{"ok":true}"#));
                }
                Err(_) => respond(&mut stream, 400, Some(r#"{"error":"corpo inválido"}"#)),
            }
        }
        _ => respond(&mut stream, 404, Some(r#"{"error":"rota desconhecida"}"#)),
    }
}

/// Pasta do painel dentro do instalador (recurso do bundle) ou, rodando em
/// desenvolvimento, a pasta `premiere-cep/` do repositório.
#[cfg(windows)]
fn bundled_extension(app: &AppHandle) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(resource_dir) = app.path().resource_dir() {
        candidates.push(resource_dir.join("premiere-cep").join(EXTENSION_ID));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            // desenvolvimento: src-tauri/target/<perfil>/criatools.exe
            candidates.push(
                dir.join("..")
                    .join("..")
                    .join("..")
                    .join("premiere-cep")
                    .join(EXTENSION_ID),
            );
        }
    }
    candidates
        .into_iter()
        .find(|p| p.join("CSXS").join("manifest.xml").is_file())
}

/// Lista (caminho relativo, conteúdo) de todos os arquivos de uma pasta.
#[cfg(windows)]
fn collect_files(
    root: &Path,
    dir: &Path,
    out: &mut Vec<(PathBuf, Vec<u8>)>,
) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, out)?;
        } else {
            let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
            out.push((rel, fs::read(&path)?));
        }
    }
    Ok(())
}

/// Copia o painel para a pasta de extensões CEP do usuário, só quando
/// algum arquivo difere do que já está lá. Arquivos extras na pasta de
/// destino são removidos, para a versão instalada ser exatamente a do app.
/// Qualquer falha é ignorada: o app abre normalmente sem o painel.
#[cfg(windows)]
pub fn install_extension(app: &AppHandle) {
    let Some(source) = bundled_extension(app) else {
        return;
    };
    let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) else {
        return;
    };
    let dest = appdata
        .join("Adobe")
        .join("CEP")
        .join("extensions")
        .join(EXTENSION_ID);

    let mut files = Vec::new();
    if collect_files(&source, &source, &mut files).is_err() || files.is_empty() {
        return;
    }

    let up_to_date = files.iter().all(|(rel, content)| {
        fs::read(dest.join(rel))
            .map(|installed| &installed == content)
            .unwrap_or(false)
    });
    if !up_to_date {
        // Troca a pasta inteira: apaga e copia de novo, sem sobras da versão anterior.
        let _ = fs::remove_dir_all(&dest);
        for (rel, content) in &files {
            let target = dest.join(rel);
            if let Some(parent) = target.parent() {
                if fs::create_dir_all(parent).is_err() {
                    return;
                }
            }
            if fs::write(&target, content).is_err() {
                return;
            }
        }
    }

    enable_player_debug_mode();
}

#[cfg(not(windows))]
pub fn install_extension(_app: &AppHandle) {}

/// Cria `PlayerDebugMode=1` nas versões 11, 12 e 13 do CEP (equivalente ao
/// `habilitar-debug-cep.reg`), para o Premiere carregar o painel não assinado.
/// Usa o `reg.exe` do próprio Windows, sem pedir administrador (HKCU).
#[cfg(windows)]
fn enable_player_debug_mode() {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    for version in [11, 12, 13] {
        let key = format!(r"HKCU\Software\Adobe\CSXS.{version}");
        let _ = std::process::Command::new("reg")
            .args([
                "add",
                &key,
                "/v",
                "PlayerDebugMode",
                "/t",
                "REG_SZ",
                "/d",
                "1",
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}
