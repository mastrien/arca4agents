use crate::sandbox::{Sandbox, assert_has, assert_lacks};

#[test]
fn birthdays_are_grouped_edited_and_removed() {
  let arca = Sandbox::new();
  assert_has(&arca.ok(&["birthday"]), &["Nenhum aniversário cadastrado"]);
  assert_eq!(
    arca.ok(&["birthday", "add", "Ana", "05/03/1990", "--group", "Família", "--note", "gosta de chá"]),
    "Aniversário #1 de Ana (05/03) adicionado ao grupo 'Família'.\n",
  );
  arca.ok(&["birthday", "add", "Beto", "10/10"]);
  assert_has(&arca.ok(&["birthday"]), &["Família (1)", "Ana", "faz ", "gosta de chá", "Geral (1)", "Beto"]);
  assert_has(&arca.ok(&["birthday", "list", "--by-date"]), &["[Família]", "[Geral]"]);
  assert_lacks(&arca.ok(&["birthday", "list", "--group", "família"]), &["Beto"]);

  arca.ok(&["birthday", "edit", "1", "--name", "Ana Lima", "--date", "06/03", "--group", "none", "--year", "none", "--note", "none"]);
  let edited = arca.ok(&["birthday"]);
  assert_has(&edited, &["Geral (2)", "Ana Lima", "06/03"]);
  assert_lacks(&edited, &["Família", "gosta de chá", "faz "]);

  assert_eq!(arca.ok(&["birthday", "delete", "1"]), "Aniversário removido: Ana Lima\n");
  assert_lacks(&arca.ok(&["birthday"]), &["Ana"]);
}

#[test]
fn invalid_birthdays_are_refused() {
  let arca = Sandbox::new();
  assert_has(&arca.fails(&["birthday", "add", "Ana", "31/02"]), &["error:"]);
  assert_has(&arca.fails(&["birthday", "add", "Ana", "março"]), &["Data de aniversário inválida: 'março'"]);
  arca.ok(&["birthday", "add", "Ana", "05/03"]);
  assert_has(&arca.fails(&["birthday", "edit", "1", "--year", "dois mil"]), &["Ano inválido: 'dois mil'"]);
}

#[test]
fn tracked_dates_are_edited_and_removed() {
  let arca = Sandbox::new();
  arca.ok(&["project", "add", "casa"]);
  assert_has(&arca.ok(&["dates"]), &["Nenhuma data próxima"]);
  assert_eq!(
    arca.ok(&["dates", "add", "Vistoria", "31/12/2098", "--project", "casa", "--note", "levar chaves"]),
    "Data #1 salva: Vistoria (31/12/2098)\n",
  );
  assert_has(&arca.ok(&["dates"]), &["[evento] Vistoria", "+casa", "levar chaves"]);

  arca.ok(&["dates", "edit", "1", "--title", "Mudança", "--date", "amanhã", "--project", "none", "--note", "none"]);
  let edited = arca.ok(&["dates"]);
  assert_has(&edited, &["Mudança", "amanhã"]);
  assert_lacks(&edited, &["+casa", "levar chaves"]);

  assert_eq!(arca.ok(&["dates", "delete", "1"]), "Data removida: Mudança\n");
  assert_has(&arca.fails(&["dates", "delete", "1"]), &["error:"]);
}

#[test]
fn dates_list_mixes_sources_and_filters() {
  let arca = Sandbox::new();
  arca.ok(&["project", "add", "casa"]);
  arca.ok(&["add", "Pagar conta", "--due", "+3d", "--project", "casa"]);
  arca.ok(&["dates", "add", "Consulta", "+2d"]);
  arca.ok(&["dates", "add", "Viagem", "+90d"]);
  assert_has(&arca.ok(&["dates", "list"]), &["[tarefa] Pagar conta", "[evento] Consulta", "[evento] Viagem"]);
  assert_lacks(&arca.ok(&["dates", "list", "--days", "7"]), &["Viagem"]);
  assert_lacks(&arca.ok(&["dates", "list", "--only-events"]), &["Pagar conta"]);
  assert_lacks(&arca.ok(&["dates", "list", "--project", "CASA"]), &["Consulta", "Viagem"]);
}
