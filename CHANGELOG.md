# Novidades do Arca4agents

Histórico das mudanças relevantes de cada versão, usado pelos apps desktop e celular e pelas notas de release.

## v0.16.0 — 2026-12-24

- **Atualização da CLI e do MCP (`arca update`):** novo comando que consulta o GitHub Releases, verifica obrigatoriamente o SHA-256 (`SHA256SUMS` e digest da API), valida o executável (`--version`) e substitui o binário `arca` com segurança mesmo com `arca mcp` em execução (suporta `--check`, `--version <X.Y.Z>` e `--force`, além de avisar sobre sessões de agentes abertas e cópias duplicadas no `PATH`).

## v0.15.0 — 2026-12-22

Esta versão traz também tudo da v0.14.3, que não chegou a ser publicada: projetos privados, o novo cabeçalho e a tela Configurações do desktop.

- **Idade das tarefas:** cada tarefa da estante e do carrinho mostra há quanto tempo foi criada ("há 10 dias", "há 2 semanas") no desktop, no celular, no `arca list` e no `arca board`. Diárias, periódicas e concluídas não mostram. No desktop, passar o mouse mostra a data exata.
- **Ordem das tarefas:** escolha se a estante e o carrinho começam pelas mais antigas (padrão), pelas mais novas ou pelo prazo mais próximo, em Configurações (desktop), em Mais (celular) ou com `arca config sort oldest|newest|due`. Vale por aparelho, e as diárias continuam no topo. No desktop, o número do cartão agora é sempre a posição do `arca list`, então só aparece no filtro "Minhas".
- **Decisões entregues ao agente:** com o comando novo `arca context` nos hooks, o agente recebe sozinho as respostas que você já deu aos pedidos de decisão dele, uma vez por sessão (e de novo se você editar). Funciona no Claude Code, no Codex e no Antigravity; o README mostra a configuração.
- **Limite do carrinho:** escolha quantas tarefas quer no carrinho (1 a 99), em Configurações (desktop), em Mais (celular) ou com `arca config cart-limit <n|none>`. A contagem passa a aparecer como `5/7`, em vermelho quando passa, e ao pôr mais uma o app sugere devolver a mais antiga à estante, sem bloquear nada. Conta só as suas tarefas, sem diárias nem periódicas. Vem desligado e sincroniza entre PC e celular.
- **Tempo de vida no carrinho:** escolha quantos dias uma tarefa pode ficar no carrinho (1 a 365), em Configurações, em Mais ou com `arca config cart-lifetime <dias|none>`. Passado o prazo, ela ganha a marca vermelha "há 6 dias no carrinho"; toque nela para concluir, devolver à estante ou dar mais dias (`arca keep` na CLI). Se preferir, ligue a devolução automática na virada do dia. Diárias e periódicas nunca vencem, e as tarefas que já estavam no carrinho contam a partir desta atualização. Vem desligado e sincroniza. No celular, "Desfazer" devolve também a data de entrada.
- **Notas nas tarefas:** cada tarefa aceita até 4.000 caracteres de notas, com quebras de linha, na janela de tarefa (desktop), no formulário (celular) ou com `arca add --notes`, `arca edit --notes <texto|none>` e `arca show <id>`. O cartão mostra só um ícone. Agentes podem gravar notas nas tarefas que já podem alterar, propor notas nas outras (você lê o texto inteiro antes de aprovar) e ler com a ferramenta nova `get_task`. Sincroniza entre PC e celular e vai para o histórico quando a tarefa sai da lista.
- **Revisão da estante:** no máximo uma vez por semana, o quadro e o `arca list` avisam quando há tarefas da estante sem mudança há 4 semanas. A revisão (no aviso, em `Ctrl+K`, em Mais ou com `arca review`) mostra uma por vez, da mais antiga para a mais nova: manter por mais um prazo, levar ao carrinho, apagar ou pular. Dá para parar no meio. Entram também as criadas por agentes, com o nome deles; diárias e periódicas ficam de fora. O prazo muda em Configurações, em Mais ou com `arca config review-weeks <n>` e, como o "manter", vale no PC e no celular.
- **Decisões na conversa:** com `wait`, `request_decision` mostra a pergunta na própria conversa, nos agentes que aceitam perguntas do servidor MCP. A resposta vale como qualquer outra: aparece nos apps, sincroniza e pode ser editada. Sem resposta em 4 minutos, com recusa ou num agente sem suporte, a decisão fica na fila, como antes.
- **Tempo dos agentes:** os gráficos mostram, por projeto e por semana, quantas horas os agentes trabalharam, quantas esperaram você, o tempo mediano até a resposta e quantas decisões foram respondidas. O PC registra a partir desta versão, pelos hooks de `arca ping`, e o celular recebe na sincronização. O passado não é reconstruído; os registros ficam por 400 dias.
- **Avisos no celular:** o Android notifica quando um agente passa a esperar você ou pede uma decisão, mesmo com o app fechado, e tira o aviso quando ele se resolve. Só funciona no Wi-Fi, com o PC na mesma rede, e pode atrasar 15 minutos ou mais. O aviso mostra só o agente e o projeto, nunca o título da decisão. Vem desligado; ligue em **Mais › Avisos**.
- **Tarefas que bloqueiam outras:** diga que uma tarefa depende de outra na edição (desktop e celular) ou com `arca block <id> --by <id>`. O cartão mostra "bloqueada por #12" até a outra ser concluída; é só informação, e a tarefa continua podendo ser movida e concluída. No MCP, `list_tasks` com `ready` devolve só as que já podem ser feitas, e `link_tasks` e `unlink_tasks` criam e removem a ligação.
- **Correção na sincronização:** com três ou mais aparelhos, uma mudança feita sem conexão podia não chegar a todos. E, com o celular adiantado em relação ao PC, uma tarefa criada por um agente ou pelo terminal podia não chegar ao celular. Depois de atualizar o PC, o que se perdeu é enviado de novo.

