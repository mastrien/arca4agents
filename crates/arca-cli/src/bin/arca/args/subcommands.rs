//! Os subcomandos de cada grupo (`arca project ...`, `arca config ...`).

use clap::Subcommand;

use super::values::{OptionalNumber, PolicyArg, SortArg, ToggleArg, parse_optional_number};

#[derive(Subcommand)]
pub(crate) enum ProjectCommands {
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

#[derive(Subcommand)]
pub(crate) enum ConfigCommands {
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

#[derive(Subcommand)]
pub(crate) enum UsageCommands {
    /// Claude Code statusline: records `rate_limits` from the stdin JSON and prints the line
    Statusline,
    /// Ask Codex for its limits (runs `codex app-server`) and record them
    Codex,
    /// Ask Antigravity for its limits (runs `agy usage --json`) and record them
    Antigravity,
}

#[derive(Subcommand)]
pub(crate) enum SyncCommands {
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
pub(crate) enum BirthdayCommands {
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
pub(crate) enum DatesCommands {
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
pub(crate) enum DecisionCommands {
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
