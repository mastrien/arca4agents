use super::*;

#[test]
fn check_only_and_up_to_date_do_not_modify_target() {
  let dir = temp_test_dir("check");
  let target = dir.join("arca");
  fs::write(&target, b"original").unwrap();

  // --check com versão mais nova não toca no disco.
  let body = serde_json::json!({
    "tag_name": "v0.16.0",
    "html_url": "https://github.com/mastrien/arca4agents/releases/tag/v0.16.0",
    "assets": []
  }).to_string().into_bytes();
  let (base, handle) = spawn_mock_server(vec![("/releases/latest".into(), 200, body)]);
  let outcome = run_with(
    &base, "0.15.0", "linux", "x86_64", &target,
    UpdateOptions { check: true, version: None, force: false }, false,
    |_, _| Ok(()), Vec::new, Vec::new,
  ).unwrap();
  handle.join().unwrap();
  assert_eq!(outcome, UpdateOutcome::Available {
    current: "0.15.0".into(),
    latest: "0.16.0".into(),
    html_url: Some("https://github.com/mastrien/arca4agents/releases/tag/v0.16.0".into()),
    explicit_version: false,
  });
  assert_eq!(fs::read(&target).unwrap(), b"original");

  // Já na mesma versão sem --force retorna UpToDate sem baixar nada.
  let same = serde_json::json!({ "tag_name": "v0.15.0", "assets": [] }).to_string().into_bytes();
  let (base2, handle2) = spawn_mock_server(vec![("/releases/latest".into(), 200, same)]);
  let outcome2 = run_with(
    &base2, "0.15.0", "linux", "x86_64", &target,
    UpdateOptions::default(), false,
    |_, _| Ok(()), Vec::new, Vec::new,
  ).unwrap();
  handle2.join().unwrap();
  assert_eq!(outcome2, UpdateOutcome::UpToDate { current: "0.15.0".into() });
  let _ = fs::remove_dir_all(&dir);
}

