# Handover — Olho Estelar (PNGtuber em Rust)

Escrito em 22/12/2026 para a próxima conversa continuar sem perder contexto.
Leia tudo antes de mexer em código. Este arquivo descreve **o que já foi verificado** e o que é **só hipótese**: não trate hipóteses como fatos.

---

## 1. Quem é o usuário e como trabalhar com ele

- **Lucas**, estudante de TI (Sistemas de Informação e ADS), foco em back-end. Responda sempre em **português, de forma direta e concisa**.
- Ele usa o app nas lives do **TikTok LIVE Studio**, pelo driver **OBS Virtual Camera**.
- O que ele espera: que você deduza o contexto, entregue o trabalho pronto e testado, conteste premissas erradas e diga o nível de confiança quando importar. Não quer elogio automático.

**Regras fixas (não negociáveis):**
1. **GitHub:** nunca faça push, Release ou qualquer publicação sem permissão explícita dele **naquele momento**. Peça numa frase própria, no fim da mensagem, dizendo o commit e o repositório.
2. **Lives:** nunca clique em "Iniciar LIVE". As chaves de stream é ele quem cola.
3. **Otimização do PC:** não altere nada (configuração, Registro, drivers, programas) sem explicar antes o quê, onde, o efeito, o risco e como desfazer, e sem receber autorização para cada mudança. Diagnóstico só de leitura pode, avisando antes.
4. **Relatórios:** diga o que foi testado de verdade e o que não foi. Até agora, **nada foi testado no PC dele por mim**: ele testa e conta o resultado.

---

## 2. O projeto

| Item | Valor |
|---|---|
| Nome | Olho Estelar: estrela com um olho num manto escuro, que reage à voz e vira webcam virtual |
| Linguagem | 100% Rust (era Python e foi portado; ele quer que continue só Rust) |
| Repositório | `github.com/LucasJS100/PNGtuber`, branch `main` |
| Pasta no PC dele | `C:\Users\Lucas\Documents\Olho PNGTuber` (clone git, usa **GitHub Desktop**) |
| Executável | `Olho Estelar.exe` na raiz da pasta (~4 MB, estático, sem VC++) |
| Config | `olho.toml` (recarrega na hora) e `presets/*.toml` (por exemplo "Horizontal" e "Vertical") |
| Log | `olho.log` na pasta do app; registra erros com versão, arquivo e linha |
| Versão atual | **1.3.2** (exe já está na pasta dele) |
| Último Release publicado | **v1.2.0** (as versões 1.3.x ainda não têm Release) |
| CI | `.github/workflows/ci.yml` ("Checagem": compila, testa e roda clippy em windows-latest a cada push) e `release.yml` (monta o zip quando um Release é publicado) |

**Hardware e áudio dele, segundo o log:**
- Microfones: Elgato Wave Link (Stream Mix, Chat Mix, Personal Mix), fifine e Steam.
- O personagem escuta o "Stream Mix (Elgato Virtual Audio)".
- Monitor com escala de 100% (não precisa tratar DPI).

### Módulos (`src/`, cerca de 8.700 linhas)
| Arquivo | Função |
|---|---|
| `app.rs` | laço principal: janela, AFK, presets, bandeja, câmera, avisos, "vigia" do microfone e reinício automático em caso de erro |
| `render.rs` | desenho da estrela, do olho, do manto e dos fundos; `draw_background` escolhe o fundo |
| `estetica.rs` | **20 fundos procedurais animados** (Frutiger Aero, dreamcore, weirdcore e webcore, 5 de cada), desenhados pixel a pixel numa imagem pequena e depois ampliados |
| `imgbg.rs` | fundos de imagem da pasta `fundos/` (com movimento lento opcional) |
| `ceu.rs` | fundo de céu com nuvens |
| `pose.rs`, `prop3d.rs`, `input.rs` | poses com controle 8BitDo e teclado AK820 em 3D; leitura de XInput e teclado |
| `afk.rs` | gancho global de teclado (atalhos), mudo/desmudo do microfone pelo Windows (WASAPI) |
| `som.rs` | **novo na 1.3.1**: sons do AFK gerados por código (senoides, WAV na memória, `PlaySoundW`) |
| `audio.rs` | captura do microfone (cpal) e cálculo do volume |
| `vcam.rs`, `nv12.rs` | escrita no driver OBS Virtual Camera (conversão para NV12) |
| `tray.rs` | ícone na bandeja, balões de aviso, iniciar com o Windows |
| `ui.rs` | menu próprio (abas Ajustes, Poses, Ações, Câmera e Presets) |
| `config.rs` | estrutura do `olho.toml` com `serde(default)` e o que o preset guarda ou não |
| `main.rs` | entrada do programa, mais **modos de teste no Linux** (ver seção 5) |

