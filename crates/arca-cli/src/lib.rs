pub mod render;
mod ask;
pub mod mcp;
pub mod update;

// O núcleo mora em `arca-core`; reexportado para manter os caminhos `crate::persistence` etc.
pub use arca_core::{agents, db_path_solver, dates, decisions, paths, persistence, policy, suggestions};

use anyhow::{bail, Context, Result};
use chrono::Duration;
use colored::Colorize;
use std::io::{BufRead, IsTerminal, Read, Write};

use crate::agents::ActiveWindow;
use crate::persistence::{Authors, Database, NewTask, Policy, Status, Task, TaskEdit, TaskFilter, TaskSort, USER};
use crate::render::ListStyle;


/// Como o usuário aponta para uma tarefa: posição na listagem ou id.
#[derive(Clone, Copy)]
pub enum Target {
  Position(usize),
  Id(i64),
}

/// Em qual lista a posição é contada.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
  /// Carrinho (inclui as concluídas, como no `list`).
  Cart,
  Shelf,
}

fn in_place(task: &Task, place: Place) -> bool {
  match place {
    Place::Shelf => task.status == Status::Shelf,
    Place::Cart => task.status != Status::Shelf,
  }
}

fn optional_project_id(db: &Database, project: Option<&str>) -> Result<Option<i64>> {
  project.map(|name| db.project_id(name)).transpose()
}

/// Resolve a tarefa apontada. Posições seguem a mesma ordem e o mesmo filtro do `list`.
fn resolve(db: &Database, target: Target, place: Place, project: Option<&str>) -> Result<Task> {
  match target {
    Target::Id(id) => db.get_task(id),
    Target::Position(position) => {
      let filter = TaskFilter { project_id: optional_project_id(db, project)?, authors: Authors::User };
      let tasks: Vec<Task> = db.get_tasks_sorted(filter)?.into_iter().filter(|t| in_place(t, place)).collect();
      let name = if place == Place::Shelf { "da estante" } else { "do carrinho" };
      tasks.get(position).cloned().with_context(|| {
        format!("Não há tarefa na posição [{position}] {name} ({} tarefa(s)). Veja `arca list`.", tasks.len())
      })
    }
  }
}

/// `"none"` limpa o valor; qualquer outra coisa é interpretada por `parse`.
fn clearable<T>(value: Option<&str>, parse: impl FnOnce(&str) -> Result<T>) -> Result<Option<Option<T>>> {
  match value {
    None => Ok(None),
    Some(v) if v.eq_ignore_ascii_case("none") => Ok(Some(None)),
    Some(v) => Ok(Some(Some(parse(v)?))),
  }
}

pub struct ListOptions<'a> {
  pub shelf: bool,
  pub cart: bool,
  pub id: bool,
  pub project: Option<&'a str>,
  pub authors: Authors,
}

pub fn list(db: &Database, options: ListOptions) -> Result<()> {
  let project_id = optional_project_id(db, options.project)?;
  if let Some(id) = project_id {
    println!("{}\n", render::project_summary(&db.get_project(id)?));
  }

  let tasks = db.get_tasks_sorted(TaskFilter { project_id, authors: options.authors })?;
  let today = dates::today();
  let streaks = db.daily_streaks(&tasks, today)?;
  let (shelf, cart): (Vec<Task>, Vec<Task>) = tasks.into_iter().partition(|t| t.status == Status::Shelf);

  let style = ListStyle {
    // Posições só valem para a visão do usuário; nas visões com agentes mostramos ids.
    show_id: options.id || options.authors != Authors::User,
    show_project: project_id.is_none(),
    show_author: options.authors != Authors::User,
    today,
    streaks,
    lifetime: db.cart_lifetime()?,
    blockers: db.blockers()?,
  };

  // Sem flags (ou com as duas) mostra tudo, como no Arca original.
  match (options.cart, options.shelf) {
    (true, false) => render::render_cart(&cart, &style),
    (false, true) => render::render_shelf(&shelf, &style),
    _ => render::render_all(&cart, &shelf, &style),
  }
  print_pending_hint(db)?;
  Ok(())
}

/// Lembrete discreto quando há sugestões ou decisões esperando o usuário.
fn print_pending_hint(db: &Database) -> Result<()> {
  let pending = db.count_pending_suggestions()?;
  if pending > 0 {
    let text = if pending == 1 { "1 sugestão de agente pendente".to_string() } else { format!("{pending} sugestões de agentes pendentes") };
    println!("\n{}", format!("{text}: arca suggestions").yellow());
  }
  let pending_decisions = db.count_pending_decisions()?;
  if pending_decisions > 0 {
    let text = if pending_decisions == 1 { "1 decisão pendente".to_string() } else { format!("{pending_decisions} decisões pendentes") };
    println!("\n{}", format!("{text}: arca decisions").yellow());
  }
  let review = db.review_notice(dates::today())?;
  if review > 0 {
    let text = if review == 1 { "1 tarefa parada na estante".to_string() } else { format!("{review} tarefas paradas na estante") };
    println!("\n{}", format!("{text}: arca review").dimmed());
  }
  Ok(())
}

/// Revisão da estante. Sem terminal interativo só lista, e isso não conta como revisão.
pub fn review(db: &Database) -> Result<()> {
  let stdin = std::io::stdin();
  if stdin.is_terminal() && std::io::stdout().is_terminal() {
    return review_with(db, &mut stdin.lock());
  }
  let today = dates::today();
  let tasks = db.review_tasks(today)?;
  if tasks.is_empty() {
    println!("{NOTHING_TO_REVIEW}");
  }
  for task in &tasks {
    render::render_review_task(task, today);
  }
  Ok(())
}

const NOTHING_TO_REVIEW: &str = "Nada para rever na estante.";

