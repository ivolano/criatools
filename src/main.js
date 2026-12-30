import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getVersion } from '@tauri-apps/api/app';
import { ask, open } from '@tauri-apps/plugin-dialog';
import { relaunch } from '@tauri-apps/plugin-process';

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
  // processamento: modo ("auto" ou "manual") e dispositivo escolhido no manual
  hw: {
    dl: { mode: 'auto', device: 'cpu' },
    cv: { mode: 'auto', device: 'cpu' },
  },
  updateChannel: 'oficial',
  hwCache: {}, // codec -> opções (promessa), para não testar as GPUs de novo
  hwFor: { dl: '', cv: '' }, // codec que o bloco de processamento está mostrando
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

// Formatos com a vantagem e a desvantagem de cada um para edição
const CODECS_DL = [
  { id: 'copy', name: 'Original', desc: 'Sem conversão. Rápido, mas pode pesar na edição.' },
  { id: 'h264', name: 'H.264 · MP4', desc: 'Equilíbrio entre tamanho e leveza para editar.' },
  { id: 'h265', name: 'H.265 · MP4', desc: 'Arquivo menor, porém mais pesado para editar.' },
  { id: 'prores', name: 'ProRes 422 HQ · MOV', desc: 'Arquivo grande, mas muito leve para editar.' },
  { id: 'dnxhr', name: 'DNxHR HQ · MOV', desc: 'Maior arquivo, mais leve para editar.' },
  { id: 'mjpeg', name: 'MJPEG · MOV', desc: 'Arquivo grande, leve para editar, quadro a quadro.' },
];
const CODECS_CV = CODECS_DL.filter((c) => c.id !== 'copy');

// Aparece só quando a fonte entrega H.264 em MP4 para o vídeo analisado
const NATIVE_CODEC = {
  id: 'native',
  name: 'H.264 · MP4 (sem conversão)',
  desc: 'Já vem assim da fonte. Compatível com editores e sem tempo de conversão.',
};

function downloadCodecs(info) {
  if (info?.compatible?.length) return [CODECS_DL[0], NATIVE_CODEC, ...CODECS_DL.slice(1)];
  return CODECS_DL;
}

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

// Mostra um resultado com links de ação (abrir pasta, trocar pasta).
// Com `file`, o botão abre a pasta já com o arquivo selecionado.
function showResult(el, text, folder, file = '') {
  el.hidden = false;
  el.className = 'status';
  const openAttr = file ? `data-reveal-file="${esc(file)}"` : `data-open-folder="${esc(folder)}"`;
  el.innerHTML = `
    <span class="ok">${esc(text)}</span>
    <span class="result-links">
      <button class="btn ghost small" ${openAttr}>Abrir pasta</button>
      <button class="btn ghost small" data-change-folder>Trocar pasta</button>
    </span>`;
}

// ---------- navegação ----------

const VIEWS = ['setup', 'home', 'download', 'thumb', 'convert', 'settings'];

function show(view) {
  for (const v of VIEWS) {
    $(`view-${v}`).classList.toggle('active', v === view);
  }
  $('back').hidden = view === 'home' || view === 'setup';
  // A engrenagem só aparece na tela inicial
  $('settings-btn').hidden = view !== 'home';
}

// ---------- escolha em linhas (formato) ----------

function renderChoices(el, list, value) {
  el.innerHTML = list
    .map(
      (c) => `
      <button type="button" class="choice${c.id === value ? ' selected' : ''}" role="radio"
        aria-checked="${c.id === value}" data-value="${esc(c.id)}">
        <span class="choice-name">${esc(c.name)}</span>
        <span class="choice-desc">${esc(c.desc)}</span>
      </button>`,
    )
    .join('');
  el.dataset.value = value;
}

