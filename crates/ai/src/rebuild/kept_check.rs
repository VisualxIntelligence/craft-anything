//! A check round in which every check worked stands while nothing it looks at changes, so a
//! prompt that changes nothing in app/ doesn't build and start the app again (and the check
//! after the builder's turn doesn't repeat the builder's own `rebuild_check`). A round with a
//! failure is never kept: something outside the project (a program installed, a browser back)
//! may make it work, and Try again must look again.

use super::kinds::{TargetKind, plugin_ids};
use super::*;
use craft_anything_engine::workspace::progress::CheckedBuild;

/// The run's kept round, and the scan cache its digests reuse.
#[derive(Default)]
pub(super) struct KeptChecks {
    files: AppFingerprintCache,
    kept: Option<(String, Vec<CheckResult>)>,
}

impl KeptChecks {
    /// Start from the round `progress` kept, when `craft.json` still has it.
    pub(super) fn from_saved(progress: &BuildProgress, ws: &Workspace) -> KeptChecks {
        let kept = progress.checked.as_ref().and_then(|c| {
            let last = ws.manifest.checks.last()?.round;
            let round: Vec<CheckResult> = ws.manifest.checks.iter().filter(|r| r.round == c.round).cloned().collect();
            (last == c.round && all_worked(&round)).then(|| (c.key.clone(), round))
        });
        KeptChecks { files: AppFingerprintCache::default(), kept }
    }

    /// What to save for `round`: the kept key when the kept results are this round's.
    pub(super) fn saved_for(&self, round: u32) -> Option<CheckedBuild> {
        self.kept.as_ref().filter(|(_, r)| r.first().is_some_and(|c| c.round == round)).map(|(key, _)| CheckedBuild { key: key.clone(), round })
    }
}

fn all_worked(round: &[CheckResult]) -> bool {
    !round.is_empty() && round.iter().all(|c| c.passed)
}

impl Worker {
    /// `run`'s results, or the kept round's (numbered `round`) when what the checks look at
    /// hasn't changed since it ran. A digest that can't be taken just means checking again.
    pub(super) fn checks_unless_unchanged(
        &self,
        ws: &Workspace,
        kind: &dyn TargetKind,
        round: u32,
        run: impl FnOnce(&Workspace) -> Result<Vec<CheckResult>, ToolError>,
    ) -> Result<Vec<CheckResult>, ToolError> {
        // A running build can outlive another window's language choice. The key and the
        // checks must read the same saved choice, without discarding this run's other state.
        let mut current = ws.clone();
        current.manifest.website_language = Workspace::open(&ws.root)?.manifest.website_language;
        let ws = &current;
        // Sync settings written on disk (e.g. by the builder's MCP process) before computing the
        // reuse key so the key and the checks read the same build settings and plugins.
        self.engine.reload_settings_if_changed();
        let key_parts = self.check_key_parts(ws, kind);
        let extra: Vec<&str> = key_parts.iter().map(String::as_str).collect();
        let mut kept = self.kept_checks.lock().unwrap_or_else(PoisonError::into_inner);
        let before = ws.check_fingerprint(&mut kept.files, &extra, &self.stop).ok();
        if let (Some(now), Some((key, results))) = (&before, &kept.kept)
            && now == key
        {
            let results: Vec<CheckResult> = results.iter().map(|c| CheckResult { round, ..c.clone() }).collect();
            kept.kept = Some((key.clone(), results.clone()));
            drop(kept);
            self.emit(RunEvent::Agent(AgentEvent::Status {
                text: "Nothing the check looks at has changed since it last worked, so its results stand.".into(),
            }));
            return Ok(results);
        }
        // Checks take minutes; the lock isn't held while they run.
        drop(kept);
        let results = run(ws)?;
        // The round reloads settings saved meanwhile and checks with those: keep it only under the
        // settings it ran with, so a later switch back to the earlier ones can't reuse it.
        let same_settings = self.check_key_parts(ws, kind) == key_parts;
        let mut kept = self.kept_checks.lock().unwrap_or_else(PoisonError::into_inner);
        // Taken after the round: a build writes files of its own that the next scan sees too.
        let after = if same_settings && all_worked(&results) { ws.check_fingerprint(&mut kept.files, &extra, &self.stop).ok() } else { None };
        kept.kept = after.map(|key| (key, results.clone()));
        Ok(results)
    }

