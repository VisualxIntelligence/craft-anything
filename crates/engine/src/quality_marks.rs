//! `<project>/quality-marks.json`: measured marks a project's builds must not fall below. Each mark
//! names a measurement (files or lines under folders of the project, a warning count, a coverage
//! percent, a check's visual similarity) and the best value reached so far. A mark may only
//! improve: a follow-up build is compared with the stored marks, never with a commit.
//!
//! * A mark's identity is its `id`; its `contract` is a digest of what it measures and its scope.
//!   A different scope or measurement is a new contract, so it needs a new id; a file whose
//!   digest no longer matches its mark reads as regressed.
//! * An exception excuses a regression for a reason until a calendar date. Past that date (or with
//!   a date that can't be read) the regression counts again.
//! * An input that wasn't given or couldn't be measured is "could not run", never a pass.
//!
//! The schema is published in `docs/schemas/quality-marks.schema.json` (`cargo xtask schemas`).
//! The tools that use this module are in `tools/quality_tools.rs`.

use crate::versioned::{self, Step};
use crate::workspace::CheckResult;
use chrono::{Days, NaiveDate};
use craft_anything_evidence::{ErrorCode, ToolError};
use craft_anything_platform::cancel::CancelToken;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Component, Path};

/// The file's current version (required in the file).
pub const MARKS_VERSION: u32 = 1;
/// Its name inside the project folder.
pub const MARKS_FILE: &str = "quality-marks.json";
/// A bigger file isn't read.
pub const MAX_BYTES: u64 = 1024 * 1024;
/// At most this many marks.
pub const MAX_MARKS: usize = 200;
/// A tree with more entries than this isn't measured (the result would be partial).
pub const MAX_ENTRIES: usize = 100_000;
/// A folder nested deeper than this isn't measured.
pub const MAX_DEPTH: usize = 64;
/// A file bigger than this isn't counted line by line.
pub const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
/// The longest an exception may last.
pub const MAX_EXCEPTION_DAYS: u32 = 90;
const MAX_TEXT: usize = 500;
const EPS: f64 = 1e-9;
/// Migration steps from version 1; none yet.
const STEPS: &[Step<Value>] = &[];

/// What a mark measures. The first two read the project's files; the others are given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    /// Files under the scope's folders. Lower is better.
    Files,
    /// Lines of text files under the scope's folders. Lower is better.
    Lines,
    /// A warning count given by the caller. Lower is better.
    Warnings,
    /// A test-coverage percent (0 to 100) given by the caller. Higher is better.
    CoveragePercent,
    /// The latest similarity (0 to 100) of the check named by the scope. Higher is better.
    Similarity,
}

impl Measure {
    pub fn higher_is_better(self) -> bool {
        matches!(self, Measure::CoveragePercent | Measure::Similarity)
    }

    fn reads_files(self) -> bool {
        matches!(self, Measure::Files | Measure::Lines)
    }

    fn name(self) -> &'static str {
        match self {
            Measure::Files => "files",
            Measure::Lines => "lines",
            Measure::Warnings => "warnings",
            Measure::CoveragePercent => "coverage_percent",
            Measure::Similarity => "similarity",
        }
    }

    fn is_percent(self) -> bool {
        matches!(self, Measure::CoveragePercent | Measure::Similarity)
    }
}

/// An excuse for a regression, until a date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Exception {
    /// Why the regression is accepted, in plain words.
    pub reason: String,
    /// The last day it applies, `YYYY-MM-DD`.
    pub expires: String,
}

/// One mark.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(transform = whole_counts)]
pub struct Mark {
    /// Its name: lower-case letters, digits, `-` and `_`.
    pub id: String,
    pub measure: Measure,
    /// For files and lines, project-relative folders (or files). For similarity, the check's id.
    /// For the others, a short label of what the number covers.
    pub scope: Vec<String>,
    /// The best value reached; a build must not be worse. A whole number for files, lines and warnings.
    pub value: f64,
    /// A digest of the measurement and scope, written with the mark; a mismatch means the scope
    /// was edited without a new contract.
    pub contract: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exception: Option<Exception>,
}