function setChoice(el, value) {
  el.dataset.value = value;
  for (const b of $$('.choice', el)) {
    const on = b.dataset.value === value;
    b.classList.toggle('selected', on);
    b.setAttribute('aria-checked', String(on));
  }
  el.dispatchEvent(new CustomEvent('choicechange', { bubbles: true }));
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

// ---------- processamento: GPU ou CPU ----------

// H.264 e H.265 podem usar GPU; os outros formatos sempre usam o processador
function hwCodecFor(codec) {
  return codec === 'copy' || codec === 'native' ? 'h264' : codec;
}

function usesHardware(codec) {
  return codec === 'h264' || codec === 'h265';
}

function hwValue(prefix) {
  const h = state.hw[prefix];
  return h.mode === 'auto' ? 'auto' : h.device;
}

function setHwMode(prefix, mode) {
  state.hw[prefix].mode = mode;
  const block = $(`${prefix}-hw`);
  for (const b of $$('[data-hw-mode]', block)) {
    const on = b.dataset.hwMode === mode;
    b.classList.toggle('active', on);
    b.setAttribute('aria-pressed', String(on));
  }
  $(`${prefix}-hw-manual`).hidden = mode !== 'manual';
  $(`${prefix}-hw-hint`).hidden = mode === 'manual';
}

// Mostra ou esconde o bloco e carrega as opções de GPU do codec pedido
// Só recarrega as opções quando o bloco aparece ou o formato muda (o slider chama isto a cada movimento)
function toggleHw(prefix, show, codec) {
  const block = $(`${prefix}-hw`);
  const wasHidden = block.hidden;
  block.hidden = !show;
  if (show && (wasHidden || state.hwFor[prefix] !== codec)) loadHardware(prefix, codec);
}

async function loadHardware(prefix, codec) {
  state.hwFor[prefix] = codec;
  const hint = $(`${prefix}-hw-hint`);
  const select = $(`${prefix}-hw-select`);

  if (!state.hwCache[codec]) {
    hint.textContent = 'Verificando GPUs…';
    state.hwCache[codec] = invoke('hardware_options', { codec }).catch(() => [
      { id: 'cpu', label: 'Processador (CPU)' },
    ]);
  }

  const opts = await state.hwCache[codec];
  // O formato pode ter mudado enquanto as GPUs eram verificadas
  if (state.hwFor[prefix] !== codec) return;

  const current = state.hw[prefix].device;
  select.innerHTML = opts.map((o) => `<option value="${esc(o.id)}">${esc(o.label)}</option>`).join('');
  state.hw[prefix].device = opts.some((o) => o.id === current) ? current : 'cpu';
  select.value = state.hw[prefix].device;

  hint.textContent =
    opts.length > 1
      ? `No automático, usa ${opts[1].label}.`
      : 'No automático, usa o processador (CPU), pois nenhuma GPU compatível foi encontrada.';
}

// ---------- baixar vídeo ----------

function downloadCodec() {
  return $('dl-codec-list').dataset.value;
}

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

function isFullClip() {
  const start = Number($('start').value);
  const end = Number($('end').value);
  return start === 0 && end >= Number($('end').max);
}

// Mostra o bloco de GPU só quando a conversão vai de fato acontecer
function syncDownloadHw() {
  const codec = downloadCodec();
  // Original e H.264 nativo só recodificam com corte exato; o corte aproximado só copia o stream
  const passThrough = codec === 'copy' || codec === 'native';
  $('dl-exact-row').hidden = !passThrough;
  const encodes = passThrough ? !isFullClip() && $('dl-exact').checked : true;
  const hwCodec = hwCodecFor(codec);
  toggleHw('dl', encodes && usesHardware(hwCodec), hwCodec);
}

// Com H.264 nativo, a qualidade lista só as alturas que vêm nesse formato
function renderQualityOptions(info, codec) {
  const select = $('dl-quality');
  const prev = select.value;
  const heights = codec === 'native' ? info.compatible : info.heights;
  select.innerHTML = [
    '<option value="0">Melhor disponível</option>',
    ...heights.map((h) => `<option value="${h}">${h}p</option>`),
  ].join('');
  select.value = heights.includes(Number(prev)) ? prev : '0';
}

function onDownloadCodecChange() {
  if (state.dlInfo) renderQualityOptions(state.dlInfo, downloadCodec());
  updateDownloadSummaries();
}

function updateDownloadSummaries() {
  const codec = [NATIVE_CODEC, ...CODECS_DL].find((c) => c.id === downloadCodec());
  const quality = $('dl-quality').selectedOptions[0]?.textContent ?? '';
  $('sum-quality').textContent = `${quality} · ${codec?.name ?? ''}`;

  const start = Number($('start').value);
  const end = Number($('end').value);
  $('sum-trim').textContent = isFullClip() ? 'vídeo inteiro' : `${fmtTime(start)} – ${fmtTime(end)}`;

  syncDownloadHw();
}

function updateRange() {
  const start = Number($('start').value);
  const end = Number($('end').value);
  $('startLabel').textContent = fmtTime(start);
  $('endLabel').textContent = fmtTime(end);
  $('clipLength').textContent = `Trecho ${fmtTime(end - start)}`;

  // Partes da linha fora da seleção escurecem conforme crescem
  const max = Number($('end').max) || 1;
  const dual = $('dual');
  dual.style.setProperty('--s', (start / max) * 100);
  dual.style.setProperty('--e', (end / max) * 100);
  dual.style.setProperty('--lo', 1 - 0.8 * (start / max));
  dual.style.setProperty('--ro', 1 - 0.8 * ((max - end) / max));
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

    const keepCodec = downloadCodec();
    const codecs = downloadCodecs(info);
    renderChoices($('dl-codec-list'), codecs, codecs.some((c) => c.id === keepCodec) ? keepCodec : 'copy');
    renderQualityOptions(info, downloadCodec());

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
  const full = isFullClip();

  const req = {
    url: state.dlUrl,
    height: Number($('dl-quality').value) || 0,
    codec: downloadCodec(),
    start,
    end: full ? null : endValue,
    folder,
    hw: hwValue('dl'),
    exact_cut: $('dl-exact').checked,
  };

  $('dl-go').disabled = true;
  $('dl-result').hidden = true;
  $('dl-progress').hidden = false;
  setBar($('dl-bar'), 0);
  $('view-download').classList.add('busy');
  state.dlCancelling = false;
  $('dl-cancel').disabled = false;
  $('dl-cancel').hidden = false;

  try {
    const out = await invoke('download_video', { req });
    setBar($('dl-bar'), 100);
    showResult($('dl-result'), `Vídeo baixado com sucesso: ${baseName(out)}`, folder, out);
    sendToPremiere(out);
  } catch (e) {
    $('dl-progress').hidden = true;
    setStatus($('dl-status'), '');
    if (state.dlCancelling) showDownloadCancelled();
    else showDownloadError(String(e));
  } finally {
    $('dl-go').disabled = false;
    $('dl-cancel').hidden = true;
    $('view-download').classList.remove('busy');
  }
}

// Pede o cancelamento: o Rust encerra o yt-dlp e o ffmpeg e apaga os arquivos parciais
async function cancelDownload() {
  state.dlCancelling = true;
  $('dl-cancel').disabled = true;
  setStatus($('dl-status'), 'Cancelando…');
  try {
    await invoke('cancel_download');
  } catch {
    /* se o comando falhar, o download segue até terminar e o resultado aparece normalmente */
  }
}

function showDownloadCancelled() {
  const el = $('dl-result');
  el.hidden = false;
  el.className = 'status';
  el.innerHTML = '<span class="ok">Download cancelado. Nenhum arquivo foi salvo.</span>';
}

// Traduz a mensagem técnica do yt-dlp/ffmpeg em motivo e ação para a pessoa
const ERROR_RULES = [
  [
    /\bage\b|age-restricted|sign in|login|members|confirm your age|cookies/i,
    'o vídeo exige login ou confirmação de idade',
    'Vá em Configurações (engrenagem), escolha um navegador em que você esteja logado no site ou envie um cookies.txt.',
  ],
  [
    /requested format|format is not available/i,
    'a qualidade escolhida não existe neste vídeo',
    'Escolha "Melhor disponível" em Qualidade e tente de novo.',
  ],
  [
    /private|unavailable|removed|does not exist|not available/i,
    'o vídeo está privado, removido ou indisponível',
    'Confira se o link abre no navegador. Se o vídeo for seu ou exclusivo da sua conta, use os cookies em Configurações.',
  ],
  [
    /403|429|too many requests|forbidden/i,
    'o site recusou o acesso por enquanto',
    'Aguarde alguns minutos e tente de novo. Se continuar, atualize o yt-dlp.',
  ],
  [
    /unable to extract|nsig|signature|unsupported url/i,
    'o yt-dlp não conseguiu ler a página do vídeo',
    'Atualize o yt-dlp pela tela de verificação: os sites mudam com frequência e a versão nova costuma resolver.',
  ],
  [
    /no space|disk full/i,
    'falta espaço no disco',
    'Libere espaço ou escolha outra pasta de download.',
  ],
  [
    /permission denied|access is denied|acesso negado/i,
    'o app não tem permissão para salvar nesta pasta',
    'Escolha outra pasta de download.',
  ],
  [
    /ffmpeg|encoder|codec|nvenc|qsv|amf|conversão/i,
    'a conversão do vídeo falhou',
    'Tente outro formato ou escolha "Processador (CPU)" em Processamento > Manual.',
  ],
  [
    /não consegui executar|não encontrado|not found/i,
    'uma ferramenta necessária não foi encontrada',
    'Volte à tela inicial e confira o yt-dlp e o ffmpeg na verificação.',
  ],
];

function explainError(raw) {
  const hit = ERROR_RULES.find(([pattern]) => pattern.test(raw));
  if (hit) return { reason: hit[1], action: hit[2] };
  return {
    reason: 'ocorreu um erro inesperado',
    action: 'Tente de novo. Se o erro voltar, confira se o link está completo e copie a mensagem de detalhe.',
  };
}

function showDownloadError(raw) {
  const { reason, action } = explainError(raw);
  const el = $('dl-result');
  el.hidden = false;
  el.className = 'status result-error';
  el.innerHTML = `
    <span>Erro ao baixar: ${esc(reason)}.</span>
    <span class="result-tip">O que fazer: ${esc(action)}</span>
    <span class="result-raw">Detalhe: ${esc(raw)}</span>`;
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

function syncConvertHw() {
  const codec = $('cv-codec-list').dataset.value;
  toggleHw('cv', usesHardware(codec), codec);
}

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
      codec: $('cv-codec-list').dataset.value,
      hw: hwValue('cv'),
    });
    setBar($('cv-bar'), 100);
    setStatus($('cv-status'), '');
    showResult($('cv-result'), `Convertido: ${baseName(out)}`, folder, out);
    sendToPremiere(out);
  } catch (e) {
    setStatus($('cv-status'), String(e), 'err');
  } finally {
    $('cv-go').disabled = false;
  }
}

