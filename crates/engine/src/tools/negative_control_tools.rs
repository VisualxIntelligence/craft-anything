//! A check that has never failed proves little. `build_check_negative_control` takes the
//! project's own test command and shows it can fail: it snapshots the project, prepares separate
//! baseline and mutant copies, and fingerprints the live tree before and after. The baseline tests
//! must pass before the changed copy is tested. A rerun with a test seen failing means the tests caught the change;
//! a passing one that ran tests means they have no teeth for it. Anything else (no test runner, no tests, a mutation that did nothing or that
//! no longer builds, a timeout) is "could not run", which is never counted as covered. Ids follow
//! docs/tool-ids.md.

use super::artifact_tools::fresh_dir_in;
use super::interaction_tools::{inbox, workspace_of};
use crate::tool::{Ctx, Effects, Requires, ToolOutput, ToolSpec, Toolset, parse_params, schema_of};
use crate::toolchains::{self, Toolchain};
use craft_anything_evidence::{ErrorCode, ToolError, sha256_hex};
use craft_anything_platform::cancel::CancelToken;
use craft_anything_platform::process::Process;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// Most files and folders a project may have to be copied (and fingerprinted).
const MAX_ENTRIES: usize = 50_000;
/// Most bytes of files a project may have to be copied.
const MAX_BYTES: u64 = 1024 * 1024 * 1024;
/// Largest file a mutation reads.
const MAX_MUTATED_FILE: u64 = 8 * 1024 * 1024;
/// Output kept from a test run (its tail, where failures are).
const OUTPUT_TAIL: usize = 4 * 1024;

