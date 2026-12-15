//! No paths, environment overrides or plugin readings. Each refresh starts
//! from an empty snapshot so a failed call cannot repeat a previous value.
use reverie_core::projection::somatic::Metric;
use sysinfo::{MemoryRefreshKind, System};

pub(super) fn read(metric: Metric) -> Option<f64> {
    match metric {
        Metric::MemoryUsedRatio => {
            let mut os = System::new().ok()?;
            os.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
            ratio(os.total_memory(), os.available_memory())
        }
    }
}

fn ratio(total: u64, available: u64) -> Option<f64> {
    // Zero availability can also mean that the platform did not return
    // a measurement. Treat the ambiguous case as missing.
    (available > 0 && available <= total).then(|| (total - available) as f64 / total as f64)
}

#[cfg(test)]
mod tests;