/// The schema's measure-specific rule: files, lines and warnings are whole numbers.
fn whole_counts(schema: &mut schemars::Schema) {
    schema.insert(
        "allOf".into(),
        serde_json::json!([{
            "if": {"properties": {"measure": {"enum": ["files", "lines", "warnings"]}}},
            "then": {"properties": {"value": {"multipleOf": 1}}}
        }]),
    );
}

/// The file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct QualityMarks {
    pub version: u32,
    pub marks: Vec<Mark>,
}

impl Default for QualityMarks {
    fn default() -> Self {
        QualityMarks { version: MARKS_VERSION, marks: Vec::new() }
    }
}

/// The published schema of the file (`cargo xtask schemas`).
pub fn quality_marks_schema() -> String {
    let schema = schemars::generate::SchemaSettings::draft2020_12().into_generator().into_root_schema_for::<QualityMarks>();
    serde_json::to_string_pretty(&schema).map(|s| s + "\n").unwrap_or_default()
}

/// The digest of a mark's contract: its measurement and (normalised) scope.
pub fn contract_digest(measure: Measure, scope: &[String]) -> String {
    let mut h = Sha256::new();
    h.update(measure.name().as_bytes());
    for s in scope {
        // Length-prefixed, so `["a", "b"]` and `["a\0b"]` can't share a digest.
        h.update((s.len() as u64).to_le_bytes());
        h.update(s.as_bytes());
    }
    hex::encode(h.finalize())
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// The scope in its one spelling: trimmed, sorted, without repeats or folders inside another
/// listed folder. Files and lines take relative paths with no `..`; similarity takes one check id.
pub fn normalize_scope(measure: Measure, scope: &[String]) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for raw in scope {
        let s = raw.trim();
        // Slashes and spaces go in one pass, so `src /` has one spelling however often it is read.
        let s = if measure.reads_files() { s.trim_end_matches(|c: char| c == '/' || c.is_whitespace()) } else { s };
        if s.is_empty() || s.len() > 200 {
            return Err("a scope entry is empty or longer than 200 characters".into());
        }
        if measure.reads_files() {
            // `:` is refused so a Windows drive prefix (`C:x`) can't make a walk leave the project.
            if s.contains('\\') || s.contains(':') || Path::new(s).components().any(|c| !matches!(c, Component::Normal(_))) {
                return Err(format!("{s:?} isn't a folder inside the project (use a relative path with `/`, no `.`, `..` or `:`)"));
            }
            // Repeated separators name the same folder: keep one spelling.
            out.push(Path::new(s).components().filter_map(|c| c.as_os_str().to_str()).collect::<Vec<_>>().join("/"));
        } else {
            out.push(s.to_string());
        }
    }
    out.sort();
    out.dedup();
    if measure.reads_files() {
        let all: std::collections::HashSet<String> = out.iter().cloned().collect();
        out.retain(|s| !s.match_indices('/').any(|(i, _)| all.contains(&s[..i])));
    }
    if out.is_empty() {
        return Err("a mark needs a scope".into());
    }
    if measure == Measure::Similarity && out.len() != 1 {
        return Err("a similarity mark's scope is the id of one check".into());
    }
    Ok(out)
}

fn value_ok(measure: Measure, v: f64) -> Result<(), String> {
    let counts = matches!(measure, Measure::Files | Measure::Lines | Measure::Warnings);
    if !v.is_finite() || v < 0.0 || (measure.is_percent() && v > 100.0) || (counts && v.fract() != 0.0) {
        return Err(format!("{v} isn't a valid {} value", measure.name()));
    }
    Ok(())
}

