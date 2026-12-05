//! Building a project with its own tools (cargo, npm, or the game engine's), for [`BuildCheck`].
//! A plain static site has no build, and passes as it is. A person's own project builds and tests
//! itself the way its toolchain says.

use super::*;
use std::ffi::OsStr;

/// Run a step of a project's build in `app`, with `env` set for it on top of ours: whether it
/// succeeded, and what it printed.
fn run_in(app: &Path, prog: &Path, args: &[String], minutes: u64, stop: &CheckStop, env: &[(&str, &OsStr)]) -> Result<(bool, String), ToolError> {
    // A round with a time limit (the builder's own checks) cuts a step that would run past it,
    // instead of waiting out the step's own, much longer, deadline.
    let limit = Duration::from_secs(minutes * 60);
    let timeout = stop.time_left().map_or(limit, |left| limit.min(left));
    // Nothing starts once it's time to stop: a step starting past the limit could exit before its
    // zero deadline is seen and count as passed.
    stop.check()?;
    let s = stop.clone();
    env.iter()
        .fold(craft_anything_platform::Process::new(prog), |p, (k, v)| p.env(k, v))
        .args(args)
        .cwd(app)
        .timeout(timeout)
        // Engines go quiet for long stretches (shader compiles, cooking, a cold cargo build).
        .idle_timeout(Duration::from_secs(60 * 60))
        .stdout_cap(8 << 20)
        // A pause stops the program now; the round's limit reaches it as the clamped deadline
        // above, which says the step took longer than allowed.
        .cancel_when(move || s.paused())
        .run()
        .map(|o| {
            let (stdout, stderr) = if o.success { (o.stdout_text(), o.stderr_text()) } else { (o.stdout_end_text(), o.stderr_end_text()) };
            (o.success, format!("{stdout}{stderr}"))
        })
}

/// Whether a check error is definitely a missing or non-executable local tool (not a transient
/// error such as a dropped browser connection that still deserves an immediate retry) (#2178).
pub(super) fn is_unavailable_tool_error(err: &ToolError) -> bool {
    err.code == ErrorCode::NoPermission
        || matches!(
            err.details.as_ref().and_then(|d| d.get("reason")).and_then(serde_json::Value::as_str),
            Some("not_found" | "path_missing" | "interpreter_missing" | "found_but_not_started")
        )
}

/// Map a failed check command launch: cancellation passes straight through, unavailable tools
/// surface as check errors so the build is not blamed or sent into refinement turns (#2178), a
/// timeout does too (it is a check that could not finish), and other failures remain a failed
/// check result.
fn step_error(what: &str, err: ToolError) -> Result<(bool, String), ToolError> {
    if err.code == ErrorCode::Cancelled {
        return Err(err);
    }
    let message = format!("Couldn't run the {what}: {}", err.message);
    // A step that ran past its time limit says nothing about the build either: the check couldn't
    // finish, so it is an error the round records as not run, never a failed build or test.
    if is_unavailable_tool_error(&err) || err.code == ErrorCode::TimedOut {
        let mut out = ToolError::new(err.code, message);
        if let Some(fix) = err.remediation {
            out = out.with_remediation(fix);
        }
        if let Some(details) = err.details {
            out = out.with_details(details);
        }
        Err(out)
    } else {
        Ok((false, message))
    }
}

/// Run one of a toolchain's commands in `app`.
fn run_tool(
    app: &Path,
    tool: &stacks::Toolchain,
    command: &[String],
    minutes: u64,
    stop: &CheckStop,
    env: &[(&str, &OsStr)],
) -> Result<(bool, String), ToolError> {
    let Some((program, args)) = tool.command(app, command) else {
        return Err(ToolError::invalid(format!("{} has no such command.", tool.name)));
    };
    run_in(app, &program, &args, minutes, stop, env)
}

/// What a Unity without a licence prints, and what to tell the person.
const UNITY_NO_LICENCE: &str = "No valid Unity Editor license";
const UNITY_LICENCE_FIX: &str = "Unity needs its free licence first: open Unity Hub, sign in and accept the Personal licence, then try again.";

/// A person's own project: its engine's build, else its toolchain's, else a static site. One we
/// know no way to build isn't a failure, and the note says nothing ran.
pub(super) fn own_build_check(
    app: &Path,
    place: &str,
    stack: &str,
    toolchain: Option<&str>,
    editor: Option<&Path>,
    stop: &CheckStop,
    env: &[(&str, &OsStr)],
) -> Result<(bool, String), ToolError> {
    let engine = engine_for(stack, app);
    if let (Some(game::Builder::Unity), Some(ed)) = (engine, editor) {
        return own_unity_check(app, ed, stop, env);
    }
    match stacks::toolchain_for(stack, toolchain, app).filter(|_| engine.is_none()) {
        Some(tool) => own_build(app, tool, stop, env),
        None if engine.is_some() || static_site(app) => build_check(app, place, stack, toolchain, editor, stop, env),
        None => Ok((true, "Nothing was built: Craft Anything doesn't know how to build this kind of project.".into())),
    }
}

/// How a Unity project we didn't make is opened: in batch mode, which compiles its scripts. There's
/// no `CraftBuild.Build` to call, as there is in one we made ([`build_check`]).
fn own_unity_args(app: &Path) -> Vec<String> {
    let app = craft_anything_engine::workspace::absolute(app);
    ["-batchmode", "-quit", "-nographics", "-projectPath", &app.display().to_string(), "-logFile", "-"].map(String::from).to_vec()
}

fn own_unity_check(app: &Path, editor: &Path, stop: &CheckStop, env: &[(&str, &OsStr)]) -> Result<(bool, String), ToolError> {
    match run_in(app, editor, &own_unity_args(app), 4 * 60, stop, env) {
        Ok((_, out)) if out.contains(UNITY_NO_LICENCE) => Ok((false, UNITY_LICENCE_FIX.into())),
        Ok((true, _)) => Ok((true, "The Unity project opened and its scripts compiled.".into())),
        Ok((false, out)) => Ok((false, format!("Build failed: {}", error_lines(&out)))),
        Err(e) => step_error("build", e),
    }
}