pub fn specs() -> Vec<ToolSpec> {
    vec![ToolSpec {
        id: "build_check_negative_control",
        title: "Prove the tests can fail",
        summary: "Show the project's own tests can fail: copy the project, run its tests on the copy (they must pass), change one piece of text in one file of the copy, and run them again. Reports `caught` (the tests failed, so they guard that text), `not_caught` (they still passed: the check has no teeth for it) or `could_not_run` (with the reason: no tests, a failing baseline, a change that did nothing or broke the build, a timeout…), which is never coverage. Rust, Go and Python test counts are recognized; only Rust failure output can establish `caught`. Node.js scripts cannot produce a test verdict. The project itself is never touched, and the result says whether it was verified unchanged. The tests run with no network, the host read-only and `/run` hidden; a Unix socket elsewhere on the host can still be connected to.",
        beginner: "Checks that the project's tests really notice a deliberate break.",
        toolset: Toolset::Build,
        effects: Effects::LAUNCHES_PROCESS.union(Effects::WRITES_FILESYSTEM).union(Effects::EXECUTES_FOREIGN_CODE),
        requires: Requires::Nothing,
        input_schema: schema_of::<NegativeControlParams>,
        run: build_check_negative_control,
    }]
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NegativeControlParams {
    /// The file to change in the copy, relative to the project (the app folder), e.g. `src/lib.rs`.
    pub file: String,
    /// Exact text to replace; it must appear exactly once in the file.
    pub find: String,
    /// What it becomes: a change the tests should notice.
    pub replace: String,
    /// Time limit in seconds for each run of the tests or the build (default 600, at most 7200).
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

/// Why a control could not give a verdict, or a failure of the tool itself (a stop request).
enum Fail {
    Could(&'static str, String),
    Tool(ToolError),
}

impl From<ToolError> for Fail {
    fn from(e: ToolError) -> Fail {
        Fail::Tool(e)
    }
}

fn could(reason: &'static str, why: impl Into<String>) -> Fail {
    Fail::Could(reason, why.into())
}

/// What one run of the project's tests (or build) came to.
struct Step {
    code: Option<i32>,
    passed: bool,
    /// The end of its output, where a summary is.
    text: String,
    /// The end of its error output alone, where build diagnostics are.
    errors: String,
    tail: String,
}

fn build_check_negative_control(ctx: &mut Ctx<'_>, params: Value) -> Result<ToolOutput, ToolError> {
    let p: NegativeControlParams = parse_params(params)?;
    let ws = inbox(ctx).as_ref().and_then(workspace_of).ok_or_else(|| {
        ToolError::new(ErrorCode::FeatureMissing, "This tool works only while a project is being built.")
            .with_remediation("Start a build (rebuild_start or the app), then use it from the builder.")
    })?;
    ctx.report(None, "Proving the tests can fail");
    negative_control(&ws.app_dir(), &p, &ctx.cancel).map(ToolOutput::Value)
}

/// What the project and its repository may cost to read, shared by every walk of one control.
struct Budget {
    bytes: u64,
    entries: usize,
}

impl Budget {
    fn new() -> Budget {
        Budget { bytes: MAX_BYTES, entries: MAX_ENTRIES }
    }

    fn too_large() -> Fail {
        could("project_too_large", format!("The project and its repository have more than {MAX_ENTRIES} files and folders or {} MiB to read.", MAX_BYTES >> 20))
    }

    /// One more file or folder.
    fn entry(&mut self) -> Result<(), Fail> {
        self.entries = self.entries.checked_sub(1).ok_or_else(Budget::too_large)?;
        Ok(())
    }

    /// `n` more bytes to read.
    fn bytes(&mut self, n: u64) -> Result<(), Fail> {
        self.bytes = self.bytes.checked_sub(n).ok_or_else(Budget::too_large)?;
        Ok(())
    }
}

/// A small text file of the repository's, read under the budget. None only when it isn't there:
/// one that exists but can't be read (a folder, no permission) is an error, because skipping it
/// would leave part of the repository outside the sandbox and the fingerprint.
fn read_git_text(path: &Path, budget: &mut Budget) -> Result<Option<String>, Fail> {
    let unreadable = |why: String| could("project_unreadable", format!("{}: {why}", path.display()));
    match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(unreadable(e.to_string())),
        Ok(m) if !m.is_file() => return Err(unreadable("not a file".into())),
        Ok(_) => {}
    }
    match craft_anything_platform::fs::read_file_capped(path, 64 * 1024) {
        Ok(bytes) => {
            budget.bytes(bytes.len() as u64)?;
            Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
        }
        Err(e) if e.code == ErrorCode::OverLimit => Err(Budget::too_large()),
        Err(e) => Err(unreadable(e.message)),
    }
}

/// The control with the isolation this host offers (see [`Isolation::detect`]).
fn negative_control(app: &Path, p: &NegativeControlParams, cancel: &CancelToken) -> Result<Value, ToolError> {
    negative_control_with(app, p, cancel, Isolation::detect(app))
}

/// How the tests run. They never run without a sandbox: a test can write to the live project by
/// its absolute path, and noticing that afterwards doesn't undo it.
#[derive(Clone)]
enum Isolation {
    /// Through bubblewrap, with the live project and its git repository mounted read-only.
    Sandboxed { bwrap: PathBuf, read_only: Vec<PathBuf> },
    /// No usable sandbox on this host: nothing is run.
    Unavailable,
    /// Tests only: run directly, to exercise what happens when a run does reach the live tree.
    #[cfg(test)]
    Direct,
}

impl Isolation {
    fn detect(app: &Path) -> Isolation {
        let Some(bwrap) = craft_anything_platform::which::which("bwrap") else { return Isolation::Unavailable };
        let mut read_only = vec![std::fs::canonicalize(app).unwrap_or_else(|_| app.to_path_buf())];
        read_only.extend(git_dirs(app, &mut Budget::new()).map(|(dirs, _)| dirs).unwrap_or_default());
        // Namespaces can be refused (containers, hardened kernels): try one before relying on it.
        let probe = Process::new(&bwrap).args(sandbox_args(&read_only)).args(["--", "true"]).timeout(Duration::from_secs(10)).label("the sandbox check").run();
        match probe {
            Ok(o) if o.success => Isolation::Sandboxed { bwrap, read_only },
            _ => Isolation::Unavailable,
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Isolation::Sandboxed { .. } => "sandboxed",
            Isolation::Unavailable => "none",
            #[cfg(test)]
            Isolation::Direct => "test_direct",
        }
    }
}

fn no_sandbox() -> Fail {
    could(
        "no_sandbox",
        "No usable sandbox on this host (bubblewrap with user namespaces), so the project's tests were not run: they could write into the live project.",
    )
}

/// Mount the host read-only, including every protected project and repository path, and give the
/// run a private network of its own: the project's tests can't reach the network, so a verdict
/// never depends on one, and nothing they run can send the project anywhere.
fn sandbox_args(read_only: &[PathBuf]) -> Vec<OsString> {
    let mut args: Vec<OsString> = ["--ro-bind", "/", "/", "--unshare-net", "--die-with-parent"].iter().map(OsString::from).collect();
    // A read-only mount does not stop a connection to a socket in it, and the host's services
    // (D-Bus, container engines, the user's session) listen under /run: hide it. Before the
    // paths below, so a project kept there is still mounted.
    args.extend(["--tmpfs".into(), "/run".into()]);
    for path in read_only {
        args.extend(["--ro-bind".into(), path.into(), path.into()]);
    }
    args
}

/// The whole control on the project in `app`. `cancel` stops a running program.
fn negative_control_with(app: &Path, p: &NegativeControlParams, cancel: &CancelToken, isolation: Isolation) -> Result<Value, ToolError> {
    negative_control_in(app, p, cancel, isolation, &std::env::temp_dir())
}

/// As [`negative_control_with`], with the folder the temporary copies are made in (the host's
/// temporary folder, unless a test says otherwise).
fn negative_control_in(app: &Path, p: &NegativeControlParams, cancel: &CancelToken, isolation: Isolation, scratch: &Path) -> Result<Value, ToolError> {
    let mut copy_dir = None;
    let mut report = json!({"file": p.file, "isolation": isolation.name()});
    let mut budget = Budget::new();
    let (result, before) = if matches!(isolation, Isolation::Unavailable) {
        (Err(no_sandbox()), None)
    } else {
        match tree(app, cancel, &mut budget) {
            Ok((entries, fingerprint)) => (run_control(app, &entries, p, cancel, (&isolation, scratch), &mut copy_dir, &mut report), Some(fingerprint)),
            Err(fail) => (Err(fail), None),
        }
    };
    if let Some(dir) = &copy_dir {
        // Best effort: a folder left in the temp area is harmless, and the verdict stands.
        let _ = std::fs::remove_dir_all(dir);
    }
    // A stop request ends the control as one, whatever the live tree looks like.
    if let Err(Fail::Tool(e)) = result {
        return Err(e);
    }
    // The live project must be exactly as it was, whatever the verdict was.
    let after = before.map(|a| tree(app, cancel, &mut Budget::new()).map(|(_, b)| a == b));
    let (unchanged, unverified) = match after {
        Some(Ok(same)) => (Some(same), None),
        Some(Err(Fail::Tool(e))) => return Err(e),
        Some(Err(Fail::Could(_, why))) => (None, Some(why)),
        None => (None, None),
    };
    let (verdict, reason, why) = match (result, unchanged, unverified) {
        // A change in the live tree outranks how the run itself ended; that is kept as a detail.
        (result, Some(false), _) => {
            if let Err(Fail::Could(step_reason, step_why)) = result {
                report["step_failure"] = json!({"reason": step_reason, "why": step_why});
            }
            ("could_not_run", Some("live_tree_changed"), Some("The project's files changed while the control ran, so its result can't be trusted.".to_string()))
        }
        (Ok(verdict), Some(true), _) => (verdict, None, None),
        // Not two fingerprints that differ: the second one could not be taken. How the run itself
        // ended is kept as a detail here too.
        (result @ Ok(_), None, why) | (result, None, why @ Some(_)) => {
            if let Err(Fail::Could(step_reason, step_why)) = result {
                report["step_failure"] = json!({"reason": step_reason, "why": step_why});
            }
            (
                "could_not_run",
                Some("live_tree_unverified"),
                Some(format!("The project could not be read again after the control ran, so it isn't known to be unchanged: {}", why.unwrap_or_default())),
            )
        }
        (Err(Fail::Could(reason, why)), _, _) => ("could_not_run", Some(reason), Some(why)),
        (Err(Fail::Tool(e)), _, _) => return Err(e),
    };
    report["verdict"] = json!(verdict);
    report["covered"] = json!(verdict == "caught");
    report["reason"] = json!(reason);
    report["why"] = json!(why);
    report["live_tree_unchanged"] = json!(unchanged);
    Ok(report)
}

/// Copy, baseline, mutate, rerun. Details for the report go into `report` as they become known.
fn run_control(
    app: &Path,
    entries: &[Entry],
    p: &NegativeControlParams,
    cancel: &CancelToken,
    (isolation, scratch): (&Isolation, &Path),
    copy_dir: &mut Option<PathBuf>,
    report: &mut Value,
) -> Result<&'static str, Fail> {
    if matches!(isolation, Isolation::Unavailable) {
        return Err(no_sandbox());
    }
    let tool = toolchains::found_in(app).ok_or_else(|| could("no_toolchain", "Craft Anything doesn't know how to test this kind of project."))?;
    report["toolchain"] = json!(tool.name);
    report["command"] = json!(tool.test.join(" "));
    if tool.test.is_empty() {
        return Err(could("no_tests", format!("{} has no test command.", tool.name)));
    }
    if let Some(name) = &tool.test_script {
        let script = crate::outputs::npm_script(app, name).unwrap_or_default();
        if script.is_empty() || tool.no_tests.iter().any(|n| n == script.trim()) {
            return Err(could("no_tests", format!("package.json has no `{name}` script to run.")));
        }
    }
    if p.find.is_empty() || p.find == p.replace {
        return Err(could("mutation_no_effect", "The change must replace some text with different text."));
    }
    let limit = Duration::from_secs(p.timeout_secs.unwrap_or(600).clamp(1, 7200));
    scratch_outside_project(scratch, app)?;
    let root = fresh_dir_in(scratch, "craft-anything-control").map_err(|e| could("copy_failed", e.message))?;
    *copy_dir = Some(root.clone());
    let snapshot = root.join("snapshot");
    copy_tree(&snapshot, entries, cancel)?;
    let (snapshot_entries, _) = tree(&snapshot, cancel, &mut Budget::new())?;
    let baseline_copy = root.join("baseline");
    let copy = root.join("mutant");
    copy_tree(&baseline_copy, &snapshot_entries, cancel)?;
    copy_tree(&copy, &snapshot_entries, cancel)?;
    report["copied_entries"] = json!(entries.len());
    let occurrences = mutate(&copy, p)?;
    report["occurrences"] = json!(occurrences);

    // Both copies get the same preparation, so a test that needs what a build leaves behind sees it
    // in each, and a failure that follows only the change can't come from the build having run.
    if !tool.build.is_empty() {
        let built = run_step(&baseline_copy, tool, &tool.build, limit, cancel, isolation)?;
        if !built.passed {
            return Err(could(
                "baseline_failed",
                format!("The project doesn't build before any change, so a failure afterwards proves nothing:\n{}", built.tail),
            ));
        }
    }
    let baseline = run_step(&baseline_copy, tool, &tool.test, limit, cancel, isolation)?;
    report["baseline"] = json!({"exit_code": baseline.code, "passed": baseline.passed});
    if !baseline.passed {
        return Err(match says_no_tests(tool, &baseline.text) {
            true => could("no_tests", "The tests ran nothing."),
            false => could("baseline_failed", format!("The tests fail before any change, so a failure afterwards proves nothing:\n{}", baseline.tail)),
        });
    }
    if tool.tests_executed(&baseline.text).unwrap_or(0) == 0 {
        return Err(ran_nothing(tool, "The tests passed but ran no test we can see."));
    }

    // A change that no longer builds fails every test run, so it says nothing about the tests.
    if !tool.build.is_empty() {
        let built = run_step(&copy, tool, &tool.build, limit, cancel, isolation)?;
        if !built.passed {
            return Err(could("mutation_breaks_build", format!("The changed project doesn't build, so the tests failing proves nothing:\n{}", built.tail)));
        }
    }
    let mutated = run_step(&copy, tool, &tool.test, limit, cancel, isolation)?;
    let executed = tool.tests_executed(&mutated.text);
    report["mutated"] = json!({"exit_code": mutated.code, "passed": mutated.passed, "tests_executed": executed, "output_tail": mutated.tail});
    // Nothing ran is checked first: a run with no test can't have shown the tests don't notice.
    if mutated.passed {
        return match executed.unwrap_or(0) {
            0 => Err(ran_nothing(tool, "The tests passed after the change but ran no test we can see.")),
            _ => Ok("not_caught"),
        };
    }
    if says_no_tests(tool, &mutated.text) {
        return Err(could("no_tests", "The tests ran nothing after the change."));
    }
    // Only a test seen failing is a catch: a failing exit alone may be the harness, the build or
    // the machine.
    if tool.shows_broken_tests(&mutated.errors) {
        return Err(could(
            "mutation_breaks_build",
            format!("The tests didn't build or start after the change, so they failed without checking anything:\n{}", mutated.tail),
        ));
    }
    if !tool.shows_failing_test(&mutated.text) {
        return Err(could(
            "failure_unexplained",
            format!("The run failed but shows no failing test, so it isn't evidence the tests notice the change:\n{}", mutated.tail),
        ));
    }
    Ok("caught")
}

/// Refuses a scratch area (where the copies are made) that lies inside the live project or its
/// repository: copies left there by a failed cleanup would change the live tree.
fn scratch_outside_project(scratch: &Path, app: &Path) -> Result<(), Fail> {
    let at = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let scratch = resolved(scratch).ok_or_else(|| {
        could("scratch_inside_project", format!("The temporary folder {} can't be resolved. Set TMPDIR to an existing folder.", scratch.display()))
    })?;
    let mut protected = vec![at(app)];
    protected.extend(git_dirs(app, &mut Budget::new())?.0.iter().map(|d| at(d)));
    match protected.iter().find(|p| scratch.starts_with(p)) {
        Some(inside) => Err(could(
            "scratch_inside_project",
            format!(
                "The temporary folder {} is inside {}, so the control's copies would be made in the live project. Set TMPDIR elsewhere.",
                scratch.display(),
                inside.display()
            ),
        )),
        None => Ok(()),
    }
}

/// Where `path` really is, or would be once made: its deepest existing ancestor resolved, with
/// the missing rest appended. None when the missing rest has a `..`, which can't be followed yet.
fn resolved(path: &Path) -> Option<PathBuf> {
    let path = std::path::absolute(path).ok()?;
    let (real, base) = path.ancestors().find_map(|base| Some((std::fs::canonicalize(base).ok()?, base)))?;
    let rest = path.strip_prefix(base).ok()?;
    rest.components().all(|c| matches!(c, Component::Normal(_))).then(|| real.join(rest))
}

/// Whether the output says no test ran, in the words the toolchain's catalogue lists.
fn says_no_tests(tool: &Toolchain, text: &str) -> bool {
    tool.test_script.is_none() && tool.no_tests.iter().any(|n| text.contains(n.as_str()))
}

/// A run that shows no executed test: no tests, or a toolchain whose output we can't count yet.
fn ran_nothing(tool: &Toolchain, why: &str) -> Fail {
    if tool.tests_executed("").is_none() {
        could("tests_not_recognised", format!("{} prints no test count Craft Anything can read yet, so a pass or a failure proves nothing.", tool.name))
    } else {
        could("no_tests", why)
    }
}

/// Run one command of the toolchain in the copy. A missing runner (126/127 or an unavailable
/// program) and a time-out are "could not run"; a stop request is passed on.
fn run_step(copy: &Path, tool: &Toolchain, command: &[String], limit: Duration, cancel: &CancelToken, isolation: &Isolation) -> Result<Step, Fail> {
    let (program, args) = tool.command(copy, command).ok_or_else(|| could("no_tests", format!("{} has no such command.", tool.name)))?;
    let cancel = cancel.clone();
    let (program, args): (PathBuf, Vec<OsString>) = match isolation {
        Isolation::Sandboxed { bwrap, read_only } => {
            let temp = copy.join(".craft-control-tmp");
            match std::fs::create_dir(&temp) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && std::fs::symlink_metadata(&temp).is_ok_and(|m| m.is_dir()) => {}
                Err(e) => return Err(could("copy_failed", format!("{}: {e}", temp.display()))),
            }
            let mut wrapped = sandbox_args(read_only);
            wrapped.extend(["--dev".into(), "/dev".into(), "--tmpfs".into(), "/tmp".into()]);
            wrapped.extend(["--bind".into(), copy.into(), copy.into(), "--chdir".into(), copy.into()]);
            for (name, path) in [
                ("TMPDIR", temp),
                ("GOCACHE", copy.join(".cache/go-build")),
                ("GOPATH", copy.join(".go")),
                ("XDG_CACHE_HOME", copy.join(".cache")),
                ("CARGO_TARGET_DIR", copy.join("target")),
            ] {
                wrapped.extend(["--setenv".into(), name.into(), path.into_os_string()]);
            }
            for (name, value) in [("CARGO_NET_OFFLINE", "true"), ("GOPROXY", "off"), ("GOSUMDB", "off")] {
                wrapped.extend(["--setenv".into(), name.into(), value.into()]);
            }
            wrapped.push("--".into());
            wrapped.push(program.into_os_string());
            wrapped.extend(args.iter().map(OsString::from));
            (bwrap.clone(), wrapped)
        }
        Isolation::Unavailable => return Err(no_sandbox()),
        #[cfg(test)]
        Isolation::Direct => (program, args.iter().map(OsString::from).collect()),
    };
    let out = Process::new(&program)
        .args(&args)
        .cwd(copy)
        // The catalogue's "no tests" markers are English.
        .env("LC_ALL", "C")
        .timeout(limit)
        .stdout_cap(4 * 1024 * 1024)
        .stderr_cap(4 * 1024 * 1024)
        .cancel_when(move || cancel.is_cancelled())
        .label("the project's tests")
        .run();
    let out = match out {
        Ok(o) => o,
        Err(e) if e.code == ErrorCode::Cancelled => return Err(Fail::Tool(e)),
        Err(e) if e.code == ErrorCode::TimedOut => return Err(could("timed_out", e.message)),
        Err(e) => return Err(could("runner_missing", e.message)),
    };
    if matches!(out.code, Some(126 | 127)) {
        return Err(could("runner_missing", format!("`{}` could not be started (exit {}).", command.join(" "), out.code.unwrap_or_default())));
    }
    let errors = out.stderr_end_text();
    let text = format!("{}{errors}", out.stdout_end_text());
    Ok(Step { code: out.code, passed: out.success, tail: tail(&text), text, errors })
}