#[test]
fn end_to_end_update_verifies_sha256_replaces_binary_and_cleans_stale_backups() {
  let dir = temp_test_dir("e2e-ok");
  let target = dir.join(if cfg!(windows) { "arca.exe" } else { "arca" });
  fs::write(&target, b"old-binary-v0.15.0").unwrap();
  // Backup velho de uma atualização anterior deve ser limpo.
  let stale = dir.join(format!("{STALE_BACKUP_PREFIX}99999-1.exe"));
  fs::write(&stale, b"stale").unwrap();

  let new_bytes = b"new-binary-v0.16.0-payload".to_vec();
  let sha = sha256_hex_of(&new_bytes);
  let asset_name = platform_asset_name(std::env::consts::OS, std::env::consts::ARCH).unwrap();

  let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
  let port = server.server_addr().to_ip().unwrap().port();
  let base = format!("http://127.0.0.1:{port}");
  let release_json = serde_json::json!({
    "tag_name": "v0.16.0",
    "assets": [
      {
        "name": asset_name,
        "browser_download_url": format!("{base}/download/{asset_name}"),
        "digest": format!("sha256:{sha}")
      },
      {
        "name": "SHA256SUMS",
        "browser_download_url": format!("{base}/download/SHA256SUMS")
      }
    ]
  }).to_string().into_bytes();
  let sums_body = format!("{sha}  {asset_name}\n").into_bytes();

  let asset_path = format!("/download/{asset_name}");
  let new_bytes_srv = new_bytes.clone();
  let handle = thread::spawn(move || {
    for req in server.incoming_requests().take(3) {
      let data = match req.url() {
        "/releases/latest" => release_json.clone(),
        "/download/SHA256SUMS" => sums_body.clone(),
        u if u == asset_path => new_bytes_srv.clone(),
        _ => {
          let _ = req.respond(tiny_http::Response::from_string("404").with_status_code(404));
          continue;
        }
      };
      let _ = req.respond(tiny_http::Response::from_data(data).with_status_code(200));
    }
  });

  let outcome = run_with(
    &base,
    "0.15.0",
    std::env::consts::OS,
    std::env::consts::ARCH,
    &target,
    UpdateOptions::default(),
    false,
    |staged, ver| {
      assert_eq!(ver, "0.16.0");
      assert!(staged.is_file());
      Ok(())
    },
    || vec!["claude-code".into()],
    Vec::new,
  ).unwrap();
  handle.join().unwrap();

  assert_eq!(outcome, UpdateOutcome::Updated {
    from: "0.15.0".into(),
    to: "0.16.0".into(),
    target: target.clone(),
    active_agents: vec!["claude-code".into()],
    other_in_path: vec![],
  });
  assert_eq!(fs::read(&target).unwrap(), new_bytes);
  assert!(!stale.exists(), "backup antigo deve ter sido limpo");
  // Nenhum arquivo temporário `.arca-update-*` deve sobrar.
  let leftovers: Vec<_> = fs::read_dir(&dir).unwrap().flatten()
    .filter(|e| e.file_name().to_string_lossy().starts_with(TEMP_FILE_PREFIX))
    .collect();
  assert!(leftovers.is_empty(), "arquivos temporários não devem sobrar: {leftovers:?}");
  let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_missing_mismatched_and_conflicting_sha256_without_touching_target() {
  let dir = temp_test_dir("bad-sha");
  let target = dir.join(if cfg!(windows) { "arca.exe" } else { "arca" });
  fs::write(&target, b"safe-original").unwrap();
  let asset_name = "arca-cli-linux-x64";

  // Caso 1: sem SHA256SUMS nem digest na API -> recusa antes de baixar.
  let no_sha = serde_json::json!({
    "tag_name": "v0.16.0",
    "assets": [{ "name": asset_name, "browser_download_url": "http://127.0.0.1:1/bin" }]
  }).to_string().into_bytes();
  let (base1, h1) = spawn_mock_server(vec![("/releases/latest".into(), 200, no_sha)]);
  let err1 = run_with(
    &base1, "0.15.0", "linux", "x86_64", &target,
    UpdateOptions::default(), false, |_, _| Ok(()), Vec::new, Vec::new,
  ).unwrap_err();
  h1.join().unwrap();
  assert!(format!("{err1:#}").contains("Checksum SHA-256 ausente"), "{err1:#}");

  // Caso 2: SHA256SUMS diverge do digest da API -> recusa.
  let server2 = tiny_http::Server::http("127.0.0.1:0").unwrap();
  let port2 = server2.server_addr().to_ip().unwrap().port();
  let base2 = format!("http://127.0.0.1:{port2}");
  let h_a = "1111111111111111111111111111111111111111111111111111111111111111";
  let h_b = "2222222222222222222222222222222222222222222222222222222222222222";
  let rel2 = serde_json::json!({
    "tag_name": "v0.16.0",
    "assets": [
      { "name": asset_name, "browser_download_url": format!("{base2}/bin"), "digest": format!("sha256:{h_a}") },
      { "name": "SHA256SUMS", "browser_download_url": format!("{base2}/SHA256SUMS") }
    ]
  }).to_string().into_bytes();
  let sums2 = format!("{h_b}  {asset_name}\n").into_bytes();
  let h2 = thread::spawn(move || {
    for req in server2.incoming_requests().take(2) {
      let data = if req.url() == "/releases/latest" { rel2.clone() } else { sums2.clone() };
      let _ = req.respond(tiny_http::Response::from_data(data).with_status_code(200));
    }
  });
  let err2 = run_with(
    &base2, "0.15.0", "linux", "x86_64", &target,
    UpdateOptions::default(), false, |_, _| Ok(()), Vec::new, Vec::new,
  ).unwrap_err();
  h2.join().unwrap();
  assert!(format!("{err2:#}").contains("Divergência de checksum"), "{err2:#}");

  // Caso 3: bytes baixados não batem com SHA-256 esperado -> apaga temp e preserva alvo.
  let server3 = tiny_http::Server::http("127.0.0.1:0").unwrap();
  let port3 = server3.server_addr().to_ip().unwrap().port();
  let base3 = format!("http://127.0.0.1:{port3}");
  let rel3 = serde_json::json!({
    "tag_name": "v0.16.0",
    "assets": [
      { "name": asset_name, "browser_download_url": format!("{base3}/bin"), "digest": format!("sha256:{h_a}") }
    ]
  }).to_string().into_bytes();
  let h3 = thread::spawn(move || {
    for req in server3.incoming_requests().take(2) {
      let data = if req.url() == "/releases/latest" { rel3.clone() } else { b"tampered-bytes".to_vec() };
      let _ = req.respond(tiny_http::Response::from_data(data).with_status_code(200));
    }
  });
  let err3 = run_with(
    &base3, "0.15.0", "linux", "x86_64", &target,
    UpdateOptions::default(), false, |_, _| Ok(()), Vec::new, Vec::new,
  ).unwrap_err();
  h3.join().unwrap();
  assert!(format!("{err3:#}").contains("Falha na verificação SHA-256"), "{err3:#}");

  // Caso 4: verificação do executável (`--version`) falha -> preserva alvo e limpa temp.
  let good_bytes = b"not-really-arca".to_vec();
  let good_sha = sha256_hex_of(&good_bytes);
  let server4 = tiny_http::Server::http("127.0.0.1:0").unwrap();
  let port4 = server4.server_addr().to_ip().unwrap().port();
  let base4 = format!("http://127.0.0.1:{port4}");
  let rel4 = serde_json::json!({
    "tag_name": "v0.16.0",
    "assets": [
      { "name": asset_name, "browser_download_url": format!("{base4}/bin"), "digest": format!("sha256:{good_sha}") }
    ]
  }).to_string().into_bytes();
  let h4 = thread::spawn(move || {
    for req in server4.incoming_requests().take(2) {
      let data = if req.url() == "/releases/latest" { rel4.clone() } else { good_bytes.clone() };
      let _ = req.respond(tiny_http::Response::from_data(data).with_status_code(200));
    }
  });
  let err4 = run_with(
    &base4, "0.15.0", "linux", "x86_64", &target,
    UpdateOptions::default(), false, |_, _| bail!("versão incorreta"), Vec::new, Vec::new,
  ).unwrap_err();
  h4.join().unwrap();
  assert!(format!("{err4:#}").contains("versão incorreta"), "{err4:#}");

  assert_eq!(fs::read(&target).unwrap(), b"safe-original");
  let leftovers: Vec<_> = fs::read_dir(&dir).unwrap().flatten()
    .filter(|e| e.file_name().to_string_lossy().starts_with(TEMP_FILE_PREFIX))
    .collect();
  assert!(leftovers.is_empty());
  let _ = fs::remove_dir_all(&dir);
}

#[test]
fn specific_version_and_force_reinstall_work() {
  let dir = temp_test_dir("specific-ver");
  let target = dir.join(if cfg!(windows) { "arca.exe" } else { "arca" });
  fs::write(&target, b"v0.15.0").unwrap();
  let asset_name = "arca-cli-linux-x64";

  // --version 0.14.3 busca `/releases/tags/v0.14.3` mesmo sendo mais antiga que 0.15.0.
  let payload = b"v0.14.3-bin".to_vec();
  let sha = sha256_hex_of(&payload);
  let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
  let port = server.server_addr().to_ip().unwrap().port();
  let base = format!("http://127.0.0.1:{port}");
  let rel = serde_json::json!({
    "tag_name": "v0.14.3",
    "assets": [{ "name": asset_name, "browser_download_url": format!("{base}/bin"), "digest": format!("sha256:{sha}") }]
  }).to_string().into_bytes();
  let payload_srv = payload.clone();
  let handle = thread::spawn(move || {
    for req in server.incoming_requests().take(2) {
      let data = match req.url() {
        "/releases/tags/v0.14.3" => rel.clone(),
        "/bin" => payload_srv.clone(),
        _ => {
          let _ = req.respond(tiny_http::Response::from_string("404").with_status_code(404));
          continue;
        }
      };
      let _ = req.respond(tiny_http::Response::from_data(data).with_status_code(200));
    }
  });

  let outcome = run_with(
    &base, "0.15.0", "linux", "x86_64", &target,
    UpdateOptions { check: false, version: Some("0.14.3"), force: false }, false,
    |_, _| Ok(()), Vec::new, Vec::new,
  ).unwrap();
  handle.join().unwrap();
  assert!(matches!(outcome, UpdateOutcome::Updated { ref to, .. } if to == "0.14.3"));
  assert_eq!(fs::read(&target).unwrap(), payload);

  // --force reinstala mesmo quando latest == current.
  let forced_payload = b"v0.15.0-reinstalled".to_vec();
  let forced_sha = sha256_hex_of(&forced_payload);
  let server_f = tiny_http::Server::http("127.0.0.1:0").unwrap();
  let port_f = server_f.server_addr().to_ip().unwrap().port();
  let base_f = format!("http://127.0.0.1:{port_f}");
  let rel_f = serde_json::json!({
    "tag_name": "v0.15.0",
    "assets": [{ "name": asset_name, "browser_download_url": format!("{base_f}/bin"), "digest": format!("sha256:{forced_sha}") }]
  }).to_string().into_bytes();
  let forced_srv = forced_payload.clone();
  let handle_f = thread::spawn(move || {
    for req in server_f.incoming_requests().take(2) {
      let data = if req.url() == "/releases/latest" { rel_f.clone() } else { forced_srv.clone() };
      let _ = req.respond(tiny_http::Response::from_data(data).with_status_code(200));
    }
  });
  let outcome_f = run_with(
    &base_f, "0.15.0", "linux", "x86_64", &target,
    UpdateOptions { check: false, version: None, force: true }, false,
    |_, _| Ok(()), Vec::new, Vec::new,
  ).unwrap();
  handle_f.join().unwrap();
  assert!(matches!(outcome_f, UpdateOutcome::Updated { ref from, ref to, .. } if from == "0.15.0" && to == "0.15.0"));
  assert_eq!(fs::read(&target).unwrap(), forced_payload);

  // 404 na tag solicitada gera mensagem clara.
  let (base404, h404) = spawn_mock_server(vec![("/releases/tags/v9.9.9".into(), 404, b"{}".to_vec())]);
  let err = run_with(
    &base404, "0.15.0", "linux", "x86_64", &target,
    UpdateOptions { check: false, version: Some("v9.9.9"), force: false }, false,
    |_, _| Ok(()), Vec::new, Vec::new,
  ).unwrap_err();
  h404.join().unwrap();
  assert!(format!("{err:#}").contains("v9.9.9 não encontrada"), "{err:#}");

  // Tag retornada pela API diferente da --version solicitada é recusada.
  let mismatch_tag = serde_json::json!({ "tag_name": "v0.16.0", "assets": [] }).to_string().into_bytes();
  let (base_mm, h_mm) = spawn_mock_server(vec![("/releases/tags/v0.14.3".into(), 200, mismatch_tag)]);
  let err_mm = run_with(
    &base_mm, "0.15.0", "linux", "x86_64", &target,
    UpdateOptions { check: false, version: Some("0.14.3"), force: false }, false,
    |_, _| Ok(()), Vec::new, Vec::new,
  ).unwrap_err();
  h_mm.join().unwrap();
  assert!(format!("{err_mm:#}").contains("diferente da versão solicitada"), "{err_mm:#}");
  let _ = fs::remove_dir_all(&dir);
}
