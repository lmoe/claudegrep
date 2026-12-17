//! Which results of a search contain every word of the query, through the binary. The tests with a model use the real
//! embedding model from the local caches, see `Fixture::run_with_model`. `--exact` runs without one.

mod support;

use std::path::{Path, PathBuf};

use support::fixture::Fixture;
use support::lines::{Transcript, text};

const SESSION: &str = "eeee1111-0000-4000-8000-000000000001";
const NEIGHBOUR: &str = "eeee2222-0000-4000-8000-000000000002";
const PELICAN: &str = "A pelican colony nests on the island";
const SCOPE: &str = "`[ROOT]/work/app`";
const NOT_INDEXED: &str = "Tool calls, tool results, thinking, slash and shell commands, and messages from other sessions are not indexed. Of a subagent only its task and its report are indexed, and the transcripts of workflow agents are not read.";

const ZEBRA_AND_QUAGGA: &str = "The zebra and the quagga cross the river at dawn";
const ZEBRA: &str = "Only a zebra stands near the water hole";
const QUAGGA: &str = "Remember the quagga migration route notes";
const CAKE: &str = "Mix flour and sugar for the chocolate cake";
const APPLE_UPPER: &str = "Привет, ЯБЛОКО лежит на столе вместе с Грушей";
const APPLE_LOWER: &str = "Сегодня яблоко и груша на столе";
const MIXED_CASE: &str = "Mixed CASE Token: SamplingInterval changed";

fn project() -> (Fixture, PathBuf) {
    let fixture = Fixture::new();
    let app = fixture.dir("app");
    let transcript = Transcript::new(app.to_str().unwrap())
        .user(ZEBRA_AND_QUAGGA)
        .assistant("m1", vec![text(ZEBRA)])
        .user(CAKE)
        .assistant("m2", vec![text(APPLE_UPPER)])
        .user(QUAGGA)
        .assistant("m3", vec![text(APPLE_LOWER)])
        .user(MIXED_CASE);
    fixture.session(&app, SESSION, &transcript);
    let other = fixture.dir("other");
    let neighbour =
        Transcript::new(other.to_str().unwrap()).at("2026-03-01T10:00:00.000Z").user(PELICAN).assistant("n1", vec![text("Nothing else")]);
    fixture.session(&other, NEIGHBOUR, &neighbour);
    (fixture, app)
}

const EVERY_WORD: &str = "contains every word";
const MEANING_ONLY: &str = "by meaning only";

/// Each result as its first quoted line and its mark, in the order of the output.
fn results(out: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut lines = out.lines();
    while let Some(line) = lines.next() {
        if !line.starts_with("**#") || !line.contains(" read ") {
            continue;
        }
        let mark = [EVERY_WORD, MEANING_ONLY]
            .into_iter()
            .find(|mark| line.contains(&format!(" · {mark}")))
            .unwrap_or_else(|| panic!("a result without a mark: {line}"));
        let quote = lines.nth(1).and_then(|line| line.strip_prefix("> ")).expect("a quoted line").to_owned();
        found.push((quote, mark.to_owned()));
    }
    found
}

fn marked(out: &str, mark: &str) -> Vec<String> {
    let mut texts: Vec<String> = results(out).into_iter().filter(|(_, found)| found == mark).map(|(quote, _)| quote).collect();
    texts.sort();
    texts
}

fn sorted(texts: &[&str]) -> Vec<String> {
    let mut texts: Vec<String> = texts.iter().map(|text| (*text).to_owned()).collect();
    texts.sort();
    texts
}

/// Runs `--exact` where a model cannot load: `ORT_DYLIB_PATH` names no library, so loading the model fails.
fn exact(fixture: &Fixture, app: &Path, args: &[&str]) -> String {
    fixture.run_with_env(app, args, &[("ORT_DYLIB_PATH", "/nonexistent/libonnxruntime.so")]).success()
}

fn search(query: &str) -> String {
    let (fixture, app) = project();
    fixture.run_with_model(&app, &["search", "-n", "20", query], &[]).success()
}

#[test]
fn a_word_that_no_text_contains_gives_results_by_meaning_only_and_says_so() {
    let out = search("xylophonist");
    assert!(out.contains(&format!("*7 results in 1 session, {SCOPE}: 0 contain every word of the query, 7 by meaning only*")), "{out}");
    assert!(
        out.contains(&format!("*No indexed text in {SCOPE} contains `xylophonist`. {NOT_INDEXED} The results below are by meaning only.*")),
        "{out}"
    );
    assert_eq!(results(&out).len(), 7, "{out}");
    assert_eq!(marked(&out, MEANING_ONLY).len(), 7, "{out}");
    assert!(!out.contains("match"), "{out}");
}

