// Tipos e chamadas do backend (src-tauri/src/commands/ → arca_core::api).
import { invoke } from "@tauri-apps/api/core";

export type Status = "SHELF" | "CART" | "DONE";
export type Policy = "NONE" | "OWN" | "ALL";
export type Authors = "user" | "all" | "agents";
export type ThemeMode = "system" | "light" | "dark";

/** Ordem da estante e do carrinho: criação (antigas ou novas primeiro) ou prazo. */
export type TaskSort = "oldest" | "newest" | "due";

export interface TaskView {
  id: number;
  title: string;
  status: Status;
  daily: boolean;
  due_date: string | null;
  due_label: string | null;
  due_state: "overdue" | "today" | "upcoming" | null;
  project: string | null;
  created_by: string;
  agent: string | null;
  working_agents: string[];
  done_time: string | null;
  streak: number;
  repeat_every_days: number | null;
  repeat_anchor: string | null;
  repeat_label: string | null;
  /** "há 10 dias"; nulo nas concluídas, diárias e periódicas. */
  age_label: string | null;
  /** Data exata da criação ("22/12/2026 14:30"). */
  created_label: string | null;
  /** Posição no carrinho do `arca list`; nula fora do filtro "Minhas". */
  position: number | null;
  /** "há 6 dias no carrinho", só nas que passaram do tempo de vida. */
  expired_label: string | null;
  next_repeat_date: string | null;
  notes: string | null;
  /** Tarefas que bloqueiam esta, inclusive as já concluídas. */
  blockers: Blocker[];
  /** "bloqueada por #12", só nas não concluídas com algum bloqueio aberto. */
  blocked_label: string | null;
}

export interface Blocker {
  id: number;
  title: string;
  done: boolean;
}

/** Uma tarefa que pode bloquear outra. */
export interface BlockerOption {
  id: number;
  title: string;
  project: string | null;
}

export interface SessionView {
  session_id: string;
  agent: string;
  project: string | null;
  cwd: string;
  activity: "working" | "possibly_stopped" | "waiting" | "ended";
  activity_label: string;
  last_seen_label: string;
  task_id: number | null;
  task_title: string | null;
  // Dica de onde a sessão veio, só quando ela não tem projeto.
  origin: string | null;
  // Link da sessão no controle remoto nativo do agente (Remote Control do Claude Code).
  remote_url: string | null;
  // Verdadeiro se a sessão teve sinal há menos de 7 dias (visível por padrão em "Agentes").
  is_recent: boolean;
}

export interface SuggestionView {
  id: number;
  task_id: number;
  task_title: string;
  agent: string;
  summary: string;
  reason: string | null;
  created_label: string;
  /** Notas propostas, inteiras. */
  notes: string | null;
  /** Aprovar leva a tarefa ao carrinho. */
  enters_cart: boolean;
}

export interface ProjectView {
  id: number;
  name: string;
  policy: Policy;
  active_window: number | null;
  folders: string[];
  shelf: number;
  cart: number;
  done: number;
  /** Silenciado: fora dos seletores e filtros, mas segue no histórico e nas estatísticas. */
  muted: boolean;
  /** Privado: completamente invisível e inacessível via MCP. */
  private: boolean;
}

/** Projetos que aparecem para escolher: os não silenciados, mais `keep` (o já escolhido). */
export function selectableProjects(projects: ProjectView[], keep?: string | null): ProjectView[] {
  return projects.filter((p) => !p.muted || (!!keep && p.name === keep));
}

export type UpcomingKind = "event" | "task" | "birthday";

export interface UpcomingItemView {
  id: number;
  kind: UpcomingKind;
  title: string;
  date: string;
  date_label: string;
  days_until: number;
  due_label: string;
  due_state: "overdue" | "today" | "upcoming";
  project: string | null;
  group: string | null;
  note: string | null;
  task_status: string | null;
  turning_age: number | null;
}