---

## 3. Estado do Git: ATENÇÃO

- O GitHub (`origin/main`) está em **775f05b** (v1.3.0), que é o mesmo commit do PC dele.
- Existem **dois commits que ainda não estão no GitHub**. Eles só existiam no espaço de trabalho da conversa antiga, por isso vão nesta pasta como patches:
  1. `0001-v1.3.1-sons-do-AFK.patch`: som ao ligar e desligar o AFK, bipe a cada N segundos enquanto estiver AFK, balão quando a janela está fechada, seção "Sons" na aba Ações e campos novos `afk_som`, `afk_bipe` e `afk_volume`.
  2. `0002-v1.3.2-corrige-queda-fundo-imagem.patch`: corrige a queda descrita na seção 4.1 e inclui um teste.
- **Primeiro passo da nova conversa:** clonar o repositório, rodar `git am` com os dois patches, compilar e rodar os testes. Depois, **pedir permissão** ao Lucas para fazer o push. Ele vai dar Pull no GitHub Desktop.
- Possível conflito: o `Olho Estelar.exe` está versionado no repositório e o exe da pasta dele já é o da 1.3.2. Depois do Pull, o GitHub Desktop pode mostrar o exe como modificado. Se o conteúdo for o mesmo, ele pode descartar.

---

## 4. Problemas encontrados

### 4.1 Corrigido na 1.3.2: queda com fundo de imagem em movimento (confiança 0.9)
- **Sintoma no `olho.log`:** 5 quedas em 11/12/2026, sempre `index out of bounds: the len is 7680 but the index is 7680 — em src/imgbg.rs:152`. O reinício automático reabriu o app todas as vezes.
- **Causa:** no movimento lento (`drift`), quando o deslocamento chegava na borda da imagem, o pixel vizinho da direita era lido além do fim da linha. 7680 é exatamente 1920 × 4 bytes, uma linha inteira.
- **Correção:** o índice do vizinho é limitado ao último pixel da linha.
- **Teste:** `imgbg::tests::drift_na_borda_nao_estoura`. Quebra no código antigo e passa no novo (verifiquei os dois casos).
- **Falta:** confirmar no PC dele que a queda não volta. Basta procurar `ERRO` no `olho.log` depois de alguns dias.

### 4.2 Aberto: quadros lentos (só hipótese, não investigado)
- O log tem **cerca de 2.100 avisos de "quadro lento"**, com mediana de 110 ms e máximo de 1.874 ms.
- O mais importante é que a média "normal" registrada fica entre **45 e 57 ms**. A 30 FPS, o limite é 33 ms por quadro, então em boa parte do tempo o app parece não alcançar 30 FPS no PC dele.
- Hipóteses a testar, em ordem:
  - Os fundos de imagem e os procedurais em resolução cheia são caros. No servidor, os procedurais levaram de 5 a 13 ms; o PC dele é outro.
  - Concorrência com o jogo, já que ele joga enquanto faz live.
  - Mudança de tamanho da câmera: o log tem 39 trocas de tamanho, por exemplo entre os presets Horizontal e Vertical.
  - O modo econômico entrando e saindo.
