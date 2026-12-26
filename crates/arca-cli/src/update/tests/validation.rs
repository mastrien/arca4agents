use super::*;

#[test]
fn parses_strict_versions_and_rejects_injection() {
  assert_eq!(parse_version_strict("0.15.0").unwrap(), "0.15.0");
  assert_eq!(parse_version_strict("v1.2.3").unwrap(), "1.2.3");
  assert_eq!(parse_version_strict("  V0.15.10 ").unwrap(), "0.15.10");

  for bad in ["", "v", "0.15", "0.15.0.1", "0.15.0-beta", "0.15.0/../x", "0.15.0?a=1", "latest"] {
    assert!(parse_version_strict(bad).is_err(), "deveria rejeitar '{bad}'");
  }
}

#[test]
fn parses_sha256sums_and_detects_conflicts() {
  let h1 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
  let h2 = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
  let sums = format!("\n# comentario\n{h1}  arca-cli-windows-x64.exe\n{h2} *./arca-cli-linux-x64\n");
  assert_eq!(
    parse_sha256sums(&sums, "arca-cli-windows-x64.exe").unwrap(),
    Some(parse_sha256_hex(h1).unwrap()),
  );
  assert_eq!(
    parse_sha256sums(&sums, "arca-cli-linux-x64").unwrap(),
    Some(parse_sha256_hex(h2).unwrap()),
  );
  assert_eq!(parse_sha256sums(&sums, "outro").unwrap(), None);

  let conflict = format!("{h1}  arca-cli-linux-x64\n{h2}  arca-cli-linux-x64\n");
  assert!(parse_sha256sums(&conflict, "arca-cli-linux-x64").is_err());
}

#[test]
fn validates_github_https_urls_and_rejects_untrusted() {
  assert!(validate_download_url("https://github.com/mastrien/arca4agents/releases/download/v0.15.0/arca-cli-linux-x64", true).is_ok());
  assert!(validate_download_url("https://github.com:443/mastrien/arca4agents/releases/download/v0.15.0/arca-cli-linux-x64", true).is_ok());
  assert!(validate_download_url("https://objects.githubusercontent.com/abc", true).is_ok());
  assert!(validate_download_url("https://release-assets.githubusercontent.com/abc", true).is_ok());

  for bad in [
    "http://github.com/mastrien/arca4agents/releases/download/v0.15.0/arca-cli-linux-x64",
    "https://evil.example/arca-cli-linux-x64",
    "https://github.com.evil.example/arca-cli-linux-x64",
    "https://.githubusercontent.com/x",
    "https://a..b.githubusercontent.com/x",
    "https://evil.com\\.githubusercontent.com/x",
    "https://github.com:8443/mastrien/arca4agents/releases/download/v0.15.0/arca-cli-linux-x64",
    "https://user@github.com/mastrien/arca4agents",
    "file:///tmp/arca",
  ] {
    assert!(validate_download_url(bad, true).is_err(), "deveria rejeitar '{bad}'");
  }
}

#[test]
fn redirects_validate_each_hop_and_enforce_limit() {
  // 1. Redirect válido dentro do servidor local (require_https = false) funciona.
  let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
  let port = server.server_addr().to_ip().unwrap().port();
  let base = format!("http://127.0.0.1:{port}");
  let target_url = format!("{base}/final");
  let handle = thread::spawn(move || {
    for req in server.incoming_requests().take(2) {
      if req.url() == "/start" {
        let header = tiny_http::Header::from_bytes("Location", target_url.as_bytes()).unwrap();
        let _ = req.respond(tiny_http::Response::empty(302).with_header(header));
      } else {
        let _ = req.respond(tiny_http::Response::from_string("ok").with_status_code(200));
      }
    }
  });
  let agent = http_agent(false);
  let mut resp = get_following_redirects(&agent, &format!("{base}/start"), false, false).unwrap();
  handle.join().unwrap();
  assert_eq!(resp.status().as_u16(), 200);
  assert_eq!(resp.body_mut().read_to_string().unwrap(), "ok");

  // 2. Excesso de redirects (> MAX_REDIRECTS) falha.
  let server_loop = tiny_http::Server::http("127.0.0.1:0").unwrap();
  let port_loop = server_loop.server_addr().to_ip().unwrap().port();
  let base_loop = format!("http://127.0.0.1:{port_loop}");
  let loop_url = format!("{base_loop}/loop");
  let loop_url_srv = loop_url.clone();
  let handle_loop = thread::spawn(move || {
    for req in server_loop.incoming_requests().take(MAX_REDIRECTS + 1) {
      let header = tiny_http::Header::from_bytes("Location", loop_url_srv.as_bytes()).unwrap();
      let _ = req.respond(tiny_http::Response::empty(302).with_header(header));
    }
  });
  let err = get_following_redirects(&agent, &loop_url, false, false).unwrap_err();
  handle_loop.join().unwrap();
  assert!(format!("{err:#}").contains("Muitos redirecionamentos"), "{err:#}");

  // 3. Resolução de Location relativo e rejeição de host externo em modo HTTPS.
  assert_eq!(
    resolve_redirect_url("https://github.com/a/b", "/c/d").unwrap(),
    "https://github.com/c/d",
  );
  let evil_loc = resolve_redirect_url("https://github.com/a/b", "https://evil.example/bin").unwrap();
  assert!(validate_download_url(&evil_loc, true).is_err());
}

#[test]
fn platform_asset_mapping_and_unsupported_fallback() {
  assert_eq!(platform_asset_name("windows", "x86_64"), Some("arca-cli-windows-x64.exe"));
  assert_eq!(platform_asset_name("linux", "x86_64"), Some("arca-cli-linux-x64"));
  assert_eq!(platform_asset_name("macos", "aarch64"), None);

  let dir = temp_test_dir("unsupported");
  let target = dir.join("arca");
  fs::write(&target, b"old").unwrap();

  let body = serde_json::json!({
    "tag_name": "v0.16.0",
    "assets": []
  }).to_string().into_bytes();
  let (base, handle) = spawn_mock_server(vec![("/releases/latest".into(), 200, body)]);

  let err = run_with(
    &base, "0.15.0", "macos", "aarch64", &target,
    UpdateOptions::default(), false,
    |_, _| Ok(()), Vec::new, Vec::new,
  ).unwrap_err();
  handle.join().unwrap();
  let msg = format!("{err:#}");
  assert!(msg.contains("macos/aarch64"), "{msg}");
  assert!(msg.contains("cargo install --locked --git"), "{msg}");
  assert!(msg.contains("--tag v0.16.0 arca"), "{msg}");
  let _ = fs::remove_dir_all(&dir);
}
