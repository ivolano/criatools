# **CriaTOOLS**

![Versão](https://img.shields.io/badge/vers%C3%A3o-0.1.0-2da44e)
![Status](https://img.shields.io/badge/status-em%20desenvolvimento-cf222e)
![Plataforma](https://img.shields.io/badge/plataforma-Windows-2da44e)

Aplicativo para Windows que baixa vídeos do YouTube, permite escolher o trecho, converte para formatos de edição e salva o resultado em uma pasta. Feito com [Tauri](https://tauri.app), para ser leve e ter uma interface simples.

> **Uso pessoal.** Antes de baixar qualquer conteúdo, confira os termos do YouTube e os direitos sobre o material.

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
| **Baixar vídeos do YouTube** | Analisa o link, mostra a thumbnail e permite escolher qualidade, formato e trecho. |
| **Salvar Thumbnails** | Busca a imagem de capa de um vídeo e salva na pasta escolhida. |
| **Converter arquivos** | Converte um vídeo do seu computador para outro formato de edição. |

As opções de cada tela aparecem ao clicar nelas, com animação, para não sobrecarregar a interface.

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
| Baixar o vídeo (qualidade e formato escolhidos) | Implementado, ainda não testado no Windows |
| Recortar o trecho com ffmpeg | Implementado, ainda não testado no Windows |
| Pré-visualização do frame ao arrastar (proxy de 360p) | Implementado, ainda não testado no Windows |
| Detecção de GPU e escolha de codificador | Pendente |
| Escolha automática do caminho mais rápido | Pendente |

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

```
npm run tauri build
```

O instalador NSIS é gerado em `src-tauri/target/release/bundle/nsis/`. Ele instala o aplicativo sem exigir administrador.

---

## Onde ficam as ferramentas

As ferramentas instaladas pelo app ficam em:

```
%LOCALAPPDATA%\com.criatools.app\bin\
```

Ao procurar yt-dlp e ffmpeg, o app olha nesta ordem:

1. dentro do próprio instalador (pasta `binaries`, se existir);
2. na pasta acima;
3. no PATH do sistema.

---

## Estrutura do projeto

```
criatools/
├── index.html              Telas da interface
├── src/
│   ├── main.js             Navegação, verificação e lógica de cada tela
│   └── styles.css          Estilos e animações
├── src-tauri/
│   ├── src/
│   │   ├── lib.rs          Comandos expostos ao frontend
│   │   ├── tools.rs        Localização das ferramentas e verificação de requisitos
│   │   ├── setup.rs        Download e instalação de yt-dlp e ffmpeg
│   │   ├── convert.rs      Conversão de arquivos com progresso
│   │   ├── ytdlp.rs        Análise do link e salvamento de thumbnail
│   │   └── main.rs         Ponto de entrada
│   ├── icons/              Ícones do aplicativo (provisórios)
│   ├── capabilities/       Permissões da janela
│   ├── tauri.conf.json     Configuração do Tauri e do instalador
│   └── Cargo.toml          Dependências Rust
├── package.json
└── vite.config.js
```

## Tecnologias

- **Interface:** HTML, CSS e JavaScript puro, com Vite
- **Backend:** Rust com Tauri 2, reqwest (download) e zip (extração)
- **Processamento:** yt-dlp e ffmpeg, executados como processos externos

---

## Observações

- O **ffmpeg** instalado pelo app vem do build "release essentials" do gyan.dev. Confirme que a licença é GPL antes de redistribuir o aplicativo, porque o H.264 e o H.265 dependem do x264 e do x265.
- O **yt-dlp** precisa ser atualizado com frequência, porque o YouTube muda o funcionamento do site.
- O **ícone** atual é provisório.
- Sem certificado de assinatura digital, o Windows exibe aviso do SmartScreen na instalação.

## Próximos passos

1. Ligar o botão **Baixar** e o recorte com ffmpeg.
2. Gerar o proxy de baixa resolução e a pré-visualização do frame.
3. Detectar GPU (NVIDIA, Intel, AMD) e escolher o codificador.
4. Estimar o caminho mais rápido, com calibração no equipamento.
