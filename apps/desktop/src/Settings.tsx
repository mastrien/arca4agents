// Configurações do desktop. Só entram opções que já existem; cada uma continua valendo onde já valia.
import { useEffect, useState } from "react";
import { api, Board, SyncStatus, TaskSort, ThemeMode } from "./api";
import { Run } from "./app/actions";

const THEMES: [ThemeMode, string][] = [
  ["light", "Claro"],
  ["dark", "Escuro"],
  ["system", "Sistema"],
];

const SORTS: [TaskSort, string][] = [
  ["oldest", "Mais antigas"],
  ["newest", "Mais novas"],
  ["due", "Prazo"],
];

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="settings-section" aria-label={title}>
      <h2>{title}</h2>
      <div className="settings-card">{children}</div>
    </section>
  );
}

function Text({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <span className="toggle-text">
      <strong>{title}</strong>
      <span className="muted">{children}</span>
    </span>
  );
}

/** Interruptor (a não ser com `always`) mais número. O número só é gravado ao sair do campo ou com Enter, e fora da faixa volta ao que era. */
function NumberSetting({
  title,
  children,
  value,
  max,
  initial,
  unit,
  always = false,
  onChange,
}: {
  title: string;
  children: React.ReactNode;
  value: number | null;
  max: number;
  initial: number;
  unit: string;
  always?: boolean;
  onChange: (value: number | null) => void;
}) {
  const [draft, setDraft] = useState(String(value ?? initial));
  useEffect(() => {
    if (value !== null) setDraft(String(value));
  }, [value]);

  function commit() {
    const next = Number(draft);
    if (!Number.isInteger(next) || next < 1 || next > max) setDraft(String(value ?? initial));
    else if (next !== value) onChange(next);
  }

  return (
    <div className="settings-row">
      <Text title={title}>{children}</Text>
      {value !== null && (
        <label className="settings-number">
          <input
            type="number"
            min={1}
            max={max}
            value={draft}
            aria-label={`${title}, em ${unit}`}
            onChange={(e) => setDraft(e.target.value)}
            onBlur={commit}
            onKeyDown={(e) => e.key === "Enter" && commit()}
          />
          {unit}
        </label>
      )}
      {!always && (
        <input type="checkbox" className="switch" aria-label={title} checked={value !== null} onChange={(e) => onChange(e.target.checked ? initial : null)} />
      )}
    </div>
  );
}

/** Ao ligar, mostra quantas tarefas já passaram do prazo. */
function AutoReturn({ enabled, onChange }: { enabled: boolean; onChange: (enabled: boolean) => Promise<string | null> }) {
  const [notice, setNotice] = useState<string | null>(null);
  return (
    <label className="settings-row">
      <Text title="Devolver sozinha à estante">
        Na virada do dia, a tarefa que passou do tempo de vida volta à estante. Desligado, ela só ganha a marca vermelha.
        {enabled && notice && <strong className="settings-notice"> {notice}</strong>}
      </Text>
      <input type="checkbox" className="switch" checked={enabled} onChange={async (e) => setNotice(await onChange(e.target.checked))} />
    </label>
  );
}

function syncDevice(sync: SyncStatus): { title: string; detail: string } {
  if (sync.error) return { title: "A sincronização parou", detail: sync.error };
  const last = sync.clients[0];
  if (last) return { title: last.name, detail: `Última sincronização ${last.last_seen_label}.` };
  return { title: "Celular", detail: sync.running ? "Nenhum sincronizou desde que o app abriu." : "Ligue a sincronização para parear." };
}

