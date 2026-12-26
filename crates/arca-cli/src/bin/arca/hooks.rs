//! Comandos que rodam dentro de hooks: engolem erros e panics e registram em `ping-errors.log`.

use arca::{Ping, dates};
use arca::db_path_solver::get_db_path;
use arca::persistence::Database;

/// Grava a cota da statusline engolindo erros e panics (vão para `ping-errors.log`).
pub(super) fn silent_statusline() -> String {
    use std::io::Read;
    std::panic::set_hook(Box::new(|_| {}));
    let result = std::panic::catch_unwind(|| -> anyhow::Result<String> {
        let mut raw = String::new();
        std::io::stdin().read_to_string(&mut raw)?;
        let input: serde_json::Value = serde_json::from_str(&raw)?;
        let db = Database::init(get_db_path()?)?;
        arca::usage_statusline(&db, &input)
    });
    match result {
        Ok(Ok(line)) => line,
        Ok(Err(error)) => {
            log_ping_error(&format!("statusline: {error:#}"));
            String::new()
        }
        Err(_) => {
            log_ping_error("statusline: panic");
            String::new()
        }
    }
}

pub(super) fn silent_ping(options: Ping) {
    silent_hook("ping", || {
        let db = Database::init(get_db_path()?)?;
        // A virada do dia não pode impedir o registro da sessão.
        let _ = db.rollover_if_needed(dates::today());
        arca::ping(&db, options)
    });
}

/// Executa um comando de hook engolindo erros e panics; falhas vão para `ping-errors.log` ao lado do banco.
pub(super) fn silent_hook(name: &str, run: impl FnOnce() -> anyhow::Result<()>) {
    std::panic::set_hook(Box::new(|_| {}));
    let message = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(Ok(())) => return,
        Ok(Err(error)) => format!("{error:#}"),
        Err(_) => "panic".to_string(),
    };
    log_ping_error(&format!("{name}: {message}"));
}

fn log_ping_error(message: &str) {
    use std::io::Write;
    let Ok(db_path) = get_db_path() else { return };
    let log_path = db_path.with_file_name("ping-errors.log");
    // Mantém o arquivo pequeno: recomeça quando passa de 64 KiB.
    let too_big = std::fs::metadata(&log_path).is_ok_and(|m| m.len() > 64 * 1024);
    let file = std::fs::OpenOptions::new().create(true).append(!too_big).write(true).truncate(too_big).open(&log_path);
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{} {}", dates::now().format(dates::DATETIME_FORMAT), message);
    }
}
