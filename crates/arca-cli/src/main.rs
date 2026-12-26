use arca::persistence::{Authors, Database, Policy, SessionState, TaskSort};
use arca::ContextFormat;
use arca::{
    dates, AddOptions, BirthdayAddOptions, BirthdayEditOptions, BoardOptions, DatesListOptions, EditOptions,
    ListOptions, Ping, Target, TrackedDateAddOptions, TrackedDateEditOptions,
};
use clap::{Args, Parser, Subcommand, ValueEnum};
use colored::Colorize;
use std::process::ExitCode;

use arca::db_path_solver::get_db_path;

/// Arca's Task Manager
#[derive(Parser)]
#[command(name = "arca", version, about = "Arca's Task Manager")]
struct Cli {
    /// Command to execute
    #[command(subcommand)]
    action: Commands,
}

#[derive(Args)]
#[group(required=true, multiple=true)]
struct EditArgs {
    /// Edit task's title
    #[arg(short, long)]
    title: Option<String>,

    /// Edit task's daily
    #[arg(short, long)]
    daily: Option<bool>,

    /// Due date (AAAA-MM-DD, hoje, amanhã, +3d) or "none" to clear
    #[arg(long)]
    due: Option<String>,

    /// Project name or "none" to remove from its project
    #[arg(short, long)]
    project: Option<String>,

    /// Repeat every N days (2..=3650) or "none" to clear
    #[arg(long)]
    every: Option<String>,

    /// Start date for periodic tasks (AAAA-MM-DD, hoje, amanhã, +Nd)
    #[arg(long)]
    start: Option<String>,

    /// Notes (up to 4000 characters) or "none" to clear
    #[arg(long)]
    notes: Option<String>,
}

/// Which task: by position (as shown by `list`) or by --id
#[derive(Args)]
struct TargetArgs {
    /// Task position
    #[arg(required_unless_present = "id", conflicts_with = "id")]
    position: Option<usize>,

    /// Task id instead of position
    #[arg(long)]
    id: Option<i64>,

    /// Count positions inside this project's list (`list --project`)
    #[arg(short, long)]
    project: Option<String>,
}