fn own_build(app: &Path, tool: &stacks::Toolchain, stop: &CheckStop, env: &[(&str, &OsStr)]) -> Result<(bool, String), ToolError> {
    match run_tool(app, tool, &tool.build, 2 * 60, stop, env) {
        Ok((true, _)) => Ok((true, format!("`{}` passed.", tool.build.join(" ")))),
        Ok((false, out)) => Ok((false, format!("Build failed (`{}`): {}", tool.build.join(" "), error_lines(&out)))),
        Err(e) => step_error(&format!("build (`{}`)", tool.build.join(" ")), e),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OwnTestsOutcome {
    Passed,
    Failed,
    /// There is positive evidence that no suite exists (a static site; the toolchain's own marker,
    /// such as a package.json with no test script, says none is declared).
    NotApplicable,
    /// No tests ran and nothing proves none exist: the runner is unknown, or it ran (even with
    /// exit 0) and said it found no tests. Unverified, never a pass.
    NoneFound,
}

/// Run a person's own tests, distinguishing an intentional skip from a pass or failure.
pub(super) fn own_tests_check(
    app: &Path,
    tool: Option<&stacks::Toolchain>,
    stop: &CheckStop,
    env: &[(&str, &OsStr)],
) -> Result<(OwnTestsOutcome, String), ToolError> {
    let Some(tool) = tool else {
        // An unknown toolchain proves nothing about whether tests exist; only a static site does.
        return Ok(if static_site(app) && !has_test_evidence(app) {
            (OwnTestsOutcome::NotApplicable, "No tests ran: a static site with no test script or test files has no test suite.".into())
        } else {
            (
                OwnTestsOutcome::NoneFound,
                "No tests ran: Craft Anything doesn't know how to test this kind of project, so it can't tell whether it has any.".into(),
            )
        });
    };
    let says_none = |text: &str| tool.no_tests.iter().find(|n| text.contains(n.as_str())).cloned();
    if let Some(name) = &tool.test_script {
        // shortcut: `workspaces=true` in .npmrc can give a root with no script tests; they aren't
        // run, and the note says so. Read .npmrc if that turns up.
        let script = craft_anything_engine::outputs::npm_script(app, name).unwrap_or_default();
        if script.is_empty() || tool.no_tests.iter().any(|n| n == script.trim()) {
            // No script is no suite only when there are no test files either: files with no runner
            // configured are tests that nothing runs, which is unverified.
            if has_test_evidence(app) {
                return Ok((OwnTestsOutcome::NoneFound, format!("No tests ran: package.json has no `{name}` script to run, but the project has test files.")));
            }
            return Ok((OwnTestsOutcome::NotApplicable, format!("No tests ran: package.json has no `{name}` script to run.")));
        }
    }
    match run_tool(app, tool, &tool.test, 30, stop, env) {
        // A runner that exits 0 can still have run nothing: its own no-tests message says so.
        Ok((true, out)) => match says_none(&out).filter(|_| tool.test_script.is_none()) {
            Some(why) => Ok((OwnTestsOutcome::NoneFound, format!("No tests ran: {}.", why.trim_end_matches('.')))),
            // The toolchain's own count of executed tests, over the whole run: zero is none ran.
            // Cargo prints no count for a target with a harness of its own, so zero proves nothing there.
            None if tool.tests_executed(&out) == Some(0) && tool.name == "Rust" && has_own_harness(app) => Ok((
                OwnTestsOutcome::NoneFound,
                format!(
                    "Tests not confirmed: `{}` exited 0 and its summaries count none, but a target with `harness = false` runs tests that can't be counted.",
                    tool.test.join(" ")
                ),
            )),
            None if tool.tests_executed(&out) == Some(0) => {
                Ok((OwnTestsOutcome::NoneFound, format!("No tests ran: `{}` exited 0 but executed no tests.", tool.test.join(" "))))
            }
            None => Ok((OwnTestsOutcome::Passed, format!("`{}` passed.", tool.test.join(" ")))),
        },
        Ok((false, out)) => match says_none(&out).filter(|_| tool.test_script.is_none()) {
            Some(why) => Ok((OwnTestsOutcome::NoneFound, format!("No tests ran: {}.", why.trim_end_matches('.')))),
            None => Ok((OwnTestsOutcome::Failed, format!("The project's tests failed:\n{}", last_lines(&out, 20)))),
        },
        Err(e) => step_error("tests", e).map(|(_, note)| (OwnTestsOutcome::Failed, note)),
    }
}

/// Whether a Cargo manifest in `app` declares a target with `harness = false`. The look is bounded
/// and does not follow links; a manifest it does not reach leaves the plain zero-test note.
fn has_own_harness(app: &Path) -> bool {
    let off = |t: &toml::Value| t.get("harness").and_then(toml::Value::as_bool) == Some(false);
    let mut stack = vec![(app.to_path_buf(), 0u8)];
    let mut seen = 0usize;
    while let Some((dir, depth)) = stack.pop() {
        let manifest = craft_anything_platform::fs::read_file_capped(&dir.join("Cargo.toml"), 1 << 20).ok().and_then(|bytes| String::from_utf8(bytes).ok());
        if let Some(table) = manifest.and_then(|text| text.parse::<toml::Table>().ok()) {
            let lib = table.get("lib").is_some_and(off);
            if lib || ["test", "bin"].iter().any(|k| table.get(*k).and_then(toml::Value::as_array).is_some_and(|a| a.iter().any(off))) {
                return true;
            }
        }
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            seen += 1;
            if seen > TEST_SCAN_ENTRIES {
                return false;
            }
            let name = entry.file_name();
            if depth < TEST_SCAN_DEPTH && entry.file_type().is_ok_and(|t| t.is_dir()) && !matches!(name.to_str(), Some("target" | ".git" | "node_modules")) {
                stack.push((entry.path(), depth + 1));
            }
        }
    }
    false
}

/// The last `n` lines with something on them: where a test run sums up what failed.
fn last_lines(out: &str, n: usize) -> String {
    let mut lines: Vec<&str> = out.lines().rev().filter(|l| !l.trim().is_empty()).take(n).collect();
    lines.reverse();
    lines.join("\n")
}

/// For non-website builds: run the project's build (its engine's own, for Unity, Unreal and
/// Godot) and report whether it succeeded, with a note (the first error lines when it didn't).
/// `place` says where `app` is, for messages (`Workspace::app_place`); `toolchain` is the one a move
/// to `stack` was confirmed with (`Manifest::toolchain`).
pub(super) fn build_check(
    app: &Path,
    place: &str,
    stack: &str,
    toolchain: Option<&str>,
    editor: Option<&Path>,
    stop: &CheckStop,
    env: &[(&str, &OsStr)],
) -> Result<(bool, String), ToolError> {
    let run = |prog: &Path, args: &[String], minutes: u64| run_in(app, prog, args, minutes, stop, env);
    let app_abs = craft_anything_engine::workspace::absolute(app);
    let app_s = app_abs.display().to_string();
    let built = || packaged_program(&app_abs.join("Build")).is_some();
    let builds_with = |name: &str| stacks::toolchain_for(stack, toolchain, app).is_none_or(|t| t.name == name);
    let result: Result<(bool, String), ToolError> = match (engine_for(stack, app), editor) {
        (Some(game::Builder::Unity), Some(ed)) => {
            if !app.join("Assets").is_dir() {
                return Ok((false, missing(app, place, format!("No Unity project found in {place} yet."))));
            }
            let args = ["-batchmode", "-quit", "-nographics", "-projectPath", &app_s, "-executeMethod", "CraftBuild.Build", "-logFile", "-"].map(String::from);
            run(ed, &args, 4 * 60).map(|(ok, out)| if out.contains(UNITY_NO_LICENCE) { (false, UNITY_LICENCE_FIX.into()) } else { (ok && built(), out) })
        }
        (Some(game::Builder::Unreal), Some(ed)) => {
            let Some(uproject) = uproject(app) else {
                return Ok((false, missing(app, place, format!("No Unreal project (.uproject) found in {place} yet."))));
            };
            // The editor is <engine>/Engine/Binaries/<platform>/UnrealEditor; its packager is beside it.
            let Some(root) = ed.ancestors().nth(4) else {
                return Err(ToolError::new(ErrorCode::EngineMissing, "Couldn't find Unreal's build tools.")
                    .with_remediation("Check the Unreal Engine path in Settings → Engines, then try again.")
                    .with_details(serde_json::json!({"reason": "path_missing"})));
            };
            let uat = root.join("Engine/Build/BatchFiles").join(if cfg!(windows) { "RunUAT.bat" } else { "RunUAT.sh" });
            let platform = if cfg!(windows) {
                "Win64"
            } else if cfg!(target_os = "macos") {
                "Mac"
            } else {
                "Linux"
            };
            let args = vec![
                "BuildCookRun".to_string(),
                format!("-project={}", uproject.display()),
                format!("-platform={platform}"),
                "-clientconfig=Development".into(),
                "-build".into(),
                "-cook".into(),
                "-stage".into(),
                "-pak".into(),
                "-archive".into(),
                format!("-archivedirectory={}", app_abs.join("Build").display()),
                "-unattended".into(),
                "-utf8output".into(),
                "-nop4".into(),
            ];
            // A first Unreal build compiles and cooks for a long while. Run RunUAT.bat directly:
            // std quotes .bat launches itself, whereas `cmd /C "<path with spaces>" "<arg>"` strips the quotes.
            run(&uat, &args, 8 * 60).map(|(ok, out)| (ok && built(), out))
        }
        (Some(game::Builder::Godot), Some(ed)) => {
            if !app.join("project.godot").is_file() {
                return Ok((false, missing(app, place, format!("No Godot project (project.godot) found in {place} yet."))));
            }
            let import = ["--headless", "--path", &app_s, "--import"].map(String::from);
            let play = ["--headless", "--path", &app_s, "--quit-after", "120"].map(String::from);
            // Godot exits cleanly even when scripts fail, so its error lines decide.
            run(ed, &import, 60).and_then(|(_, a)| run(ed, &play, 10).map(|(ok, b)| (ok, a + &b))).map(|(ok, out)| {
                let bad = out.lines().any(|l| l.contains("SCRIPT ERROR") || l.contains("Parse Error") || l.trim_start().starts_with("ERROR:"));
                (ok && !bad, out)
            })
        }
        _ if app.join("Cargo.toml").is_file() && builds_with("Rust") => run(Path::new("cargo"), &["build".into(), "--quiet".into()], 2 * 60),
        _ if app.join("package.json").is_file() && builds_with("Node.js") => {
            run(Path::new(if cfg!(windows) { "npm.cmd" } else { "npm" }), &["run".into(), "build".into()], 2 * 60)
        }
        (None, _) => {
            return stacks::toolchain_for(stack, toolchain, app).map_or_else(
                || {
                    if static_site(app) {
                        Ok((true, "Nothing to build: a static site.".into()))
                    } else {
                        Ok((false, missing(app, place, format!("No project to build found in {place} yet."))))
                    }
                },
                |tool| own_build(app, tool, stop, env),
            );
        }
        _ => return Ok((false, missing(app, place, format!("No project to build found in {place} yet.")))),
    };
    match result {
        Ok((true, _)) => Ok((true, "Build succeeded.".into())),
        Ok((false, out)) => Ok((false, format!("Build failed: {}", error_lines(&out)))),
        Err(e) => step_error("build", e),
    }
}

/// How deep and how wide `has_test_evidence` looks before it gives up and assumes tests may exist.
const TEST_SCAN_DEPTH: u8 = 8;
const TEST_SCAN_ENTRIES: usize = 50_000;

/// Signs that a project has tests, whatever its kind: a package.json `test` script that isn't a
/// placeholder, a folder named `test`, `tests`, `__tests__` or `spec`, or a file named like a test
/// (`*.test.*`, `*.spec.*`, `test_*`, `*_test.*`). Skips dependencies. Returns `false` only when
/// the scan looked everywhere and found none: a folder it could not read, or a tree deeper or
/// larger than its limits, leaves that unsettled and counts as evidence, never as proof of none.
fn has_test_evidence(app: &Path) -> bool {
    let placeholder = stacks::toolchain_in(app).map(|t| t.no_tests.clone()).unwrap_or_default();
    if craft_anything_engine::outputs::npm_script(app, "test").is_some_and(|s| !s.trim().is_empty() && !placeholder.iter().any(|p| p == s.trim())) {
        return true;
    }
    scan_for_test_files(app, TEST_SCAN_DEPTH, TEST_SCAN_ENTRIES)
}

/// The file scan behind `has_test_evidence`, with its limits as arguments. A link to a folder is
/// followed (each real folder once, so a link back up the tree ends the walk instead of looping);
/// a link that cannot be followed is unsettled like any other thing that cannot be read.
fn scan_for_test_files(app: &Path, max_depth: u8, max_entries: usize) -> bool {
    let Ok(root) = std::fs::canonicalize(app) else { return true };
    let mut visited = std::collections::BTreeSet::from([root]);
    let mut stack = vec![(app.to_path_buf(), 0u8)];
    let mut seen = 0usize;
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { return true };
        for entry in entries {
            seen += 1;
            if seen > max_entries {
                return true;
            }
            let Ok(entry) = entry else { return true };
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let Ok(file_type) = entry.file_type() else { return true };
            let is_dir = if file_type.is_symlink() {
                match std::fs::metadata(entry.path()) {
                    Ok(target) => target.is_dir(),
                    Err(_) => return true,
                }
            } else {
                file_type.is_dir()
            };
            if is_dir {
                if matches!(name.as_str(), "test" | "tests" | "__tests__" | "spec") {
                    return true;
                }
                if !matches!(name.as_str(), "node_modules" | ".git" | "target" | "dist" | "build" | ".venv" | "venv") {
                    if depth >= max_depth {
                        return true;
                    }
                    let Ok(real) = std::fs::canonicalize(entry.path()) else { return true };
                    if visited.insert(real) {
                        stack.push((entry.path(), depth + 1));
                    }
                }
            } else if name.contains(".test.")
                || name.contains(".spec.")
                || name.starts_with("test_")
                || name.split('.').next().is_some_and(|stem| stem.ends_with("_test"))
            {
                return true;
            }
        }
    }
    false
}

