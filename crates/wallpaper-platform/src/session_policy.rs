use std::collections::{BTreeMap, BTreeSet};
use wallpaper_format::MultiMonitorMode;

/// Screen-space rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl DisplayRect {
    pub fn right(self) -> i64 {
        i64::from(self.x) + i64::from(self.width)
    }

    pub fn bottom(self) -> i64 {
        i64::from(self.y) + i64::from(self.height)
    }

    pub fn covers(self, target: Self) -> bool {
        self.width > 0
            && self.height > 0
            && target.width > 0
            && target.height > 0
            && i64::from(self.x) <= i64::from(target.x)
            && i64::from(self.y) <= i64::from(target.y)
            && self.right() >= target.right()
            && self.bottom() >= target.bottom()
    }

    pub fn union_all(rects: &[Self]) -> Option<Self> {
        let mut iter = rects
            .iter()
            .copied()
            .filter(|r| r.width > 0 && r.height > 0);
        let first = iter.next()?;
        let mut min_x = i64::from(first.x);
        let mut min_y = i64::from(first.y);
        let mut max_r = first.right();
        let mut max_b = first.bottom();
        for rect in iter {
            min_x = min_x.min(i64::from(rect.x));
            min_y = min_y.min(i64::from(rect.y));
            max_r = max_r.max(rect.right());
            max_b = max_b.max(rect.bottom());
        }
        let x = i32::try_from(min_x).ok()?;
        let y = i32::try_from(min_y).ok()?;
        let width = u32::try_from(max_r - min_x).ok()?;
        let height = u32::try_from(max_b - min_y).ok()?;
        Some(Self {
            x,
            y,
            width,
            height,
        })
    }
}

/// Physical monitor descriptor collected from the host OS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorInfo {
    pub id: String,
    pub primary: bool,
    pub bounds: DisplayRect,
    pub work_area: DisplayRect,
}

/// Owned wallpaper rendering target derived from monitor topology and `MultiMonitorMode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionTarget {
    pub target_id: String,
    pub bounds: DisplayRect,
    pub monitor_ids: Vec<String>,
}

/// Computes owned session targets for the active `MultiMonitorMode`.
pub fn compute_session_targets(
    monitors: &[MonitorInfo],
    mode: MultiMonitorMode,
) -> Vec<SessionTarget> {
    if monitors.is_empty() {
        return Vec::new();
    }
    match mode {
        MultiMonitorMode::Repeat => monitors
            .iter()
            .filter(|m| m.bounds.width > 0 && m.bounds.height > 0)
            .map(|m| SessionTarget {
                target_id: m.id.clone(),
                bounds: m.bounds,
                monitor_ids: vec![m.id.clone()],
            })
            .collect(),
        MultiMonitorMode::Span => {
            let rects: Vec<DisplayRect> = monitors.iter().map(|m| m.bounds).collect();
            let Some(bounds) = DisplayRect::union_all(&rects) else {
                return Vec::new();
            };
            let monitor_ids = monitors
                .iter()
                .filter(|m| m.bounds.width > 0 && m.bounds.height > 0)
                .map(|m| m.id.clone())
                .collect();
            vec![SessionTarget {
                target_id: "span".to_owned(),
                bounds,
                monitor_ids,
            }]
        }
    }
}

/// Snapshot of an unrelated foreground window for fullscreen occlusion checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForegroundWindowInfo {
    pub bounds: DisplayRect,
    pub is_fullscreen_candidate: bool,
}

