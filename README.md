# Arca for Agents

Gerenciador de tarefas em CLI (Rust + SQLite) baseado no [Arca](https://github.com/mastrien/arca),
com prazo de referência, projetos com pastas vinculadas e visibilidade da atividade de agentes de IA.
Especificação completa em [`spec.md`](spec.md); apps e sincronização em [`spec-apps.md`](spec-apps.md).

- **Estante** (`SHELF`): o que você decidiu conscientemente não priorizar agora.
- **Carrinho** (`CART`): o que você quer manter por perto. Não significa "fazendo".
- **Feito** (`DONE`): concluída. Na virada do dia vai para o histórico; diárias voltam a pendentes.

## Instalação

```sh
cargo install --path crates/arca-cli
```

Para atualizar o binário instalado (que atende a CLI, os hooks e o servidor `arca mcp`) a partir do GitHub Releases com verificação obrigatória de SHA-256:

```sh
arca update                       # baixa a última versão, confere SHA-256 e substitui o binário
arca update --check               # só verifica se há versão nova
arca update --version 0.15.0      # instala uma versão específica
arca update --force               # reinstala mesmo já estando na mesma versão
```

No Windows, a substituição funciona mesmo com sessões de `arca mcp` abertas; depois de atualizar, reinicie o servidor MCP (ou o agente) para carregar a versão nova. Em plataformas sem binário pré-compilado (ex.: macOS ou ARM), o comando indica o `cargo install --locked --git ... --tag vX.Y.Z arca` correspondente.

O banco fica no diretório de dados do usuário (no Windows, `%APPDATA%\mastrien\arca\data\arca.db`).
A variável `ARCA_DB` aponta para outro arquivo, o que é útil para testes.
Bancos da v1 são migrados automaticamente no primeiro comando.

Para inspecionar o banco, outras ferramentas (ex.: `sqlite3`, DB Browser) servem só para
**ler**: as escritas disparam triggers de sincronização que chamam funções registradas pelo
`arca-core` (`arca_clock`, `arca_uuid`), e essas funções não existem fora dele.

## Tarefas

```sh
arca add "Escrever proposta" --due 2026-11-05 -p mestrado   # prazo: AAAA-MM-DD, hoje, amanhã, +3d, +2w
arca add "Ler 10 páginas" --daily
arca add "Ideia pra depois" --shelf
arca list                         # Cart e Shelf, com posições [n]
arca list --id -p mestrado        # ids; só um projeto (com resumo)
arca list --agents                # inclui tarefas criadas por agentes (sempre com ids)
arca list --only-agents
arca done 0                       # posição no carrinho
arca done --id 12
arca take 0 -p mestrado           # posição contada dentro da lista do projeto
arca put-back 2
arca edit 12 --due none -p none   # limpa prazo e projeto
arca delete 12
arca history
arca config sort due              # ordem da estante e do carrinho: oldest (padrão) | newest | due
arca config cart-limit 7          # avisa quando o carrinho passar de 7 tarefas suas; none desliga (padrão)
arca config cart-lifetime 5       # marca em vermelho quem está há 5 dias ou mais no carrinho; none desliga (padrão)
arca config cart-auto-return on   # devolve as vencidas à estante na virada do dia; off só marca (padrão)
arca edit 12 --notes "contexto"     # notas da tarefa, até 4000 caracteres (none apaga)
arca show 12                        # a tarefa com as notas inteiras e o que a bloqueia
arca block 12 --by 9                # a 12 só deve ser feita depois da 9; arca unblock 12 --by 9 desfaz
arca review                         # revê, uma por vez, as tarefas paradas na estante
arca keep 2                       # mais dias: recomeça a contagem dessa tarefa
```

A ordem vale para o aparelho (não sincroniza) e o app desktop usa a mesma. As diárias ficam sempre no
topo, e as posições `[n]` seguem o que o `arca list` mostra.

O limite do carrinho (1 a 99) nunca bloqueia: a tarefa entra e o `arca` sugere devolver a mais antiga. Ele conta
só as suas tarefas, sem diárias nem periódicas, e sincroniza com os outros aparelhos.

Uma tarefa bloqueada mostra `bloqueada por #9` até a 9 ser concluída, e volta a mostrar se ela for reaberta. É só
informação: dá para mover e concluir a bloqueada. Apagar uma das duas, ou concluí-la e virar o dia, remove a ligação.
Diárias e periódicas não bloqueiam, porque sempre voltam. As ligações sincronizam; se dois aparelhos sem conexão
fecharem um ciclo, a ligação mais nova sai.

O tempo de vida (1 a 365 dias) conta dias de calendário desde que a tarefa saiu da estante, inclusive nas tarefas
de agentes: com 5 dias, quem entrou na segunda vence no sábado. Editar, concluir e reabrir não mudam a contagem.
Diárias e periódicas nunca vencem. A devolução automática roda só no aparelho que recebe as sincronizações (o PC).

O prazo é **só referência**: passar dele não muda status nem apaga nada. O `list` mostra "em 3 dias", "hoje", "passou há 2 dias".

### Virada do dia

Não precisa mais de `arca check`. No primeiro comando de cada dia (inclusive o `ping` dos hooks), o Arca:

1. registra no histórico cada tarefa concluída **com a data em que foi concluída**;
2. devolve as diárias concluídas ao carrinho como pendentes;
3. remove as não diárias concluídas.

`arca check` continua existindo como comando legado: arquiva **agora** tudo que está concluído, inclusive o que foi concluído hoje.

## Projetos

```sh
arca project add mestrado                 # política de agentes padrão: OWN
arca project add lab --policy all         # none | own | all
arca project link mestrado                # vincula a pasta atual
arca project link mestrado C:\pesquisa\mestrado
arca project which                        # projeto da pasta atual (pasta vinculada mais específica)
arca project list                         # pastas e contagem: estante · carrinho · feitas
arca project policy mestrado none
arca project rename mestrado dissertacao
arca project mute mestrado                # some dos seletores e filtros dos apps; fica no histórico e nas estatísticas
arca project unmute mestrado
arca project unlink C:\pesquisa\mestrado
arca project delete dissertacao           # as tarefas ficam sem projeto
```

Os caminhos são normalizados: absolutos, com `/`, sem barra final. No Windows também valem
o formato do Git Bash (`/c/pasta`) e a comparação ignora maiúsculas. No Termux, symlinks são resolvidos.

## Atividade de agentes

`arca ping` registra o sinal de vida de uma sessão. Ele lê o JSON do hook no stdin
(`session_id`, `cwd`, `hook_event_name`), resolve o projeto pelo `cwd` e **nunca** escreve no
stdout nem falha (erros vão para `ping-errors.log`, ao lado do banco). Isso importa porque o
stdout dos hooks `SessionStart` e `UserPromptSubmit` entra no contexto do agente.

| Evento do hook | Estado |
|---|---|
| `SessionStart`, `UserPromptSubmit`, `PostToolUse`, `PreInvocation` (Antigravity) | `WORKING` |
| `Stop`, `Notification`, `PermissionRequest` e `Interrupt` (Codex) | `WAITING` |
| `SessionEnd` | `ENDED` |

O Antigravity manda os mesmos dados em camelCase (`conversationId`, `hookEventName`); o
`arca ping` aceita os dois formatos.

```sh
arca agents                       # sessões por projeto
arca agents --window 30 --all
arca config active-window 15      # minutos até "trabalhando" virar "possivelmente parada" (padrão 10)
arca project window mestrado 30   # janela própria do projeto ("none" volta para a global)
arca ping --state working --agent antigravity --task 12   # registro manual, ligado à tarefa #12
```

Quando a sessão está ligada a uma tarefa, o painel mostra "em #12 Título".

Sessão sem projeto ganha uma dica de origem, como `app Claude · sessão lateral`, `~/desktop/notas`,
`worktree de c:/root_lab/app`, `WSL · c:/x`, `provavelmente nuvem · /home/user/repo` ou
`· pelo MCP, sem hooks`. Ao ligar uma pasta a um projeto, as sessões que já rodavam nela passam
para o projeto.

Com o Remote Control do Claude Code ligado, o `arca ping` lê o link da sessão
(`https://claude.ai/code/session_...`) no fim do transcript, nos eventos `SessionStart`,
`UserPromptSubmit`, `Stop` e `Notification`. O desktop e o celular mostram então o botão
"Abrir no Claude". O formato do transcript não é documentado; se mudar, o botão só deixa de
aparecer.

O nome do agente vem de `--agent` ou da variável `ARCA_AGENT`. Ele é declarado pelo próprio
agente: serve para uso local e **não é** um mecanismo de segurança.

### Hooks dos agentes

Os três agentes chamam o mesmo `arca ping`; só muda o arquivo de configuração. O `arca`
precisa estar no `PATH`. Use em `--agent` o mesmo nome do registro do MCP (`claude-code`,
`codex`, `antigravity`): assim as chamadas de ferramenta do MCP caem na sessão dos hooks.

#### Respostas de decisão no contexto

`arca context` roda nos mesmos hooks e escreve no stdout as decisões que o usuário já respondeu e que
aquela sessão ainda não viu, para o agente não precisar lembrar de chamar `get_decision`. Ele lê o
mesmo JSON do `arca ping` e acha o projeto pelo `cwd`.

- Só entram decisões pedidas por este agente (`--agent`) no projeto da pasta. Projetos privados e, com
  o padrão privado ligado, itens sem projeto ficam de fora, como no MCP.
- Cada resposta sai uma vez por sessão, e de novo se você a editar. Uma sessão nova recebe as dos
  últimos 7 dias.
- São no máximo 2.000 caracteres; o que não couber vira uma linha que manda usar `get_decision`.
- Sem nada a entregar, ou em caso de falha, o stdout fica vazio (erros vão para `ping-errors.log`).

Ele só funciona nos eventos cuja saída chega ao agente: `SessionStart` e `UserPromptSubmit` (Claude
Code e Codex) e `SessionStart` e `PreInvocation` (Antigravity, com `--format antigravity`). Nos outros
ele não faz nada. O `arca ping` continua silencioso, e os dois ficam lado a lado nos exemplos abaixo.

#### Decisão respondida na conversa

Com `wait: true`, `request_decision` mostra a pergunta na própria conversa, com um campo de anotações,
nos agentes que aceitam perguntas do servidor (*elicitation*, no MCP). Vale para uma escolha, várias ou
aprovar/rejeitar.

- A decisão é gravada antes da pergunta. A resposta aparece nos apps, sincroniza e pode ser editada.
- Recusar, fechar ou passar de 4 minutos não cancela: a decisão continua na fila, e o agente é avisado.
  O mesmo vale para agentes sem suporte.
- Se você responder no app enquanto a pergunta está aberta, vale a resposta do app.
- Anexos aparecem só no app; a pergunta avisa que eles existem.

#### Hooks do Claude Code

Adicione em `~/.claude/settings.json` (ou no `.claude/settings.json` de um projeto). No Windows, o Claude Code executa hooks no Git Bash quando ele está instalado.

```json
{
  "hooks": {
    "SessionStart": [
      {
        "hooks": [
          { "type": "command", "command": "arca ping --agent claude-code", "timeout": 5 },
          { "type": "command", "command": "arca context --agent claude-code", "timeout": 5 }
        ]
      }
    ],
    "UserPromptSubmit": [
      {
        "hooks": [
          { "type": "command", "command": "arca ping --agent claude-code", "timeout": 5 },
          { "type": "command", "command": "arca context --agent claude-code", "timeout": 5 }
        ]
      }
    ],
    "PostToolUse": [
      { "hooks": [{ "type": "command", "command": "arca ping --agent claude-code", "timeout": 5 }] }
    ],
    "Stop": [
      { "hooks": [{ "type": "command", "command": "arca ping --agent claude-code", "timeout": 5 }] }
    ],
    "Notification": [
      {
        "matcher": "permission_prompt|idle_prompt",
        "hooks": [{ "type": "command", "command": "arca ping --agent claude-code", "timeout": 5 }]
      }
    ],
    "SessionEnd": [
      { "hooks": [{ "type": "command", "command": "arca ping --agent claude-code", "timeout": 5 }] }
    ]
  }
}
```

Se já houver uma chave `"hooks"`, junte as entradas em vez de substituí-la.

O `PostToolUse` existe porque uma pergunta ou um pedido de permissão disparam `Notification`
("esperando você"), mas a resposta não dispara `UserPromptSubmit`. Sem ele, a sessão ficaria
"esperando" enquanto o agente trabalha. O ping é síncrono (cerca de 60 ms) de propósito: com
`async`, ele poderia terminar depois do `Stop` e deixar a sessão como "trabalhando".

#### Hooks do Codex

Crie `~/.codex/hooks.json` (no Windows, `%USERPROFILE%\.codex\hooks.json`) ou o
`.codex/hooks.json` de um projeto confiável. Os hooks já vêm ligados no Codex, mas cada hook novo
ou alterado só roda depois de revisado: abra `/hooks` no Codex e marque-os como confiáveis.

```json
{
  "hooks": {
    "SessionStart": [{ "hooks": [
      { "type": "command", "command": "arca ping --agent codex", "timeout": 5 },
      { "type": "command", "command": "arca context --agent codex", "timeout": 5 }
    ] }],
    "UserPromptSubmit": [{ "hooks": [
      { "type": "command", "command": "arca ping --agent codex", "timeout": 5 },
      { "type": "command", "command": "arca context --agent codex", "timeout": 5 }
    ] }],
    "PostToolUse": [{ "hooks": [{ "type": "command", "command": "arca ping --agent codex", "timeout": 5 }] }],
    "PermissionRequest": [{ "hooks": [{ "type": "command", "command": "arca ping --agent codex", "timeout": 5 }] }],
    "Stop": [{ "hooks": [{ "type": "command", "command": "arca ping --agent codex", "timeout": 5 }] }],
    "Interrupt": [{ "hooks": [{ "type": "command", "command": "arca ping --agent codex", "timeout": 5 }] }],
    "SessionEnd": [{ "hooks": [{ "type": "command", "command": "arca ping --agent codex", "timeout": 5 }] }]
  }
}
```

O Codex manda no stdin o mesmo JSON do Claude Code. Ele não tem `Notification`: o pedido de
aprovação chega pelo `PermissionRequest`, e a volta ao trabalho, pelo `PostToolUse`. O
`SessionEnd` e o `Interrupt` têm no máximo 3 s de timeout, folga de sobra para o ping. Quem já
declara hooks em `config.toml` pode usar a forma em TOML, `[[hooks.Stop]]` e
`[[hooks.Stop.hooks]]`; não use os dois formatos no mesmo nível, porque o Codex avisa na abertura.

#### Hooks do Antigravity

Crie `.agents/hooks.json` na raiz do workspace ou o global `~/.gemini/config/hooks.json`. Os dois
valem para o app, o IDE e o CLI (`agy`); hooks em `~/.gemini/antigravity-cli/settings.json` não são
lidos. O formato é diferente: cada entrada tem um nome, e só os eventos de ferramenta levam
`matcher`.

```json
{
  "arca": {
    "SessionStart": [
      { "type": "command", "command": "arca ping --agent antigravity", "timeout": 5 },
      { "type": "command", "command": "arca context --agent antigravity --format antigravity", "timeout": 5 }
    ],
    "PreInvocation": [
      { "type": "command", "command": "arca ping --agent antigravity", "timeout": 5 },
      { "type": "command", "command": "arca context --agent antigravity --format antigravity", "timeout": 5 }
    ],
    "PostToolUse": [
      { "matcher": "*", "hooks": [{ "type": "command", "command": "arca ping --agent antigravity", "timeout": 5 }] }
    ],
    "Stop": [{ "type": "command", "command": "arca ping --agent antigravity", "timeout": 5 }]
  }
}
```

Os hooks aparecem em Customizations › Hooks no painel do agente (app e IDE) e em `/hooks` no CLI.
O Antigravity não tem evento de fim de sessão nem de "esperando você" no meio da resposta: a sessão
fica "esperando" depois do `Stop` e vira "possivelmente parada" quando passa a janela de atividade.

## Tempo dos agentes

O `arca ping` também registra, no PC, os períodos em que cada sessão trabalhou ou esperou você. Os
gráficos (desktop e celular) mostram, por projeto e por semana, as horas de cada um, o tempo mediano
até a resposta e quantas decisões foram respondidas.

- O trabalho termina no último sinal quando o silêncio passa da janela de "ativo agora"
  (`arca config active-window`). Uma chamada de ferramenta mais longa que a janela não conta.
- São horas de agente: dois agentes ao mesmo tempo somam. No total, cada espera conta no máximo 2
  horas; a mediana usa o tempo inteiro.
- O registro começa nesta versão e fica por 400 dias, mesmo que o projeto seja apagado. O celular
  recebe pela sincronização. Nada disso aparece no MCP.

## Cota dos agentes

O Arca guarda o percentual usado de cada janela de limite dos agentes e mostra a série na
página de gráficos do desktop.

- **Claude Code** (planos Pro/Max): a cota chega pela statusline. O Claude Code manda o campo
  `rate_limits` (janelas de 5 h e de 7 dias) no JSON do stdin. `arca usage statusline` grava as
  janelas e imprime a linha (`5h 23% · 7d 41%`). Ele nunca falha: os erros vão para
  `ping-errors.log`. Em `~/.claude/settings.json`:

  ```json
  { "statusLine": { "type": "command", "command": "arca usage statusline" } }
  ```

- **Codex**: `arca usage codex` sobe o `codex app-server` e chama `account/rateLimits/read`.
  Enquanto está aberto, o app desktop faz essa leitura a cada 15 min. Na página de gráficos, o
  botão "Ler agora" faz uma leitura na hora.
- **Antigravity**: `arca usage antigravity` roda o CLI oficial (`agy usage --json`) e grava as
  janelas de cada grupo de modelos (`gemini`, `claude-gpt`; 5h e semanal). O app desktop lê
  junto com o Codex, a cada 15 min e no botão "Ler agora".

Nos gráficos (desktop e celular), "Escolher cotas" oculta um agente inteiro ou só algumas
janelas dele, para quem não usa algum provedor. A escolha vale para o aparelho (fica em
`app_meta`, sem sincronizar), e um agente oculto por inteiro também deixa de ser lido pelo app.

Uma leitura igual à anterior só é gravada depois de 30 min, e as leituras com mais de 180 dias
são apagadas. `arca usage` mostra a última leitura de cada janela.

O celular recebe as leituras do PC na sincronização: na primeira vez, os últimos 30 dias; depois,
só as novas. Ele não lê a cota sozinho.

## Board

```sh
arca board                        # Estante | Carrinho | Feito hoje, e o painel de agentes
arca board --agents -p mestrado
arca board --width 50             # abaixo de 72 colunas (ex.: Termux) as colunas ficam empilhadas
```

## Servidor MCP

`arca mcp` é um servidor MCP (stdio) com as ferramentas `project_for_cwd`, `list_projects`,
`list_tasks`, `get_task` (com as notas), `add_task`, `edit_task`, `move_task`, `done_task`, `link_tasks`, `unlink_tasks`, `delete_task`, `suggest_change`,
`list_suggestions`, `set_working_task` e `report_activity`.
Todas operam por **id** e passam pela política do projeto, aplicada no servidor:

| Política | O agente pode |
|---|---|
| `NONE` | só ler |
| `OWN` (padrão; também para tarefas sem projeto) | criar, e alterar/mover/concluir/apagar só as tarefas que ele criou |
| `ALL` | criar, editar, mover e concluir todas as tarefas do projeto; **apagar** só as que ele criou |

Apagar é irreversível, então mesmo em `ALL` o agente só apaga as próprias tarefas; nas suas ele propõe
com `suggest_change` (ação `DELETE`).

Uma violação devolve um erro de ferramenta com o motivo (ex.: "Tarefa #12 criada pelo usuário;
política OWN ..."). `list_tasks` informa em `can_modify` o que o agente pode alterar. Tarefas criadas
por agentes vão para a estante por padrão e ficam com `created_by = agent:<nome>`.

`list_tasks` com `ready: true` devolve só as tarefas não concluídas e sem bloqueio aberto, e `blocked_by` traz os
ids do que bloqueia cada uma. `link_tasks` exige poder alterar as duas tarefas. Uma tarefa que só depende de outra
de projeto privado aparece como pronta, porque o agente não pode saber que a outra existe.

Registro em cada agente:

```sh
claude mcp add --scope user arca -- arca mcp --agent claude-code
codex mcp add arca -- arca mcp --agent codex
agy mcp add arca -- arca mcp --agent antigravity
```

Toda chamada de ferramenta conta como sinal de vida. Ela vai para a sessão dos hooks do mesmo
agente na mesma pasta (ou no mesmo projeto). Se o agente não tem hooks, o servidor registra uma
sessão própria, encerrada quando ele fecha. `report_activity` informa um estado explícito, e
`set_working_task` liga a sessão à tarefa em andamento.

### Segurança do servidor MCP

- **Texto não confiável.** Títulos e motivos podem vir de outros agentes ou de texto colado por você.
  O servidor limita títulos a 200 caracteres e motivos a 500, recusa quebras de linha e caracteres de
  controle, e as instruções dizem ao agente para tratá-los como dados, nunca como ordens. Isso reduz
  o risco de injeção de prompt, mas não o elimina.
- **Auditoria.** Toda chamada que altera dados (inclusive as recusadas pela política) fica registrada
  só neste aparelho (não entra no `arca sync`) por 90 dias: `arca log [--agent claude-code] [--limit 50]`.
- **Limites por agente.** Até 30 tarefas criadas por hora (`ARCA_MAX_TASKS_PER_HOUR`) e 20 sugestões
  pendentes (`ARCA_MAX_PENDING_SUGGESTIONS`). `list_tasks` devolve até 200 tarefas (`limit`, máximo 1000);
  se houver mais, o último item da lista traz `{"truncated": true, ...}`.
- **Identidade do agente não é segurança.** `--agent`/`ARCA_AGENT` é declarado pelo próprio agente e serve
  para separar o que cada um criou, não para impedir que um processo se passe por outro. Qualquer
  processo do seu usuário também lê o banco SQLite diretamente. O `cwd` informado precisa ser um
  caminho absoluto. Em Linux e macOS o arquivo do banco é criado com permissão 0600.
- **Instalação e atualização.** Cada release publica `SHA256SUMS` com os hashes da CLI e do APK; o `arca update` confere o SHA-256 automaticamente antes de substituir o executável (e valida `<binário> --version`). Se preferir conferir à mão, use `sha256sum -c SHA256SUMS --ignore-missing`, ou compile com `cargo install --locked --git https://github.com/mastrien/arca4agents --tag vX.Y.Z arca`.

### Sugestões

Quando a política não deixa o agente mexer numa tarefa, ele pode propor a mudança com
`suggest_change` (concluir, mover, editar ou apagar, com um motivo). Só você aplica:

```sh
arca suggestions          # pendentes (--all inclui as resolvidas)
arca approve 3
arca reject 4
arca reject 5 -m "ainda vou usar essa tarefa"   # motivo opcional
```

O motivo da rejeição é opcional. Ele sincroniza com os outros aparelhos e volta para o agente em
`list_suggestions` (campo `rejection_reason`), para ele não repetir a mesma proposta. No desktop e no
celular, "Rejeitar" abre o campo do motivo antes de confirmar.

O `list` avisa quando há sugestões pendentes, e o `board` as mostra no fim. Nos apps, o painel de
sugestões segue o filtro de projeto do quadro: com um projeto escolhido, aparecem só as sugestões
das tarefas dele.

## Sincronização na rede de casa

O PC roda o servidor, e os outros aparelhos (o app do celular, ou outro PC com a CLI) sincronizam
com ele. Cada aparelho tem uma cópia completa e funciona offline. Na sincronização, a edição mais
recente de cada item vence, e as exclusões também são propagadas. Detalhes em [`spec-apps.md`](spec-apps.md).

```sh
arca serve                        # no PC: mostra o QR code e o código de pareamento (porta 7377)
arca sync pair '<código>'         # no outro aparelho; também aceita @arquivo
arca sync now                     # envia e recebe
arca sync peers
arca sync unpair DESKTOP-XYZ
arca sync rotate-token            # no PC: invalida todos os pareamentos
```

Cada aparelho se apresenta pelo nome (o app do celular usa o modelo, ex.: "Pixel 8"), e o app
desktop mostra quem sincronizou e quando.

O tráfego é HTTP sem criptografia, protegido por um token. Isso basta na rede de casa, mas não
exponha a porta na internet. No primeiro `arca serve`, o Windows pede para liberar o firewall
(redes privadas).

### Avisos no celular

Em **Mais › Avisos**, o app do Android passa a notificar quando um agente começa a esperar você ou
pede uma decisão, mesmo com o app fechado.

- O Android sincroniza a cada 15 minutos ou mais, só no Wi-Fi. Fora de casa ou com o PC desligado,
  nada acontece, e o aviso chega quando o celular voltar a alcançar o PC.
- Cada espera avisa uma vez, e o aviso some quando ela se resolve. O que já estava pendente ao ligar a
  opção não avisa. Com o app na tela, também não.
- O aviso mostra só o agente e o projeto, porque pode aparecer com a tela bloqueada.

## Apps e releases

- **Desktop (Tauri):** [`apps/desktop`](apps/desktop). **Celular (Flutter):** [`apps/mobile`](apps/mobile).
- Os instaladores saem no [GitHub Releases](https://github.com/mastrien/arca4agents/releases). Depois
  da primeira instalação, os dois apps avisam quando há versão nova e se atualizam por conta própria;
  no Android, o sistema pede uma confirmação.

Para publicar uma versão:

1. Atualize o [`CHANGELOG.md`](CHANGELOG.md) (ele alimenta a tela de novidades dos apps e o texto do release no GitHub).
2. Rode:

```sh
python scripts/version.py 0.5.0     # acerta Cargo, Tauri, package.json e pubspec
git commit -am "v0.5.0" && git tag v0.5.0 && git push && git push --tags
```

O workflow `release.yml` gera o instalador Windows assinado (com o `latest.json` do updater), a
CLI e o APK assinado, e só publica o release quando todos os arquivos subiram. Ele precisa destes
secrets do repositório: `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`,
`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`. As chaves ficam fora do
repositório e **precisam de backup**: sem elas, os apps instalados deixam de aceitar atualizações.

## Desenvolvimento

```
crates/arca-core   núcleo (banco, migrations, rollover, política, sugestões, sync); não imprime nada
crates/arca-cli    binário `arca` (CLI, MCP, hooks)
site/              landing page (HTML, CSS e JS sem build), publicada no GitHub Pages
```

A landing page é estática: abra `site/index.html` no navegador para ver. O workflow `pages.yml`
publica a pasta a cada push em `main` que mexa nela (em Settings › Pages, a fonte precisa ser
"GitHub Actions"). A imagem de prévia de link `site/og.png` sai de `scripts/og/og.html`; para
gerá-la de novo, rode `bash scripts/og/render.sh` (usa o Chrome ou o Edge em modo headless).
As novidades e a versão no topo da página são escritas à mão: atualize-as junto com cada release.

```sh
cargo test
cargo clippy --all-targets
```

**Migrations só acrescentam:** tabela, coluna com default ou que aceita NULL, índice. Nunca
renomeiam nem apagam o que existe. A partir da 0.8.0, uma versão anterior abre um banco migrado
por uma mais nova em vez de recusar. Isso importa porque a CLI dos hooks (`cargo install`), o app
desktop e o celular não se atualizam ao mesmo tempo. Para testar o app em modo dev com migration
nova, use `ARCA_DB` com um banco separado.
