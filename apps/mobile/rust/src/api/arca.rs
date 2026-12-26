//! API exposta ao Dart via flutter_rust_bridge: uma camada fina sobre `arca_core::api`.
//! Estruturas compostas viajam como JSON (o Dart tem os modelos em `lib/models.dart`),
//! para não espelhar cada tipo do núcleo no bridge.

use std::sync::{Mutex, OnceLock};

use anyhow::{Context, Result};
use arca_core::api::{
  self, BirthdayChanges, BirthdayInput, BoardFilter, DecisionResolutionInput, ProjectChanges, TaskChanges, TaskInput,
  TrackedDateChanges, TrackedDateInput,
};

pub fn decisions(project: Option<String>, include_all: bool) -> Result<String> {
  with_db(|db| json(&api::decisions(db, project.as_deref(), include_all)?))
}

pub fn decision(id: i64) -> Result<String> {
  with_db(|db| json(&api::decision(db, id)?))
}

pub fn resolve_decision(id: i64, input: String) -> Result<String> {
  let input: DecisionResolutionInput = serde_json::from_str(&input)?;
  with_db(|db| json(&api::resolve_decision(db, id, &input)?))
}

pub fn reopen_decision(id: i64) -> Result<String> {
  with_db(|db| json(&api::reopen_decision(db, id)?))
}

pub fn delete_decision(id: i64) -> Result<()> {
  with_db(|db| api::delete_decision(db, id))
}

pub fn dates_overview(max_days: Option<i64>) -> Result<String> {
  with_db(|db| json(&api::dates_overview(db, max_days)?))
}

pub fn add_birthday(input: String) -> Result<i64> {
  let input: BirthdayInput = serde_json::from_str(&input)?;
  with_db(|db| api::add_birthday(db, &input))
}

pub fn edit_birthday(id: i64, changes: String) -> Result<()> {
  let changes: BirthdayChanges = serde_json::from_str(&changes)?;
  with_db(|db| api::edit_birthday(db, id, &changes))
}

pub fn delete_birthday(id: i64) -> Result<()> {
  with_db(|db| api::delete_birthday(db, id))
}

pub fn add_tracked_date(input: String) -> Result<i64> {
  let input: TrackedDateInput = serde_json::from_str(&input)?;
  with_db(|db| api::add_tracked_date(db, &input))
}

pub fn edit_tracked_date(id: i64, changes: String) -> Result<()> {
  let changes: TrackedDateChanges = serde_json::from_str(&changes)?;
  with_db(|db| api::edit_tracked_date(db, id, &changes))
}

pub fn delete_tracked_date(id: i64) -> Result<()> {
  with_db(|db| api::delete_tracked_date(db, id))
}
use arca_core::attention;
use arca_core::net::{client, Pairing};
use arca_core::persistence::Database;
use arca_core::sync;

static DB: OnceLock<Mutex<Database>> = OnceLock::new();

fn with_db<T>(f: impl FnOnce(&Database) -> Result<T>) -> Result<T> {
  let db = DB.get().context("banco não aberto: chame open_database primeiro")?;
  let db = db.lock().map_err(|_| anyhow::anyhow!("banco indisponível"))?;
  f(&db)
}

fn json<T: serde::Serialize>(value: &T) -> Result<String> {
  Ok(serde_json::to_string(value)?)
}

#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
  flutter_rust_bridge::setup_default_user_utils();
}

/// Abre (ou cria) o banco no diretório de documentos do app. Chamar uma vez, no início.
pub fn open_database(path: String) -> Result<String> {
  if DB.get().is_none() {
    let db = Database::init(&path)?;
    let _ = DB.set(Mutex::new(db));
  }
  with_db(|db| Ok(db.device_id()))
}

/// `Board` em JSON. `authors`: `user`, `all` ou `agents`.
pub fn board(project: Option<String>, authors: Option<String>) -> Result<String> {
  with_db(|db| json(&api::board(db, &BoardFilter { project, authors })?))
}

/// `input`: JSON de `TaskInput` (`title`, `due`, `project`, `daily`, `status`).
pub fn add_task(input: String) -> Result<i64> {
  let input: TaskInput = serde_json::from_str(&input)?;
  with_db(|db| api::add_task(db, &input))
}