/// The engine whose own build runs: the stack's, unless app/ holds another kind of project
/// rather than the engine's. What was built decides, since the person may have asked for
/// something other than the engine picked at the start.
fn engine_for(stack: &str, app: &Path) -> Option<game::Builder> {
    if static_site(app) {
        return None;
    }
    let own_project = stacks::toolchain_in(app).is_some();
    game::Builder::from_stack(stack).filter(|b| !own_project || engine_project(*b, app))
}

/// Whether `app` is a static site with nothing to build: a page with something in it, as the
/// preview finds it, and no game engine's project beside it. A site's `assets/` folder is no sign
/// of Unity (file names ignore case on Windows and macOS), so Unity needs its settings folder too.
fn static_site(app: &Path) -> bool {
    let engine = app.join("project.godot").is_file() || uproject(app).is_some() || (app.join("Assets").is_dir() && app.join("ProjectSettings").is_dir());
    let page = |site: PathBuf| std::fs::read(site.join("index.html")).is_ok_and(|html| html.iter().any(|b| !b.is_ascii_whitespace()));
    !engine && site_dir(app).is_some_and(page)
}

/// A missing-project note, saying where a project is when one was made a folder down (`cargo new
/// app` run inside app/ makes app/app/), so the builder can move it instead of starting again.
/// Only app/, which is the build's own, is told the files belong in it: a person's own project
/// folder, edited in place, may hold projects of its own below it.
fn missing(app: &Path, place: &str, none: String) -> String {
    let Some((dir, manifest)) = nested_project(app) else { return none };
    if place.ends_with('/') {
        format!("{none} There's a {manifest} one folder down, in {place}{dir}/, but the build runs in {place} itself: its files belong there.")
    } else {
        format!("{none} There's a {manifest} one folder down, in {dir}/ in {place}; the build runs in {place} itself.")
    }
}

/// The first folder directly inside `app` (by name, of the first 256 entries) that holds a cargo or
/// npm project, and that project's manifest.
fn nested_project(app: &Path) -> Option<(String, &'static str)> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(app).ok()?.flatten().take(256).map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    dirs.iter().find_map(|d| {
        let manifest = ["Cargo.toml", "package.json"].into_iter().find(|m| d.join(m).is_file())?;
        Some((d.file_name()?.to_string_lossy().into_owned(), manifest))
    })
}

