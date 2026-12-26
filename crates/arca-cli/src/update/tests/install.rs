use super::*;

#[test]
fn rejects_empty_body_and_oversized_binary_cleaning_temp_files() {
  let dir = temp_test_dir("size-bounds");
  let agent = http_agent(false);

  // 1. Corpo vazio (mesmo com SHA-256 correspondente ao conteúdo vazio) é recusado.
  let empty_sha = parse_sha256_hex(&sha256_hex_of(b"")).unwrap();
  let (base_empty, h_empty) = spawn_mock_server(vec![("/empty".into(), 200, Vec::new())]);
  let err_empty = download_and_verify_to_temp(
    &agent, &format!("{base_empty}/empty"), &dir, &empty_sha, "0.16.0", false, 1024, &|_, _| Ok(()),
  ).err().unwrap();
  h_empty.join().unwrap();
  assert!(format!("{err_empty:#}").contains("vazio"), "{err_empty:#}");

  // 2. Corpo acima do limite máximo é recusado.
  let big = vec![b'A'; 65];
  let big_sha = parse_sha256_hex(&sha256_hex_of(&big)).unwrap();
  let (base_big, h_big) = spawn_mock_server(vec![("/big".into(), 200, big)]);
  let err_big = download_and_verify_to_temp(
    &agent, &format!("{base_big}/big"), &dir, &big_sha, "0.16.0", false, 64, &|_, _| Ok(()),
  ).err().unwrap();
  h_big.join().unwrap();
  assert!(format!("{err_big:#}").contains("excede o limite"), "{err_big:#}");

  let leftovers: Vec<_> = fs::read_dir(&dir).unwrap().flatten()
    .filter(|e| e.file_name().to_string_lossy().starts_with(TEMP_FILE_PREFIX))
    .collect();
  assert!(leftovers.is_empty(), "arquivos temporários devem ser limpos: {leftovers:?}");
  let _ = fs::remove_dir_all(&dir);
}

#[test]
fn replace_binary_succeeds_while_target_is_locked_for_write() {
  let dir = temp_test_dir("locked-swap");
  let target = dir.join(if cfg!(windows) { "arca.exe" } else { "arca" });
  let staged = dir.join(if cfg!(windows) { ".arca-update-test.exe" } else { ".arca-update-test.tmp" });
  fs::write(&target, b"running-mcp-old").unwrap();
  fs::write(&staged, b"fresh-binary-new").unwrap();

  // Simula um processo `arca mcp` mantendo o executável aberto (no Windows: sem share de escrita,
  // mas permitindo rename/delete share como o loader PE faz).
  #[cfg(windows)]
  let _held = {
    use std::os::windows::fs::OpenOptionsExt;
    OpenOptions::new().read(true).share_mode(1 | 4).open(&target).unwrap()
  };
  #[cfg(unix)]
  let _held = fs::File::open(&target).unwrap();

  replace_binary(&staged, &target).unwrap();
  assert_eq!(fs::read(&target).unwrap(), b"fresh-binary-new");
  assert!(!staged.exists());

  drop(_held);
  cleanup_stale_backups(&dir);
  let backups: Vec<_> = fs::read_dir(&dir).unwrap().flatten()
    .filter(|e| e.file_name().to_string_lossy().starts_with(STALE_BACKUP_PREFIX))
    .collect();
  assert!(backups.is_empty(), "backup deve sumir após liberar o lock: {backups:?}");
  let _ = fs::remove_dir_all(&dir);
}

#[test]
fn verify_binary_version_executes_and_validates_stdout() {
  let dir = temp_test_dir("verify-bin");

  #[cfg(windows)]
  let (good_bin, bad_bin, fail_bin) = {
    let good = dir.join("good.cmd");
    let bad = dir.join("bad.cmd");
    let fail = dir.join("fail.cmd");
    fs::write(&good, "@echo off\r\necho arca 0.16.0\r\n").unwrap();
    fs::write(&bad, "@echo off\r\necho arca 0.15.0\r\n").unwrap();
    fs::write(&fail, "@echo off\r\nexit /b 1\r\n").unwrap();
    (good, bad, fail)
  };

  #[cfg(unix)]
  let (good_bin, bad_bin, fail_bin) = {
    use std::os::unix::fs::PermissionsExt;
    let good = dir.join("good.sh");
    let bad = dir.join("bad.sh");
    let fail = dir.join("fail.sh");
    fs::write(&good, "#!/bin/sh\necho 'arca 0.16.0'\n").unwrap();
    fs::write(&bad, "#!/bin/sh\necho 'arca 0.15.0'\n").unwrap();
    fs::write(&fail, "#!/bin/sh\nexit 1\n").unwrap();
    for p in [&good, &bad, &fail] {
      fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
    }
    (good, bad, fail)
  };

  assert!(verify_binary_version(&good_bin, "0.16.0").is_ok());
  let mismatch = verify_binary_version(&bad_bin, "0.16.0").unwrap_err();
  assert!(format!("{mismatch:#}").contains("difere do release esperado"), "{mismatch:#}");
  let failed = verify_binary_version(&fail_bin, "0.16.0").unwrap_err();
  assert!(format!("{failed:#}").contains("retornou erro"), "{failed:#}");
  assert!(parse_version_output("outro-bin 0.16.0\n", "0.16.0").is_err());

  let _ = fs::remove_dir_all(&dir);
}

#[test]
fn replace_binary_restores_target_if_swap_fails() {
  let dir = temp_test_dir("rollback");
  let target = dir.join(if cfg!(windows) { "arca.exe" } else { "arca" });
  let missing_staged = dir.join("nao-existe.tmp");
  fs::write(&target, b"original-intact").unwrap();

  assert!(replace_binary(&missing_staged, &target).is_err());
  assert_eq!(fs::read(&target).unwrap(), b"original-intact", "target deve permanecer intacto após falha");
  let _ = fs::remove_dir_all(&dir);
}