/// Returns the set of monitor IDs completely covered by an unrelated fullscreen candidate window.
pub fn detect_occluded_monitors(
    monitors: &[MonitorInfo],
    foreground: Option<&ForegroundWindowInfo>,
) -> BTreeSet<String> {
    let mut occluded = BTreeSet::new();
    let Some(fg) = foreground.filter(|fg| fg.is_fullscreen_candidate) else {
        return occluded;
    };
    for monitor in monitors {
        if fg.bounds.covers(monitor.bounds) {
            occluded.insert(monitor.id.clone());
        }
    }
    occluded
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionLifecycleSignal {
    SessionLocked(bool),
    DisplayOff(bool),
    SystemSuspended(bool),
    FullscreenOccluded(BTreeSet<String>),
    MonitorsChanged(Vec<MonitorInfo>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionAction {
    Continue,
    Pause,
    Resume,
    RecoverSession,
    RebuildTopology,
}

/// Coordinates multi-monitor ownership, pause states, and suspend/resume recovery.
#[derive(Debug, Clone)]
pub struct SessionController {
    mode: MultiMonitorMode,
    monitors: Vec<MonitorInfo>,
    targets: Vec<SessionTarget>,
    locked: bool,
    display_off: bool,
    suspended: bool,
    occluded_monitors: BTreeSet<String>,
    cache_epoch: u64,
    recovery_count: u64,
}

impl SessionController {
    pub fn new(mode: MultiMonitorMode, monitors: Vec<MonitorInfo>) -> Self {
        let targets = compute_session_targets(&monitors, mode);
        Self {
            mode,
            monitors,
            targets,
            locked: false,
            display_off: false,
            suspended: false,
            occluded_monitors: BTreeSet::new(),
            cache_epoch: 1,
            recovery_count: 0,
        }
    }

    pub fn mode(&self) -> MultiMonitorMode {
        self.mode
    }

    pub fn monitors(&self) -> &[MonitorInfo] {
        &self.monitors
    }

    pub fn targets(&self) -> &[SessionTarget] {
        &self.targets
    }

    pub fn cache_epoch(&self) -> u64 {
        self.cache_epoch
    }

    pub fn recovery_count(&self) -> u64 {
        self.recovery_count
    }

    pub fn is_globally_paused(&self) -> bool {
        self.locked || self.display_off || self.suspended
    }

    pub fn set_mode(&mut self, mode: MultiMonitorMode) -> SessionAction {
        if self.mode == mode {
            return SessionAction::Continue;
        }
        self.mode = mode;
        self.targets = compute_session_targets(&self.monitors, self.mode);
        self.cache_epoch = self.cache_epoch.saturating_add(1);
        SessionAction::RebuildTopology
    }

    pub fn apply(&mut self, signal: SessionLifecycleSignal) -> SessionAction {
        let was_paused = self.is_globally_paused();
        match signal {
            SessionLifecycleSignal::SessionLocked(locked) => {
                self.locked = locked;
                self.transition_pause_action(was_paused)
            }
            SessionLifecycleSignal::DisplayOff(off) => {
                self.display_off = off;
                self.transition_pause_action(was_paused)
            }
            SessionLifecycleSignal::SystemSuspended(suspended) => {
                let was_suspended = self.suspended;
                self.suspended = suspended;
                if suspended {
                    SessionAction::Pause
                } else if was_suspended {
                    self.recovery_count = self.recovery_count.saturating_add(1);
                    self.cache_epoch = self.cache_epoch.saturating_add(1);
                    SessionAction::RecoverSession
                } else {
                    self.transition_pause_action(was_paused)
                }
            }
            SessionLifecycleSignal::FullscreenOccluded(occluded) => {
                self.occluded_monitors = occluded;
                SessionAction::Continue
            }
            SessionLifecycleSignal::MonitorsChanged(monitors) => {
                if self.monitors == monitors {
                    return SessionAction::Continue;
                }
                self.monitors = monitors;
                self.targets = compute_session_targets(&self.monitors, self.mode);
                self.cache_epoch = self.cache_epoch.saturating_add(1);
                SessionAction::RebuildTopology
            }
        }
    }

    pub fn should_render_target(&self, target_id: &str) -> bool {
        if self.is_globally_paused() {
            return false;
        }
        let Some(target) = self.targets.iter().find(|t| t.target_id == target_id) else {
            return false;
        };
        match self.mode {
            MultiMonitorMode::Repeat => !self.occluded_monitors.contains(target_id),
            MultiMonitorMode::Span => {
                !target.monitor_ids.is_empty()
                    && !target
                        .monitor_ids
                        .iter()
                        .all(|id| self.occluded_monitors.contains(id))
            }
        }
    }

    pub fn active_targets(&self) -> impl Iterator<Item = &SessionTarget> {
        self.targets
            .iter()
            .filter(|target| self.should_render_target(&target.target_id))
    }

    fn transition_pause_action(&self, was_paused: bool) -> SessionAction {
        let is_paused = self.is_globally_paused();
        match (was_paused, is_paused) {
            (false, true) => SessionAction::Pause,
            (true, false) => SessionAction::Resume,
            _ => SessionAction::Continue,
        }
    }
}

/// Bounded per-target session cache keyed by `target_id` and `cache_epoch`.
#[derive(Debug, Clone)]
pub struct SessionCache<T> {
    epoch: u64,
    max_entries: usize,
    entries: BTreeMap<String, T>,
    hits: u64,
    evictions: u64,
}

impl<T> SessionCache<T> {
    pub fn new(max_entries: usize, epoch: u64) -> Self {
        Self {
            epoch,
            max_entries: max_entries.max(1),
            entries: BTreeMap::new(),
            hits: 0,
            evictions: 0,
        }
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn hits(&self) -> u64 {
        self.hits
    }

    pub fn evictions(&self) -> u64 {
        self.evictions
    }

    pub fn sync_epoch(&mut self, epoch: u64) {
        if self.epoch != epoch {
            self.entries.clear();
            self.epoch = epoch;
        }
    }

    pub fn get(&mut self, target_id: &str) -> Option<&T> {
        if let Some(value) = self.entries.get(target_id) {
            self.hits = self.hits.saturating_add(1);
            Some(value)
        } else {
            None
        }
    }

    pub fn insert(&mut self, target_id: String, value: T) {
        if !self.entries.contains_key(&target_id)
            && self.entries.len() >= self.max_entries
            && let Some(first_key) = self.entries.keys().next().cloned()
        {
            self.entries.remove(&first_key);
            self.evictions = self.evictions.saturating_add(1);
        }
        self.entries.insert(target_id, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn six_monitors_2560x1440() -> Vec<MonitorInfo> {
        (0..6)
            .map(|i| MonitorInfo {
                id: format!("DISPLAY{}", i + 1),
                primary: i == 0,
                bounds: DisplayRect {
                    x: i * 2560,
                    y: 0,
                    width: 2560,
                    height: 1440,
                },
                work_area: DisplayRect {
                    x: i * 2560,
                    y: 0,
                    width: 2560,
                    height: 1400,
                },
            })
            .collect()
    }

    #[test]
    fn computes_repeat_and_span_targets_across_six_monitors() {
        let monitors = six_monitors_2560x1440();
        let repeat = compute_session_targets(&monitors, MultiMonitorMode::Repeat);
        assert_eq!(repeat.len(), 6);
        assert_eq!(repeat[5].bounds.x, 5 * 2560);

        let span = compute_session_targets(&monitors, MultiMonitorMode::Span);
        assert_eq!(span.len(), 1);
        assert_eq!(
            span[0].bounds,
            DisplayRect {
                x: 0,
                y: 0,
                width: 15_360,
                height: 1440
            }
        );
        assert_eq!(span[0].monitor_ids.len(), 6);
    }

    #[test]
    fn fullscreen_occlusion_pauses_only_covered_monitor_in_repeat_mode() {
        let monitors = six_monitors_2560x1440();
        let mut controller = SessionController::new(MultiMonitorMode::Repeat, monitors.clone());
        let fg = ForegroundWindowInfo {
            bounds: monitors[1].bounds,
            is_fullscreen_candidate: true,
        };
        let occluded = detect_occluded_monitors(&monitors, Some(&fg));
        controller.apply(SessionLifecycleSignal::FullscreenOccluded(occluded));

        assert!(controller.should_render_target("DISPLAY1"));
        assert!(!controller.should_render_target("DISPLAY2"));
        assert_eq!(controller.active_targets().count(), 5);
    }

    #[test]
    fn lock_display_off_and_suspend_resume_drive_recovery_and_cache_invalidation() {
        let monitors = six_monitors_2560x1440();
        let mut controller = SessionController::new(MultiMonitorMode::Span, monitors);
        let mut cache = SessionCache::new(4, controller.cache_epoch());
        cache.insert("span".to_owned(), "compiled-scene-v1");
        assert_eq!(cache.get("span"), Some(&"compiled-scene-v1"));
        assert_eq!(cache.hits(), 1);

        assert_eq!(
            controller.apply(SessionLifecycleSignal::SessionLocked(true)),
            SessionAction::Pause
        );
        assert!(!controller.should_render_target("span"));
        assert_eq!(
            controller.apply(SessionLifecycleSignal::DisplayOff(true)),
            SessionAction::Continue
        );
        assert_eq!(
            controller.apply(SessionLifecycleSignal::SessionLocked(false)),
            SessionAction::Continue
        );
        assert!(controller.is_globally_paused());
        assert_eq!(
            controller.apply(SessionLifecycleSignal::DisplayOff(false)),
            SessionAction::Resume
        );
        assert!(!controller.is_globally_paused());

        assert_eq!(
            controller.apply(SessionLifecycleSignal::SystemSuspended(true)),
            SessionAction::Pause
        );
        assert_eq!(
            controller.apply(SessionLifecycleSignal::SystemSuspended(false)),
            SessionAction::RecoverSession
        );
        assert_eq!(controller.recovery_count(), 1);
        cache.sync_epoch(controller.cache_epoch());
        assert!(cache.is_empty());
    }

    #[test]
    fn session_cache_evicts_when_bounded_capacity_is_reached() {
        let mut cache = SessionCache::new(2, 1);
        cache.insert("DISPLAY1".to_owned(), 1u32);
        cache.insert("DISPLAY2".to_owned(), 2u32);
        cache.insert("DISPLAY3".to_owned(), 3u32);
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.evictions(), 1);
    }

    #[test]
    fn six_monitor_repeat_and_span_preserve_last_accepted_scene_when_budget_exceeded() {
        use wallpaper_format::{BudgetVerdict, ResourceBudget, evaluate_pre_activation};

        let monitors = six_monitors_2560x1440();
        let mut controller = SessionController::new(MultiMonitorMode::Repeat, monitors);
        let mut cache = SessionCache::new(8, controller.cache_epoch());
        cache.insert("shared-scene".to_owned(), "accepted-scene-v1");

        // Switch to 15,360 x 1440 panorama Span mode.
        assert_eq!(
            controller.set_mode(MultiMonitorMode::Span),
            SessionAction::RebuildTopology
        );
        assert_eq!(controller.targets()[0].bounds.width, 15_360);
        assert_eq!(controller.targets()[0].bounds.height, 1440);

        // Tighter 64 MiB decoded budget rejects 84.375 MiB panorama activation without
        // clearing or pausing the already-accepted session controller.
        let tight_budget = ResourceBudget {
            max_decoded_image_bytes: 64 * 1024 * 1024,
            ..Default::default()
        };
        let panorama_bytes = 15_360usize * 1440 * 4;
        let estimate = evaluate_pre_activation(
            panorama_bytes as u64,
            panorama_bytes,
            4,
            15_360,
            &tight_budget,
            4096,
        );
        assert!(estimate.requires_tiling);
        assert!(matches!(estimate.verdict, BudgetVerdict::Exceeded { .. }));
        assert!(!controller.is_globally_paused());
        assert!(controller.should_render_target("span"));
        assert_eq!(cache.get("shared-scene"), Some(&"accepted-scene-v1"));
    }
}
