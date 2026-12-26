use crate::agents::{self, Activity, ActiveWindow};
use crate::dates::{self, humanize_ago, humanize_due};
use crate::persistence::{CartLifetime, CartUsage, HistoryEntry, Policy, Project, Session, Status, Suggestion, Task, AGENT_PREFIX};
use crate::suggestions;
use arca_core::links::{self, Blocker, Blockers};
use arca_core::api::{BirthdayView, DueState, UpcomingItemView, UpcomingKind};
use chrono::{NaiveDate, NaiveDateTime};
use colored::{ColoredString, Colorize};
use std::collections::{BTreeMap, HashMap};
use std::io::{self, Write};

/// O que mostrar em cada linha de uma listagem de tarefas.
pub struct ListStyle {
  /// `#id` em vez de `[posição]`.
  pub show_id: bool,
  /// Nome do projeto (desnecessário quando a listagem já é de um projeto).
  pub show_project: bool,
  /// Autor da tarefa (`--agents` / `--only-agents`).
  pub show_author: bool,
  pub today: NaiveDate,
  /// Tempo de vida no carrinho, para marcar as vencidas.
  pub lifetime: Option<CartLifetime>,
  /// Sequência de dias consecutivos concluídos por id de tarefa diária.
  pub streaks: HashMap<i64, u32>,
  pub blockers: Blockers,
}

fn separator() -> ColoredString {
  "·".dimmed()
}

fn join_tags(tags: Vec<ColoredString>) -> String {
  let sep = format!(" {} ", separator());
  tags.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(&sep)
}

fn due_tag(due: NaiveDate, today: NaiveDate) -> ColoredString {
  let text = humanize_due(due, today);
  if due < today {
    text.red()
  } else if due == today {
    text.yellow()
  } else {
    text.blue()
  }
}

/// Etiquetas de uma tarefa: daily, done, prazo, idade, projeto e autor (conforme o estilo).
fn task_tags(task: &Task, style: &ListStyle, show_done: bool) -> Vec<ColoredString> {
  let mut tags = Vec::new();
  if task.daily {
    tags.push("daily".cyan());
    let streak = style.streaks.get(&task.id).copied().unwrap_or(0);
    tags.push(if streak > 0 {
      format!("🔥 {streak}").yellow().bold()
    } else {
      "🔥 0".dimmed()
    });
  } else if let Some(days) = task.repeat_every_days {
    tags.push(format!("a cada {days}d").cyan());
  }
  if show_done && task.status == Status::Done {
    tags.push("done".green());
  }
  if task.status != Status::Done
    && let Some(blocked) = style.blockers.get(&task.id).and_then(|b| links::blocked_label(b))
  {
    tags.push(blocked.yellow());
  }
  if let Some(due) = task.due_date {
    tags.push(due_tag(due, style.today));
  }
  if let Some(expired) = style.lifetime.and_then(|l| l.expired_label(task, style.today)) {
    tags.push(expired.red().bold());
  }
  if let Some(age) = task.age_label(style.today) {
    tags.push(format!("criada {age}").dimmed());
  }
  if style.show_project && let Some(project) = &task.project_name {
    tags.push(format!("@{project}").magenta());
  }
  if style.show_author && task.is_from_agent() {
    tags.push(task.created_by.as_str().yellow());
  }
  tags
}

fn render_list(tasks: &[Task], style: &ListStyle) {
  if tasks.is_empty() {
    println!("{}", "Empty".red());
    return;
  }

  let stdout = io::stdout();
  let mut handle = io::BufWriter::new(stdout.lock());

  for (index, task) in tasks.iter().enumerate() {
    let marker = if style.show_id { format!("#{}", task.id) } else { format!("[{index}]") };

    let tags = task_tags(task, style, true);

    let line = format!("{} {}  {}", marker.purple(), task.title, join_tags(tags));
    writeln!(handle, "{}", line.trim_end()).unwrap();
  }

  handle.flush().unwrap();
}

pub fn render_cart(tasks: &[Task], style: &ListStyle) {
  println!("Cart");
  render_list(tasks, style);
}

pub fn render_shelf(tasks: &[Task], style: &ListStyle) {
  println!("Shelf");
  render_list(tasks, style);
}

pub fn render_all(cart: &[Task], shelf: &[Task], style: &ListStyle) {
  render_cart(cart, style);
  println!();
  render_shelf(shelf, style);
}

