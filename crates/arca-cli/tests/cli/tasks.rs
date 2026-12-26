use crate::sandbox::{Sandbox, assert_has, assert_lacks};

#[test]
fn a_task_goes_from_the_shelf_to_the_history() {
  let arca = Sandbox::new();
  assert_eq!(arca.ok(&["add", "Escrever testes", "--shelf"]), "Tarefa #1 adicionada à estante.\n");
  assert_eq!(arca.ok(&["add", "Revisar PR"]), "Tarefa #2 adicionada ao carrinho.\n");
  assert_eq!(arca.ok(&["take", "0"]), "No carrinho: Escrever testes\n");
  assert_eq!(arca.ok(&["put-back", "--id", "2"]), "De volta à estante: Revisar PR\n");
  assert_eq!(arca.ok(&["keep", "--id", "1"]), "Contagem recomeçada: Escrever testes\n");
  assert_eq!(arca.ok(&["done", "0"]), "Feita: Escrever testes\n");
  assert_has(&arca.ok(&["list", "--cart"]), &["[0] Escrever testes  done"]);

  assert_has(&arca.ok(&["check"]), &["(1 archived)"]);
  assert_lacks(&arca.ok(&["list"]), &["Escrever testes"]);
  let history = arca.ok(&["history"]);
  assert_has(&history, &["Escrever testes"]);
  assert_lacks(&history, &["Revisar PR"]);
}

#[test]
fn list_filters_by_place_project_and_author() {
  let arca = Sandbox::new();
  arca.ok(&["project", "add", "casa"]);
  arca.ok(&["add", "No carrinho", "--project", "casa"]);
  arca.ok(&["add", "Na estante", "--shelf"]);
  let agent = arca::agent_author("codex");
  arca.database().add_task(arca::persistence::NewTask { title: "Do agente", created_by: &agent, ..Default::default() }).unwrap();

  let all = arca.ok(&["list"]);
  assert_has(&all, &["No carrinho", "@casa", "Na estante"]);
  assert_lacks(&all, &["Do agente"]);
  assert_lacks(&arca.ok(&["list", "--shelf"]), &["No carrinho"]);
  assert_lacks(&arca.ok(&["list", "--cart"]), &["Na estante"]);
  assert_has(&arca.ok(&["list", "--id"]), &["#1 No carrinho", "#2 Na estante"]);
  assert_has(&arca.ok(&["list", "--agents"]), &["No carrinho", "#3 Do agente", "agent:codex"]);
  assert_lacks(&arca.ok(&["list", "--only-agents"]), &["No carrinho", "Na estante"]);
  let project = arca.ok(&["list", "--project", "casa"]);
  assert_has(&project, &["casa [OWN]", "No carrinho"]);
  assert_lacks(&project, &["Na estante", "@casa"]);
}

#[test]
fn edit_changes_and_clears_each_field() {
  let arca = Sandbox::new();
  arca.ok(&["project", "add", "casa"]);
  arca.ok(&["add", "Rascunho", "--due", "2099-01-02", "--notes", "linha um\nlinha dois"]);
  assert_has(&arca.ok(&["show", "1"]), &["#1 Rascunho", "onde: carrinho", "linha um\n    linha dois"]);

  arca.ok(&["edit", "1", "--title", "Final", "--project", "casa", "--every", "7", "--notes", "none"]);
  let shown = arca.ok(&["show", "1"]);
  assert_has(&shown, &["#1 Final", "projeto: casa", "sem notas"]);
  assert_has(&arca.ok(&["list"]), &["a cada 7d"]);

  arca.ok(&["edit", "1", "--every", "none", "--due", "none", "--project", "none"]);
  assert_lacks(&arca.ok(&["show", "1"]), &["projeto:", "prazo"]);
  assert_lacks(&arca.ok(&["list"]), &["a cada 7d"]);
}

#[test]
fn edit_refuses_invalid_repetition() {
  let arca = Sandbox::new();
  arca.ok(&["add", "Uma vez"]);
  assert_has(&arca.fails(&["edit", "1", "--every", "sempre"]), &["Intervalo inválido: 'sempre'"]);
  assert_has(&arca.fails(&["edit", "1", "--start", "hoje"]), &["--start só pode ser usado em tarefas periódicas"]);
  assert_has(&arca.fails(&["add", "x", "--due", "ontem"]), &["Prazo inválido: 'ontem'"]);
}

#[test]
fn a_blocked_task_shows_what_blocks_it() {
  let arca = Sandbox::new();
  arca.ok(&["add", "Publicar"]);
  arca.ok(&["add", "Testar"]);
  arca.ok(&["block", "1", "--by", "2"]);
  assert_has(&arca.ok(&["list"]), &["bloqueada por #2"]);
  assert_has(&arca.ok(&["show", "1"]), &["Testar"]);
  arca.ok(&["unblock", "1", "--by", "2"]);
  assert_lacks(&arca.ok(&["list"]), &["bloqueada"]);
}

#[test]
fn delete_and_unknown_targets() {
  let arca = Sandbox::new();
  arca.ok(&["add", "Descartável"]);
  assert_eq!(arca.ok(&["delete", "1"]), "Apagada: Descartável\n");
  assert_has(&arca.fails(&["show", "1"]), &["error:"]);
  assert_has(&arca.fails(&["done", "3"]), &["Não há tarefa na posição [3] do carrinho"]);
  assert_has(&arca.fails(&["list", "--project", "nenhum"]), &["error:"]);
}

#[test]
fn review_without_a_terminal_only_lists() {
  let arca = Sandbox::new();
  assert_eq!(arca.ok(&["review"]), "Nada para rever na estante.\n");
  arca.ok(&["add", "Parada", "--shelf"]);
  arca.database().conn().execute("UPDATE tasks SET updated_at = '2020-01-01 10:00:00'", []).unwrap();
  assert_has(&arca.ok(&["review"]), &["#1 Parada"]);
  assert_has(&arca.ok(&["list"]), &["1 tarefa parada na estante: arca review"]);
}