/// Uma tarefa por vez, lendo as respostas de `input`. O fim da entrada para a revisão.
fn review_with(db: &Database, input: &mut impl BufRead) -> Result<()> {
  let today = dates::today();
  let tasks = db.start_review(today)?;
  if tasks.is_empty() {
    println!("{NOTHING_TO_REVIEW}");
    return Ok(());
  }
  let mut ask = |question: &str| -> Result<Option<String>> {
    print!("{question} ");
    std::io::stdout().flush()?;
    let mut line = String::new();
    Ok((input.read_line(&mut line)? > 0).then(|| line.trim().to_lowercase()))
  };
  for (index, task) in tasks.iter().enumerate() {
    println!("\n{}", format!("{} de {}", index + 1, tasks.len()).dimmed());
    render::render_review_task(task, today);
    loop {
      let Some(answer) = ask("[m]anter, [c]arrinho, [a]pagar, [p]ular, [s]air:")? else { return Ok(()) };
      match answer.as_str() {
        "m" | "manter" => db.keep_on_shelf(task.id)?,
        "c" | "carrinho" => {
          db.change_task_status(task.id, Status::Cart)?;
          warn_cart_overflow(db, task.id)?;
        }
        "a" | "apagar" => {
          let Some(sure) = ask(&format!("Apagar '{}'? Não dá para desfazer. [s/N]", task.title))? else { return Ok(()) };
          if !matches!(sure.as_str(), "s" | "sim") {
            continue;
          }
          db.delete_task(task.id)?;
        }
        "p" | "pular" => {}
        "s" | "sair" => return Ok(()),
        _ => continue,
      }
      break;
    }
  }
  println!("\nRevisão concluída.");
  Ok(())
}

pub struct AddOptions<'a> {
  pub title: &'a str,
  pub daily: bool,
  pub shelf: bool,
  pub due: Option<&'a str>,
  pub project: Option<&'a str>,
  pub every: Option<i64>,
  pub start: Option<&'a str>,
  pub notes: Option<&'a str>,
}

pub fn add(db: &Database, options: AddOptions) -> Result<()> {
  let today = dates::today();
  if options.daily && options.every.is_some() {
    bail!("Uma tarefa não pode ser diária e periódica ao mesmo tempo");
  }
  let (due_date, repeat_every_days, repeat_anchor) = match options.every {
    Some(days) => {
      let valid = dates::validate_repeat_days(days)?;
      let anchor = match options.start {
        Some(s) => dates::parse_due(s, today)?,
        None => today,
      };
      (Some(dates::next_periodic_on_or_after(anchor, valid, today)), Some(valid), Some(anchor))
    }
    None => (options.due.map(|d| dates::parse_due(d, today)).transpose()?, None, None),
  };
  let project_id = optional_project_id(db, options.project)?;
  let id = db.add_task(NewTask {
    title: options.title,
    daily: options.daily,
    status: if options.shelf { Status::Shelf } else { Status::Cart },
    due_date,
    project_id,
    created_by: USER,
    repeat_every_days,
    repeat_anchor,
    notes: options.notes,
  })?;
  println!("Tarefa #{id} adicionada {}.", if options.shelf { "à estante" } else { "ao carrinho" });
  if !options.shelf {
    warn_cart_overflow(db, id)?;
  }
  Ok(())
}

/// Aviso depois que uma tarefa entra no carrinho. Só avisa: a tarefa fica onde o usuário pôs.
fn warn_cart_overflow(db: &Database, entered: i64) -> Result<()> {
  if let Some(overflow) = arca_core::api::cart_overflow(db, entered)? {
    println!("{}", overflow.message.yellow());
    println!("A mais antiga é \"{}\". Para devolver à estante: arca put-back --id {}", overflow.task_title, overflow.task_id);
  }
  Ok(())
}

pub fn done(db: &Database, target: Target, project: Option<&str>) -> Result<()> {
  let task = resolve(db, target, Place::Cart, project)?;
  db.change_task_status(task.id, Status::Done)?;
  println!("{} {}", "Feita:".green(), task.title);
  Ok(())
}

pub struct EditOptions<'a> {
  pub title: Option<&'a str>,
  pub daily: Option<bool>,
  pub due: Option<&'a str>,
  pub project: Option<&'a str>,
  pub every: Option<&'a str>,
  pub start: Option<&'a str>,
  pub notes: Option<&'a str>,
}

pub fn edit(db: &Database, id: i64, options: EditOptions) -> Result<()> {
  let today = dates::today();
  let current = db.get_task(id)?;
  let mut due_date = clearable(options.due, |d| dates::parse_due(d, today))?;
  let mut daily = options.daily;
  let mut repeat_every_days = clearable(options.every, |v| {
    let days: i64 = v.parse().map_err(|_| anyhow::anyhow!("Intervalo inválido: '{v}'. Use um número entre 2 e 3650 ou none"))?;
    dates::validate_repeat_days(days)
  })?;
  let parsed_anchor = options.start.map(|s| dates::parse_due(s, today)).transpose()?;
  let mut repeat_anchor: Option<Option<chrono::NaiveDate>> = None;

  if options.daily == Some(true) && matches!(repeat_every_days, Some(Some(_))) {
    bail!("Uma tarefa não pode ser diária e periódica ao mesmo tempo");
  }
  if options.daily == Some(true) {
    repeat_every_days = Some(None);
    repeat_anchor = Some(None);
  } else if let Some(Some(days)) = repeat_every_days {
    let anchor = parsed_anchor.or(current.repeat_anchor).unwrap_or(today);
    daily = Some(false);
    repeat_anchor = Some(Some(anchor));
    due_date = Some(Some(dates::next_periodic_on_or_after(anchor, days, today)));
  } else if matches!(repeat_every_days, Some(None)) {
    repeat_anchor = Some(None);
  } else if let Some(anchor) = parsed_anchor
    && let Some(interval) = current.repeat_every_days
  {
    repeat_anchor = Some(Some(anchor));
    due_date = Some(Some(dates::next_periodic_on_or_after(anchor, interval, today)));
  } else if parsed_anchor.is_some() {
    bail!("--start só pode ser usado em tarefas periódicas (informe --every <dias>)");
  }

  let edit = TaskEdit {
    title: options.title,
    daily,
    due_date,
    project_id: clearable(options.project, |p| db.project_id(p))?,
    repeat_every_days,
    repeat_anchor,
    notes: options.notes.map(|n| (!n.eq_ignore_ascii_case("none")).then_some(n)),
  };
  db.edit_task(id, edit)?;
  println!("Tarefa #{id} atualizada.");
  Ok(())
}

pub fn delete(db: &Database, id: i64) -> Result<()> {
  let task = db.get_task(id)?;
  db.delete_task(id)?;
  println!("Apagada: {}", task.title);
  Ok(())
}

pub fn take(db: &Database, target: Target, project: Option<&str>) -> Result<()> {
  let task = resolve(db, target, Place::Shelf, project)?;
  db.change_task_status(task.id, Status::Cart)?;
  println!("No carrinho: {}", task.title);
  warn_cart_overflow(db, task.id)
}