## v0.14.3 — 2026-12-21

- **Projetos privados e padrão privado no MCP:** projetos podem ser marcados como privados (completamente invisíveis e inacessíveis via MCP, sem vazar existência ou nome), e o padrão global **Privado por padrão** oculta tarefas e decisões sem projeto do MCP além de fazer novos projetos nascerem privados (desktop, celular, CLI `arca project private|public` / `arca config private-default` e sincronização).
- **Novo cabeçalho (desktop):** a primeira linha reúne marca, versão, sincronização e as áreas do app, agora com nome ao lado do ícone; projetos e filtro de autor ficam na linha de baixo. Com muitos projetos, os que não cabem vão para `+N projetos`, e o escolhido continua sempre à vista. Em janelas estreitas, as áreas que não cabem vão para `Mais`.
- **Tela Configurações (desktop):** tema, sincronização, privado por padrão e novidades em um lugar só, aberta pela engrenagem ou pelo `Ctrl+K`. O tema saiu do cabeçalho.

## v0.14.2 — 2026-12-20

- **Botão `← Quadro` padronizado (desktop):** estilo transparente (`btn-ghost`) da tela de Datas aplicado também nas telas de Decisões e Gráficos.

## v0.14.1 — 2026-12-20

- **Polimento visual de Decisões (desktop):** novo ícone de balança, correção de altura/padding no alerta lateral, nos cards da lista e nas alternativas (evitando corte de texto), melhor contraste do checkmark no tema escuro e proteção contra corridas ao alternar/excluir itens.
- **Leitura de diagramas Mermaid largos (Android):** prévia inline em tamanho natural com rolagem horizontal dedicada e tela cheia (`Ampliar`) com zoom por pinça vetorial e botão para girar para paisagem.

## v0.14.0 — 2026-12-20

- **Módulo de tomada de decisão:** agentes podem registrar pedidos assíncronos de decisão via MCP (`request_decision`, `list_decisions`, `get_decision`, `cancel_decision`) com alternativas (escolha única ou múltipla, com resposta livre em anotações) ou aprovação/rejeição, respeitando a política do projeto (`NONE` bloqueia criação/cancelamento).
- **Diagramas Mermaid e imagens sincronizadas:** cada decisão aceita anexos de diagramas Mermaid (renderizados offline no desktop e no Android) e imagens locais PNG/JPEG/WebP até 5 MB sincronizadas entre PC e celular.
- **Desktop, celular, CLI e widget:** nova tela `Decisões` no desktop (ícone com contador, alerta lateral e `Ctrl+K`), destaque em `Agentes` (`Precisa de você`) e telas dedicadas no celular com histórico ADR editável/reabrível, aviso de decisões pendentes no widget Android e comandos `arca decisions` / `arca decision show|decide|reopen`.

## v0.13.5 — 2026-12-19

- **Widgets para a tela inicial (Android):** dois widgets nativos (`Arca — Carrinho` com atalho `+` e `Arca — Agentes e resumo` com faixa de atenção e contadores clicáveis), atualizados automaticamente e acessíveis em `Mais › Widgets da tela inicial`.
- **Tarefas periódicas configuráveis:** crie tarefas que se repetem a cada N dias (2 a 3650), escolhendo o dia de início dentro dos próximos N dias com prévia das próximas ocorrências no desktop e no celular, além de suporte na CLI (`--every`/`--start`), MCP e sincronização.
- **Tarefas diárias no topo com sequência:** diárias aparecem sempre no topo das listas e exibem um ícone de fogo com o contador de dias consecutivos concluídos (desktop, celular, CLI e MCP).

## v0.13.4 — 2026-12-14