impl TargetArgs {
    fn target(&self) -> Target {
        match (self.id, self.position) {
            (Some(id), _) => Target::Id(id),
            (None, Some(position)) => Target::Position(position),
            (None, None) => unreachable!("clap requires position or --id"),
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum PolicyArg {
    /// Agents can only read
    None,
    /// Agents manage only the tasks they created
    Own,
    /// Agents manage every task of the project
    All,
}

impl From<PolicyArg> for Policy {
    fn from(value: PolicyArg) -> Self {
        match value {
            PolicyArg::None => Policy::None,
            PolicyArg::Own => Policy::Own,
            PolicyArg::All => Policy::All,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum StateArg {
    Working,
    Waiting,
    Ended,
}

impl From<StateArg> for SessionState {
    fn from(value: StateArg) -> Self {
        match value {
            StateArg::Working => SessionState::Working,
            StateArg::Waiting => SessionState::Waiting,
            StateArg::Ended => SessionState::Ended,
        }
    }
}

#[derive(Subcommand)]
enum Commands {
    /// List your tasks
    List {
        /// Show tasks on shelf
        #[arg(short, long)]
        shelf: bool,

        /// Show tasks on cart
        #[arg(short, long)]
        cart: bool,

        /// Show ids
        #[arg(long)]
        id: bool,

        /// Only tasks of this project
        #[arg(short, long)]
        project: Option<String>,

        /// Also show tasks created by agents
        #[arg(long, conflicts_with = "only_agents")]
        agents: bool,

        /// Show only tasks created by agents
        #[arg(long)]
        only_agents: bool,
    },
    /// Register a new task
    Add {
        /// Task title
        #[arg(required=true, num_args = 1)]
        title: String,

        /// Is task daily?
        #[arg(short, long, conflicts_with = "every")]
        daily: bool,

        /// Put it on the shelf instead of the cart
        #[arg(short, long)]
        shelf: bool,

        /// Due date, just for reference (AAAA-MM-DD, hoje, amanhã, +3d)
        #[arg(long)]
        due: Option<String>,

        /// Project name
        #[arg(short, long)]
        project: Option<String>,

        /// Repeat every N days (2..=3650)
        #[arg(long)]
        every: Option<i64>,

        /// Start date for periodic tasks (requires --every; AAAA-MM-DD, hoje, amanhã, +Nd)
        #[arg(long, requires = "every")]
        start: Option<String>,

        /// Notes: free text, line breaks allowed (up to 4000 characters)
        #[arg(long)]
        notes: Option<String>,
    },
    /// Go through shelf tasks that have not changed for weeks, one at a time
    Review,
    /// Show one task with its notes
    Show {
        /// Task id
        #[arg(required=true)]
        id: i64,
    },
    /// Say that a task depends on another one, which must be done first
    Block {
        /// Id of the blocked task
        id: i64,

        /// Id of the task that blocks it
        #[arg(long)]
        by: i64,
    },
    /// Remove what `block` created
    Unblock {
        /// Id of the blocked task
        id: i64,

        /// Id of the task that blocks it
        #[arg(long)]
        by: i64,
    },
    /// Mark task as done
    Done {
        #[command(flatten)]
        target: TargetArgs,
    },
    /// Edit task's metadata
    Edit {
        /// Task id to edit
        #[arg(required=true)]
        id: i64,
        /// Task's fields
        #[command(flatten)]
        fields: EditArgs,
    },
    /// Delete task
    Delete {
        /// Task id
        #[arg(required=true)]
        id: i64,
    },
    /// Take task from shelf
    Take {
        #[command(flatten)]
        target: TargetArgs,
    },
    /// Put a task back on the shelf
    PutBack {
        #[command(flatten)]
        target: TargetArgs,
    },
    /// Restart the time a cart task has left (see `config cart-lifetime`)
    Keep {
        #[command(flatten)]
        target: TargetArgs,
    },
    /// (Legacy) Archive done tasks now; the day rollover is automatic
    Check,
    /// Check all tasks you've already done
    History,
    /// Manage projects and their linked folders
    Project {
        #[command(subcommand)]
        action: ProjectCommands,
    },
    /// Record agent activity (meant for hooks; reads the hook JSON from stdin, never prints)
    Ping {
        /// Session state; if omitted, derived from the hook's `hook_event_name`
        #[arg(long, value_enum)]
        state: Option<StateArg>,

        /// Agent name (default: $ARCA_AGENT)
        #[arg(long)]
        agent: Option<String>,

        /// Session id (default: `session_id` from stdin)
        #[arg(long)]
        session: Option<String>,

        /// Working directory (default: `cwd` from stdin, then the current one)
        #[arg(long)]
        cwd: Option<String>,

        /// Link the session to the task it is working on
        #[arg(long)]
        task: Option<i64>,
    },
    /// Give the agent the decision answers its session has not seen yet (meant for hooks)
    Context {
        /// Agent name (default: $ARCA_AGENT)
        #[arg(long)]
        agent: Option<String>,

        /// Output format: text (Claude Code, Codex) or antigravity (JSON with injectSteps)
        #[arg(long, value_enum, default_value = "text")]
        format: ContextFormatArg,
    },
    /// List changes proposed by agents
    Suggestions {
        /// Include approved and rejected ones
        #[arg(long)]
        all: bool,
    },
    /// Audit trail of what agents did through MCP (most recent first)
    Log {
        /// Only this agent (e.g. claude-code)
        #[arg(long)]
        agent: Option<String>,

        /// How many entries to show
        #[arg(long, default_value_t = 50)]
        limit: i64,
    },
    /// Apply a change proposed by an agent
    Approve { id: i64 },
    /// Discard a change proposed by an agent
    Reject {
        id: i64,
        /// Why (optional); the agent reads it in `list_suggestions`
        #[arg(long, short = 'm')]
        reason: Option<String>,
    },
    /// Board view: Shelf | Cart | Done today, plus agent activity
    Board {
        /// Only tasks of this project
        #[arg(short, long)]
        project: Option<String>,

        /// Also show tasks created by agents
        #[arg(long, conflicts_with = "only_agents")]
        agents: bool,

        /// Show only tasks created by agents
        #[arg(long)]
        only_agents: bool,

        /// Terminal width (default: detected)
        #[arg(long)]
        width: Option<usize>,

        /// Minutes without a signal before "working" becomes "possibly stopped"
        #[arg(long)]
        window: Option<i64>,
    },
    /// Run the MCP server for AI agents (stdio)
    Mcp {
        /// Agent name used as `created_by` (default: $ARCA_AGENT)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Show agent sessions per project
    Agents {
        /// Include sessions that ended more than 24h ago
        #[arg(long)]
        all: bool,

        /// Minutes without a signal before "working" becomes "possibly stopped"
        #[arg(long)]
        window: Option<i64>,
    },
    /// Read or change settings
    Config {
        #[command(subcommand)]
        action: ConfigCommands,
    },
    /// Run the sync server for the home network (shows the pairing QR code)
    Serve {
        /// Port to listen on
        #[arg(long, default_value_t = arca_core::net::DEFAULT_PORT)]
        port: u16,

        /// Address to listen on
        #[arg(long, default_value = "0.0.0.0")]
        bind: String,

        /// Don't print the QR code
        #[arg(long)]
        no_qr: bool,
    },
    /// Sync with paired servers
    Sync {
        #[command(subcommand)]
        action: SyncCommands,
    },
    /// Agents' usage quota: show the latest readings or collect new ones
    Usage {
        #[command(subcommand)]
        action: Option<UsageCommands>,
    },
    /// Manage birthdays grouped by person group
    #[command(visible_alias = "bday")]
    Birthday {
        #[command(subcommand)]
        action: Option<BirthdayCommands>,
    },
    /// Track upcoming dates, events, deadlines, and birthdays
    #[command(visible_aliases = ["date", "datas"])]
    Dates {
        #[command(subcommand)]
        action: Option<DatesCommands>,
    },
    /// List pending (or all) agent decision requests
    Decisions {
        /// Filter by project name
        #[arg(short, long)]
        project: Option<String>,

        /// Include decided and cancelled decisions
        #[arg(long)]
        all: bool,
    },
    /// Show, answer, or reopen a decision
    Decision {
        #[command(subcommand)]
        action: DecisionCommands,
    },
    /// Update the `arca` binary (CLI, hooks, and MCP server) from GitHub Releases
    #[command(visible_alias = "self-update")]
    Update {
        /// Only check whether a newer version is available without installing
        #[arg(long, conflicts_with = "force")]
        check: bool,

        /// Install a specific release version (e.g. 0.15.0 or v0.15.0)
        #[arg(long)]
        version: Option<String>,

        /// Reinstall even if already on the same or a newer version
        #[arg(long)]
        force: bool,
    },
}

#[derive(Subcommand)]
enum DecisionCommands {
    /// Show full details of a decision
    Show { id: i64 },
    /// Answer (or edit the answer of) a decision
    Decide {
        id: i64,

        /// Approve an approval decision
        #[arg(long, conflicts_with = "reject")]
        approve: bool,

        /// Reject an approval decision
        #[arg(long, conflicts_with = "approve")]
        reject: bool,

        /// Select option id (repeat for multiple-choice decisions)
        #[arg(long)]
        option: Vec<String>,

        /// Free-form notes
        #[arg(long)]
        notes: Option<String>,
    },
    /// Reopen a decided decision back to pending
    Reopen { id: i64 },
}

#[derive(Subcommand)]
enum DatesCommands {
    /// List upcoming dates (events, task deadlines, and birthdays)
    List {
        /// Limit horizon to N days from today (overdue always shown)
        #[arg(long)]
        days: Option<i64>,

        /// Filter by project name
        #[arg(short, long)]
        project: Option<String>,

        /// Show only standalone tracked events
        #[arg(long)]
        only_events: bool,
    },
    /// Add a standalone tracked date or event (date: AAAA-MM-DD, DD/MM/AAAA, hoje, amanhã, +3d)
    Add {
        /// Title
        title: String,

        /// Date (AAAA-MM-DD, DD/MM/AAAA, hoje, amanhã, +3d)
        date: String,

        /// Optional project name
        #[arg(short, long)]
        project: Option<String>,

        /// Optional note
        #[arg(short, long)]
        note: Option<String>,
    },
    /// Edit a tracked date
    Edit {
        /// Date id
        id: i64,

        /// New title
        #[arg(short, long)]
        title: Option<String>,

        /// New date (AAAA-MM-DD, DD/MM/AAAA, hoje, amanhã, +3d)
        #[arg(short, long)]
        date: Option<String>,

        /// Project name (or "none" to clear)
        #[arg(short, long)]
        project: Option<String>,

        /// Note (or "none" to clear)
        #[arg(short, long)]
        note: Option<String>,
    },
    /// Dismiss or remove a standalone tracked date
    #[command(visible_aliases = ["done", "rm", "dismiss"])]
    Delete {
        /// Date id
        id: i64,
    },
}

#[derive(Subcommand)]
enum BirthdayCommands {
    /// List birthdays grouped by group (or sorted by date with --by-date)
    List {
        /// Filter by group name
        #[arg(short, long)]
        group: Option<String>,

        /// Sort flat list by upcoming date instead of grouping
        #[arg(long)]
        by_date: bool,
    },
    /// Add a person's birthday (date: DD/MM, DD/MM/AAAA, or AAAA-MM-DD)
    Add {
        /// Person name
        name: String,

        /// Birthday date (DD/MM, DD/MM/AAAA, or AAAA-MM-DD)
        date: String,

        /// Group name (default: Geral)
        #[arg(short, long)]
        group: Option<String>,

        /// Optional note
        #[arg(short, long)]
        note: Option<String>,
    },
    /// Edit a birthday entry
    Edit {
        /// Birthday id
        id: i64,

        /// New name
        #[arg(long)]
        name: Option<String>,

        /// New date (DD/MM, DD/MM/AAAA, or AAAA-MM-DD)
        #[arg(short, long)]
        date: Option<String>,

        /// Group name (or "none" to reset to Geral)
        #[arg(short, long)]
        group: Option<String>,

        /// Birth year (or "none" to clear)
        #[arg(long)]
        year: Option<String>,

        /// Note (or "none" to clear)
        #[arg(short, long)]
        note: Option<String>,
    },
    /// Delete a birthday entry
    Delete {
        /// Birthday id
        id: i64,
    },
}

#[derive(Subcommand)]
enum UsageCommands {
    /// Claude Code statusline: records `rate_limits` from the stdin JSON and prints the line
    Statusline,
    /// Ask Codex for its limits (runs `codex app-server`) and record them
    Codex,
    /// Ask Antigravity for its limits (runs `agy usage --json`) and record them
    Antigravity,
}

#[derive(Subcommand)]
enum SyncCommands {
    /// Pair with a server using its pairing code (the QR code JSON, or @file)
    Pair { code: String },
    /// Sync now with every paired server
    Now,
    /// List paired servers
    Peers,
    /// Forget a paired server (by name or device id)
    Unpair { who: String },
    /// Change this server's token (every paired device must pair again)
    RotateToken,
}

#[derive(Subcommand)]
enum ProjectCommands {
    /// Create a project
    Add {
        name: String,

        /// What agents may do with the project's tasks
        #[arg(long, value_enum, default_value_t = PolicyArg::Own)]
        policy: PolicyArg,

        /// Mark the project as private (completely invisible via MCP)
        #[arg(long, conflicts_with = "public")]
        private: bool,

        /// Mark the project as public (overrides private-default)
        #[arg(long, conflicts_with = "private")]
        public: bool,
    },
    /// List projects with folders and task counts
    List,
    /// Rename a project
    Rename { name: String, new_name: String },
    /// Delete a project (its tasks stay, without project)
    Delete { name: String },
    /// Show or change the "active now" window of a project, in minutes ("none" = global)
    Window { name: String, minutes: Option<String> },
    /// Change the agent policy of a project
    Policy {
        name: String,
        #[arg(value_enum)]
        policy: PolicyArg,
    },
    /// Mute a project: it leaves the apps' project pickers and filters, but stays in history and stats
    Mute { name: String },
    /// Unmute a project
    Unmute { name: String },
    /// Mark a project as private (completely invisible and inaccessible via MCP)
    Private { name: String },
    /// Make a private project visible via MCP again
    Public { name: String },
    /// Link a folder to a project (default: current folder)
    Link { name: String, folder: Option<String> },
    /// Unlink a folder (default: current folder)
    Unlink { folder: Option<String> },
    /// Show which project a folder belongs to (default: current folder)
    Which { folder: Option<String> },
}

#[derive(Clone, Copy, ValueEnum)]
enum ContextFormatArg {
    Text,
    Antigravity,
}

impl From<ContextFormatArg> for ContextFormat {
    fn from(value: ContextFormatArg) -> Self {
        match value {
            ContextFormatArg::Text => ContextFormat::Text,
            ContextFormatArg::Antigravity => ContextFormat::Antigravity,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum ToggleArg {
    On,
    Off,
}

impl From<ToggleArg> for bool {
    fn from(value: ToggleArg) -> Self {
        matches!(value, ToggleArg::On)
    }
}

#[derive(Subcommand)]
enum ConfigCommands {
    /// Minutes an agent counts as "working" after its last signal (default 10)
    ActiveWindow { minutes: Option<i64> },
    /// Hide unassigned tasks from MCP and default new projects to private (on/off)
    PrivateDefault {
        #[arg(value_enum)]
        value: Option<ToggleArg>,
    },
    /// Order of cart and shelf on this device: oldest (default), newest or due (closest first)
    Sort {
        #[arg(value_enum)]
        order: Option<SortArg>,
    },
    /// Weeks without changes before a shelf task enters `arca review`: 1 to 52 (default 4). Syncs
    ReviewWeeks { weeks: Option<i64> },
    /// How many of your tasks fit in the cart before a warning: 1 to 99, or none (default). Syncs
    CartLimit {
        #[arg(value_parser = parse_optional_number)]
        limit: Option<OptionalNumber>,
    },
    /// Days a task can stay in the cart before it is flagged: 1 to 365, or none (default). Syncs
    CartLifetime {
        #[arg(value_parser = parse_optional_number)]
        days: Option<OptionalNumber>,
    },
    /// Put tasks past their lifetime back on the shelf at the day rollover (on/off, default off). Syncs
    CartAutoReturn {
        #[arg(value_enum)]
        value: Option<ToggleArg>,
    },
}

/// Número ou `none`. O tipo existe para o clap não confundir `none` com o argumento ausente.
#[derive(Clone, Copy)]
struct OptionalNumber(Option<i64>);

fn parse_optional_number(value: &str) -> Result<OptionalNumber, String> {
    if value.eq_ignore_ascii_case("none") {
        return Ok(OptionalNumber(None));
    }
    value.parse().map(|n| OptionalNumber(Some(n))).map_err(|_| "use um número ou none".to_string())
}

#[derive(Clone, Copy, ValueEnum)]
enum SortArg {
    Oldest,
    Newest,
    Due,
}

impl From<SortArg> for TaskSort {
    fn from(value: SortArg) -> Self {
        match value {
            SortArg::Oldest => TaskSort::Oldest,
            SortArg::Newest => TaskSort::Newest,
            SortArg::Due => TaskSort::Due,
        }
    }
}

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
        return match arca::update::run(arca::update::UpdateOptions {
            check: *check,
            version: version.as_deref(),
            force: *force,
        }) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{} {:#}", "error:".red().bold(), error);
                ExitCode::FAILURE
            }
        };
    }

    match run(args.action) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{} {:#}", "error:".red().bold(), error);
            ExitCode::FAILURE
        }
    }
}

/// `--agents` / `--only-agents` → quais autores mostrar.
fn authors(agents: bool, only_agents: bool) -> Authors {
    if only_agents { Authors::Agents } else if agents { Authors::All } else { Authors::User }
}

fn open_database() -> anyhow::Result<Database> {
    let db = Database::init(get_db_path()?)?;
    db.rollover_if_needed(dates::today())?;
    Ok(db)
}

fn run(action: Commands) -> anyhow::Result<()> {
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
        Commands::Project {action} => match action {
            ProjectCommands::Add {name, policy, private, public} => {
                let privacy = if private { Some(true) } else if public { Some(false) } else { None };
                arca::project_add(&db, &name, policy.into(), privacy)
            }
            ProjectCommands::List => arca::project_list(&db),
            ProjectCommands::Rename {name, new_name} => arca::project_rename(&db, &name, &new_name),
            ProjectCommands::Delete {name} => arca::project_delete(&db, &name),
            ProjectCommands::Window {name, minutes} => arca::project_window(&db, &name, minutes.as_deref()),
            ProjectCommands::Policy {name, policy} => arca::project_policy(&db, &name, policy.into()),
            ProjectCommands::Mute {name} => arca::project_mute(&db, &name, true),
            ProjectCommands::Unmute {name} => arca::project_mute(&db, &name, false),
            ProjectCommands::Private {name} => arca::project_private(&db, &name, true),
            ProjectCommands::Public {name} => arca::project_private(&db, &name, false),
            ProjectCommands::Link {name, folder} => arca::project_link(&db, &name, folder.as_deref()),
            ProjectCommands::Unlink {folder} => arca::project_unlink(&db, folder.as_deref()),
            ProjectCommands::Which {folder} => arca::project_which(&db, folder.as_deref()),
        },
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
        Commands::Config {action} => match action {
            ConfigCommands::ActiveWindow {minutes} => arca::config_active_window(&db, minutes),
            ConfigCommands::PrivateDefault {value} => arca::config_private_default(&db, value.map(Into::into)),
            ConfigCommands::Sort {order} => arca::config_sort(&db, order.map(Into::into)),
            ConfigCommands::ReviewWeeks {weeks} => arca::config_review_weeks(&db, weeks),
            ConfigCommands::CartLimit {limit} => arca::config_cart_limit(&db, limit.map(|l| l.0)),
            ConfigCommands::CartLifetime {days} => arca::config_cart_lifetime(&db, days.map(|d| d.0)),
            ConfigCommands::CartAutoReturn {value} => arca::config_cart_auto_return(&db, value.map(Into::into)),
        },
        Commands::Serve {port, bind, no_qr} => arca::serve(db, &bind, port, !no_qr),
        Commands::Sync {action} => match action {
            SyncCommands::Pair {code} => arca::sync_pair(&db, &code),
            SyncCommands::Now => arca::sync_now(&db),
            SyncCommands::Peers => arca::sync_peers(&db),
            SyncCommands::Unpair {who} => arca::sync_unpair(&db, &who),
            SyncCommands::RotateToken => arca::sync_rotate_token(&db),
        },
        Commands::Usage {action} => match action {
            None => arca::usage_show(&db),
            Some(UsageCommands::Codex) => arca::usage_codex(&db),
            Some(UsageCommands::Antigravity) => arca::usage_antigravity(&db),
            Some(UsageCommands::Statusline) => unreachable!("handled in main"),
        },
        Commands::Birthday {action} => match action {
            None => arca::birthday_list(&db, None, false),
            Some(BirthdayCommands::List {group, by_date}) => arca::birthday_list(&db, group.as_deref(), by_date),
            Some(BirthdayCommands::Add {name, date, group, note}) => arca::birthday_add(&db, BirthdayAddOptions {
                name: &name,
                date: &date,
                group: group.as_deref(),
                note: note.as_deref(),
            }),
            Some(BirthdayCommands::Edit {id, name, date, group, year, note}) => arca::birthday_edit(&db, id, BirthdayEditOptions {
                name: name.as_deref(),
                date: date.as_deref(),
                group: group.as_deref(),
                year: year.as_deref(),
                note: note.as_deref(),
            }),
            Some(BirthdayCommands::Delete {id}) => arca::birthday_delete(&db, id),
        },
        Commands::Dates {action} => match action {
            None => arca::dates_list(&db, DatesListOptions::default()),
            Some(DatesCommands::List {days, project, only_events}) => arca::dates_list(&db, DatesListOptions {
                days,
                project: project.as_deref(),
                only_events,
            }),
            Some(DatesCommands::Add {title, date, project, note}) => arca::dates_add(&db, TrackedDateAddOptions {
                title: &title,
                date: &date,
                project: project.as_deref(),
                note: note.as_deref(),
            }),
            Some(DatesCommands::Edit {id, title, date, project, note}) => arca::dates_edit(&db, id, TrackedDateEditOptions {
                title: title.as_deref(),
                date: date.as_deref(),
                project: project.as_deref(),
                note: note.as_deref(),
            }),
            Some(DatesCommands::Delete {id}) => arca::dates_delete(&db, id),
        },
        Commands::Decisions {project, all} => arca::decisions_list(&db, project.as_deref(), all),
        Commands::Decision {action} => match action {
            DecisionCommands::Show {id} => arca::decision_show(&db, id),
            DecisionCommands::Decide {id, approve, reject, option, notes} => {
                arca::decision_decide(&db, id, approve, reject, option, notes.as_deref())
            }
            DecisionCommands::Reopen {id} => arca::decision_reopen(&db, id),
        },
        Commands::Ping {..} | Commands::Context {..} | Commands::Update {..} => unreachable!("handled in main"),
    }
}

/// Grava a cota da statusline engolindo erros e panics (vão para `ping-errors.log`).
fn silent_statusline() -> String {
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

fn silent_ping(options: Ping) {
    silent_hook("ping", || {
        let db = Database::init(get_db_path()?)?;
        // A virada do dia não pode impedir o registro da sessão.
        let _ = db.rollover_if_needed(dates::today());
        arca::ping(&db, options)
    });
}

/// Executa um comando de hook engolindo erros e panics; falhas vão para `ping-errors.log` ao lado do banco.
fn silent_hook(name: &str, run: impl FnOnce() -> anyhow::Result<()>) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
