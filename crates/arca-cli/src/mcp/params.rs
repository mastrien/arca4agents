//! Parâmetros das ferramentas. Os comentários viram a descrição que o agente lê no esquema.

use rmcp::schemars;
use serde::Deserialize;

use arca_core::decisions::DecisionOption;

#[derive(Debug, Clone, Copy, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum StatusParam {
  Cart,
  Shelf,
  Done,
}

#[derive(Debug, Clone, Copy, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum PlaceParam {
  Cart,
  Shelf,
}

#[derive(Debug, Clone, Copy, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum StateParam {
  Working,
  Waiting,
  Ended,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ProjectForCwdParams {
  #[schemars(description = "Diretório de trabalho da sessão (caminho absoluto)")]
  pub cwd: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ListTasksParams {
  #[schemars(description = "Nome do projeto; omita para todos")]
  pub project: Option<String>,
  #[schemars(description = "Filtra por status")]
  pub status: Option<StatusParam>,
  #[schemars(description = "Incluir as tarefas criadas pelo usuário (padrão: true). false mostra só as de agentes")]
  pub include_user_tasks: Option<bool>,
  #[schemars(description = "true: só as que já podem ser feitas, ou seja, não concluídas e sem nenhuma tarefa aberta as bloqueando")]
  pub ready: Option<bool>,
  #[schemars(description = "Máximo de tarefas na resposta (padrão 200, máximo 1000)")]
  pub limit: Option<usize>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct AddTaskParams {
  pub title: String,
  #[schemars(description = "Nome do projeto (veja project_for_cwd); omita para tarefa sem projeto")]
  pub project: Option<String>,
  #[schemars(description = "Prazo de referência: AAAA-MM-DD, hoje, amanhã ou +Nd")]
  pub due: Option<String>,
  #[schemars(description = "SHELF (padrão: anotar para depois) ou CART")]
  pub status: Option<PlaceParam>,
  #[schemars(description = "Tarefa diária (volta a pendente a cada dia)")]
  pub daily: Option<bool>,
  #[schemars(description = "Repetir a cada N dias (2..=3650)")]
  pub repeat_every_days: Option<i64>,
  #[schemars(description = "Data inicial da repetição periódica (AAAA-MM-DD, hoje, amanhã, +Nd)")]
  pub repeat_anchor: Option<String>,
  #[schemars(description = "Notas: contexto da tarefa, até 4000 caracteres, com quebras de linha")]
  pub notes: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditTaskParams {
  pub id: i64,
  pub title: Option<String>,
  #[schemars(description = "Novo prazo (AAAA-MM-DD, hoje, amanhã, +Nd) ou \"none\" para remover")]
  pub due: Option<String>,
  pub daily: Option<bool>,
  #[schemars(description = "Novo projeto ou \"none\" para deixar sem projeto")]
  pub project: Option<String>,
  #[schemars(description = "Repetir a cada N dias (2..=3650) ou 0 para desativar")]
  pub repeat_every_days: Option<i64>,
  #[schemars(description = "Data inicial da repetição periódica (AAAA-MM-DD, hoje, amanhã, +Nd)")]
  pub repeat_anchor: Option<String>,
  #[schemars(description = "Novas notas (substituem as atuais; até 4000 caracteres, com quebras de linha) ou \"none\" para remover")]
  pub notes: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct MoveTaskParams {
  pub id: i64,
  #[schemars(description = "CART ou SHELF")]
  pub to: PlaceParam,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TaskIdParams {
  pub id: i64,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct LinkTasksParams {
  #[schemars(description = "Id da tarefa bloqueada")]
  pub id: i64,
  #[schemars(description = "Id da tarefa que precisa ser concluída antes")]
  pub blocked_by: i64,
}

#[derive(Debug, Clone, Copy, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum SuggestActionParam {
  Done,
  Move,
  Edit,
  Delete,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SuggestChangeParams {
  pub id: i64,
  #[schemars(description = "DONE (concluir), MOVE (mover, exige to), EDIT (editar campos) ou DELETE (apagar)")]
  pub action: SuggestActionParam,
  #[schemars(description = "Para MOVE: CART ou SHELF")]
  pub to: Option<PlaceParam>,
  #[schemars(description = "Para EDIT: novo título")]
  pub title: Option<String>,
  #[schemars(description = "Para EDIT: novo prazo (AAAA-MM-DD, hoje, amanhã, +Nd) ou \"none\" para remover")]
  pub due: Option<String>,
  #[schemars(description = "Para EDIT: tornar diária ou não")]
  pub daily: Option<bool>,
  #[schemars(description = "Para EDIT: novo projeto ou \"none\" para deixar sem projeto")]
  pub project: Option<String>,
  #[schemars(description = "Para EDIT: repetir a cada N dias (2..=3650) ou 0 para desativar")]
  pub repeat_every_days: Option<i64>,
  #[schemars(description = "Para EDIT: data inicial da repetição periódica (AAAA-MM-DD, hoje, amanhã, +Nd)")]
  pub repeat_anchor: Option<String>,
  #[schemars(description = "Para EDIT: novas notas (substituem as atuais; o usuário lê o texto inteiro) ou \"none\" para remover")]
  pub notes: Option<String>,
  #[schemars(description = "Por que você sugere isso (mostrado ao usuário)")]
  pub reason: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ListSuggestionsParams {
  #[schemars(description = "Só as pendentes (padrão: false, mostra também as aprovadas e rejeitadas)")]
  pub only_pending: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SetWorkingTaskParams {
  #[schemars(description = "Id da tarefa em que esta sessão está trabalhando; omita para limpar")]
  pub id: Option<i64>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ReportActivityParams {
  #[schemars(description = "WORKING enquanto trabalha, WAITING ao terminar e esperar o usuário, ENDED ao encerrar")]
  pub state: StateParam,
  #[schemars(description = "Diretório de trabalho da sessão; padrão: o do servidor")]
  pub cwd: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum DecisionKindParam {
  Alternatives,
  Approval,
}

#[derive(Debug, Clone, Copy, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum AttachmentKindParam {
  Mermaid,
  Image,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DecisionOptionParam {
  #[schemars(description = "Id opcional da opção (gerado como opt-1, opt-2... se omitido)")]
  pub id: Option<String>,
  #[schemars(description = "Título curto da alternativa")]
  pub label: String,
  #[schemars(description = "Descrição opcional da alternativa")]
  pub description: Option<String>,
  #[schemars(description = "Marca a alternativa como recomendada")]
  pub recommended: Option<bool>,
}

impl From<DecisionOptionParam> for DecisionOption {
  fn from(option: DecisionOptionParam) -> Self {
    DecisionOption {
      id: option.id.unwrap_or_default(),
      label: option.label,
      description: option.description,
      recommended: option.recommended.unwrap_or(false),
    }
  }
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DecisionAttachmentParam {
  #[schemars(description = "MERMAID (diagrama em texto) ou IMAGE (arquivo PNG/JPEG/WebP até 5 MB)")]
  pub kind: AttachmentKindParam,
  #[schemars(description = "Rótulo opcional do anexo")]
  pub label: Option<String>,
  #[schemars(description = "Código-fonte Mermaid (quando kind = MERMAID)")]
  pub mermaid: Option<String>,
  #[schemars(description = "Caminho local absoluto da imagem PNG/JPEG/WebP (quando kind = IMAGE)")]
  pub image_path: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RequestDecisionParams {
  #[schemars(description = "Título curto da decisão")]
  pub title: String,
  #[schemars(description = "Contexto detalhado para ajudar o usuário a decidir")]
  pub context: Option<String>,
  #[schemars(description = "ALTERNATIVES (padrão) ou APPROVAL (aprovar/rejeitar)")]
  pub kind: Option<DecisionKindParam>,
  #[schemars(description = "Permite escolher várias alternativas (apenas para ALTERNATIVES)")]
  pub allow_multiple: Option<bool>,
  #[schemars(description = "Lista de 2 a 12 alternativas (obrigatória para ALTERNATIVES)")]
  pub options: Option<Vec<DecisionOptionParam>>,
  #[schemars(description = "Nome do projeto (se omitido, infere pelo diretório de trabalho)")]
  pub project: Option<String>,
  #[schemars(description = "Id opcional da tarefa relacionada")]
  pub task_id: Option<i64>,
  #[schemars(description = "Anexos opcionais (até 6): diagramas Mermaid e/ou imagens locais")]
  pub attachments: Option<Vec<DecisionAttachmentParam>>,
  #[schemars(description = "true: pergunta na própria conversa e espera até 4 minutos. Sem resposta, ou se o cliente não aceitar perguntas, a decisão fica na fila do usuário (padrão: false)")]
  pub wait: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ListDecisionsParams {
  #[schemars(description = "Filtra por projeto")]
  pub project: Option<String>,
  #[schemars(description = "Apenas pendentes (padrão: false)")]
  pub only_pending: Option<bool>,
  #[schemars(description = "Incluir decisões criadas por outros agentes (padrão: false)")]
  pub include_all_agents: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DecisionIdParams {
  pub id: i64,
}
