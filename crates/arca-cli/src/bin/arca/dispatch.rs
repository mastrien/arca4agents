//! Cada comando da CLI chama a função correspondente da biblioteca `arca`.

use arca::{
    AddOptions, BirthdayAddOptions, BirthdayEditOptions, BoardOptions, DatesListOptions, EditOptions, ListOptions,
    TrackedDateAddOptions, TrackedDateEditOptions, dates,
};
use arca::db_path_solver::get_db_path;
use arca::persistence::{Authors, Database};

use crate::args::{
    BirthdayCommands, Commands, ConfigCommands, DatesCommands, DecisionCommands, ProjectCommands, SyncCommands,
    UsageCommands,
};

/// `--agents` / `--only-agents` → quais autores mostrar.
fn authors(agents: bool, only_agents: bool) -> Authors {
    if only_agents { Authors::Agents } else if agents { Authors::All } else { Authors::User }
}

fn open_database() -> anyhow::Result<Database> {
    let db = Database::init(get_db_path()?)?;
    db.rollover_if_needed(dates::today())?;
    Ok(db)
}

pub(crate) fn run(action: Commands) -> anyhow::Result<()> {
    let db = open_database()?;

    match action {
        Commands::List {shelf, cart, id, project, agents, only_agents} => {
            arca::list(&db, ListOptions { shelf, cart, id, project: project.as_deref(), authors: authors(agents, only_agents) })
        }
        Commands::Add {title, daily, shelf, due, project, every, start, notes} => arca::add(&db, AddOptions {
            title: &title, daily, shelf, due: due.as_deref(), project: project.as_deref(),
            every, start: start.as_deref(), notes: notes.as_deref(),
        }),
        Commands::Review => arca::review(&db),
        Commands::Show {id} => arca::show(&db, id),
        Commands::Block {id, by} => arca::block(&db, id, by),
        Commands::Unblock {id, by} => arca::unblock(&db, id, by),
        Commands::Done {target} => arca::done(&db, target.target(), target.project.as_deref()),
        Commands::Edit {id, fields} => arca::edit(&db, id, EditOptions {
            title: fields.title.as_deref(),
            daily: fields.daily,
            due: fields.due.as_deref(),
            project: fields.project.as_deref(),
            every: fields.every.as_deref(),
            start: fields.start.as_deref(),
            notes: fields.notes.as_deref(),
        }),
        Commands::Delete {id} => arca::delete(&db, id),
        Commands::Take {target} => arca::take(&db, target.target(), target.project.as_deref()),
        Commands::PutBack {target} => arca::putback(&db, target.target(), target.project.as_deref()),
        Commands::Keep {target} => arca::keep(&db, target.target(), target.project.as_deref()),
        Commands::Check => arca::check(&db),
        Commands::History => arca::history(&db),
        Commands::Project {action} => run_project(&db, action),
        Commands::Board {project, agents, only_agents, width, window} => arca::board(&db, BoardOptions {
            project: project.as_deref(), authors: authors(agents, only_agents), width, window,
        }),
        Commands::Mcp {agent} => {
            let agent = arca::agent_name(agent.as_deref()).unwrap_or_else(|| "unknown".to_string());
            arca::mcp::serve(db, agent)
        }
        Commands::Suggestions {all} => arca::list_suggestions(&db, all),
        Commands::Log {agent, limit} => arca::agent_log(&db, agent.as_deref(), limit),
        Commands::Approve {id} => arca::approve(&db, id),
        Commands::Reject {id, reason} => arca::reject(&db, id, reason.as_deref()),
        Commands::Agents {all, window} => arca::agents(&db, all, window),
        Commands::Config {action} => run_config(&db, action),
        Commands::Serve {port, bind, no_qr} => arca::serve(db, &bind, port, !no_qr),
        Commands::Sync {action} => run_sync(&db, action),
        Commands::Usage {action} => run_usage(&db, action),
        Commands::Birthday {action} => run_birthday(&db, action),
        Commands::Dates {action} => run_dates(&db, action),
        Commands::Decisions {project, all} => arca::decisions_list(&db, project.as_deref(), all),
        Commands::Decision {action} => run_decision(&db, action),
        Commands::Ping {..} | Commands::Context {..} | Commands::Update {..} => unreachable!("handled in main"),
    }
}

