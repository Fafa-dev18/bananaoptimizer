# BananaOptimizer

Otimizador leve e portável para Windows e Linux, em Rust, **com interface
gráfica** e **sem tweak milagroso**.

Inspirado na organização dos utilitários pós-formatação (instaladores,
ajustes, configuração, atualizações, correções) — mas com uma regra mais
dura: **nenhum item entra sem explicação em português claro, ganho honesto
declarado, risco e desfazer**. Identidade própria: grafite quente com
amarelo banana como único acento.

- **Interface gráfica leve e responsiva** (egui), na mesma identidade do
  site: terminal limpo em grafite quente, amarelo banana como único
  acento, barra superior e lateral flutuantes, cartões com cantos bem
  arredondados e interruptores grandes. Abrir com dois cliques, sem
  instalar nada. Executável único, portátil. A janela reflui de
  1240×800 até 640×480 (lateral vira rail de ícones e depois chips).
- **87 opções reais** organizadas por categoria, com busca no topo, caixa
  de marcar por item/categoria/tela e interruptor por item. Marcar só
  **seleciona**: nada muda antes da simulação.
- **6 presets em duas camadas** — Essencial, PC fraco, Gamer, Trabalho,
  Notebook e Privacidade máxima. Núcleo só com risco baixo, pré-marcado na
  simulação; extras de risco médio nunca vêm marcados, entram um a um com
  aviso. Nenhum promete FPS nem horas de bateria.
- **Simulação obrigatória e congelada:** você confere exatamente o que
  muda, valor a valor, e aplicar usa exatamente aquela lista.
- **Terminal ao vivo:** painel que mostra cada comando real executado
  (`[CMD]`), saída, erro com próximo passo, duração por item e selo
  `[SIM]` na simulação. Com copiar log e limpar vista.
- **Progresso honesto:** concluídos/total (inclui o ponto de restauração),
  item atual pelo nome, contadores de ok/falha e cancelar entre itens.
  Nada de porcentagem por tempo.
- **Backup antes de mexer:** o estado anterior de cada ajuste vai para
  `banana-backup.json`, ao lado do executável (se a pasta for protegida,
  vai para a pasta de dados do usuário). A gravação é atômica — queda de
  energia no meio não trunca o backup — e reaplicar nunca sobrescreve o
  estado original. Desfazer por item ou tudo.
- **Motor rápido e honesto:** estados de todos os itens são conferidos em
  paralelo ao abrir; item que já está como pedido não é regravado; depois
  de gravar, o programa relê e só declara aplicado se confirmou. A saída
  de cada comando aparece no terminal enquanto ele roda, sem piscar
  janela de console, e leitura travada tem limite de tempo.
- **45 instaladores pós-formatação** via **winget** (gerenciador oficial da
  Microsoft): navegadores, comunicação, mídia, documentos, ferramentas e
  jogos, com conferência do comando antes de instalar. Driver só pelo
  caminho oficial (Windows Update e sites dos fabricantes) — nenhum
  atualizador de driver genérico.
- **Terminal também:** todos os comandos continuam disponíveis.

## Como baixar e usar

A interface nova é a **v3.3.0**, ainda sem release publicada. Na aba
**Releases** do repositório, o pacote disponível continua sendo o da
versão **v3.2.0**:

- **Windows:** baixe `BananaOptimizer-Portable-v3.2.0.zip`, extraia a pasta
  onde quiser (não instala nada) e dê **dois cliques** em
  `BananaOptimizer.exe`: a interface abre. Para itens marcados
  "administrador", clique com o botão direito → **Executar como
  administrador**. O backup (`banana-backup.json`) fica ao lado do
  executável, na mesma pasta extraída — não apague essa pasta se quiser
  desfazer depois.