#[test]
fn a_word_in_some_texts_marks_those_results_and_counts_them() {
    let out = search("zebra");
    assert!(out.contains(&format!("{SCOPE}: 2 contain every word of the query, 5 by meaning only*")), "{out}");
    assert!(!out.contains("No indexed text"), "{out}");
    assert_eq!(marked(&out, EVERY_WORD), sorted(&[ZEBRA_AND_QUAGGA, ZEBRA]), "{out}");
    assert_eq!(marked(&out, MEANING_ONLY).len(), 5, "{out}");
}

#[test]
fn a_result_is_exact_only_when_it_contains_every_word_of_a_query_of_two_words() {
    let out = search("zebra quagga");
    assert!(out.contains(&format!("{SCOPE}: 1 contains every word of the query, 6 by meaning only*")), "{out}");
    assert_eq!(marked(&out, EVERY_WORD), sorted(&[ZEBRA_AND_QUAGGA]), "{out}");
    assert!(marked(&out, MEANING_ONLY).contains(&ZEBRA.to_owned()), "{out}");
    assert!(marked(&out, MEANING_ONLY).contains(&QUAGGA.to_owned()), "{out}");
}

#[test]
fn the_group_line_does_not_call_results_by_meaning_matches() {
    let out = search("xylophonist");
    assert!(out.contains("7 results in turns 0, 1, 2, 3, 4, 5, 6"), "{out}");
}

#[test]
fn a_cyrillic_word_marks_results_in_any_case() {
    let out = search("яблоко");
    assert_eq!(marked(&out, EVERY_WORD), sorted(&[APPLE_UPPER, APPLE_LOWER]), "{out}");
    let out = search("ГРУШЕЙ яблоко");
    assert_eq!(marked(&out, EVERY_WORD), sorted(&[APPLE_UPPER]), "{out}");
}

#[test]
fn a_latin_word_marks_results_in_any_case() {
    let out = search("samplinginterval");
    assert_eq!(marked(&out, EVERY_WORD), sorted(&[MIXED_CASE]), "{out}");
}

#[test]
fn a_query_without_a_word_of_three_characters_says_that_it_is_by_meaning_only() {
    let out = search("ox it");
    assert!(out.contains("*The query has no word of 3 or more characters, so the search is by meaning only.*"), "{out}");
    assert_eq!(marked(&out, MEANING_ONLY).len(), 7, "{out}");
    assert!(!out.contains("No indexed text"), "{out}");
}

#[test]
fn exact_lists_only_the_results_that_contain_every_word_and_needs_no_model() {
    let (fixture, app) = project();
    let out = exact(&fixture, &app, &["search", "--exact", "zebra"]);
    assert!(out.contains(&format!("*2 results in 1 session, {SCOPE}: all contain every word of the query*")), "{out}");
    assert_eq!(marked(&out, EVERY_WORD), sorted(&[ZEBRA_AND_QUAGGA, ZEBRA]), "{out}");
    assert!(marked(&out, MEANING_ONLY).is_empty(), "{out}");
    let out = exact(&fixture, &app, &["search", "--exact", "zebra", "quagga"]);
    assert_eq!(results(&out), [(ZEBRA_AND_QUAGGA.to_owned(), EVERY_WORD.to_owned())], "{out}");
}

#[test]
fn exact_does_not_fill_the_page_by_meaning() {
    let (fixture, app) = project();
    let out = exact(&fixture, &app, &["search", "--exact", "-n", "20", "quagga"]);
    assert_eq!(marked(&out, EVERY_WORD), sorted(&[ZEBRA_AND_QUAGGA, QUAGGA]), "{out}");
    assert_eq!(results(&out).len(), 2, "{out}");
}

#[test]
fn exact_without_a_result_exits_zero_and_says_that_no_indexed_text_has_the_word() {
    let (fixture, app) = project();
    let out = exact(&fixture, &app, &["search", "--exact", "xylophonist"]);
    assert!(out.contains(&format!("*0 results in 0 sessions, {SCOPE}*")), "{out}");
    assert!(!out.contains("no sessions"), "the scope has a session:\n{out}");
    assert!(out.contains(&format!("*No indexed text in {SCOPE} contains `xylophonist`. {NOT_INDEXED}*")), "{out}");
    assert!(!out.contains("by meaning"), "{out}");
    let out = exact(&fixture, &app, &["search", "--exact", "zebra", "cake"]);
    assert!(out.contains(&format!("*No indexed text in {SCOPE} contains every one of `zebra`, `cake`. {NOT_INDEXED}*")), "{out}");
}

#[test]
fn exact_with_a_query_of_short_words_says_that_it_cannot_search() {
    let (fixture, app) = project();
    let out = exact(&fixture, &app, &["search", "--exact", "ox", "it"]);
    assert!(out.contains("*--exact needs a word of 3 or more characters, and the query has none.*"), "{out}");
    assert!(!out.contains("no sessions"), "the scope has a session:\n{out}");
}

#[test]
fn exact_finds_the_texts_that_the_marks_of_a_normal_search_find() {
    let (fixture, app) = project();
    for query in ["яблоко", "ГРУШЕЙ яблоко", "samplinginterval", "zebra quagga", "xylophonist"] {
        let exact = exact(&fixture, &app, &["search", "--exact", "-n", "20", query]);
        let normal = fixture.run_with_model(&app, &["search", "-n", "20", query], &[]).success();
        assert_eq!(marked(&exact, EVERY_WORD), marked(&normal, EVERY_WORD), "{query}");
    }
}

