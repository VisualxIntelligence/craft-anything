//! Spacing a backend's requests out, for services that limit requests or tokens per minute.
//!
//! A tokens-per-minute cap counts the tokens a turn reports (input, output and cache). A turn
//! that reports none does not spend that budget, so a backend which omits usage is not held
//! back by the token cap. The request cap still applies. A request that already has a place
//! looks again before it starts: tokens reported while it waited can hold it until they leave
//! the window. The gap after it is counted from that actual start.

use crate::model::{ChatModel, Delta, Stop, TurnRequest, TurnResult, Usage};
use craft_anything_evidence::ToolError;
use craft_anything_platform::sync::Mutex;
use std::collections::BTreeMap;
use std::sync::PoisonError;
use std::time::{Duration, Instant};

/// One backend's place in the shared limit: when its next request may start, and the tokens its
/// recent turns reported. One table for the whole process, so every conversation on a backend
/// (a crew's workers, a build and a chat) stays inside its limits together.
struct Slot {
    /// When the next booking may start. Moved to the previous request's actual start plus the
    /// gap once that request starts.
    next: Option<Instant>,
    /// No start before this. Set when a request actually starts, so one that booked earlier
    /// still waits out a start that slipped.
    not_before: Option<Instant>,
    spends: Vec<(Instant, u64)>,
}

static SLOTS: Mutex<BTreeMap<String, Slot>> = Mutex::new(BTreeMap::new());

/// The wait between requests for a `requests_per_minute` setting; none when it's unset or zero.
pub(crate) fn gap(requests_per_minute: Option<u32>) -> Option<Duration> {
    requests_per_minute.filter(|n| *n > 0).map(|n| Duration::from_secs(60) / n)
}

/// A `tokens_per_minute` cap; none when it's unset or zero.
pub(crate) fn token_cap(tokens_per_minute: Option<u32>) -> Option<u64> {
    tokens_per_minute.filter(|n| *n > 0).map(u64::from)
}

/// The minute a token cap covers.
pub(crate) const MINUTE: Duration = Duration::from_secs(60);

/// Waits shorter than this pass without a word in the feed.
const SAY_WAIT: Duration = Duration::from_secs(2);

/// What the feed says while a request waits for its backend's request limit.
fn waiting_requests(backend: &str, wait: Duration) -> String {
    format!("Waiting {} s before the next request to {backend}, to stay within its requests-per-minute limit…", wait.as_secs_f64().ceil() as u64)
}

/// What the feed says while a request waits for its backend's token limit.
fn waiting_tokens(backend: &str, wait: Duration) -> String {
    format!("Waiting {} s before the next request to {backend}, to stay within its tokens-per-minute limit…", wait.as_secs_f64().ceil() as u64)
}

fn reported_tokens(usage: &Usage) -> u64 {
    usage.input_tokens.saturating_add(usage.output_tokens).saturating_add(usage.cache_read_tokens).saturating_add(usage.cache_write_tokens)
}

/// When a request may start so tokens reported inside `window` stay under `cap`.
fn ready_at(spends: &[(Instant, u64)], cap: u64, now: Instant, window: Duration) -> Instant {
    let mut recent: Vec<(Instant, u64)> = spends.iter().copied().filter(|(t, _)| now.saturating_duration_since(*t) < window).collect();
    recent.sort_by_key(|(t, _)| *t);
    let sum = recent.iter().fold(0u64, |acc, (_, n)| acc.saturating_add(*n));
    if sum < cap {
        return now;
    }
    let mut dropped = 0u64;
    let mut ready = now;
    for (t, n) in recent {
        dropped = dropped.saturating_add(n);
        ready = t.checked_add(window).unwrap_or(t);
        if sum.saturating_sub(dropped) < cap {
            return ready;
        }
    }
    ready
}

enum Hold {
    Requests,
    Tokens,
}

