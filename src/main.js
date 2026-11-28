import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getVersion } from '@tauri-apps/api/app';
import { open } from '@tauri-apps/plugin-dialog';

const $ = (id) => document.getElementById(id);
const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];
const FOLDER_KEY = 'criatools.folder';

const state = {
  folder: readStoredFolder(),
  toolsDir: '',
  // baixar
  dlUrl: '',
  dlInfo: null,
  proxyPath: '',
  activeHandle: 'end',
  // miniatura
  thUrl: '',
  thInfo: null,
  // converter
  cvFile: '',
  cvFolderUsed: '',
};

// Páginas oficiais e passos para instalar manualmente
const OFFICIAL = {
  ytdlp: 'https://github.com/yt-dlp/yt-dlp/releases',
  ffmpeg: 'https://www.gyan.dev/ffmpeg/builds/',
};

const MANUAL = {
  ytdlp: [
    'Clique em "Abrir página oficial".',
    'Procure o arquivo chamado yt-dlp.exe e baixe-o.',
    'Clique em "Abrir pasta de ferramentas" e copie o arquivo para dentro dela.',
    'Volte aqui e clique em "Verificar novamente".',
  ],
  ffmpeg: [
    'Clique em "Abrir página oficial".',
    'Baixe o pacote "release essentials" (um arquivo .zip).',
    'Abra o .zip, entre na pasta "bin" e copie o arquivo ffmpeg.exe.',
    'Clique em "Abrir pasta de ferramentas" e cole o arquivo lá.',
    'Volte aqui e clique em "Verificar novamente".',
  ],
};

// ---------- utilitários ----------

function esc(text) {
  return String(text).replace(/[&<>"']/g, (c) => ({
    '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
  }[c]));
}

function readStoredFolder() {
  try {
    return localStorage.getItem(FOLDER_KEY) || '';
  } catch {
    return '';
  }
}

function fmtTime(sec) {
  sec = Math.max(0, Math.round(sec));
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = sec % 60;
  const p = (n) => String(n).padStart(2, '0');
  return h ? `${h}:${p(m)}:${p(s)}` : `${m}:${p(s)}`;
}

function baseName(path) {
  return path.split(/[\\/]/).pop();
}

function setStatus(el, msg, kind = '') {
  el.textContent = msg;
  el.className = `status ${kind}`.trim();
}

function setBar(barFill, percent) {
  barFill.style.width = `${Math.max(0, Math.min(100, percent))}%`;
}

// Mostra um resultado com links de ação (abrir pasta, trocar pasta)
function showResult(el, text, folder) {
  el.hidden = false;
  el.innerHTML = `
    <span class="ok">${esc(text)}</span>
    <span class="result-links">
      <button class="btn ghost small" data-open-folder="${esc(folder)}">Abrir pasta</button>
      <button class="btn ghost small" data-change-folder>Trocar pasta</button>
    </span>`;
}

// ---------- navegação ----------

const VIEWS = ['setup', 'home', 'download', 'thumb', 'convert'];

function show(view) {
  for (const v of VIEWS) {
    $(`view-${v}`).classList.toggle('active', v === view);
  }
  $('back').hidden = view === 'home' || view === 'setup';
}

// ---------- pasta de destino: só aparece quando uma ação precisa dela ----------

let sheetResolve = null;

function openSheet() {
  return new Promise((resolve) => {
    sheetResolve = resolve;
    $('sheet').hidden = false;
  });
}

function closeSheet(folder = '') {
  $('sheet').hidden = true;
  if (sheetResolve) {
    const resolve = sheetResolve;
    sheetResolve = null;
    resolve(folder);
  }
}

// Devolve a pasta escolhida; se ainda não houver, pergunta uma vez
async function ensureFolder() {
  if (state.folder) return state.folder;
  return openSheet();
}

function setFolder(folder) {
  state.folder = folder;
  try {
    localStorage.setItem(FOLDER_KEY, folder);
  } catch {
    /* sem armazenamento: a escolha vale só nesta sessão */
  }
}

