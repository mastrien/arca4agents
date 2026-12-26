//! Argumentos da linha de comando (clap). Os comentários viram o texto de `--help`.

mod subcommands;
mod values;

use clap::{Args, Parser, Subcommand};

use arca::Target;

pub(crate) use subcommands::{
    BirthdayCommands, ConfigCommands, DatesCommands, DecisionCommands, ProjectCommands, SyncCommands, UsageCommands,
};
use values::{ContextFormatArg, StateArg};

/// Arca's Task Manager
#[derive(Parser)]
#[command(name = "arca", version, about = "Arca's Task Manager")]
pub(crate) struct Cli {
    /// Command to execute
    #[command(subcommand)]
    pub(crate) action: Commands,
}

#[derive(Args)]
#[group(required=true, multiple=true)]
pub(crate) struct EditArgs {
    /// Edit task's title
    #[arg(short, long)]
    pub(crate) title: Option<String>,

    /// Edit task's daily
    #[arg(short, long)]
    pub(crate) daily: Option<bool>,

    /// Due date (AAAA-MM-DD, hoje, amanhã, +3d) or "none" to clear
    #[arg(long)]
    pub(crate) due: Option<String>,

    /// Project name or "none" to remove from its project
    #[arg(short, long)]
    pub(crate) project: Option<String>,

    /// Repeat every N days (2..=3650) or "none" to clear
    #[arg(long)]
    pub(crate) every: Option<String>,

    /// Start date for periodic tasks (AAAA-MM-DD, hoje, amanhã, +Nd)
    #[arg(long)]
    pub(crate) start: Option<String>,

    /// Notes (up to 4000 characters) or "none" to clear
    #[arg(long)]
    pub(crate) notes: Option<String>,
}

/// Which task: by position (as shown by `list`) or by --id
#[derive(Args)]
pub(crate) struct TargetArgs {
    /// Task position
    #[arg(required_unless_present = "id", conflicts_with = "id")]
    pub(crate) position: Option<usize>,

    /// Task id instead of position
    #[arg(long)]
    pub(crate) id: Option<i64>,

    /// Count positions inside this project's list (`list --project`)
    #[arg(short, long)]
    pub(crate) project: Option<String>,
}

impl TargetArgs {
    pub(super) fn target(&self) -> Target {
        match (self.id, self.position) {
            (Some(id), _) => Target::Id(id),
            (None, Some(position)) => Target::Position(position),
            (None, None) => unreachable!("clap requires position or --id"),
        }
    }
}

#[derive(Subcommand)]
pub(crate) enum Commands {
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
