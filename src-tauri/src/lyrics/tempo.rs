//! Millisecond <-> tick conversion over a full tempo map.
//!
//! The TS converted with a single tempo (the first `B` event of a .chart, the first tempo event of a MIDI), so lyrics
//! drifted on every song with a tempo change. This walks every tempo change instead; with one tempo it gives the
//! same ticks as the TS (`Math.round(ms * ticksPerMs)`).

/// The largest tick written. Keeps MIDI delta times within the 4-byte variable-length limit (and .chart ticks sane)
/// whatever offset or tempo a file or the user supplies.
pub const MAX_TICK: u64 = 0x0FFF_FFFF;

/// 120 BPM: the default of both MIDI and .chart files when no tempo is given at tick 0.
pub const DEFAULT_US_PER_QUARTER: f64 = 500_000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Segment {
	tick: u64,
	/// Time of `tick` in milliseconds.
	ms: f64,
	us_per_quarter: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMap {
	/// Ticks per quarter note.
	resolution: f64,
	/// Sorted by tick (and therefore by ms); the first starts at tick 0.
	segments: Vec<Segment>,
}

/// `Math.round`: halves round up.
fn js_round(x: f64) -> f64 {
	(x + 0.5).floor()
}

impl TempoMap {
	/// `resolution` is ticks per quarter note; `changes` are `(tick, microseconds per quarter note)` in any order.
	/// Invalid tempos are ignored; of several changes at one tick the last wins.
	pub fn new(resolution: u32, changes: impl IntoIterator<Item = (u64, f64)>) -> Self {
		let resolution = f64::from(resolution.max(1));
		let mut changes: Vec<(u64, f64)> = changes.into_iter().filter(|(_, us)| us.is_finite() && *us > 0.0).collect();
		changes.sort_by_key(|(tick, _)| *tick);
		let mut segments = vec![Segment { tick: 0, ms: 0.0, us_per_quarter: DEFAULT_US_PER_QUARTER }];
		for (tick, us_per_quarter) in changes {
			let Some(last) = segments.last().copied() else { continue };
			if last.tick == tick {
				if let Some(l) = segments.last_mut() {
					l.us_per_quarter = us_per_quarter;
				}
				continue;
			}
			let ms = last.ms + (tick - last.tick) as f64 * last.us_per_quarter / resolution / 1000.0;
			segments.push(Segment { tick, ms, us_per_quarter });
		}
		TempoMap { resolution, segments }
	}

	/// A .chart tempo map: `B` values are beats per minute times 1000.
	pub fn from_chart_bpm(resolution: u32, bpm_events: impl IntoIterator<Item = (u64, u64)>) -> Self {
		let changes = bpm_events.into_iter().filter(|(_, b)| *b > 0).map(|(tick, b)| (tick, 60_000_000_000.0 / b as f64));
		Self::new(resolution, changes)
	}

	#[cfg(test)]
	pub fn resolution(&self) -> u32 {
		self.resolution as u32
	}

	/// The tick at `ms`, rounded to the nearest tick and clamped to `0..=MAX_TICK`.
	pub fn ms_to_tick(&self, ms: f64) -> u64 {
		if ms.is_nan() || ms <= 0.0 {
			return 0;
		}
		let index = self.segments.partition_point(|s| s.ms <= ms).saturating_sub(1);
		let Some(seg) = self.segments.get(index) else { return 0 };
		let ticks = seg.tick as f64 + (ms - seg.ms) * 1000.0 * self.resolution / seg.us_per_quarter;
		js_round(ticks).clamp(0.0, MAX_TICK as f64) as u64
	}

	/// The time of `tick` in milliseconds (the inverse of `ms_to_tick`; only the tests need it).
	#[cfg(test)]
	pub fn tick_to_ms(&self, tick: u64) -> f64 {
		let index = self.segments.partition_point(|s| s.tick <= tick).saturating_sub(1);
		let Some(seg) = self.segments.get(index) else { return 0.0 };
		seg.ms + (tick.saturating_sub(seg.tick)) as f64 * seg.us_per_quarter / self.resolution / 1000.0
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn single_tempo_matches_the_ts_formula() {
		// TS: ticksPerMs = resolution * bpm / 60000
		let map = TempoMap::from_chart_bpm(192, [(0, 150_000)]);
		for ms in [0.0, 1.0, 333.0, 12_345.0, 61_000.5] {
			let ts = js_round(ms * 192.0 * 150.0 / 60000.0) as u64;
			assert_eq!(map.ms_to_tick(ms), ts, "ms {ms}");
		}
		// No tempo at all: 120 BPM.
		let default = TempoMap::new(480, []);
		assert_eq!(default.ms_to_tick(500.0), 480);
		assert_eq!(default.tick_to_ms(960), 1000.0);
	}

	#[test]
	fn converts_across_tempo_changes() {
		// 480 ticks/quarter: 120 BPM for 4 beats (2000 ms), then 240 BPM, then 60 BPM from tick 3840.
		let map = TempoMap::new(480, [(1920, 250_000.0), (0, 500_000.0), (3840, 1_000_000.0)]);
		assert_eq!(map.ms_to_tick(1000.0), 960);
		assert_eq!(map.ms_to_tick(2000.0), 1920);
		assert_eq!(map.ms_to_tick(2500.0), 2880);
		assert_eq!(map.tick_to_ms(2880), 2500.0);
		assert_eq!(map.tick_to_ms(3840), 3000.0);
		assert_eq!(map.ms_to_tick(4000.0), 4320);
		for tick in [0, 1, 479, 1920, 1921, 2881, 3839, 3840, 10_000] {
			assert_eq!(map.ms_to_tick(map.tick_to_ms(tick)), tick, "round trip of tick {tick}");
		}
	}

	#[test]
	fn chart_bpm_changes_and_bad_values() {
		// .chart: B 120000 at 0, B 60000 at 768 (resolution 192 => 4 beats = 2000 ms), a zero B is ignored.
		let map = TempoMap::from_chart_bpm(192, [(0, 120_000), (768, 60_000), (900, 0)]);
		assert_eq!(map.ms_to_tick(2000.0), 768);
		assert_eq!(map.ms_to_tick(3000.0), 768 + 192);
		// Last tempo at the same tick wins; negative, NaN and huge inputs are clamped.
		let map = TempoMap::new(480, [(0, 1.0), (0, 500_000.0), (10, f64::NAN), (20, -5.0)]);
		assert_eq!(map.ms_to_tick(500.0), 480);
		assert_eq!(map.ms_to_tick(-5.0), 0);
		assert_eq!(map.ms_to_tick(f64::NAN), 0);
		assert_eq!(map.ms_to_tick(1e300), MAX_TICK);
		assert_eq!(TempoMap::new(0, []).resolution(), 1);
	}
}
