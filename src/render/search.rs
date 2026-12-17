use std::fmt::{self, Display, Formatter};

use crate::discover::Scope;
use crate::render::clock::Clock;
use crate::render::markdown::Quote;
use crate::render::session::Meta;
use crate::render::turn::role_label;
use crate::render::{invocation, nothing_here, only_current, scope_name};
use crate::search::{Hit, SessionHits};
use crate::text::{plural, shorten};
use crate::view::SearchView;

pub const HEADING: &str = "# Search: ";

const QUERY_CHARS: usize = 120;

pub fn search(view: &SearchView) -> String {
    view.to_string()
}

impl Display for SearchView {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let scope = &self.scope;
        let total: usize = self.groups.iter().map(|group| group.hits.len()).sum();
        let sessions = self.groups.len();
        write!(f, "{HEADING}{}\n\n", shorten(&self.query, QUERY_CHARS))?;
        let exact = self.groups.iter().flat_map(|group| &group.hits).filter(|hit| hit.exact).count();
        write!(
            f,
            "*{total} {} in {sessions} {}, {}",
            plural(total, "result", "results"),
            plural(sessions, "session", "sessions"),
            scope_name(scope)
        )?;
        if total == 0 {
            writeln!(f, "*")?;
        } else if self.exact_only {
            writeln!(f, ": {} every word of the query*", plural(total, "it contains", "all contain"))?;
        } else {
            let contain = plural(exact, "contains", "contain");
            writeln!(f, ": {exact} {contain} every word of the query, {} by meaning only*", total - exact)?;
        }
        if let Some(note) = self.note(total, exact) {
            write!(f, "\n*{note}*\n")?;
        }
        for (rank, group) in self.groups.iter().enumerate() {
            write!(f, "{}", Group { rank: rank + 1, group, scope })?;
        }
        if total > 0 {
            write!(f, "{}", ReadingMore { command: &invocation(scope), limit: self.limit })
        } else if self.only_current {
            write!(f, "\n{}", only_current(scope))
        } else if self.exact_only && !self.no_sessions {
            Ok(())
        } else {
            write!(f, "\n{}", nothing_here(scope, "search", self.moved_root.as_deref()))
        }
    }
}

impl SearchView {
    /// The line before the results that says what the results are.
    fn note(&self, total: usize, exact: usize) -> Option<String> {
        if total == 0 && !self.exact_only {
            return None;
        }
        if self.words.is_empty() {
            return Some(if self.exact_only {
                "--exact needs a word of 3 or more characters, and the query has none.".to_owned()
            } else {
                "The query has no word of 3 or more characters, so the search is by meaning only.".to_owned()
            });
        }
        if self.any_text_has_every_word {
            return (exact == 0 && total > 0).then(|| {
                "Some indexed text contains every word of the query, but none of it is in these results. `--exact` lists it.".to_owned()
            });
        }
        if self.only_current {
            return None;
        }
        let words = self.words.iter().map(|word| format!("`{word}`")).collect::<Vec<_>>().join(", ");
        let contains = if self.words.len() == 1 { words } else { format!("every one of {words}") };
        let place = scope_name(&self.scope);
        let window = self.window().map(|window| format!(", in sessions active {window},")).unwrap_or_default();
        let skipped = if self.skipped_current { " The current session is not searched." } else { "" };
        let ending = if self.exact_only || total == 0 { "" } else { " The results below are by meaning only." };
        Some(format!("No indexed text in {place}{window} contains {contains}.{skipped} {NOT_INDEXED}{ending}"))
    }
}

impl SearchView {
    /// The `--since` and `--until` window as words, when there is one.
    fn window(&self) -> Option<String> {
        let at = |timestamp| Clock::LOCAL.date_time(timestamp);
        match (self.since, self.until) {
            (None, None) => None,
            (Some(since), None) => Some(format!("since {}", at(since))),
            (None, Some(until)) => Some(format!("until {}", at(until))),
            (Some(since), Some(until)) => Some(format!("from {} to {}", at(since), at(until))),
        }
    }
}

const NOT_INDEXED: &str = "Tool calls, tool results, thinking, slash and shell commands, and messages from other sessions are not indexed. Of a subagent only its task and its report are indexed, and the transcripts of workflow agents are not read.";

struct Group<'a> {
    rank: usize,
    group: &'a SessionHits,
    scope: &'a Scope,
}

impl Display for Group<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let SessionHits { session, passages, hits } = self.group;
        let meta = Meta::from(session);
        let mut turns: Vec<usize> = hits.iter().map(|hit| passages[hit.matched].turn).collect();
        turns.dedup();
        write!(f, "\n## {}. {}\n\n", self.rank, session.meta.title)?;
        write!(f, "`{}` · {} · turns {} · ", meta.id, meta.span(Clock::LOCAL), meta.turn_range())?;
        let results = hits.len();
        write!(f, "{results} {} in {}", plural(results, "result", "results"), plural(turns.len(), "turn", "turns"))?;
        for (index, turn) in turns.iter().enumerate() {
            write!(f, "{}{turn}", if index == 0 { " " } else { ", " })?;
        }
        writeln!(f, "{}", meta.marks(self.scope))?;
        let command = invocation(self.scope);
        for hit in hits {
            for index in hit.range.clone() {
                write!(f, "{}", Passage { group: self.group, index, hit, command: &command })?;
            }
        }
        Ok(())
    }
}

struct Passage<'a> {
    group: &'a SessionHits,
    index: usize,
    hit: &'a Hit,
    command: &'a str,
}

impl Display for Passage<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let passage = &self.group.passages[self.index];
        let at = Clock::LOCAL.date_time(passage.ts);
        write!(f, "\n**#{} {} · {at}**", passage.turn, role_label(passage.role))?;
        if self.index == self.hit.matched {
            if self.hit.range.len() > 1 {
                f.write_str(" · result")?;
            }
            f.write_str(if self.hit.exact { " · contains every word" } else { " · by meaning only" })?;
            write!(f, " · `{} read {} --from {}.{}`", self.command, self.group.session.short_id(), passage.turn, passage.part)?;
            if self.hit.elsewhere > 0 {
                let elsewhere = self.hit.elsewhere;
                write!(f, " · also in {elsewhere} other {}", plural(elsewhere, "place", "places"))?;
            }
        }
        write!(f, "\n\n{}\n", Quote(&passage.text))
    }
}

struct ReadingMore<'a> {
    command: &'a str,
    limit: usize,
}

impl Display for ReadingMore<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self { command, limit } = self;
        write!(
            f,
            "\n---\n\n**Reading more**\n\n\
             - `contains every word`: the result has every word of 3 or more characters of the query, as a part of its \
             text, in any case; punctuation at the ends of a query word is dropped, and shorter words are not checked. `by meaning only`: the result is there because its \
             meaning is close, and it may not contain the words\n\
             - `-B N`, `-A N`, `-C N` on this search: the N chunks before, after or around each result\n\
             - `-n N` on this search: more results, so more sessions (now {limit})\n\
             - `--exact` on this search: only the results that contain every word of the query; \
             no result by meaning, so zero results mean that no indexed text in this scope and time window has the words\n\
             - `--since 2w`, `--until 2026-10-01`: only sessions active in that window\n\
             - `{command} read <id> --from TURN.PART`: read on from a result, paged; each page \
             ends with the `--from` that continues it\n\
             - `{command} read <id> --outline`: one line per turn, to pick where to read\n\
             - `--deep` on read: also tool calls, tool results and thinking\n"
        )
    }
}
