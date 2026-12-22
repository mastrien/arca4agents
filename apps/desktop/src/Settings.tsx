// Configurações do desktop. Só entram opções que já existem; cada uma continua valendo onde já valia.
import { useEffect, useState } from "react";
import { SyncStatus, TaskSort, ThemeMode } from "./api";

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

export default function Settings({
  sync,
  themeMode,
  privateDefault,
  taskSort,
  cartLimit,
  reviewWeeks,
  onReviewWeeks,
  cartLifetime,
  onCartLifetime,
  cartAutoReturn,
  onCartAutoReturn,
  version,
  onBack,
  onSyncEnabled,
  onOpenSync,
  onThemeMode,
  onPrivateDefault,
  onTaskSort,
  onCartLimit,
  onOpenChangelog,
}: {
  sync: SyncStatus | null;
  themeMode: ThemeMode;
  privateDefault: boolean;
  taskSort: TaskSort;
  cartLimit: number | null;
  reviewWeeks: number;
  onReviewWeeks: (weeks: number) => void;
  cartLifetime: number | null;
  onCartLifetime: (days: number | null) => void;
  cartAutoReturn: boolean;
  onCartAutoReturn: (enabled: boolean) => Promise<string | null>;
  version: string | undefined;
  onBack: () => void;
  onSyncEnabled: (enabled: boolean) => void;
  onOpenSync: () => void;
  onThemeMode: (mode: ThemeMode) => void;
  onPrivateDefault: (enabled: boolean) => void;
  onTaskSort: (sort: TaskSort) => void;
  onCartLimit: (limit: number | null) => void;
  onOpenChangelog: () => void;
}) {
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
            <input type="checkbox" className="switch" checked={sync.running} onChange={(e) => onSyncEnabled(e.target.checked)} />
          </label>
          <div className="settings-row">
            <Text title={device.title}>{device.detail}</Text>
            <button type="button" onClick={onOpenSync}>
              Parear e ver detalhes
            </button>
          </div>
        </Section>
      )}

      <Section title="Tarefas">
        <div className="settings-row">
          <Text title="Ordem da estante e do carrinho">O que vem primeiro. As diárias ficam sempre no topo. Vale para este PC e para a CLI.</Text>
          <div className="segmented" role="group" aria-label="Ordem da estante e do carrinho">
            {SORTS.map(([value, label]) => (
              <button key={value} type="button" className={taskSort === value ? "active" : ""} aria-pressed={taskSort === value} onClick={() => onTaskSort(value)}>
                {label}
              </button>
            ))}
          </div>
        </div>
        <NumberSetting title="Limite do carrinho" value={cartLimit} max={99} initial={7} unit="tarefas" onChange={onCartLimit}>
          Acima dele, a contagem fica vermelha e o app sugere devolver a tarefa mais antiga à estante. Conta só as suas tarefas, sem diárias nem periódicas. Vale também no celular.
        </NumberSetting>
        <NumberSetting title="Tempo de vida no carrinho" value={cartLifetime} max={365} initial={7} unit="dias" onChange={onCartLifetime}>
          Depois desse prazo no carrinho, a tarefa ganha uma marca vermelha. Diárias e periódicas nunca vencem. Vale também no celular.
        </NumberSetting>
        {cartLifetime !== null && <AutoReturn enabled={cartAutoReturn} onChange={onCartAutoReturn} />}
        <NumberSetting title="Revisão da estante" value={reviewWeeks} max={52} initial={4} unit="semanas" always onChange={(weeks) => weeks !== null && onReviewWeeks(weeks)}>
          Tarefas da estante sem mudança por esse tempo entram na revisão, que o quadro sugere no máximo uma vez por semana. Vale também no celular.
        </NumberSetting>
      </Section>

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
          <input type="checkbox" className="switch" checked={privateDefault} onChange={(e) => onPrivateDefault(e.target.checked)} />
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