/// When this request may start, and when the one after it may. A request gap is counted from
/// that start once a token hold is included, so requests waiting on the same tokens don't share
/// one start. With no token cap, requests still queue a gap apart. With no gap, only the token
/// hold applies. The token limit waits out tokens already reported.
fn place(slot: &mut Slot, now: Instant, gap: Duration, cap: Option<u64>, window: Duration) -> (Instant, Option<Hold>) {
    slot.spends.retain(|(t, _)| now.saturating_duration_since(*t) < window);
    let mut at = now;
    let mut hold = None;
    if !gap.is_zero() {
        let mut rpm = now;
        if let Some(t) = slot.next {
            rpm = rpm.max(t);
        }
        if let Some(t) = slot.not_before {
            rpm = rpm.max(t);
        }
        if rpm > now {
            at = rpm;
            hold = Some(Hold::Requests);
        }
    }
    if let Some(cap) = cap {
        let tpm = ready_at(&slot.spends, cap, now, window);
        if tpm > at {
            at = tpm;
            hold = Some(Hold::Tokens);
        }
    }
    if !gap.is_zero() {
        slot.next = Some(at.checked_add(gap).unwrap_or(at));
    }
    (at, hold)
}

/// Book this request's place and the time it may start.
fn book(backend: &str, gap: Duration, cap: Option<u64>, window: Duration) -> (Instant, Option<Hold>) {
    let mut slots = SLOTS.lock().unwrap_or_else(PoisonError::into_inner);
    let slot = slots.entry(backend.to_string()).or_insert(empty_slot());
    place(slot, Instant::now(), gap, cap, window)
}

fn empty_slot() -> Slot {
    Slot { next: None, not_before: None, spends: Vec::new() }
}

/// Count the gap from a request's actual start, so a later booking moves with a start that
/// slipped past the time it had booked.
fn note_start(slot: &mut Slot, started: Instant, gap: Duration) {
    if gap.is_zero() {
        return;
    }
    let spaced = started.checked_add(gap).unwrap_or(started);
    slot.not_before = Some(slot.not_before.map_or(spaced, |t| t.max(spaced)));
    slot.next = Some(slot.next.map_or(spaced, |t| t.max(spaced)));
}

/// Look again just before a request starts. Tokens recorded while it waited can push the start
/// out; once enough of them leave the window, the caller looks once more. Starting records the
/// gap from this instant.
fn check_again(slot: &mut Slot, now: Instant, gap: Duration, cap: Option<u64>, window: Duration) -> Result<(), (Instant, Hold)> {
    let mut at = now;
    let mut hold = None;
    if !gap.is_zero()
        && let Some(floor) = slot.not_before
        && floor > at
    {
        at = floor;
        hold = Some(Hold::Requests);
    }
    if let Some(cap) = cap {
        let ready = ready_at(&slot.spends, cap, now, window);
        if ready > at {
            at = ready;
            hold = Some(Hold::Tokens);
        }
    }
    if let Some(why) = hold {
        return Err((at, why));
    }
    note_start(slot, now, gap);
    Ok(())
}

fn check_backend(backend: &str, now: Instant, gap: Duration, cap: Option<u64>, window: Duration) -> Result<(), (Instant, Hold)> {
    let mut slots = SLOTS.lock().unwrap_or_else(PoisonError::into_inner);
    let slot = slots.entry(backend.to_string()).or_insert(empty_slot());
    check_again(slot, now, gap, cap, window)
}

fn remember(backend: &str, tokens: u64, window: Duration) {
    if tokens == 0 {
        return;
    }
    let mut slots = SLOTS.lock().unwrap_or_else(PoisonError::into_inner);
    let slot = slots.entry(backend.to_string()).or_insert(empty_slot());
    let now = Instant::now();
    slot.spends.retain(|(t, _)| now.saturating_duration_since(*t) < window);
    slot.spends.push((now, tokens));
}

/// A model whose requests keep to a request gap and, when set, a token cap.
pub(crate) struct Paced {
    pub inner: Box<dyn ChatModel>,
    pub backend: String,
    /// Wait between the starts of requests. Zero means they are not spaced.
    pub gap: Duration,
    /// Most tokens reported in `window`. None means token use is not capped.
    pub tokens_per_minute: Option<u64>,
    /// How long a reported token spend counts. The app uses one minute.
    pub window: Duration,
}

