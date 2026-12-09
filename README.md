# Olho Estelar

PNGtuber leve escrito em Rust: uma estrela com um olho, envolta num manto escuro, que reage à sua voz e aparece como **webcam virtual** em qualquer programa de live (TikTok LIVE Studio, OBS, Discord…).

<p align="center"><img src="assets/demo.gif" alt="Olho Estelar falando, digitando e acenando" width="448"></p>

Um único `.exe` de ~4 MB, sem instalar nada além do driver de câmera virtual do OBS.

**[⬇ Baixar a versão mais nova](https://github.com/LucasJS100/PNGtuber/releases/latest)** (pegue o `.zip` em *Assets*, extraia e abra `Olho Estelar.exe`).

## Recursos

- **Reage à voz** com 7 estilos (padrão, pulsar, tremer, quicar, girar, flutuar, olhar) e intensidade ajustável.
- **Webcam virtual**: escreve direto no driver *OBS Virtual Camera* (o OBS não precisa estar aberto); tamanho ajustável pelo menu (horizontal, vertical, quadrado ou personalizado) e 30/60 FPS. O menu avisa se o driver não está instalado e se algum programa está usando a câmera.
- **Modo econômico**: com a janela na bandeja e nenhum programa usando a câmera, o app desenha só 2 quadros por segundo; volta ao normal assim que a live abre a câmera.
- **Fundos**: galáxia, hiperespaço, nebulosa, céu com nuvens, cores lisas, 12 espaços liminares feitos no Blender e 20 fundos animados de estética da internet (Frutiger Aero, dreamcore, weirdcore e webcore, 5 de cada), que também vêm como imagem parada. Imagens próprias na pasta `fundos/` também viram fundo (ampliadas automaticamente).
- **Poses com acessório 3D**, renderizadas pelo próprio app em tempo real:
  - **Controle** (estilo 8BitDo, lilás): botões, gatilhos, direcional e analógicos seguem o seu controle de verdade (XInput); os polegares vão até o botão apertado.
  - **Teclado Ajazz AK820 Pro + mouse**: as teclas afundam e acendem, as duas mãos digitam e a mão direita vai do mouse ao teclado quando precisa.
  - **Automático**: troca sozinho para o que você usou por último.
  - Tamanho, inclinação, giro e posição ajustáveis.
- **AFK**: olho fecha devagar, o acessório cai, aparecem "Zzz" e o microfone escolhido é mutado no Windows (desmuta ao voltar). O microfone nunca fica mudo esquecido: se o app for fechado no meio do AFK (Gerenciador de Tarefas, desligar o PC), ele desmuta na hora ou da próxima vez que abrir.
- **Piscar natural**: ritmo irregular, piscadas duplas e mais piscadas enquanto você fala.
- **Tchau**: uma mãozinha lisa e brilhante acena ao lado da estrela.
- **Teclas de atalho globais** para AFK e tchau (funcionam com o jogo em foco).
- **Fica na bandeja**: fechar a janela deixa o app (e a webcam) rodando no ícone perto do relógio; clique para abrir, botão direito para AFK, tchau ou sair. Também pode abrir junto com o Windows, já escondido na bandeja.
- **Presets**: salve o visual atual com um nome (fundo, cores, reação, poses, zoom, câmera) e troque com um clique ou com **Ctrl+Alt+1…9**; ficam na pasta `presets/`. O que você ajusta com um preset em uso fica salvo nele (dá para desligar). A sensibilidade do microfone não muda com o preset.
- **Desfazer** (Ctrl+Z) e **prévia em tela cheia** (F11). Com a câmera em pé (720×1280 etc.), a prévia do menu fica alta e grande.
- **Se der erro, reabre sozinho**: o erro fica anotado no `olho.log` (com data, hora e versão) e a câmera volta no programa da live em poucos segundos.
- Menu completo no próprio app; as configurações ficam em `olho.toml` e são recarregadas na hora.

## Como usar

1. Instale o [OBS Studio](https://obsproject.com/) uma vez (só para ter o driver *OBS Virtual Camera*).
2. Abra `Olho Estelar.exe`.
3. No programa da live, escolha a câmera **OBS Virtual Camera** (por padrão 1280×720, 30 FPS; mude na aba **Câmera**).
4. Ajuste tudo pelo menu: abas **Ajustes**, **Poses**, **Ações**, **Câmera** e **Presets**.

### Privacidade

- Para animar as poses, o app lê teclado, mouse e controle **somente enquanto uma pose está ligada**. Nada é gravado ou enviado: só o estado do momento fica na memória.
- Modo de teclas **"Automático"** (padrão): letras e números só acendem quando a janela em foco é um jogo em tela cheia, e mesmo assim somem quando você começa a digitar no chat do jogo. Fora do jogo (Discord, navegador, LIVE Studio, senhas), as mãos fingem digitar sem mostrar quais teclas, então ninguém consegue ler o que você escreve. **"Só as de jogo"** mostra só o lado esquerdo (WASD etc.), também só em jogo de tela cheia, e **"Todas"** mostra tudo.

## Publicar uma versão nova (Releases)

A cada envio (push), o `.github/workflows/ci.yml` compila o app no Windows e roda os testes; se algo quebrar, aparece um X vermelho no commit. O `.github/workflows/release.yml` compila e publica o `.exe`. Para publicar:

1. Mande as mudanças para o GitHub (commit + push).
2. Na página do repositório: **Releases → Draft a new release**, crie uma tag nova (ex.: `v1.2.0`) e clique em **Publish release**.

Em alguns minutos o `.zip` com o `.exe` aparece em *Assets* da Release. Também dá para rodar à mão na aba **Actions → Release → Run workflow**.

## Compilar

Requer [Rust](https://rustup.rs/) (edição 2024, Rust 1.85 ou mais novo).

No Windows:

```powershell
cargo build --release
# o programa fica em target\release\olho-estelar.exe
cargo test --release   # testes automáticos (configuração, presets, privacidade das teclas, cores)
```

Para o ícone ser embutido no `.exe`, compile num *Developer PowerShell for VS* (que tem o `rc.exe`); sem ele o app funciona igual, só sem ícone.

Do Linux para Windows (MinGW):

```bash
rustup target add x86_64-pc-windows-gnu
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
RUSTFLAGS="-C link-args=-static -static-libgcc" \
cargo build --release --target x86_64-pc-windows-gnu
```

No Linux o binário roda em modo de teste: gera quadros PNG em vez de abrir a janela (`POSE=1 cargo run --release -- /tmp/saida`).

## Estrutura

```
src/
  main.rs     entrada e modos de teste
  app.rs      janela, laço principal, AFK, teclas de atalho
  render.rs   desenho do personagem, fundos, reações, Zzz
  ui.rs       menu (abas Ajustes, Poses, Ações, Câmera, Presets)
  config.rs   olho.toml e presets
  audio.rs    microfone (WASAPI)
  vcam.rs     webcam virtual (memória compartilhada do OBS Virtual Camera)
  nv12.rs     conversão de cor BT.709
  imgbg.rs    fundos a partir de imagens
  ceu.rs      fundo "Céu com nuvens"
  prop3d.rs   mini renderizador 3D em software (z-buffer, superamostragem, brilho)
  pose.rs     controle, teclado, mouse, mãos e o tchau
  input.rs    Raw Input (teclado/mouse) e XInput (controle)
  afk.rs      tecla global, mudo do microfone
  tray.rs     ícone na área de notificação (bandeja)
assets/       arte do personagem, ícone, fontes e modelos 3D (.op3d)
blender/      scripts do Blender que geram os modelos 3D e os fundos liminares
fundos/       imagens de fundo usadas pelo app
```

### Regerar os modelos 3D

Os modelos do controle e do teclado são exportados do Blender (4.x) para `assets/props/`:

```bash
cd blender
EXPORT=1 blender -b --python props_controle3.py -- ../assets/props/controle.op3d
EXPORT=1 blender -b --python props_teclado3.py  -- ../assets/props/teclado.op3d
```

Os fundos liminares: `blender -b --python backrooms.py -- saida.png` (e os outros scripts), depois `python post.py saida.png final.jpg`.

## Créditos

- Fonte Poppins (Indian Type Foundry), licença SIL Open Font License 1.1 — veja `assets/FONTES.md`.