/// Checks the file's shape: unique ids, valid values. Scope and digest problems are not refused
/// here: they show up as findings, so a damaged mark is reported instead of hiding the rest.
pub fn validate(marks: &QualityMarks) -> Result<(), String> {
    if marks.marks.len() > MAX_MARKS {
        return Err(format!("more than {MAX_MARKS} marks"));
    }
    for (i, m) in marks.marks.iter().enumerate() {
        if !valid_id(&m.id) {
            return Err(format!("mark {:?} has an invalid id (lower-case letters, digits, - and _; at most 64)", m.id));
        }
        if marks.marks.iter().skip(i + 1).any(|o| o.id == m.id) {
            return Err(format!("two marks are called {:?}", m.id));
        }
        value_ok(m.measure, m.value).map_err(|e| format!("mark {:?}: {e}", m.id))?;
        if let Some(e) = &m.exception
            && (e.reason.trim().is_empty() || e.reason.len() > MAX_TEXT)
        {
            return Err(format!("mark {:?}: an exception needs a reason of at most {MAX_TEXT} characters", m.id));
        }
    }
    Ok(())
}

/// Reads the project's marks: `None` when there is no file. A damaged, oversized or newer file is
/// an error, never "no marks", and is never written over by the tools.
pub fn load(root: &Path) -> Result<Option<QualityMarks>, ToolError> {
    let path = root.join(MARKS_FILE);
    match std::fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(ToolError::io(path.display(), e)),
        Ok(_) => {}
    }
    let bytes = craft_anything_platform::fs::read_file_capped(&path, MAX_BYTES)?;
    parse(&bytes).map(Some).map_err(|why| {
        ToolError::invalid(format!("{} can't be used: {why}", path.display())).with_remediation("Fix or move the file; Craft Anything doesn't write over it.")
    })
}

fn parse(bytes: &[u8]) -> Result<QualityMarks, String> {
    let mut doc: Value = serde_json::from_slice(bytes).map_err(|e| format!("it isn't valid JSON: {e}"))?;
    let found = doc.get("version").and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok()).ok_or("it has no whole-number `version`")?;
    if found > MARKS_VERSION {
        return Err(format!("it is version {found}; this Craft Anything reads up to {MARKS_VERSION}. Update Craft Anything"));
    }
    versioned::upgrade(&mut doc, found, 1, STEPS)?;
    let marks: QualityMarks = serde_json::from_value(doc).map_err(|e| format!("it doesn't have the expected shape: {e}"))?;
    validate(&marks)?;
    Ok(marks)
}

/// Writes the file atomically.
pub fn save(root: &Path, marks: &QualityMarks) -> Result<(), ToolError> {
    validate(marks).map_err(ToolError::invalid)?;
    let text = serde_json::to_string_pretty(marks).map_err(|e| ToolError::new(ErrorCode::FileError, e.to_string()))?;
    let bytes = (text + "\n").into_bytes();
    // A file the next load would refuse must not replace a readable one.
    if bytes.len() as u64 > MAX_BYTES {
        return Err(ToolError::invalid(format!("the marks would take {} bytes; the file is read up to {MAX_BYTES}", bytes.len())));
    }
    craft_anything_platform::fs::write_atomic(&root.join(MARKS_FILE), &bytes)
}

/// The lock that serializes load, check and save of the marks file across processes.
const MARKS_LOCK: &str = "quality-marks.lock";

/// Takes the project's marks lock, or fails at once when another run holds it. Hold the returned
/// file from loading the marks until they are saved: a run that loaded earlier marks must not save
/// over a stricter mark another run just wrote.
pub fn lock(root: &Path) -> Result<std::fs::File, ToolError> {
    let path = root.join(MARKS_LOCK);
    let file = craft_anything_platform::fs::open_lock_file(&path, true)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => Err(ToolError::new(ErrorCode::TimedOut, "Another run is changing this project's quality marks.")
            .with_remediation("Run it again after that one finishes.")),
        Err(std::fs::TryLockError::Error(e)) => Err(ToolError::io(path.display(), e)),
    }
}

/// What was measured, or why it couldn't be.
#[derive(Debug, Clone, PartialEq)]
pub enum Reading {
    Value(f64),
    CouldNotRun(String),
}

/// The values the caller supplies, and the project's check results.
#[derive(Debug, Clone, Copy)]
pub struct Inputs<'a> {
    pub coverage_percent: Option<f64>,
    pub warnings: Option<u64>,
    pub checks: &'a [CheckResult],
}

