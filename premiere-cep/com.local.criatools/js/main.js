(function () {
  'use strict';

  // CEP: Node está disponível no painel (--enable-nodejs), então o HTTP local
  // usa o módulo http e não passa pelas restrições de CORS do navegador.
  const http = require('http');
  const fs = require('fs');
  const path = require('path');

  const CFG = window.CRIATOOLS_CONFIG;
  const cs = window.__adobe_cep__;
  const $ = (id) => document.getElementById(id);

  // Lê o token gravado pelo Criatools. Devolve null se o app ainda não rodou.
  function readToken() {
    const appData = process.env.APPDATA;
    if (!appData) return null;
    try {
      const t = fs.readFileSync(path.join(appData, ...CFG.tokenPath), 'utf8').trim();
      return t.length >= 32 ? t : null;
    } catch (e) {
      return null;
    }
  }

  let busy = false;

  // ---------- UI ----------

  function setStatus(msg, kind) {
    const el = $('status');
    el.textContent = msg;
    el.className = 'status' + (kind ? ' ' + kind : '');
  }

  function setConn(ok) {
    const el = $('conn');
    el.textContent = ok ? 'conectado' : 'Criatools não encontrado';
    el.className = 'pill ' + (ok ? 'ok' : 'warn');
  }

  // ---------- Premiere (ExtendScript) ----------

  const evalJSX = (script) => new Promise((resolve) => cs.evalScript(script, resolve));

  // Carrega o host.jsx a partir da pasta da extensão.
  // getSystemPath devolve um URI (file:///...), então é convertido para caminho de sistema.
  function extensionPath() {
    let p = decodeURI(cs.getSystemPath('extension')).replace(/^file:\/\//, '');
    if (/^\/[A-Za-z]:/.test(p)) p = p.slice(1); // Windows: /C:/... → C:/...
    return p;
  }

  async function loadHost() {
    const hostFile = path.join(extensionPath(), 'jsx', 'host.jsx');
    const r = await evalJSX(`$.evalFile(${JSON.stringify(hostFile)})`);
    if (r === 'EvalScript error.') throw new Error('Não consegui carregar o script do Premiere.');
  }

  async function projectInfo() {
    const p = await evalJSX('getProjectPath()');
    if (p === 'EvalScript error.') throw new Error('Não consegui falar com o Premiere. Feche e reabra o painel.');
    if (!p || p === 'NONE') throw new Error('Abra e salve um projeto no Premiere.');
    return p;
  }

  // Chama importFilesJSX e interpreta "OK:n" ou "ERR:msg".
  async function importInBin(binName, files) {
    const r = await evalJSX(`importFilesJSX(${JSON.stringify(binName)}, ${JSON.stringify(files)})`);
    if (r.startsWith('OK:')) return Number(r.slice(3));
    if (r === 'EvalScript error.') throw new Error('Falha ao chamar o Premiere. Feche e reabra o painel.');
    throw new Error(r.replace(/^ERR:/, ''));
  }

  // ---------- Criatools (HTTP local) ----------

  function request(method, urlPath, body) {
    return new Promise((resolve, reject) => {
      const token = readToken();
      if (!token) return reject(new Error('Criatools não encontrado (token ausente).'));
      const data = body ? JSON.stringify(body) : null;
      const headers = { 'X-Criatools-Token': token };
      if (data) {
        headers['Content-Type'] = 'application/json';
        headers['Content-Length'] = Buffer.byteLength(data);
      }
      const req = http.request({
        host: CFG.host,
        port: CFG.port,
        path: urlPath,
        method,
        headers,
        timeout: 3000,
      }, (res) => {
        let buf = '';
        res.setEncoding('utf8');
        res.on('data', (c) => (buf += c));
        res.on('end', () => {
          if (res.statusCode === 204) return resolve(null);
          if (res.statusCode >= 400) return reject(new Error(`Criatools respondeu ${res.statusCode}.`));
          try { resolve(buf ? JSON.parse(buf) : null); } catch (e) { reject(e); }
        });
      });
      req.on('timeout', () => req.destroy(new Error('Tempo esgotado.')));
      req.on('error', reject);
      if (data) req.write(data);
      req.end();
    });
  }

  async function checkConnection() {
    try {
      const info = await request('GET', '/api/ping');
      setConn(true);
      return info;
    } catch (e) {
      setConn(false);
      return null;
    }
  }

  async function reportResult(jobId, result) {
    await request('POST', `/api/jobs/${encodeURIComponent(jobId)}/result`, result);
  }

  // Executa um pedido vindo do Criatools: {id, bin, files:[caminhos]}
  async function runJob(job) {
    const binName = job.bin || CFG.defaultBinName;
    $('job').textContent = `${job.files.length} arquivo(s) → bin "${binName}"`;
    $('bin').textContent = binName;
    try {
      const added = await importInBin(binName, job.files);
      await reportResult(job.id, { ok: true, imported: added });
      setStatus(`Importado: ${added} arquivo(s).`, 'ok');
    } catch (e) {
      await reportResult(job.id, { ok: false, error: e.message }).catch(() => {});
      setStatus(e.message, 'err');
    }
  }

  // Loop de espera: pergunta ao Criatools se há pedido novo.
  async function poll() {
    if (!busy) {
      busy = true;
      try {
        const info = await checkConnection();
        if (info) {
          const job = await request('GET', '/api/jobs/next');
          if (job && job.id) await runJob(job);
        }
      } catch (e) {
        setConn(false);
      } finally {
        busy = false;
      }
    }
    setTimeout(poll, CFG.pollIntervalMs);
  }

  // ---------- Teste sem o Criatools ----------

  // Escolhe um arquivo pelo seletor do sistema e importa na bin de teste.
  function pickFile() {
    return new Promise((resolve) => {
      // O seletor de arquivos fica em window.cep.fs (não em __adobe_cep__).
      const fs = window.cep && window.cep.fs;
      if (!fs) throw new Error('API de arquivos do CEP indisponível neste painel.');
      const title = 'Escolha um arquivo para testar';
      const res = fs.showOpenDialogEx
        ? fs.showOpenDialogEx(false, false, title, null, ['*'])
        : fs.showOpenDialog(false, false, title, null, ['*']);
      if (res.err === 0 && res.data && res.data.length) resolve(res.data[0]);
      else resolve(null);
    });
  }

  async function testImport() {
    try {
      await projectInfo();
      const file = await pickFile();
      if (!file) return setStatus('Nenhum arquivo escolhido.', 'warn');

      $('bin').textContent = CFG.defaultBinName;
      const added = await importInBin(CFG.defaultBinName, [file]);
      setStatus(`Teste OK: ${added} arquivo(s) em "${CFG.defaultBinName}".`, 'ok');
    } catch (e) {
      setStatus(`Teste falhou: ${e.message}`, 'err');
    }
  }

  // ---------- init ----------

  async function init() {
    $('check').onclick = async () => {
      const info = await checkConnection();
      setStatus(info ? 'Criatools respondeu.' : 'Criatools não encontrado. Abra o app.', info ? 'ok' : 'warn');
    };
    $('test').onclick = testImport;

    $('bin').textContent = CFG.defaultBinName;

    try {
      await loadHost();
      const p = await projectInfo().catch(() => null);
      $('project').textContent = p ? 'Projeto aberto' : 'Nenhum projeto salvo';
    } catch (e) {
      $('project').textContent = e.message;
    }

    poll();
  }

  init();
})();
