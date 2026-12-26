import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { api, Policy, ProjectView } from "../api";
import { Run } from "../app/actions";
import { Dialog } from "../ui/Dialog";
import { Icon } from "../ui/icons";
import { ProjectDot } from "../ui/labels";

const POLICY_LABEL: Record<Policy, string> = {
  NONE: "NONE: agentes só leem",
  OWN: "OWN: agentes só mexem no que criaram",
  ALL: "ALL: agentes gerenciam tudo",
};

export function Projects({
  projects,
  privateDefault,
  onClose,
  run,
}: {
  projects: ProjectView[];
  privateDefault: boolean;
  onClose: () => void;
  run: Run;
}) {
  const [name, setName] = useState("");
  const [policy, setPolicy] = useState<Policy>("OWN");
  const [isPrivate, setIsPrivate] = useState(privateDefault);

  useEffect(() => {
    setIsPrivate(privateDefault);
  }, [privateDefault]);

  async function chooseFolder(project: ProjectView) {
    const folder = await openDialog({ directory: true, title: `Vincular pasta a ${project.name}` });
    if (typeof folder === "string") await run(() => api.linkFolder(project.id, folder));
  }

  return (
    <Dialog title="Projetos" onClose={onClose} wide>
      <label className="toggle-row">
        <span className="toggle-text">
          <strong>Privado por padrão</strong>
          <span className="muted">Oculta tarefas e decisões sem projeto do MCP e cria novos projetos como privados.</span>
        </span>
        <input
          type="checkbox"
          className="switch"
          checked={privateDefault}
          onChange={(e) => run(() => api.setPrivateDefault(e.target.checked))}
        />
      </label>

      <form
        className="row"
        onSubmit={async (e) => {
          e.preventDefault();
          if (!name.trim()) return;
          await run(() => api.addProject(name, policy, isPrivate));
          setName("");
          setIsPrivate(privateDefault);
        }}
      >
        <input id="novo-projeto-nome" className="grow" placeholder="Novo projeto" value={name} onChange={(e) => setName(e.target.value)} aria-label="Nome do novo projeto" />
        <select value={policy} onChange={(e) => setPolicy(e.target.value as Policy)} aria-label="Política de agentes">
          {(Object.keys(POLICY_LABEL) as Policy[]).map((p) => (
            <option key={p} value={p}>
              {POLICY_LABEL[p]}
            </option>
          ))}
        </select>
        <label className="project-private-check" title="Invisível e inacessível via MCP">
          <input type="checkbox" checked={isPrivate} onChange={(e) => setIsPrivate(e.target.checked)} />
          Privado
        </label>
        <button type="submit" className="primary">
          Criar
        </button>
      </form>

      {projects.length === 0 && <p className="muted">Nenhum projeto ainda.</p>}
      {projects.filter((p) => !p.muted).map((p) => (
        <ProjectRow key={p.id} project={p} run={run} onChooseFolder={() => chooseFolder(p)} />
      ))}
      {projects.some((p) => p.muted) && (
        <>
          <h3 className="projects-muted-title">
            Silenciados <span className="muted small">· fora dos seletores, mas no histórico e nas estatísticas</span>
          </h3>
          {projects.filter((p) => p.muted).map((p) => (
            <ProjectRow key={p.id} project={p} run={run} onChooseFolder={() => chooseFolder(p)} />
          ))}
        </>
      )}
    </Dialog>
  );
}

function ProjectRow({ project, run, onChooseFolder }: { project: ProjectView; run: Run; onChooseFolder: () => void }) {
  const [name, setName] = useState(project.name);
  const [windowMinutes, setWindowMinutes] = useState(project.active_window ? String(project.active_window) : "");
  const [confirmDelete, setConfirmDelete] = useState(false);

  return (
    <div className={project.muted ? "project is-muted" : "project"}>
      <div className="row">
        <ProjectDot name={project.name} />
        <input className="grow" value={name} onChange={(e) => setName(e.target.value)} onBlur={() => name !== project.name && run(() => api.editProject(project.id, { name }))} aria-label="Nome do projeto" />
        <select value={project.policy} onChange={(e) => run(() => api.editProject(project.id, { policy: e.target.value as Policy }))} aria-label="Política de agentes">
          {(Object.keys(POLICY_LABEL) as Policy[]).map((p) => (
            <option key={p} value={p}>
              {POLICY_LABEL[p]}
            </option>
          ))}
        </select>
        <input
          className="minutes mono"
          placeholder="global"
          title='Minutos de "trabalhando" (vazio = janela global)'
          aria-label="Janela de atividade em minutos"
          value={windowMinutes}
          onChange={(e) => setWindowMinutes(e.target.value.replace(/\D/g, ""))}
          onBlur={() => run(() => api.editProject(project.id, { active_window: Number(windowMinutes || 0) }))}
        />
        <button
          className={project.private ? "btn-private is-private" : "btn-private"}
          aria-pressed={project.private}
          onClick={() => run(() => api.editProject(project.id, { private: !project.private }))}
          title={project.private ? "Projeto privado (invisível via MCP). Clique para tornar público." : "Visível via MCP. Clique para tornar privado."}
        >
          <Icon name={project.private ? "lock" : "unlock"} size={14} />
          {project.private ? "Privado" : "Público"}
        </button>
        <button
          onClick={() => run(() => api.editProject(project.id, { muted: !project.muted }))}
          title={project.muted ? "Volta a aparecer para escolher nas tarefas" : "Some dos seletores e filtros; continua no histórico e nas estatísticas"}
        >
          {project.muted ? "Reativar" : "Silenciar"}
        </button>
        {confirmDelete ? (
          <button className="danger" onClick={() => run(() => api.deleteProject(project.id))} onMouseLeave={() => setConfirmDelete(false)}>
            Apagar? (as tarefas ficam)
          </button>
        ) : (
          <button onClick={() => setConfirmDelete(true)}>Apagar</button>
        )}
      </div>
      <div className="muted small project-meta">
        <span>estante {project.shelf} · carrinho {project.cart} · feitas {project.done}</span>
        {project.private && <span className="project-private-badge">privado · invisível no MCP</span>}
      </div>
      <div className="folders">
        {project.folders.map((f) => (
          <span key={f} className="folder mono">
            {f}
            <button className="icon tiny" onClick={() => run(() => api.unlinkFolder(f))} aria-label={`Desvincular ${f}`}>
              <Icon name="close" size={12} />
            </button>
          </span>
        ))}
        <button className="small" onClick={onChooseFolder}>
          + pasta
        </button>
      </div>
    </div>
  );
}