/// Measures one mark. A measurement that can't be completed is `CouldNotRun`, never a partial number.
pub fn measure(root: &Path, mark: &Mark, inputs: &Inputs<'_>, cancel: &CancelToken) -> Reading {
    let reading = match mark.measure {
        Measure::Files | Measure::Lines => tree_reading(root, mark, cancel),
        Measure::Warnings => inputs.warnings.map(|w| w as f64).ok_or_else(|| "no warning count was given".to_string()),
        Measure::CoveragePercent => inputs.coverage_percent.ok_or_else(|| "no coverage percent was given".to_string()),
        Measure::Similarity => similarity(inputs.checks, mark.scope.first().map(String::as_str).unwrap_or("")),
    };
    match reading.and_then(|v| value_ok(mark.measure, v).map(|()| v)) {
        Ok(v) => Reading::Value(v),
        Err(why) => Reading::CouldNotRun(why),
    }
}

/// The similarity of the latest result of check `id` that compared the whole build.
fn similarity(checks: &[CheckResult], id: &str) -> Result<f64, String> {
    let latest = checks.iter().filter(|c| c.check == id).max_by_key(|c| (c.round, c.at_ms)).ok_or_else(|| format!("check {id:?} has no result"))?;
    if latest.skipped || !latest.unknowns.is_empty() {
        return Err(format!("the latest {id:?} result was skipped or compared only part of the build"));
    }
    latest.similarity.ok_or_else(|| format!("the latest {id:?} result has no similarity"))
}

fn tree_reading(root: &Path, mark: &Mark, cancel: &CancelToken) -> Result<f64, String> {
    tree_reading_within(root, mark, cancel, MAX_ENTRIES)
}

fn tree_reading_within(root: &Path, mark: &Mark, cancel: &CancelToken, max_entries: usize) -> Result<f64, String> {
    let scope = normalize_scope(mark.measure, &mark.scope)?;
    let mut files = 0u64;
    let mut lines = 0u64;
    let mut entries = 0usize;
    for prefix in &scope {
        let mut at = root.to_path_buf();
        for part in Path::new(prefix).components() {
            at.push(part);
            let meta = std::fs::symlink_metadata(&at).map_err(|e| format!("{prefix}: {e}"))?;
            if meta.file_type().is_symlink() {
                return Err(format!("{prefix} goes through a link, which isn't followed"));
            }
        }
        let too_big = || format!("{prefix} has more than {max_entries} entries or is nested deeper than {MAX_DEPTH} folders");
        let mut stack = vec![(at, 0usize)];
        entries += 1;
        while let Some((path, depth)) = stack.pop() {
            cancel.check().map_err(|e| e.message)?;
            if entries > max_entries || depth > MAX_DEPTH {
                return Err(too_big());
            }
            let meta = std::fs::symlink_metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            if meta.is_dir() {
                for entry in std::fs::read_dir(&path).map_err(|e| format!("{}: {e}", path.display()))? {
                    let entry = entry.map_err(|e| format!("{}: {e}", path.display()))?;
                    // The budget and cancellation apply as entries are read, not after a wide folder is buffered.
                    cancel.check().map_err(|e| e.message)?;
                    entries += 1;
                    if entries > max_entries {
                        return Err(too_big());
                    }
                    stack.push((entry.path(), depth + 1));
                }
            } else if meta.is_file() {
                files += 1;
                if mark.measure == Measure::Lines {
                    lines += count_lines(&path, cancel)?;
                }
            } else {
                // A link or special file isn't followed and can't be counted as a file: say so
                // instead of leaving it out and measuring less than is there.
                return Err(format!("{} is a link or special file, which isn't measured; remove it from the scope", path.display()));
            }
        }
    }
    Ok(if mark.measure == Measure::Files { files as f64 } else { lines as f64 })
}

