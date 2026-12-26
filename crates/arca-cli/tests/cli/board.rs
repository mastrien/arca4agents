use crate::sandbox::{Sandbox, assert_has, assert_lacks};

fn seeded() -> Sandbox {
  let arca = Sandbox::new();
  arca.ok(&["project", "add", "casa"]);
  arca.ok(&["add", "Comprar tinta", "--project", "casa"]);
  arca.ok(&["add", "Ler artigo", "--shelf"]);
  arca.ok(&["add", "Pagar conta"]);
  arca.ok(&["done", "--id", "3"]);
  arca
}

#[test]
fn wide_board_puts_the_columns_side_by_side() {
  let board = seeded().ok(&["board", "--width", "120"]);
  let header = board.lines().find(|l| l.contains("Estante")).unwrap();
  assert_has(header, &["Estante (1)", "Carrinho (1)", "Feito hoje (1)"]);
  let first_row = board.lines().find(|l| l.contains("Ler artigo")).unwrap();
  assert_has(first_row, &["#2 Ler artigo", "#1 Comprar tinta", "#3 Pagar conta"]);
}

#[test]
fn narrow_board_stacks_the_columns() {
  let board = seeded().ok(&["board", "--width", "40"]);
  let position = |text: &str| board.lines().position(|l| l.contains(text)).unwrap();
  assert!(position("Estante (1)") < position("Ler artigo"));
  assert!(position("Ler artigo") < position("Carrinho (1)"));
  assert!(position("Comprar tinta") < position("Feito hoje (1)"));
}

#[test]
fn board_of_a_project_hides_everything_else() {
  let arca = seeded();
  arca.ok(&["dates", "add", "Entrega", "+2d", "--project", "casa"]);
  arca.ok(&["dates", "add", "Consulta", "+2d"]);
  let board = arca.ok(&["board", "--project", "casa", "--width", "120"]);
  assert_has(&board, &["casa [OWN]", "Entrega", "Comprar tinta", "vazio"]);
  assert_lacks(&board, &["Consulta", "Ler artigo", "Pagar conta"]);
}

#[test]
fn board_shows_agents_and_pending_suggestions() {
  let arca = seeded();
  arca.ok(&["ping", "--agent", "codex", "--session", "s1", "--state", "working"]);
  arca.database().add_suggestion(1, "agent:codex", arca::persistence::SuggestionAction::Done, &serde_json::json!({}), Some("já está pronta")).unwrap();
  assert_has(&arca.ok(&["board"]), &["Agentes", "codex", "trabalhando", "Sugestões pendentes (1)", "motivo: já está pronta"]);
}