pub fn putback(db: &Database, target: Target, project: Option<&str>) -> Result<()> {
  let task = resolve(db, target, Place::Cart, project)?;
  db.change_task_status(task.id, Status::Shelf)?;
  println!("De volta à estante: {}", task.title);
  Ok(())
}

pub fn keep(db: &Database, target: Target, project: Option<&str>) -> Result<()> {
  let task = resolve(db, target, Place::Cart, project)?;
  db.keep_in_cart(task.id)?;
  println!("Contagem recomeçada: {}", task.title);
  Ok(())
}

/// Legado: a virada do dia agora é automática. `check` força o arquivamento imediato
/// de tudo que está concluído, inclusive o que foi concluído hoje (comportamento original).
pub fn check(db: &Database) -> Result<()> {
  let archived = db.archive_done_before(dates::today() + Duration::days(1))?;
  println!("Cart checked ({archived} archived).");
  eprintln!("{}", "`arca check` é legado: a virada do dia agora acontece sozinha no primeiro comando do dia.".dimmed());
  Ok(())
}

pub fn show(db: &Database, id: i64) -> Result<()> {
  let task = db.get_task(id)?;
  render::render_task(&task, &db.blockers()?.remove(&id).unwrap_or_default(), dates::today());
  Ok(())
}

pub fn block(db: &Database, id: i64, by: i64) -> Result<()> {
  db.link_tasks(id, by, USER)?;
  println!("Tarefa #{id} bloqueada por #{by}");
  Ok(())
}

pub fn unblock(db: &Database, id: i64, by: i64) -> Result<()> {
  db.unlink_tasks(id, by)?;
  println!("Tarefa #{id} não está mais bloqueada por #{by}");
  Ok(())
}

pub fn history(db: &Database) -> Result<()> {
  render::render_history(&db.get_history()?);
  Ok(())
}

// ---------- Projetos ----------

pub fn project_add(db: &Database, name: &str, policy: Policy, private: Option<bool>) -> Result<()> {
  if name.trim().is_empty() || name.eq_ignore_ascii_case("none") {
    bail!("Nome de projeto inválido: '{name}'");
  }
  let is_private = match private {
    Some(value) => value,
    None => db.private_by_default()?,
  };
  db.add_project_with_privacy(name, policy, is_private)?;
  if is_private {
    println!("Projeto '{name}' criado (política {}, privado: invisível via MCP).", policy.as_str());
  } else {
    println!("Projeto '{name}' criado (política {}).", policy.as_str());
  }
  Ok(())
}

pub fn project_list(db: &Database) -> Result<()> {
  render::render_projects(&db.get_projects()?);
  Ok(())
}

pub fn project_rename(db: &Database, name: &str, new_name: &str) -> Result<()> {
  if new_name.trim().is_empty() || new_name.eq_ignore_ascii_case("none") {
    bail!("Nome de projeto inválido: '{new_name}'");
  }
  let id = db.project_id(name)?;
  db.rename_project(id, new_name)?;
  println!("Projeto '{name}' renomeado para '{new_name}'.");
  Ok(())
}

pub fn project_delete(db: &Database, name: &str) -> Result<()> {
  let id = db.project_id(name)?;
  db.delete_project(id)?;
  println!("Projeto '{name}' apagado. As tarefas dele ficaram sem projeto.");
  Ok(())
}

/// Mostra ou muda a janela de "ativo agora" do projeto (`none` volta a usar a global).
pub fn project_window(db: &Database, name: &str, minutes: Option<&str>) -> Result<()> {
  let id = db.project_id(name)?;
  match clearable(minutes, parse_minutes)? {
    None => match db.get_project(id)?.active_window {
      Some(m) => println!("{name}: janela {m} min"),
      None => println!("{name}: usa a janela global ({} min)", agents::global_window(db)?),
    },
    Some(value) => {
      db.set_project_window(id, value)?;
      match value {
        Some(m) => println!("{name}: janela {m} min"),
        None => println!("{name}: voltou a usar a janela global"),
      }
    }
  }
  Ok(())
}

fn parse_minutes(value: &str) -> Result<i64> {
  match value.parse::<i64>() {
    Ok(m) if m > 0 => Ok(m),
    _ => bail!("Janela inválida: '{value}'. Use um número de minutos maior que zero ou none"),
  }
}

pub fn project_policy(db: &Database, name: &str, policy: Policy) -> Result<()> {
  let id = db.project_id(name)?;
  db.set_project_policy(id, policy)?;
  println!("Política de agentes de '{name}': {}.", policy.as_str());
  Ok(())
}

/// Silencia (ou não) um projeto: some dos seletores e filtros dos apps, mas fica no histórico.
pub fn project_mute(db: &Database, name: &str, muted: bool) -> Result<()> {
  let id = db.project_id(name)?;
  db.set_project_muted(id, muted)?;
  if muted {
    println!("Projeto '{name}' silenciado: fora dos seletores dos apps, mas segue no histórico e nas estatísticas.");
  } else {
    println!("Projeto '{name}' voltou a aparecer nos seletores.");
  }
  Ok(())
}

/// Marca um projeto como privado (invisível via MCP) ou público.
pub fn project_private(db: &Database, name: &str, private: bool) -> Result<()> {
  let id = db.project_id(name)?;
  db.set_project_private(id, private)?;
  if private {
    println!("Projeto '{name}' marcado como privado: completamente invisível e inacessível via MCP.");
  } else {
    println!("Projeto '{name}' agora é visível via MCP.");
  }
  Ok(())
}

fn folder_or_cwd(folder: Option<&str>) -> Result<String> {
  match folder {
    Some(f) => paths::normalize(f),
    None => paths::normalize(&std::env::current_dir()?.to_string_lossy()),
  }
}

pub fn project_link(db: &Database, name: &str, folder: Option<&str>) -> Result<()> {
  let id = db.project_id(name)?;
  let folder = folder_or_cwd(folder)?;
  if db.link_folder(id, &folder)? {
    println!("{folder} vinculada a '{name}'.");
  } else {
    println!("{folder} já estava vinculada a '{name}'.");
  }
  Ok(())
}

pub fn project_unlink(db: &Database, folder: Option<&str>) -> Result<()> {
  let folder = folder_or_cwd(folder)?;
  db.unlink_folder(&folder)?;
  println!("{folder} desvinculada.");
  Ok(())
}

