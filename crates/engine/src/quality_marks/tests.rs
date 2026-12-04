use super::*;

fn day(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn mark(id: &str, measure: Measure, scope: &[&str], value: f64) -> Mark {
    let scope = normalize_scope(measure, &scope.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap();
    Mark { id: id.into(), measure, contract: contract_digest(measure, &scope), scope, value, exception: None }
}

fn inputs() -> Inputs<'static> {
    Inputs { coverage_percent: None, warnings: None, checks: &[] }
}

fn status(m: &Mark, r: Reading) -> Status {
    evaluate(m, &r, day("2026-06-01")).status
}

#[test]
fn a_build_is_improved_held_or_regressed_in_the_direction_each_measure_prefers() {
    let lines = mark("size", Measure::Lines, &["app/src"], 1000.0);
    assert_eq!(status(&lines, Reading::Value(900.0)), Status::Improved);
    assert_eq!(status(&lines, Reading::Value(1000.0)), Status::Held);
    assert_eq!(status(&lines, Reading::Value(1001.0)), Status::Regressed);
    let coverage = mark("cov", Measure::CoveragePercent, &["unit tests"], 80.0);
    assert_eq!(status(&coverage, Reading::Value(85.0)), Status::Improved);
    assert_eq!(status(&coverage, Reading::Value(80.0)), Status::Held);
    assert_eq!(status(&coverage, Reading::Value(79.0)), Status::Regressed);
}

#[test]
fn a_scope_edited_without_a_new_contract_regresses_even_when_the_number_is_better() {
    let mut m = mark("size", Measure::Lines, &["app/src"], 1000.0);
    m.scope = vec!["app/src/small".into()];
    let f = evaluate(&m, &Reading::Value(10.0), day("2026-06-01"));
    assert_eq!(f.status, Status::Regressed);
    assert!(f.detail.contains("new contract"));
}

#[test]
fn an_exception_excuses_a_regression_only_until_its_date() {
    let mut m = mark("warn", Measure::Warnings, &["all crates"], 5.0);
    m.exception = Some(Exception { reason: "a dependency update".into(), expires: "2026-06-10".into() });
    let at = |d: &str| evaluate(&m, &Reading::Value(9.0), day(d)).status;
    assert_eq!(at("2026-06-10"), Status::Excused, "the last day still counts");
    assert_eq!(at("2026-06-11"), Status::Regressed, "after it, the regression counts again");
    m.exception.as_mut().unwrap().expires = "next week".into();
    assert_eq!(evaluate(&m, &Reading::Value(9.0), day("2026-06-01")).status, Status::Regressed, "an unreadable date excuses nothing");
}

#[test]
fn an_input_that_was_not_given_is_could_not_run_never_passed() {
    let root = tempfile::tempdir().unwrap();
    let m = mark("warn", Measure::Warnings, &["all crates"], 5.0);
    let r = measure(root.path(), &m, &inputs(), &CancelToken::default());
    assert!(matches!(r, Reading::CouldNotRun(_)));
    let findings = vec![evaluate(&m, &r, day("2026-06-01"))];
    assert_eq!(outcome(&findings), Outcome::CouldNotRun);
    assert_eq!(outcome(&[]), Outcome::CouldNotRun, "no marks is nothing that passed");
    let held = Finding { status: Status::Held, ..findings[0].clone() };
    assert_eq!(outcome(std::slice::from_ref(&held)), Outcome::Passed);
    let regressed = Finding { status: Status::Regressed, ..held.clone() };
    assert_eq!(outcome(&[held, regressed, findings[0].clone()]), Outcome::Failed, "a regression outranks a missing input");
}

#[test]
fn similarity_comes_from_the_latest_whole_result_of_the_named_check() {
    let result = |round, sim: Option<f64>, unknowns: &[&str]| CheckResult {
        round,
        check: "web_visual".into(),
        passed: true,
        skipped: false,
        similarity: sim,
        note: String::new(),
        artifacts: vec![],
        at_ms: 0,
        good_enough: None,
        pages: vec![],
        unknowns: unknowns.iter().map(|s| s.to_string()).collect(),
        claims: vec![],
    };
    let root = tempfile::tempdir().unwrap();
    let m = mark("look", Measure::Similarity, &["web_visual"], 90.0);
    let read = |checks: &[CheckResult]| measure(root.path(), &m, &Inputs { checks, ..inputs() }, &CancelToken::default());
    assert_eq!(read(&[result(1, Some(50.0), &[]), result(2, Some(92.0), &[])]), Reading::Value(92.0));
    assert!(matches!(read(&[result(2, Some(92.0), &["/about at 768 px"])]), Reading::CouldNotRun(_)), "a partial comparison is not a number");
    assert!(matches!(read(&[]), Reading::CouldNotRun(_)));
}

#[test]
fn the_tree_is_measured_under_the_declared_folders_only() {
    let root = tempfile::tempdir().unwrap();
    let w = |p: &str, text: &[u8]| {
        let path = root.path().join(p);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    w("app/src/a.rs", b"one\ntwo\nthree"); // 3 lines, no final newline
    w("app/src/deep/b.rs", b"x\ny\n"); // 2 lines
    w("app/src/logo.png", b"\0\0\n\n\n"); // binary: a file, no lines
    w("app/other/c.rs", b"1\n2\n3\n4\n"); // outside the scope
    let read = |measure, scope: &[&str]| measure_of(root.path(), &mark("m", measure, scope, 0.0));
    assert_eq!(read(Measure::Files, &["app/src"]), Reading::Value(3.0));
    assert_eq!(read(Measure::Lines, &["app/src"]), Reading::Value(5.0));
    assert_eq!(read(Measure::Lines, &["app/src", "app/other"]), Reading::Value(9.0));
    assert_eq!(read(Measure::Files, &["app", "app/src"]), Reading::Value(4.0), "a folder inside another listed folder counts once");
    assert!(matches!(read(Measure::Files, &["app/missing"]), Reading::CouldNotRun(_)), "a folder that isn't there is not zero files");
}

fn measure_of(root: &Path, m: &Mark) -> Reading {
    measure(root, m, &inputs(), &CancelToken::default())
}

#[cfg(unix)]
#[test]
fn a_link_or_special_file_in_scope_is_could_not_run_never_a_smaller_count() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("big.rs"), "1\n2\n3\n").unwrap();
    std::fs::create_dir_all(root.path().join("app")).unwrap();
    std::fs::create_dir_all(root.path().join("plain")).unwrap();
    std::fs::write(root.path().join("app/own.rs"), "1\n").unwrap();
    std::fs::write(root.path().join("plain/own.rs"), "1\n").unwrap();
    for measure in [Measure::Files, Measure::Lines] {
        assert_eq!(measure_of(root.path(), &mark("m", measure, &["plain"], 0.0)), Reading::Value(1.0));
    }
    // A link inside the scope.
    std::os::unix::fs::symlink(outside.path(), root.path().join("app/out")).unwrap();
    // A link on the way to the scope.
    std::os::unix::fs::symlink(outside.path(), root.path().join("linked")).unwrap();
    for measure in [Measure::Files, Measure::Lines] {
        for scope in ["app", "linked"] {
            let r = measure_of(root.path(), &mark("m", measure, &[scope], 0.0));
            assert!(matches!(r, Reading::CouldNotRun(_)), "{scope}: {r:?}");
        }
    }
}

