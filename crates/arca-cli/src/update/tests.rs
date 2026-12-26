mod flow;
mod install;
mod validation;

use std::sync::Arc;
use std::thread;

use super::*;

use sha2::{Digest, Sha256};
use super::install::{NONCE, STALE_BACKUP_PREFIX, TEMP_FILE_PREFIX};
use std::sync::atomic::Ordering;
use super::checksum::format_sha256_hex;
use super::github::{MAX_REDIRECTS, get_following_redirects, resolve_redirect_url};
use super::version::parse_version_output;

fn sha256_hex_of(bytes: &[u8]) -> String {
  let digest = Sha256::digest(bytes);
  format_sha256_hex(digest.as_slice())
}

fn temp_test_dir(name: &str) -> PathBuf {
  let seq = NONCE.fetch_add(1, Ordering::Relaxed);
  let dir = std::env::temp_dir().join(format!("arca-update-test-{name}-{}-{seq}", std::process::id()));
  let _ = fs::remove_dir_all(&dir);
  fs::create_dir_all(&dir).unwrap();
  dir
}

fn spawn_mock_server(routes: Vec<(String, u16, Vec<u8>)>) -> (String, thread::JoinHandle<()>) {
  let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
  let port = server.server_addr().to_ip().unwrap().port();
  let base = format!("http://127.0.0.1:{port}");
  let routes = Arc::new(routes);
  let expected_requests = routes.len();
  let handle = thread::spawn(move || {
    for req in server.incoming_requests().take(expected_requests) {
      let url = req.url().to_string();
      if let Some((_, status, body)) = routes.iter().find(|(path, _, _)| *path == url) {
        let _ = req.respond(tiny_http::Response::from_data(body.clone()).with_status_code(*status));
      } else {
        let _ = req.respond(tiny_http::Response::from_string("not found").with_status_code(404));
      }
    }
  });
  (base, handle)
}