/// Imprime um texto de várias linhas recuado, para não se confundir com a lista em volta.
fn print_indented(text: &str) {
  for line in text.lines() {
    println!("    {line}");
  }
}

/// Uma tarefa com as notas inteiras e o que a bloqueia (`arca show`).
pub fn render_task(task: &Task, blockers: &[Blocker], today: NaiveDate) {
  let place = match task.status {
    Status::Shelf => "estante",
    Status::Cart => "carrinho",
    Status::Done => "concluída",
  };
  println!("{} {}", format!("#{}", task.id).purple(), task.title.bold());
  println!("  {} {place}", "onde:".dimmed());
  if let Some(project) = &task.project_name {
    println!("  {} {project}", "projeto:".dimmed());
  }
  if let Some(due) = task.due_date {
    println!("  {} {due} ({})", "prazo:".dimmed(), humanize_due(due, today));
  }
  if task.daily {
    println!("  {} diária", "repete:".dimmed());
  } else if let Some(days) = task.repeat_every_days {
    println!("  {} a cada {days} dias", "repete:".dimmed());
  }
  if task.created_by != crate::persistence::USER {
    println!("  {} {}", "criada por:".dimmed(), agent_display(&task.created_by));
  }
  for blocker in blockers {
    let done = if blocker.done { " (concluída)" } else { "" };
    println!("  {} #{} {}{}", "bloqueada por:".dimmed(), blocker.id, blocker.title, done.dimmed());
  }
  match &task.notes {
    Some(notes) => {
      println!("  {}", "notas:".dimmed());
      print_indented(notes);
    }
    None => println!("  {}", "sem notas".dimmed()),
  }
}

/// Uma tarefa da revisão da estante, com o que ajuda a decidir.
pub fn render_review_task(task: &Task, today: NaiveDate) {
  let mut tags = vec![arca_core::api::idle_label(task, today).dimmed()];
  if let Some(project) = &task.project_name {
    tags.push(format!("@{project}").magenta());
  }
  if let Some(due) = task.due_date {
    tags.push(format!("prazo {due}").blue());
  }
  if task.created_by != crate::persistence::USER {
    tags.push(agent_display(&task.created_by).yellow());
  }
  println!("{} {}  {}", format!("#{}", task.id).purple(), task.title, join_tags(tags));
  if let Some(notes) = &task.notes {
    print_indented(notes);
  }
}

pub fn render_history(entries: &[HistoryEntry]) {
  println!("History");
  if entries.is_empty() {
    println!("{}", "Empty".red());
    return;
  }

  for entry in entries {
    let mut tags = vec!["done".green()];
    if entry.daily {
      tags.insert(0, "daily".cyan());
    } else if let Some(days) = entry.repeat_every_days {
      tags.insert(0, format!("a cada {days}d").cyan());
    }
    if let Some(project) = &entry.project_name {
      tags.push(format!("@{project}").magenta());
    }
    if let Some(due) = entry.due_date {
      tags.push(format!("prazo {due}").blue());
    }
    if entry.created_by != crate::persistence::USER {
      tags.push(entry.created_by.as_str().yellow());
    }

    println!("{} {} {}  {}",
      format!("#{}", entry.id).purple(),
      format!("{}:", entry.date).yellow(),
      entry.title,
      join_tags(tags),
    );
    if let Some(notes) = &entry.notes {
      print_indented(notes);
    }
  }
}

fn policy_tag(policy: Policy) -> ColoredString {
  format!("[{}]", policy.as_str()).dimmed()
}

pub fn project_summary(project: &Project) -> String {
  let window = project.active_window
    .map(|m| format!(" {}", format!("[janela {m} min]").dimmed()))
    .unwrap_or_default();
  let muted = if project.muted { format!(" {}", "[silenciado]".dimmed()) } else { String::new() };
  let private = if project.private { format!(" {}", "[privado]".yellow()) } else { String::new() };
  format!("{} {}{}{}{}  estante {} {} carrinho {} {} feitas {}",
    project.name.magenta().bold(),
    policy_tag(project.policy),
    window,
    muted,
    private,
    project.shelf, separator(), project.cart, separator(), project.done,
  )
}

pub fn render_projects(projects: &[Project]) {
  if projects.is_empty() {
    println!("{}", "Nenhum projeto. Crie um com `arca project add <nome>`.".dimmed());
    return;
  }
  for project in projects {
    println!("{}", project_summary(project));
    for folder in &project.folders {
      println!("  {}", folder.dimmed());
    }
  }
}