/** `onCartLimit` vem de fora porque mudar o limite também tira o aviso do quadro. */
function TaskSettings({ board, run, onCartLimit }: { board: Board; run: Run; onCartLimit: (limit: number | null) => void }) {
  async function setCartAutoReturn(enabled: boolean): Promise<string | null> {
    let notice: string | null = null;
    await run(async () => {
      notice = await api.setCartAutoReturn(enabled);
    });
    return notice;
  }

  return (
  <Section title="Tarefas">
    <div className="settings-row">
      <Text title="Ordem da estante e do carrinho">O que vem primeiro. As diárias ficam sempre no topo. Vale para este PC e para a CLI.</Text>
      <div className="segmented" role="group" aria-label="Ordem da estante e do carrinho">
        {SORTS.map(([value, label]) => (
          <button key={value} type="button" className={board.task_sort === value ? "active" : ""} aria-pressed={board.task_sort === value} onClick={() => run(() => api.setTaskSort(value))}>
            {label}
          </button>
        ))}
      </div>
    </div>
    <NumberSetting title="Limite do carrinho" value={board.cart_limit} max={99} initial={7} unit="tarefas" onChange={onCartLimit}>
      Acima dele, a contagem fica vermelha e o app sugere devolver a tarefa mais antiga à estante. Conta só as suas tarefas, sem diárias nem periódicas. Vale também no celular.
    </NumberSetting>
    <NumberSetting title="Tempo de vida no carrinho" value={board.cart_lifetime} max={365} initial={7} unit="dias" onChange={(days) => run(() => api.setCartLifetime(days))}>
      Depois desse prazo no carrinho, a tarefa ganha uma marca vermelha. Diárias e periódicas nunca vencem. Vale também no celular.
    </NumberSetting>
    {board.cart_lifetime !== null && <AutoReturn enabled={board.cart_auto_return} onChange={setCartAutoReturn} />}
    <NumberSetting title="Revisão da estante" value={board.review_weeks} max={52} initial={4} unit="semanas" always onChange={(weeks) => weeks !== null && run(() => api.setReviewWeeks(weeks))}>
      Tarefas da estante sem mudança por esse tempo entram na revisão, que o quadro sugere no máximo uma vez por semana. Vale também no celular.
    </NumberSetting>
  </Section>
  );
}

interface SettingsProps {
  sync: SyncStatus | null;
  board: Board;
  themeMode: ThemeMode;
  version: string | undefined;
  run: Run;
  onBack: () => void;
  onOpenSync: () => void;
  onThemeMode: (mode: ThemeMode) => void;
  onCartLimit: (limit: number | null) => void;
  onOpenChangelog: () => void;
}

export default function Settings({ sync, board, themeMode, version, run, onBack, onOpenSync, onThemeMode, onCartLimit, onOpenChangelog }: SettingsProps) {
  const device = sync && syncDevice(sync);
  return (
    <div className="settings-page">
      <div className="stats-head">
        <button type="button" className="btn-ghost" onClick={onBack}>
          ← Quadro
        </button>
        <h1>Configurações</h1>
      </div>

      {sync && device && (
        <Section title="Sincronização">
          <label className="settings-row">
            <Text title="Este PC recebe sincronizações">O celular sincroniza ao abrir e a cada minuto, só na rede de casa.</Text>
            <input type="checkbox" className="switch" checked={sync.running} onChange={(e) => run(() => api.setSyncEnabled(e.target.checked))} />
          </label>
          <div className="settings-row">
            <Text title={device.title}>{device.detail}</Text>
            <button type="button" onClick={onOpenSync}>
              Parear e ver detalhes
            </button>
          </div>
        </Section>
      )}

      <TaskSettings board={board} run={run} onCartLimit={onCartLimit} />

      <Section title="Aparência">
        <div className="settings-row">
          <Text title="Tema">Sistema acompanha o tema do computador.</Text>
          <div className="segmented" role="group" aria-label="Tema">
            {THEMES.map(([value, label]) => (
              <button key={value} type="button" className={themeMode === value ? "active" : ""} aria-pressed={themeMode === value} onClick={() => onThemeMode(value)}>
                {label}
              </button>
            ))}
          </div>
        </div>
      </Section>

      <Section title="Agentes e privacidade">
        <label className="settings-row">
          <Text title="Privado por padrão">Oculta tarefas e decisões sem projeto do MCP e cria novos projetos como privados.</Text>
          <input type="checkbox" className="switch" checked={board.private_default} onChange={(e) => run(() => api.setPrivateDefault(e.target.checked))} />
        </label>
      </Section>

      <Section title="Sobre">
        <div className="settings-row">
          <Text title={version ? `Arca4agents ${version}` : "Arca4agents"}>Procura versão nova ao abrir e a cada 6 horas.</Text>
          <button type="button" onClick={onOpenChangelog}>
            Ver novidades
          </button>
        </div>
      </Section>
    </div>
  );
}
