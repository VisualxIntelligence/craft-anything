//! The quality ratchet as tools (#2644): a read-only check of a project's builds against its
//! stored marks, and a tighten step that proposes the next marks and writes them only when
//! approved. The rules are in `quality_marks.rs`. Ids follow docs/tool-ids.md.

use crate::quality_marks::{self as marks, Action, Inputs, Measure, NewException, NewMark, QualityMarks, Reading};
use crate::tool::{Ctx, Effects, Requires, ToolOutput, ToolSpec, Toolset, parse_params, schema_of};
use crate::workspace::Workspace;
use craft_anything_evidence::{ErrorCode, ToolError};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use std::path::PathBuf;

pub fn specs() -> Vec<ToolSpec> {
    vec![
        ToolSpec {
            id: "project_quality_check",
            title: "Check a project against its quality marks",
            summary: "Compare a project's build with the marks in its quality-marks.json (each mark is the best value reached: files or lines under folders of the project, a warning count, a coverage percent, a check's similarity). Each mark is improved, held, regressed or excused by an unexpired exception; one that couldn't be measured is could_not_run, never passed. Pass `warnings` and `coverage_percent` for marks that need them; similarity is read from the project's latest check result. The outcome is failed, could_not_run or passed. Changes nothing.",
            beginner: "Checks that a new version of what you're making is no worse than before.",
            toolset: Toolset::Projects,
            effects: Effects::READ_ONLY,
            requires: Requires::Nothing,
            input_schema: schema_of::<CheckParams>,
            run: project_quality_check,
        },
        ToolSpec {
            id: "project_quality_tighten",
            title: "Tighten a project's quality marks",
            summary: "Propose the next quality marks: each improved mark moves to the measured value, `add` starts new marks at what is measured now, `except` excuses a mark's regression for a reason for 1 to 90 days. A mark never gets worse, loses its scope or is removed (a different scope is a new mark with a new id). Writes quality-marks.json only with `approve: true`; without it, only the proposal is returned.",
            beginner: "Raises the bar so what you're making can't slip back. Asks before changing anything.",
            toolset: Toolset::Projects,
            effects: Effects::WRITES_FILESYSTEM,
            requires: Requires::Nothing,
            input_schema: schema_of::<TightenParams>,
            run: project_quality_tighten,
        },
    ]
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckParams {
    /// The project's folder.
    pub project: PathBuf,
    /// The current warning count, for marks that measure `warnings`.
    #[serde(default)]
    pub warnings: Option<u64>,
    /// The current test coverage (0 to 100), for marks that measure `coverage_percent`.
    #[serde(default)]
    pub coverage_percent: Option<f64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddMark {
    /// The new mark's id: lower-case letters, digits, `-` and `_`.
    pub id: String,
    pub measure: Measure,
    /// Folders of the project (files, lines), a check's id (similarity), or a label.
    pub scope: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddException {
    /// The mark's id.
    pub id: String,
    /// Why the regression is accepted.
    pub reason: String,
    /// How many days from today it lasts (1 to 90).
    pub days: u32,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TightenParams {
    /// The project's folder.
    pub project: PathBuf,
    #[serde(default)]
    pub warnings: Option<u64>,
    #[serde(default)]
    pub coverage_percent: Option<f64>,
    /// New marks, started at what is measured now.
    #[serde(default)]
    pub add: Vec<AddMark>,
    /// Exceptions to put on existing marks.
    #[serde(default)]
    pub except: Vec<AddException>,
    /// Write the proposal. Without it nothing is written.
    #[serde(default)]
    pub approve: bool,
}

fn open(project: &std::path::Path) -> Result<Workspace, ToolError> {
    Workspace::open(project).map_err(|e| {
        ToolError::new(ErrorCode::NotFound, format!("{} isn't a project folder: {}", project.display(), e.message))
            .with_remediation("Pass a folder from project_list (it holds craft.json).")
    })
}

fn today() -> chrono::NaiveDate {
    chrono::Utc::now().date_naive()
}

fn project_quality_check(ctx: &mut Ctx<'_>, params: serde_json::Value) -> Result<ToolOutput, ToolError> {
    let p: CheckParams = parse_params(params)?;
    let ws = open(&p.project)?;
    let loaded = marks::load(&ws.root)?.ok_or_else(|| {
        ToolError::new(ErrorCode::NotFound, format!("{} has no {}", ws.root.display(), marks::MARKS_FILE))
            .with_remediation("Start marks with project_quality_tighten and `add`.")
    })?;
    let inputs = Inputs { coverage_percent: p.coverage_percent, warnings: p.warnings, checks: &ws.manifest.checks };
    let findings = marks::check(&ws.root, &loaded, &inputs, &ctx.cancel, today());
    Ok(ToolOutput::Value(json!({"project": ws.root, "outcome": marks::outcome(&findings), "findings": findings})))
}

fn project_quality_tighten(ctx: &mut Ctx<'_>, params: serde_json::Value) -> Result<ToolOutput, ToolError> {
    let p: TightenParams = parse_params(params)?;
    let ws = open(&p.project)?;
    // From the load to the save, so a second approved run cannot save marks built on stale ones.
    let _lock = p.approve.then(|| marks::lock(&ws.root)).transpose()?;
    let current: QualityMarks = marks::load(&ws.root)?.unwrap_or_default();
    let inputs = Inputs { coverage_percent: p.coverage_percent, warnings: p.warnings, checks: &ws.manifest.checks };
    let adds: Vec<NewMark> = p.add.into_iter().map(|a| NewMark { id: a.id, measure: a.measure, scope: a.scope }).collect();
    let excepts: Vec<NewException> = p.except.into_iter().map(|x| NewException { id: x.id, reason: x.reason, days: x.days }).collect();
    let read = |m: &marks::Mark| -> Reading { marks::measure(&ws.root, m, &inputs, &ctx.cancel) };
    let proposal = marks::propose(&current, &adds, &excepts, &read, today())?;
    let changes_file = proposal.changes_file();
    let written = p.approve && changes_file;
    if written {
        marks::save(&ws.root, &proposal.marks)?;
    }
    let note = match (changes_file, p.approve) {
        (false, _) => "Nothing to change.",
        (true, true) => "Written.",
        (true, false) => "Nothing was written; run again with approve: true to write this.",
    };
    let refused = proposal.changes.iter().filter(|c| c.action == Action::Refused).count();
    Ok(ToolOutput::Value(json!({"project": ws.root, "written": written, "note": note, "refused": refused, "changes": proposal.changes})))
}

#[cfg(test)]
mod tests;