fn tail(s: &str) -> String {
    let mut start = s.len().saturating_sub(OUTPUT_TAIL);
    while !s.is_char_boundary(start) {
        start += 1;
    }
    s.get(start..).unwrap_or_default().to_string()
}

/// Apply the mutation to the copy's file; how many times the text was there (always 1 on success).
fn mutate(copy: &Path, p: &NegativeControlParams) -> Result<usize, Fail> {
    let rel = Path::new(&p.file);
    if p.file.is_empty() || rel.is_absolute() || rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(could("bad_file", "The file must be a path inside the project, without `..`."));
    }
    let path = copy.join(rel);
    let meta = std::fs::symlink_metadata(&path).map_err(|e| could("bad_file", format!("{}: {e}", p.file)))?;
    if !meta.is_file() || meta.len() > MAX_MUTATED_FILE {
        return Err(could("bad_file", format!("{} isn't a regular text file of a size that can be changed.", p.file)));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| could("bad_file", format!("{} isn't readable text: {e}", p.file)))?;
    // Overlapping occurrences count: `aa` is twice in `aaa`, though only one disjoint match fits.
    let n = match (text.find(p.find.as_str()), text.rfind(p.find.as_str())) {
        (None, _) | (_, None) => 0,
        (Some(first), Some(last)) if first == last => 1,
        _ => 2,
    };
    if n != 1 {
        let why = if n == 0 { "isn't in" } else { "appears more than once in" };
        return Err(could("mutation_no_effect", format!("The text to replace {why} {}; it must appear exactly once.", p.file)));
    }
    write_keeping_mode(&path, &meta, text.replacen(p.find.as_str(), &p.replace, 1).as_bytes()).map_err(|e| could("copy_failed", format!("{}: {e}", p.file)))?;
    Ok(n)
}

/// Writes a copy's file whatever its mode (the copy keeps its source's, which may be read-only),
/// leaving the mode as it was.
fn write_keeping_mode(path: &Path, meta: &std::fs::Metadata, bytes: &[u8]) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = meta.permissions().mode();
        if mode & 0o200 == 0 {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode | 0o200))?;
            let written = std::fs::write(path, bytes);
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
            return written;
        }
    }
    let _ = meta;
    std::fs::write(path, bytes)
}

/// One file or folder of the project, read without following links.
struct Entry {
    rel: PathBuf,
    is_dir: bool,
    len: u64,
    /// Its permission bits (the nine, not setuid, setgid or sticky); 0 where there are none.
    mode: u32,
    /// Hash of a file's bytes.
    hash: String,
    /// Where a file is read from: itself, or the file inside the project that a link names.
    source: PathBuf,
    /// What a link says, when this file is one.
    link: Option<PathBuf>,
}

/// Every entry of the project except `.git`, parents before children, and a fingerprint of the
/// project: each path, size, link and the hash of each file's bytes, and the repository's own
/// state (see [`git_state`]) so a write into the live repository is seen too.
///
/// A link inside the project that names a file inside it is read as that file, so the copy has no
/// links. One that leads outside the project (or into `.git`), or to anything but a file, is
/// refused: a test run in the copy could write through it into the live tree.
fn tree(root: &Path, cancel: &CancelToken, budget: &mut Budget) -> Result<(Vec<Entry>, String), Fail> {
    let unreadable = |what: &Path, e: std::io::Error| could("project_unreadable", format!("{}: {e}", what.display()));
    let canonical = std::fs::canonicalize(root).map_err(|e| unreadable(root, e))?;
    let mut entries = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(dir) = stack.pop() {
        let abs = root.join(&dir);
        for item in std::fs::read_dir(&abs).map_err(|e| unreadable(&abs, e))? {
            stopped(cancel)?;
            let item = item.map_err(|e| unreadable(&abs, e))?;
            let name = item.file_name();
            budget.entry()?;
            if name == ".git" {
                continue;
            }
            let (rel, path) = (dir.join(&name), item.path());
            let meta = std::fs::symlink_metadata(&path).map_err(|e| unreadable(&rel, e))?;
            let (mut source, mut link, mut meta) = (path.clone(), None, meta);
            if meta.is_symlink() {
                let target =
                    std::fs::canonicalize(&path).map_err(|e| could("symlink_unresolved", format!("{} is a link that leads nowhere: {e}", rel.display())))?;
                let inside = target.strip_prefix(&canonical).is_ok_and(|r| !r.components().any(|c| c.as_os_str() == ".git"));
                if !inside {
                    return Err(could(
                        "symlink_outside_project",
                        format!("{} is a link that leads outside the project, so a test run could write through it into the live tree.", rel.display()),
                    ));
                }
                meta = std::fs::metadata(&target).map_err(|e| unreadable(&rel, e))?;
                if !meta.is_file() {
                    return Err(could("symlink_unsupported", format!("{} is a link to something other than a file.", rel.display())));
                }
                link = Some(std::fs::read_link(&path).map_err(|e| unreadable(&rel, e))?);
                source = target;
            }
            let is_dir = meta.is_dir();
            if !is_dir && !meta.is_file() {
                continue;
            }
            if is_dir {
                stack.push(rel.clone());
            } else {
                budget.bytes(meta.len())?;
            }
            let hash = if is_dir { String::new() } else { hash_file(&source, meta.len()).map_err(|e| unreadable(&rel, e))? };
            entries.push(Entry { rel, is_dir, len: meta.len(), mode: permission_bits(&meta), hash, source, link });
        }
    }
    entries.sort_by(|a, b| a.rel.cmp(&b.rel));
    let mut lines = String::new();
    for e in &entries {
        let link = e.link.as_ref().map(|l| l.display().to_string()).unwrap_or_default();
        lines.push_str(&format!("{}\0{}\0{}\0{:o}\0{}\0{link}\n", e.rel.display(), u8::from(e.is_dir), e.len, e.mode, e.hash));
    }
    lines.push_str(&git_state(root, cancel, budget)?);
    Ok((entries, sha256_hex(lines.as_bytes())))
}