/// `changes`: JSON de `TaskChanges`; campos ausentes não mudam, `""` remove prazo/projeto.
pub fn edit_task(id: i64, changes: String) -> Result<()> {
  let changes: TaskChanges = serde_json::from_str(&changes)?;
  with_db(|db| api::edit_task(db, id, &changes))
}

pub fn move_task(id: i64, status: String) -> Result<()> {
  with_db(|db| api::move_task(db, id, &status))
}

pub fn delete_task(id: i64) -> Result<()> {
  with_db(|db| api::delete_task(db, id))
}

pub fn approve_suggestion(id: i64) -> Result<()> {
  with_db(|db| api::approve_suggestion(db, id))
}

/// `reason`: motivo opcional, que o agente lê em `list_suggestions`.
pub fn reject_suggestion(id: i64, reason: Option<String>) -> Result<()> {
  with_db(|db| api::reject_suggestion(db, id, reason.as_deref()))
}

pub fn history() -> Result<String> {
  with_db(|db| json(&api::history(db)?))
}

/// Notas de versão (`ChangelogView` em JSON) com o estado de leitura deste aparelho.
pub fn changelog() -> Result<String> {
  with_db(|db| json(&arca_core::changelog::view(db)?))
}

/// Grava `version` (ou a versão atual do pacote) como lida neste aparelho.
pub fn mark_changelog_seen(version: Option<String>) -> Result<String> {
  with_db(|db| arca_core::changelog::mark_seen(db, version.as_deref()))
}

/// Tema escolhido neste aparelho (`system`, `light` ou `dark`).
pub fn theme_mode() -> Result<String> {
  with_db(api::theme_mode)
}

/// Grava o tema escolhido neste aparelho (`system`, `light` ou `dark`).
pub fn set_theme_mode(mode: String) -> Result<String> {
  with_db(|db| api::set_theme_mode(db, &mode))
}

/// Grava a ordem da estante e do carrinho neste aparelho (`oldest`, `newest` ou `due`).
pub fn set_task_sort(sort: String) -> Result<String> {
  with_db(|db| api::set_task_sort(db, &sort))
}

/// Limite do carrinho em todos os aparelhos: 1 a 99, ou nulo para desligar.
pub fn set_cart_limit(limit: Option<i64>) -> Result<()> {
  with_db(|db| api::set_cart_limit(db, limit))
}

/// Tempo de vida no carrinho em todos os aparelhos: 1 a 365 dias, ou nulo para desligar.
pub fn set_cart_lifetime(days: Option<i64>) -> Result<()> {
  with_db(|db| api::set_cart_lifetime(db, days))
}

/// Ao ligar, devolve o aviso de quantas tarefas já passaram do prazo.
pub fn set_cart_auto_return(enabled: bool) -> Result<Option<String>> {
  with_db(|db| api::set_cart_auto_return(db, enabled))
}

/// Prazo da revisão da estante em todos os aparelhos: 1 a 52 semanas.
pub fn set_review_weeks(weeks: i64) -> Result<()> {
  with_db(|db| api::set_review_weeks(db, weeks))
}

/// JSON de `[BlockerOption]`: as tarefas que podem bloquear esta.
pub fn blocker_options(id: i64) -> Result<String> {
  with_db(|db| json(&api::blocker_options(db, id)?))
}

/// JSON de `[ReviewItem]`. Começa a revisão e esconde o aviso por uma semana.
pub fn start_review() -> Result<String> {
  with_db(|db| json(&api::start_review(db)?))
}

/// "Manter na estante": a tarefa sai da revisão por mais um prazo.
pub fn keep_on_shelf(id: i64) -> Result<()> {
  with_db(|db| api::keep_on_shelf(db, id))
}

/// "Mais dias": recomeça a contagem do tempo de vida.
pub fn keep_task(id: i64) -> Result<()> {
  with_db(|db| api::keep_task(db, id))
}

/// Desfaz um `move_task`, com o `carted_at` que a tarefa tinha antes.
pub fn restore_task(id: i64, status: String, carted_at: Option<String>) -> Result<()> {
  with_db(|db| api::restore_task(db, id, &status, carted_at.as_deref()))
}

/// JSON de `CartOverflow` (ou `null`) depois que a tarefa `id` entrou no carrinho.
pub fn cart_overflow(id: i64) -> Result<String> {
  with_db(|db| json(&api::cart_overflow(db, id)?))
}