impl ChatModel for Paced {
    fn turn(&mut self, req: &TurnRequest<'_>, on_delta: &mut dyn FnMut(Delta), stop: &Stop) -> Result<TurnResult, ToolError> {
        let (mut at, mut hold) = book(&self.backend, self.gap, self.tokens_per_minute, self.window);
        // A booked start can be too early once a turn reports tokens while this request waits.
        // Each pass waits, then looks again, until the window is clear or the person stops.
        loop {
            // A wait the person would notice is said in the feed, so a paced build doesn't look stuck (#668).
            let wait = at.saturating_duration_since(Instant::now());
            if wait >= SAY_WAIT {
                let text = match hold {
                    Some(Hold::Tokens) => waiting_tokens(&self.backend, wait),
                    _ => waiting_requests(&self.backend, wait),
                };
                on_delta(Delta::Status(text));
            }
            // A stop ends the wait; the model itself then answers it as it does any stopped turn.
            while !stop.is_stopped()
                && let Some(left) = at.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())
            {
                std::thread::sleep(left.min(Duration::from_millis(100)));
            }
            if stop.is_stopped() {
                break;
            }
            match check_backend(&self.backend, Instant::now(), self.gap, self.tokens_per_minute, self.window) {
                Ok(()) => break,
                Err((later, why)) => {
                    at = later;
                    hold = Some(why);
                }
            }
        }
        let result = self.inner.turn(req, on_delta, stop)?;
        if self.tokens_per_minute.is_some() {
            remember(&self.backend, reported_tokens(&result.usage), self.window);
        }
        Ok(result)
    }

    fn model(&self) -> String {
        self.inner.model()
    }

    fn context_window(&self) -> Option<crate::window::Window> {
        self.inner.context_window()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Effort;

    struct Refuses;

    impl ChatModel for Refuses {
        fn turn(&mut self, _: &TurnRequest<'_>, _: &mut dyn FnMut(Delta), _: &Stop) -> Result<TurnResult, ToolError> {
            Err(ToolError::internal("asked"))
        }

        fn model(&self) -> String {
            "m".into()
        }

        fn context_window(&self) -> Option<crate::window::Window> {
            Some(crate::window::Window { tokens: 32_768, source: "test" })
        }
    }

    /// Send one request; what it said in the feed while it waited.
    fn ask(backend: &str, gap: Duration, stop: &Stop) -> Vec<String> {
        let mut paced = Paced { inner: Box::new(Refuses), backend: backend.into(), gap, tokens_per_minute: None, window: MINUTE };
        assert_eq!(paced.model(), "m");
        let req = TurnRequest { system: "", messages: &[], tools: &[], effort: Effort::Low, max_tokens: 1 };
        let mut said = Vec::new();
        let mut on_delta = |d| {
            if let Delta::Status(text) = d {
                said.push(text);
            }
        };
        assert_eq!(paced.turn(&req, &mut on_delta, stop).unwrap_err().message, "asked", "the request is still sent");
        said
    }

    /// #668: a request held back for its rate limit says so in the feed; one sent at once says nothing.
    #[test]
    fn a_wait_for_the_limit_is_said() {
        assert!(ask("pace-test-said", Duration::from_secs(60), &Stop::default()).is_empty(), "the first goes at once");
        let stop = Stop::default();
        stop.stop();
        assert_eq!(
            ask("pace-test-said", Duration::from_secs(60), &stop),
            ["Waiting 60 s before the next request to pace-test-said, to stay within its requests-per-minute limit…"]
        );
        assert!(ask("pace-test-short", Duration::from_millis(500), &Stop::default()).is_empty());
        assert!(ask("pace-test-short", Duration::from_millis(500), &Stop::default()).is_empty(), "half a second isn't worth a line");
    }

    #[test]
    fn the_servers_window_is_still_read_through_the_pacing() {
        let paced = Paced { inner: Box::new(Refuses), backend: "window".into(), gap: Duration::from_secs(60), tokens_per_minute: None, window: MINUTE };
        assert_eq!(paced.context_window().map(|w| w.tokens), Some(32_768));
    }

    #[test]
    fn a_rate_becomes_a_gap() {
        assert_eq!(gap(None), None);
        assert_eq!(gap(Some(0)), None);
        assert_eq!(gap(Some(120)), Some(Duration::from_millis(500)));
        assert_eq!(gap(Some(1)), Some(Duration::from_secs(60)));
    }

    #[test]
    fn requests_to_one_backend_start_a_gap_apart() {
        let gap = Duration::from_millis(150);
        let start = Instant::now();
        // Separate conversations build separate models: the backend's name is what they share.
        for _ in 0..3 {
            ask("pace-test-spaced", gap, &Stop::default());
        }
        assert!(start.elapsed() >= gap * 2, "three requests took {:?}", start.elapsed());
        let other = Instant::now();
        ask("pace-test-other", gap, &Stop::default());
        assert!(other.elapsed() < gap, "another backend doesn't wait");
    }

    #[test]
    fn a_stop_ends_the_wait() {
        let stop = Stop::default();
        ask("pace-test-stopped", Duration::from_secs(60), &stop);
        stop.stop();
        let start = Instant::now();
        ask("pace-test-stopped", Duration::from_secs(60), &stop);
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    /// A turn that reports `tokens` and nothing else.
    struct Spends(u64);

    impl ChatModel for Spends {
        fn turn(&mut self, _: &TurnRequest<'_>, _: &mut dyn FnMut(Delta), _: &Stop) -> Result<TurnResult, ToolError> {
            Ok(TurnResult {
                message: crate::model::Msg { role: crate::model::Speaker::Assistant, blocks: Vec::new() },
                stop: crate::model::StopReason::EndTurn,
                usage: Usage { input_tokens: self.0, ..Usage::default() },
                model: "m".into(),
                follow_up: None,
            })
        }

        fn model(&self) -> String {
            "m".into()
        }

        fn context_window(&self) -> Option<crate::window::Window> {
            None
        }
    }

    fn spend(backend: &str, tokens: u64, cap: u64, window: Duration, stop: &Stop) -> (Duration, Vec<String>) {
        let mut paced = Paced { inner: Box::new(Spends(tokens)), backend: backend.into(), gap: Duration::ZERO, tokens_per_minute: Some(cap), window };
        let req = TurnRequest { system: "", messages: &[], tools: &[], effort: Effort::Low, max_tokens: 1 };
        let mut said = Vec::new();
        let start = Instant::now();
        let mut on_delta = |d| {
            if let Delta::Status(text) = d {
                said.push(text);
            }
        };
        paced.turn(&req, &mut on_delta, stop).expect("the request is sent");
        (start.elapsed(), said)
    }

    /// #668: once reported tokens fill the window, a later request waits until that spend ages
    /// out. The wait is whatever remains of the original window, not a fresh one from now.
    #[test]
    fn a_spent_token_budget_waits_until_the_window_frees() {
        let window = Duration::from_secs(60);
        let spent = Instant::now();
        let mut slot = Slot { next: None, not_before: None, spends: vec![(spent, 100)] };
        let later = spent + window / 3;
        let (at, hold) = place(&mut slot, later, Duration::ZERO, Some(100), window);
        let deadline = spent.checked_add(window).unwrap_or(spent);
        assert!(at >= deadline, "it waits until the original spend ages out");
        assert!(at.saturating_duration_since(later) < window, "the wait is what remains, not a fresh window");
        assert!(matches!(hold, Some(Hold::Tokens)));
        // A turn that reports no tokens does not spend the budget.
        remember("pace-test-tpm-quiet", 0, window);
        let (quiet, quiet_hold) = book("pace-test-tpm-quiet", Duration::ZERO, Some(1), window);
        assert!(quiet <= Instant::now() && quiet_hold.is_none(), "unreported tokens are not a spend");
        // Another backend does not wait on this one's tokens.
        remember("pace-test-tpm", 100, window);
        let (other, other_hold) = book("pace-test-tpm-other", Duration::ZERO, Some(1), window);
        assert!(other <= Instant::now() && other_hold.is_none(), "another backend doesn't wait");
    }

    /// A full token budget must not let queued requests start together. Their starts stay at
    /// least the request gap apart, and neither starts before the token hold ends.
    #[test]
    fn queued_requests_stay_a_gap_apart_after_a_token_hold() {
        let window = Duration::from_secs(60);
        let gap = Duration::from_secs(1);
        let spent = Instant::now();
        let mut slot = Slot { next: None, not_before: None, spends: vec![(spent, 100)] };
        let (first, _) = place(&mut slot, spent + gap, gap, Some(100), window);
        let (second, _) = place(&mut slot, spent + gap + gap, gap, Some(100), window);
        let deadline = spent.checked_add(window).unwrap_or(spent);
        assert!(first >= deadline, "the token hold still applies");
        assert!(second >= deadline, "the later request waits out the same tokens");
        assert!(second.saturating_duration_since(first) >= gap, "they start at least a gap apart once the hold ends");
    }

    /// Tokens reported after a request has booked its place still hold it. The next booking then
    /// takes its gap from the later actual start.
    #[test]
    fn a_queued_request_rechecks_tokens_reported_after_it_booked() {
        let window = Duration::from_secs(60);
        let gap = Duration::from_secs(10);
        let cap = 100;
        let t0 = Instant::now();
        let mut slot = Slot { next: None, not_before: None, spends: vec![(t0, cap)] };
        let (a_at, _) = place(&mut slot, t0, gap, Some(cap), window);
        let (b_at, _) = place(&mut slot, t0, gap, Some(cap), window);
        assert!(b_at.saturating_duration_since(a_at) >= gap, "B is queued a gap after A");
        // A starts when it booked, once the earlier spend has left the window, and reports a full cap.
        assert!(matches!(check_again(&mut slot, a_at, gap, Some(cap), window), Ok(())), "A starts at its booked time");
        let reported = a_at + Duration::from_secs(1);
        assert!(reported < b_at && b_at.saturating_duration_since(reported) < window, "the new spend is still in the window at B's booked start");
        slot.spends.push((reported, cap));
        let (b_actual, b_hold) = match check_again(&mut slot, b_at, gap, Some(cap), window) {
            Err(wait) => wait,
            Ok(()) => panic!("B starts while tokens reported after it booked still fill the cap"),
        };
        let deadline = reported.checked_add(window).unwrap_or(reported);
        assert!(b_actual >= deadline, "B waits until that spend leaves the window");
        assert!(b_actual > b_at, "that is later than the start B booked");
        assert!(matches!(b_hold, Hold::Tokens), "the token limit is what holds B");
        assert!(b_actual.saturating_duration_since(b_at) >= SAY_WAIT, "a wait this long is said in the feed");
        assert!(matches!(check_again(&mut slot, b_actual, gap, Some(cap), window), Ok(())), "B starts once the spend has left the window");
        let (later, _) = place(&mut slot, b_actual, gap, Some(cap), window);
        assert!(later.saturating_duration_since(b_actual) >= gap, "a later booking is a gap after the actual start");
    }

    /// A wait long enough to notice names the token limit, as a request wait names its limit.
    #[test]
    fn a_wait_for_the_token_limit_is_said() {
        remember("pace-test-tpm-said", 100, MINUTE);
        let stop = Stop::default();
        stop.stop();
        let (elapsed, said) = spend("pace-test-tpm-said", 1, 100, MINUTE, &stop);
        assert!(elapsed < Duration::from_secs(5), "a stop ends the wait");
        assert_eq!(said, ["Waiting 60 s before the next request to pace-test-tpm-said, to stay within its tokens-per-minute limit…"]);
    }
}
