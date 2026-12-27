use std::time::{Duration, Instant};

pub(super) const INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Sample {
    pub resident: Option<u64>,
    pub peak: Option<u64>,
    cpu: Option<Duration>,
}

#[cfg(windows)]
fn sample() -> Sample {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::{
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            Threading::{GetCurrentProcess, GetProcessTimes},
        },
    };
    fn ticks(t: FILETIME) -> u64 {
        (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
    }
    let mut result = Sample::default();
    let mut counters = PROCESS_MEMORY_COUNTERS::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let [mut start, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: the pseudo-handle is valid for this process and must not be closed.
    // The output buffers are distinct, correctly sized and live through each call.
    unsafe {
        let process = GetCurrentProcess();
        if GetProcessMemoryInfo(process, &mut counters, size) != 0 {
            result.resident = Some(counters.WorkingSetSize as u64);
            result.peak = Some(counters.PeakWorkingSetSize as u64);
        }
        if GetProcessTimes(process, &mut start, &mut end, &mut kernel, &mut user) != 0 {
            let time = ticks(kernel).saturating_add(ticks(user));
            result.cpu = Some(Duration::from_nanos(time.saturating_mul(100)));
        }
    }
    result
}

#[cfg(target_os = "linux")]
fn sample() -> Sample {
    use rustix::time::{ClockId, clock_gettime};
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kib = |key: &str| {
        status
            .lines()
            .find_map(|s| s.strip_prefix(key))?
            .split_whitespace()
            .next()?
            .parse::<u64>()
            .ok()?
            .checked_mul(1024)
    };
    let time = clock_gettime(ClockId::ProcessCPUTime);
    Sample {
        resident: kib("VmRSS:"),
        peak: kib("VmHWM:"),
        cpu: Some(Duration::new(time.tv_sec as u64, time.tv_nsec as u32)),
    }
}

#[derive(Default)]
pub(super) struct Monitor {
    last: Option<(Instant, Sample)>,
    pub percent: Option<f64>,
}

impl Monitor {
    fn record(&mut self, now: Instant, result: Sample, cores: usize) {
        self.percent = self.last.and_then(|(previous, old)| {
            let interval = now.checked_duration_since(previous)?;
            if interval.is_zero() || interval > INTERVAL * 4 {
                return None;
            }
            let used = result.cpu?.checked_sub(old.cpu?)?;
            let percent = 100. * used.as_secs_f64() / interval.as_secs_f64() / cores.max(1) as f64;
            Some(percent.clamp(0., 100.))
        });
        self.last = Some((now, result));
    }

    pub fn refresh(&mut self) -> (Sample, Duration) {
        if let Some((at, previous)) = self.last
            && let Some(delay) = INTERVAL.checked_sub(at.elapsed())
        {
            return (previous, delay);
        }
        let current = sample();
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        self.record(Instant::now(), current, cores);
        (current, INTERVAL)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu_uses_process_time_scaled_to_available_processors_and_ignores_stale_data() {
        let mut m = Monitor::default();
        let at = Instant::now();
        let with_time = |seconds: u64| Sample {
            cpu: Some(Duration::from_secs(seconds)),
            ..Default::default()
        };
        m.record(at, with_time(100), 4);
        assert!(m.percent.is_none());
        m.record(at + INTERVAL, with_time(102), 4);
        assert_eq!(m.percent, Some(50.));
        m.record(at + INTERVAL * 2, with_time(110), 4);
        assert_eq!(m.percent, Some(100.));
        m.record(at + INTERVAL * 3, with_time(100), 4);
        assert!(m.percent.is_none());
        m.record(at + INTERVAL * 12, with_time(103), 4);
        assert!(m.percent.is_none());
    }
    #[test]
    fn process_counters_are_read_and_throttled() {
        let mut m = Monitor::default();
        let (first, delay) = m.refresh();
        assert_eq!(delay, INTERVAL);
        assert!(first.cpu.is_some());
        assert!(first.resident.is_some_and(|size| size > 0));
        assert!(first.peak.is_some_and(|peak| peak > 0));
        let (cached, delay) = m.refresh();
        assert_eq!(cached.cpu, first.cpu);
        assert!(delay <= INTERVAL);
    }
}
