use std::path::PathBuf;

use crate::discover::Scope;
use crate::render::Page;
use crate::search::SessionHits;
use crate::store::{SessionRow, Stats};
use crate::timestamp::Timestamp;

pub struct ListView {
    pub scope: Scope,
    pub sessions: Vec<SessionRow>,
    pub current: Option<String>,
    pub moved_root: Option<PathBuf>,
}

pub struct ReadView {
    pub scope: Scope,
    pub session: SessionRow,
    pub header: String,
    pub page: Page,
    pub last_turn: usize,
    pub mode: ReadMode,
}

pub enum ReadMode {
    Outline,
    Content {
        deep: bool,
        /// The first turn after the requested range, when the range ended before the session did.
        later: Option<usize>,
        /// The `--turn` and `--context` that show the turns before a `--turn` range.
        earlier: Option<Earlier>,
    },
}

pub struct Earlier {
    pub turn: usize,
    pub context: usize,
}

pub struct SearchView {
    pub scope: Scope,
    pub query: String,
    /// The words of the query that the text search takes.
    pub words: Vec<String>,
    pub limit: usize,
    /// The results are only those that contain every word of the query (`--exact`).
    pub exact_only: bool,
    /// Whether any indexed text in scope contains every word of the query, shown or not.
    pub any_text_has_every_word: bool,
    /// The window of `--since` and `--until` the sessions were chosen in.
    pub since: Option<Timestamp>,
    pub until: Option<Timestamp>,
    /// The current session is left out of the search.
    pub skipped_current: bool,
    /// No session at all is in the scope and the window.
    pub no_sessions: bool,
    /// Nothing matched because the only session in scope is the one claudegrep runs in, which search skips.
    pub only_current: bool,
    pub groups: Vec<SessionHits>,
    pub moved_root: Option<PathBuf>,
}

pub struct StatusView {
    pub scope: Scope,
    pub scoped: Stats,
    pub whole: Stats,
    pub model: String,
    pub embedder: Option<String>,
    pub projects_root: PathBuf,
    pub db_path: PathBuf,
}

pub struct IndexView {
    pub stored: usize,
    pub parsed: usize,
    pub embedded: usize,
    pub status: StatusView,
}

pub enum ConfigView {
    All(Vec<ConfigEntry>),
    One { name: String, value: String, reembed: bool },
}

pub struct ConfigEntry {
    pub name: &'static str,
    pub value: String,
    pub is_default: bool,
    pub help: &'static str,
}