/// Lines of a text file; a file with a NUL byte up front is binary and has none.
fn count_lines(path: &Path, cancel: &CancelToken) -> Result<u64, String> {
    let (file, meta) = craft_anything_platform::fs::open_regular_file(path).map_err(|e| e.message)?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(format!("{} is bigger than {MAX_FILE_BYTES} bytes", path.display()));
    }
    let mut reader = file.take(MAX_FILE_BYTES + 1);
    let mut buf = vec![0u8; 64 * 1024];
    let (mut total, mut newlines, mut last, mut first) = (0u64, 0u64, b'\n', true);
    loop {
        cancel.check().map_err(|e| e.message)?;
        let n = reader.read(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
        let Some(chunk) = buf.get(..n).filter(|c| !c.is_empty()) else { break };
        if first && chunk.contains(&0) {
            return Ok(0);
        }
        first = false;
        total += n as u64;
        newlines += chunk.iter().filter(|&&b| b == b'\n').count() as u64;
        last = chunk.last().copied().unwrap_or(last);
    }
    if total > MAX_FILE_BYTES {
        return Err(format!("{} is bigger than {MAX_FILE_BYTES} bytes", path.display()));
    }
    Ok(newlines + u64::from(total > 0 && last != b'\n'))
}

/// How a build stands against one mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Better than the mark: it can be tightened.
    Improved,
    Held,
    Regressed,
    /// Worse than the mark, but an exception that hasn't expired excuses it.
    Excused,
    /// It wasn't measured. Never counts as passed.
    CouldNotRun,
}

/// One mark's result.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Finding {
    pub id: String,
    pub measure: Measure,
    pub status: Status,
    pub mark: f64,
    pub measured: Option<f64>,
    pub detail: String,
}

fn worse(measure: Measure, new: f64, old: f64) -> bool {
    if measure.higher_is_better() { new < old - EPS } else { new > old + EPS }
}

fn better(measure: Measure, new: f64, old: f64) -> bool {
    worse(measure, old, new)
}

/// Compares one reading with its mark on `today`.
pub fn evaluate(mark: &Mark, reading: &Reading, today: NaiveDate) -> Finding {
    let finding = |status, measured, detail: String| Finding { id: mark.id.clone(), measure: mark.measure, status, mark: mark.value, measured, detail };
    // A changed contract is reported first: a missing measurement must not hide it.
    let measured_now = match reading {
        Reading::Value(v) => Some(*v),
        Reading::CouldNotRun(_) => None,
    };
    let scope_now = normalize_scope(mark.measure, &mark.scope).unwrap_or_else(|_| mark.scope.clone());
    if contract_digest(mark.measure, &scope_now) != mark.contract {
        return finding(Status::Regressed, measured_now, "its scope or measurement was changed without a new contract; give it a new id".into());
    }
    let measured = match reading {
        Reading::CouldNotRun(why) => return finding(Status::CouldNotRun, None, format!("could not run: {why}")),
        Reading::Value(v) => *v,
    };
    if better(mark.measure, measured, mark.value) {
        return finding(Status::Improved, Some(measured), format!("{measured} is better than the mark {}", mark.value));
    }
    if !worse(mark.measure, measured, mark.value) {
        return finding(Status::Held, Some(measured), format!("{measured} holds the mark {}", mark.value));
    }
    let base = format!("{measured} is worse than the mark {}", mark.value);
    match &mark.exception {
        None => finding(Status::Regressed, Some(measured), base),
        Some(e) => match NaiveDate::parse_from_str(&e.expires, "%Y-%m-%d") {
            Ok(date) if date >= today => finding(Status::Excused, Some(measured), format!("{base}; excused until {}: {}", e.expires, e.reason)),
            Ok(_) => finding(Status::Regressed, Some(measured), format!("{base}; the exception expired on {}", e.expires)),
            Err(_) => finding(Status::Regressed, Some(measured), format!("{base}; the exception's date {:?} isn't YYYY-MM-DD", e.expires)),
        },
    }
}

/// The whole check's outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Passed,
    Failed,
    CouldNotRun,
}

/// Failed when any mark regressed; else could-not-run when any wasn't measured; else passed.
/// A project with no marks has nothing to pass.
pub fn outcome(findings: &[Finding]) -> Outcome {
    if findings.iter().any(|f| f.status == Status::Regressed) {
        Outcome::Failed
    } else if findings.is_empty() || findings.iter().any(|f| f.status == Status::CouldNotRun) {
        Outcome::CouldNotRun
    } else {
        Outcome::Passed
    }
}