/// Mostra o projeto de uma pasta (padrão: a atual), pela pasta vinculada mais específica.
pub fn project_which(db: &Database, folder: Option<&str>) -> Result<()> {
  let folder = folder_or_cwd(folder)?;
  match db.project_for_path(&folder)? {
    Some(id) => println!("{}", render::project_summary(&db.get_project(id)?)),
    None => println!("{}", format!("Nenhum projeto vinculado a {folder}").dimmed()),
  }
  Ok(())
}

// ---------- Agentes ----------

pub use arca_core::agents::{agent_author, agent_name, Ping};
pub use arca_core::context::ContextFormat;

/// Registra um sinal de vida de uma sessão de agente. Pensado para hooks:
/// lê o JSON do hook no stdin (`session_id`, `cwd`, `hook_event_name`) e não escreve nada no stdout.
pub fn ping(db: &Database, ping: Ping) -> Result<()> {
  agents::record_ping(db, ping, &read_hook_input()?)
}

/// Escreve no stdout as respostas de decisão que a sessão do hook ainda não viu (ou nada).
pub fn context(db: &Database, agent: Option<&str>, format: ContextFormat) -> Result<()> {
  use std::io::Write;
  let input = read_hook_input()?;
  if let Some(context) = arca_core::context::pending(db, agent, &input, format, dates::now())? {
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{}", context.output)?;
    stdout.flush()?;
    // Só depois de escrever: se algo falhar antes, a resposta sai no próximo hook.
    arca_core::context::mark_delivered(db, &context)?;
  }
  Ok(())
}

fn read_hook_input() -> Result<serde_json::Value> {
  let stdin = std::io::stdin();
  if stdin.is_terminal() {
    return Ok(serde_json::Value::Null);
  }
  let mut raw = String::new();
  stdin.lock().take(1024 * 1024).read_to_string(&mut raw)?;
  if raw.trim().is_empty() {
    return Ok(serde_json::Value::Null);
  }
  serde_json::from_str(&raw).context("stdin do hook não é JSON válido")
}

/// Painel de atividade dos agentes por projeto.
pub fn agents(db: &Database, all: bool, window: Option<i64>) -> Result<()> {
  let window = ActiveWindow::load(db, window)?;
  let now = dates::now();
  render::render_sessions(&agents::recent_sessions(db, all, now)?, now, window);
  Ok(())
}

/// Última leitura de cota de cada agente.
pub fn usage_show(db: &Database) -> Result<()> {
  let latest = arca_core::usage::latest(db)?;
  if latest.is_empty() {
    println!("{}", "Nenhuma leitura de cota ainda. Configure a statusline do Claude Code ou rode `arca usage codex` / `arca usage antigravity`.".dimmed());
    return Ok(());
  }
  let now = dates::now();
  for sample in latest {
    let label = arca_core::usage::window_label(&sample.window_key, sample.window_minutes);
    let resets = sample.resets_at.as_deref().and_then(dates::parse_datetime)
      .filter(|t| *t > now)
      .map(|t| format!("zera em {}", short_duration(t - now)))
      .unwrap_or_default();
    let age = dates::parse_datetime(&sample.sampled_at)
      .map(|t| format!("lido há {}", short_duration(now - t)))
      .unwrap_or_default();
    println!(
      "{:<12} {:<14} {:>4}%   {}",
      sample.agent.bold(), label, sample.used_percent.round(),
      [resets, age].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ").dimmed(),
    );
  }
  Ok(())
}

/// Lê a cota do Codex pelo `codex app-server` e grava.
pub fn usage_codex(db: &Database) -> Result<()> {
  let readings = arca_core::usage::collect_codex(db)?;
  if readings.is_empty() {
    println!("{}", "O Codex não informou limites para esta conta.".dimmed());
  } else {
    println!("codex: {}", arca_core::usage::statusline_text(&readings));
  }
  Ok(())
}

/// Lê a cota do Antigravity pelo `agy usage --json` e grava.
pub fn usage_antigravity(db: &Database) -> Result<()> {
  let readings = arca_core::usage::collect_antigravity(db)?;
  if readings.is_empty() {
    println!("{}", "O Antigravity não informou limites para esta conta.".dimmed());
  } else {
    println!("antigravity: {}", arca_core::usage::statusline_text(&readings));
  }
  Ok(())
}

/// Statusline do Claude Code: grava os `rate_limits` do JSON do stdin e devolve o texto da linha.
pub fn usage_statusline(db: &Database, input: &serde_json::Value) -> Result<String> {
  let readings = arca_core::usage::parse_claude_statusline(input);
  arca_core::usage::record(db, arca_core::usage::CLAUDE_CODE, &readings, dates::now())?;
  Ok(arca_core::usage::statusline_text(&readings))
}

/// `2h 15min`, `3d 4h`, `12min`.
fn short_duration(d: Duration) -> String {
  let minutes = d.num_minutes().max(0);
  let (days, hours, mins) = (minutes / 1440, minutes % 1440 / 60, minutes % 60);
  if days > 0 {
    format!("{days}d {hours}h")
  } else if hours > 0 {
    format!("{hours}h {mins}min")
  } else {
    format!("{mins}min")
  }
}

/// Largura do terminal: `--width`, senão a detectada, senão `COLUMNS`, senão 100.
fn terminal_width(explicit: Option<usize>) -> usize {
  explicit
    .or_else(|| terminal_size::terminal_size().map(|(w, _)| w.0 as usize))
    .or_else(|| std::env::var("COLUMNS").ok().and_then(|c| c.parse().ok()))
    .unwrap_or(100)
}

pub struct BoardOptions<'a> {
  pub project: Option<&'a str>,
  pub authors: Authors,
  pub width: Option<usize>,
  pub window: Option<i64>,
}