fn permission_bits(meta: &std::fs::Metadata) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        meta.permissions().mode() & 0o777
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        0
    }
}

/// The hash of up to `len` bytes of a file.
fn hash_file(path: &Path, len: u64) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = std::fs::File::open(path)?.take(len);
    let (mut hasher, mut buf) = (Sha256::new(), [0u8; 64 * 1024]);
    loop {
        let n = file.read(&mut buf)?;
        let Some(read) = buf.get(..n).filter(|r| !r.is_empty()) else { break };
        hasher.update(read);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// The git repository directories of the project: the one `.git` is (or names, for a worktree's
/// `.git` file) and its common one, with the text of a `.git` file. None without a `.git`.
fn git_dirs(root: &Path, budget: &mut Budget) -> Result<(Vec<PathBuf>, Option<String>), Fail> {
    let mut found = None;
    for parent in root.ancestors() {
        let dot = parent.join(".git");
        // The link itself first: a `.git` link that leads nowhere is a repository we can't see, not no repository.
        match std::fs::symlink_metadata(&dot) {
            Ok(link) => {
                let meta = if link.is_symlink() {
                    std::fs::metadata(&dot).map_err(|e| could("project_unreadable", format!("{} is a link that can't be followed: {e}", dot.display())))?
                } else {
                    link
                };
                found = Some((parent, dot, meta));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(could("project_unreadable", format!("{}: {e}", dot.display()))),
        }
    }
    let Some((owner, dot, meta)) = found else { return Ok((Vec::new(), None)) };
    let (mut dirs, mut file_text) = (Vec::new(), None);
    if meta.is_dir() {
        dirs.push(dot);
    } else {
        let text = read_git_text(&dot, budget)?.ok_or_else(|| could("project_unreadable", format!("{} can't be read.", dot.display())))?;
        if let Some(named) = text.trim().strip_prefix("gitdir:") {
            dirs.push(owner.join(named.trim()));
        }
        file_text = Some(text);
    }
    if let Some(dir) = dirs.first().cloned()
        && let Some(common) = read_git_text(&dir.join("commondir"), budget)?
    {
        dirs.push(dir.join(common.trim()));
    }
    Ok((dirs, file_text))
}

/// Refuses with the stop request, when there is one.
fn stopped(cancel: &CancelToken) -> Result<(), Fail> {
    cancel.check().map_err(Fail::Tool)
}

/// What matters of the project's git repository, as text: the hash of HEAD, the index, packed
/// refs and config, and of every file under `refs/`, in the repository (see [`git_dirs`]). Bytes
/// read count against the same `budget` as the project's files, and a stop request ends the walk.
/// `.git` itself is never copied.
fn git_state(root: &Path, cancel: &CancelToken, budget: &mut Budget) -> Result<String, Fail> {
    let unreadable = |what: &Path, e: std::io::Error| could("project_unreadable", format!("{}: {e}", what.display()));
    let (dirs, file_text) = git_dirs(root, budget)?;
    if dirs.is_empty() && file_text.is_none() {
        return Ok("git: none\n".into());
    }
    let mut out = String::from("git\n");
    if let Some(text) = &file_text {
        out.push_str(&format!(".git file: {}\n", sha256_hex(text.as_bytes())));
    }
    for dir in &dirs {
        let mut files: Vec<PathBuf> = Vec::new();
        for name in ["HEAD", "index", "packed-refs", "config"] {
            budget.entry()?;
            files.push(dir.join(name));
        }
        let mut stack = vec![dir.join("refs")];
        while let Some(folder) = stack.pop() {
            let read = match std::fs::read_dir(&folder) {
                Ok(read) => read,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(unreadable(&folder, e)),
            };
            for item in read {
                stopped(cancel)?;
                let item = item.map_err(|e| unreadable(&folder, e))?;
                // Folders count too: a tree of empty ones is no smaller a cost.
                budget.entry()?;
                match item.file_type() {
                    Ok(t) if t.is_dir() => stack.push(item.path()),
                    Ok(_) => files.push(item.path()),
                    Err(e) => return Err(unreadable(&item.path(), e)),
                }
            }
        }
        files.sort();
        for file in files {
            stopped(cancel)?;
            let state = match std::fs::metadata(&file) {
                Ok(m) if m.is_file() => {
                    budget.bytes(m.len())?;
                    hash_file(&file, m.len()).map_err(|e| unreadable(&file, e))?
                }
                Ok(_) => "-".to_string(),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => "-".to_string(),
                Err(e) => return Err(unreadable(&file, e)),
            };
            out.push_str(&format!("{}\0{state}\n", file.display()));
        }
    }
    Ok(out)
}

/// Copy the listed entries of the project into the new folder `to`: plain folders and files, no
/// links, so nothing in the copy leads back to the live tree.
fn copy_tree(to: &Path, entries: &[Entry], cancel: &CancelToken) -> Result<(), Fail> {
    let fail = |what: &Path, e: std::io::Error| could("copy_failed", format!("{}: {e}", what.display()));
    std::fs::create_dir_all(to).map_err(|e| fail(to, e))?;
    for e in entries {
        stopped(cancel)?;
        let target = to.join(&e.rel);
        if e.is_dir {
            std::fs::create_dir_all(&target).map_err(|x| fail(&target, x))?;
        } else {
            use sha2::{Digest, Sha256};
            use std::io::{Read as _, Write as _};
            let mut source = std::fs::File::open(&e.source).map_err(|x| fail(&e.source, x))?;
            let mut output = std::fs::File::create(&target).map_err(|x| fail(&target, x))?;
            // The bytes written are hashed as they go: the copy must be what the fingerprint recorded.
            let (mut hasher, mut buf, mut copied) = (Sha256::new(), [0u8; 64 * 1024], 0u64);
            let mut reader = (&mut source).take(e.len);
            loop {
                let n = reader.read(&mut buf).map_err(|x| fail(&e.source, x))?;
                let Some(chunk) = buf.get(..n).filter(|c| !c.is_empty()) else { break };
                hasher.update(chunk);
                output.write_all(chunk).map_err(|x| fail(&target, x))?;
                copied += n as u64;
            }
            let mut extra = [0u8; 1];
            if copied != e.len || source.read(&mut extra).map_err(|x| fail(&e.source, x))? != 0 || hex::encode(hasher.finalize()) != e.hash {
                return Err(could("project_changed", format!("{} changed while copying.", e.rel.display())));
            }
            // The recorded permission bits, so a script a test runs runs in the copy too.
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                output.set_permissions(std::fs::Permissions::from_mode(e.mode)).map_err(|x| fail(&target, x))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

    /// A Rust library whose one test guards `add`; the function carries a comment nothing reads.
    /// `extra` goes at the end of the test body.
    fn lib(extra: &str) -> String {
        format!(
            "// a note nothing reads\npub fn add(a: i32, b: i32) -> i32 {{ a + b }}\n\n#[cfg(test)]\nmod tests {{\n    use super::*;\n\n    #[test]\n    fn adds() {{\n        assert_eq!(add(2, 3), 5);\n        std::fs::write(\"scratch.txt\", \"x\").unwrap();\n{extra}    }}\n}}\n"
        )
    }

    fn project(lib_rs: &str) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("src")).unwrap();
        std::fs::write(d.path().join("Cargo.toml"), MANIFEST).unwrap();
        std::fs::write(d.path().join("src/lib.rs"), lib_rs).unwrap();
        d
    }

    fn control(app: &Path, find: &str, replace: &str, secs: Option<u64>) -> Value {
        let p = NegativeControlParams { file: "src/lib.rs".into(), find: find.into(), replace: replace.into(), timeout_secs: secs };
        negative_control_with(app, &p, &CancelToken::default(), Isolation::Direct).unwrap()
    }

    /// The control run directly, which the tool never does: for what happens when a test run does
    /// reach the live tree.
    fn control_direct(app: &Path, find: &str, replace: &str) -> Value {
        let p = NegativeControlParams { file: "src/lib.rs".into(), find: find.into(), replace: replace.into(), timeout_secs: None };
        negative_control_with(app, &p, &CancelToken::default(), Isolation::Direct).unwrap()
    }

    fn verdict(r: &Value) -> (Option<&str>, Option<&str>) {
        (r["verdict"].as_str(), r["reason"].as_str())
    }

    #[test]
    fn baseline_cannot_change_the_mutant_snapshot() {
        let d = project(&lib(
            "        assert_eq!(std::fs::read_to_string(\"marker.txt\").unwrap(), \"good\");\n        std::fs::write(\"marker.txt\", \"poison\").unwrap();\n",
        ));
        std::fs::write(d.path().join("marker.txt"), "good").unwrap();
        let p = NegativeControlParams { file: "marker.txt".into(), find: "good".into(), replace: "bad".into(), timeout_secs: None };
        let result = negative_control_with(d.path(), &p, &CancelToken::default(), Isolation::Direct).unwrap();
        assert_eq!(verdict(&result), (Some("caught"), None), "{result}");
    }

    #[test]
    fn unavailable_sandbox_does_not_scan_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let p = NegativeControlParams { file: "x".into(), find: "a".into(), replace: "b".into(), timeout_secs: None };
        let result = negative_control_with(&dir.path().join("missing"), &p, &CancelToken::default(), Isolation::Unavailable).unwrap();
        assert_eq!(result["reason"], json!("no_sandbox"));
        assert_eq!(result["live_tree_unchanged"], Value::Null);
    }

    #[test]
    fn git_lookup_errors_are_not_treated_as_absence() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        std::fs::write(&file, "x").unwrap();
        assert!(matches!(git_dirs(&file, &mut Budget::new()), Err(Fail::Could("project_unreadable", _))));
    }

    #[test]
    fn nested_project_detects_its_parent_repository() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(".git")).unwrap();
        let nested = dir.path().join("app");
        std::fs::create_dir(&nested).unwrap();
        let Ok((dirs, _)) = git_dirs(&nested, &mut Budget::new()) else { panic!("git lookup failed") };
        assert!(dirs.contains(&dir.path().join(".git")));
    }

    #[test]
    fn growing_file_cannot_exceed_the_snapshot_copy_budget() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        std::fs::write(&file, "a").unwrap();
        let Ok((entries, _)) = tree(dir.path(), &CancelToken::default(), &mut Budget::new()) else { panic!("snapshot failed") };
        std::fs::write(&file, "abc").unwrap();
        let copy = tempfile::tempdir().unwrap();
        assert!(copy_tree(copy.path(), &entries, &CancelToken::default()).is_err());
        assert!(std::fs::metadata(copy.path().join("file")).map_or(true, |m| m.len() <= 1));
    }

    /// Breaking the guarded function is caught, and neither the project nor the test's own
    /// writes reach the live tree.
    #[test]
    fn breaking_a_guarded_function_is_caught_and_the_project_is_untouched() {
        let d = project(&lib(""));
        let r = control(d.path(), "a + b", "a - b", None);
        assert_eq!((r["verdict"].as_str(), r["covered"].as_bool()), (Some("caught"), Some(true)), "{r}");
        assert_eq!(r["live_tree_unchanged"], json!(true));
        assert!(std::fs::read_to_string(d.path().join("src/lib.rs")).unwrap().contains("a + b"));
        assert!(!d.path().join("scratch.txt").exists() && !d.path().join("target").exists(), "everything ran in the copy");
    }

    /// Changing text nothing depends on leaves the tests passing: no teeth, not covered.
    #[test]
    fn changing_dead_text_is_not_caught() {
        let d = project(&lib(""));
        let r = control(d.path(), "a note nothing reads", "another note", None);
        assert_eq!((r["verdict"].as_str(), r["covered"].as_bool()), (Some("not_caught"), Some(false)), "{r}");
    }

    /// A mutation that changed nothing, or aimed outside the project, isn't a verdict.
    #[test]
    fn a_mutation_that_changes_nothing_could_not_run() {
        let d = project(&lib(""));
        let reason = |find: &str, replace: &str| control(d.path(), find, replace, None)["reason"].clone();
        assert_eq!(reason("text that is not there", "x"), json!("mutation_no_effect"));
        assert_eq!(reason("add", "add"), json!("mutation_no_effect"));
        assert_eq!(reason("a", "b"), json!("mutation_no_effect"), "text that appears more than once");
        let outside = NegativeControlParams { file: "../lib.rs".into(), find: "add".into(), replace: "sum".into(), timeout_secs: None };
        let r = negative_control_with(d.path(), &outside, &CancelToken::default(), Isolation::Direct).unwrap();
        assert_eq!(r["reason"], json!("bad_file"));
    }

    /// Tests already failing prove nothing when they fail again, so no verdict is given.
    #[test]
    fn a_failing_baseline_could_not_run() {
        let d = project(&lib("        panic!(\"broken already\");\n"));
        let r = control(d.path(), "a + b", "a - b", None);
        assert_eq!(verdict(&r), (Some("could_not_run"), Some("baseline_failed")), "{r}");
        assert!(r.get("mutated").is_none(), "the mutated run never happened: {r}");
    }

    /// A project whose tests run nothing is never reported as covered.
    #[test]
    fn a_project_with_no_tests_could_not_run() {
        let d = project("pub fn add(a: i32, b: i32) -> i32 { a + b }\n");
        let r = control(d.path(), "a + b", "a - b", None);
        assert_eq!((r["covered"].as_bool(), r["reason"].as_str()), (Some(false), Some("no_tests")), "{r}");
    }

    /// A mutant that doesn't build fails the tests for the wrong reason, so it isn't a catch.
    #[test]
    fn a_mutation_that_breaks_the_build_is_not_a_catch() {
        let d = project(&lib(""));
        let r = control(d.path(), "{ a + b }", "{ a + b", None);
        assert_eq!(verdict(&r), (Some("could_not_run"), Some("mutation_breaks_build")), "{r}");
    }

    /// The code builds but the tests don't compile: the run fails without any test failing, so
    /// it isn't a catch either.
    #[test]
    fn a_mutation_that_breaks_only_the_tests_build_is_not_a_catch() {
        let d = project(&lib(""));
        let r = control(d.path(), "assert_eq!(add(2, 3), 5);", "assert_eq!(add(2, 3), five);", None);
        assert_eq!((verdict(&r), r["covered"].as_bool()), ((Some("could_not_run"), Some("mutation_breaks_build")), Some(false)), "{r}");
    }

    /// A test process that dies without any test failing (a crash, an exit) is a failing exit
    /// and nothing more, so it isn't a catch.
    #[test]
    fn a_crashing_test_process_is_not_a_catch() {
        let d = project(&lib(""));
        let r = control(d.path(), "assert_eq!(add(2, 3), 5);", "std::process::exit(3);", None);
        assert_eq!((verdict(&r), r["covered"].as_bool()), ((Some("could_not_run"), Some("failure_unexplained")), Some(false)), "{r}");
    }

    /// A mutation that removes the only test leaves a passing run of nothing: that is not
    /// evidence the tests don't notice.
    #[test]
    fn a_pass_that_ran_no_test_is_not_a_miss() {
        let d = project(&lib(""));
        let r = control(d.path(), "#[test]", "#[allow(dead_code)]", None);
        assert_eq!((verdict(&r), r["covered"].as_bool()), ((Some("could_not_run"), Some("no_tests")), Some(false)), "{r}");
    }

    /// A run past its limit is stopped and reported, not waited out.
    #[test]
    fn a_run_past_its_limit_could_not_run() {
        let d = project(&lib("        std::thread::sleep(std::time::Duration::from_secs(120));\n"));
        let r = control(d.path(), "a + b", "a - b", Some(1));
        assert_eq!(verdict(&r), (Some("could_not_run"), Some("timed_out")), "{r}");
    }

    /// A test that rewrites a live file with the same size and time is seen by its content, and
    /// the verdict is withdrawn.
    #[test]
    fn a_live_file_rewritten_with_the_same_size_and_time_is_detected() {
        let d = tempfile::tempdir().unwrap();
        let live = d.path().join("data.txt");
        std::fs::write(&live, "AAAA").unwrap();
        let before = std::fs::metadata(&live).unwrap().modified().unwrap();
        let rewrite = format!(
            "        let f = std::fs::OpenOptions::new().write(true).open({live:?}).unwrap();\n        std::io::Write::write_all(&mut &f, b\"BBBB\").unwrap();\n        f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_nanos({}u64)).unwrap();\n",
            before.duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        );
        std::fs::create_dir(d.path().join("src")).unwrap();
        std::fs::write(d.path().join("Cargo.toml"), MANIFEST).unwrap();
        std::fs::write(d.path().join("src/lib.rs"), lib(&rewrite)).unwrap();
        let r = control_direct(d.path(), "a + b", "a - b");
        assert_eq!((verdict(&r), r["covered"].as_bool()), ((Some("could_not_run"), Some("live_tree_changed")), Some(false)), "{r}");
        assert_eq!((r["live_tree_unchanged"].clone(), r["isolation"].clone()), (json!(false), json!("test_direct")));
    }

    /// A project whose one test overwrites the live repository's HEAD by its absolute path.
    fn writing_into_git() -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join(".git")).unwrap();
        let head = d.path().join(".git/HEAD");
        std::fs::write(&head, "ref: refs/heads/main\n").unwrap();
        let write = format!("        std::fs::write({head:?}, \"ref: refs/heads/mine\\n\").unwrap();\n");
        std::fs::create_dir(d.path().join("src")).unwrap();
        std::fs::write(d.path().join("Cargo.toml"), MANIFEST).unwrap();
        std::fs::write(d.path().join("src/lib.rs"), lib(&write)).unwrap();
        (d, head)
    }

    /// A test run that does reach the live repository's HEAD is seen afterwards, though `.git` is
    /// never copied: the fingerprint backs the sandbox up.
    #[test]
    fn a_write_into_the_live_git_repository_is_detected() {
        let (d, _) = writing_into_git();
        let r = control_direct(d.path(), "a + b", "a - b");
        assert_eq!((verdict(&r), r["covered"].as_bool()), ((Some("could_not_run"), Some("live_tree_changed")), Some(false)), "{r}");
        assert_eq!(r["isolation"], json!("test_direct"));
    }

    /// With the host's own isolation the live repository is never written: a sandbox refuses the
    /// write inside the copy, and without one nothing is run at all.
    #[test]
    fn the_hosts_isolation_keeps_the_live_repository_from_being_written() {
        let (d, head) = writing_into_git();
        let p = NegativeControlParams { file: "src/lib.rs".into(), find: "a + b".into(), replace: "a - b".into(), timeout_secs: None };
        let r = negative_control(d.path(), &p, &CancelToken::default()).unwrap();
        assert_eq!(std::fs::read_to_string(&head).unwrap(), "ref: refs/heads/main\n", "{r}");
        if r["reason"] == "no_sandbox" {
            assert_eq!(r["live_tree_unchanged"], Value::Null, "{r}");
        } else {
            assert_eq!(r["live_tree_unchanged"], json!(true), "{r}");
        }
    }

    /// Without a usable sandbox nothing runs against the project: the answer is could_not_run, and
    /// not a single test, build or copy happened.
    #[test]
    fn without_a_sandbox_nothing_is_run() {
        let (d, head) = writing_into_git();
        let p = NegativeControlParams { file: "src/lib.rs".into(), find: "a + b".into(), replace: "a - b".into(), timeout_secs: None };
        let r = negative_control_with(d.path(), &p, &CancelToken::default(), Isolation::Unavailable).unwrap();
        assert_eq!(
            (verdict(&r), r["covered"].as_bool(), r["isolation"].as_str()),
            ((Some("could_not_run"), Some("no_sandbox")), Some(false), Some("none")),
            "{r}"
        );
        assert!(r.get("baseline").is_none() && r.get("copied_entries").is_none(), "{r}");
        assert_eq!(std::fs::read_to_string(&head).unwrap(), "ref: refs/heads/main\n");
    }

    /// The sandbox mounts the host and live project read-only.
    #[test]
    fn the_sandbox_mounts_the_live_project_read_only() {
        let live = std::env::temp_dir();
        let args: Vec<String> = sandbox_args(std::slice::from_ref(&live)).iter().map(|a| a.to_string_lossy().into_owned()).collect();
        let at = |needle: &[&str]| args.windows(needle.len()).position(|w| w == needle);
        let l = live.to_string_lossy().into_owned();
        assert!(matches!((at(&["--ro-bind", "/", "/"]), at(&["--ro-bind", &l, &l])), (Some(a), Some(b)) if a < b), "{args:?}");
        assert!(args.iter().any(|a| a == "--unshare-net"), "the tests get a network of their own: {args:?}");
    }

    /// A change in the live tree is the verdict even when the run itself failed, and the failure is kept apart.
    #[test]
    fn a_live_change_outranks_a_failing_run() {
        let d = tempfile::tempdir().unwrap();
        let live = d.path().join("data.txt");
        std::fs::write(&live, "AAAA").unwrap();
        let rewrite = format!("        std::fs::write({live:?}, \"BBBB\").unwrap();\n        panic!(\"broken already\");\n");
        std::fs::create_dir(d.path().join("src")).unwrap();
        std::fs::write(d.path().join("Cargo.toml"), MANIFEST).unwrap();
        std::fs::write(d.path().join("src/lib.rs"), lib(&rewrite)).unwrap();
        let r = control_direct(d.path(), "a + b", "a - b");
        assert_eq!(verdict(&r), (Some("could_not_run"), Some("live_tree_changed")), "{r}");
        assert_eq!(r["step_failure"]["reason"], json!("baseline_failed"), "{r}");
        assert_eq!(r["live_tree_unchanged"], json!(false));
    }

    /// Both copies are prepared the same way: a test that needs what a build leaves behind passes
    /// in the baseline, and a project that doesn't build at all stops before any test.
    #[test]
    fn the_baseline_is_built_like_the_mutant() {
        if std::env::var_os("CARGO_TARGET_DIR").is_some() {
            return; // a shared target folder is not the copy's own
        }
        let needs_binary = format!("        assert!(Path::new(\"target/debug/fixture{}\").exists());\n", std::env::consts::EXE_SUFFIX);
        let d = project(&lib(&needs_binary).replace("use super::*;", "use super::*;\n    use std::path::Path;"));
        std::fs::write(d.path().join("src/main.rs"), "fn main() {}\n").unwrap();
        let r = control(d.path(), "a + b", "a - b", None);
        assert_eq!(verdict(&r), (Some("caught"), None), "{r}");
        std::fs::write(d.path().join("src/main.rs"), "fn main() {\n").unwrap();
        let r = control(d.path(), "a + b", "a - b", None);
        assert_eq!(verdict(&r), (Some("could_not_run"), Some("baseline_failed")), "{r}");
        assert!(r["why"].as_str().is_some_and(|w| w.contains("doesn't build before any change")), "{r}");
    }

    /// Scratch copies are never made inside the live project or its repository.
    #[test]
    fn a_scratch_folder_inside_the_project_is_refused() {
        let d = project(&lib(""));
        std::fs::create_dir_all(d.path().join(".git")).unwrap();
        for inside in [d.path().to_path_buf(), d.path().join("tmp"), d.path().join(".git")] {
            assert!(matches!(scratch_outside_project(&inside, d.path()), Err(Fail::Could("scratch_inside_project", _))), "{}", inside.display());
        }
        let elsewhere = tempfile::tempdir().unwrap();
        assert!(scratch_outside_project(elsewhere.path(), d.path()).is_ok());
    }

    /// The control itself refuses before any copy, build or test when its scratch folder is inside the project.
    #[test]
    fn the_control_refuses_a_scratch_folder_inside_the_project() {
        let d = project(&lib(""));
        let p = NegativeControlParams { file: "src/lib.rs".into(), find: "a + b".into(), replace: "a - b".into(), timeout_secs: None };
        let inside = d.path().join("tmp");
        let r = negative_control_in(d.path(), &p, &CancelToken::default(), Isolation::Direct, &inside).unwrap();
        assert_eq!((verdict(&r), r["covered"].as_bool()), ((Some("could_not_run"), Some("scratch_inside_project")), Some(false)), "{r}");
        assert!(r.get("baseline").is_none() && r.get("copied_entries").is_none(), "nothing was copied or run: {r}");
        let elsewhere = tempfile::tempdir().unwrap();
        let scratch = elsewhere.path().join("not-made-yet");
        let ok = negative_control_in(d.path(), &p, &CancelToken::default(), Isolation::Direct, &scratch).unwrap();
        assert_eq!(verdict(&ok), (Some("caught"), None), "{ok}");
        assert!(scratch.is_dir(), "the copies were made in the folder that was checked");
    }

    /// Text that overlaps itself is more than one occurrence, though only one disjoint match fits.
    #[test]
    fn overlapping_occurrences_are_not_one() {
        let d = tempfile::tempdir().unwrap();
        let change = |text: &str, find: &str| {
            std::fs::write(d.path().join("f.txt"), text).unwrap();
            let p = NegativeControlParams { file: "f.txt".into(), find: find.into(), replace: "x".into(), timeout_secs: None };
            mutate(d.path(), &p)
        };
        assert!(matches!(change("aaa", "aa"), Err(Fail::Could("mutation_no_effect", _))));
        assert!(matches!(change("aab", "aa"), Ok(1)));
        assert_eq!(std::fs::read_to_string(d.path().join("f.txt")).unwrap(), "xb");
    }

    /// The copy holds the bytes the fingerprint recorded: a file that became other bytes of the same
    /// length in between is refused, not copied.
    #[test]
    fn a_file_swapped_for_other_bytes_of_the_same_size_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        std::fs::write(&file, "aaa").unwrap();
        let Ok((entries, _)) = tree(dir.path(), &CancelToken::default(), &mut Budget::new()) else { panic!("snapshot failed") };
        std::fs::write(&file, "bbb").unwrap();
        let copy = tempfile::tempdir().unwrap();
        assert!(matches!(copy_tree(&copy.path().join("c"), &entries, &CancelToken::default()), Err(Fail::Could("project_changed", _))));
    }

    /// A stop request ends the project walk and the git walk, and a git repository bigger than the
    /// budget is refused, instead of being read to the end.
    #[test]
    fn the_walks_stop_on_request_and_obey_the_size_limit() {
        let (d, _) = writing_into_git();
        let stop = CancelToken::default();
        stop.cancel();
        let cancelled = |r: Result<String, Fail>| matches!(r, Err(Fail::Tool(e)) if e.code == ErrorCode::Cancelled);
        assert!(cancelled(git_state(d.path(), &stop, &mut Budget::new())));
        assert!(matches!(tree(d.path(), &stop, &mut Budget::new()), Err(Fail::Tool(e)) if e.code == ErrorCode::Cancelled));
        let small = git_state(d.path(), &CancelToken::default(), &mut Budget { bytes: 3, entries: MAX_ENTRIES });
        assert!(matches!(small, Err(Fail::Could("project_too_large", _))));
    }

    /// Folders and the repository's small files count against the same budget as the project's
    /// files: a tree of empty ref folders, or a `.git` file or `commondir` bigger than the budget
    /// or the small-file cap, is refused instead of being walked or read.
    #[test]
    fn the_repository_walk_counts_folders_and_bounds_every_file_it_reads() {
        let too_large = |r: Result<String, Fail>| matches!(r, Err(Fail::Could("project_too_large", _)));
        let go = CancelToken::default();
        // Empty folders only, more than the entries left.
        let (d, _) = writing_into_git();
        for i in 0..20 {
            std::fs::create_dir_all(d.path().join(format!(".git/refs/heads/f{i}"))).unwrap();
        }
        assert!(too_large(git_state(d.path(), &go, &mut Budget { bytes: MAX_BYTES, entries: 12 })));
        assert!(git_state(d.path(), &go, &mut Budget::new()).is_ok());
        // A `.git` file far bigger than a pointer to a repository.
        let worktree = tempfile::tempdir().unwrap();
        std::fs::write(worktree.path().join(".git"), format!("gitdir: elsewhere\n{}", "x".repeat(200 * 1024))).unwrap();
        assert!(too_large(git_state(worktree.path(), &go, &mut Budget::new())));
        // The same for `commondir`.
        let (w, _) = writing_into_git();
        std::fs::write(w.path().join(".git/commondir"), "y".repeat(200 * 1024)).unwrap();
        assert!(too_large(git_state(w.path(), &go, &mut Budget::new())));
    }

    /// A `commondir` that is there but can't be read is an error before anything runs, not a
    /// repository to skip: skipped, the common repository would be writable and unfingerprinted.
    #[test]
    fn a_repository_file_that_exists_but_cannot_be_read_could_not_run() {
        let (d, _) = writing_into_git();
        // A folder where the file should be: unreadable as a file on every platform.
        std::fs::create_dir(d.path().join(".git/commondir")).unwrap();
        let r = git_state(d.path(), &CancelToken::default(), &mut Budget::new());
        assert!(matches!(r, Err(Fail::Could("project_unreadable", _))));
        let r = control_direct(d.path(), "a + b", "a - b");
        assert_eq!((verdict(&r), r["covered"].as_bool()), ((Some("could_not_run"), Some("project_unreadable")), Some(false)), "{r}");
        assert!(r.get("baseline").is_none(), "nothing ran: {r}");
        // One that isn't there at all is simply no common repository.
        std::fs::remove_dir(d.path().join(".git/commondir")).unwrap();
        assert!(git_state(d.path(), &CancelToken::default(), &mut Budget::new()).is_ok());
    }

    // These run `make` or make links, which Windows has neither of by default.
    #[cfg(unix)]
    mod unix_only {
        use super::*;

        #[test]
        fn special_entries_count_toward_the_walk_budget() {
            let dir = tempfile::tempdir().unwrap();
            std::fs::create_dir(dir.path().join(".git")).unwrap();
            let _socket = std::os::unix::net::UnixListener::bind(dir.path().join("socket")).unwrap();
            let result = tree(dir.path(), &CancelToken::default(), &mut Budget { bytes: MAX_BYTES, entries: 5 });
            assert!(matches!(result, Err(Fail::Could("project_too_large", _))));
        }

        /// A missing temporary folder under a link into the project would be made in the project.
        #[test]
        fn a_missing_scratch_folder_is_resolved_through_its_existing_parent() {
            let (d, tools) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
            let link = tools.path().join("link");
            std::os::unix::fs::symlink(d.path(), &link).unwrap();
            for inside in [link.join("tmp"), tools.path().join("gone/../link/tmp")] {
                assert!(matches!(scratch_outside_project(&inside, d.path()), Err(Fail::Could("scratch_inside_project", _))), "{inside:?}");
            }
            assert!(scratch_outside_project(&tools.path().join("tmp"), d.path()).is_ok());
        }

        /// Taking away a helper's execute bit during the run is a change of the project.
        #[test]
        fn a_permission_change_in_the_live_tree_is_a_change() {
            use std::os::unix::fs::PermissionsExt as _;
            let d = tempfile::tempdir().unwrap();
            let helper = d.path().join("helper.sh");
            std::fs::write(&helper, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();
            let chmod = format!(
                "        std::fs::set_permissions({helper:?}, <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o644)).unwrap();\n"
            );
            std::fs::create_dir(d.path().join("src")).unwrap();
            std::fs::write(d.path().join("Cargo.toml"), MANIFEST).unwrap();
            std::fs::write(d.path().join("src/lib.rs"), lib(&chmod)).unwrap();
            let r = control_direct(d.path(), "a + b", "a - b");
            assert_eq!(verdict(&r), (Some("could_not_run"), Some("live_tree_changed")), "{r}");
        }

        /// A test's own words are not a build diagnostic.
        #[test]
        fn a_failing_assertion_that_quotes_a_build_error_is_caught() {
            let d = project(&lib("        assert_eq!(add(1, 1), 2, \"\\nerror: could not compile the fixture\");\n"));
            // The first assertion still holds after this change, so the one with the message is what fails.
            let r = control(d.path(), "a + b", "if a == 1 { 0 } else { a + b }", None);
            assert_eq!(verdict(&r), (Some("caught"), None), "{r}");
            assert!(r["mutated"]["output_tail"].as_str().is_some_and(|t| t.contains("could not compile the fixture")), "{r}");
        }

        /// A failing exit with no test shown failing (here a toolchain whose output we can't read) is
        /// never a catch.
        #[test]
        fn an_unreadable_toolchain_is_never_covered() {
            let d = tempfile::tempdir().unwrap();
            std::fs::write(d.path().join("Makefile"), "all:\n\t@true\ntest:\n\t@grep -q 5 lib.txt\n").unwrap();
            std::fs::write(d.path().join("lib.txt"), "5\n").unwrap();
            let p = NegativeControlParams { file: "lib.txt".into(), find: "5".into(), replace: "6".into(), timeout_secs: None };
            let r = negative_control_with(d.path(), &p, &CancelToken::default(), Isolation::Direct).unwrap();
            assert_eq!((verdict(&r), r["covered"].as_bool()), ((Some("could_not_run"), Some("tests_not_recognised")), Some(false)), "{r}");
        }

        /// A link that leads outside the project is refused before anything runs: a test in the
        /// copy could write through it.
        #[test]
        fn a_link_leading_outside_the_project_could_not_run() {
            let (d, outside) = (project(&lib("")), tempfile::tempdir().unwrap());
            std::fs::write(outside.path().join("secret.txt"), "s").unwrap();
            std::os::unix::fs::symlink(outside.path().join("secret.txt"), d.path().join("out.txt")).unwrap();
            let r = control(d.path(), "a + b", "a - b", None);
            assert_eq!((verdict(&r), r["covered"].as_bool()), ((Some("could_not_run"), Some("symlink_outside_project")), Some(false)), "{r}");
            assert!(r.get("baseline").is_none(), "nothing ran: {r}");
        }

        /// Every test and build command goes through the sandbox with the live project read-only:
        /// a stand-in `bwrap` records what it was given and runs the program after `--`.
        #[test]
        fn the_commands_run_through_the_sandbox_with_the_live_project_read_only() {
            use std::os::unix::fs::PermissionsExt as _;
            let (d, tools) = (project(&lib("")), tempfile::tempdir().unwrap());
            let (log, fake) = (tools.path().join("log"), tools.path().join("bwrap"));
            let script = format!("#!/bin/sh\necho \"$@\" >> '{}'\nwhile [ \"$1\" != -- ]; do shift; done\nshift\nexec \"$@\"\n", log.display());
            std::fs::write(&fake, script).unwrap();
            std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
            let live = std::fs::canonicalize(d.path()).unwrap();
            let isolation = Isolation::Sandboxed { bwrap: fake, read_only: vec![live.clone()] };
            let p = NegativeControlParams { file: "src/lib.rs".into(), find: "a + b".into(), replace: "a - b".into(), timeout_secs: None };
            let r = negative_control_with(d.path(), &p, &CancelToken::default(), isolation).unwrap();
            assert_eq!((r["verdict"].as_str(), r["isolation"].as_str()), (Some("caught"), Some("sandboxed")), "{r}");
            let calls = std::fs::read_to_string(&log).unwrap_or_default();
            let read_only = format!("--ro-bind {0} {0}", live.display());
            // Each copy's build and test.
            assert_eq!(calls.lines().filter(|l| l.contains(&read_only)).count(), 4, "{calls}");
            for line in calls.lines() {
                let args: Vec<&str> = line.split_whitespace().collect();
                let value = |flag: &str, name: &str| args.windows(3).find(|w| w[0] == flag && w[1] == name).map(|w| w[2]);
                let copy = args.windows(3).find(|w| w[0] == "--bind" && w[1] == w[2]).map(|w| w[1]).unwrap();
                assert!(args.windows(2).any(|w| w == ["--tmpfs", "/tmp"]), "{line}");
                assert!(args.windows(2).any(|w| w == ["--dev", "/dev"]), "{line}");
                assert_ne!(value("--setenv", "TMPDIR"), Some(copy), "{line}");
                assert!(args.windows(2).any(|w| w == ["--chdir", copy]), "{line}");
                for name in ["TMPDIR", "GOCACHE", "GOPATH", "XDG_CACHE_HOME", "CARGO_TARGET_DIR"] {
                    assert!(value("--setenv", name).is_some_and(|v| Path::new(v).starts_with(copy)), "{name}: {line}");
                }
                assert_eq!(value("--setenv", "CARGO_NET_OFFLINE"), Some("true"));
                assert_eq!(value("--setenv", "GOPROXY"), Some("off"));
                assert_eq!(value("--setenv", "GOSUMDB"), Some("off"));
                assert!(value("--setenv", "CARGO_HOME").is_none());
            }
        }

        /// A `commondir` the user may not read is unreadable, not absent: the one file that names
        /// the common repository can't be skipped.
        #[test]
        fn a_commondir_without_permission_could_not_run() {
            use std::os::unix::fs::PermissionsExt as _;
            let (d, _) = writing_into_git();
            let common = d.path().join(".git/commondir");
            std::fs::write(&common, "..").unwrap();
            std::fs::set_permissions(&common, std::fs::Permissions::from_mode(0o000)).unwrap();
            // As root the permission isn't enforced and the case can't be made.
            let enforced = std::fs::read_to_string(&common).is_err();
            let r = git_state(d.path(), &CancelToken::default(), &mut Budget::new());
            std::fs::set_permissions(&common, std::fs::Permissions::from_mode(0o644)).unwrap();
            if enforced {
                assert!(matches!(r, Err(Fail::Could("project_unreadable", _))));
            }
        }

        /// A script a test runs keeps its execute bits in the copy, without setuid; a read-only file can
        /// still be changed, and stays read-only.
        #[test]
        fn copies_keep_permission_bits_and_a_read_only_file_can_be_changed() {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o7777;
            let dir = tempfile::tempdir().unwrap();
            let (script, fixed) = (dir.path().join("run.sh"), dir.path().join("fixed.txt"));
            std::fs::write(&script, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o4755)).unwrap();
            std::fs::write(&fixed, "old").unwrap();
            std::fs::set_permissions(&fixed, std::fs::Permissions::from_mode(0o444)).unwrap();
            let Ok((entries, _)) = tree(dir.path(), &CancelToken::default(), &mut Budget::new()) else { panic!("snapshot failed") };
            let copy = tempfile::tempdir().unwrap().keep();
            assert!(copy_tree(&copy, &entries, &CancelToken::default()).is_ok());
            assert_eq!((mode(&copy.join("run.sh")), mode(&copy.join("fixed.txt"))), (0o755, 0o444));
            let p = NegativeControlParams { file: "fixed.txt".into(), find: "old".into(), replace: "new".into(), timeout_secs: None };
            assert!(matches!(mutate(&copy, &p), Ok(1)));
            assert_eq!((std::fs::read_to_string(copy.join("fixed.txt")).unwrap().as_str(), mode(&copy.join("fixed.txt"))), ("new", 0o444));
            std::fs::remove_dir_all(&copy).unwrap();
        }

        /// A `.git` link that leads nowhere is an unreadable repository, not none.
        #[test]
        fn a_dangling_git_link_is_unreadable_not_absent() {
            let dir = tempfile::tempdir().unwrap();
            std::os::unix::fs::symlink("nowhere", dir.path().join(".git")).unwrap();
            assert!(matches!(git_dirs(dir.path(), &mut Budget::new()), Err(Fail::Could("project_unreadable", _))));
        }

        /// The second walk failing is not a change: the report says the tree could not be checked.
        #[test]
        fn a_live_tree_that_cannot_be_read_again_is_unverified_not_changed() {
            let d = tempfile::tempdir().unwrap();
            let live = d.path().join("data.txt");
            std::fs::write(&live, "AAAA").unwrap();
            let breaks = format!("        std::fs::remove_file({live:?}).unwrap();\n        std::os::unix::fs::symlink(\"nowhere\", {live:?}).unwrap();\n");
            std::fs::create_dir(d.path().join("src")).unwrap();
            std::fs::write(d.path().join("Cargo.toml"), MANIFEST).unwrap();
            std::fs::write(d.path().join("src/lib.rs"), lib(&breaks)).unwrap();
            let r = control_direct(d.path(), "a + b", "a - b");
            assert_eq!(verdict(&r), (Some("could_not_run"), Some("live_tree_unverified")), "{r}");
            assert_eq!(r["live_tree_unchanged"], Value::Null, "{r}");
            // A run that failed on its own keeps that failure beside the walk's.
            std::fs::remove_file(&live).unwrap();
            std::fs::write(&live, "AAAA").unwrap();
            std::fs::write(d.path().join("src/lib.rs"), lib(&format!("{breaks}        panic!();\n"))).unwrap();
            let r = control_direct(d.path(), "a + b", "a - b");
            assert_eq!(verdict(&r), (Some("could_not_run"), Some("live_tree_unverified")), "{r}");
            assert_eq!(r["step_failure"]["reason"], json!("baseline_failed"), "{r}");
        }

        /// With a real bubblewrap: the host is read-only (so is a repository the project moves to
        /// after the probe), /run is hidden, the copy is writable, and the run has no network. Not run where bubblewrap can't be used.
        #[test]
        fn a_real_sandbox_refuses_writes_outside_the_copy_and_has_no_network() {
            let here = std::env::current_dir().unwrap();
            let (live, late, copy) = (tempfile::tempdir_in(&here).unwrap(), tempfile::tempdir_in(&here).unwrap(), tempfile::tempdir_in(&here).unwrap());
            std::fs::create_dir(live.path().join(".git")).unwrap();
            std::fs::write(live.path().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
            let isolation = Isolation::detect(live.path());
            // Only now does the project move to another repository, which detection never saw.
            std::fs::create_dir(late.path().join("repo")).unwrap();
            std::fs::write(late.path().join("repo/HEAD"), "ref: refs/heads/late\n").unwrap();
            let old_git = live.path().join("old-git");
            std::fs::rename(live.path().join(".git"), &old_git).unwrap();
            std::fs::write(live.path().join(".git"), format!("gitdir: {}\n", late.path().join("repo").display())).unwrap();
            if !matches!(isolation, Isolation::Sandboxed { .. }) {
                eprintln!("skipped: no usable bubblewrap on this host");
                return;
            }
            let script = "w() { if ( : > \"$2\" ) 2>/dev/null; then echo allowed > \"$1\"; else echo refused > \"$1\"; fi; }\n\
                w late \"$1/repo/HEAD\"; w head \"$2\"; w live \"$3/new\"; w mine new\n\
                ls -A /run | wc -l > run\n\
                echo $(( $(wc -l < /proc/self/net/dev) - 2 )) > net\n";
            let command: Vec<String> =
                ["sh", "-c", script, "sh", &late.path().display().to_string(), &old_git.join("HEAD").display().to_string(), &live.path().display().to_string()]
                    .map(String::from)
                    .to_vec();
            let tool = toolchains::catalogue().iter().find(|t| t.name == "Rust").expect("the table has Rust").clone();
            let step = run_step(copy.path(), &tool, &command, Duration::from_secs(30), &CancelToken::default(), &isolation);
            assert!(step.is_ok_and(|s| s.passed));
            let read = |name: &str| std::fs::read_to_string(copy.path().join(name)).unwrap_or_default().trim().to_string();
            assert_eq!(
                (read("late"), read("head"), read("live"), read("mine"), read("net"), read("run")),
                ("refused".into(), "refused".into(), "refused".into(), "allowed".into(), "1".into(), "0".into())
            );
            assert_eq!(std::fs::read_to_string(old_git.join("HEAD")).unwrap(), "ref: refs/heads/main\n");
            assert_eq!(std::fs::read_to_string(late.path().join("repo/HEAD")).unwrap(), "ref: refs/heads/late\n");
        }

        /// A link to a file inside the project is copied as that file, so the copy has no link.
        #[test]
        fn a_link_inside_the_project_is_copied_as_a_file() {
            let check = "        assert!(!std::fs::symlink_metadata(\"alias.txt\").unwrap().is_symlink());\n        assert_eq!(std::fs::read_to_string(\"alias.txt\").unwrap(), \"data\");\n";
            let d = project(&lib(check));
            std::fs::write(d.path().join("data.txt"), "data").unwrap();
            std::os::unix::fs::symlink("data.txt", d.path().join("alias.txt")).unwrap();
            let r = control(d.path(), "a + b", "a - b", None);
            assert_eq!(r["verdict"], json!("caught"), "{r}");
        }
    }
}
