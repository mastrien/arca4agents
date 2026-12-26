//! Uma pasta temporária com um banco só dela e o `arca` apontado para ele.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use arca::persistence::{Database, new_uuid};

pub struct Sandbox {
  dir: PathBuf,
}

impl Sandbox {
  pub fn new() -> Self {
    let dir = std::env::temp_dir().join(format!("arca-cli-{}", new_uuid()));
    std::fs::create_dir_all(&dir).unwrap();
    // Sem links simbólicos no caminho, para comparar com o que `arca` imprime.
    Self { dir: dir.canonicalize().unwrap() }
  }

  pub fn dir(&self) -> &Path {
    &self.dir
  }

  /// O mesmo banco que o binário usa, para preparar o que nenhum comando cria.
  pub fn database(&self) -> Database {
    Database::init(self.dir.join("arca.db")).unwrap()
  }

  /// O `arca` isolado do ambiente de quem roda os testes.
  pub fn command(&self, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_arca"));
    command.args(args)
      .current_dir(&self.dir)
      .env("ARCA_DB", self.dir.join("arca.db"))
      .env("HOSTNAME", "pc-de-teste")
      .env("NO_COLOR", "1")
      .env_remove("ARCA_AGENT")
      .env_remove("CLICOLOR_FORCE")
      .env_remove("COMPUTERNAME")
      .stdin(Stdio::null());
    command
  }

  /// Roda um comando que precisa dar certo e devolve o stdout.
  pub fn ok(&self, args: &[&str]) -> String {
    stdout_of(args, self.command(args).output().unwrap())
  }

  /// Roda um comando que precisa falhar e devolve o stderr.
  pub fn fails(&self, args: &[&str]) -> String {
    let output = self.command(args).output().unwrap();
    assert!(!output.status.success(), "`arca {}` deveria falhar", args.join(" "));
    String::from_utf8(output.stderr).unwrap()
  }

  /// Como `ok`, com `input` no stdin (hooks e statusline).
  pub fn ok_with_input(&self, args: &[&str], input: &str) -> String {
    let mut child = self.command(args)
      .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
      .spawn().unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    stdout_of(args, child.wait_with_output().unwrap())
  }
}

impl Drop for Sandbox {
  fn drop(&mut self) {
    let _ = std::fs::remove_dir_all(&self.dir);
  }
}

fn stdout_of(args: &[&str], output: Output) -> String {
  assert!(output.status.success(), "`arca {}` falhou: {}", args.join(" "), String::from_utf8_lossy(&output.stderr));
  String::from_utf8(output.stdout).unwrap()
}

/// Confere que `text` contém cada trecho, mostrando a saída inteira quando falta algum.
#[track_caller]
pub fn assert_has(text: &str, parts: &[&str]) {
  for part in parts {
    assert!(text.contains(part), "faltou {part:?} em:\n{text}");
  }
}

#[track_caller]
pub fn assert_lacks(text: &str, parts: &[&str]) {
  for part in parts {
    assert!(!text.contains(part), "não deveria ter {part:?} em:\n{text}");
  }
}