/// Visão geral: Estante | Carrinho | Feito (hoje) e, abaixo, o painel de agentes.
pub fn board(db: &Database, options: BoardOptions) -> Result<()> {
  let project = optional_project_id(db, options.project)?.map(|id| db.get_project(id)).transpose()?;
  if let Some(project) = &project {
    println!("{}\n", render::project_summary(project));
  }

  let mut upcoming_soon = arca_core::api::dates_overview(db, Some(arca_core::api::UPCOMING_SOON_DAYS))?.upcoming;
  if let Some(project) = &project {
    upcoming_soon.retain(|item| {
      item.project.as_deref().is_some_and(|name| name.eq_ignore_ascii_case(&project.name))
    });
  }
  render::render_upcoming_strip(&upcoming_soon);

  let (mut shelf, mut cart, mut done) = (Vec::new(), Vec::new(), Vec::new());
  let filter = TaskFilter { project_id: project.as_ref().map(|p| p.id), authors: options.authors };
  let tasks = db.get_tasks_sorted(filter)?;
  let today = dates::today();
  let streaks = db.daily_streaks(&tasks, today)?;
  for task in tasks {
    match task.status {
      Status::Shelf => shelf.push(task),
      Status::Cart => cart.push(task),
      // Concluídas de dias anteriores já foram arquivadas pela virada do dia.
      Status::Done => done.push(task),
    }
  }
  // "Feito hoje" não segue a ordem escolhida.
  done.sort_by_key(|t| (!t.daily, t.id));

  let style = ListStyle {
    show_id: true,
    show_project: project.is_none(),
    show_author: options.authors != Authors::User,
    today,
    streaks,
    lifetime: db.cart_lifetime()?,
    blockers: db.blockers()?,
  };
  render::render_board(&shelf, &cart, &done, db.cart_usage()?, &style, terminal_width(options.width));

  let window = ActiveWindow::load(db, options.window)?;
  let now = dates::now();
  let sessions: Vec<_> = agents::recent_sessions(db, false, now)?.into_iter()
    .filter(|s| project.as_ref().is_none_or(|p| s.project_name.as_deref() == Some(p.name.as_str())))
    .collect();
  if !sessions.is_empty() {
    println!("\n{}", "Agentes".bold());
    render::render_sessions(&sessions, now, window);
  }

  let pending = db.get_suggestions(true)?;
  if !pending.is_empty() {
    println!("\n{}", format!("Sugestões pendentes ({})", pending.len()).bold());
    render::render_suggestions(&pending, now);
    println!("{}", "arca approve <n> / arca reject <n> [-m motivo]".dimmed());
  }
  Ok(())
}

// ---------- Sugestões ----------

pub fn list_suggestions(db: &Database, all: bool) -> Result<()> {
  render::render_suggestions(&db.get_suggestions(!all)?, dates::now());
  Ok(())
}

/// Trilha de auditoria das ações dos agentes pelo MCP, da mais recente para a mais antiga.
pub fn agent_log(db: &Database, agent: Option<&str>, limit: i64) -> Result<()> {
  let author = agent.map(agents::agent_author);
  let actions = db.get_agent_actions(author.as_deref(), limit.clamp(1, 1000))?;
  if actions.is_empty() {
    println!("{}", "Nenhuma ação de agente registrada.".dimmed());
    return Ok(());
  }
  for action in actions {
    let mark = if action.ok { "ok".green() } else { "recusada".red() };
    let task = action.task_id.map(|id| format!(" #{id}")).unwrap_or_default();
    println!("{} {} {}{} {}  {}", action.at.dimmed(), render::agent_display(&action.agent).yellow(),
      action.tool.bold(), task.purple(), action.summary, mark);
  }
  Ok(())
}

pub fn approve(db: &Database, id: i64) -> Result<()> {
  let suggestion = suggestions::approve(db, id)?;
  println!("{} {} #{} {}", "Aprovada:".green(), suggestions::describe(&suggestion), suggestion.task_id, suggestion.task_title);
  Ok(())
}

pub fn reject(db: &Database, id: i64, reason: Option<&str>) -> Result<()> {
  let suggestion = suggestions::reject(db, id, reason)?;
  println!("{} {} #{} {}", "Rejeitada:".red(), suggestions::describe(&suggestion), suggestion.task_id, suggestion.task_title);
  Ok(())
}

// ---------- Decisões ----------

pub fn decisions_list(db: &Database, project: Option<&str>, include_all: bool) -> Result<()> {
  let project_id = optional_project_id(db, project)?;
  let state = (!include_all).then_some(decisions::DecisionState::Pending);
  let list = db.list_decisions(project_id, state)?;
  if list.is_empty() {
    println!("{}", if include_all { "Nenhuma decisão registrada." } else { "Nenhuma decisão pendente." }.dimmed());
    return Ok(());
  }
  for d in list {
    let state_tag = match d.state {
      decisions::DecisionState::Pending => "PENDENTE".yellow(),
      decisions::DecisionState::Decided => "DECIDIDA".green(),
      decisions::DecisionState::Cancelled => "CANCELADA".dimmed(),
    };
    let kind_tag = match d.kind {
      decisions::DecisionKind::Approval => "aprovação".cyan(),
      decisions::DecisionKind::Alternatives => if d.allow_multiple { "múltipla escolha".cyan() } else { "alternativas".cyan() },
    };
    let mut extras = Vec::new();
    if let Some(p) = &d.project_name { extras.push(format!("@{p}").magenta().to_string()); }
    if let Some(tid) = d.task_id { extras.push(format!("tarefa #{tid}").dimmed().to_string()); }
    if d.attachment_count > 0 { extras.push(format!("{} anexo(s)", d.attachment_count).blue().to_string()); }
    let extra_str = if extras.is_empty() { String::new() } else { format!(" · {}", extras.join(" · ")) };
    println!("{} [{}] {} ({}){}", format!("#{}", d.id).purple(), state_tag, d.title, kind_tag, extra_str);
  }
  Ok(())
}

