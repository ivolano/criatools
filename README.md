# **CriaTOOLS**

![Versão](https://img.shields.io/badge/vers%C3%A3o-0.1.0-2da44e)
![Status](https://img.shields.io/badge/status-em%20desenvolvimento-cf222e)
![Plataforma](https://img.shields.io/badge/plataforma-Windows-2da44e)

Aplicativo para Windows que baixa vídeos do YouTube, permite escolher o trecho, converte para formatos de edição e salva o resultado em uma pasta. Feito com [Tauri](https://tauri.app), para ser leve e ter uma interface simples.

> **Uso pessoal.** Antes de baixar qualquer conteúdo, confira os termos do YouTube e os direitos sobre o material.

---

## Estado atual

Esta é a **estrutura inicial**. Parte da interface está pronta, e o processamento ainda não está ligado.

| Recurso | Situação |
|---|---|
| Analisar link (título, autor, duração, qualidades) | Pronto |
| Exibir thumbnail | Pronto |
| Salvar thumbnail na pasta escolhida | Pronto |
| Escolher pasta de download (lembrada entre execuções) | Pronto |
| Sliders de início e fim com validação | Pronto (sem pré-visualização) |
| Verificação de yt-dlp e ffmpeg | Pronto |
| Baixar o vídeo | Pendente |
| Recortar e converter com ffmpeg | Pendente |
| Pré-visualização do frame ao arrastar | Pendente (proxy de baixa resolução) |
| Detecção de GPU e escolha de codificador | Pendente |
| Escolha automática do caminho mais rápido | Pendente |

### Formatos previstos

- **Codecs de vídeo:** H.264, H.265, ProRes 422 HQ, DNxHR HQ e MJPEG (intra-frame).
- **Qualidade:** a resolução disponível para cada vídeo, de acordo com o YouTube.

---

## Requisitos

- Windows 10 ou 11
- [Node.js](https://nodejs.org) (versão LTS), que inclui o npm
- [Rust](https://rustup.rs), com a toolchain padrão
- [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), normalmente já instalado no Windows

Binários externos, que **não** estão no repositório:

- `yt-dlp.exe`: [releases oficiais](https://github.com/yt-dlp/yt-dlp/releases)
- `ffmpeg.exe`: build **GPL** (necessária por causa do x264 e do x265), por exemplo de [gyan.dev](https://www.gyan.dev/ffmpeg/builds/) ou [BtbN](https://github.com/BtbN/FFmpeg-Builds/releases)

Coloque os dois em `src-tauri/binaries/`.

---

## Como rodar

Na pasta do projeto:

```
npm install
npm run tauri dev
```

A janela do aplicativo abre em modo de desenvolvimento.

## Como gerar o instalador

```
npm run tauri build
```

O instalador NSIS é gerado em `src-tauri/target/release/bundle/nsis/`. Ele instala o aplicativo sem exigir administrador.

---

## Estrutura do projeto

```
criatools/
├── index.html              Interface
├── src/
│   ├── main.js             Lógica da interface
│   └── styles.css          Estilos
├── src-tauri/
│   ├── src/
│   │   ├── lib.rs          Comandos expostos ao frontend
│   │   ├── tools.rs        Localização e execução de yt-dlp e ffmpeg
│   │   ├── ytdlp.rs        Análise do link e salvamento de thumbnail
│   │   └── main.rs         Ponto de entrada
│   ├── binaries/           yt-dlp.exe e ffmpeg.exe (não versionados)
│   ├── icons/              Ícones do aplicativo (provisórios)
│   ├── capabilities/       Permissões da janela
│   ├── tauri.conf.json     Configuração do Tauri e do instalador
│   └── Cargo.toml          Dependências Rust
├── package.json
└── vite.config.js
```

## Tecnologias

- **Interface:** HTML, CSS e JavaScript puro, com Vite
- **Backend:** Rust com Tauri 2
- **Processamento:** yt-dlp e ffmpeg, executados como processos externos

---

## Observações

- O **ffmpeg** é distribuído em build GPL. Ao distribuir o instalador, inclua os avisos de licença correspondentes.
- O **yt-dlp** precisa ser atualizado com frequência, porque o YouTube muda o funcionamento do site.
- O **ícone** atual é provisório.
- Sem certificado de assinatura digital, o Windows exibe aviso do SmartScreen na instalação.

## Próximos passos

1. Ligar o botão **Baixar** e o recorte com ffmpeg.
2. Gerar o proxy de baixa resolução e a pré-visualização do frame.
3. Detectar GPU (NVIDIA, Intel, AMD) e escolher o codificador.
4. Estimar o caminho mais rápido, com calibração no equipamento.
