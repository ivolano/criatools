import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';

const $ = (id) => document.getElementById(id);
const FOLDER_KEY = 'criatools.folder';

const state = {
  info: null,
  folder: readStoredFolder(),
};

// ---------- utilitários ----------

// localStorage pode falhar; a pasta continua válida só durante a sessão
function readStoredFolder() {
  try {
    return localStorage.getItem(FOLDER_KEY) || '';
  } catch {
    return '';
  }
}

function setFolder(folder) {
  state.folder = folder;
  try {
    localStorage.setItem(FOLDER_KEY, folder);
  } catch {
    /* sem armazenamento: segue só em memória */
  }
  $('folder').textContent = folder || 'Nenhuma pasta escolhida';
  $('folder').title = folder;
}

function setStatus(msg, kind = '') {
  const el = $('status');
  el.textContent = msg;
  el.className = `status ${kind}`.trim();
}

function fmtTime(sec) {
  sec = Math.max(0, Math.round(sec));
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = sec % 60;
  const p = (n) => String(n).padStart(2, '0');
  return h ? `${h}:${p(m)}:${p(s)}` : `${m}:${p(s)}`;
}

function setBusy(busy) {
  $('analyze').disabled = busy;
}

// ---------- seletor de intervalo ----------

function updateRange() {
  const start = Number($('start').value);
  const end = Number($('end').value);
  $('startLabel').textContent = fmtTime(start);
  $('endLabel').textContent = fmtTime(end);
  $('clipLength').textContent = `Trecho: ${fmtTime(end - start)}`;
}

// Os sliders nunca se cruzam: início fica sempre pelo menos 1 s antes do fim
function onStartInput() {
  const end = Number($('end').value);
  if (Number($('start').value) >= end) $('start').value = Math.max(0, end - 1);
  updateRange();
}

function onEndInput() {
  const start = Number($('start').value);
  if (Number($('end').value) <= start) $('end').value = Math.min(Number($('end').max), start + 1);
  updateRange();
}

// ---------- ações ----------

async function checkTools() {
  try {
    const t = await invoke('tools_status');
    $('tools').textContent = `yt-dlp ${t.ytdlp ? '✓' : '✗'}   ·   ffmpeg ${t.ffmpeg ? '✓' : '✗'}`;
    $('tools').className = t.ytdlp && t.ffmpeg ? 'ok' : 'warn';
  } catch (e) {
    $('tools').textContent = `Erro ao verificar ferramentas: ${e}`;
    $('tools').className = 'warn';
  }
}

async function analyze() {
  const url = $('url').value.trim();
  if (!/^https?:\/\//i.test(url)) {
    return setStatus('Cole um link válido (https://...).', 'err');
  }

  setBusy(true);
  setStatus('Obtendo informações do vídeo…');

  try {
    const info = await invoke('analyze', { url });
    state.info = info;

    $('title').textContent = info.title;
    $('meta').textContent = [info.uploader, fmtTime(info.duration)].filter(Boolean).join(' · ');
    $('thumb').src = info.thumbnail || '';
    $('thumb').hidden = !info.thumbnail;

    $('quality').innerHTML = [
      '<option value="0">Melhor disponível</option>',
      ...info.heights.map((h) => `<option value="${h}">${h}p</option>`),
    ].join('');

    const end = Math.max(1, Math.floor(info.duration));
    for (const id of ['start', 'end']) $(id).max = end;
    $('start').value = 0;
    $('end').value = end;

    $('card').hidden = false;
    $('timeline').hidden = false;
    updateRange();
    setStatus(`${info.heights.length} qualidades disponíveis.`, 'ok');
  } catch (e) {
    state.info = null;
    $('card').hidden = true;
    $('timeline').hidden = true;
    setStatus(String(e), 'err');
  } finally {
    setBusy(false);
  }
}

async function pickFolder() {
  const dir = await open({
    directory: true,
    multiple: false,
    defaultPath: state.folder || undefined,
  });
  if (dir) setFolder(dir);
}

async function saveThumbnail() {
  if (!state.info) return;
  if (!state.folder) return setStatus('Escolha uma pasta de download primeiro.', 'warn');

  try {
    setStatus('Salvando thumbnail…');
    await invoke('save_thumbnail', { url: $('url').value.trim(), folder: state.folder });
    setStatus('Thumbnail salva na pasta de download.', 'ok');
  } catch (e) {
    setStatus(String(e), 'err');
  }
}

// ---------- inicialização ----------

$('analyze').onclick = analyze;
$('url').addEventListener('keydown', (e) => {
  if (e.key === 'Enter') analyze();
});
$('pickFolder').onclick = pickFolder;
$('saveThumb').onclick = saveThumbnail;
$('start').addEventListener('input', onStartInput);
$('end').addEventListener('input', onEndInput);

setFolder(state.folder);
checkTools();
