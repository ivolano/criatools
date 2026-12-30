# Criatools — painel para Premiere Pro (CEP)

Painel que recebe pedidos do app Criatools e importa os arquivos no projeto aberto, dentro de uma bin. Não baixa nada: o download e a conversão ficam no Criatools.

Versão CEP, para Premiere Pro 25 e 26. A versão em UXP fica para depois, porque o CEP está sendo descontinuado.

## Requisitos

- Premiere Pro 25.0 ou mais novo. Testado até agora apenas na especificação, ainda não no Premiere 26.0.0.
- Projeto do Premiere salvo, para o painel conseguir importar.
- Criatools aberto, para o painel receber pedidos.

## Instalação

Automática: ao abrir, o Criatools copia esta pasta para `%APPDATA%\Adobe\CEP\extensions\com.local.criatools` (só quando o conteúdo muda) e cria a chave `PlayerDebugMode` nas versões 11, 12 e 13 do CEP, se faltar. Depois é só reiniciar o Premiere e abrir **Janela → Extensões → Criatools**.

Manual (se precisar): copie a pasta `com.local.criatools` para `%APPDATA%\Adobe\CEP\extensions\`, dê dois cliques em `../habilitar-debug-cep.reg`, confirme e reinicie o Premiere.

Se a pasta `com.local.ytdownloader` ainda estiver em `%APPDATA%\Adobe\CEP\extensions\`, apague-a. Com as duas instaladas, aparecem dois painéis.

## Protocolo com o Criatools

O painel fala com o Criatools por HTTP local em `http://127.0.0.1:47831`. Todas as requisições levam o cabeçalho `X-Criatools-Token`.

| Método | Rota | Quem chama | Resposta |
|---|---|---|---|
| GET | `/api/ping` | painel | `200 {"app":"criatools","version":"..."}` |
| GET | `/api/jobs/next` | painel | `204` se não há pedido, ou `200 {"id","bin","files":[...]}` |
| POST | `/api/jobs/{id}/result` | painel | corpo `{"ok":true,"imported":N}` ou `{"ok":false,"error":"..."}` |

- `files` são caminhos absolutos no computador.
- `bin` é opcional. Padrão: `Criatools`.
- O Criatools deve escutar só em `127.0.0.1`, nunca em todas as interfaces.

## Arquivos

- `CSXS/manifest.xml`: identidade, host (PPRO 25.0 até 99.9) e opções do painel.
- `index.html`, `css/style.css`: painel.
- `js/config.js`: porta, token e nome padrão da bin. Não deve ir para o repositório com um token real.
- `js/main.js`: conexão com o Criatools, fila de pedidos e chamadas ao Premiere.
- `jsx/host.jsx`: criação da bin e importação, com verificação pela contagem de itens.

## Testes pendentes

1. Painel carrega no Premiere 26.0.0 com o `.reg` aplicado (mostra "conectado" ou "Criatools não encontrado", sem tela em branco).
2. **Testar importação** cria a bin "Criatools" e importa o arquivo escolhido.
3. `showOpenDialogEx` abre o seletor de arquivos. Se não abrir, o código cai para `showOpenDialog`.
4. A contagem da bin confirma a importação.

## Token

Não há token no código: na primeira execução o Criatools gera um token aleatório por instalação e grava em `%APPDATA%\com.criatools.app\bridge-token.txt`; o painel lê esse arquivo a cada requisição e envia no cabeçalho `X-Criatools-Token`. Requisições sem o token recebem `401`.

## Licença

GPL-3.0, igual ao Criatools.