- **Seção Agentes filtrada pelos últimos 7 dias:** tanto no desktop quanto no celular, apenas sessões com sinal há menos de 7 dias aparecem por padrão; sessões mais antigas ficam recolhidas atrás do botão `"Ver mais"`.
- **Painel lateral no desktop:** altura dividida meio a meio entre Agentes e Sugestões quando ambos têm itens, mantendo cada card legível e compacto quando vazio.
- **Tema claro, escuro e sistema:** seletor independente por aparelho no desktop (botão na barra superior e paleta `Ctrl+K`) e no celular (`Mais › Aparência`).

## v0.13.3 — 2026-12-14

- **Patch notes no app:** modal de novidades no desktop (clique na versão ou `Ctrl+K`) e tela no celular (Mais › Novidades), com destaque para o que chegou desde a última leitura.
- **Hooks do Codex e do Antigravity:** `arca ping` aceita os eventos e o formato JSON dos dois agentes, além do Claude Code.
- **Segurança do MCP e releases:** limites de tamanho e taxa no servidor MCP, log local de auditoria (`arca log`) e arquivo `SHA256SUMS` nos releases.
- **Site oficial:** página de apresentação e download publicada no GitHub Pages.

## v0.13.2 — 2026-12-05

- **Passar tarefas no cabeçalho:** botão para enviar tarefas para um agente movido para o cabeçalho da aba Agentes no celular.
- **Gráfico de projetos coerente:** gráfico de tarefas concluídas por projeto passa a respeitar os filtros ativos.

## v0.13.1 — 2026-12-04

- **Concluídas por projeto:** gráfico de tarefas concluídas por projeto disponível no desktop e no celular.

## v0.13.0 — 2026-12-04

- **Escolher cotas ocultas:** botão "Escolher cotas" nos gráficos permite ocultar um agente inteiro ou janelas específicas por aparelho; agentes ocultos por inteiro deixam de ser lidos.

## v0.12.0 — 2026-12-04

- **Cota do Antigravity:** acompanhamento da cota do Antigravity (`agy usage`) no desktop e sincronizada para o celular.

## v0.11.0 — 2026-12-04

- **Copiar tarefas para agentes:** envie tarefas diretamente para um agente pela aba Agentes no celular.

## v0.10.0 — 2026-12-04

- **Silenciar projetos:** opção de silenciar projetos para tirá-los dos seletores e filtros mantendo histórico e estatísticas intactos.

## v0.9.2 — 2026-11-14

- **Paleta de comandos `Ctrl+K`:** busca rápida e atalhos na barra de título do app desktop.
- **Pacotes Linux:** instaladores `.deb` e `.AppImage` e binário da CLI para Linux publicados nos releases.

## v0.9.1 — 2026-11-14

- **Nova identidade visual:** logo oficial do Arca nos apps desktop e celular e nos instaladores.

## v0.9.0 — 2026-11-14

- **Datas e aniversários:** anotador de aniversários agrupado e acompanhamento de datas futuras com faixa de aviso no quadro.
- **Sincronização na atualização:** sincronização endurecida ao atualizar a versão do app.

## v0.8.2 — 2026-11-01

- **Painéis com rolagem própria:** cartões do painel lateral (Agentes e Sugestões) rolam internamente e o desktop ganha barras de rolagem discretas.

## v0.8.1 — 2026-10-31

- **Colunas independentes e versão no topo:** colunas do quadro rolam de forma independente e a versão aparece no topo do desktop.
- **Desfazer no celular:** ação "Desfazer" ao mover ou concluir tarefas no app Android.

## v0.8.0 — 2026-10-31

- **Sessões com origem e Remote Control:** dica de origem em sessões sem projeto e botão "Abrir no Claude" quando o Remote Control está ativo.
- **Compatibilidade reversa:** versões anteriores conseguem abrir bancos migrados por versões mais novas.

## v0.7.0 — 2026-10-31

- **Cota dos agentes:** coleta automática da cota de uso do Claude Code e do Codex com gráficos no desktop e sincronização para o celular.

## v0.6.0 — 2026-10-31

- **Gráficos e histórico paginado:** página de gráficos no desktop e no celular, histórico paginado (20 por página) com tags coloridas por projeto e hover dos cartões sem deslocar o layout.

## v0.5.0 — 2026-10-30

- **Novo design do Arca4agents:** visual unificado no desktop e no celular com fonte IBM Plex embutida, cores estáveis por projeto e identificação do aparelho na sincronização.

## v0.4.1 — 2026-10-29

- **Atualizador Android:** habilitado core library desugaring no build Android para suportar o atualizador OTA.

## v0.4.0 — 2026-10-29

- **Primeira versão pública:** apps desktop (Tauri) e celular (Flutter), sincronização na rede local via QR code e atualização automática.