export interface BirthdayView {
  id: number;
  name: string;
  group: string;
  month: number;
  day: number;
  year: number | null;
  note: string | null;
  date_label: string;
  next_date: string;
  days_until: number;
  due_label: string;
  due_state: "overdue" | "today" | "upcoming";
  turning_age: number | null;
}

export interface DatesOverview {
  today: string;
  upcoming: UpcomingItemView[];
  birthdays: BirthdayView[];
}

export interface BirthdayInput {
  name: string;
  group?: string;
  month: number;
  day: number;
  year?: number;
  note?: string;
}

export interface BirthdayChanges {
  name?: string;
  group?: string;
  month?: number;
  day?: number;
  year?: number;
  note?: string;
}

export interface TrackedDateInput {
  title: string;
  date: string;
  project?: string;
  note?: string;
}

export interface TrackedDateChanges {
  title?: string;
  date?: string;
  project?: string;
  note?: string;
}

export type DecisionKind = "ALTERNATIVES" | "APPROVAL";
export type DecisionState = "PENDING" | "DECIDED" | "CANCELLED";

export interface DecisionOption {
  id: string;
  label: string;
  description?: string | null;
  recommended: boolean;
}

export interface DecisionSummaryView {
  id: number;
  title: string;
  kind: DecisionKind;
  allow_multiple: boolean;
  state: DecisionState;
  project: string | null;
  task_id: number | null;
  task_title: string | null;
  agent: string | null;
  created_by: string;
  created_label: string;
  decided_label: string | null;
  attachment_count: number;
  has_mermaid: boolean;
  has_image: boolean;
  approved: boolean | null;
  selected_count: number;
  has_notes: boolean;
}

export interface DecisionAttachmentView {
  id: number;
  kind: "MERMAID" | "IMAGE";
  label: string | null;
  mime_type: string | null;
  content_text: string | null;
  data_base64: string | null;
}

export interface DecisionView {
  id: number;
  title: string;
  context: string | null;
  kind: DecisionKind;
  allow_multiple: boolean;
  options: DecisionOption[];
  state: DecisionState;
  selected_options: string[];
  approved: boolean | null;
  notes: string | null;
  project: string | null;
  task_id: number | null;
  task_title: string | null;
  agent: string | null;
  created_by: string;
  created_label: string;
  decided_label: string | null;
  attachments: DecisionAttachmentView[];
}

export interface DecisionResolutionInput {
  selected_options: string[];
  approved?: boolean | null;
  notes?: string | null;
}

/** Carrinho acima do limite, com a tarefa sugerida para voltar à estante. */
export interface CartOverflow {
  message: string;
  task_id: number;
  task_title: string;
}

export interface Board {
  today: string;
  shelf: TaskView[];
  cart: TaskView[];
  done: TaskView[];
  sessions: SessionView[];
  suggestions: SuggestionView[];
  pending_decisions: DecisionSummaryView[];
  projects: ProjectView[];
  upcoming_soon: UpcomingItemView[];
  window_minutes: number;
  private_default: boolean;
  task_sort: TaskSort;
  /** Tarefas do usuário no carrinho inteiro, sem diárias nem periódicas; não segue o filtro. */
  cart_count: number;
  cart_limit: number | null;
  /** Dias que uma tarefa pode ficar no carrinho. */
  cart_lifetime: number | null;
  cart_auto_return: boolean;
  /** Tarefas do aviso de revisão da estante; zero esconde o aviso. */
  review_count: number;
  review_weeks: number;
}

export interface ReviewItem {
  task: TaskView;
  /** "sem mudança há 6 semanas". */
  idle_label: string;
}

export interface HistoryView {
  id: number;
  title: string;
  daily: boolean;
  date: string;
  due_date: string | null;
  project: string | null;
  agent: string | null;
  repeat_every_days: number | null;
  notes: string | null;
}

export interface ChangelogItem {
  lead: string | null;
  text: string;
}

export interface ReleaseEntry {
  version: string;
  label: string;
  date: string | null;
  unreleased: boolean;
  items: ChangelogItem[];
}

