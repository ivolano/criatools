// Configuração de conexão com o Criatools.
// O token não fica aqui: o Criatools grava em %APPDATA%\com.criatools.app\bridge-token.txt
// na primeira execução, e o painel lê esse arquivo.
window.CRIATOOLS_CONFIG = {
  host: '127.0.0.1',
  port: 47831,
  tokenPath: ['com.criatools.app', 'bridge-token.txt'],
  pollIntervalMs: 2000,
  defaultBinName: 'Criatools'
};
