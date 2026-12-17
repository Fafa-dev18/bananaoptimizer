# BananaOptimizer

Otimizador de Windows **gratuito, open source e feito em Rust**. Para gamers e usuários comuns que querem um PC mais rápido em um clique, sem precisar entender de registro, serviços ou scripts do PowerShell.

## O que faz

| Otimização | O que melhora |
|---|---|
| **Telemetria desativada** | Bloqueia coleta de dados da Microsoft e desativa serviços de telemetria |
| **Limpeza de temporários** | Remove %TEMP%, cache de shaders DirectX e crash dumps |
| **Otimização de registro** | Menus instantâneos, encerramento rápido de apps travados |
| **Modo gaming e input lag** | Desativa Game DVR, prioriza jogos, mouse sem aceleração |
| **Tweaks de rede** | Desativa Nagle, prioriza tráfego de jogos, reduz input lag/ping |
| **Serviços desnecessários** | Desativa SysMain, Mapas, Fax, Registro Remoto, telemetria, etc. |
| **Debloat** | Remove apps pré-instalados que você não usa |

## Recursos

- ✅ **100% gratuito** — sem versão paga, sem assinatura, sem anúncios
- ✅ **Open source** — código no GitHub, auditável por qualquer pessoa
- ✅ **Portable** — baixe, extraia e execute. Não deixa serviços rodando em segundo plano
- ✅ **Reversível** — cria ponto de restauração e backup automático do registro
- ✅ **Sem telemetria no app** — nada é enviado para nossos servidores

## Como usar

### Interface gráfica
1. Baixe a versão portable ou instalador na página [Releases](https://github.com/bananaoptimizer/bananaoptimizer/releases)
2. Extraia e execute `BananaOptimizer.exe` como administrador
3. Selecione as otimizações desejadas e clique em **Aplicar**
4. Reinicie o PC para aplicar tudo (especialmente rede e serviços)

### Linha de comando
```powershell
# Simular (recomendado antes da primeira vez)
BananaOptimizer.exe --dry-run default

# Aplicar as otimizações recomendadas (requer administrador)
BananaOptimizer.exe --apply default

# Ver status e backups
BananaOptimizer.exe --status

# Reverter tudo o que foi alterado
BananaOptimizer.exe --revert-all
```

## Desenvolvimento

O projeto está dividido em:

- `app/` — aplicativo Windows em Rust (GUI egui + otimizações reais no registro/serviços)
- `site/` — landing page em Astro + Tailwind

### Build local (Windows)
```powershell
cd app
cargo build --release
```

O executável será gerado em `app\target\release\banana-optimizer.exe`.

## Licença

Código aberto sob licença [MIT](LICENSE). Feito com ☕ e Rust.

---

**Aviso:** otimizadores não fazem milagre. Ganhos variam conforme o hardware e o estado do seu Windows. Sempre leia o que cada opção faz antes de aplicar.
