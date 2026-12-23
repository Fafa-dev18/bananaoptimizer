# BananaOptimizer

Otimizador leve e portável para Windows e Linux, em Rust, **com interface
gráfica** e **sem tweak milagroso**.

Inspirado no espírito do Chris Titus Tech Windows Utility — separar o seguro
do avançado, revisar item a item, criar ponto de restauração — mas com uma
regra mais dura: **nenhum item entra sem explicação em português claro,
ganho honesto declarado, risco e desfazer**.

- **Interface gráfica bonita e leve** (egui, tema escuro): abrir com dois
  cliques, sem instalar nada. Executável único de ~5 MB, portátil.
- **74 opções reais** organizadas por categoria, com busca e interruptor
  por item. O interruptor só **seleciona**: nada muda antes da simulação.
- **Simulação obrigatória:** você confere exatamente o que muda, valor a
  valor, antes de aplicar.
- **Backup antes de mexer:** o estado anterior de cada ajuste vai para
  `banana-backup.json`, ao lado do executável. Desfazer por item ou tudo.
- **Ponto de restauração** do Windows criado antes de aplicar (quando possível).
- **Terminal também:** todos os comandos continuam disponíveis para quem prefere.

## Como baixar e usar

Na aba **Releases** do repositório, baixe o pacote da versão mais nova:

- **Windows:** baixe `BananaOptimizer-Portable-vX.Y.Z.zip`, extraia a pasta
  onde quiser (não instala nada) e dê **dois cliques** em
  `BananaOptimizer.exe`: a interface abre. Para itens marcados
  "administrador", clique com o botão direito → **Executar como
  administrador**. O backup (`banana-backup.json`) fica ao lado do
  executável, na mesma pasta extraída — não apague essa pasta se quiser
  desfazer depois.
- **Linux:** o release atual traz só o pacote Windows. No Linux, compile
  do código (seção abaixo) e rode `./target/release/bananaoptimizer`.

Na interface: escolha um conjunto pronto (**Essencial**, **Gamer** ou
**Privacidade**) ou ligue os interruptores que quiser em **Otimizações**,
clique em **Simular alterações**, confira a lista e só então **Aplicar agora**.

Pelo terminal, se preferir:

Abra o terminal **dentro da pasta extraída** e rode:

```powershell
.\BananaOptimizer.exe simular gamer
.\BananaOptimizer.exe aplicar gamer
.\BananaOptimizer.exe desfazer-tudo
```

## O que ele faz

### Privacidade
Desligar sugestões/anúncios/apps silenciosos, ID de publicidade, telemetria
no mínimo suportado, histórico de atividades, coleta de digitação, pedidos
de feedback, Copilot, busca do Iniciar sem web/Cortana, destaques da busca.

### Jogos e desempenho
Modo de Jogo, desligar gravação em segundo plano (Game DVR), mouse sem
aceleração (mira 1:1), plano Alto Desempenho, tela cheia clássica, HAGS,
Power Throttling, efeitos visuais no modo desempenho, sem transparência,
menus sem atraso, sem atraso de inicialização, apps da Store sem segundo plano.

### Sistema e interface
Mostrar extensões/ocultos, tirar Widgets/Chat/busca/Visão de Tarefas da
barra, modo escuro, barra à esquerda, segundos no relógio, "Finalizar
tarefa" na barra, menu de contexto clássico, Explorer em Este Computador,
sem recentes, sem propaganda do OneDrive, histórico Win+V, caminhos
longos, status detalhado no boot, Num Lock, sem Teclas de Aderência.

### Rede, energia, limpeza e serviços
Não compartilhar updates P2P, limpar DNS, desligar LLMNR, hibernação off,
USB sem suspensão, PCIe sem economia, limpeza com prévia (temporários do
usuário e do Windows, miniaturas, cache de shaders, CrashDumps, cache do
Windows Update, Lixeira), serviços pouco usados em **Manual** (nunca
Desativado): Fax, Xbox, Mapas, SysMain, indexação, telemetria, impressora,
Bluetooth, Registro Remoto.

### Inicialização e debloat
Listar e desativar programas que abrem ao ligar (maior ganho real de boot)
e remover um a um apps pré-instalados da lista segura (Cortana, Bing,
Clipchamp, Candy Crush etc.), sempre com confirmação.

### Linux
Animações do GNOME, mouse flat, modo escuro, busca sem provedores
externos, limpeza de cache/miniaturas, enxugar journal, Flatpak sem uso,
revisar autostart.

## O que ele propositalmente NÃO faz

Na interface, tela **Sobre e limites**; no terminal, `nao-faz`. Resumo:
não desativa Defender nem Windows Update, não limpa registro, não tem
"limpador de RAM", não mexe em HPET/timers, não desfragmenta SSD, não
apaga pagefile, não desativa serviço (só Manual) e não tem botão
"otimizar tudo" sem lista. Cada um desses é mito ou quebra a máquina
meses depois — o programa explica o porquê de cada um.

## Compilar do código

```bash
cargo build --release
cargo test
```

## Estrutura

```
src/main.rs      entrada: interface gráfica ou comandos de terminal
src/gui.rs       interface gráfica egui (tema escuro, amarelo-banana)
src/catalog.rs   catálogo: cada item com categoria, risco, ganho e aviso
src/engine.rs    detectar estado, simular, aplicar, desfazer
src/backup.rs    backup JSON do estado anterior
```

A pasta `app/` é só a entrada de build do workflow de release existente e
aponta para o programa da raiz — o código de verdade é o da raiz.

## Licença

MIT