#[cfg(unix)]
#[test]
fn a_special_file_in_scope_is_could_not_run_never_left_out_of_the_count() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("app")).unwrap();
    std::fs::write(root.path().join("app/own.rs"), "1\n").unwrap();
    let before = measure_of(root.path(), &mark("m", Measure::Files, &["app"], 0.0));
    assert_eq!(before, Reading::Value(1.0));
    let _socket = std::os::unix::net::UnixListener::bind(root.path().join("app/s.sock")).unwrap();
    let after = measure_of(root.path(), &mark("m", Measure::Files, &["app"], 0.0));
    assert!(matches!(after, Reading::CouldNotRun(ref why) if why.contains("special")), "{after:?}");
}

#[test]
fn a_changed_scope_is_reported_even_when_the_measurement_is_missing() {
    let mut m = mark("size", Measure::Lines, &["app/src"], 1000.0);
    m.scope = vec!["app/src/small".into()];
    let f = evaluate(&m, &Reading::CouldNotRun("no folder".into()), day("2026-06-01"));
    assert_eq!(f.status, Status::Regressed);
    assert!(f.detail.contains("new contract"));
    let intact = mark("size", Measure::Lines, &["app/src"], 1000.0);
    assert_eq!(evaluate(&intact, &Reading::CouldNotRun("no folder".into()), day("2026-06-01")).status, Status::CouldNotRun);
}