async function chooseFolder() {
  const dir = await open({
    directory: true,
    multiple: false,
    defaultPath: state.folder || undefined,
  });
  return dir || '';
}

// ---------- verificação de requisitos ----------

function renderRequirements(items) {
  const wrap = $('reqs');
  wrap.innerHTML = '';

  for (const it of items) {
    const card = document.createElement('article');
    card.className = 'req glass';
    card.dataset.id = it.id;
    card.innerHTML = `
      <div class="req-head">
        <strong>${esc(it.name)}</strong>
        <span class="pill ${it.ok ? 'ok' : 'bad'}">${it.ok ? 'Pronto' : 'Falta instalar'}</span>
      </div>
      <p class="muted">${esc(it.detail)}</p>
      <div class="bar" hidden><div class="bar-fill"></div></div>
      <p class="req-stage muted" hidden></p>
      <div class="req-actions" ${it.ok ? 'hidden' : ''}>
        ${it.can_install ? `<button class="btn primary" data-install="${it.id}">Instalar automaticamente</button>` : ''}
        <button class="btn ghost small" data-toggle-manual="${it.id}" aria-expanded="false">Instalar manualmente</button>
      </div>
      <div id="manual-${it.id}" class="collapse"><div class="collapse-inner"><div class="panel">
        <ol class="steps">${MANUAL[it.id].map((s) => `<li>${esc(s)}</li>`).join('')}</ol>
        <div class="req-actions">
          <button class="btn ghost small" data-open-url="${OFFICIAL[it.id]}">Abrir página oficial</button>
          <button class="btn ghost small" data-open-tools>Abrir pasta de ferramentas</button>
        </div>
      </div></div></div>
    `;
    wrap.appendChild(card);
  }
}

async function checkRequirements() {
  const report = await invoke('check_requirements');
  state.toolsDir = report.tools_dir;
  renderRequirements(report.items);

  $('footer').textContent = report.items
    .map((i) => `${i.name} ${i.ok ? 'pronto' : 'faltando'}`)
    .join('   ·   ');

  return report.items.every((i) => i.ok);
}

function reqCard(id) {
  return document.querySelector(`.req[data-id="${id}"]`);
}

function setReqProgress(id, percent, stage, kind = '') {
  const card = reqCard(id);
  if (!card) return;
  const bar = card.querySelector('.bar');
  bar.hidden = false;
  setBar(bar.querySelector('.bar-fill'), percent);
  const stageEl = card.querySelector('.req-stage');
  stageEl.hidden = false;
  setStatus(stageEl, stage, kind);
}

async function installTool(id, btn) {
  btn.disabled = true;
  setReqProgress(id, 0, 'Preparando…');

  try {
    await invoke('install_tool', { tool: id });
    setReqProgress(id, 100, 'Instalado', 'ok');
  } catch (e) {
    setReqProgress(id, 0, String(e), 'err');
    reqCard(id).querySelector(`[data-toggle-manual="${id}"]`).click();
  } finally {
    btn.disabled = false;
  }

  if (await checkRequirements()) show('home');
}

// ---------- análise de links (baixar e miniatura) ----------

function renderInfo(prefix, info) {
  $(`${prefix}-title`).textContent = info.title;
  $(`${prefix}-meta`).textContent = [info.uploader, info.duration ? fmtTime(info.duration) : '']
    .filter(Boolean)
    .join(' · ');
  const img = $(`${prefix}-thumb`);
  img.src = info.thumbnail || '';
  img.hidden = !info.thumbnail;
  $(`${prefix}-card`).hidden = false;
}

// ---------- baixar vídeo ----------

function setFrameMessage(text) {
  $('dl-frame-msg').textContent = text;
  $('dl-frame-msg').hidden = !text;
  if (text) $('dl-frame').hidden = true;
}

// Frames já pedidos, por resolução de meio segundo
const frameCache = new Map();
let frameTimer = null;
let frameSeq = 0;