    /// What besides app/ a kept round depends on, from the session's current settings.
    fn check_key_parts(&self, ws: &Workspace, kind: &dyn TargetKind) -> Vec<String> {
        let session = self.engine.session();
        let build = &session.settings.build;
        // The folder too: a copy of the project has none of the build outputs the round checked.
        let mut parts = vec![
            ws.root.display().to_string(),
            kind.id().to_string(),
            ws.manifest.stack.clone(),
            format!("clean_room={}", session.clean_room()),
            format!("website_language={:?}", ws.manifest.website_language),
            format!("a11y_floor={:?}", build.a11y_floor),
            format!("web_widths={:?}", build.widths()),
            format!("picture_good_enough={:?}", build.picture_good_enough),
        ];
        parts.extend(plugin_ids(&session, kind));
        parts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_anything_engine::{CallOptions, Caller, Engine, Session, Settings};
    use std::cell::Cell;

    #[test]
    fn turning_a11y_floor_on_invalidates_a_kept_check_round() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace::create(dir.path(), "Site", "Rebuild this website", TargetRef::None).unwrap();
        std::fs::create_dir_all(ws.app_dir()).unwrap();
        std::fs::write(ws.app_dir().join("index.html"), "<!doctype html><html><body>Hi</body></html>").unwrap();

        let cfg = tempfile::tempdir().unwrap();
        let mut s = Session::isolated(cfg.path());
        s.settings.build.a11y_floor = false;
        s.settings.save_to(&s.settings_path()).unwrap();
        s.refresh_settings_stamp();
        let app = Engine::shared(s, Vec::new());
        let run = app.for_a_run(|| Session::isolated(cfg.path()));

        let mut worker = crate::rebuild::tests::check_worker(&ws, false);
        worker.engine = run;
        let website = kinds::website::WebsiteKind;

        let calls = Cell::new(0);
        let check = |round| {
            worker
                .checks_unless_unchanged(&ws, &website, round, |_| {
                    calls.set(calls.get() + 1);
                    let floor = worker.engine.session().settings.build.a11y_floor;
                    Ok(vec![CheckResult::new(CheckResult::WEB_VISUAL, round, true, format!("a11y_floor={floor}"))])
                })
                .unwrap()
        };

        assert_eq!(check(1)[0].note, "a11y_floor=false");
        assert_eq!(calls.get(), 1);
        assert_eq!(check(2)[0].note, "a11y_floor=false");
        assert_eq!(calls.get(), 1, "unchanged build settings reuse the passing round");

        // Another process turns `build.a11y_floor` on in config.toml while app files stay unchanged.
        let mut mcp_session = Session::isolated(cfg.path());
        mcp_session.settings = Settings::load_from(&mcp_session.settings_path());
        mcp_session.refresh_settings_stamp();
        Engine::new(mcp_session).call("settings_set", serde_json::json!({"key": "build.a11y_floor", "value": true}), CallOptions::new(Caller::Mcp)).unwrap();

        let after = check(3);
        assert_eq!(calls.get(), 2, "turning a11y_floor on must re-run checks instead of reusing the kept round");
        assert_eq!(after[0].note, "a11y_floor=true");
        check(4);
        assert_eq!(calls.get(), 2, "the new passing round stands while settings stay unchanged");
    }

    #[test]
    fn settings_saved_during_a_check_keep_its_round_from_standing_for_the_earlier_ones() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace::create(dir.path(), "Site", "Rebuild this website", TargetRef::None).unwrap();
        std::fs::create_dir_all(ws.app_dir()).unwrap();
        std::fs::write(ws.app_dir().join("index.html"), "<!doctype html><html><body>Hi</body></html>").unwrap();

        let cfg = tempfile::tempdir().unwrap();
        let mut s = Session::isolated(cfg.path());
        s.settings.build.a11y_floor = true;
        s.settings.save_to(&s.settings_path()).unwrap();
        s.refresh_settings_stamp();
        let app = Engine::shared(s, Vec::new());
        let run = app.for_a_run(|| Session::isolated(cfg.path()));

        let mut worker = crate::rebuild::tests::check_worker(&ws, false);
        worker.engine = run;
        let website = kinds::website::WebsiteKind;
        let set_floor = |value: bool| {
            let mut mcp_session = Session::isolated(cfg.path());
            mcp_session.settings = Settings::load_from(&mcp_session.settings_path());
            mcp_session.refresh_settings_stamp();
            Engine::new(mcp_session)
                .call("settings_set", serde_json::json!({"key": "build.a11y_floor", "value": value}), CallOptions::new(Caller::Mcp))
                .unwrap();
        };

        let calls = Cell::new(0);
        let check = |round, save_during: Option<bool>| {
            worker
                .checks_unless_unchanged(&ws, &website, round, |_| {
                    calls.set(calls.get() + 1);
                    if let Some(value) = save_during {
                        // The builder saves a setting while the round is starting; the round reloads it.
                        set_floor(value);
                        worker.engine.reload_settings_if_changed();
                    }
                    let floor = worker.engine.session().settings.build.a11y_floor;
                    Ok(vec![CheckResult::new(CheckResult::WEB_VISUAL, round, true, format!("a11y_floor={floor}"))])
                })
                .unwrap()
        };

        assert_eq!(check(1, Some(false))[0].note, "a11y_floor=false");
        assert_eq!(calls.get(), 1);

        // The floor goes back on with app files unchanged: the round ran without it, so it can't stand.
        set_floor(true);
        assert_eq!(check(2, None)[0].note, "a11y_floor=true");
        assert_eq!(calls.get(), 2, "a round that ran with other settings than its key must not be kept");
        check(3, None);
        assert_eq!(calls.get(), 2, "a round run with unchanged settings still stands");
    }
}
