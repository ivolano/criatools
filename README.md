# **CRIATOOLS**

![Versão](https://img.shields.io/badge/vers%C3%A3o-0.3.1-2da44e)
![Status](https://img.shields.io/badge/status-em%20desenvolvimento-cf222e)
![Plataforma](https://img.shields.io/badge/plataforma-Windows-2da44e)

Aplicativo para Windows que baixa vídeos a partir de links informados pelo usuário, permite escolher o trecho, converte para formatos de edição e salva o resultado em uma pasta. Feito com [Tauri](https://tauri.app), para ser leve e ter uma interface simples.

> **Uso pessoal.** Antes de baixar qualquer conteúdo, confira os termos do site de origem e os direitos sobre o material.

> **Uso de IA.** Este projeto foi desenvolvido com auxílio de inteligência artificial. Veja a seção [Uso de inteligência artificial](#uso-de-inteligência-artificial).

---

## Instalar

1. Acesse a aba **Releases** deste repositório e baixe o arquivo `CRIATOOLS_..._x64-setup.exe` da versão mais recente.
2. Execute o instalador. Ele não pede administrador.
3. Se o Windows mostrar "O Windows protegeu o computador", clique em **Mais informações** e depois em **Executar assim mesmo**. Isso acontece porque o app não tem certificado digital.
4. Abra o CRIATOOLS. Na primeira vez, ele instala sozinho o yt-dlp e o ffmpeg.

Depois, o app avisa quando há uma versão nova. Basta clicar em **Atualizar agora** e confirmar. Também é possível verificar manualmente em **Configurações > Atualizações**, onde dá para escolher o canal: **Oficial** (versões testadas) ou **Dev** (builds de desenvolvimento, geradas a cada mudança na branch `dev`).

---

## Como o app funciona

Ao abrir, o CRIATOOLS verifica se as ferramentas necessárias estão prontas:

- **yt-dlp**, que lê e baixa os vídeos;
- **ffmpeg**, que converte e corta os arquivos.

Se alguma estiver faltando, a tela **Antes de começar** aparece com dois caminhos:

1. **Instalar automaticamente:** o app baixa a ferramenta das fontes oficiais e guarda na pasta do próprio app. Não precisa de administrador.
2. **Instalar manualmente:** passo a passo com botões para abrir a página oficial e a pasta de ferramentas.

Quando tudo estiver pronto, a tela inicial mostra três funções independentes:

| Botão | O que faz |
|---|---|
| **Baixar vídeos** | Analisa o link, mostra a thumbnail e permite escolher qualidade, formato e trecho. |
| **Salvar Thumbnails** | Busca a imagem de capa de um vídeo e salva na pasta escolhida. |
| **Converter arquivos** | Converte um vídeo do seu computador para outro formato de edição. |

As opções de cada tela aparecem ao clicar nelas, com animação, para não sobrecarregar a interface.

### Formatos de edição

Cada formato mostra, ao lado do nome, uma descrição curta de vantagem e desvantagem para edição:

| Formato | Para edição |
|---|---|
| Original | Sem conversão. Rápido, mas pode pesar na edição. |
| H.264 · MP4 | Equilíbrio entre tamanho e leveza para editar. |
| H.265 · MP4 | Arquivo menor, porém mais pesado para editar. |
| ProRes 422 HQ · MOV | Arquivo grande, mas muito leve para editar. |
| DNxHR HQ · MOV | Maior arquivo, mais leve para editar. |
| MJPEG · MOV | Arquivo grande, leve para editar, quadro a quadro. |

### Processamento com GPU ou CPU

Ao converter para **H.264** ou **H.265**, aparece o bloco **Processamento**:

- **Automático** (padrão): usa a GPU compatível encontrada (NVIDIA, Intel ou AMD) e, se não houver, o processador. Se a GPU falhar durante a conversão, o app refaz a conversão no processador.
- **Manual**: permite escolher o processador ou uma GPU específica encontrada no computador.

O bloco só aparece quando a conversão vai de fato acontecer. Os formatos ProRes, DNxHR e MJPEG sempre usam o processador.

> A GPU costuma ser bem mais rápida, mas pode gerar um arquivo maior para a mesma qualidade.

### Configurações e cookies

A engrenagem no canto superior direito da tela inicial abre as **Configurações**.

Alguns vídeos só abrem para quem está logado no site (restrição de idade, conteúdo exclusivo para membros). Para esses casos, há duas opções:

1. **Navegador:** escolha o navegador em que você já entrou no site. O app lê os cookies dele. Se aparecer erro, feche o navegador e tente de novo.
2. **Arquivo cookies.txt:** exporte o arquivo com uma extensão do navegador (procure por "export cookies.txt") e envie na tela de configurações.

Os cookies ficam somente neste computador. Não compartilhe esse arquivo com ninguém.

A mesma tela guarda a **pasta de download**, que também pode ser trocada por lá.

### Painel do Premiere Pro

Ao abrir, o CRIATOOLS instala e atualiza sozinho o painel do Premiere Pro (pasta `premiere-cep/` deste repositório): copia a extensão para `%APPDATA%\Adobe\CEP\extensions\com.local.criatools` quando o conteúdo muda e cria a chave `PlayerDebugMode` do CEP, se faltar. Não é preciso substituir pasta manualmente; depois de atualizar o app, basta reiniciar o Premiere e abrir **Janela → Extensões → Criatools**.

Vídeos baixados e arquivos convertidos são enviados automaticamente para a bin **Criatools** do projeto aberto no Premiere. A conversa entre o app e o painel é local (`127.0.0.1:47831`, com token gerado por instalação em `%APPDATA%\com.criatools.app\bridge-token.txt`); se o Premiere estiver fechado, o pedido fica na fila enquanto o CRIATOOLS estiver aberto. Detalhes do protocolo em [`premiere-cep/com.local.criatools/README.md`](premiere-cep/com.local.criatools/README.md).

---

## Estado atual

| Recurso | Situação |
|---|---|
| Verificação de requisitos na inicialização | Pronto |
| Instalação automática de yt-dlp e ffmpeg | Pronto |
| Passo a passo manual com botões de atalho | Pronto |
| Tela inicial com três funções | Pronto |
| Analisar link (título, autor, duração, qualidades) | Pronto |
| Salvar thumbnail na pasta escolhida | Pronto |
| Converter arquivo local (H.264, H.265, ProRes, DNxHR, MJPEG) | Pronto |
| Pasta de download lembrada entre execuções | Pronto |
| Sliders de início e fim com validação | Pronto (sem pré-visualização) |
| Configurações com cookies (navegador ou arquivo) | Implementado, ainda não testado no Windows |
| Detecção de GPU (NVIDIA, Intel, AMD) e escolha automática ou manual | Implementado, ainda não testado no Windows |
| Baixar o vídeo (qualidade e formato escolhidos) | Implementado, ainda não testado no Windows |
| Recortar o trecho com ffmpeg | Implementado, ainda não testado no Windows |
| Pré-visualização do frame ao arrastar (proxy de 360p) | Implementado, ainda não testado no Windows |
| Cancelar download em andamento (encerra yt-dlp e ffmpeg e apaga os parciais) | Implementado, ainda não testado no Windows |
| Formato H.264 · MP4 sem conversão, quando o site oferece (áudio em AAC) | Implementado, ainda não testado no Windows |
| Corte exato (recodifica) ou aproximado (sem recodificar), nas opções Original e H.264 nativo | Implementado, ainda não testado no Windows |
| Botão "Abrir pasta" seleciona o arquivo no Explorer | Implementado, ainda não testado no Windows |
| Instalador NSIS e rascunho de release pelo GitHub Actions | Implementado, ainda não testado (primeira tag) |
| Atualização automática: verifica ao abrir e pelo botão, com confirmação | Implementado, depende da chave de assinatura e do repositório público |
| Canal Dev de atualização (build a cada push na branch `dev`, pré-release `dev-latest`) | Implementado, ainda não testado no Windows |
| Painel do Premiere: instalação automática da extensão CEP e importação para a bin "Criatools" | Implementado, ainda não testado no Windows |
| Escolha automática do caminho mais rápido de download | Pendente |

---

## Requisitos para desenvolver

- Windows 10 ou 11
- [Node.js](https://nodejs.org) (versão LTS), que inclui o npm
- [Rust](https://rustup.rs), com a toolchain padrão e o Microsoft C++ Build Tools
- [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), normalmente já instalado no Windows

O yt-dlp e o ffmpeg **não precisam** ser colocados manualmente durante o desenvolvimento: o próprio app instala os dois pela tela de verificação.

---

## Como rodar

Na pasta do projeto:

```
npm install
npm run tauri dev
```

A janela do aplicativo abre em modo de desenvolvimento.

## Como gerar o instalador

Localmente, no Windows:

```
npm run tauri build
```

O instalador NSIS é gerado em `src-tauri/target/release/bundle/nsis/`. Ele instala o aplicativo sem exigir administrador.

### Atualização automática

O app verifica novas versões ao abrir e pelo botão em **Configurações > Atualizações**. A chave pública e o endereço de atualização já estão configurados em `src-tauri/tauri.conf.json`.

Na mesma tela dá para escolher o **canal de atualização**: **Oficial** (padrão, versões testadas publicadas na branch principal) ou **Dev** (pré-lançamentos gerados a cada mudança na branch `dev`, para teste — podem quebrar). A escolha fica salva nas configurações. Para voltar do Dev ao Oficial, troque o canal para Oficial e atualize: o app oferece a versão oficial mesmo com número menor que a dev instalada.

Para que o GitHub consiga assinar a release, são necessários dois segredos, criados uma única vez em **Settings > Secrets and variables > Actions**:

- `TAURI_SIGNING_PRIVATE_KEY`: conteúdo do arquivo `criatools.key`, gerado com `npm run tauri signer generate -- -w %USERPROFILE%\.tauri\criatools.key`;
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: a senha escolhida na geração (se não usou senha, deixe vazio).

> **Guarde o arquivo `criatools.key` em local seguro, fora do repositório.** Se ele for perdido, as versões já instaladas não aceitam mais atualizações e será preciso reinstalar. Nunca envie esse arquivo para o GitHub.

O endereço de atualização só funciona com o repositório público e com a release publicada (não o rascunho).

#### Canais de atualização: Oficial e Dev

Em **Configurações > Atualizações** dá para alternar entre dois canais:

- **Oficial** (padrão): o app consulta o `latest.json` da última release publicada.
- **Dev**: o app consulta o `latest-dev.json` da pré-release fixa `dev-latest`, que o workflow `.github/workflows/dev-release.yml` atualiza a cada push na branch `dev`, com versão `0.4.0-dev.N` (N é o número da execução do workflow) e o mesmo instalador assinado. Como é pré-lançamento, ela nunca vira a "latest" do GitHub e não interfere no canal oficial. As builds dev são públicas, como as oficiais, e podem quebrar — são para teste.

Ao abrir, o app verifica o canal escolhido e mostra o banner com o botão **Atualizar agora** quando há versão nova. Para voltar do Dev ao Oficial, troque o canal para **Oficial** e atualize: mesmo com número menor que o da build dev instalada, a versão oficial é oferecida. Se uma build dev deixar o app inutilizável, reinstale o instalador da última release oficial.

### Publicar uma nova versão no GitHub

O workflow `.github/workflows/release.yml` gera o instalador em um Windows do próprio GitHub e cria um **rascunho de release** com ele anexado.

1. Atualize a versão em `package.json`, `src-tauri/Cargo.toml` e `src-tauri/tauri.conf.json` (e no badge deste README).
2. Faça o commit e crie a tag com o mesmo número:

```
git add .
git commit -m "Versão 0.2.0"
git tag v0.2.0
git push
git push origin v0.2.0
```

3. Na aba **Actions** do GitHub, acompanhe o job **Release**. Ao terminar, abra a aba **Releases**, confira o rascunho e clique em **Publish release**.

Só depois de publicar a release os usuários recebem a atualização pelo app.

### Build de desenvolvimento (branch dev)

Não precisa publicar nada manualmente: cada push na branch `dev` dispara o workflow **Dev release**, que gera o instalador assinado com a versão `0.4.0-dev.N` e atualiza a pré-release `dev-latest` (instalador, assinatura e `latest-dev.json`). Quem estiver no canal **Dev** recebe o aviso ao abrir o app.

---

## Onde ficam os arquivos do app

| O que | Onde |
|---|---|
| Ferramentas instaladas (yt-dlp e ffmpeg) | `%LOCALAPPDATA%\com.criatools.app\bin\` |
| Configurações (`settings.json`) | `%APPDATA%\com.criatools.app\` |
| Cookies enviados manualmente (`cookies.txt`) | `%APPDATA%\com.criatools.app\` |
| Token da ponte com o Premiere (`bridge-token.txt`) | `%APPDATA%\com.criatools.app\` |
| Painel do Premiere instalado | `%APPDATA%\Adobe\CEP\extensions\com.local.criatools\` |
| Pré-visualização temporária | Pasta de cache do app |

Ao procurar yt-dlp e ffmpeg, o app olha nesta ordem:

1. dentro do próprio instalador (pasta `binaries`, se existir);
2. na pasta de ferramentas acima;
3. no PATH do sistema.

---

## Estrutura do projeto

```
criatools/
├── index.html              Telas da interface
├── src/
│   ├── main.js             Navegação, verificação e lógica de cada tela
│   ├── styles.css          Estilos e animações
│   └── fonts/              Fonte Nunito (arredondada), com licença OFL
├── src-tauri/
│   ├── src/
│   │   ├── lib.rs          Comandos expostos ao frontend
│   │   ├── tools.rs        Localização das ferramentas e verificação de requisitos
│   │   ├── setup.rs        Download e instalação de yt-dlp e ffmpeg
│   │   ├── settings.rs     Configurações e importação de cookies
│   │   ├── hw.rs           Detecção de GPU e escolha do codificador
│   │   ├── cancel.rs       Cancelamento de downloads e conversões
│   │   ├── convert.rs      Conversão de arquivos com progresso
│   │   ├── download.rs     Download, recorte e conversão do vídeo
│   │   ├── preview.rs      Proxy de 360p e frames da pré-visualização
│   │   ├── premiere.rs     Ponte local com o painel do Premiere e instalação da extensão CEP
│   │   ├── update.rs       Atualização automática por canal (Oficial/Dev)
│   │   ├── ytdlp.rs        Análise do link e salvamento de thumbnail
│   │   └── main.rs         Ponto de entrada
│   ├── icons/              Ícones do aplicativo (provisórios)
│   ├── capabilities/       Permissões da janela
│   ├── tauri.conf.json     Configuração do Tauri e do instalador
│   └── Cargo.toml          Dependências Rust
├── premiere-cep/           Painel do Premiere Pro (CEP) e o .reg de debug
├── .github/workflows/      Release oficial (tags) e build dev (branch dev)
├── package.json
└── vite.config.js
```

## Tecnologias

- **Interface:** HTML, CSS e JavaScript puro, com Vite; fonte Nunito
- **Backend:** Rust com Tauri 2, reqwest (download) e zip (extração)
- **Processamento:** yt-dlp e ffmpeg, executados como processos externos; codificadores NVENC, Quick Sync e AMF quando disponíveis

---

## Uso de inteligência artificial

> **Aviso.** O CRIATOOLS foi desenvolvido com auxílio de uma ferramenta de inteligência artificial (Claude, da Anthropic). O autor tem conhecimento de programação e é responsável pelas decisões do projeto e pelo código publicado.

### Como a IA foi usada

O projeto foi construído ao longo de várias sessões de conversa e de trabalho com um agente de programação. Em linhas gerais:

- **Código:** a maior parte do código em Rust, JavaScript, HTML e CSS foi escrita pela IA, a partir de descrições do autor sobre o comportamento esperado.
- **Arquitetura e funções:** a IA propôs a divisão em módulos, a separação entre interface e backend e a forma de executar o yt-dlp e o ffmpeg. O autor aceitou, ajustou ou recusou cada proposta.
- **Interface:** telas, textos em português, animações, controle de trecho e mensagens de erro foram propostos pela IA e ajustados pelo autor a partir do uso real do app.
- **Automação:** o workflow de release do GitHub Actions, o instalador NSIS e a configuração da atualização automática foram gerados com auxílio da IA e revisados pelo autor.
- **Documentação:** este README foi redigido com auxílio da IA e revisado pelo autor.

### Supervisão humana

O autor tem conhecimento de programação e acompanhou cada etapa. O processo também foi alvo de auditoria humana: a estrutura e as funções do código foram revisadas continuamente por uma pessoa, a cada mudança significativa.

### Limites

- A IA pode cometer erros. O código passou por compilação e verificações automáticas, mas o comportamento completo no Windows ainda está em teste (veja "Estado atual").
- Bibliotecas e ferramentas de terceiros, como yt-dlp, ffmpeg, Tauri e as demais dependências, têm autores e licenças próprios. A IA não é autora delas.
- Revise o código antes de usá-lo ou adaptá-lo, e avalie os riscos por conta própria.

## Observações

- O **ffmpeg** instalado pelo app vem do build "release essentials" do gyan.dev, licenciado sob **GPL v3**, porque inclui o x264 e o x265 (usados no H.264 e no H.265). Ele **não** vai dentro do instalador: o app baixa o ffmpeg da fonte oficial na primeira execução.
- O **yt-dlp** precisa ser atualizado com frequência, porque os sites mudam o funcionamento de suas páginas.
- O download é feito pelo **yt-dlp**, projeto de código aberto mantido por terceiros. O CRIATOOLS apenas executa essa ferramenta com o link que você informa. Quem decide o que baixar, e se pode fazê-lo, é o usuário, que deve respeitar os termos de cada site e a legislação do seu país.
- Os cookies do Chrome e do Edge são protegidos pelo navegador. Se a leitura direta falhar, use a opção de enviar um `cookies.txt`.
- O **ícone** atual é provisório.
- Sem certificado de assinatura digital, o Windows exibe aviso do SmartScreen na instalação.

## Histórico de versões

### 0.3.1

- Seletor de canal de atualização **Oficial/Dev** em Configurações > Atualizações, para testar as builds de desenvolvimento e voltar à versão oficial pelo próprio app.

### 0.3.0

- Cancelamento de downloads em andamento, com limpeza dos arquivos parciais.
- Formato **H.264 · MP4 (sem conversão)**, quando a fonte oferece esse formato, com áudio convertido para AAC só se necessário.
- **Corte exato** (padrão) ou **aproximado** (sem recodificar), para as opções Original e H.264 nativo.
- Botão **Abrir pasta** seleciona o arquivo baixado ou convertido no Explorer.
- Mensagem de sucesso em negrito; em caso de erro, o motivo e o que fazer, em vermelho.
- Campos ficam apagados durante o download.
- Controle de trecho com alças em barra, na mesma linha, com a parte fora da seleção escurecendo.
- Correção da rolagem na tela de download, que cortava o topo.
- Instalador NSIS em português e workflow de release no GitHub.
- Atualização automática: o app verifica ao abrir e pelo botão em Configurações, e instala só depois de confirmação.

### 0.2.0

Publicada (tag `v0.2.0`).

- Interface com linhas brancas, cantos arredondados e fonte Nunito.
- Engrenagem com configurações: cookies de login (navegador ou `cookies.txt`) e pasta de download.
- Escolha de GPU ou CPU para H.264 e H.265, automática ou manual.
- Descrição de vantagens e desvantagens de cada formato de edição.

### 0.1.0

- Primeira versão: download com recorte, conversão de arquivos, salvamento de thumbnails e verificação de ferramentas.

## Próximos passos

1. Cadastrar os segredos de assinatura no GitHub e tornar o repositório público. Depois, testar no Windows: download, cancelamento, recorte, pré-visualização, cookies, codificação com GPU, a primeira release e a atualização automática.
2. Estimar o caminho mais rápido de download, com calibração no equipamento.