function requestFrame(seconds) {
  if (!state.proxyPath) return;
  clearTimeout(frameTimer);
  frameTimer = setTimeout(() => drawFrame(seconds), 90);
}

async function drawFrame(seconds) {
  const key = Math.round(seconds * 2);
  const mine = ++frameSeq;
  let src = frameCache.get(key);

  if (!src) {
    try {
      src = await invoke('frame_at', { path: state.proxyPath, seconds: key / 2 });
      frameCache.set(key, src);
    } catch {
      return;
    }
  }

  // Se o usuário já moveu o slider de novo, este frame não é mais o atual
  if (mine !== frameSeq) return;
  const img = $('dl-frame');
  img.src = src;
  img.hidden = false;
  setFrameMessage('');
}

async function preparePreview(info) {
  state.proxyPath = '';
  frameCache.clear();
  setFrameMessage('Preparando pré-visualização…');

  try {
    state.proxyPath = await invoke('prepare_preview', { url: state.dlUrl, id: info.id });
    requestFrame(Number($('start').value));
  } catch (e) {
    setFrameMessage(`Pré-visualização indisponível: ${e}`);
  }
}

function updateDownloadSummaries() {
  const quality = $('dl-quality').selectedOptions[0]?.textContent ?? '';
  const codec = $('dl-codec').selectedOptions[0]?.textContent ?? '';
  $('sum-quality').textContent = `${quality} · ${codec}`;

  const start = Number($('start').value);
  const end = Number($('end').value);
  const full = start === 0 && end >= Number($('end').max);
  $('sum-trim').textContent = full ? 'vídeo inteiro' : `${fmtTime(start)} – ${fmtTime(end)}`;
}

function updateRange() {
  const start = Number($('start').value);
  const end = Number($('end').value);
  $('startLabel').textContent = fmtTime(start);
  $('endLabel').textContent = fmtTime(end);
  $('clipLength').textContent = `Trecho ${fmtTime(end - start)}`;
  updateDownloadSummaries();
}

// Os sliders nunca se cruzam: início fica sempre pelo menos 1 s antes do fim
function onStartInput() {
  state.activeHandle = 'start';
  const end = Number($('end').value);
  if (Number($('start').value) >= end) $('start').value = Math.max(0, end - 1);
  updateRange();
  requestFrame(Number($('start').value));
}

function onEndInput() {
  state.activeHandle = 'end';
  const start = Number($('start').value);
  if (Number($('end').value) <= start) {
    $('end').value = Math.min(Number($('end').max), start + 1);
  }
  updateRange();
  requestFrame(Number($('end').value));
}

async function analyzeDownload() {
  const url = $('dl-url').value.trim();
  if (!/^https?:\/\//i.test(url)) {
    return setStatus($('dl-status'), 'Cole um link válido (https://...).', 'err');
  }

  setStatus($('dl-status'), 'Obtendo informações do vídeo…');
  $('dl-analyze').disabled = true;
  $('dl-result').hidden = true;

  try {
    const info = await invoke('analyze', { url });
    state.dlUrl = url;
    state.dlInfo = info;
    renderInfo('dl', info);

    $('dl-quality').innerHTML = [
      '<option value="0">Melhor disponível</option>',
      ...info.heights.map((h) => `<option value="${h}">${h}p</option>`),
    ].join('');

    const end = Math.max(1, Math.floor(info.duration));
    for (const id of ['start', 'end']) $(id).max = end;
    $('start').value = 0;
    $('end').value = end;

    $('dl-options').hidden = false;
    updateRange();
    setStatus($('dl-status'), '');

    // A pré-visualização é preparada em segundo plano, sem travar a tela
    preparePreview(info);
  } catch (e) {
    state.dlInfo = null;
    $('dl-card').hidden = true;
    $('dl-options').hidden = true;
    setStatus($('dl-status'), String(e), 'err');
  } finally {
    $('dl-analyze').disabled = false;
  }
}