#[test]
fn a_scope_that_leaves_the_project_is_refused() {
    for bad in ["../x", "/etc", "a/../b", ".", "a\\b", ""] {
        assert!(normalize_scope(Measure::Files, &[bad.to_string()]).is_err(), "{bad:?}");
    }
    assert!(normalize_scope(Measure::Similarity, &["a".into(), "b".into()]).is_err());
}

fn current(m: Mark) -> QualityMarks {
    QualityMarks { version: MARKS_VERSION, marks: vec![m] }
}

#[test]
fn tightening_moves_only_improved_marks_and_never_loosens() {
    let state = QualityMarks {
        version: MARKS_VERSION,
        marks: vec![
            mark("size", Measure::Lines, &["s"], 100.0),
            mark("cov", Measure::CoveragePercent, &["t"], 80.0),
            mark("warn", Measure::Warnings, &["w"], 5.0),
        ],
    };
    // size improved, coverage regressed, warnings held.
    let read = |m: &Mark| {
        Reading::Value(match m.id.as_str() {
            "size" => 90.0,
            "cov" => 70.0,
            _ => 5.0,
        })
    };
    let p = propose(&state, &[], &[], &read, day("2026-06-01")).unwrap();
    let value = |id: &str| p.marks.marks.iter().find(|m| m.id == id).unwrap().value;
    assert_eq!((value("size"), value("cov"), value("warn")), (90.0, 80.0, 5.0));
    assert!(p.changes_file());
    assert!(ensure_only_improves(&state, &p.marks).is_ok());
    let held = propose(&state, &[], &[], &|m: &Mark| Reading::Value(m.value), day("2026-06-01")).unwrap();
    assert!(!held.changes_file(), "nothing improved: nothing to write");
}

#[test]
fn the_ratchet_refuses_a_worse_value_a_new_scope_and_a_removed_mark() {
    let old = current(mark("size", Measure::Lines, &["s"], 100.0));
    let mut worse = old.clone();
    worse.marks[0].value = 101.0;
    assert!(ensure_only_improves(&old, &worse).unwrap_err().contains("worse"));
    let rescoped = current(mark("size", Measure::Lines, &["s", "t"], 50.0));
    assert!(ensure_only_improves(&old, &rescoped).unwrap_err().contains("new contract"));
    assert!(ensure_only_improves(&old, &QualityMarks::default()).unwrap_err().contains("removed"));
}

