# **CRIATOOLS**

![Versão](https://img.shields.io/badge/vers%C3%A3o-0.2.0-2da44e)
![Status](https://img.shields.io/badge/status-em%20desenvolvimento-cf222e)
![Plataforma](https://img.shields.io/badge/plataforma-Windows-2da44e)

Aplicativo para Windows que baixa vídeos do YouTube, permite escolher o trecho, converte para formatos de edição e salva o resultado em uma pasta. Feito com [Tauri](https://tauri.app), para ser leve e ter uma interface simples.

> **Uso pessoal.** Antes de baixar qualquer conteúdo, confira os termos do YouTube e os direitos sobre o material.

---

## Instalar

1. Acesse a aba **Releases** deste repositório e baixe o arquivo `CRIATOOLS_..._x64-setup.exe` da versão mais recente.
2. Execute o instalador. Ele não pede administrador.
3. Se o Windows mostrar "O Windows protegeu o computador", clique em **Mais informações** e depois em **Executar assim mesmo**. Isso acontece porque o app não tem certificado digital.
4. Abra o CRIATOOLS. Na primeira vez, ele instala sozinho o yt-dlp e o ffmpeg.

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

Alguns vídeos só abrem para quem está logado no YouTube (restrição de idade, conteúdo exclusivo para membros). Para esses casos, há duas opções:

1. **Navegador:** escolha o navegador em que você já entrou no YouTube. O app lê os cookies dele. Se aparecer erro, feche o navegador e tente de novo.
2. **Arquivo cookies.txt:** exporte o arquivo com uma extensão do navegador (procure por "export cookies.txt") e envie na tela de configurações.

Os cookies ficam somente neste computador. Não compartilhe esse arquivo com ninguém.

A mesma tela guarda a **pasta de download**, que também pode ser trocada por lá.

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
| Escolha automática do caminho mais rápido de download | Pendente |
| Botão para cancelar uma operação em andamento | Pendente |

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

---

## Onde ficam os arquivos do app

| O que | Onde |
|---|---|
| Ferramentas instaladas (yt-dlp e ffmpeg) | `%LOCALAPPDATA%\com.criatools.app\bin\` |
| Configurações (`settings.json`) | `%APPDATA%\com.criatools.app\` |
| Cookies enviados manualmente (`cookies.txt`) | `%APPDATA%\com.criatools.app\` |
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
│   │   ├── convert.rs      Conversão de arquivos com progresso
│   │   ├── download.rs     Download, recorte e conversão do vídeo
│   │   ├── preview.rs      Proxy de 360p e frames da pré-visualização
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

- **Interface:** HTML, CSS e JavaScript puro, com Vite; fonte Nunito
- **Backend:** Rust com Tauri 2, reqwest (download) e zip (extração)
- **Processamento:** yt-dlp e ffmpeg, executados como processos externos; codificadores NVENC, Quick Sync e AMF quando disponíveis

---

## Observações

- O **ffmpeg** instalado pelo app vem do build "release essentials" do gyan.dev, licenciado sob **GPL v3**, porque inclui o x264 e o x265 (usados no H.264 e no H.265). Ele **não** vai dentro do instalador: o app baixa o ffmpeg da fonte oficial na primeira execução.
- O **yt-dlp** precisa ser atualizado com frequência, porque o YouTube muda o funcionamento do site.
- Os cookies do Chrome e do Edge são protegidos pelo navegador. Se a leitura direta falhar, use a opção de enviar um `cookies.txt`.
- O **ícone** atual é provisório.
- Sem certificado de assinatura digital, o Windows exibe aviso do SmartScreen na instalação.

## Próximos passos

1. Testar no Windows: download, recorte, pré-visualização, cookies e codificação com GPU.
2. Estimar o caminho mais rápido de download, com calibração no equipamento.
3. Adicionar botão para cancelar downloads e conversões em andamento.
