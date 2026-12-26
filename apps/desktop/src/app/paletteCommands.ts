// O que a paleta (Ctrl+K) oferece. Só monta a lista; quem executa é o `App`, pelas ações do contexto.
import { Authors, Board, selectableProjects, TaskView, ThemeMode } from "../api";
import { PaletteCommand } from "../CommandPalette";
import { DatesFocusRequest } from "../dates/Dates";
import { View } from "../header/Header";
import { focusElement } from "../lib/focusElement";
import { Modal } from "./actions";

export interface PaletteContext {
  board: Board | null;
  project: string;
  authors: Authors;
  themeMode: ThemeMode;
  pendingDecisions: number;
  unreadChangelog: boolean;
  /** Fecha a janela aberta e mostra a tela. */
  goTo: (view: View) => void;
  openModal: (modal: Modal) => void;
  openDates: (target: DatesFocusRequest["target"]) => void;
  openDecisions: () => void;
  openChangelog: () => Promise<void>;
  showAuthors: (authors: Authors) => void;
  showProject: (name: string) => void;
  changeThemeMode: (mode: ThemeMode) => Promise<void>;
}

export function buildPaletteCommands(ctx: PaletteContext): PaletteCommand[] {
  return [
    ...createCommands(ctx),
    ...navigationCommands(ctx),
    ...boardFilterCommands(ctx),
    ...themeCommands(ctx),
    ...projectCommands(ctx),
    ...taskCommands(ctx),
  ];
}

function createCommands(ctx: PaletteContext): PaletteCommand[] {
  return [
    {
      id: "focus:new-task",
      group: "Criar e focar",
      label: "Nova tarefa (focar no campo de tarefa)",
      hint: "Quadro",
      keywords: "adicionar criar tarefa carrinho estante input",
      icon: "plus",
      run: () => {
        ctx.goTo("board");
        focusElement("nova");
      },
    },
    {
      id: "focus:new-event",
      group: "Criar e focar",
      label: "Novo evento ou data (focar no formulário)",
      hint: "Datas",
      keywords: "adicionar criar data evento prazo calendario input",
      icon: "calendar",
      run: () => ctx.openDates("add-event"),
    },
    {
      id: "focus:new-birthday",
      group: "Criar e focar",
      label: "Novo aniversário (abrir formulário)",
      hint: "Aniversários",
      keywords: "adicionar criar aniversario festa pessoa natalicio input",
      icon: "party",
      run: () => ctx.openDates("add-birthday"),
    },
    {
      id: "focus:new-project",
      group: "Criar e focar",
      label: "Novo projeto (focar no campo de projeto)",
      hint: "Projetos",
      keywords: "adicionar criar projeto pasta",
      icon: "folder",
      run: () => {
        ctx.openModal({ kind: "projects" });
        focusElement("novo-projeto-nome");
      },
    },
  ];
}

function navigationCommands(ctx: PaletteContext): PaletteCommand[] {
  return [
    {
      id: "nav:board",
      group: "Ir para",
      label: "Ir para o Quadro",
      hint: "Estante e carrinho",
      keywords: "inicio home tarefas quadro",
      icon: "board",
      run: () => ctx.goTo("board"),
    },
    {
      id: "nav:dates-upcoming",
      group: "Ir para",
      label: "Ir para Próximas datas",
      hint: "Eventos, tarefas com prazo e aniversários",
      keywords: "agenda calendario datas eventos",
      icon: "calendar",
      run: () => ctx.openDates("upcoming"),
    },
    {
      id: "nav:dates-birthdays",
      group: "Ir para",
      label: "Ir para Aniversários",
      hint: "Lista de aniversários por mês e grupo",
      keywords: "aniversarios festas datas",
      icon: "party",
      run: () => ctx.openDates("birthdays"),
    },
    {
      id: "nav:decisions",
      group: "Ir para",
      label: "Ir para Decisões",
      hint: ctx.pendingDecisions
        ? `${ctx.pendingDecisions} pendente(s)`
        : "Pedidos de decisão dos agentes",
      keywords: "decisoes decisao aprovar rejeitar alternativas mermaid",
      icon: "decision",
      run: () => ctx.openDecisions(),
    },
    {
      id: "nav:stats",
      group: "Ir para",
      label: "Ir para Gráficos e estatísticas",
      hint: "Ritmo, projetos e sessões",
      keywords: "estatisticas graficos relatorio metricas",
      icon: "chart",
      run: () => ctx.goTo("stats"),
    },
    {
      id: "nav:projects",
      group: "Ir para",
      label: "Abrir Projetos",
      hint: "Gerenciar projetos, políticas e pastas",
      keywords: "projetos pastas politicas",
      icon: "folder",
      run: () => ctx.openModal({ kind: "projects" }),
    },
    {
      id: "nav:history",
      group: "Ir para",
      label: "Abrir Histórico",
      hint: "Tarefas concluídas",
      keywords: "historico feitas concluidas arquivo",
      icon: "history",
      run: () => ctx.openModal({ kind: "history" }),
    },
    {
      id: "nav:review",
      group: "Ir para",
      label: "Rever a estante",
      hint: "Tarefas sem mudança há semanas, uma por vez",
      keywords: "revisao rever estante paradas antigas",
      icon: "history",
      run: () => ctx.openModal({ kind: "review" }),
    },
    {
      id: "nav:sync",
      group: "Ir para",
      label: "Abrir Sincronização",
      hint: "Parear celular e QR code",
      keywords: "sincronizacao sync celular mobile qr wifi",
      icon: "sync",
      run: () => ctx.openModal({ kind: "sync" }),
    },
    {
      id: "nav:settings",
      group: "Ir para",
      label: "Abrir Configurações",
      hint: "Tema, sincronização e privacidade",
      keywords: "configuracoes ajustes preferencias opcoes tema sincronizacao privado",
      icon: "settings",
      run: () => ctx.goTo("settings"),
    },
    {
      id: "nav:changelog",
      group: "Ir para",
      label: "Abrir Novidades (patch notes)",
      hint: ctx.unreadChangelog ? "Novas notas" : "Histórico de versões",
      keywords: "novidades patch notes changelog versoes release atualizacoes mudancas",
      icon: "notes",
      run: () => void ctx.openChangelog(),
    },
  ];
}