// ---------- configurações: cookies e pasta ----------

function browserStatusText(cfg, browsers) {
  if (cfg.cookie_mode === 'browser') {
    const label = browsers.find((b) => b.id === cfg.browser)?.label ?? cfg.browser;
    return `Usando os cookies do ${label}.`;
  }
  if (cfg.cookie_mode === 'file') {
    return cfg.file_present
      ? 'Usando o arquivo cookies.txt enviado.'
      : 'Nenhum arquivo cookies.txt enviado.';
  }
  return 'Nenhum cookie em uso. Vídeos com restrição de idade ou só para membros podem não baixar.';
}

async function refreshSettings() {
  const [cfg, browsers] = await Promise.all([invoke('get_settings'), invoke('detect_browsers')]);

  const list = $('browser-list');
  list.innerHTML = browsers
    .map((b) => {
      const on = cfg.cookie_mode === 'browser' && cfg.browser === b.id;
      return `
        <button type="button" class="choice${on ? ' selected' : ''}${b.found ? '' : ' dim'}"
          role="radio" aria-checked="${on}" data-browser="${esc(b.id)}">
          <span class="choice-name">${esc(b.label)}</span>
          <span class="choice-desc">${b.found ? 'encontrado' : 'não encontrado'}</span>
        </button>`;
    })
    .join('');

  state.updateChannel = cfg.update_channel === 'dev' ? 'dev' : 'oficial';
  renderUpdateChannel();
  $('cookie-status').textContent = browserStatusText(cfg, browsers);
  $('cookie-remove').hidden = !cfg.file_present;
  $('set-folder').textContent = state.folder || 'Nenhuma pasta escolhida ainda.';
}