pub fn decision_show(db: &Database, id: i64) -> Result<()> {
  let d = db.get_decision(id)?;
  let atts = db.get_decision_attachments(id)?;
  println!("{} {}", format!("#{}", d.id).purple(), d.title.bold());
  println!("Estado: {} · Tipo: {} · Autor: {}", d.state.as_str(), d.kind.as_str(), d.created_by);
  if let Some(p) = &d.project_name { println!("Projeto: @{p}"); }
  if let Some(tid) = d.task_id {
    println!("Tarefa: #{tid}{}", d.task_title.as_deref().map(|t| format!(" — {t}")).unwrap_or_default());
  }
  if let Some(ctx) = &d.context {
    println!("\n{ctx}");
  }
  if d.kind == decisions::DecisionKind::Alternatives && !d.options.is_empty() {
    println!("\nAlternativas{}:", if d.allow_multiple { " (múltipla escolha)" } else { "" });
    for o in &d.options {
      let chosen = if d.selected_options.contains(&o.id) { "✓ ".green().to_string() } else { "  ".to_string() };
      let rec = if o.recommended { format!(" {}", "(recomendada)".green()) } else { String::new() };
      println!("{chosen}[{}] {}{rec}", o.id.cyan(), o.label);
      if let Some(desc) = &o.description {
        println!("    {}", desc.dimmed());
      }
    }
  }
  if let Some(approved) = d.approved {
    println!("\nResposta: {}", if approved { "APROVADA".green() } else { "REJEITADA".red() });
  }
  if let Some(notes) = &d.notes {
    println!("\nAnotações:\n{notes}");
  }
  if !atts.is_empty() {
    println!("\nAnexos:");
    for a in atts {
      let label = a.label.as_deref().unwrap_or("sem rótulo");
      match a.kind {
        decisions::AttachmentKind::Mermaid => println!("  - [Mermaid] {label} ({} bytes)", a.content_text.as_deref().map_or(0, str::len)),
        decisions::AttachmentKind::Image => println!("  - [Imagem {}] {label} ({} bytes)", a.mime_type.as_deref().unwrap_or("?"), a.content_blob.as_ref().map_or(0, Vec::len)),
      }
    }
  }
  Ok(())
}

pub fn decision_decide(db: &Database, id: i64, approve: bool, reject: bool, options: Vec<String>, notes: Option<&str>) -> Result<()> {
  let approved = if approve { Some(true) } else if reject { Some(false) } else { None };
  let d = db.resolve_decision(id, &decisions::DecisionResolution {
    selected_options: options,
    approved,
    notes: notes.map(str::to_string),
  })?;
  println!("{} #{} {}", "Decisão registrada:".green(), d.id, d.title);
  Ok(())
}

pub fn decision_reopen(db: &Database, id: i64) -> Result<()> {
  let d = db.reopen_decision(id)?;
  println!("{} #{} {}", "Decisão reaberta:".yellow(), d.id, d.title);
  Ok(())
}

pub fn config_active_window(db: &Database, minutes: Option<i64>) -> Result<()> {
  if let Some(m) = minutes {
    agents::set_global_window(db, m)?;
  }
  println!("active-window = {} min", agents::global_window(db)?);
  Ok(())
}

pub fn config_private_default(db: &Database, enabled: Option<bool>) -> Result<()> {
  if let Some(value) = enabled {
    db.set_private_by_default(value)?;
  }
  let current = db.private_by_default()?;
  println!("private-default = {}", if current { "on" } else { "off" });
  Ok(())
}

pub fn config_sort(db: &Database, sort: Option<TaskSort>) -> Result<()> {
  if let Some(sort) = sort {
    db.set_task_sort(sort)?;
  }
  println!("sort = {}", db.task_sort()?.as_str());
  Ok(())
}

pub fn config_review_weeks(db: &Database, weeks: Option<i64>) -> Result<()> {
  if let Some(weeks) = weeks {
    db.set_review_weeks(weeks)?;
  }
  println!("review-weeks = {}", db.review_weeks()?);
  Ok(())
}

pub fn config_cart_limit(db: &Database, limit: Option<Option<i64>>) -> Result<()> {
  if let Some(limit) = limit {
    db.set_cart_limit(limit)?;
  }
  println!("cart-limit = {}", db.cart_limit()?.map_or("none".to_string(), |n| n.to_string()));
  Ok(())
}

pub fn config_cart_lifetime(db: &Database, days: Option<Option<i64>>) -> Result<()> {
  if let Some(days) = days {
    db.set_cart_lifetime(days)?;
  }
  println!("cart-lifetime = {}", db.cart_lifetime()?.map_or("none".to_string(), |l| format!("{} d", l.days)));
  Ok(())
}

pub fn config_cart_auto_return(db: &Database, enabled: Option<bool>) -> Result<()> {
  let notice = match enabled {
    Some(value) => arca_core::api::set_cart_auto_return(db, value)?,
    None => None,
  };
  println!("cart-auto-return = {}", if db.cart_auto_return()? { "on" } else { "off" });
  if let Some(notice) = notice {
    println!("{notice}");
  }
  Ok(())
}

// ---------- Sincronização ----------

fn print_qr(text: &str) -> Result<()> {
  use qrcode::render::unicode::Dense1x2;
  let code = qrcode::QrCode::new(text.as_bytes())?;
  // Cores invertidas: em terminal escuro, o "claro" precisa ser o fundo do QR.
  let image = code.render::<Dense1x2>()
    .dark_color(Dense1x2::Light)
    .light_color(Dense1x2::Dark)
    .quiet_zone(true)
    .build();
  println!("{image}");
  Ok(())
}

/// Servidor de sincronização na rede de casa. Mostra o QR code de pareamento e fica no ar até Ctrl+C.
pub fn serve(db: Database, bind: &str, port: u16, show_qr: bool) -> Result<()> {
  use arca_core::net::server::{self, Event};
  use std::sync::atomic::AtomicBool;
  use std::sync::Arc;

  let pairing = server::pairing(&db, port)?;
  if pairing.urls.is_empty() {
    eprintln!("{}", "Nenhum endereço de rede local encontrado; o celular não vai achar este PC.".yellow());
  }
  println!("{} {} {}", "Arca sync".bold(), pairing.name.magenta(), format!("({})", pairing.device).dimmed());
  for url in &pairing.urls {
    println!("  {url}");
  }
  if show_qr {
    println!("\nLeia este QR code no app do celular para parear:");
    print_qr(&pairing.to_json())?;
  }
  println!("Código de pareamento (para `arca sync pair` em outro PC):\n{}\n", pairing.to_json().dimmed());
  println!("{}", "Ctrl+C para parar. No primeiro uso, o Windows pode pedir para liberar o firewall.".dimmed());

  let stop = Arc::new(AtomicBool::new(false));
  server::serve(db, bind, port, stop, |event| {
    let time = dates::now().format("%H:%M:%S").to_string().dimmed();
    match event {
      Event::Pushed { client, name, report } => println!("{time} {} recebidas de {} ({} aplicadas, {} ignoradas, {} apagadas)",
        "↓".green(), name.unwrap_or_else(|| short_device(&client)), report.applied, report.skipped, report.deleted),
      Event::Pulled { client, name, rows } => println!("{time} {} {rows} linha(s) enviadas para {}", "↑".cyan(), name.unwrap_or_else(|| short_device(&client))),
      Event::Rejected { reason } => println!("{time} {} {reason}", "✗".red()),
    }
  })
}