/// The Unreal project file in `app`, if there is one.
fn uproject(app: &Path) -> Option<PathBuf> {
    let project = std::fs::read_dir(app).into_iter().flatten().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "uproject"))?;
    Some(craft_anything_engine::workspace::absolute(&project))
}

/// Whether `app` holds a project of the engine `b` builds with (Rust's is an ordinary cargo one).
fn engine_project(b: game::Builder, app: &Path) -> bool {
    match b {
        game::Builder::Unity => app.join("Assets").is_dir(),
        game::Builder::Unreal => uproject(app).is_some(),
        game::Builder::Godot => app.join("project.godot").is_file(),
        game::Builder::Rust => false,
    }
}

/// The lines that explain a failed build: error lines first, else the last lines.
pub(super) fn error_lines(out: &str) -> String {
    let lines: Vec<&str> = out.lines().filter(|l| !l.trim().is_empty()).collect();
    let errors: Vec<&str> = lines.iter().copied().filter(|l| l.to_ascii_lowercase().contains("error") || l.contains("licen")).take(12).collect();
    if errors.is_empty() { lines[lines.len().saturating_sub(12)..].join("\n") } else { errors.join("\n") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(root: &Path, rel: &str) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
    }

    #[test]
    fn a_fully_scanned_project_without_tests_has_none() {
        let dir = tempfile::tempdir().unwrap();
        touch(dir.path(), "src/a/b/c/d/e/main.js");
        assert!(!has_test_evidence(dir.path()), "a tree deeper than the old three levels is still scanned whole");
    }

    #[test]
    fn a_scan_cut_short_is_not_proof_of_no_tests() {
        let dir = tempfile::tempdir().unwrap();
        touch(dir.path(), "a/b/c/main.js");
        assert!(!scan_for_test_files(dir.path(), 3, 100), "within its limits the scan settles that there are none");
        assert!(scan_for_test_files(dir.path(), 1, 100), "folders left unopened leave it unsettled");
        touch(dir.path(), "x.js");
        touch(dir.path(), "y.js");
        assert!(scan_for_test_files(dir.path(), 8, 2), "more entries than the budget leaves it unsettled");
    }

    /// Tests behind a link to a folder are tests; a link back up the tree is not a loop; a link that
    /// leads nowhere is unsettled.
    #[cfg(unix)]
    #[test]
    fn links_to_folders_are_followed_once_and_dangling_ones_are_unsettled() {
        use std::os::unix::fs::symlink;
        let outside = tempfile::tempdir().unwrap();
        touch(outside.path(), "page.test.js");
        let app = tempfile::tempdir().unwrap();
        touch(app.path(), "src/main.js");
        symlink(outside.path(), app.path().join("src/shared")).unwrap();
        assert!(has_test_evidence(app.path()), "tests under a linked folder are evidence");
        let looped = tempfile::tempdir().unwrap();
        touch(looped.path(), "src/main.js");
        symlink(looped.path(), looped.path().join("src/back")).unwrap();
        assert!(!has_test_evidence(looped.path()), "a link back up the tree is scanned once, and the rest is settled");
        let dangling = tempfile::tempdir().unwrap();
        symlink("nowhere", dangling.path().join("link")).unwrap();
        assert!(has_test_evidence(dangling.path()), "a link that cannot be followed is unsettled");
    }

    /// A folder that exists but may not be read is unsettled too, not empty.
    #[cfg(unix)]
    #[test]
    fn a_folder_without_read_permission_does_not_rule_out_tests() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        touch(dir.path(), "src/locked/inner.js");
        let locked = dir.path().join("src/locked");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        // As root the permission isn't enforced and the case can't be made.
        let enforced = std::fs::read_dir(&locked).is_err();
        let found = has_test_evidence(dir.path());
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!enforced || found, "an unreadable folder is not proof of no tests");
    }

    #[test]
    fn unreadable_project_does_not_rule_out_tests() {
        let dir = tempfile::tempdir().unwrap();
        assert!(has_test_evidence(&dir.path().join("missing")));
    }

    /// A stand-in toolchain whose build and tests are this shell line.
    #[cfg(unix)]
    fn stand_in(line: &str, no_tests: &[&str]) -> stacks::Toolchain {
        let command = ["sh", "-c", line].map(String::from).to_vec();
        stacks::Toolchain { build: command.clone(), test: command, no_tests: no_tests.iter().map(|s| s.to_string()).collect(), ..Default::default() }
    }

    /// Exercise the actual Go catalogue commands through the existing-project check path. Go's
    /// build cache and module folder go to the test's temp folder, not the real home.
    #[test]
    #[ignore = "requires Go on PATH; runs an owned project without dependencies"]
    fn real_go_project_build_and_tests() {
        let temp = tempfile::tempdir().unwrap();
        let (app, cache, gopath) = (temp.path().join("app"), temp.path().join("gocache"), temp.path().join("gopath"));
        std::fs::create_dir(&app).unwrap();
        let app = app.as_path();
        let env = [("GOCACHE", cache.as_os_str()), ("GOPATH", gopath.as_os_str())];
        let stop = CheckStop::default();
        std::fs::write(app.join("go.mod"), "module example.invalid/probe\n\ngo 1.18\n").unwrap();
        std::fs::write(app.join("main.go"), "package main\nfunc answer() int { return 42 }\nfunc main() {}\n").unwrap();
        let tests = app.join("main_test.go");
        let passing_test = r#"package main
import "testing"
func TestAnswer(t *testing.T) {
    if answer() != 42 {
        t.Fatal("unexpected answer")
    }
}
"#;
        std::fs::write(&tests, passing_test).unwrap();
        let tool = stacks::toolchain_in(app).expect("go.mod identifies the Go toolchain");
        assert_eq!(tool.name, "Go");

        let build = || own_build_check(app, "the project folder", stacks::BUILDERS_CHOICE, None, None, &stop, &env).unwrap();
        let test = || own_tests_check(app, Some(tool), &stop, &env).unwrap();
        assert_eq!(build(), (true, "`go build ./...` passed.".into()));
        assert_eq!(test(), (OwnTestsOutcome::Passed, "`go test -v ./...` passed.".into()));
        assert!(cache.join("README").is_file(), "Go's build cache is the test's own");

        std::fs::write(&tests, passing_test.replace("!= 42", "!= 43")).unwrap();
        assert!(build().0, "a test assertion must not fail the build");
        let (outcome, note) = test();
        assert!(outcome == OwnTestsOutcome::Failed && note.contains("unexpected answer"), "{note}");

        std::fs::write(app.join("main.go"), "package main\nfunc main(\n").unwrap();
        let (passed, note) = build();
        assert!(!passed && note.starts_with("Build failed (`go build ./...`):"), "{note}");
    }

    #[cfg(unix)]
    #[test]
    fn a_persons_own_tests_decide_and_no_tests_is_no_failure() {
        let (d, stop) = (tempfile::tempdir().unwrap(), CheckStop::default());
        let tests = |tool: &stacks::Toolchain| own_tests_check(d.path(), Some(tool), &stop, &[]);
        assert_eq!(tests(&stand_in("exit 0", &[])).unwrap().0, OwnTestsOutcome::Passed);
        let (outcome, note) = tests(&stand_in("echo 'adds: 4 is not 5'; echo; echo '1 failed'; exit 1", &[])).unwrap();
        assert!(outcome == OwnTestsOutcome::Failed && note.ends_with("adds: 4 is not 5\n1 failed"), "the summary, not only lines saying error: {note}");
        let (outcome, note) = tests(&stand_in("echo no tests here; exit 5", &["no tests here"])).unwrap();
        assert!(outcome == OwnTestsOutcome::NoneFound && note.starts_with("No tests ran"), "a runner that found none is expected to have found some: {note}");
        let missing = stacks::Toolchain { test: vec!["no-such-program-here".into()], ..Default::default() };
        let err = tests(&missing).unwrap_err();
        assert_eq!(err.code, ErrorCode::EngineMissing, "{err:?}");
        assert!(err.message.starts_with("Couldn't run the tests"), "{err:?}");
        // A runner that exits 0 without running a test didn't pass.
        let (outcome, note) = tests(&stand_in("echo 'no tests here'; exit 0", &["no tests here"])).unwrap();
        assert!(outcome == OwnTestsOutcome::NoneFound && note.starts_with("No tests ran"), "exit 0 with no tests is not a pass: {note}");
        assert_eq!(tests(&stand_in("echo 'adds: ok'; exit 0", &["no tests here"])).unwrap().0, OwnTestsOutcome::Passed, "other output still passes");
        // The toolchain's own count of executed tests, summed over the whole run (cargo, go).
        let cargo = || craft_anything_engine::toolchains::catalogue().iter().find(|t| t.name == "Rust").expect("the table has Rust").clone();
        let go = || craft_anything_engine::toolchains::catalogue().iter().find(|t| t.name == "Go").expect("the table has Go").clone();
        let ran_with = |tool: &stacks::Toolchain, out: &str, code: &str| {
            let test = ["sh", "-c", "printf '%s\\n' \"$1\"; exit $2", "sh", out, code].map(String::from).to_vec();
            tests(&stacks::Toolchain { test, build: Vec::new(), ..tool.clone() }).unwrap().0
        };
        let ran = |tool: &stacks::Toolchain, out: &str| ran_with(tool, out, "0");
        let empty = "running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s";
        let some = "running 3 tests\n\ntest result: ok. 3 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s";
        assert_eq!(ran(&cargo(), &format!("{empty}\n{empty}")), OwnTestsOutcome::NoneFound, "every binary at 0 ran nothing, though cargo exited 0");
        assert_eq!(
            ran(&cargo(), "test result: ok. 0 passed; 0 failed; 5 ignored; 0 measured; 0 filtered out"),
            OwnTestsOutcome::NoneFound,
            "ignored didn't run"
        );
        assert_eq!(ran(&cargo(), &format!("{empty}\n{some}\n{empty}")), OwnTestsOutcome::Passed, "judged on the total, not per binary");
        assert_eq!(ran_with(&cargo(), "test result: FAILED. 0 passed; 1 failed; 0 ignored", "101"), OwnTestsOutcome::Failed, "a failing test fails");
        // `go test -v` prints one "--- PASS/FAIL/SKIP" line per test; a package with no test files, or
        // whose tests all skip, executed none though `go test` exits 0 (and prints "ok" for the skip).
        let pass = "=== RUN   TestA\n--- PASS: TestA (0.00s)\nPASS\nok  \tx/b\t0.31s";
        let skip = "=== RUN   TestS\n    a_test.go:5: not today\n--- SKIP: TestS (0.00s)\nPASS\nok  \tx/a\t0.01s";
        assert_eq!(ran(&go(), "?   \tx/a\t[no test files]"), OwnTestsOutcome::NoneFound, "no test files ran nothing, though go exited 0");
        assert_eq!(ran(&go(), skip), OwnTestsOutcome::NoneFound, "a package whose only test skips ran nothing");
        assert_eq!(ran(&go(), &format!("{skip}\n{pass}")), OwnTestsOutcome::Passed, "one executed test is enough");
        assert_eq!(ran(&go(), "ok  \tx/a\t0.01s [no tests to run]"), OwnTestsOutcome::NoneFound, "a filter that matched nothing ran nothing");
        assert_eq!(ran_with(&go(), "--- FAIL: TestA (0.00s)\nFAIL\tx/b\t0.31s", "1"), OwnTestsOutcome::Failed, "a failing test fails");
        // pytest prints "PASSED <id>" lines (`-rpxX`); a suite whose tests all skip exits 0 with only "1 skipped".
        let py = || craft_anything_engine::toolchains::catalogue().iter().find(|t| t.name == "Python").expect("the table has Python").clone();
        assert_eq!(ran(&py(), "s\n1 skipped in 0.00s"), OwnTestsOutcome::NoneFound, "a suite that only skips ran nothing");
        let mixed = "s.\n=== short test summary info ===\nPASSED test_a.py::test_b\n1 passed, 1 skipped in 0.02s";
        assert_eq!(ran(&py(), mixed), OwnTestsOutcome::Passed, "one executed test is enough");
        assert_eq!(ran(&py(), "XFAIL test_a.py::test_x - why\n1 xfailed in 0.01s"), OwnTestsOutcome::Passed, "an expected failure ran");
        // `xfail(run=False)` is reported as XFAIL "[NOTRUN]" and ran nothing; an expected failure that ran is counted.
        let not_run = "XFAIL test_a.py::test_x - [NOTRUN] later\nXFAIL test_a.py::test_y - [NOTRUN] \n2 xfailed in 0.01s";
        assert_eq!(ran(&py(), not_run), OwnTestsOutcome::NoneFound, "tests that were never run are not run tests");
        assert_eq!(ran(&py(), &format!("{not_run}\nXFAIL test_a.py::test_z\n3 xfailed in 0.01s")), OwnTestsOutcome::Passed, "one that ran is enough");
        // A test id that holds " - " puts the marker later in the line (pytest 9.0.3, `ids=["a - b"]`).
        let split_id = "XFAIL test_a.py::test_x[a - b] - [NOTRUN] later\n1 xfailed in 0.01s";
        assert_eq!(ran(&py(), split_id), OwnTestsOutcome::NoneFound, "a test that never ran, whatever its id holds");
        // A Cargo target with its own harness prints no count: say it is unconfirmed, not that none ran.
        let own_note = || {
            let test = ["sh", "-c", "printf '%s\\n' \"$1\"", "sh", empty].map(String::from).to_vec();
            tests(&stacks::Toolchain { test, build: Vec::new(), ..cargo() }).unwrap()
        };
        assert!(own_note().1.starts_with("No tests ran"), "libtest only: none ran");
        std::fs::write(d.path().join("Cargo.toml"), "[[test]]\nname = \"smoke\"\nharness = false\n").unwrap();
        let (outcome, note) = own_note();
        assert!(outcome == OwnTestsOutcome::NoneFound && note.starts_with("Tests not confirmed"), "{note}");
        assert_eq!(ran_with(&py(), "FAILED test_a.py::test_x\n1 failed in 0.01s", "1"), OwnTestsOutcome::Failed, "a failing test fails");
        // A package.json with no test script has no suite, unless test files sit unrun beside it.
        let node = tempfile::tempdir().unwrap();
        std::fs::write(node.path().join("package.json"), r#"{"name":"x","scripts":{}}"#).unwrap();
        let node_tool = stacks::toolchain_in(node.path()).expect("the table has Node.js");
        assert_eq!(own_tests_check(node.path(), Some(node_tool), &stop, &[]).unwrap().0, OwnTestsOutcome::NotApplicable, "no script, no test files");
        std::fs::write(node.path().join("page.test.js"), "").unwrap();
        let (outcome, note) = own_tests_check(node.path(), Some(node_tool), &stop, &[]).unwrap();
        assert!(outcome == OwnTestsOutcome::NoneFound && note.contains("test files"), "test files with no runner are unverified: {note}");
        // A test run cut off at its time limit didn't fail the project's tests: the check errors,
        // and the round records it as not run.
        let slow = stand_in("sleep 5", &[]);
        let limited = CheckStop::limited(Instant::now() + Duration::from_millis(300));
        let err = own_tests_check(d.path(), Some(&slow), &limited, &[]).unwrap_err();
        assert_eq!(err.code, ErrorCode::TimedOut, "{err:?}");
        // An unknown toolchain doesn't prove there is no suite; only a static site does.
        let (outcome, note) = own_tests_check(d.path(), None, &stop, &[]).unwrap();
        assert!(outcome == OwnTestsOutcome::NoneFound && note.starts_with("No tests ran"), "no evidence: {note}");
        std::fs::write(d.path().join("index.html"), "<p>hi</p>").unwrap();
        let (outcome, note) = own_tests_check(d.path(), None, &stop, &[]).unwrap();
        assert!(outcome == OwnTestsOutcome::NotApplicable && note.contains("static site"), "{note}");
        // ... and not one that has test files or a test script.
        for file in ["page.test.js", "test_page.py", "page_test.go"] {
            let site = tempfile::tempdir().unwrap();
            std::fs::write(site.path().join("index.html"), "<p>hi</p>").unwrap();
            std::fs::write(site.path().join(file), "").unwrap();
            assert_eq!(own_tests_check(site.path(), None, &stop, &[]).unwrap().0, OwnTestsOutcome::NoneFound, "{file} is a sign of tests");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_projects_own_copy_of_the_program_comes_first() {
        let (d, stop) = (tempfile::tempdir().unwrap(), CheckStop::default());
        std::os::unix::fs::symlink("/bin/sh", d.path().join("own-sh")).unwrap();
        std::fs::write(d.path().join("own-sh.bat"), "not for this system").unwrap();
        let test = ["no-such-program-here", "-c", "echo 'error: from its own copy'; exit 1"].map(String::from).to_vec();
        let tool = stacks::Toolchain { test, local_programs: vec!["not-here".into(), "own-sh.bat".into(), "own-sh".into()], ..Default::default() };
        let (outcome, note) = own_tests_check(d.path(), Some(&tool), &stop, &[]).unwrap();
        assert!(outcome == OwnTestsOutcome::Failed && note.contains("from its own copy"), "{note}");
    }

    /// The table's own words, on what the real make (3.81; 4.x quotes alike) and npm (11) print.
    #[cfg(unix)]
    #[test]
    fn only_the_tests_own_absence_means_no_tests() {
        let (d, stop) = (tempfile::tempdir().unwrap(), CheckStop::default());
        let named_by = |file: &str| {
            let f = tempfile::tempdir().unwrap();
            std::fs::write(f.path().join(file), "").unwrap();
            stacks::toolchain_in(f.path()).expect("the table has it")
        };
        let printing = |tool: &stacks::Toolchain, line: &str| {
            let test = ["sh", "-c", "printf '%s\\n' \"$1\"; exit 2", "sh", line].map(String::from).to_vec();
            own_tests_check(d.path(), Some(&stacks::Toolchain { test, ..tool.clone() }), &stop, &[]).unwrap().0
        };
        let (make, node) = (named_by("Makefile"), named_by("package.json"));
        assert_eq!(printing(make, "make: *** No rule to make target `test'.  Stop."), OwnTestsOutcome::NoneFound);
        assert_eq!(printing(make, "make: *** No rule to make target 'test'.  Stop."), OwnTestsOutcome::NoneFound);
        assert_eq!(
            printing(make, "make: *** No rule to make target `fixture.txt', needed by `test'.  Stop."),
            OwnTestsOutcome::Failed,
            "a prerequisite is a failure"
        );
        assert_eq!(printing(make, "make: *** No rule to make target 'fixture.txt', needed by 'test'.  Stop."), OwnTestsOutcome::Failed);
        assert_eq!(printing(make, "make[1]: *** No rule to make target `test'.  Stop."), OwnTestsOutcome::Failed, "a make it runs is a failure");
        std::fs::write(d.path().join("package.json"), r#"{"scripts":{"test":"npm test --workspaces"}}"#).unwrap();
        assert_eq!(printing(node, "npm error Missing script: \"test\""), OwnTestsOutcome::Failed, "one package of several, maybe beside a real failure");
        assert_eq!(printing(node, "npm error Missing script: \"verify\""), OwnTestsOutcome::Failed, "a script its tests call is a failure");
    }

    #[test]
    fn a_node_project_says_in_its_package_json_whether_it_has_tests() {
        let (d, stop) = (tempfile::tempdir().unwrap(), CheckStop::default());
        std::fs::write(d.path().join("package.json"), "").unwrap();
        let table = stacks::toolchain_in(d.path()).expect("the table has Node.js");
        // Without the Windows name (npm.cmd), which would start the real npm instead of the stand-in.
        let node = stacks::Toolchain { test: vec!["no-such-program-here".into()], windows_program: None, ..table.clone() };
        for json in [r#"{"name":"x"}"#, r#"{"scripts":{"test":"echo \"Error: no test specified\" && exit 1"}}"#] {
            std::fs::write(d.path().join("package.json"), json).unwrap();
            let (outcome, note) = own_tests_check(d.path(), Some(&node), &stop, &[]).unwrap();
            assert!(outcome == OwnTestsOutcome::NotApplicable && note.starts_with("No tests ran"), "nothing is started: {note}");
        }
        let real = r#"{"scripts":{"test":"jest && echo 'no test specified for integration'"}}"#;
        std::fs::write(d.path().join("package.json"), real).unwrap();
        let err = own_tests_check(d.path(), Some(&node), &stop, &[]).unwrap_err();
        assert_eq!(err.code, ErrorCode::EngineMissing, "it's started and fails as missing tool: {err:?}");
        assert!(err.message.starts_with("Couldn't run the tests"), "it's started: {err:?}");
    }

    /// A person's own Unity project is opened in batch mode, not built through our execute
    /// method, and its project path is native and absolute.
    #[test]
    fn a_persons_own_unity_project_is_opened_not_built_with_our_script() {
        let project = std::env::current_dir().unwrap().join("game");
        let expected = project.display().to_string();
        let args = own_unity_args(&project);
        assert!(args.iter().any(|a| a == "-batchmode") && args.iter().any(|a| a == &expected), "{args:?}");
        assert!(!args.iter().any(|a| a == "-executeMethod" || a.contains("CraftBuild")), "{args:?}");
    }

    #[cfg(unix)]
    #[test]
    fn a_persons_own_build_is_judged_by_its_toolchain() {
        let (d, stop) = (tempfile::tempdir().unwrap(), CheckStop::default());
        assert!(own_build(d.path(), &stand_in("exit 0", &[]), &stop, &[]).unwrap().0);
        let (passed, note) = own_build(d.path(), &stand_in("echo 'error: no such file'; exit 2", &[]), &stop, &[]).unwrap();
        assert!(!passed && note.contains("no such file"), "{note}");
    }

    /// What a check is given for its program's environment reaches the program, for the build
    /// and for the tests alike.
    #[cfg(unix)]
    #[test]
    fn a_checks_program_gets_the_environment_it_is_given() {
        let (d, stop) = (tempfile::tempdir().unwrap(), CheckStop::default());
        let tool = stand_in(r#"test "$CRAFT_PROBE" = given"#, &[]);
        let env = [("CRAFT_PROBE", OsStr::new("given"))];
        assert!(own_build(d.path(), &tool, &stop, &env).unwrap().0);
        assert_eq!(own_tests_check(d.path(), Some(&tool), &stop, &env).unwrap().0, OwnTestsOutcome::Passed);
        assert!(!own_build(d.path(), &tool, &stop, &[]).unwrap().0, "nothing is set without being given");
    }

    /// A round with a time limit cuts a running build step at the limit, instead of waiting out
    /// the step's own, much longer, deadline. Without a limit the step keeps it.
    #[cfg(unix)]
    #[test]
    fn a_running_build_step_is_cut_at_the_rounds_time_limit() {
        let d = tempfile::tempdir().unwrap();
        let limited = CheckStop::limited(Instant::now() + Duration::from_millis(1_200));
        let args = ["-c", "sleep 30; exit 7"].map(String::from).to_vec();
        let began = Instant::now();
        let out = run_in(d.path(), Path::new("sh"), &args, 60, &limited, &[]).unwrap_err();
        assert!(began.elapsed() < Duration::from_secs(10), "the step ran past the round's limit: {} s", began.elapsed().as_secs());
        assert!(out.message.contains("stopped"), "the step's own program was stopped: {out:?}");
        assert!(limited.expired() && limited.cancelled() && limited.time_left().is_some_and(|l| l.is_zero()));
        // A stop without a limit only stops when the person pauses.
        let paused = CancelToken::default();
        paused.cancel();
        let stop = CheckStop::from(&paused);
        assert!(stop.cancelled() && stop.time_left().is_none(), "a pause alone cancels, a missing limit isn't one");
    }

    /// A step that would start after the round's limit, or while the build is paused, is refused
    /// before it starts: a zero deadline alone could let a quick exit count as a pass.
    #[cfg(unix)]
    #[test]
    fn a_step_is_refused_before_it_starts_past_the_limit_or_paused() {
        let d = tempfile::tempdir().unwrap();
        let marker = d.path().join("started");
        let args = ["-c", "touch started"].map(String::from).to_vec();
        let started = |stop: &CheckStop| run_in(d.path(), Path::new("sh"), &args, 60, stop, &[]);
        let e = started(&CheckStop::limited(Instant::now())).unwrap_err();
        assert!(e.message.contains("time limit"), "{e:?}");
        assert!(!marker.exists(), "the step ran after the round's limit");
        let paused = CancelToken::default();
        paused.cancel();
        let e = started(&CheckStop::from(&paused)).unwrap_err();
        assert!(e.message.contains("cancelled"), "{e:?}");
        assert!(!marker.exists(), "the step ran while paused");
    }

    #[test]
    fn a_persons_own_project_with_nothing_to_build_says_so() {
        let stop = CheckStop::default();
        let notes = tempfile::tempdir().unwrap();
        std::fs::write(notes.path().join("notes.md"), "ideas").unwrap();
        let (passed, note) = own_build_check(notes.path(), "the project folder", stacks::BUILDERS_CHOICE, None, None, &stop, &[]).unwrap();
        assert!(passed && note.starts_with("Nothing was built"), "{note}");
        let site = tempfile::tempdir().unwrap();
        std::fs::write(site.path().join("index.html"), "<p>hi</p>").unwrap();
        let (passed, note) = own_build_check(site.path(), "the project folder", "Plain HTML and CSS", None, None, &stop, &[]).unwrap();
        assert!(passed && note.contains("static site"), "{note}");
    }

    #[test]
    fn the_build_follows_what_was_built_not_the_stack_picked_first() {
        let d = tempfile::tempdir().unwrap();
        let app = d.path();
        // nothing built yet: the engine's build says what's missing
        assert_eq!(engine_for("Unity", app), Some(game::Builder::Unity));
        // the person asked for something else and got it: npm or cargo builds it
        std::fs::write(app.join("package.json"), "{}").unwrap();
        assert_eq!(engine_for("Unity", app), None);
        assert_eq!(engine_for("Godot", app), None);
        assert_eq!(engine_for("Unreal Engine", app), None);
        // an engine's own project is built by the engine, whatever else is beside it
        std::fs::create_dir(app.join("Assets")).unwrap();
        assert_eq!(engine_for("Unity", app), Some(game::Builder::Unity));
        std::fs::write(app.join("project.godot"), "").unwrap();
        assert_eq!(engine_for("Godot", app), Some(game::Builder::Godot));
        std::fs::write(app.join("Game.uproject"), "{}").unwrap();
        assert_eq!(engine_for("Unreal Engine", app), Some(game::Builder::Unreal));
        // stacks without an engine of their own
        assert_eq!(engine_for("Electron", app), None);
        std::fs::write(app.join("Cargo.toml"), "").unwrap();
        assert_eq!(engine_for("Rust + macroquad", app), None);
    }

    /// #1837: with a Rust project's Cargo.toml left beside the Python it was rewritten in, a
    /// Python build isn't checked with Cargo, and a build is still run (Python's, the only other
    /// toolchain there). Whether Python is installed doesn't matter here: every outcome's note
    /// names the command that was chosen.
    #[test]
    fn a_build_moved_to_python_is_not_checked_with_cargo() {
        let (d, stop) = (tempfile::tempdir().unwrap(), CheckStop::default());
        std::fs::write(d.path().join("Cargo.toml"), "[package]\nname = \"game\"\n").unwrap();
        std::fs::write(d.path().join("pyproject.toml"), "[project]\nname = \"game\"\n").unwrap();
        let note = |res: Result<(bool, String), ToolError>| match res {
            Ok((_, note)) => note,
            Err(err) => err.message,
        };
        let py = note(build_check(d.path(), "app/", "Python", None, None, &stop, &[]));
        assert!(!py.to_lowercase().contains("cargo"), "{py}");
        assert!(py.contains("-m compileall"), "Python's build was chosen, not \"nothing to build\": {py}");
        let rust = note(build_check(d.path(), "app/", "Rust + macroquad", None, None, &stop, &[]));
        assert!(rust.to_lowercase().contains("cargo"), "a Rust stack still builds with Cargo: {rust}");
    }

    #[test]
    fn a_project_one_folder_down_is_named() {
        let d = tempfile::tempdir().unwrap();
        let app = d.path();
        let stop = CheckStop::default();
        let check = |place| build_check(app, place, "Rust + egui (eframe)", None, None, &stop, &[]).unwrap();
        assert_eq!(check("app/"), (false, "No project to build found in app/ yet.".into()), "nothing anywhere");
        std::fs::create_dir(app.join("notes")).unwrap();
        assert_eq!(check("app/").1, "No project to build found in app/ yet.", "a folder without a project");
        // What `cargo new app` run inside app/ leaves.
        std::fs::create_dir_all(app.join("app/src")).unwrap();
        std::fs::write(app.join("app/Cargo.toml"), "[package]").unwrap();
        let (ok, note) = check("app/");
        assert!(!ok);
        assert_eq!(
            note,
            "No project to build found in app/ yet. There's a Cargo.toml one folder down, in app/app/, but the build runs in app/ itself: its files belong there."
        );
        // A person's own folder may hold projects below it: where, but no move.
        assert_eq!(
            check("the project folder").1,
            "No project to build found in the project folder yet. There's a Cargo.toml one folder down, in app/ in the project folder; the build runs in the project folder itself."
        );
        // The engines' own missing-project notes say it too.
        let unity = Path::new("C:/Engines/Unity/Editor/Unity.exe");
        let note = build_check(app, "app/", "Unity", None, Some(unity), &stop, &[]).unwrap().1;
        assert!(note.starts_with("No Unity project found in app/ yet. There's a Cargo.toml one folder down, in app/app/"), "{note}");
    }

    /// A relative project must give an engine build absolute project paths: the child already
    /// runs with app/ as its working folder, so a relative `-projectPath` would point inside app/
    /// again.
    #[cfg(unix)]
    #[test]
    fn a_relative_project_gives_engine_builds_absolute_project_paths() {
        use std::os::unix::fs::PermissionsExt;

        let cwd = std::env::current_dir().unwrap();
        let d = tempfile::tempdir_in(&cwd).unwrap();
        let app = d.path().strip_prefix(&cwd).unwrap();
        std::fs::create_dir_all(app.join("Assets")).unwrap();
        std::fs::create_dir_all(app.join("Build")).unwrap();
        let game = app.join("Build/game");
        std::fs::write(&game, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&game, std::fs::Permissions::from_mode(0o755)).unwrap();
        let editor = d.path().join("editor");
        std::fs::write(&editor, "#!/bin/sh\nprintf '%s\\n' \"$@\" > args.txt\nexit 0\n").unwrap();
        std::fs::set_permissions(&editor, std::fs::Permissions::from_mode(0o755)).unwrap();

        let stop = CheckStop::default();
        assert!(build_check(app, "app/", "Unity", None, Some(&editor), &stop, &[]).unwrap().0);
        let args = std::fs::read_to_string(app.join("args.txt")).unwrap();
        let project = args.lines().skip_while(|l| *l != "-projectPath").nth(1).unwrap();
        assert!(Path::new(project).is_absolute(), "{project}");

        let own = own_unity_args(app);
        let project = own.iter().skip_while(|l| *l != "-projectPath").nth(1).unwrap();
        assert!(Path::new(project).is_absolute(), "{project}");

        std::fs::write(app.join("Game.uproject"), "{}").unwrap();
        assert!(uproject(app).is_some_and(|p| p.is_absolute()));
    }

    #[test]
    fn a_static_site_has_nothing_to_build() {
        let d = tempfile::tempdir().unwrap();
        let app = d.path();
        let stop = CheckStop::default();
        let passed = (true, "Nothing to build: a static site.".to_string());
        let check = |stack, editor| build_check(app, "app/", stack, None, editor, &stop, &[]).unwrap();
        assert!(!check("Plain HTML and CSS", None).0, "nothing there yet");

        // #496: the page itself, with no manifest.
        std::fs::write(app.join("index.html"), "<!doctype html><h1>Hello</h1>").unwrap();
        assert_eq!(check("Plain HTML and CSS", None), passed);
        // What was built decides: a page made under a game engine's stack isn't a missing project.
        let unity = Path::new("C:/Engines/Unity/Editor/Unity.exe");
        assert_eq!(check("Unity", Some(unity)), passed);

        // A site's own assets folder doesn't make it a Unity project.
        std::fs::create_dir(app.join("Assets")).unwrap();
        assert_eq!(check("Plain HTML and CSS", None), passed);
        assert_eq!(check("Unity", Some(unity)), passed);

        // A real engine project doesn't pass for the page beside it, with or without the editor,
        // and whichever engine the stack named.
        std::fs::create_dir(app.join("ProjectSettings")).unwrap();
        assert!(!check("Unity", None).0);
        assert!(!check("Plain HTML and CSS", None).0);
        std::fs::remove_dir(app.join("ProjectSettings")).unwrap();
        for project in ["project.godot", "Game.uproject"] {
            std::fs::write(app.join(project), "").unwrap();
            assert!(!check("Unity", None).0, "{project}");
            std::fs::remove_file(app.join(project)).unwrap();
        }

        // A blank page isn't a site, and doesn't pass for one under an engine's stack either.
        std::fs::write(app.join("index.html"), " \n").unwrap();
        assert!(!check("Plain HTML and CSS", None).0);
        std::fs::remove_dir(app.join("Assets")).unwrap();
        assert_eq!(check("Unity", Some(unity)), (false, "No Unity project found in app/ yet.".into()));

        // Already-built pages count too, as they do for the preview.
        let built = tempfile::tempdir().unwrap();
        std::fs::create_dir(built.path().join("dist")).unwrap();
        std::fs::write(built.path().join("dist").join("index.html"), "<h1>Hello</h1>").unwrap();
        assert_eq!(build_check(built.path(), "app/", "Builder's choice", None, None, &stop, &[]).unwrap(), passed);
    }

    /// #2178: unavailable-tool errors (`EngineMissing`, `NoPermission`, `found_but_not_started`)
    /// bubble up as check errors while transient/runtime launch failures remain failed checks.
    #[test]
    fn step_error_separates_unavailable_tools_from_other_launch_errors() {
        let missing_interp = ToolError::new(ErrorCode::ProgramFailed, "npm is at /usr/bin/npm but could not be started")
            .with_remediation("Install Node.js.")
            .with_details(serde_json::json!({"reason": "found_but_not_started"}));
        let err = step_error("build", missing_interp).unwrap_err();
        assert_eq!(err.code, ErrorCode::ProgramFailed);
        assert!(err.message.starts_with("Couldn't run the build:"), "{err:?}");
        assert_eq!(err.remediation.as_deref(), Some("Install Node.js."));

        let denied = ToolError::new(ErrorCode::NoPermission, "npm could not be started: permission denied.");
        assert_eq!(step_error("tests", denied).unwrap_err().code, ErrorCode::NoPermission);

        let timed_out = ToolError::new(ErrorCode::TimedOut, "command timed out");
        let err = step_error("build", timed_out).unwrap_err();
        assert_eq!(err.code, ErrorCode::TimedOut, "a timeout is a check that could not finish, not a failed build");
        assert!(err.message.starts_with("Couldn't run the build:") && err.message.contains("command timed out"), "{err:?}");

        let generic = ToolError::new(ErrorCode::ProgramFailed, "spawn failed");
        let (passed, note) = step_error("build", generic).unwrap();
        assert!(!passed && note.contains("spawn failed"), "{note}");

        // Cancellation passes straight through untouched so pauses/stops aren't miscounted as
        // broken builds.
        let cancelled = ToolError::cancelled();
        let err = step_error("build", cancelled).unwrap_err();
        assert_eq!(err.code, ErrorCode::Cancelled);
        assert!(!err.message.starts_with("Couldn't run"), "{err:?}");

        // A transient `EngineMissing` without a missing-tool `reason` (such as a dropped browser
        // WebSocket) still deserves an immediate retry in `checks_with_a_retry_now`.
        let dropped_browser = ToolError::new(ErrorCode::EngineMissing, "the WebSocket is closed");
        assert!(!is_unavailable_tool_error(&dropped_browser));
        for reason in ["not_found", "path_missing", "interpreter_missing", "found_but_not_started"] {
            let err = ToolError::new(ErrorCode::EngineMissing, "missing").with_details(serde_json::json!({"reason": reason}));
            assert!(is_unavailable_tool_error(&err), "{reason}");
        }
        assert!(is_unavailable_tool_error(&ToolError::new(ErrorCode::NoPermission, "permission denied")));

        // Direct coverage for `own_build`, `own_unity_check`, and Unreal's short-path check.
        let d = tempfile::tempdir().unwrap();
        let stop = CheckStop::default();
        let missing_tool = stacks::Toolchain {
            name: "NoSuchTool".into(),
            build: vec!["no-such-build-tool-xyz".into()],
            test: vec!["no-such-test-tool-xyz".into()],
            ..Default::default()
        };
        assert_eq!(own_build(d.path(), &missing_tool, &stop, &[]).unwrap_err().code, ErrorCode::EngineMissing);
        assert_eq!(own_unity_check(d.path(), &d.path().join("missing-unity"), &stop, &[]).unwrap_err().code, ErrorCode::EngineMissing);
        std::fs::write(d.path().join("Demo.uproject"), "{}").unwrap();
        let unreal_err = build_check(d.path(), "app/", "Unreal Engine", None, Some(Path::new("UnrealEditor")), &stop, &[]).unwrap_err();
        assert_eq!(unreal_err.code, ErrorCode::EngineMissing);
        assert!(is_unavailable_tool_error(&unreal_err));
    }
}