/// Como uma sessão aparece no painel de atividade.
pub fn session_label(session: &Session, now: NaiveDateTime, window: ActiveWindow) -> ColoredString {
  match agents::activity(session, now, window) {
    Activity::Working => "trabalhando".green().bold(),
    Activity::PossiblyStopped => "possivelmente parada".yellow(),
    Activity::Waiting => "esperando você".cyan().bold(),
    Activity::Ended => "encerrada".dimmed(),
  }
}

/// `mcp:claude-code:1234` → `mcp 1234`; `manual:...` → `manual`; UUIDs → primeiros 8 caracteres.
fn short_session_id(id: &str) -> String {
  if let Some(rest) = id.strip_prefix("mcp:") {
    return format!("mcp {}", rest.rsplit(':').next().unwrap_or(rest));
  }
  if id.starts_with("manual:") {
    return "manual".to_string();
  }
  id.chars().take(8).collect()
}

pub fn render_sessions(sessions: &[Session], now: NaiveDateTime, window: ActiveWindow) {
  if sessions.is_empty() {
    println!("{}", "Nenhuma sessão de agente registrada.".dimmed());
    return;
  }

  // Agrupa por projeto mantendo a ordem (mais recente primeiro).
  let mut groups: Vec<(Option<String>, Vec<&Session>)> = Vec::new();
  for session in sessions {
    match groups.iter_mut().find(|(name, _)| *name == session.project_name) {
      Some((_, list)) => list.push(session),
      None => groups.push((session.project_name.clone(), vec![session])),
    }
  }

  for (name, list) in groups {
    match name {
      Some(name) => println!("{}", name.magenta().bold()),
      None => println!("{}", "(sem projeto)".dimmed()),
    }
    for session in list {
      let ago = dates::parse_datetime(&session.last_seen_at)
        .map(|t| humanize_ago(t, now))
        .unwrap_or_else(|| session.last_seen_at.clone());
      let short_id = short_session_id(&session.session_id);
      let mut line = format!("  {} {}  {} {} última atividade {}",
        session.agent.yellow(),
        short_id.dimmed(),
        session_label(session, now, window),
        separator(),
        ago,
      );
      if let (Some(id), Some(title)) = (session.task_id, &session.task_title) {
        line.push_str(&format!(" {} em {} {}", separator(), format!("#{id}").purple(), title));
      }
      if session.project_name.is_none() {
        let origin = agents::origin(&session.session_id, &session.cwd);
        line.push_str(&format!(" {} {}", separator(), origin.dimmed()));
      }
      if let Some(url) = &session.remote_url {
        line.push_str(&format!(" {} {}", separator(), url.blue()));
      }
      println!("{line}");
    }
  }
}

// ---------- Sugestões ----------

pub fn agent_display(created_by: &str) -> &str {
  created_by.strip_prefix(AGENT_PREFIX).unwrap_or(created_by)
}

pub fn render_suggestions(suggestions: &[Suggestion], now: NaiveDateTime) {
  if suggestions.is_empty() {
    println!("{}", "Nenhuma sugestão pendente.".dimmed());
    return;
  }
  for suggestion in suggestions {
    let ago = dates::parse_datetime(&suggestion.created_at)
      .map(|t| humanize_ago(t, now))
      .unwrap_or_else(|| suggestion.created_at.clone());
    let state = match suggestion.state {
      crate::persistence::SuggestionState::Pending => "".normal(),
      crate::persistence::SuggestionState::Approved => " aprovada".green(),
      crate::persistence::SuggestionState::Rejected => " rejeitada".red(),
    };
    println!("{} {} propõe {} {} {}  {}{}",
      format!("[{}]", suggestion.id).purple(),
      agent_display(&suggestion.created_by).yellow(),
      suggestions::describe(suggestion).bold(),
      format!("#{}", suggestion.task_id).purple(),
      suggestion.task_title,
      ago.dimmed(),
      state,
    );
    if let Some(reason) = &suggestion.reason {
      println!("    {} {}", "motivo:".dimmed(), reason);
    }
    if let Some(reason) = &suggestion.rejection_reason {
      println!("    {} {}", "rejeitada porque:".dimmed(), reason);
    }
    if let Some(notes) = suggestions::proposed_notes(suggestion) {
      println!("    {}", "notas propostas:".dimmed());
      print_indented(notes);
    }
  }
}