/// Fotos diárias de estante/carrinho (`[{date, shelf, cart}]`), para os gráficos.
pub fn status_snapshots() -> Result<String> {
  with_db(|db| json(&api::status_snapshots(db)?))
}

/// Horas de trabalho e de espera dos agentes por projeto e semana (`AgentTime`), recebidas do PC.
pub fn agent_time() -> Result<String> {
  with_db(|db| json(&arca_core::periods::agent_time(db, arca_core::dates::now())?))
}

/// Leituras de cota dos agentes dos últimos `days` dias (`[UsageSample]`), recebidas do PC.
pub fn usage_samples(days: i64) -> Result<String> {
  let since = arca_core::dates::now() - chrono::Duration::days(days.max(1));
  with_db(|db| json(&arca_core::usage::samples(db, Some(since))?))
}

/// Cotas que os gráficos deste aparelho não mostram (`[String]`: agente ou `agente|janela`).
pub fn usage_hidden() -> Result<String> {
  with_db(|db| json(&arca_core::usage::hidden(db)?))
}

/// Grava as cotas ocultas (`keys`: lista JSON) e devolve a lista normalizada.
pub fn set_usage_hidden(keys: String) -> Result<String> {
  let keys: Vec<String> = serde_json::from_str(&keys)?;
  with_db(|db| json(&arca_core::usage::set_hidden(db, &keys)?))
}

pub fn add_project(name: String, policy: String, private: Option<bool>) -> Result<i64> {
  with_db(|db| api::add_project_with_privacy(db, &name, &policy, private))
}

pub fn private_default() -> Result<bool> {
  with_db(api::private_default)
}

pub fn set_private_default(enabled: bool) -> Result<bool> {
  with_db(|db| api::set_private_default(db, enabled))
}

pub fn edit_project(id: i64, changes: String) -> Result<()> {
  let changes: ProjectChanges = serde_json::from_str(&changes)?;
  with_db(|db| api::edit_project(db, id, &changes))
}

pub fn delete_project(id: i64) -> Result<()> {
  with_db(|db| api::delete_project(db, id))
}

// ---------- Sincronização ----------

/// Nome com que o celular aparece no PC ("Pixel 8").
pub fn set_device_name(name: String) -> Result<()> {
  with_db(|db| arca_core::net::set_device_name(db, &name))
}

/// Pareia com o PC a partir do conteúdo do QR code. Devolve o `Peer` em JSON.
pub fn pair(code: String) -> Result<String> {
  let pairing = Pairing::from_json(&code)?;
  with_db(|db| json(&client::pair(db, &pairing)?))
}

/// Se este celular avisa quando um agente espera o usuário.
pub fn attention_enabled() -> Result<bool> {
  with_db(attention::enabled)
}

pub fn set_attention_enabled(enabled: bool) -> Result<()> {
  with_db(|db| attention::set_enabled(db, enabled))
}

/// O que avisar depois de uma sincronização (`attention::Updates` em JSON). Marca tudo como avisado.
/// `visible`: o app está na tela, então nada é avisado.
pub fn attention_updates(visible: bool) -> Result<String> {
  with_db(|db| json(&attention::updates(db, visible, arca_core::dates::now())?))
}

/// Servidores pareados (`Vec<Peer>` em JSON).
pub fn peers() -> Result<String> {
  with_db(|db| json(&sync::peers(db)?))
}

pub fn unpair(device: String) -> Result<()> {
  with_db(|db| sync::remove_peer(db, &device))
}

/// Sincroniza com todos os servidores pareados. Devolve, em JSON, uma lista de
/// `{ "peer": nome, "ok": bool, "report": SyncReport | null, "error": texto | null }`.
pub fn sync_now() -> Result<String> {
  // Segura o banco durante toda a troca (push, pull e aplicação). As chamadas do Dart rodam em
  // outra thread, então a interface não trava; outras chamadas só esperam a sincronização acabar.
  with_db(|db| {
    let results: Vec<serde_json::Value> = sync::peers(db)?.iter().map(|peer| match client::sync_with(db, peer) {
      Ok(report) => serde_json::json!({ "peer": peer.name, "ok": true, "report": report, "error": null }),
      Err(error) => serde_json::json!({ "peer": peer.name, "ok": false, "report": null, "error": format!("{error:#}") }),
    }).collect();
    json(&results)
  })
}