export interface ChangelogView {
  current_version: string;
  seen_version: string | null;
  has_unread: boolean;
  releases: ReleaseEntry[];
}

// Tamanho da estante e do carrinho no fim de um dia; um dia ausente repete o anterior.
export interface StatusSnapshot {
  date: string;
  shelf: number;
  cart: number;
}

// Tempo dos agentes num projeto, por semana ou no total. Os rótulos já vêm prontos do núcleo.
export interface AgentTimeCell {
  worked_hours: number;
  waited_hours: number;
  worked_label: string;
  waited_label: string;
  median_wait_label: string | null;
  decisions: number;
}

export interface AgentTimeSeries {
  label: string;
  weeks: AgentTimeCell[];
  total: AgentTimeCell;
}

export interface AgentTime {
  since: string | null; // primeiro dia com registro
  weeks: string[]; // segundas-feiras, da mais antiga para a atual
  all: AgentTimeSeries;
  projects: AgentTimeSeries[];
}

// Uma leitura de cota de um agente (Claude Code pela statusline, Codex pelo app-server).
// Horários locais no formato AAAA-MM-DD HH:MM:SS.
export interface UsageSample {
  agent: string;
  window_key: string;
  used_percent: number;
  window_minutes: number | null;
  resets_at: string | null;
  sampled_at: string;
}

export interface SyncStatus {
  running: boolean;
  port: number;
  name: string;
  device: string;
  urls: string[];
  log: string[];
  clients: { name: string; last_seen_label: string }[];
  error: string | null;
}

export interface TaskInput {
  title: string;
  due?: string;
  project?: string;
  daily?: boolean;
  status?: Status;
  repeat_every_days?: number;
  repeat_anchor?: string;
  notes?: string;
}

export interface TaskChanges {
  title?: string;
  due?: string;
  project?: string;
  daily?: boolean;
  repeat_every_days?: number;
  repeat_anchor?: string;
  /** `""` apaga as notas. */
  notes?: string;
  add_blockers?: number[];
  remove_blockers?: number[];
}

export interface ProjectChanges {
  name?: string;
  policy?: Policy;
  active_window?: number;
  muted?: boolean;
  private?: boolean;
}

