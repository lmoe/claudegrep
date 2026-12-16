//! Which results of a search contain every word of the query, through the binary. The tests with a model use the real
//! embedding model from the local caches, see `Fixture::run_with_model`. `--exact` runs without one.

mod support;

use std::path::PathBuf;

use support::fixture::Fixture;
use support::lines::{Transcript, text};

const SESSION: &str = "eeee1111-0000-4000-8000-000000000001";
const SCOPE: &str = "`[ROOT]/work/app`";
const NOT_INDEXED: &str = "Tool calls, tool results, thinking and subagent hand-back messages are not indexed.";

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
    (fixture, app)
}

const EVERY_WORD: &str = "has every word";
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
    assert!(out.contains(&format!("{SCOPE}: 1 contain every word of the query, 6 by meaning only*")), "{out}");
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
    let out = fixture.run_in(&app, &["search", "--exact", "zebra"]).success();
    assert!(out.contains(&format!("*2 results in 1 session, {SCOPE}: all contain every word of the query*")), "{out}");
    assert_eq!(marked(&out, EVERY_WORD), sorted(&[ZEBRA_AND_QUAGGA, ZEBRA]), "{out}");
    assert!(marked(&out, MEANING_ONLY).is_empty(), "{out}");
    let out = fixture.run_in(&app, &["search", "--exact", "zebra", "quagga"]).success();
    assert_eq!(results(&out), [(ZEBRA_AND_QUAGGA.to_owned(), EVERY_WORD.to_owned())], "{out}");
}

#[test]
fn exact_does_not_fill_the_page_by_meaning() {
    let (fixture, app) = project();
    let out = fixture.run_in(&app, &["search", "--exact", "-n", "20", "quagga"]).success();
    assert_eq!(marked(&out, EVERY_WORD), sorted(&[ZEBRA_AND_QUAGGA, QUAGGA]), "{out}");
    assert_eq!(results(&out).len(), 2, "{out}");
}

#[test]
fn exact_without_a_result_exits_zero_and_says_that_no_indexed_text_has_the_word() {
    let (fixture, app) = project();
    let out = fixture.run_in(&app, &["search", "--exact", "xylophonist"]).success();
    assert!(out.contains(&format!("*0 results in 0 sessions, {SCOPE}*")), "{out}");
    assert!(out.contains(&format!("*No indexed text in {SCOPE} contains `xylophonist`. {NOT_INDEXED}*")), "{out}");
    assert!(!out.contains("by meaning"), "{out}");
    let out = fixture.run_in(&app, &["search", "--exact", "zebra", "cake"]).success();
    assert!(out.contains(&format!("*No indexed text in {SCOPE} contains every one of `zebra`, `cake`. {NOT_INDEXED}*")), "{out}");
}

#[test]
fn exact_with_a_query_of_short_words_says_that_it_cannot_search() {
    let (fixture, app) = project();
    let out = fixture.run_in(&app, &["search", "--exact", "ox", "it"]).success();
    assert!(out.contains("*--exact needs a word of 3 or more characters, and the query has none.*"), "{out}");
}

#[test]
fn exact_finds_the_texts_that_the_marks_of_a_normal_search_find() {
    let (fixture, app) = project();
    for query in ["яблоко", "ГРУШЕЙ яблоко", "samplinginterval", "zebra quagga", "xylophonist"] {
        let exact = fixture.run_in(&app, &["search", "--exact", "-n", "20", query]).success();
        let normal = fixture.run_with_model(&app, &["search", "-n", "20", query], &[]).success();
        assert_eq!(marked(&exact, EVERY_WORD), marked(&normal, EVERY_WORD), "{query}");
    }
}