#[test]
fn adds_start_at_the_measured_value_and_an_existing_id_is_refused() {
    let state = current(mark("size", Measure::Lines, &["s"], 100.0));
    let add = |id: &str, scope: &str| NewMark { id: id.into(), measure: Measure::Lines, scope: vec![scope.into()] };
    let p = propose(
        &state,
        &[add("size", "other"), add("tests", "t"), add("Bad Id", "t")],
        &[],
        &|m: &Mark| Reading::Value(if m.id == "tests" { 42.0 } else { 90.0 }),
        day("2026-06-01"),
    )
    .unwrap();
    let actions: Vec<_> = p.changes.iter().map(|c| (c.id.as_str(), c.action)).collect();
    assert!(actions.contains(&("tests", Action::Added)));
    assert!(actions.contains(&("size", Action::Refused)), "a different scope under the same id is a new contract");
    assert!(actions.contains(&("Bad Id", Action::Refused)));
    assert_eq!(p.marks.marks.iter().find(|m| m.id == "tests").unwrap().value, 42.0);
    assert_eq!(p.marks.marks.iter().find(|m| m.id == "size").unwrap().scope, vec!["s".to_string()], "the old scope stays");
    let unread = propose(&state, &[add("late", "t")], &[], &|_: &Mark| Reading::CouldNotRun("no".into()), day("2026-06-01")).unwrap();
    assert!(!unread.marks.marks.iter().any(|m| m.id == "late"), "a mark can't start from a measurement that didn't run");
}

#[test]
fn an_exception_expires_the_given_number_of_days_after_today() {
    let state = current(mark("warn", Measure::Warnings, &["w"], 5.0));
    let ex = |reason: &str, days| NewException { id: "warn".into(), reason: reason.into(), days };
    let read = |m: &Mark| Reading::Value(m.value);
    let p = propose(&state, &[], &[ex("upgrade", 30)], &read, day("2026-01-31")).unwrap();
    assert_eq!(p.marks.marks[0].exception.as_ref().unwrap().expires, "2026-03-02", "calendar arithmetic, not 30 x 24 h by hand across a short month");
    for refused in [ex("", 5), ex("  ", 5), ex("why", 0), ex("why", MAX_EXCEPTION_DAYS + 1)] {
        let p = propose(&state, &[], &[refused], &read, day("2026-01-31")).unwrap();
        assert!(p.marks.marks[0].exception.is_none());
        assert!(p.changes.iter().any(|c| c.action == Action::Refused));
    }
}