// ---------- Board ----------

/// Uma linha já colorida e a largura que ela ocupa na tela (sem os códigos ANSI).
struct Cell {
  text: String,
  width: usize,
}

impl Cell {
  fn blank() -> Self {
    Cell { text: String::new(), width: 0 }
  }

  fn padded(&self, width: usize) -> String {
    format!("{}{}", self.text, " ".repeat(width.saturating_sub(self.width)))
  }
}

fn text_width(s: &str) -> usize {
  s.chars().map(|c| if (c as u32) >= 0x1F300 { 2 } else { 1 }).sum()
}

/// Quebra por palavras; palavras maiores que a linha são cortadas.
fn wrap(text: &str, width: usize) -> Vec<String> {
  let width = width.max(1);
  let mut lines = Vec::new();
  let mut current = String::new();

  for word in text.split_whitespace() {
    let mut word = word.to_string();
    while text_width(&word) > width {
      if !current.is_empty() {
        lines.push(std::mem::take(&mut current));
      }
      lines.push(word.chars().take(width).collect());
      word = word.chars().skip(width).collect();
    }
    if word.is_empty() {
      continue;
    }
    if current.is_empty() {
      current = word;
    } else if text_width(&current) + 1 + text_width(&word) <= width {
      current.push(' ');
      current.push_str(&word);
    } else {
      lines.push(std::mem::replace(&mut current, word));
    }
  }
  if !current.is_empty() || lines.is_empty() {
    lines.push(current);
  }
  lines
}

fn card(task: &Task, style: &ListStyle, width: usize) -> Vec<Cell> {
  let marker = format!("#{}", task.id);
  let indent = text_width(&marker) + 1;
  let inner = width.saturating_sub(indent).max(1);

  let mut cells = Vec::new();
  for (i, line) in wrap(&task.title, inner).into_iter().enumerate() {
    let prefix = if i == 0 { marker.purple().to_string() } else { " ".repeat(text_width(&marker)) };
    cells.push(Cell { width: indent + text_width(&line), text: format!("{prefix} {line}") });
  }

  // Etiquetas na linha de baixo, quebrando quando não cabem.
  let mut line = String::new();
  let mut line_width = 0;
  for tag in task_tags(task, style, false) {
    let tag_width = text_width(&tag);
    if line_width > 0 && line_width + 3 + tag_width > inner {
      cells.push(Cell { text: format!("{}{line}", " ".repeat(indent)), width: indent + line_width });
      line.clear();
      line_width = 0;
    }
    if line_width > 0 {
      line.push_str(&format!(" {} ", separator()));
      line_width += 3;
    }
    line.push_str(&tag.to_string());
    line_width += tag_width;
  }
  if line_width > 0 {
    cells.push(Cell { text: format!("{}{line}", " ".repeat(indent)), width: indent + line_width });
  }
  cells
}

/// Contagem no cabeçalho. Com limite, é a do carrinho inteiro (`5/7`), mesmo com o board filtrado.
fn board_header(title: &str, shown: usize, usage: Option<CartUsage>) -> Cell {
  let (header, over) = match usage {
    Some(usage @ CartUsage { count, limit: Some(limit) }) => (format!("{title} ({count}/{limit})"), usage.is_over()),
    _ => (format!("{title} ({shown})"), false),
  };
  let text = if over { header.as_str().red().bold() } else { header.as_str().bold() };
  Cell { width: text_width(&header), text: text.to_string() }
}

fn board_column(title: &str, tasks: &[Task], usage: Option<CartUsage>, style: &ListStyle, width: usize) -> Vec<Cell> {
  let mut cells = vec![
    board_header(title, tasks.len(), usage),
    Cell { width, text: "─".repeat(width).dimmed().to_string() },
  ];
  if tasks.is_empty() {
    cells.push(Cell { width: 5, text: "vazio".dimmed().to_string() });
  }
  for task in tasks {
    cells.extend(card(task, style, width));
  }
  cells
}

