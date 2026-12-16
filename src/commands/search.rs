use anyhow::Result;

use crate::app::App;
use crate::cli::SearchOptions;
use crate::commands::{current_session, embedding};
use crate::embed::Embedder;
use crate::search::{self, Window};
use crate::store::Filter;
use crate::view::SearchView;

pub fn run(app: &mut App, query: &str, options: SearchOptions) -> Result<SearchView> {
    let filter = Filter { exclude: current_session(), ..app.filter.clone() };
    let sessions = app.store.count_sessions(&app.filter)?;
    let only_current = sessions > 0 && app.store.count_sessions(&filter)? == 0;
    let window = window(options, app.config.limit);
    let groups = if options.exact {
        search::find_exact(&app.store, &filter, query, window)?
    } else {
        let embedder = Embedder::load(&app.config.model, app.config.threads)?;
        embedding::embed(app, &embedder)?;
        search::find(&app.store, &filter, &embedder, query, window)?
    };
    let words = search::query_words(query).into_iter().map(str::to_owned).collect();
    let shown_exact = groups.iter().flat_map(|group| &group.hits).any(|hit| hit.exact);
    let any_text_has_every_word = shown_exact || search::any_text_has_every_word(&app.store, &filter, query)?;
    Ok(SearchView {
        scope: filter.scope,
        query: query.to_owned(),
        words,
        limit: window.limit,
        exact_only: options.exact,
        any_text_has_every_word,
        since: filter.since,
        until: filter.until,
        skipped_current: filter.exclude.is_some(),
        no_sessions: sessions == 0,
        only_current,
        groups,
        moved_root: app.moved_root(),
    })
}

fn window(options: SearchOptions, limit: usize) -> Window {
    Window {
        limit: options.limit.unwrap_or(limit),
        before: options.before.or(options.context).unwrap_or(0),
        after: options.after.or(options.context).unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(limit: Option<usize>, before: Option<usize>, after: Option<usize>, context: Option<usize>) -> SearchOptions {
        SearchOptions { limit, before, after, context, exact: false }
    }

    #[test]
    fn defaults_to_the_configured_limit_and_no_context() {
        assert_eq!(window(options(None, None, None, None), 8), Window { limit: 8, before: 0, after: 0 });
    }

    #[test]
    fn context_sets_both_sides_and_before_after_override_it() {
        assert_eq!(window(options(Some(3), None, None, Some(2)), 8), Window { limit: 3, before: 2, after: 2 });
        assert_eq!(window(options(None, Some(1), None, Some(2)), 8), Window { limit: 8, before: 1, after: 2 });
        assert_eq!(window(options(None, None, Some(4), None), 8), Window { limit: 8, before: 0, after: 4 });
    }
}
