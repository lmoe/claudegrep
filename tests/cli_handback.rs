//! Subagent reports that arrive by the `SubagentHandback` tool, through the binary. `--exact` runs without a model.

mod support;

use serde_json::json;
use support::fixture::Fixture;
use support::lines::{HANDBACK_DELIVERED, HANDBACK_NOT_ACTIVE, Transcript, agent_meta, text};

const SESSION: &str = "ffff1111-0000-4000-8000-000000000001";
const HANDED_BACK: &str = "The pangolin registry lives in src/registry.rs and nowhere else in the tree.";
const EARLIER_TEXT: &str = "Still looking, the armadillo table may be the one that matters.";
const REJECTED: &str = "The quokka index is in src/index.rs, but this call was not active and sent nothing.";
const PLAIN: &str = "The wombat store is in src/store.rs and the agent wrote it as plain text.";
const LOST: &str = "The narwhal cache is in src/cache.rs, said an agent whose transcript is gone.";

fn hand_back_record(task: &str, report: &str) -> serde_json::Value {
    json!({
        "isMeta": true,
        "origin": { "kind": "peer", "handback": true, "senderTaskId": task, "handbackReportText": report },
        "message": { "role": "user", "content": format!("Another Claude session sent a message: <agent-message> [Subagent hand-back] {report}") },
    })
}

fn project() -> (Fixture, std::path::PathBuf) {
    let fixture = Fixture::new();
    let app = fixture.dir("app");
    let cwd = app.to_str().unwrap();
    let main = Transcript::new(cwd)
        .user("Find the registry")
        .assistant("m1", vec![text("Asking an agent.")])
        .entry("user", hand_back_record("explore1", HANDED_BACK))
        .entry("user", hand_back_record("gone1", LOST))
        .ai_title("Registry search");
    fixture.session(&app, SESSION, &main);
    let agent = Transcript::sidechain(cwd)
        .at("2026-01-01T10:00:30.000Z")
        .user("Find the registry\nLook in src.")
        .assistant("r1", vec![text(EARLIER_TEXT)])
        .handback("h1", HANDED_BACK, HANDBACK_DELIVERED);
    fixture.agent(&app, SESSION, "explore1", &agent, Some(&agent_meta("Find the registry", Some("Explore"))));
    let inactive = Transcript::sidechain(cwd)
        .at("2026-01-01T10:00:40.000Z")
        .user("Find the cache\nLook in src.")
        .handback("h1", REJECTED, HANDBACK_NOT_ACTIVE)
        .assistant("r2", vec![text(PLAIN)]);
    fixture.agent(&app, SESSION, "explore2", &inactive, Some(&agent_meta("Find the cache", Some("Explore"))));
    (fixture, app)
}

fn exact(fixture: &Fixture, app: &std::path::Path, args: &[&str]) -> String {
    let mut full = vec!["search", "--exact"];
    full.extend_from_slice(args);
    fixture.run_with_env(app, &full, &[("ORT_DYLIB_PATH", "/nonexistent/libonnxruntime.so")]).success()
}

#[test]
fn a_word_only_in_a_hand_back_call_is_found_once_as_a_turn_of_the_subagent() {
    let (fixture, app) = project();
    let out = exact(&fixture, &app, &["pangolin"]);
    assert!(out.contains("*1 result in 1 session"), "the copy in the main transcript is no second result:\n{out}");
    assert_eq!(out.matches("🛰 Agent").count(), 1, "{out}");
    assert!(out.contains("> The pangolin registry lives in src/registry.rs"), "{out}");
    assert!(out.contains("read ffff1111 --from 2.0"), "the report is turn 2, after the question and the reply:\n{out}");
}

#[test]
fn the_text_before_a_hand_back_call_is_not_the_report() {
    let (fixture, app) = project();
    let out = exact(&fixture, &app, &["armadillo"]);
    assert!(out.contains("*0 results"), "{out}");
}

#[test]
fn the_outline_shows_the_hand_back_report() {
    let (fixture, app) = project();
    let out = fixture.run_in(&app, &["read", "ffff1111", "--outline"]).success();
    let chars = format!("· {} chars", HANDED_BACK.chars().count());
    let line = out
        .lines()
        .find(|line| line.contains("🛰") && line.contains("Find the registry"))
        .unwrap_or_else(|| panic!("no report in the outline:\n{out}"));
    assert!(line.contains(&chars), "the report is the hand-back message: {line}");
    assert_eq!(out.matches("🛰").count(), 2, "one report for each subagent:\n{out}");
}

#[test]
fn a_hand_back_record_without_a_subagent_transcript_is_not_indexed() {
    let (fixture, app) = project();
    let out = exact(&fixture, &app, &["narwhal"]);
    assert!(out.contains("*0 results"), "{out}");
}

#[test]
fn after_a_call_that_is_not_active_the_plain_text_is_the_report() {
    let (fixture, app) = project();
    let out = exact(&fixture, &app, &["wombat"]);
    assert!(out.contains("*1 result in 1 session"), "{out}");
    assert!(out.contains("> The wombat store is in src/store.rs"), "{out}");
    let out = exact(&fixture, &app, &["quokka"]);
    assert!(out.contains("*0 results"), "{out}");
}

#[test]
fn a_workflow_agent_transcript_is_not_read() {
    let (fixture, app) = project();
    let workflow = fixture.project_dir(&app).join(SESSION).join("subagents").join("workflows").join("wf1");
    std::fs::create_dir_all(&workflow).unwrap();
    let agent = Transcript::sidechain(app.to_str().unwrap())
        .user("Find the pelican")
        .assistant("w1", vec![text("The okapi paddock is in src/paddock.rs and no other file has it.")]);
    std::fs::write(workflow.join("agent-w1.jsonl"), agent.build()).unwrap();
    let out = exact(&fixture, &app, &["okapi"]);
    assert!(out.contains("*0 results"), "{out}");
}
