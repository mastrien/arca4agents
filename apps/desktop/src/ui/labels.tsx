import { projectColor } from "../api";
import { Icon } from "./icons";

export function ProjectDot({ name }: { name: string }) {
  return <span className="project-dot" style={{ background: projectColor(name) }} />;
}

export function ProjectTag({ name }: { name: string }) {
  return (
    <span className="meta-project">
      <ProjectDot name={name} />
      {name}
    </span>
  );
}

// Tag com o tom do projeto, usada no histórico.
export function ProjectPill({ name }: { name: string }) {
  return (
    <span className="project-pill" style={{ "--project": projectColor(name) } as React.CSSProperties}>
      <ProjectDot name={name} />
      {name}
    </span>
  );
}

export function AgentChip({ agent }: { agent: string }) {
  return (
    <span className="agent-chip" title={`Criada por ${agent}`}>
      <Icon name="bot" size={11} />
      {agent}
    </span>
  );
}
