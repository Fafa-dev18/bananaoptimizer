# BananaOptimizer

Otimizador leve e portável para Windows e Linux, em Rust, **sem tweak milagroso**.

Inspirado no espírito do Chris Titus Tech Windows Utility — separar o seguro do
avançado, revisar item a item, criar ponto de restauração — mas com uma regra
mais dura: **nenhum item entra sem explicação em português claro, ganho honesto
declarado e desfazer testado**.

- **Executável único, sem instalador.** Zero dependências (~0,5 MB).
- **Backup antes de mexer:** o estado anterior de cada ajuste vai para
  `banana-backup.json`, ao lado do executável (portátil de verdade).
- **Simulação antes de aplicar:** você vê exatamente o que mudaria.
- **Desfazer por item** ou de tudo, pelo backup.
- **Ponto de restauração** do Windows criado antes de aplicar (quando possível).

## O que ele faz

### Windows — seguros (presets)
- Desligar sugestões, anúncios e apps instalados em silêncio
- Privacidade básica: ID de publicidade, experiências personalizadas
- Telemetria no mínimo suportado (sem prometer "zero" no Home, porque é mentira)
- Modo de Jogo ligado (segura update/reinício durante o jogo)
- Mouse sem aceleração (mira 1:1)
- Mostrar extensões de arquivo e arquivos ocultos
- Tirar Widgets/Chat da barra de tarefas
- Plano de energia Alto Desempenho (ajuda nos 1% lows, não é FPS mágico)
- Desligar compartilhamento P2P de updates (Delivery Optimization)
- Limpeza de temporários **com prévia** de tamanho
- Listar e desativar programas de inicialização (maior ganho real de boot)
- Debloat identificável: lista apps pré-instalados removíveis e remove um a um

### Windows — moderados (fora dos presets, um a um, com aviso)
- Serviços pouco usados (Fax, Xbox, Mapas, Demo) em **Manual** — nunca Desativado
- Desligar hibernação para liberar espaço no SSD

### Linux — equivalente seguro, sem fingir paridade
- Desligar animações do GNOME, mouse em perfil flat
- Limpeza de `~/.cache` com prévia
- Revisar e desativar autostart (`~/.config/autostart`)

## O que ele propositalmente NÃO faz

Rode `bananaoptimizer nao-faz` para a lista completa. Resumo: não desativa
Defender nem Windows Update, não limpa registro, não tem "limpador de RAM",
não mexe em HPET/timers, não desfragmenta SSD, não apaga pagefile e não tem
botão "otimizar tudo" sem lista. Cada um desses é mito ou quebra a máquina
meses depois — o programa explica o porquê de cada um.

## Como usar

Baixe o executável portátil na aba **Releases** do repositório
(`BananaOptimizer.exe` para Windows, `BananaOptimizer-linux` para Linux),
abra o terminal na pasta do arquivo e rode:

```powershell
.\BananaOptimizer.exe simular gamer
```

No Linux: `chmod +x BananaOptimizer-linux` e depois
`./BananaOptimizer-linux simular gamer`.

Ou compile do código:

```bash
cargo build --release
```

Uso:

```bash
bananaoptimizer                  # menu interativo
bananaoptimizer lista            # o que dá para fazer neste sistema
bananaoptimizer ver game-mode    # explicação completa de um item
bananaoptimizer simular gamer    # o que mudaria, sem aplicar
bananaoptimizer aplicar gamer    # aplica com confirmação e backup
bananaoptimizer desfazer game-mode
bananaoptimizer desfazer-tudo
bananaoptimizer inicializacao    # o que inicia com o sistema
bananaoptimizer limpeza          # prévia; limpeza --aplicar apaga
bananaoptimizer debloat          # apps removíveis instalados (Windows)
bananaoptimizer ponto            # ponto de restauração (Windows)
```

Presets (só itens seguros): `essencial`, `gamer`, `privacidade`.
Item que precisa de administrador avisa; abra o terminal como administrador
para esses.

## Estrutura

```
src/main.rs      interface (menu + comandos)
src/catalog.rs   catálogo declarativo: cada item com risco, ganho e aviso
src/engine.rs    detectar, simular, aplicar, desfazer
src/backup.rs    backup JSON do estado anterior
```

As pastas `site/`, `portable/` e `packaging/` são da tentativa anterior e
estão aposentadas. A pasta `app/` é só a entrada de build do workflow
existente e aponta para o programa da raiz — o código de verdade é o da raiz.

## Testes

```bash
cargo test
```

Cobrem integridade do catálogo (ids únicos, explicação completa, preset só
com item seguro), ida e volta do backup JSON e medição/limpeza de pasta.

## Licença

MIT