fn run_project(db: &Database, action: ProjectCommands) -> anyhow::Result<()> {
    match action {
        ProjectCommands::Add {name, policy, private, public} => {
            let privacy = if private { Some(true) } else if public { Some(false) } else { None };
            arca::project_add(db, &name, policy.into(), privacy)
        }
        ProjectCommands::List => arca::project_list(db),
        ProjectCommands::Rename {name, new_name} => arca::project_rename(db, &name, &new_name),
        ProjectCommands::Delete {name} => arca::project_delete(db, &name),
        ProjectCommands::Window {name, minutes} => arca::project_window(db, &name, minutes.as_deref()),
        ProjectCommands::Policy {name, policy} => arca::project_policy(db, &name, policy.into()),
        ProjectCommands::Mute {name} => arca::project_mute(db, &name, true),
        ProjectCommands::Unmute {name} => arca::project_mute(db, &name, false),
        ProjectCommands::Private {name} => arca::project_private(db, &name, true),
        ProjectCommands::Public {name} => arca::project_private(db, &name, false),
        ProjectCommands::Link {name, folder} => arca::project_link(db, &name, folder.as_deref()),
        ProjectCommands::Unlink {folder} => arca::project_unlink(db, folder.as_deref()),
        ProjectCommands::Which {folder} => arca::project_which(db, folder.as_deref()),
    }
}

fn run_config(db: &Database, action: ConfigCommands) -> anyhow::Result<()> {
    match action {
        ConfigCommands::ActiveWindow {minutes} => arca::config_active_window(db, minutes),
        ConfigCommands::PrivateDefault {value} => arca::config_private_default(db, value.map(Into::into)),
        ConfigCommands::Sort {order} => arca::config_sort(db, order.map(Into::into)),
        ConfigCommands::ReviewWeeks {weeks} => arca::config_review_weeks(db, weeks),
        ConfigCommands::CartLimit {limit} => arca::config_cart_limit(db, limit.map(|l| l.0)),
        ConfigCommands::CartLifetime {days} => arca::config_cart_lifetime(db, days.map(|d| d.0)),
        ConfigCommands::CartAutoReturn {value} => arca::config_cart_auto_return(db, value.map(Into::into)),
    }
}

fn run_sync(db: &Database, action: SyncCommands) -> anyhow::Result<()> {
    match action {
        SyncCommands::Pair {code} => arca::sync_pair(db, &code),
        SyncCommands::Now => arca::sync_now(db),
        SyncCommands::Peers => arca::sync_peers(db),
        SyncCommands::Unpair {who} => arca::sync_unpair(db, &who),
        SyncCommands::RotateToken => arca::sync_rotate_token(db),
    }
}

fn run_usage(db: &Database, action: Option<UsageCommands>) -> anyhow::Result<()> {
    match action {
        None => arca::usage_show(db),
        Some(UsageCommands::Codex) => arca::usage_codex(db),
        Some(UsageCommands::Antigravity) => arca::usage_antigravity(db),
        Some(UsageCommands::Statusline) => unreachable!("handled in main"),
    }
}

fn run_birthday(db: &Database, action: Option<BirthdayCommands>) -> anyhow::Result<()> {
    match action {
        None => arca::birthday_list(db, None, false),
        Some(BirthdayCommands::List {group, by_date}) => arca::birthday_list(db, group.as_deref(), by_date),
        Some(BirthdayCommands::Add {name, date, group, note}) => arca::birthday_add(db, BirthdayAddOptions {
            name: &name,
            date: &date,
            group: group.as_deref(),
            note: note.as_deref(),
        }),
        Some(BirthdayCommands::Edit {id, name, date, group, year, note}) => arca::birthday_edit(db, id, BirthdayEditOptions {
            name: name.as_deref(),
            date: date.as_deref(),
            group: group.as_deref(),
            year: year.as_deref(),
            note: note.as_deref(),
        }),
        Some(BirthdayCommands::Delete {id}) => arca::birthday_delete(db, id),
    }
}

fn run_dates(db: &Database, action: Option<DatesCommands>) -> anyhow::Result<()> {
    match action {
        None => arca::dates_list(db, DatesListOptions::default()),
        Some(DatesCommands::List {days, project, only_events}) => arca::dates_list(db, DatesListOptions {
            days,
            project: project.as_deref(),
            only_events,
        }),
        Some(DatesCommands::Add {title, date, project, note}) => arca::dates_add(db, TrackedDateAddOptions {
            title: &title,
            date: &date,
            project: project.as_deref(),
            note: note.as_deref(),
        }),
        Some(DatesCommands::Edit {id, title, date, project, note}) => arca::dates_edit(db, id, TrackedDateEditOptions {
            title: title.as_deref(),
            date: date.as_deref(),
            project: project.as_deref(),
            note: note.as_deref(),
        }),
        Some(DatesCommands::Delete {id}) => arca::dates_delete(db, id),
    }
}

fn run_decision(db: &Database, action: DecisionCommands) -> anyhow::Result<()> {
    match action {
        DecisionCommands::Show {id} => arca::decision_show(db, id),
        DecisionCommands::Decide {id, approve, reject, option, notes} => {
            arca::decision_decide(db, id, approve, reject, option, notes.as_deref())
        }
        DecisionCommands::Reopen {id} => arca::decision_reopen(db, id),
    }
}
