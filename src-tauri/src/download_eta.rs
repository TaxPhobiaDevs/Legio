use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

const WINDOW: Duration = Duration::from_secs(30);
/// Less history than this says little, so the instant speed stands in.
const MIN_HISTORY: Duration = Duration::from_secs(5);
/// Samples further apart than this (for example after sleep) reset the window.
const MAX_GAP: Duration = Duration::from_secs(15);

/// Computes a smoothed transfer rate and remaining seconds over a rolling 30s window.
#[derive(Default)]
pub(crate) struct EtaMeter {
    samples: VecDeque<(Instant, u64)>,
}

impl EtaMeter {
    pub(crate) fn update(&mut self, bytes: u64, total: u64) -> (u64, Option<u64>) {
        self.update_at(Instant::now(), bytes, total)
    }

    fn update_at(&mut self, now: Instant, bytes: u64, total: u64) -> (u64, Option<u64>) {
        let should_reset = self.samples.back().is_some_and(|(previous_at, previous)| {
            bytes < *previous || now.saturating_duration_since(*previous_at) > MAX_GAP
        });
        if should_reset {
            self.samples.clear();
        }
        let instant_speed = self
            .samples
            .back()
            .and_then(|(previous_at, previous)| {
                let elapsed = now.saturating_duration_since(*previous_at).as_secs_f64();
                (elapsed > 0.0).then(|| bytes.saturating_sub(*previous) as f64 / elapsed)
            })
            .unwrap_or(0.0);
        self.samples.push_back((now, bytes));
        // Keep one sample as old as the window so the history spans the full window.
        while self.samples.len() > 2 && now.saturating_duration_since(self.samples[1].0) >= WINDOW {
            self.samples.pop_front();
        }
        let Some((first_at, first_bytes)) = self.samples.front().copied() else {
            return (0, None);
        };
        let history = now.saturating_duration_since(first_at);
        let speed = if history < MIN_HISTORY {
            instant_speed
        } else {
            bytes.saturating_sub(first_bytes) as f64 / history.as_secs_f64()
        };
        let speed_bps = speed.max(0.0) as u64;
        let remaining = total.saturating_sub(bytes);
        let eta = (remaining > 0 && speed_bps > 0).then(|| remaining.div_ceil(speed_bps));
        (speed_bps, eta)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn averages_bursts_over_the_rolling_window() {
        let mut meter = EtaMeter::default();
        let start = Instant::now();
        let mut last = (0, None);
        for step in 0..20u64 {
            // Alternating 20 MB bursts every 2s average to 5 MB/s.
            let bytes = (step / 2) * 20_000_000;
            last = meter.update_at(start + Duration::from_secs(step * 2), bytes, 300_000_000);
        }
        let (speed, eta) = last;
        assert!((speed as f64 - 5_000_000.0).abs() < 600_000.0, "{speed}");
        assert!(eta.is_some());
    }

    #[test]
    fn resets_after_gap_or_backward_bytes() {
        let mut meter = EtaMeter::default();
        let start = Instant::now();
        meter.update_at(start, 0, 1000);
        meter.update_at(start + Duration::from_secs(6), 600, 1000);
        // After a long gap (e.g. sleep) the history is cleared.
        let (speed, eta) = meter.update_at(start + Duration::from_secs(60), 700, 1000);
        assert_eq!((speed, eta), (0, None));
        // Restarting from zero also clears history.
        let (speed, eta) = meter.update_at(start + Duration::from_secs(62), 0, 1000);
        assert_eq!((speed, eta), (0, None));
    }

    #[test]
    fn reports_none_eta_when_stalled_or_complete() {
        let mut meter = EtaMeter::default();
        let start = Instant::now();
        meter.update_at(start, 500, 1000);
        assert_eq!(
            meter.update_at(start + Duration::from_secs(10), 500, 1000),
            (0, None)
        );
        assert_eq!(
            meter
                .update_at(start + Duration::from_secs(12), 1000, 1000)
                .1,
            None
        );
    }
}
