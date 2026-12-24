<div align="center">

# BananaOptimizer

Otimizador leve e portátil para **Windows e Linux**, em Rust.
Sem tweak milagroso: cada ajuste explica o que faz, o risco e como desfazer.

**[Site e download](https://bananaoptimizer.vercel.app/)** ·
[Última release](https://github.com/Fafa-dev18/bananaoptimizer/releases/latest)

<img src="https://bananaoptimizer.vercel.app/screenshots/modo-simples.webp" alt="Modo simples do BananaOptimizer: limpar o lixo do PC, otimização básica ou meu PC está lento" width="860">

</div>

## Baixar

- **Windows:** baixe o `.zip` portátil no [site](https://bananaoptimizer.vercel.app/)
  ou na [release](https://github.com/Fafa-dev18/bananaoptimizer/releases/latest),
  extraia e dê dois cliques em `BananaOptimizer.exe`. Não instala nada.
- **Linux x86_64:** instale pelo terminal, sem `sudo`:

  ```bash
  curl -fsSL https://bananaoptimizer.vercel.app/install.sh | sh
  bananaoptimizer
  ```

## Como funciona

Abre no **modo simples**: três ações grandes em linguagem comum, com prévia
antes de confirmar. O botão **Avançado** mostra tudo.

- **117 opções em duas abas** — Windows (78) e Linux (39), cada uma só com
  ajuste do seu sistema: privacidade, jogos e desempenho, sistema, rede,
  energia, limpeza, atualizações e correções.
- **6 presets prontos** — Essencial, PC fraco, Gamer, Trabalho, Notebook e
  Privacidade máxima. Risco médio nunca vem marcado sozinho.
- **Simulação antes de aplicar** — você confere valor a valor o que muda;
  aplicar usa exatamente aquela lista, com terminal ao vivo mostrando cada
  comando real.
- **Backup e desfazer** — o estado anterior de cada ajuste é salvo antes de
  mexer; dá para desfazer por item ou tudo.
- **Instaladores pós-formatação** — 45 programas via winget no Windows;
  36 Flatpak do Flathub e 15 ferramentas da distro no Linux. Sempre pelo
  caminho oficial, com o comando conferido antes.

<table>
  <tr>
    <td><img src="https://bananaoptimizer.vercel.app/screenshots/ajustes-linux.webp" alt="Aba de ajustes do Linux, com categorias e risco de cada item"></td>
    <td><img src="https://bananaoptimizer.vercel.app/screenshots/instaladores-linux.webp" alt="Instaladores pós-formatação por sistema"></td>
  </tr>
  <tr>
    <td align="center">Ajustes por sistema, com risco declarado</td>
    <td align="center">Instaladores pós-formatação</td>
  </tr>
</table>

## O que ele não faz

Não desativa o Defender, não mata o Windows Update à força, não limpa
registro em massa, não tem "limpador de RAM", não desfragmenta SSD e não
promete FPS. Driver só pelo caminho oficial — nenhum atualizador genérico.

## Terminal

Tudo também funciona por comando:

```bash
bananaoptimizer simular gamer     # Linux
.\BananaOptimizer.exe simular gamer   # Windows, dentro da pasta extraída
bananaoptimizer lista --linux
bananaoptimizer desfazer-tudo
```

## Compilar

```bash
cargo build --release
cargo test
```

## Licença

MIT