/// The caller supplies one warning count and one coverage percent. When marks of the same such
/// measure cover different scopes, that single number can't stand for each of them: a regression in
/// one scope could hide behind another.
fn shared_input_conflict<'a>(measure: Measure, scopes: impl Iterator<Item = (Measure, &'a [String])>) -> bool {
    let mut distinct: Vec<&[String]> = Vec::new();
    for (m, scope) in scopes {
        if m == measure && !distinct.contains(&scope) {
            distinct.push(scope);
        }
    }
    distinct.len() > 1
}

fn shared_input_reading(measure: Measure) -> Reading {
    Reading::CouldNotRun(format!("marks of {} cover different scopes but one value is given for all of them; keep one such mark per project", measure.name()))
}

/// Measures every mark and compares it.
pub fn check(root: &Path, marks: &QualityMarks, inputs: &Inputs<'_>, cancel: &CancelToken, today: NaiveDate) -> Vec<Finding> {
    let conflicts = |m: Measure| shared_input_conflict(m, marks.marks.iter().map(|x| (x.measure, x.scope.as_slice())));
    let (warnings, coverage) = (conflicts(Measure::Warnings), conflicts(Measure::CoveragePercent));
    marks
        .marks
        .iter()
        .map(|m| {
            let shared = (m.measure == Measure::Warnings && warnings) || (m.measure == Measure::CoveragePercent && coverage);
            let reading = if shared { shared_input_reading(m.measure) } else { measure(root, m, inputs, cancel) };
            evaluate(m, &reading, today)
        })
        .collect()
}

/// A new mark to start, at what is measured now.
#[derive(Debug, Clone, PartialEq)]
pub struct NewMark {
    pub id: String,
    pub measure: Measure,
    pub scope: Vec<String>,
}

/// An exception to put on an existing mark, for `days` from today.
#[derive(Debug, Clone, PartialEq)]
pub struct NewException {
    pub id: String,
    pub reason: String,
    pub days: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Added,
    Tightened,
    Excepted,
    /// Nothing changes for this mark.
    Kept,
    /// The request for this mark was turned down; nothing changes for it.
    Refused,
}

/// One proposed change.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    pub id: String,
    pub action: Action,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub detail: String,
}

/// What a tighten step would write.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub marks: QualityMarks,
    pub changes: Vec<Change>,
}

impl Proposal {
    /// True when the file would differ.
    pub fn changes_file(&self) -> bool {
        self.changes.iter().any(|c| matches!(c.action, Action::Added | Action::Tightened | Action::Excepted))
    }
}

