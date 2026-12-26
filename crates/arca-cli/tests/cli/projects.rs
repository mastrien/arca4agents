use crate::sandbox::{Sandbox, assert_has, assert_lacks};

#[test]
fn project_settings_show_up_in_the_list() {
  let arca = Sandbox::new();
  assert_has(&arca.ok(&["project", "list"]), &["Nenhum projeto"]);
  assert_eq!(arca.ok(&["project", "add", "casa", "--policy", "all"]), "Projeto 'casa' criado (política ALL).\n");
  arca.ok(&["project", "policy", "casa", "none"]);
  arca.ok(&["project", "mute", "casa"]);
  arca.ok(&["project", "private", "casa"]);
  arca.ok(&["project", "window", "casa", "25"]);
  assert_has(&arca.ok(&["project", "list"]), &["casa [NONE] [janela 25 min] [silenciado] [privado]"]);

  arca.ok(&["project", "unmute", "casa"]);
  arca.ok(&["project", "public", "casa"]);
  arca.ok(&["project", "window", "casa", "none"]);
  assert_eq!(arca.ok(&["project", "window", "casa"]), "casa: usa a janela global (10 min)\n");
  assert_lacks(&arca.ok(&["project", "list"]), &["[silenciado]", "[privado]", "[janela"]);
  assert_has(&arca.fails(&["project", "window", "casa", "0"]), &["Janela inválida: '0'"]);
}

#[test]
fn rename_and_delete_keep_the_tasks() {
  let arca = Sandbox::new();
  arca.ok(&["project", "add", "velho"]);
  arca.ok(&["add", "Tarefa", "--project", "velho"]);
  arca.ok(&["project", "rename", "velho", "novo"]);
  assert_has(&arca.ok(&["list"]), &["@novo"]);
  arca.ok(&["project", "delete", "novo"]);
  let list = arca.ok(&["list"]);
  assert_has(&list, &["Tarefa"]);
  assert_lacks(&list, &["@novo"]);
}

#[test]
fn reserved_and_empty_names_are_refused() {
  let arca = Sandbox::new();
  arca.ok(&["project", "add", "casa"]);
  assert_has(&arca.fails(&["project", "add", "none"]), &["Nome de projeto inválido"]);
  assert_has(&arca.fails(&["project", "rename", "casa", " "]), &["Nome de projeto inválido"]);
}

#[test]
fn new_projects_follow_the_private_default() {
  let arca = Sandbox::new();
  arca.ok(&["config", "private-default", "on"]);
  assert_has(&arca.ok(&["project", "add", "segredo"]), &["privado: invisível via MCP"]);
  assert_lacks(&arca.ok(&["project", "add", "aberto", "--public"]), &["privado"]);
}

#[test]
fn the_most_specific_linked_folder_wins() {
  let arca = Sandbox::new();
  let inner = arca.dir().join("app");
  std::fs::create_dir_all(inner.join("src")).unwrap();
  let inner = inner.to_string_lossy().into_owned();
  let source = format!("{inner}/src");
  arca.ok(&["project", "add", "tudo"]);
  arca.ok(&["project", "add", "app"]);

  assert_has(&arca.ok(&["project", "which"]), &["Nenhum projeto vinculado"]);
  assert_has(&arca.ok(&["project", "link", "tudo"]), &["vinculada a 'tudo'"]);
  arca.ok(&["project", "link", "app", &inner]);
  assert_has(&arca.ok(&["project", "link", "app", &inner]), &["já estava vinculada a 'app'"]);
  assert_has(&arca.ok(&["project", "which"]), &["tudo [OWN]"]);
  assert_has(&arca.ok(&["project", "which", &source]), &["app [OWN]"]);

  assert_has(&arca.ok(&["project", "unlink", &inner]), &["desvinculada"]);
  assert_has(&arca.ok(&["project", "which", &source]), &["tudo [OWN]"]);
}