/// Estante | Carrinho | Feito (hoje). Em telas estreitas (ex.: Termux) as colunas ficam empilhadas.
pub fn render_board(shelf: &[Task], cart: &[Task], done: &[Task], usage: CartUsage, style: &ListStyle, total_width: usize) {
  const GAP: &str = " │ ";
  const MIN_SIDE_BY_SIDE: usize = 72;
  let titles = [("Estante", None), ("Carrinho", Some(usage)), ("Feito hoje", None)];
  let lists = [shelf, cart, done];

  if total_width < MIN_SIDE_BY_SIDE {
    let width = total_width.max(20);
    for (i, ((title, usage), tasks)) in titles.iter().zip(lists).enumerate() {
      if i > 0 {
        println!();
      }
      for cell in board_column(title, tasks, *usage, style, width) {
        println!("{}", cell.text);
      }
    }
    return;
  }

  let width = (total_width - 2 * text_width(GAP)) / 3;
  let mut columns: Vec<Vec<Cell>> = titles.iter().zip(lists)
    .map(|((title, usage), tasks)| board_column(title, tasks, *usage, style, width))
    .collect();
  let rows = columns.iter().map(Vec::len).max().unwrap_or(0);
  for column in &mut columns {
    column.resize_with(rows, Cell::blank);
  }

  let gap = GAP.dimmed().to_string();
  for row in 0..rows {
    let line = columns.iter()
      .map(|column| column[row].padded(width))
      .collect::<Vec<_>>()
      .join(&gap);
    println!("{}", line.trim_end());
  }
}

// ---------- Aniversários ----------

fn upcoming_due_tag(state: DueState, days_until: i64, label: &str) -> ColoredString {
  match state {
    DueState::Overdue => label.red().bold(),
    DueState::Today => label.yellow().bold(),
    DueState::Upcoming if days_until <= 7 => label.yellow(),
    DueState::Upcoming => label.normal(),
  }
}

fn birthday_due_tag(b: &BirthdayView) -> ColoredString {
  match b.due_state {
    DueState::Today => b.due_label.as_str().green().bold(),
    DueState::Overdue => b.due_label.as_str().red().bold(),
    DueState::Upcoming if b.days_until <= 7 => b.due_label.as_str().yellow(),
    DueState::Upcoming => b.due_label.as_str().blue(),
  }
}

fn format_birthday_line(b: &BirthdayView, show_group: bool) -> String {
  let mut tags: Vec<ColoredString> = vec![b.date_label.as_str().normal()];
  if let Some(age) = b.turning_age {
    tags.push(format!("faz {age} anos").cyan());
  }
  tags.push(birthday_due_tag(b));
  if show_group {
    tags.push(format!("[{}]", b.group).magenta());
  }
  if let Some(note) = &b.note {
    tags.push(note.as_str().dimmed());
  }
  format!("{} {}  {}", format!("#{}", b.id).purple(), b.name, join_tags(tags))
}

pub fn render_birthdays(items: &[BirthdayView], by_date: bool) {
  if items.is_empty() {
    println!("{}", "Nenhum aniversário cadastrado. Use `arca birthday add <nome> <DD/MM>`.".dimmed());
    return;
  }

  if by_date {
    for b in items {
      println!("{}", format_birthday_line(b, true));
    }
    return;
  }

  let mut groups: BTreeMap<&str, Vec<&BirthdayView>> = BTreeMap::new();
  for b in items {
    groups.entry(b.group.as_str()).or_default().push(b);
  }
  for (i, (group, people)) in groups.into_iter().enumerate() {
    if i > 0 {
      println!();
    }
    println!("{} {}", group.magenta().bold(), format!("({})", people.len()).dimmed());
    for b in people {
      println!("  {}", format_birthday_line(b, false));
    }
  }
}

// ---------- Datas ----------

pub fn render_upcoming_strip(items: &[UpcomingItemView]) {
  if items.is_empty() {
    return;
  }
  println!("{}", format!("Próximas datas ({})", items.len()).bold());
  for item in items {
    let kind = match item.kind {
      UpcomingKind::Event => "evento".cyan(),
      UpcomingKind::Task => "tarefa".blue(),
      UpcomingKind::Birthday => "aniversário".magenta(),
    };
    let due = upcoming_due_tag(item.due_state, item.days_until, &item.due_label);
    let mut detail = Vec::new();
    detail.push(due);
    detail.push(kind);
    if let Some(proj) = &item.project {
      detail.push(format!("+{proj}").green());
    } else if let Some(group) = &item.group {
      detail.push(group.as_str().magenta());
    }
    detail.push(item.date_label.as_str().dimmed());
    println!("  • {}  {}", item.title, join_tags(detail));
  }
  println!();
}

