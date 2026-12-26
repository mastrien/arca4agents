use std::process::Command;

use crate::sandbox::{Sandbox, assert_has};

/// O `arca` com o `codex` e o `agy` de `fake-bin` na frente do PATH.
fn with_fake_agents(arca: &Sandbox, args: &[&str]) -> Command {
  let path = std::env::var("PATH").unwrap_or_default();
  let mut command = arca.command(args);
  command.env("PATH", format!("{}/tests/cli/fake-bin:{path}", env!("CARGO_MANIFEST_DIR")));
  command
}

#[test]
fn the_statusline_records_what_claude_code_reports() {
  let arca = Sandbox::new();
  assert_has(&arca.ok(&["usage"]), &["Nenhuma leitura de cota ainda"]);
  let in_two_hours = arca::dates::now().and_local_timezone(chrono::Local).unwrap().timestamp() + 2 * 3600 + 30;
  let input = serde_json::json!({ "rate_limits": {
    "five_hour": { "used_percentage": 23, "resets_at": in_two_hours },
    "seven_day": { "used_percentage": 41 },
  } });
  assert_has(&arca.ok_with_input(&["usage", "statusline"], &input.to_string()), &["23%", "41%"]);
  assert_has(&arca.ok(&["usage"]), &["claude-code", "23%", "zera em 2h 0min", "lido há 0min"]);
}

#[test]
fn codex_and_antigravity_are_asked_for_their_limits() {
  let arca = Sandbox::new();
  for (agent, used) in [("codex", "37%"), ("antigravity", "75%")] {
    let output = with_fake_agents(&arca, &["usage", agent]).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_has(&String::from_utf8(output.stdout).unwrap(), &[agent, used]);
    assert_has(&arca.ok(&["usage"]), &[agent, used]);
  }
}

#[test]
fn a_missing_agent_is_explained() {
  let arca = Sandbox::new();
  for (agent, message) in [("codex", "Não consegui rodar o `codex`"), ("antigravity", "Não consegui rodar o `agy`")] {
    let output = arca.command(&["usage", agent]).env("PATH", arca.dir()).output().unwrap();
    assert!(!output.status.success());
    assert_has(&String::from_utf8(output.stderr).unwrap(), &[message]);
  }
}