export const api = {
  board: (filter: { project?: string; authors?: Authors }) => invoke<Board>("board", { filter }),
  addTask: (input: TaskInput) => invoke<number>("add_task", { input }),
  editTask: (id: number, changes: TaskChanges) => invoke<void>("edit_task", { id, changes }),
  moveTask: (id: number, status: Status) => invoke<void>("move_task", { id, status }),
  deleteTask: (id: number) => invoke<void>("delete_task", { id }),
  approve: (id: number) => invoke<void>("approve_suggestion", { id }),
  /** `reason`: motivo opcional, que o agente lê em `list_suggestions`. */
  reject: (id: number, reason?: string) => invoke<void>("reject_suggestion", { id, reason: reason?.trim() || null }),
  decisions: (project?: string, includeAll = false) =>
    invoke<DecisionSummaryView[]>("decisions", { project: project ?? null, includeAll }),
  decision: (id: number) => invoke<DecisionView>("decision", { id }),
  resolveDecision: (id: number, input: DecisionResolutionInput) => invoke<DecisionView>("resolve_decision", { id, input }),
  reopenDecision: (id: number) => invoke<DecisionView>("reopen_decision", { id }),
  deleteDecision: (id: number) => invoke<void>("delete_decision", { id }),
  history: () => invoke<HistoryView[]>("history"),
  changelog: () => invoke<ChangelogView>("changelog"),
  markChangelogSeen: (version?: string) => invoke<string>("mark_changelog_seen", { version: version ?? null }),
  themeMode: () => invoke<ThemeMode>("theme_mode"),
  setThemeMode: (mode: ThemeMode) => invoke<ThemeMode>("set_theme_mode", { mode }),
  setCartLimit: (limit: number | null) => invoke<void>("set_cart_limit", { limit }),
  setCartLifetime: (days: number | null) => invoke<void>("set_cart_lifetime", { days }),
  /** Ao ligar, devolve o aviso de quantas tarefas já passaram do prazo. */
  setCartAutoReturn: (enabled: boolean) => invoke<string | null>("set_cart_auto_return", { enabled }),
  setReviewWeeks: (weeks: number) => invoke<void>("set_review_weeks", { weeks }),
  /** Começa a revisão da estante e esconde o aviso por uma semana. */
  blockerOptions: (id: number) => invoke<BlockerOption[]>("blocker_options", { id }),
  startReview: () => invoke<ReviewItem[]>("start_review"),
  keepOnShelf: (id: number) => invoke<void>("keep_on_shelf", { id }),
  keepTask: (id: number) => invoke<void>("keep_task", { id }),
  cartOverflow: (id: number) => invoke<CartOverflow | null>("cart_overflow", { id }),
  setTaskSort: (sort: TaskSort) => invoke<TaskSort>("set_task_sort", { sort }),
  statusSnapshots: () => invoke<StatusSnapshot[]>("status_snapshots"),
  agentTime: () => invoke<AgentTime>("agent_time"),
  usageSamples: (days: number) => invoke<UsageSample[]>("usage_samples", { days }),
  refreshCodexUsage: () => invoke<void>("refresh_codex_usage"),
  refreshAntigravityUsage: () => invoke<void>("refresh_antigravity_usage"),
  usageHidden: () => invoke<string[]>("usage_hidden"),
  setUsageHidden: (keys: string[]) => invoke<string[]>("set_usage_hidden", { keys }),
  addProject: (name: string, policy: Policy, isPrivate?: boolean) =>
    invoke<number>("add_project", { name, policy, private: isPrivate ?? null }),
  editProject: (id: number, changes: ProjectChanges) => invoke<void>("edit_project", { id, changes }),
  deleteProject: (id: number) => invoke<void>("delete_project", { id }),
  privateDefault: () => invoke<boolean>("private_default"),
  setPrivateDefault: (enabled: boolean) => invoke<boolean>("set_private_default", { enabled }),
  linkFolder: (id: number, folder: string) => invoke<void>("link_folder", { id, folder }),
  unlinkFolder: (folder: string) => invoke<void>("unlink_folder", { folder }),
  syncStatus: () => invoke<SyncStatus>("sync_status"),
  setSyncEnabled: (enabled: boolean) => invoke<void>("set_sync_enabled", { enabled }),
  pairing: () => invoke<{ svg: string; code: string }>("pairing"),
  rotateToken: () => invoke<void>("rotate_token"),
  datesOverview: (maxDays?: number) => invoke<DatesOverview>("dates_overview", { maxDays }),
  addBirthday: (input: BirthdayInput) => invoke<number>("add_birthday", { input }),
  editBirthday: (id: number, changes: BirthdayChanges) => invoke<void>("edit_birthday", { id, changes }),
  deleteBirthday: (id: number) => invoke<void>("delete_birthday", { id }),
  addTrackedDate: (input: TrackedDateInput) => invoke<number>("add_tracked_date", { input }),
  editTrackedDate: (id: number, changes: TrackedDateChanges) => invoke<void>("edit_tracked_date", { id, changes }),
  deleteTrackedDate: (id: number) => invoke<void>("delete_tracked_date", { id }),
};

// Cor estável por projeto, derivada do nome (o app do celular usa a mesma conta).
export const PROJECT_COLORS = ["#3B6FD8", "#C2691B", "#7A4FC4", "#1F8A63", "#C23B6B", "#2A8C9C", "#8C6A1F", "#5A615C"];

export function projectColor(name: string): string {
  let hash = 0;
  for (let i = 0; i < name.length; i++) hash = (hash * 31 + name.charCodeAt(i)) & 0x7fffffff;
  return PROJECT_COLORS[hash % PROJECT_COLORS.length];
}
