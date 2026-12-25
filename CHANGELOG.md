# Changelog

## v3.4.2 — 2026-12-25

Identidade nova e honestidade de resultado. Nenhum item novo no catálogo,
nenhuma mudança no que cada otimização faz.

### Interface

- Identidade visual nova: grafite quase preto (`#0c0d0c`), superfícies
  `#141614`/`#1a1c19`, texto `#f2f3ee` e lima `#b7d94e` como único
  acento. O arco crescente da banana (logo, spinner, seleção, ícone)
  agora é lima sobre grafite. Sem glow, sem degradê, sem verde genérico.
- Windows sem administrador: faixa no topo da tela inicial, nos modos
  simples e avançado, explicando em português simples que sem
  administrador o Windows bloqueia a maioria das otimizações, com o
  botão "Reabrir como administrador" como ação principal. O mesmo botão
  no topo da janela também virou principal. Aberto como administrador,
  uma linha confirma.
- Na prévia, item que precisa de administrador aparece marcado também
  no modo simples, e o aviso diz direto que o Windows bloquearia.
- Resultado com falha não se chama mais "Pronto": vira "Terminou com
  falhas" e, sem elevação, aponta o botão de reabrir como administrador.
- Espaçamento numa grade de 4px e escala de texto enxuta, iguais em
  todas as telas. Terminal sem pontinhos decorativos de janela.

### Correções de sucesso falso

Item só conta como aplicado/desfeito depois de conferido no sistema,
não só pelo código de saída do comando:

- Plano Alto Desempenho e serviços em Manual conferem o estado real
  depois de aplicar e depois de desfazer.
- Hibernação, pausa do Windows Update e registro restaurado são
  relidos; se não pegou, é falha e o backup fica guardado.
- GSettings (aplicar e desfazer) e perfil de energia no desfazer
  ganharam a mesma releitura que já existia em outros itens.
- Esvaziar a Lixeira confere se esvaziou mesmo; religar as tarefas
  agendadas no desfazer confere se religaram (antes o erro era
  engolido em silêncio).
- Instalação pelo winget confere o programa na lista depois, igual ao
  Flatpak e ao debloat já faziam.

O pré-voo de elevação da v3.4.1 continua: item de administrador sem
elevação falha antes de mexer em qualquer coisa, dizendo o caminho.

### Código

- Limpa Ponytail: cartão repetido 11 vezes virou um só componente,
  três blocos iguais de "rodar em segundo plano" em Configuração
  viraram um helper, escrita de registro sem duplicação. Sem mudança
  de comportamento, sem cortar validação, backup ou desfazer.