function boardFilterCommands(ctx: PaletteContext): PaletteCommand[] {
  return [
    {
      id: "filter:author-user",
      group: "Filtrar quadro",
      label: "Ver tarefas: Você",
      hint: ctx.authors === "user" ? "Ativo" : "Apenas suas tarefas",
      keywords: "filtro autor voce minhas",
      icon: "filter",
      run: () => ctx.showAuthors("user"),
    },
    {
      id: "filter:author-all",
      group: "Filtrar quadro",
      label: "Ver tarefas: Tudo",
      hint: ctx.authors === "all" ? "Ativo" : "Suas tarefas e de agentes",
      keywords: "filtro autor tudo todos mais agentes",
      icon: "filter",
      run: () => ctx.showAuthors("all"),
    },
    {
      id: "filter:author-agents",
      group: "Filtrar quadro",
      label: "Ver tarefas: Agentes",
      hint: ctx.authors === "agents" ? "Ativo" : "Apenas tarefas de agentes",
      keywords: "filtro autor agentes ia so agentes",
      icon: "filter",
      run: () => ctx.showAuthors("agents"),
    },
    {
      id: "filter:project-all",
      group: "Filtrar quadro",
      label: "Filtrar projeto: Todos os projetos",
      hint: ctx.project === "" ? "Ativo" : "Limpar filtro de projeto",
      keywords: "filtro todos projetos limpar",
      icon: "filter",
      run: () => ctx.showProject(""),
    },
  ];
}

function themeCommands(ctx: PaletteContext): PaletteCommand[] {
  return [
    {
      id: "theme:light",
      group: "Aparência",
      label: "Tema: Claro",
      hint: ctx.themeMode === "light" ? "Ativo" : "Usar modo claro",
      keywords: "tema aparencia modo claro light branco",
      icon: "sun",
      run: () => void ctx.changeThemeMode("light"),
    },
    {
      id: "theme:dark",
      group: "Aparência",
      label: "Tema: Escuro",
      hint: ctx.themeMode === "dark" ? "Ativo" : "Usar modo escuro",
      keywords: "tema aparencia modo escuro dark noturno",
      icon: "moon",
      run: () => void ctx.changeThemeMode("dark"),
    },
    {
      id: "theme:system",
      group: "Aparência",
      label: "Tema: Sistema",
      hint: ctx.themeMode === "system" ? "Ativo" : "Seguir o tema do sistema",
      keywords: "tema aparencia sistema automatico system",
      icon: "monitor",
      run: () => void ctx.changeThemeMode("system"),
    },
  ];
}

function projectCommands(ctx: PaletteContext): PaletteCommand[] {
  return selectableProjects(ctx.board?.projects ?? []).map((p) => ({
    id: `project:${p.id}`,
    group: "Projetos",
    label: `Filtrar projeto: ${p.name}`,
    hint: `estante ${p.shelf} · carrinho ${p.cart}`,
    keywords: `projeto ${p.name}`,
    icon: "folder",
    run: () => ctx.showProject(p.name),
  }));
}

function taskCommands(ctx: PaletteContext): PaletteCommand[] {
  const activeTasks = new Map<number, TaskView>();
  for (const t of [...(ctx.board?.cart ?? []), ...(ctx.board?.shelf ?? [])]) {
    if (!activeTasks.has(t.id)) activeTasks.set(t.id, t);
  }
  return Array.from(activeTasks.values()).map((t) => ({
    id: `task:${t.id}`,
    group: "Tarefas ativas",
    label: `Editar #${t.id}: ${t.title}`,
    hint: `${t.project ?? "sem projeto"} · ${t.status === "CART" ? "carrinho" : "estante"}`,
    keywords: `tarefa ${t.id} ${t.title} ${t.project ?? ""}`,
    icon: "edit",
    run: () => ctx.openModal({ kind: "edit", task: t }),
  }));
}