async function downloadVideo() {
  if (!state.dlInfo) return;

  const folder = await ensureFolder();
  if (!folder) return;
  state.folder = folder;
  setFolder(folder);

  const start = Number($('start').value);
  const endValue = Number($('end').value);
  const full = start === 0 && endValue >= Number($('end').max);

  const req = {
    url: state.dlUrl,
    height: Number($('dl-quality').value) || 0,
    codec: $('dl-codec').value,
    start,
    end: full ? null : endValue,
    folder,
  };

  $('dl-go').disabled = true;
  $('dl-result').hidden = true;
  $('dl-progress').hidden = false;
  setBar($('dl-bar'), 0);

  try {
    const out = await invoke('download_video', { req });
    setBar($('dl-bar'), 100);
    showResult($('dl-result'), `Salvo: ${baseName(out)}`, folder);
  } catch (e) {
    $('dl-progress').hidden = true;
    setStatus($('dl-status'), String(e), 'err');
  } finally {
    $('dl-go').disabled = false;
  }
}

// ---------- salvar thumbnail ----------

async function saveThumbnail(url, statusEl, btn, resultEl) {
  const folder = await ensureFolder();
  if (!folder) return;
  state.folder = folder;
  setFolder(folder);

  btn.disabled = true;
  resultEl.hidden = true;
  setStatus(statusEl, 'Salvando thumbnail…');

  try {
    await invoke('save_thumbnail', { url, folder });
    setStatus(statusEl, '');
    showResult(resultEl, 'Thumbnail salva.', folder);
  } catch (e) {
    setStatus(statusEl, String(e), 'err');
  } finally {
    btn.disabled = false;
  }
}

async function analyzeThumb() {
  const url = $('th-url').value.trim();
  if (!/^https?:\/\//i.test(url)) {
    return setStatus($('th-status'), 'Cole um link válido (https://...).', 'err');
  }

  setStatus($('th-status'), 'Buscando thumbnail…');
  $('th-analyze').disabled = true;
  $('th-result').hidden = true;

  try {
    const info = await invoke('analyze', { url });
    state.thUrl = url;
    state.thInfo = info;
    renderInfo('th', info);
    $('th-save').hidden = false;
    setStatus($('th-status'), '');
  } catch (e) {
    state.thInfo = null;
    $('th-card').hidden = true;
    $('th-save').hidden = true;
    setStatus($('th-status'), String(e), 'err');
  } finally {
    $('th-analyze').disabled = false;
  }
}

// ---------- converter arquivo ----------

async function pickConvertFile() {
  const file = await open({
    multiple: false,
    filters: [{ name: 'Vídeo', extensions: ['mp4', 'mov', 'mkv', 'webm', 'avi', 'm4v'] }],
  });
  if (!file) return;
  state.cvFile = file;
  $('cv-file-label').textContent = baseName(file);
  $('cv-file-label').title = file;
  $('cv-result').hidden = true;
  setStatus($('cv-status'), '');
}

async function convert() {
  if (!state.cvFile) {
    return setStatus($('cv-status'), 'Escolha um arquivo de vídeo primeiro.', 'warn');
  }

  const folder = await ensureFolder();
  if (!folder) return;
  state.folder = folder;
  setFolder(folder);

  $('cv-go').disabled = true;
  $('cv-result').hidden = true;
  $('cv-progress').hidden = false;
  setBar($('cv-bar'), 0);
  setStatus($('cv-status'), 'Iniciando…');

  try {
    const out = await invoke('convert_file', {
      input: state.cvFile,
      folder,
      codec: $('cv-codec').value,
    });
    setBar($('cv-bar'), 100);
    setStatus($('cv-status'), '');
    showResult($('cv-result'), `Convertido: ${baseName(out)}`, folder);
  } catch (e) {
    setStatus($('cv-status'), String(e), 'err');
  } finally {
    $('cv-go').disabled = false;
  }
}

// ---------- seções recolhíveis ----------

function toggleSection(btn) {
  const body = $(btn.dataset.target);
  const open = body.classList.toggle('open');
  btn.setAttribute('aria-expanded', String(open));
}