#[test]
fn exact_in_a_directory_without_sessions_says_so_and_names_the_projects_root() {
    let (fixture, _) = project();
    let empty = fixture.dir("empty");
    let out = exact(&fixture, &empty, &["search", "--exact", "zebra"]);
    assert!(out.contains("*(no sessions in `[ROOT]/work/empty` under `[ROOT]/projects`, the configured projects-root;"), "{out}");
}

#[test]
fn exact_does_not_download_a_runtime() {
    let (fixture, app) = project();
    let out = fixture.run_with_env(&app, &["search", "--exact", "zebra"], &[("HTTPS_PROXY", "http://127.0.0.1:9")]).success();
    assert!(out.contains("2 results in 1 session"), "{out}");
    assert!(!fixture.home().join(".cache").exists(), "--exact downloaded something");
}

#[test]
fn the_negative_line_names_the_scope_the_word_is_missing_from() {
    let (fixture, app) = project();
    let out = exact(&fixture, &app, &["search", "--exact", "pelican"]);
    assert!(out.contains(&format!("*No indexed text in {SCOPE} contains `pelican`.")), "{out}");
    let all = exact(&fixture, &app, &["--all", "search", "--exact", "pelican"]);
    assert!(all.contains("*1 result in 1 session, all projects: it contains every word of the query*"), "{all}");
    assert!(!all.contains("No indexed text"), "{all}");
    let normal = fixture.run_with_model(&app, &["search", "-n", "20", "pelican"], &[]).success();
    assert!(normal.contains(&format!("*No indexed text in {SCOPE} contains `pelican`.")), "{normal}");
}

#[test]
fn the_negative_line_names_the_time_window() {
    let (fixture, app) = project();
    let args = ["--all", "--since", "2026-02-01", "search", "--exact", "zebra"];
    let out = exact(&fixture, &app, &args);
    assert!(out.contains("*No indexed text in all projects, in sessions active since 2026-02-01 00:00, contains `zebra`."), "{out}");
    let args = ["--all", "--until", "2026-02-01", "search", "--exact", "pelican"];
    let out = exact(&fixture, &app, &args);
    assert!(out.contains("*No indexed text in all projects, in sessions active until 2026-02-01 23:59, contains `pelican`."), "{out}");
    let args = ["--all", "--since", "2026-02-01", "--until", "2026-04-01", "search", "--exact", "zebra"];
    let out = exact(&fixture, &app, &args);
    assert!(out.contains("in sessions active from 2026-02-01 00:00 to 2026-04-01 23:59, contains `zebra`."), "{out}");
    let args = ["--all", "--until", "2026-04-01", "search", "--exact", "zebra"];
    let out = exact(&fixture, &app, &args);
    assert!(out.contains("*2 results in 1 session, all projects: all contain"), "a word inside the window is found:\n{out}");
}

#[test]
fn the_negative_line_says_that_the_current_session_is_not_searched() {
    let (fixture, app) = project();
    let command = ["--all", "search", "--exact", "zebra"];
    let out = fixture.run_with_env(&app, &command, &[("CLAUDE_CODE_SESSION_ID", SESSION)]).success();
    assert!(out.contains("*No indexed text in all projects contains `zebra`. The current session is not searched. Tool calls"), "{out}");
}

#[test]
fn search_options_before_search_work_like_the_ones_after_it() {
    let (fixture, app) = project();
    let after = exact(&fixture, &app, &["search", "--exact", "-n", "1", "quagga"]);
    let before = exact(&fixture, &app, &["--exact", "-n", "1", "search", "quagga"]);
    assert_eq!(results(&before).len(), 1, "{before}");
    assert_eq!(before, after);
    let bare = exact(&fixture, &app, &["--exact", "-n", "1", "quagga"]);
    assert_eq!(bare, after);
}

#[test]
fn a_search_option_given_before_and_after_search_is_rejected() {
    let (fixture, app) = project();
    for (args, option) in [
        (&["-n", "1", "search", "-n", "2", "x"][..], "--limit <LIMIT>"),
        (&["--exact", "search", "--exact", "x"], "--exact"),
        (&["-C", "1", "search", "-C", "2", "x"], "--context <N>"),
    ] {
        let error = fixture.run_in(&app, args).usage_error();
        assert!(error.starts_with(&format!("error: the argument '{option}' cannot be used multiple times\n")), "{args:?}: {error}");
    }
}

#[test]
fn a_search_option_before_another_command_is_rejected() {
    let (fixture, app) = project();
    let error = fixture.run_in(&app, &["--exact", "list"]).usage_error();
    assert!(
        error.starts_with("error: the argument '--exact' is a search option; the options of another command go after that command\n"),
        "{error}"
    );
}
