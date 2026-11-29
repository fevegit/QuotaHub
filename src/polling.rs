//! Optional adaptive polling. Never infer quota from inactivity.
use std::time::{Duration, Instant};
pub const IDLE_MS: u32 = 300_000;
pub const IDLE_INTERVAL: u64 = 300;

/// Unknown idle state, an open panel or an imminent reset must keep normal polling.
pub fn interval(base: u64, enabled: bool, idle_ms: Option<u32>, panel_open: bool, near_reset: bool) -> u64 {
    if enabled && !panel_open && !near_reset && idle_ms.is_some_and(|n| n >= IDLE_MS) {
        base.max(IDLE_INTERVAL)
    } else { base }
}

/// Recompute on a mode change only, without postponing an already-due/manual read
/// or cancelling a failure backoff. On return to active mode, refresh immediately
/// unless the caller reports a pending/completed read.
pub fn deadline(now: Instant, next: Instant, last: Option<Instant>, old: u64, new: u64, blocked: bool) -> Instant {
    if old == new || blocked || next <= now { return next; }
    let Some(last) = last else { return next; };
    let due = last + Duration::from_secs(new);
    if new < old { now } else { due.max(now) }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn idle_is_opt_in_and_active_never_slows() {
        assert_eq!(interval(60,false,Some(IDLE_MS),false,false),60);
        assert_eq!(interval(60,true,Some(IDLE_MS-1),false,false),60);
        assert_eq!(interval(60,true,Some(IDLE_MS),false,false),300);
        assert_eq!(interval(300,true,Some(IDLE_MS),false,false),300);
        assert_eq!(interval(30,true,None,false,false),30);
    }
    #[test] fn panel_and_reset_keep_normal_cadence() {
        assert_eq!(interval(60,true,Some(IDLE_MS),true,false),60);
        assert_eq!(interval(60,true,Some(IDLE_MS),false,true),60);
    }
    #[test] fn transition_preserves_due_reads_and_backoff() {
        let now=Instant::now(); let last=now-Duration::from_secs(30);
        let next=now+Duration::from_secs(30);
        assert_eq!(deadline(now,next,Some(last),60,300,false),last+Duration::from_secs(300));
        assert_eq!(deadline(now,now,Some(last),60,300,false),now);
        assert_eq!(deadline(now,next,Some(last),60,300,true),next);
        assert_eq!(deadline(now,next,None,60,300,false),next);
        assert_eq!(deadline(now,next,Some(last),300,60,false),now);
    }
}
