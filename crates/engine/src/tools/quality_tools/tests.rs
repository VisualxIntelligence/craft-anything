use super::*;
use crate::session::Session;
use crate::tool::Caller;
use crate::workspace::TargetRef;
use serde_json::{Value, json};

fn run(tool: fn(&mut Ctx<'_>, Value) -> Result<ToolOutput, ToolError>, params: Value) -> Result<Value, ToolError> {
    let mut session = Session::new(crate::Settings::default());
    let progress = |_| {};
    let mut ctx = Ctx { tool: "t", session: &mut session, cancel: Default::default(), progress: &progress, caller: Caller::Cli };
    tool(&mut ctx, params).map(|o| o.to_json()["result"].clone())
}

fn project() -> (tempfile::TempDir, Workspace) {
    let d = tempfile::tempdir().unwrap();
    let ws = Workspace::create(d.path(), "Ratchet", "An app", TargetRef::None).unwrap();
    std::fs::create_dir_all(ws.root.join("app/src")).unwrap();
    std::fs::write(ws.root.join("app/src/a.rs"), "1\n2\n3\n").unwrap();
    (d, ws)
}

#[test]
fn tighten_writes_only_with_approval_and_check_then_follows_the_marks() {
    let (_d, ws) = project();
    let add = json!({"id": "size", "measure": "lines", "scope": ["app/src"]});
    let params = |approve| json!({"project": ws.root, "add": [add], "approve": approve});
    let proposed = run(project_quality_tighten, params(false)).unwrap();
    assert_eq!(proposed["written"], false);
    assert!(!ws.root.join(marks::MARKS_FILE).exists(), "without approve nothing is written");
    let written = run(project_quality_tighten, params(true)).unwrap();
    assert_eq!(written["written"], true);
    let check = |p| run(project_quality_check, json!({"project": p})).unwrap();
    assert_eq!(check(&ws.root)["outcome"], "passed");
    // A follow-up build grows the app: the stored mark, not a commit, catches it.
    std::fs::write(ws.root.join("app/src/b.rs"), "1\n").unwrap();
    let after = check(&ws.root);
    assert_eq!(after["outcome"], "failed");
    assert_eq!(after["findings"][0]["status"], "regressed");
    // Shrinking tightens the mark; growing back to the old size is then a regression.
    std::fs::remove_file(ws.root.join("app/src/a.rs")).unwrap();
    run(project_quality_tighten, json!({"project": ws.root, "approve": true})).unwrap();
    std::fs::write(ws.root.join("app/src/a.rs"), "1\n2\n3\n").unwrap();
    assert_eq!(check(&ws.root)["outcome"], "failed");
}

#[test]
fn an_approved_tighten_cannot_run_while_another_holds_the_marks() {
    let (_d, ws) = project();
    let add = json!({"id": "size", "measure": "lines", "scope": ["app/src"]});
    let params = |approve| json!({"project": ws.root, "add": [add], "approve": approve});
    // A run that loaded the marks earlier is still between its load and its save.
    let other = marks::lock(&ws.root).unwrap();
    let refused = run(project_quality_tighten, params(true)).unwrap_err();
    assert_eq!(refused.code, ErrorCode::TimedOut, "{refused:?}");
    assert!(!ws.root.join(marks::MARKS_FILE).exists(), "nothing was written over the other run's marks");
    // A proposal writes nothing, so it needs no lock.
    assert_eq!(run(project_quality_tighten, params(false)).unwrap()["written"], false);
    drop(other);
    assert_eq!(run(project_quality_tighten, params(true)).unwrap()["written"], true);
}

const HOLDER_ROOT: &str = "CRAFT_TEST_MARKS_ROOT";

fn wait_for(path: &std::path::Path) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !path.exists() {
        assert!(std::time::Instant::now() < end, "{} never appeared", path.display());
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// The other process of the test below: takes the lock, saves a stricter mark and holds the lock
/// until told to go. Does nothing in an ordinary test run.
#[test]
fn marks_holder_child() {
    let Some(root) = std::env::var_os(HOLDER_ROOT).map(std::path::PathBuf::from) else {
        return;
    };
    let _lock = marks::lock(&root).unwrap();
    let mut stored = marks::load(&root).unwrap().unwrap();
    stored.marks[0].value = 1.0;
    marks::save(&root, &stored).unwrap();
    std::fs::write(root.join("held"), "").unwrap();
    wait_for(&root.join("release"));
}

#[test]
fn another_processes_stricter_mark_survives_a_competing_approved_run() {
    let (_d, ws) = project();
    let add = json!({"id": "size", "measure": "lines", "scope": ["app/src"]});
    run(project_quality_tighten, json!({"project": ws.root, "add": [add], "approve": true})).unwrap();
    // This run would tighten 3 lines to 2; the other process tightens to 1 first.
    std::fs::write(ws.root.join("app/src/a.rs"), "1\n2\n").unwrap();
    let root = ws.root.clone();
    let child = std::thread::spawn(move || {
        craft_anything_platform::Process::new(std::env::current_exe().unwrap())
            .args(["--exact", "tools::quality_tools::tests::marks_holder_child", "--test-threads=1"])
            .env(HOLDER_ROOT, root)
            .timeout(std::time::Duration::from_secs(60))
            .stdout_cap(64 * 1024)
            .stderr_cap(64 * 1024)
            .run_checked()
    });
    wait_for(&ws.root.join("held"));
    let competing = run(project_quality_tighten, json!({"project": ws.root, "approve": true}));
    std::fs::write(ws.root.join("release"), "").unwrap();
    child.join().unwrap().unwrap();
    assert_eq!(competing.unwrap_err().code, ErrorCode::TimedOut);
    // After it, the same run reads the stricter mark and cannot loosen it.
    run(project_quality_tighten, json!({"project": ws.root, "approve": true})).unwrap();
    assert_eq!(marks::load(&ws.root).unwrap().unwrap().marks[0].value, 1.0);
}

#[test]
fn check_says_could_not_run_when_a_needed_input_is_missing_and_errors_without_marks() {
    let (_d, ws) = project();
    assert_eq!(run(project_quality_check, json!({"project": ws.root})).unwrap_err().code, ErrorCode::NotFound);
    let add = json!({"id": "warn", "measure": "warnings", "scope": ["workspace"]});
    run(project_quality_tighten, json!({"project": ws.root, "add": [add], "warnings": 3, "approve": true})).unwrap();
    assert_eq!(run(project_quality_check, json!({"project": ws.root})).unwrap()["outcome"], "could_not_run");
    assert_eq!(run(project_quality_check, json!({"project": ws.root, "warnings": 3})).unwrap()["outcome"], "passed");
    assert_eq!(run(project_quality_check, json!({"project": ws.root, "warnings": 4})).unwrap()["outcome"], "failed");
}

#[test]
fn the_check_changes_nothing_and_both_tools_declare_their_effects() {
    let specs = specs();
    let effects = |id: &str| specs.iter().find(|s| s.id == id).unwrap().effects;
    assert!(effects("project_quality_check").read_only_hint());
    assert!(effects("project_quality_tighten").contains(Effects::WRITES_FILESYSTEM));
}
