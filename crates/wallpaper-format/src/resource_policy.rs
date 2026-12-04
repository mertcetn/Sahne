use crate::MAX_PACKAGE_BYTES;
use crate::settings::{
    DEFAULT_DECODED_IMAGE_BYTES, MAX_DECODED_IMAGE_BYTES_CAP, MAX_WORKER_CPU_PERCENT,
    MAX_WORKER_MEMORY_MIB, MIN_WORKER_CPU_PERCENT, MIN_WORKER_MEMORY_MIB, ResourceBudget,
};

/// Snapshot of host hardware capabilities used to propose default resource budgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HardwareProfile {
    pub total_ram_mib: u64,
    pub logical_cpus: u32,
    pub max_texture_dimension: u32,
    pub monitor_count: u32,
}

impl Default for HardwareProfile {
    fn default() -> Self {
        Self {
            total_ram_mib: 8192,
            logical_cpus: 4,
            max_texture_dimension: 4096,
            monitor_count: 1,
        }
    }
}

/// Computes hardware-informed `ResourceBudget` defaults within enforceable bounds.
pub fn recommended_budget(profile: &HardwareProfile) -> ResourceBudget {
    let worker_mem = (profile.total_ram_mib / 16).clamp(
        u64::from(MIN_WORKER_MEMORY_MIB),
        u64::from(MAX_WORKER_MEMORY_MIB.min(1024)),
    ) as u32;

    let decoded_image_bytes = if profile.total_ram_mib > 8192 {
        MAX_DECODED_IMAGE_BYTES_CAP
    } else {
        DEFAULT_DECODED_IMAGE_BYTES
    };

    let cpu_percent = if profile.logical_cpus <= 2 { 15 } else { 25 }
        .clamp(MIN_WORKER_CPU_PERCENT, MAX_WORKER_CPU_PERCENT);

    let max_fps = if profile.logical_cpus <= 2 { 30 } else { 60 };

    ResourceBudget {
        max_package_bytes: MAX_PACKAGE_BYTES,
        max_decoded_image_bytes: decoded_image_bytes,
        max_worker_memory_mib: worker_mem,
        max_worker_cpu_percent: cpu_percent,
        max_fps,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetVerdict {
    WithinBudget,
    Exceeded {
        reason: &'static str,
        requested: u64,
        limit: u64,
    },
}

/// Pre-activation estimate shown before activating a wallpaper; budget failures never discard
/// the last accepted scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceEstimate {
    pub installed_bytes: u64,
    pub decoded_image_bytes: usize,
    pub texture_count: usize,
    pub max_image_axis: u32,
    pub requires_tiling: bool,
    pub verdict: BudgetVerdict,
}

/// Evaluates whether a package's estimated resource footprint fits within `budget` and
/// GPU texture limits without modifying or discarding any currently active scene.
pub fn evaluate_pre_activation(
    installed_bytes: u64,
    decoded_image_bytes: usize,
    texture_count: usize,
    max_image_axis: u32,
    budget: &ResourceBudget,
    max_texture_dimension: u32,
) -> ResourceEstimate {
    let requires_tiling = max_image_axis > max_texture_dimension && max_texture_dimension > 0;
    let verdict = if decoded_image_bytes > budget.max_decoded_image_bytes {
        BudgetVerdict::Exceeded {
            reason: "Decoded image memory exceeds maxDecodedImageBytes",
            requested: decoded_image_bytes as u64,
            limit: budget.max_decoded_image_bytes as u64,
        }
    } else if max_texture_dimension == 0 && max_image_axis > 0 {
        BudgetVerdict::Exceeded {
            reason: "GPU texture dimension limit is zero",
            requested: u64::from(max_image_axis),
            limit: 0,
        }
    } else {
        BudgetVerdict::WithinBudget
    };

    ResourceEstimate {
        installed_bytes,
        decoded_image_bytes,
        texture_count,
        max_image_axis,
        requires_tiling,
        verdict,
    }
}

/// Live or sampled playback resource report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceUsageReport {
    pub installed_bytes: u64,
    pub resident_bytes: usize,
    pub decoded_image_bytes: usize,
    pub worker_memory_mib: u32,
    pub gpu_texture_bytes: usize,
    pub active_fps: u16,
}

impl ResourceUsageReport {
    /// Returns `true` when measured runtime usage stays within `budget`.
    pub fn within_budget(&self, budget: &ResourceBudget) -> bool {
        self.decoded_image_bytes <= budget.max_decoded_image_bytes
            && self.worker_memory_mib <= budget.max_worker_memory_mib
            && self.active_fps <= budget.max_fps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_informed_defaults_scale_within_bounds() {
        let low = HardwareProfile {
            total_ram_mib: 2048,
            logical_cpus: 2,
            max_texture_dimension: 4096,
            monitor_count: 1,
        };
        let low_budget = recommended_budget(&low);
        assert!(low_budget.validate().is_ok());
        assert_eq!(low_budget.max_worker_memory_mib, 128);
        assert_eq!(low_budget.max_fps, 30);
        assert_eq!(low_budget.max_worker_cpu_percent, 15);

        let high = HardwareProfile {
            total_ram_mib: 32768,
            logical_cpus: 16,
            max_texture_dimension: 16384,
            monitor_count: 6,
        };
        let high_budget = recommended_budget(&high);
        assert!(high_budget.validate().is_ok());
        assert_eq!(high_budget.max_worker_memory_mib, 1024);
        assert_eq!(
            high_budget.max_decoded_image_bytes,
            MAX_DECODED_IMAGE_BYTES_CAP
        );
        assert_eq!(high_budget.max_fps, 60);
    }

    #[test]
    fn pre_activation_reports_tiling_and_budget_exceeded_cleanly() {
        let budget = ResourceBudget::default();
        let tiled = evaluate_pre_activation(
            2 * 1024 * 1024 * 1024,
            64 * 1024 * 1024,
            4,
            8192,
            &budget,
            4096,
        );
        assert!(tiled.requires_tiling);
        assert_eq!(tiled.verdict, BudgetVerdict::WithinBudget);

        let over = evaluate_pre_activation(
            1024,
            budget.max_decoded_image_bytes + 1,
            1,
            4096,
            &budget,
            4096,
        );
        assert!(matches!(over.verdict, BudgetVerdict::Exceeded { .. }));
    }

    #[test]
    fn resource_usage_report_checks_active_budget() {
        let budget = ResourceBudget::default();
        let report = ResourceUsageReport {
            installed_bytes: 2 * 1024 * 1024 * 1024,
            resident_bytes: 64 * 1024,
            decoded_image_bytes: 32 * 1024 * 1024,
            worker_memory_mib: 256,
            gpu_texture_bytes: 32 * 1024 * 1024,
            active_fps: 60,
        };
        assert!(report.within_budget(&budget));
    }
}
