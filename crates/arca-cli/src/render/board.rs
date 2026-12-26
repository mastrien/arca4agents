//! O quadro em três colunas.

use colored::Colorize;

use crate::persistence::{CartUsage, Task};
use super::tasks::{ListStyle, separator, task_tags};

/// Uma linha já colorida e a largura que ela ocupa na tela (sem os códigos ANSI).
pub(super) struct Cell {
  pub(super) text: String,
  pub(super) width: usize,
}

impl Cell {
  fn blank() -> Self {
    Cell { text: String::new(), width: 0 }
  }

  fn padded(&self, width: usize) -> String {
    format!("{}{}", self.text, " ".repeat(width.saturating_sub(self.width)))
  }
}

pub(super) fn text_width(s: &str) -> usize {
  s.chars().map(|c| if (c as u32) >= 0x1F300 { 2 } else { 1 }).sum()
}

/// Quebra por palavras; palavras maiores que a linha são cortadas.
pub(super) fn wrap(text: &str, width: usize) -> Vec<String> {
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
pub(super) fn board_header(title: &str, shown: usize, usage: Option<CartUsage>) -> Cell {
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