/// Proposes the next marks: each improved mark moves to what was measured, each new mark starts
/// at what is measured now, each exception gets its expiry date from `today`. A mark that held,
/// regressed or couldn't be measured stays as it is. Nothing is written here.
pub fn propose(
    current: &QualityMarks,
    adds: &[NewMark],
    excepts: &[NewException],
    read: &dyn Fn(&Mark) -> Reading,
    today: NaiveDate,
) -> Result<Proposal, ToolError> {
    let mut marks = current.clone();
    let mut changes = Vec::new();
    // Each addition is admitted or turned down once, in order, and the loop below follows this list,
    // so the marks that guard shared values are exactly the ones that can be added. One turned down
    // for its id, its scope or the limit adds nothing, so it must not stop valid operations. One the
    // measurement later cannot read keeps its id and its place: whether it can be read depends on
    // this very check.
    let mut taken: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let mut room = MAX_MARKS.saturating_sub(current.marks.len());
    let admitted: Vec<Result<Vec<String>, String>> = adds
        .iter()
        .map(|a| {
            if !valid_id(&a.id) {
                return Err("the id must be lower-case letters, digits, - and _, at most 64".into());
            }
            if current.marks.iter().any(|m| m.id == a.id) {
                return Err("a mark with this id exists; a different scope or measurement needs a new id".into());
            }
            if taken.contains(a.id.as_str()) {
                return Err("an earlier addition in this run has this id".into());
            }
            if room == 0 {
                return Err(format!("there is no room: at most {MAX_MARKS} marks, counting the additions before this one"));
            }
            let scope = normalize_scope(a.measure, &a.scope)?;
            taken.insert(a.id.as_str());
            room -= 1;
            Ok(scope)
        })
        .collect();
    let added = || adds.iter().zip(&admitted).filter_map(|(a, s)| s.as_ref().ok().map(|s| (a.measure, s.as_slice())));
    let conflicts = |m: Measure| shared_input_conflict(m, current.marks.iter().map(|x| (x.measure, x.scope.as_slice())).chain(added()));
    let (warnings, coverage) = (conflicts(Measure::Warnings), conflicts(Measure::CoveragePercent));
    let read = |m: &Mark| {
        if (m.measure == Measure::Warnings && warnings) || (m.measure == Measure::CoveragePercent && coverage) {
            shared_input_reading(m.measure)
        } else {
            read(m)
        }
    };
    for m in &mut marks.marks {
        let finding = evaluate(m, &read(m), today);
        let (action, to) = match (finding.status, finding.measured) {
            (Status::Improved, Some(v)) => (Action::Tightened, Some(v)),
            _ => (Action::Kept, None),
        };
        changes.push(Change { id: m.id.clone(), action, from: Some(m.value), to, detail: finding.detail });
        if let Some(v) = to {
            m.value = v;
        }
    }
    for (a, admission) in adds.iter().zip(&admitted) {
        let refuse = |why: String| Change { id: a.id.clone(), action: Action::Refused, from: None, to: None, detail: why };
        let scope = match admission {
            Ok(s) => s.clone(),
            Err(why) => {
                changes.push(refuse(why.clone()));
                continue;
            }
        };
        let mut mark = Mark { id: a.id.clone(), measure: a.measure, contract: contract_digest(a.measure, &scope), scope, value: 0.0, exception: None };
        match read(&mark) {
            Reading::Value(v) => {
                mark.value = v;
                changes.push(Change { id: a.id.clone(), action: Action::Added, from: None, to: Some(v), detail: format!("starts at {v}") });
                marks.marks.push(mark);
            }
            Reading::CouldNotRun(why) => changes.push(refuse(format!("could not run: {why}"))),
        }
    }
    for x in excepts {
        let refuse = |why: String| Change { id: x.id.clone(), action: Action::Refused, from: None, to: None, detail: why };
        let reason = x.reason.trim();
        let Some(mark) = marks.marks.iter_mut().find(|m| m.id == x.id) else {
            changes.push(refuse("no mark has this id".into()));
            continue;
        };
        if reason.is_empty() || reason.len() > MAX_TEXT {
            changes.push(refuse(format!("an exception needs a reason of at most {MAX_TEXT} characters")));
            continue;
        }
        let expires = (x.days >= 1 && x.days <= MAX_EXCEPTION_DAYS).then(|| today.checked_add_days(Days::new(u64::from(x.days)))).flatten();
        let Some(expires) = expires else {
            changes.push(refuse(format!("an exception lasts 1 to {MAX_EXCEPTION_DAYS} days")));
            continue;
        };
        let expires = expires.format("%Y-%m-%d").to_string();
        mark.exception = Some(Exception { reason: reason.to_string(), expires: expires.clone() });
        changes.push(Change { id: x.id.clone(), action: Action::Excepted, from: None, to: None, detail: format!("excused until {expires}: {reason}") });
    }
    ensure_only_improves(current, &marks).map_err(ToolError::invalid)?;
    Ok(Proposal { marks, changes })
}

/// The ratchet rule: every old mark is still there, with the same contract and a value that is no
/// worse. Anything else is refused, whatever asked for it.
pub fn ensure_only_improves(old: &QualityMarks, new: &QualityMarks) -> Result<(), String> {
    for o in &old.marks {
        let n = new.marks.iter().find(|n| n.id == o.id).ok_or_else(|| format!("mark {:?} was removed", o.id))?;
        if n.measure != o.measure || n.scope != o.scope || n.contract != o.contract {
            return Err(format!("mark {:?} changed scope or measurement; that is a new contract and needs a new id", o.id));
        }
        if worse(o.measure, n.value, o.value) {
            return Err(format!("mark {:?} would move from {} to {}, which is worse", o.id, o.value, n.value));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
