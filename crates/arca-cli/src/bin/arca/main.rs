mod args;
mod dispatch;
mod hooks;
#[cfg(test)]
mod tests;

use clap::Parser;
use colored::Colorize;
use std::process::ExitCode;

use arca::Ping;
use arca::db_path_solver::get_db_path;
use arca::persistence::Database;

use args::{Cli, Commands, UsageCommands};
use hooks::{silent_hook, silent_ping, silent_statusline};

fn main() -> ExitCode {
    let args = Cli::parse();

    if let Commands::Ping { state, agent, session, cwd, task } = &args.action {
        // Roda dentro de hooks: nunca pode falhar o hook nem escrever no stdout.
        let options = Ping {
            state: state.map(Into::into),
            agent: agent.as_deref(),
            session: session.as_deref(),
            cwd: cwd.as_deref(),
            task: *task,
        };
        silent_ping(options);
        return ExitCode::SUCCESS;
    }

    if let Commands::Context { agent, format } = &args.action {
        // Também roda em hooks: uma falha vai para o log, nunca para o stdout nem para o código de saída.
        silent_hook("context", || arca::context(&Database::init(get_db_path()?)?, agent.as_deref(), (*format).into()));
        return ExitCode::SUCCESS;
    }

    if let Commands::Usage { action: Some(UsageCommands::Statusline) } = &args.action {
        // Roda o tempo todo dentro do Claude Code: nunca falha, só imprime a linha.
        println!("{}", silent_statusline());
        return ExitCode::SUCCESS;
    }

    if let Commands::Update { check, version, force } = &args.action {
        // Não depende de abrir/migrar o banco local: permite atualizar mesmo antes da primeira execução.
        return exit_code(arca::update::run(arca::update::UpdateOptions {
            check: *check,
            version: version.as_deref(),
            force: *force,
        }));
    }

    exit_code(dispatch::run(args.action))
}

fn exit_code(result: anyhow::Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{} {:#}", "error:".red().bold(), error);
            ExitCode::FAILURE
        }
    }
}