#[test]
fn the_file_round_trips_and_a_newer_or_damaged_file_is_refused_not_ignored() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(load(root.path()).unwrap(), None);
    let state = current(mark("size", Measure::Lines, &["s"], 100.0));
    save(root.path(), &state).unwrap();
    assert_eq!(load(root.path()).unwrap(), Some(state));
    let path = root.path().join(MARKS_FILE);
    for (text, why) in [
        (r#"{"version": 2, "marks": []}"#, "Update Craft Anything"),
        (r#"{"marks": []}"#, "version"),
        ("not json", "JSON"),
        (r#"{"version": 1, "marks": [{"id":"a","measure":"files","scope":["x"],"value":-1,"contract":""}]}"#, "valid"),
    ] {
        std::fs::write(&path, text).unwrap();
        let e = load(root.path()).unwrap_err();
        assert!(e.message.contains(why), "{text}: {}", e.message);
    }
}

#[test]
fn the_schema_is_current() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/schemas/quality-marks.schema.json");
    let saved = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(saved.replace("\r\n", "\n"), quality_marks_schema());
}

fn scope(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn scope_entries_that_differ_only_in_spelling_share_one_contract() {
    let one = |items: &[&str]| normalize_scope(Measure::Files, &scope(items)).unwrap();
    assert_eq!(one(&["src /"]), one(&["src"]), "trailing space and slash go together");
    assert_eq!(one(&["app//src", "app/src/"]), vec!["app/src".to_string()], "repeated separators are one folder");
    let again = one(&["src /"]);
    assert_eq!(normalize_scope(Measure::Files, &again).unwrap(), again, "normalising twice changes nothing");
    assert_eq!(one(&["a", "a/b/c", "a/b", "ab"]), scope(&["a", "ab"]), "entries inside another folder drop out");
    // Entry boundaries are part of the digest.
    assert_ne!(contract_digest(Measure::Warnings, &scope(&["a", "b"])), contract_digest(Measure::Warnings, &scope(&["a\0b"])));
}

#[test]
fn a_scope_with_a_colon_is_refused_for_files_but_fine_for_labels() {
    assert!(normalize_scope(Measure::Files, &scope(&["src/C:evil"])).is_err());
    assert!(normalize_scope(Measure::Warnings, &scope(&["lint: all crates"])).is_ok());
}

#[test]
fn counts_are_whole_numbers_and_percentages_are_not() {
    for m in [Measure::Files, Measure::Lines, Measure::Warnings] {
        assert!(value_ok(m, 1.5).is_err(), "{m:?}");
        assert!(value_ok(m, 2.0).is_ok());
    }
    assert!(value_ok(Measure::CoveragePercent, 81.5).is_ok());
    assert!(value_ok(Measure::Similarity, 99.25).is_ok());
}

#[test]
fn a_file_the_next_load_would_refuse_is_not_written() {
    let root = tempfile::tempdir().unwrap();
    let mut state = QualityMarks::default();
    let big = "x".repeat(MAX_TEXT);
    let mut m = mark("a", Measure::Warnings, &["all"], 1.0);
    m.exception = Some(Exception { reason: big, expires: "2026-06-10".into() });
    for i in 0..MAX_MARKS {
        let mut n = m.clone();
        n.id = format!("m{i}");
        n.scope = vec!["s".repeat(200); 40];
        state.marks.push(n);
    }
    assert!(save(root.path(), &state).is_err());
    assert!(!root.path().join(MARKS_FILE).exists(), "nothing replaced the file");
}

#[test]
fn one_warning_count_never_stands_in_for_marks_of_different_scopes() {
    let root = tempfile::tempdir().unwrap();
    let client = mark("client", Measure::Warnings, &["client"], 5.0);
    let server = mark("server", Measure::Warnings, &["server"], 5.0);
    let given = Inputs { warnings: Some(0), ..inputs() };
    let both = QualityMarks { version: MARKS_VERSION, marks: vec![client.clone(), server.clone()] };
    let findings = check(root.path(), &both, &given, &CancelToken::default(), day("2026-06-01"));
    assert!(findings.iter().all(|f| f.status == Status::CouldNotRun), "{findings:?}");
    assert_eq!(outcome(&findings), Outcome::CouldNotRun);
    // One scope alone is measured as before.
    let one = QualityMarks { version: MARKS_VERSION, marks: vec![client.clone()] };
    assert_eq!(check(root.path(), &one, &given, &CancelToken::default(), day("2026-06-01"))[0].status, Status::Improved);
    // A new scope can't be started beside an existing one, and nothing tightens meanwhile.
    let add = NewMark { id: "server".into(), measure: Measure::Warnings, scope: vec!["server".into()] };
    let read = |m: &Mark| measure(root.path(), m, &given, &CancelToken::default());
    let p = propose(&one, &[add], &[], &read, day("2026-06-01")).unwrap();
    assert!(!p.changes_file(), "{:?}", p.changes);
    assert_eq!(p.marks, one);
}

#[test]
fn an_addition_that_is_refused_anyway_does_not_hold_back_valid_marks() {
    let root = tempfile::tempdir().unwrap();
    let one = QualityMarks { version: MARKS_VERSION, marks: vec![mark("client", Measure::Warnings, &["client"], 5.0)] };
    let given = Inputs { warnings: Some(0), ..inputs() };
    let read = |m: &Mark| measure(root.path(), m, &given, &CancelToken::default());
    let add = |id: &str, scope: &str| NewMark { id: id.into(), measure: Measure::Warnings, scope: vec![scope.into()] };
    // Refused for a bad id and for a taken id, each in another scope: neither can start a second
    // scope, so the shared count still stands for "client".
    let adds = [add("client_copy", "client"), add("BAD", "server"), add("client", "other")];
    let p = propose(&one, &adds, &[], &read, day("2026-06-01")).unwrap();
    let change = |id: &str| p.changes.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("{id}: {:?}", p.changes));
    assert_eq!((change("client").action, change("client").to), (Action::Tightened, Some(0.0)), "{:?}", p.changes);
    assert_eq!(change("client_copy").action, Action::Added, "{:?}", p.changes);
    assert_eq!(p.changes.iter().filter(|c| c.action == Action::Refused).count(), 2, "{:?}", p.changes);
}

#[test]
fn an_addition_turned_down_for_the_limit_does_not_hold_back_valid_marks() {
    let root = tempfile::tempdir().unwrap();
    let mut marks = vec![mark("client", Measure::Warnings, &["client"], 5.0)];
    marks.extend((1..MAX_MARKS - 1).map(|i| mark(&format!("m{i}"), Measure::Lines, &["a"], 1.0)));
    let full_but_one = QualityMarks { version: MARKS_VERSION, marks };
    assert_eq!(full_but_one.marks.len(), MAX_MARKS - 1);
    let given = Inputs { warnings: Some(0), ..inputs() };
    let read = |m: &Mark| measure(root.path(), m, &given, &CancelToken::default());
    let add = |id: &str, scope: &str| NewMark { id: id.into(), measure: Measure::Warnings, scope: vec![scope.into()] };
    // Room for one: the first is accepted, the second (another scope) is turned down for the limit.
    let p = propose(&full_but_one, &[add("client_copy", "client"), add("server", "server")], &[], &read, day("2026-06-01")).unwrap();
    let change = |id: &str| p.changes.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("{id}: {:?}", p.changes));
    assert_eq!((change("client").action, change("client").to), (Action::Tightened, Some(0.0)), "{:?}", p.changes);
    assert_eq!(change("client_copy").action, Action::Added, "{:?}", p.changes);
    assert_eq!(change("server").action, Action::Refused, "{:?}", p.changes);
}