async function saveCookieSettings(settings, okText) {
  try {
    await invoke('save_settings', { settings: { ...settings, update_channel: state.updateChannel } });
    await refreshSettings();
    setStatus($('cookie-msg'), okText, 'ok');
  } catch (e) {
    setStatus($('cookie-msg'), String(e), 'err');
  }
}

async function uploadCookies() {
  const file = await open({
    multiple: false,
    filters: [{ name: 'Cookies', extensions: ['txt'] }],
  });
  if (!file) return;
  try {
    await invoke('import_cookies', { path: file });
    await refreshSettings();
    setStatus($('cookie-msg'), 'cookies.txt enviado e ativado.', 'ok');
  } catch (e) {
    setStatus($('cookie-msg'), String(e), 'err');
  }
}

async function removeCookies() {
  try {
    await invoke('remove_cookies');
    await refreshSettings();
    setStatus($('cookie-msg'), 'Cookies enviados removidos.', 'ok');
  } catch (e) {
    setStatus($('cookie-msg'), String(e), 'err');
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

  $('settings-btn').onclick = async () => {
    setStatus($('cookie-msg'), '');
    show('settings');
    await refreshSettings();
  };

  $('recheck').onclick = async () => {
    if (await checkRequirements()) show('home');
  };

  $$('[data-go]').forEach((btn) => {
    btn.onclick = () => {
      if (btn.dataset.go === 'download') syncDownloadHw();
      if (btn.dataset.go === 'convert') syncConvertHw();
      show(btn.dataset.go);
    };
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

  // Ações de resultado, botões de ajuda e modo de processamento (valem para qualquer tela)
  document.addEventListener('click', async (e) => {
    const openBtn = e.target.closest('[data-open-folder]');
    if (openBtn) return invoke('open_path', { path: openBtn.dataset.openFolder });

    const revealBtn = e.target.closest('[data-reveal-file]');
    if (revealBtn) return invoke('reveal_file', { path: revealBtn.dataset.revealFile });

    if (e.target.closest('[data-change-folder]')) {
      const dir = await chooseFolder();
      if (dir) setFolder(dir);
      return;
    }

    const help = e.target.closest('[data-help]');
    if (help) {
      const text = $(help.dataset.help);
      text.hidden = !text.hidden;
      help.setAttribute('aria-expanded', String(!text.hidden));
      return;
    }

    const hwMode = e.target.closest('[data-hw-mode]');
    if (hwMode) {
      const prefix = hwMode.closest('.hw').dataset.prefix;
      setHwMode(prefix, hwMode.dataset.hwMode);
      return;
    }

    const browser = e.target.closest('[data-browser]');
    if (browser) {
      return saveCookieSettings(
        { cookie_mode: 'browser', browser: browser.dataset.browser },
        `Cookies do navegador ativados.`,
      );
    }
  });

  // Escolha de formato em linhas
  for (const id of ['dl-codec-list', 'cv-codec-list']) {
    $(id).addEventListener('click', (e) => {
      const choice = e.target.closest('.choice');
      if (choice) setChoice($(id), choice.dataset.value);
    });
  }

  $('dl-hw-select').onchange = (e) => { state.hw.dl.device = e.target.value; };
  $('cv-hw-select').onchange = (e) => { state.hw.cv.device = e.target.value; };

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

  // Configurações
  $('cookie-none').onclick = () =>
    saveCookieSettings({ cookie_mode: 'none', browser: '' }, 'Cookies desligados.');
  $('cookie-upload').onclick = uploadCookies;
  $('cookie-remove').onclick = removeCookies;
  $('set-folder-btn').onclick = async () => {
    const dir = await chooseFolder();
    if (dir) {
      setFolder(dir);
      $('set-folder').textContent = dir;
    }
  };

  // Baixar
  $('dl-analyze').onclick = analyzeDownload;
  $('dl-url').addEventListener('keydown', (e) => { if (e.key === 'Enter') analyzeDownload(); });
  $('dl-go').onclick = downloadVideo;
  $('dl-cancel').onclick = cancelDownload;
  $('dl-savethumb').onclick = () =>
    saveThumbnail(state.dlUrl, $('dl-status'), $('dl-savethumb'), $('dl-result'));
  $('dl-quality').onchange = updateDownloadSummaries;
  $('dl-exact').onchange = onDownloadCodecChange;
  $('dl-codec-list').addEventListener('choicechange', onDownloadCodecChange);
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
  $('cv-codec-list').addEventListener('choicechange', syncConvertHw);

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

  listen('update-progress', (e) => {
    const { percent, finished } = e.payload;
    setBar($('update-bar'), percent);
    setUpdateMsg(finished ? 'Instalando e reiniciando...' : `Baixando a atualização... ${percent}%`);
  });

  listen('premiere-result', (e) => {
    const { ok, imported, error } = e.payload;
    setStatus(
      $('premiere-msg'),
      ok ? `Importado no Premiere: ${imported ?? 1} arquivo(s) na bin "Criatools".`
         : `O Premiere não importou: ${error || 'erro desconhecido'}`,
      ok ? 'ok' : 'err'
    );
  });

  listen('preview-progress', (e) => {
    const { percent, stage } = e.payload;
    if (percent < 100) setFrameMessage(`${stage} ${percent}%`);
  });
}

// ---------- atualização automática (canais oficial e dev) ----------

let pendingUpdate = null;

function setUpdateMsg(text, cls = 'status') {
  const el = $('update-msg');
  el.className = cls;
  el.textContent = text;
}

function channelLabel(channel) {
  return channel === 'dev' ? 'dev' : 'oficial';
}

function renderUpdateChannel() {
  $$('[data-update-channel]').forEach((btn) => {
    const on = btn.dataset.updateChannel === state.updateChannel;
    btn.classList.toggle('active', on);
    btn.setAttribute('aria-pressed', String(on));
  });
  $('update-channel-hint').textContent = state.updateChannel === 'dev'
    ? 'Builds de desenvolvimento, geradas a cada mudança na branch dev. Podem quebrar; para voltar, troque para Oficial e atualize.'
    : 'Versões testadas, publicadas na branch principal.';
}

async function setUpdateChannel(channel) {
  if (channel === state.updateChannel) return;
  try {
    await invoke('set_update_channel', { channel });
    state.updateChannel = channel;
    pendingUpdate = null;
    $('update-banner').hidden = true;
    $('update-install').hidden = true;
    renderUpdateChannel();
    setUpdateMsg(`Canal ${channelLabel(channel)} selecionado. Verificando...`);
    await checkForUpdate(true);
  } catch (e) {
    setUpdateMsg(`Não foi possível trocar o canal: ${e}`, 'status err');
  }
}

// manual: true quando o usuário clicou em "Verificar atualizações" (mostra o resultado)
async function checkForUpdate(manual) {
  if (manual) setUpdateMsg('Verificando...');
  try {
    const update = await invoke('check_update');
    if (!update) {
      pendingUpdate = null;
      $('update-install').hidden = true;
      if (manual) {
        setUpdateMsg(
          `Você já está na versão mais recente do canal ${channelLabel(state.updateChannel)}.`,
          'status ok'
        );
      }
      return;
    }
    pendingUpdate = update;
    $('update-title').textContent =
      `Nova versão disponível no canal ${channelLabel(update.channel)}: ${update.version}`;
    $('update-sub').textContent =
      `Você está na versão ${update.current_version}. A atualização leva alguns instantes.`;
    $('update-banner').hidden = false;
    $('update-install').hidden = false;
    if (manual) setUpdateMsg(`Versão ${update.version} disponível. Use o botão abaixo para atualizar.`, 'status ok');
  } catch (err) {
    // na verificação automática, falhas (sem internet, canal dev ainda sem build) são ignoradas em silêncio
    if (manual) setUpdateMsg(`Não foi possível verificar agora: ${err}`, 'status err');
  }
}

async function installUpdate() {
  if (!pendingUpdate) return;
  const confirmed = await ask(
    `Instalar a versão ${pendingUpdate.version} agora? O CRIATOOLS vai fechar, instalar a atualização e abrir de novo.`,
    { title: 'Atualizar CRIATOOLS', kind: 'info', okLabel: 'Atualizar', cancelLabel: 'Cancelar' }
  );
  if (!confirmed) return;

  const controls = ['update-now', 'update-later', 'update-install', 'update-check'];
  controls.forEach((id) => { $(id).disabled = true; });
  $$('[data-update-channel]').forEach((btn) => { btn.disabled = true; });
  $('update-progress').hidden = false;
  setBar($('update-bar'), 0);
  setUpdateMsg('Baixando a atualização...');

  try {
    await invoke('install_update');
    await relaunch();
  } catch (err) {
    controls.forEach((id) => { $(id).disabled = false; });
    $$('[data-update-channel]').forEach((btn) => { btn.disabled = false; });
    $('update-progress').hidden = true;
    setUpdateMsg(`A atualização falhou: ${err}. Tente de novo mais tarde.`, 'status err');
  }
}

// ---------- ponte com o Premiere ----------

// Enfileira o arquivo para o painel importar na bin "Criatools".
// Sem o Premiere aberto, o pedido espera na fila enquanto o app estiver aberto.
function sendToPremiere(file) {
  invoke('send_to_premiere', { file }).catch(() => { /* ponte indisponível: o arquivo já está salvo */ });
}

// ---------- inicialização ----------

async function startup() {
  renderChoices($('dl-codec-list'), CODECS_DL, 'copy');
  renderChoices($('cv-codec-list'), CODECS_CV, 'h264');

  bindEvents();
  updateDownloadSummaries();

  $('update-now').onclick = installUpdate;
  $('update-install').onclick = installUpdate;
  $('update-later').onclick = () => { $('update-banner').hidden = true; };
  $('update-check').onclick = () => checkForUpdate(true);
  $$('[data-update-channel]').forEach((btn) => {
    btn.onclick = () => setUpdateChannel(btn.dataset.updateChannel);
  });
  invoke('get_update_channel')
    .then((channel) => {
      state.updateChannel = channel === 'dev' ? 'dev' : 'oficial';
      renderUpdateChannel();
    })
    .catch(() => { /* segue no canal oficial */ });

  getVersion()
    .then((v) => {
      state.version = v;
      $('version').textContent = `v${v}`;
      $('update-status').textContent = `Versão instalada: ${v}`;
    })
    .catch(() => { /* sem versão exibida, o app segue normalmente */ });

  const ok = await checkRequirements();
  show(ok ? 'home' : 'setup');

  // verificação silenciosa ao abrir, sem bloquear a tela inicial
  if (ok) checkForUpdate(false);
}

startup();