fn short_device(device: &str) -> String {
  device.chars().take(8).collect()
}

/// Pareia com um servidor a partir do código (o JSON do QR), ou de `@arquivo`.
pub fn sync_pair(db: &Database, code: &str) -> Result<()> {
  let text = match code.strip_prefix('@') {
    Some(path) => std::fs::read_to_string(path).with_context(|| format!("Não consegui ler {path}"))?,
    None => code.to_string(),
  };
  let pairing = arca_core::net::Pairing::from_json(&text)?;
  let peer = arca_core::net::client::pair(db, &pairing)?;
  println!("Pareado com {} ({}).", peer.name.magenta(), peer.url.split_whitespace().next().unwrap_or(""));
  sync_now(db)
}

/// Sincroniza com todos os servidores pareados.
pub fn sync_now(db: &Database) -> Result<()> {
  let peers = arca_core::sync::peers(db)?;
  if peers.is_empty() {
    bail!("Nenhum servidor pareado. Rode `arca serve` no PC e use `arca sync pair <código>`.");
  }
  let mut failed = false;
  for peer in peers {
    match arca_core::net::client::sync_with(db, &peer) {
      Ok(report) => println!("{} {}: enviadas {} (aplicadas {}), recebidas {} (aplicadas {}, apagadas {}, arquivadas {})",
        "✓".green(), peer.name.magenta(),
        report.pushed.applied + report.pushed.skipped, report.pushed.applied,
        report.pulled.applied + report.pulled.skipped, report.pulled.applied, report.pulled.deleted, report.pulled.archived),
      Err(error) => {
        failed = true;
        eprintln!("{} {}: {error:#}", "✗".red(), peer.name.magenta());
      }
    }
  }
  if failed {
    bail!("Alguma sincronização falhou");
  }
  Ok(())
}

pub fn sync_peers(db: &Database) -> Result<()> {
  let peers = arca_core::sync::peers(db)?;
  if peers.is_empty() {
    println!("{}", "Nenhum servidor pareado.".dimmed());
  }
  for peer in peers {
    println!("{} {}  {}  última sincronização: {}",
      peer.name.magenta(), short_device(&peer.device).dimmed(),
      peer.url.split_whitespace().next().unwrap_or(""),
      peer.last_synced_at.as_deref().unwrap_or("nunca"));
  }
  Ok(())
}

pub fn sync_unpair(db: &Database, who: &str) -> Result<()> {
  let peer = arca_core::sync::peers(db)?.into_iter()
    .find(|p| p.device == who || p.device.starts_with(who) || p.name.eq_ignore_ascii_case(who))
    .with_context(|| format!("Nenhum servidor pareado chamado '{who}' (veja `arca sync peers`)"))?;
  arca_core::sync::remove_peer(db, &peer.device)?;
  println!("Pareamento com {} removido.", peer.name);
  Ok(())
}

pub fn sync_rotate_token(db: &Database) -> Result<()> {
  arca_core::sync::rotate_server_token(db)?;
  println!("Token trocado: os aparelhos pareados com este PC precisam parear de novo.");
  Ok(())
}

// ---------- Aniversários ----------

pub fn birthday_list(db: &Database, group: Option<&str>, by_date: bool) -> Result<()> {
  let mut items = arca_core::api::birthdays(db)?;
  if let Some(group) = group {
    let target = group.trim().to_lowercase();
    items.retain(|b| b.group.to_lowercase() == target);
  }
  render::render_birthdays(&items, by_date);
  Ok(())
}

pub struct BirthdayAddOptions<'a> {
  pub name: &'a str,
  pub date: &'a str,
  pub group: Option<&'a str>,
  pub note: Option<&'a str>,
}

pub fn birthday_add(db: &Database, options: BirthdayAddOptions) -> Result<()> {
  let (month, day, year) = dates::parse_birthday_date(options.date, dates::today())?;
  let id = arca_core::api::add_birthday(db, &arca_core::api::BirthdayInput {
    name: options.name.to_string(),
    group: options.group.map(str::to_string),
    month,
    day,
    year,
    note: options.note.map(str::to_string),
  })?;
  let b = db.get_birthday(id)?;
  println!("Aniversário #{id} de {} ({:02}/{:02}) adicionado ao grupo '{}'.", b.name, b.day, b.month, b.group);
  Ok(())
}

pub struct BirthdayEditOptions<'a> {
  pub name: Option<&'a str>,
  pub date: Option<&'a str>,
  pub group: Option<&'a str>,
  pub year: Option<&'a str>,
  pub note: Option<&'a str>,
}

fn parse_clearable_opt(value: Option<&str>) -> Option<String> {
  value.map(|v| if v.eq_ignore_ascii_case("none") { String::new() } else { v.to_string() })
}

pub fn birthday_edit(db: &Database, id: i64, options: BirthdayEditOptions) -> Result<()> {
  let parsed = options.date.map(|d| dates::parse_birthday_date(d, dates::today())).transpose()?;
  let year = match options.year {
    Some(v) if v.eq_ignore_ascii_case("none") => Some(0),
    Some(v) => Some(v.parse::<i32>().with_context(|| format!("Ano inválido: '{v}'"))?),
    None => parsed.and_then(|(_, _, y)| y),
  };
  arca_core::api::edit_birthday(db, id, &arca_core::api::BirthdayChanges {
    name: options.name.map(str::to_string),
    group: parse_clearable_opt(options.group),
    month: parsed.map(|(m, _, _)| m),
    day: parsed.map(|(_, d, _)| d),
    year,
    note: parse_clearable_opt(options.note),
  })?;
  println!("Aniversário #{id} atualizado.");
  Ok(())
}

pub fn birthday_delete(db: &Database, id: i64) -> Result<()> {
  let b = db.get_birthday(id)?;
  arca_core::api::delete_birthday(db, id)?;
  println!("Aniversário removido: {}", b.name);
  Ok(())
}

// ---------- Datas ----------

#[derive(Default)]
pub struct DatesListOptions<'a> {
  pub days: Option<i64>,
  pub project: Option<&'a str>,
  pub only_events: bool,
}

pub fn dates_list(db: &Database, options: DatesListOptions) -> Result<()> {
  let mut items = arca_core::api::dates_overview(db, options.days)?.upcoming;
  if options.only_events {
    items.retain(|i| i.kind == arca_core::api::UpcomingKind::Event);
  }
  if let Some(proj) = options.project {
    let target = proj.trim();
    items.retain(|i| i.project.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(target)));
  }
  render::render_upcoming(&items);
  Ok(())
}