pub fn render_upcoming(items: &[UpcomingItemView]) {
  if items.is_empty() {
    println!("{}", "Nenhuma data próxima. Use `arca dates add <título> <data>`.".dimmed());
    return;
  }

  for item in items {
    let kind = match item.kind {
      UpcomingKind::Event => "[evento]".cyan(),
      UpcomingKind::Task => "[tarefa]".blue(),
      UpcomingKind::Birthday => "[aniv.]".magenta(),
    };
    let mut tags: Vec<ColoredString> = vec![
      item.date_label.as_str().normal(),
      upcoming_due_tag(item.due_state, item.days_until, &item.due_label),
    ];
    if let Some(proj) = &item.project {
      tags.push(format!("+{proj}").green());
    }
    if let Some(group) = &item.group {
      tags.push(format!("[{group}]").magenta());
    }
    if let Some(age) = item.turning_age {
      tags.push(format!("faz {age} anos").cyan());
    }
    if let Some(note) = &item.note {
      tags.push(note.as_str().dimmed());
    }
    println!("{} {} {}  {}", format!("#{}", item.id).purple(), kind, item.title, join_tags(tags));
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn tags_show_the_age_of_open_tasks() {
    use crate::persistence::{Database, NewTask, USER};
    let db = Database::open_in_memory().unwrap();
    let id = db.add_task(NewTask { title: "x", created_by: USER, ..Default::default() }).unwrap();
    let today = dates::today();
    let created = format!("{} 08:00:00", today - chrono::Duration::days(21));
    db.conn().execute("UPDATE tasks SET created_at = ?1", [&created]).unwrap();
    let style = ListStyle { show_id: true, show_project: true, show_author: false, today, lifetime: db.cart_lifetime().unwrap(), streaks: HashMap::new(), blockers: Blockers::new() };
    let tags = |show_done| join_tags(task_tags(&db.get_task(id).unwrap(), &style, show_done));
    assert!(tags(true).contains("criada há 3 semanas"));
    assert!(!tags(true).contains("no carrinho"));
    db.change_task_status(id, Status::Cart).unwrap();
    db.set_cart_lifetime(Some(5)).unwrap();
    db.conn().execute("UPDATE tasks SET carted_at = DATETIME('now', 'localtime', '-6 days')", []).unwrap();
    let style = ListStyle { lifetime: db.cart_lifetime().unwrap(), ..style };
    assert!(join_tags(task_tags(&db.get_task(id).unwrap(), &style, true)).contains("há 6 dias no carrinho"));
    db.change_task_status(id, Status::Done).unwrap();
    assert!(!join_tags(task_tags(&db.get_task(id).unwrap(), &style, true)).contains("criada"));
  }

  #[test]
  fn shortens_session_ids() {
    assert_eq!(short_session_id("mcp:claude-code:1234"), "mcp 1234");
    assert_eq!(short_session_id("manual:antigravity:c:/x"), "manual");
    assert_eq!(short_session_id("9f1c2e3d-aaaa-bbbb"), "9f1c2e3d");
  }

  #[test]
  fn wraps_words_and_cuts_long_ones() {
    assert_eq!(wrap("Escrever a proposta da pesquisa", 12), vec!["Escrever a", "proposta da", "pesquisa"]);
    assert_eq!(wrap("abcdefghij", 4), vec!["abcd", "efgh", "ij"]);
    assert_eq!(wrap("abcdefgh", 4), vec!["abcd", "efgh"]);
    assert_eq!(wrap("", 10), vec![""]);
    assert_eq!(wrap("ação rápida", 6), vec!["ação", "rápida"]);
  }

  #[test]
  fn counts_emoji_as_double_width() {
    assert_eq!(text_width("🔥 3"), 4);
    assert_eq!(text_width("daily"), 5);
  }

  #[test]
  fn cart_header_shows_the_limit_only_when_set() {
    let header = |count, limit, colored: bool| {
      colored::control::set_override(colored);
      let cell = board_header("Carrinho", 2, Some(CartUsage { count, limit }));
      colored::control::unset_override();
      cell
    };
    assert_eq!(header(5, None, false).text, "Carrinho (2)");
    assert_eq!(header(5, Some(7), false).text, "Carrinho (5/7)");
    assert_eq!(header(5, Some(7), false).width, 14);
    assert!(!header(7, Some(7), true).text.contains("31m"));
    assert!(header(8, Some(7), true).text.contains("31m"));
  }
}
