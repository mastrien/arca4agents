//! Decisão mostrada como pergunta na conversa com o agente (elicitation, no MCP): monta o formulário
//! e lê a resposta. Quem fala o protocolo é `mcp/questions.rs`.

use arca_core::decisions::{Decision, DecisionKind, DecisionOption, DecisionResolution, MAX_NOTES};
use rmcp::model::{
  BooleanSchema, ClientCapabilities, ConstTitle, ElicitRequestParams, ElicitationSchema, EnumSchema, LegacyEnumSchema,
  MultiSelectEnumSchema, PrimitiveSchemaDefinition, ProtocolVersion, SingleSelectEnumSchema, StringSchema, TitledItems,
  TitledMultiSelectEnumSchema, TitledSingleSelectEnumSchema,
};
use serde_json::Value;

const CHOICE: &str = "escolha";
const NOTES: &str = "anotacoes";
const APPROVE: &str = "aprovar";
const REJECT: &str = "rejeitar";

/// Se o cliente aceita perguntas com formulário. Sem dizer o modo, vale formulário.
pub fn is_supported(capabilities: Option<&ClientCapabilities>) -> bool {
  capabilities.and_then(|c| c.elicitation.as_ref()).is_some_and(|e| e.form.is_some() || e.url.is_none())
}

fn option_title(option: &DecisionOption) -> String {
  if option.recommended { format!("{} (recomendada)", option.label) } else { option.label.clone() }
}

/// Nome do campo de uma alternativa no protocolo antigo. O prefixo evita choque com `NOTES`.
fn option_field(option: &DecisionOption) -> String {
  format!("opcao:{}", option.id)
}

/// O texto da pergunta: contexto, descrição das alternativas e aviso dos anexos, que só aparecem no app.
fn message(decision: &Decision) -> String {
  let mut parts = vec![decision.title.clone()];
  parts.extend(decision.context.clone());
  let details: Vec<String> = decision.options.iter()
    .filter_map(|o| o.description.as_ref().map(|d| format!("- {}: {d}", option_title(o))))
    .collect();
  if !details.is_empty() {
    parts.push(details.join("\n"));
  }
  match decision.attachment_count {
    0 => {}
    1 => parts.push("Há 1 anexo, que aparece só no app do Arca.".to_string()),
    n => parts.push(format!("Há {n} anexos, que aparecem só no app do Arca.")),
  }
  parts.join("\n\n")
}

fn single(options: Vec<(String, String)>, legacy: bool, title: &'static str, hint: &'static str) -> PrimitiveSchemaDefinition {
  // Antes de 2025-11-25 os rótulos vão em `enumNames`.
  let schema = if legacy {
    let (ids, labels) = options.into_iter().unzip();
    let mut schema = LegacyEnumSchema::new(ids);
    schema.enum_names = Some(labels);
    (schema.title, schema.description) = (Some(title.into()), Some(hint.into()));
    EnumSchema::Legacy(schema)
  } else {
    let titled = options.into_iter().map(|(id, label)| ConstTitle::new(id, label)).collect();
    let mut schema = TitledSingleSelectEnumSchema::new(titled);
    (schema.title, schema.description) = (Some(title.into()), Some(hint.into()));
    EnumSchema::Single(SingleSelectEnumSchema::Titled(schema))
  };
  PrimitiveSchemaDefinition::Enum(schema)
}

pub fn form(decision: &Decision, version: &ProtocolVersion) -> anyhow::Result<ElicitRequestParams> {
  let legacy = *version < ProtocolVersion::V_2025_11_25;
  let options = || decision.options.iter().map(|o| (o.id.clone(), option_title(o))).collect::<Vec<_>>();
  let schema = ElicitationSchema::builder();
  let schema = match decision.kind {
    DecisionKind::Approval => {
      let answers = vec![(APPROVE.to_string(), "Aprovar".to_string()), (REJECT.to_string(), "Rejeitar".to_string())];
      schema.required_property(CHOICE, single(answers, legacy, "Resposta", "Aprovar ou rejeitar"))
    }
    DecisionKind::Alternatives if !decision.allow_multiple => {
      schema.property(CHOICE, single(options(), legacy, "Escolha", "Pode ficar vazia se você escrever uma anotação"))
    }
    // Sem lista de escolha múltipla no protocolo antigo: um sim ou não por alternativa.
    DecisionKind::Alternatives if legacy => decision.options.iter().fold(schema, |schema, option| {
      let field = BooleanSchema::new().title(option_title(option)).with_default(false);
      schema.property(option_field(option), PrimitiveSchemaDefinition::Boolean(field))
    }),
    DecisionKind::Alternatives => {
      let items = TitledItems::new(options().into_iter().map(|(id, label)| ConstTitle::new(id, label)).collect());
      let list = TitledMultiSelectEnumSchema::new(items).with_title("Escolhas")
        .with_description("Uma ou mais; pode ficar vazia se você escrever uma anotação");
      schema.property(CHOICE, PrimitiveSchemaDefinition::Enum(EnumSchema::Multi(MultiSelectEnumSchema::Titled(list))))
    }
  };
  let notes = StringSchema::new().title("Anotações").description("Opcional").max_length(MAX_NOTES as u32);
  let requested_schema = schema.property(NOTES, PrimitiveSchemaDefinition::String(notes)).build().map_err(anyhow::Error::msg)?;
  Ok(ElicitRequestParams::FormElicitationParams { meta: None, message: message(decision), requested_schema })
}

/// A resposta do usuário, ou `None` se ele recusou ou fechou a pergunta. `answer` é o `ElicitResult`
/// em JSON; quem valida as opções é `resolve_decision`.
pub fn resolution(decision: &Decision, answer: &Value) -> Option<DecisionResolution> {
  if answer["action"] != "accept" {
    return None;
  }
  let content = &answer["content"];
  let choice = &content[CHOICE];
  let approval = decision.kind == DecisionKind::Approval;
  let selected_options = match choice {
    _ if approval => Vec::new(),
    Value::Array(items) => items.iter().filter_map(Value::as_str).map(str::to_string).collect(),
    Value::String(id) => vec![id.clone()],
    _ => decision.options.iter().filter(|o| content[option_field(o)] == true).map(|o| o.id.clone()).collect(),
  };
  Some(DecisionResolution {
    selected_options,
    approved: match choice.as_str() {
      Some(APPROVE) if approval => Some(true),
      Some(REJECT) if approval => Some(false),
      _ => None,
    },
    notes: content[NOTES].as_str().map(str::to_string),
  })
}
