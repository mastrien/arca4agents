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

const DEFAULT_CART_LIMIT = 7;

/** Interruptor mais número. O número só é gravado ao sair do campo ou com Enter, e fora da faixa volta ao que era. */
function CartLimit({ limit, onChange }: { limit: number | null; onChange: (limit: number | null) => void }) {
  const [draft, setDraft] = useState(String(limit ?? DEFAULT_CART_LIMIT));
  useEffect(() => {
    if (limit !== null) setDraft(String(limit));
  }, [limit]);

  function commit() {
    const value = Number(draft);
    if (!Number.isInteger(value) || value < 1 || value > 99) setDraft(String(limit ?? DEFAULT_CART_LIMIT));
    else if (value !== limit) onChange(value);
  }

  return (
    <div className="settings-row">
      <Text title="Limite do carrinho">
        Acima dele, a contagem fica vermelha e o app sugere devolver a tarefa mais antiga à estante. Conta só as suas tarefas, sem diárias nem periódicas. Vale também no celular.
      </Text>
      {limit !== null && (
        <input
          type="number"
          className="settings-number"
          min={1}
          max={99}
          value={draft}
          aria-label="Número de tarefas no limite do carrinho"
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => e.key === "Enter" && commit()}
        />
      )}
      <input type="checkbox" className="switch" aria-label="Limite do carrinho" checked={limit !== null} onChange={(e) => onChange(e.target.checked ? DEFAULT_CART_LIMIT : null)} />
    </div>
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
        <CartLimit limit={cartLimit} onChange={onCartLimit} />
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