- **Como investigar:** medir o tempo por etapa (fundo, personagem, conversão NV12, escrita na câmera) e registrar no log uma média por minuto, com o fundo e o tamanho em uso. Depois cruzar com o fundo ativo.

### 4.3 Pendências e ideias (não começar sem ele pedir)
- **Atualizador pelo app:** já foi explicado a ele, mas não foi implementado.
  - Funcionamento: consultar `releases/latest`, comparar a versão, baixar o zip, conferir o SHA-256, renomear o exe em uso para `.old`, gravar o novo e reabrir.
  - Cuidado: o exe é versionado no git (veja a seção 3). O atualizador deve só avisar quando existir a pasta `.git`.
- **Releases v1.3.x** não foram publicados. Da outra vez, o `gh release create` deu 403 nesse tipo de sessão, e o Release foi feito pelo navegador.
- **Avisos de código morto** aparecem na compilação Linux (`ConfigFile`, `write_atomic`, `next_restart` e outros em `config.rs`). Provavelmente só são usados com `cfg(windows)`. Confirme antes de apagar qualquer coisa.
- **Sons do AFK:** ele aprovou ("gostei dos sons"). Eles tocam na saída padrão do Windows, então a live ouve se capturar o som do PC. Isso está avisado na própria tela.

---

## 5. Como compilar e testar (fluxo que funcionou)

**Linux (testes e renders):**
```sh
cargo build --release && cargo test --release        # 14 testes devem passar
ESTETICA=/tmp/est ./target/release/olho-estelar      # 60 quadros de cada fundo procedural, ms/quadro e PNGs (CW/CH mudam o tamanho)
POSE=1 ./target/release/olho-estelar /tmp/ui         # renderiza o personagem e as abas do menu (ui_<aba>_<pose>.png)
```

**Exe do Windows, a partir do Linux** (MinGW, estático, sem depender do VC++):
```sh
export CARGO_TARGET_DIR=<dir> RUSTC_BOOTSTRAP=1
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-C target-cpu=x86-64-v2 -C link-arg=-static -C link-arg=-static-libgcc"
cargo build --release -Zbuild-std=std,panic_abort --target x86_64-pc-windows-gnu
```

**Entrega no PC dele:**
- A pasta é acessada pela ponte do app desktop: primeiro a cópia para o espaço de trabalho, depois a gravação com `expectedMtimeMs`.
- Gravar o exe funcionou mesmo com o app aberto, mas peça para ele fechar e abrir de novo depois.
- **Não grave arquivos de `src/` direto na pasta dele:** isso causa conflito no Pull. O código vai pelo GitHub (com permissão) e só o exe vai direto para a pasta.

**Antes de dizer que terminou:**
- compilar no Linux e para Windows;
- `cargo test`;
- olhar os PNGs de fundo e do menu quando a mudança for visual (o menu corta textos longos, então confira a largura);
- atualizar a versão no `Cargo.toml` e o README quando a mudança for para o usuário.

---

## 6. Pedido do Lucas para a nova conversa

> Aprimorar todo o fluxo de trabalho e o sistema para produzir resultados de maior qualidade, e identificar e corrigir todos os problemas encontrados.

**Ordem sugerida:**
1. Aplicar os patches e pedir permissão para o push (seção 3).
2. Pedir o `olho.log` mais recente para confirmar a correção 4.1 e investigar 4.2. Ele está em `C:\Users\Lucas\Documents\Olho PNGTuber\olho.log`, e a nova conversa consegue ler se a pasta estiver conectada.
3. Revisar o código procurando outros índices sem verificação de limite no mesmo padrão do 4.1 (laços com `a + 4` e fatias de linha em `render.rs`, `estetica.rs`, `nv12.rs` e `pose.rs`) e adicionar testes.
4. Só depois disso, propor melhorias novas, explicando a vantagem de cada uma, e deixar ele escolher.