// ---------- eventos ----------

function bindEvents() {
  $('back').onclick = () => show('home');

  $('recheck').onclick = async () => {
    if (await checkRequirements()) show('home');
  };

  $$('[data-go]').forEach((btn) => {
    btn.onclick = () => show(btn.dataset.go);
  });

  // Setup
  $('reqs').addEventListener('click', (e) => {
    const install = e.target.closest('[data-install]');
    if (install) return installTool(install.dataset.install, install);

    const toggle = e.target.closest('[data-toggle-manual]');
    if (toggle) {
      const body = $(`manual-${toggle.dataset.toggleManual}`);
      const open = body.classList.toggle('open');
      toggle.setAttribute('aria-expanded', String(open));
      return;
    }

    const url = e.target.closest('[data-open-url]');
    if (url) return invoke('open_path', { path: url.dataset.openUrl });

    if (e.target.closest('[data-open-tools]')) {
      return invoke('open_path', { path: state.toolsDir });
    }
  });

  // Ações de resultado (vale para qualquer tela)
  document.addEventListener('click', async (e) => {
    const openBtn = e.target.closest('[data-open-folder]');
    if (openBtn) return invoke('open_path', { path: openBtn.dataset.openFolder });

    if (e.target.closest('[data-change-folder]')) {
      const dir = await chooseFolder();
      if (dir) setFolder(dir);
    }
  });

  // Seções recolhíveis
  $$('.disclose').forEach((btn) => {
    btn.onclick = () => toggleSection(btn);
  });

  // Pasta sob demanda
  $('sheet-pick').onclick = async () => {
    const dir = await chooseFolder();
    if (dir) closeSheet(dir);
  };
  $('sheet-cancel').onclick = () => closeSheet('');

  // Baixar
  $('dl-analyze').onclick = analyzeDownload;
  $('dl-url').addEventListener('keydown', (e) => { if (e.key === 'Enter') analyzeDownload(); });
  $('dl-go').onclick = downloadVideo;
  $('dl-savethumb').onclick = () =>
    saveThumbnail(state.dlUrl, $('dl-status'), $('dl-savethumb'), $('dl-result'));
  $('dl-quality').onchange = updateDownloadSummaries;
  $('dl-codec').onchange = updateDownloadSummaries;
  $('start').addEventListener('input', onStartInput);
  $('end').addEventListener('input', onEndInput);

  // Miniatura
  $('th-analyze').onclick = analyzeThumb;
  $('th-url').addEventListener('keydown', (e) => { if (e.key === 'Enter') analyzeThumb(); });
  $('th-save').onclick = () =>
    saveThumbnail(state.thUrl, $('th-status'), $('th-save'), $('th-result'));

  // Converter
  $('cv-pick').onclick = pickConvertFile;
  $('cv-go').onclick = convert;

  // Progresso vindo do Rust
  listen('install-progress', (e) => {
    const { tool, percent, stage } = e.payload;
    setReqProgress(tool, percent, stage, percent === 100 && stage === 'Instalado' ? 'ok' : '');
  });

  listen('download-progress', (e) => {
    const { percent, stage } = e.payload;
    setBar($('dl-bar'), percent);
    $('dl-progress').hidden = false;
    setStatus($('dl-status'), stage);
  });

  listen('convert-progress', (e) => {
    const { percent, stage } = e.payload;
    $('cv-progress').hidden = false;
    setBar($('cv-bar'), percent);
    setStatus($('cv-status'), stage);
  });

  listen('preview-progress', (e) => {
    const { percent, stage } = e.payload;
    if (percent < 100) setFrameMessage(`${stage} ${percent}%`);
  });
}

// ---------- inicialização ----------

async function startup() {
  bindEvents();
  updateDownloadSummaries();

  getVersion()
    .then((v) => { $('version').textContent = `v${v}`; })
    .catch(() => { /* sem versão exibida, o app segue normalmente */ });

  const ok = await checkRequirements();
  show(ok ? 'home' : 'setup');
}

startup();