pub struct TrackedDateAddOptions<'a> {
  pub title: &'a str,
  pub date: &'a str,
  pub project: Option<&'a str>,
  pub note: Option<&'a str>,
}

pub fn dates_add(db: &Database, options: TrackedDateAddOptions) -> Result<()> {
  let id = arca_core::api::add_tracked_date(db, &arca_core::api::TrackedDateInput {
    title: options.title.to_string(),
    date: options.date.to_string(),
    project: options.project.map(str::to_string),
    note: options.note.map(str::to_string),
  })?;
  let item = db.get_tracked_date(id)?;
  println!("Data #{id} salva: {} ({})", item.title, item.target_date.format("%d/%m/%Y"));
  Ok(())
}

pub struct TrackedDateEditOptions<'a> {
  pub title: Option<&'a str>,
  pub date: Option<&'a str>,
  pub project: Option<&'a str>,
  pub note: Option<&'a str>,
}

pub fn dates_edit(db: &Database, id: i64, options: TrackedDateEditOptions) -> Result<()> {
  arca_core::api::edit_tracked_date(db, id, &arca_core::api::TrackedDateChanges {
    title: options.title.map(str::to_string),
    date: options.date.map(str::to_string),
    project: parse_clearable_opt(options.project),
    note: parse_clearable_opt(options.note),
  })?;
  println!("Data #{id} atualizada.");
  Ok(())
}

pub fn dates_delete(db: &Database, id: i64) -> Result<()> {
  let item = db.get_tracked_date(id)?;
  arca_core::api::delete_tracked_date(db, id)?;
  println!("Data removida: {}", item.title);
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn positions_follow_the_user_view() {
    let db = Database::open_in_memory().unwrap();
    for (title, status, by) in [
      ("a", Status::Cart, USER), ("agente", Status::Cart, "agent:x"), ("b", Status::Shelf, USER), ("c", Status::Cart, USER),
    ] {
      db.add_task(NewTask { title, daily: false, status, due_date: None, project_id: None, created_by: by, ..Default::default() }).unwrap();
    }
    assert_eq!(resolve(&db, Target::Position(1), Place::Cart, None).unwrap().title, "c");
    assert_eq!(resolve(&db, Target::Position(0), Place::Shelf, None).unwrap().title, "b");
    assert!(resolve(&db, Target::Position(2), Place::Cart, None).is_err());
  }

  /// `done N`, `take N` e `put-back N` agem na tarefa que o `list` mostra na posição N.
  #[test]
  fn positions_match_the_list_in_every_sort() {
    for (sort, cart, shelf) in [
      (TaskSort::Oldest, ["diária", "feita", "y", "z", "x"], ["n", "m"]),
      (TaskSort::Newest, ["diária", "x", "y", "z", "feita"], ["m", "n"]),
      (TaskSort::Due, ["diária", "z", "x", "y", "feita"], ["n", "m"]),
    ] {
      let db = Database::open_in_memory().unwrap();
      db.set_task_sort(sort).unwrap();
      for (title, status, day, due, daily) in [
        ("x", Status::Cart, 9, Some("2026-12-30"), false),
        ("y", Status::Cart, 5, None, false),
        ("z", Status::Cart, 5, Some("2026-12-24"), false),
        ("feita", Status::Done, 1, None, false),
        ("diária", Status::Cart, 7, None, true),
        ("m", Status::Shelf, 8, None, false),
        ("n", Status::Shelf, 2, Some("2027-01-01"), false),
      ] {
        let id = db.add_task(NewTask { title, daily, status, created_by: USER, ..Default::default() }).unwrap();
        db.conn().execute("UPDATE tasks SET created_at = ?1, due_date = ?2 WHERE task_id = ?3",
          (format!("2026-12-{day:02} 09:00:00"), due, id)).unwrap();
      }
      let listed = |place| {
        let tasks = db.get_tasks_sorted(TaskFilter::default()).unwrap();
        tasks.into_iter().filter(|t| in_place(t, place)).map(|t| t.title).collect::<Vec<_>>()
      };
      assert_eq!(listed(Place::Cart), cart, "{sort:?}");
      assert_eq!(listed(Place::Shelf), shelf, "{sort:?}");
      let status = |title: &str| {
        db.get_tasks(TaskFilter::default()).unwrap().into_iter().find(|t| t.title == title).unwrap().status
      };
      take(&db, Target::Position(1), None).unwrap();
      assert_eq!((status(shelf[1]), status(shelf[0])), (Status::Cart, Status::Shelf), "{sort:?}");
      let now = listed(Place::Cart);
      putback(&db, Target::Position(2), None).unwrap();
      assert_eq!(status(&now[2]), Status::Shelf, "{sort:?}");
      let now = listed(Place::Cart);
      done(&db, Target::Position(1), None).unwrap();
      assert_eq!(status(&now[1]), Status::Done, "{sort:?}");
    }
  }

  #[test]
  fn review_applies_each_answer_and_can_stop_halfway() {
    let db = Database::open_in_memory().unwrap();
    let ids: Vec<i64> = ["manter", "carrinho", "apagar", "desistir de apagar", "sair", "não vista"].into_iter()
      .map(|title| db.add_task(NewTask { title, status: Status::Shelf, created_by: USER, ..Default::default() }).unwrap())
      .collect();
    db.conn().execute("UPDATE tasks SET updated_at = '2020-01-01 10:00:00'", []).unwrap();
    // "x" não é resposta: pergunta de novo. Depois de "sair", o "m" do fim não vale para ninguém.
    review_with(&db, &mut "x\nm\nc\na\ns\na\nn\np\ns\nm\n".as_bytes()).unwrap();
    let left: Vec<i64> = db.review_tasks(dates::today()).unwrap().iter().map(|t| t.id).collect();
    assert_eq!(left, [ids[3], ids[4], ids[5]]);
    assert_eq!(db.get_task(ids[1]).unwrap().status, Status::Cart);
    assert!(db.get_task(ids[2]).is_err());

    // Entrada acaba no meio, inclusive na confirmação: nada é apagado.
    review_with(&db, &mut "a\n".as_bytes()).unwrap();
    assert!(db.get_task(ids[3]).is_ok());
  }
}
