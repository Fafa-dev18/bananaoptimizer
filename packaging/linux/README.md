# BananaOptimizer no Linux

Pacote atual: **Linux x86_64**, com interface gráfica e comandos de terminal
no mesmo executável.

## Instalar pelo terminal

```bash
curl -fsSL https://bananaoptimizer.vercel.app/install.sh | sh
```

O instalador:

- não pede `sudo`;
- baixa o pacote Linux mais recente;
- confere o SHA-256 antes de extrair;
- testa se o executável roda na máquina antes de substituir o anterior;
- instala em `~/.local/bin/bananaoptimizer`;
- cria ícone e atalho no menu de aplicativos;
- preserva `banana-backup.json` ao atualizar ou remover.

Depois de instalar:

```bash
bananaoptimizer ajuda
bananaoptimizer lista
bananaoptimizer simular essencial
bananaoptimizer
```

O último comando abre a interface gráfica. Simule antes de aplicar qualquer
preset ou ajuste.

## Baixar o pacote sem instalar

No site, abaixo do download do Windows, fica o botão **Download para Linux**.
O arquivo `.tar.gz` contém:

- `bananaoptimizer` — executável;
- `bananaoptimizer.svg` — ícone;
- `bananaoptimizer.desktop` — atalho;
- `LICENSE`;
- `README.md`.

Extraia e rode `./bananaoptimizer ajuda` para usar de forma portátil.

## Atualizar

Rode o mesmo comando de instalação. Ele troca o executável de forma atômica e
mantém o backup usado pelo desfazer.

## Remover

```bash
curl -fsSL https://bananaoptimizer.vercel.app/install.sh | sh -s -- --uninstall
```

Isso remove executável, ícone e atalho. O `banana-backup.json` continua na
pasta do executável para o desfazer não sumir junto com o programa.

## Limites honestos

- O pacote pronto é para **x86_64**. ARM ainda não tem binário publicado.
- A interface precisa de uma sessão gráfica X11 ou Wayland com OpenGL; os
  comandos de terminal funcionam sem abrir a janela.
- Os ajustes Linux atuais são principalmente de GNOME, cache, journal,
  Flatpak e TRIM semanal. Instaladores pós-formatação continuam sendo um
  recurso do Windows/winget; no Linux, use o gerenciador da sua distribuição.
- Nenhum ajuste é aplicado pela instalação. Aplicar continua exigindo
  simulação, confirmação e backup.