#[test]
fn an_addition_that_cannot_be_read_keeps_its_place_and_its_id() {
    let root = tempfile::tempdir().unwrap();
    let given = Inputs { warnings: Some(0), ..inputs() };
    let read = |m: &Mark| measure(root.path(), m, &given, &CancelToken::default());
    let unreadable = |id: &str| NewMark { id: id.into(), measure: Measure::Lines, scope: vec!["missing".into()] };
    let add = |id: &str| NewMark { id: id.into(), measure: Measure::Warnings, scope: vec!["server".into()] };
    let client = mark("client", Measure::Warnings, &["client"], 5.0);
    // The last place, then the same new id: in both, the later warnings scope is turned down, so the
    // one warning count still stands for `client` alone and no second scope starts from it.
    let mut marks = vec![client.clone()];
    marks.extend((1..MAX_MARKS - 1).map(|i| mark(&format!("m{i}"), Measure::Lines, &["a"], 1.0)));
    let full_but_one = QualityMarks { version: MARKS_VERSION, marks };
    for (current, adds) in [(full_but_one, [unreadable("size"), add("server")]), (current(client), [unreadable("twice"), add("twice")])] {
        let p = propose(&current, &adds, &[], &read, day("2026-06-01")).unwrap();
        let tightened = p.changes.iter().find(|c| c.id == "client").unwrap();
        assert_eq!((tightened.action, tightened.to), (Action::Tightened, Some(0.0)), "{:?}", p.changes);
        assert!(p.changes.iter().all(|c| c.action != Action::Added), "{:?}", p.changes);
        assert_eq!(p.marks.marks.len(), current.marks.len());
    }
}

#[test]
fn the_entry_budget_stops_a_wide_folder_exactly_at_its_limit() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("wide");
    std::fs::create_dir(&dir).unwrap();
    for i in 0..4 {
        std::fs::write(dir.join(i.to_string()), "x").unwrap();
    }
    let m = mark("wide", Measure::Files, &["wide"], 0.0);
    let within = |limit| tree_reading_within(root.path(), &m, &CancelToken::default(), limit);
    assert_eq!(within(5), Ok(4.0), "the folder and its 4 files fit in 5 entries");
    assert!(within(4).unwrap_err().contains("more than 4 entries"));
}