- **Linux x86_64:** instale pelo terminal, sem `sudo`:

  ```bash
  curl -fsSL https://bananaoptimizer.vercel.app/install.sh | sh
  bananaoptimizer ajuda
  bananaoptimizer simular essencial
  bananaoptimizer
  ```

  O instalador confere o SHA-256, instala em `~/.local/bin/bananaoptimizer`
  e cria atalho no menu de aplicativos. O último comando abre a interface
  gráfica. Se preferir o pacote portátil, baixe
  `BananaOptimizer-linux-x86_64-v3.3.0.tar.gz` no
  [site](https://bananaoptimizer.vercel.app/), abaixo do download do Windows.

A interface abre no **modo simples**, feito para quem só quer limpar o
lixo e dar uma otimizada básica: três ações grandes em linguagem comum
(**Limpar o lixo do PC**, **Otimização básica**, **Meu PC está lento**),
prévia do que vai acontecer antes de confirmar e só três telas (Início,
Desfazer alterações, Sobre). O botão **Avançado** no topo mostra tudo:
as telas são **Início** (presets), **Instaladores**,
**Ajustes**, **Configuração** (inicialização, serviços, energia, disco,
debloat), **Atualizações**, **Correções**, **Backup e desfazer** e
**Sobre e limites**. Escolha um preset ou marque ajustes, clique em
**Simular alterações**, confira a lista e só então **Aplicar agora** —
acompanhando tudo no terminal ao vivo.

Pelo terminal, se preferir, abra o terminal **dentro da pasta extraída**:

```powershell
.\BananaOptimizer.exe simular gamer
.\BananaOptimizer.exe aplicar pc-fraco
.\BananaOptimizer.exe instaladores
.\BananaOptimizer.exe desfazer-tudo
```

## O que ele faz

### Presets
Essencial, PC fraco, Gamer, Trabalho, Notebook e Privacidade máxima —
núcleo seguro revisável item a item, extras moderados opt-in. Limpeza sem
desfazer, debloat, ação única, item de gosto e pausar/desativar
Update/Loja ficam fora de todos os presets.

### Privacidade, jogos, sistema, rede
Desligar sugestões/anúncios/apps silenciosos, ID de publicidade, telemetria
no mínimo suportado, histórico de atividades, Copilot, Recall, busca sem
web; Modo de Jogo, sem gravação em segundo plano, mouse 1:1, plano Alto
Desempenho (fora do preset Notebook); barra limpa, extensões visíveis,
Win+V, caminhos longos; sem P2P de update, limpar DNS, LLMNR.

### Atualizações (pausar, não quebrar)
Pausar o Windows Update por **35 dias** pelo caminho suportado (com aviso
grande de que atrasa correção de segurança e desfazer que retoma na hora),
desativar só a atualização **automática** por política oficial, pausar
atualizações da Microsoft Store sem quebrar app instalado e desativar a
Loja por política, como item separado e mais forte. Nada de matar serviço.

### Correções e registro honesto
SFC, DISM RestoreHealth, wsreset e reset de rede pelos comandos oficiais
da Microsoft. Registro só o estreito e seguro: históricos/MRU conhecidos
e entrada de inicialização apontando para arquivo inexistente — com backup
exportado antes, simulação chave a chave e desfazer restaurando. Ganho de
desempenho declarado: praticamente nenhum; é organização/privacidade.

### Serviços, energia e disco
Serviços pesados em **Manual** (nunca Desativado): SysMain, indexação,
telemetria, DoSvc, Fax/Xbox/Mapas etc.; tarefas agendadas pesadas de
diagnóstico desligáveis com desfazer. Disco detectado pelo caminho
oficial: **SSD recebe só TRIM/retrim, nunca desfragmentação**; HD recebe a
desfragmentação oficial; tipo não detectado, nada roda. Hibernação off
libera espaço no SSD, com aviso de que perde Inicialização Rápida (fora do
preset Notebook). Limpezas sempre com prévia de tamanho.

### Instaladores e drivers
Catálogo curado instalado pelo winget com id oficial e fonte declarada,
conferência antes, progresso por programa e cancelar entre programas. Se o
winget não existir, o programa explica e aponta o App Installer oficial da
Microsoft Store — não baixa nada por fora. Driver: só atalhos oficiais
(Windows Update, NVIDIA, AMD, Intel).

### Inicialização e debloat
Listar, desativar e reativar programas que abrem ao ligar (maior ganho
real de boot) e remover um a um apps pré-instalados da lista segura,
sempre com confirmação.

### Linux
Animações do GNOME, mouse flat, modo escuro, busca sem provedores
externos, TRIM semanal (fstrim.timer), limpeza de cache/miniaturas,
enxugar journal, Flatpak sem uso, revisar autostart. Instaladores são
recurso do Windows/winget; no Linux a tela indica o gerenciador da distro,
sem fingir paridade.

## O que ele propositalmente NÃO faz

Na interface, tela **Sobre e limites**; no terminal, `nao-faz`. Resumo:
não desativa o Defender, não mata o serviço do Update/Store à força, não
limpa registro em massa estilo CCleaner, não tem "limpador de RAM", não
mexe em HPET/timers, não desfragmenta SSD, não apaga pagefile, não
desativa serviço (só Manual), não atualiza driver por programa genérico e
não tem botão "otimizar tudo" sem lista.

## Compilar do código

```bash
cargo build --release
cargo test
```

## Estrutura

```
src/main.rs      entrada: interface gráfica ou comandos de terminal
src/gui.rs       interface egui (terminal limpo grafite + banana, cantos arredondados)
src/catalog.rs   catálogo: itens, presets, instaladores, mitos recusados
assets/          ícone do programa (SVG/PNG/ICO, arco crescente banana)
packaging/linux/ instalador, atalho, ícone e workflow de release do Linux
docs/mockup-interface.html  mockup da interface terminal clean
src/engine.rs    detectar estado, simular, aplicar, desfazer, eventos
src/backup.rs    backup JSON do estado anterior
```

A pasta `app/` é só a entrada de build do workflow de release existente e
aponta para o programa da raiz — o código de verdade é o da raiz. O nome
do binário é `banana-optimizer` porque o workflow procura esse arquivo.

## Licença

MIT
