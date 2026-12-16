//! Battery percentage computed the way VGN VHUB does it
//! (reverse-engineered from VHUB 4.0.6, the `Battery` module of its renderer bundle).
//!
//! The mouse answers `BatteryLevel` with a coarse firmware percentage, a charging flag and
//! the cell voltage. VHUB never shows the firmware percentage directly. Instead it:
//!
//! 1. converts the voltage to a percentage with a Li-ion table (3050–4110 mV, 5 % steps,
//!    linear in between); above 4110 mV it says 99 % while charging, 100 % otherwise;
//! 2. moves the shown value by at most 1 % every 10 s: only down while on battery, and
//!    while charging only up, and only when the voltage estimate is more than 10 % ahead
//!    (a charger pushes the voltage above the cell's real charge);
//! 3. once it shows ≥ 85 % and the estimate is ≥ 95 % while charging, it adds 1 % per minute
//!    up to 99 % (the constant-voltage end of charging, where voltage stops rising);
//! 4. shows 100 % only after the firmware has said 100 % eight readings in a row while charging;
//! 5. on battery, drops straight to 15 % the first time the firmware reports ≤ 15 %, and to 0 %
//!    when it reports 0 %;
//! 6. remembers the shown value per mouse (radio address) with a timestamp, so reopening the
//!    app doesn't make the number jump: within 1 min it keeps the old value, after 30 min it
//!    trusts the new reading, and in between it moves only as far as charging (≤ 1.68 %/min)
//!    or discharging (≤ 0.84 %/min) physically could.
//!
//! VHUB drives steps 2–3 with JavaScript timers. Here time is passed in explicitly (Unix
//! seconds) and the timer ticks are replayed on every reading, which gives the same result
//! without a background thread.

use std::path::PathBuf;

/// Cell voltage (mV) at 0 %, 5 %, 10 % … 100 %.
const VOLTAGES: [u16; 21] = [
    3050, 3420, 3480, 3540, 3600, 3660, 3720, 3760, 3800, 3840, 3880, 3920, 3940, 3960, 3980,
    4000, 4020, 4040, 4060, 4080, 4110,
];

/// "Follow the measurement" step: ±1 % every 10 s.
const STEP_SECS: u64 = 10;
/// "Top-off" step while charging near full: +1 % per minute.
const TOP_OFF_SECS: u64 = 60;
/// Consecutive firmware 100 % readings (while charging) before showing 100 %.
const FULL_READINGS: u8 = 8;
/// Longest gap between readings that is replayed tick by tick. VHUB's timers keep running
/// while the mouse is asleep or on its other connection, so an in-app gap is replayed too.
/// Anything longer means the PC was probably asleep; then we resume from the saved value.
const MAX_REPLAY_SECS: u64 = 6 * 3600;

/// One answer to the `BatteryLevel` command.
#[derive(Clone, Copy, Debug)]
pub struct BatteryReading {
    pub raw_level: u8,
    pub charging: bool,
    pub voltage_mv: u16,
}

#[derive(Clone, Debug, Default)]
pub struct BatteryEstimator {
    /// Mouse this state belongs to; `None` until the first reading.
    key: Option<String>,
    shown: f32,
    estimate: f32,
    charging: bool,
    low_battery: bool,
    full_count: u8,
    follow_on: bool,
    top_off_on: bool,
    next_follow: u64,
    next_top_off: u64,
    last_reading: u64,
    saved: Option<(i32, u64)>,
}

impl BatteryEstimator {
    /// Forget the in-memory state (mouse went to sleep or was unplugged). The next reading
    /// starts again from the value remembered on disk, exactly like VHUB.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Feed one reading taken at `now` (Unix seconds). Returns the percentage to show.
    pub fn observe(&mut self, key: &str, r: BatteryReading, now: u64) -> u8 {
        let fresh = self.key.as_deref() != Some(key)
            || now < self.last_reading
            || now - self.last_reading > MAX_REPLAY_SECS
            || self.someone_else_saved_later(key);
        if fresh {
            self.start(key, r, now);
        } else {
            self.replay_ticks(now);
        }
        self.apply(r, now);
        self.last_reading = now;
        self.shown_level()
    }

    pub fn shown_level(&self) -> u8 {
        self.shown.round().clamp(0.0, 100.0) as u8
    }

    /// Percentage derived from the voltage alone (before smoothing).
    pub fn voltage_level(&self) -> u8 {
        self.estimate.round().clamp(0.0, 100.0) as u8
    }

    /// True when the tray / window process or VHUB itself saved a newer value for this mouse
    /// than our last one: they kept tracking it while we didn't, so continue from theirs.
    fn someone_else_saved_later(&self, key: &str) -> bool {
        let Some((_, ours)) = self.saved else { return false };
        latest_record(key).is_some_and(|(_, time)| time > ours)
    }

    /// VHUB `batteryHandleInit`.
    fn start(&mut self, key: &str, r: BatteryReading, now: u64) {
        // VHUB keeps these two in module-level variables, so they survive a reconnect.
        let (low_battery, full_count) = (self.low_battery, self.full_count);
        let seed = latest_record(key);
        *self = Self { key: Some(key.to_owned()), low_battery, full_count, ..Self::default() };
        self.charging = r.charging;
        self.estimate = estimate(r);
        let (last_level, elapsed) = match seed {
            // Treat timestamps far in the future (e.g. clock step or corrupt file) as stale.
            Some((level, time)) if time > now.saturating_add(60) => (level, 2000),
            Some((level, time)) => (level, now.saturating_sub(time).min(i64::MAX as u64) as i64),
            None => (0.0, 2000),
        };
        self.shown = resume(last_level, self.estimate, elapsed);
        self.follow_on = true;
        self.next_follow = now + STEP_SECS;
        self.next_top_off = now + TOP_OFF_SECS;
    }

    /// Run the 10 s and 60 s timers that would have fired since the previous reading.
    fn replay_ticks(&mut self, now: u64) {
        while self.next_follow <= now || self.next_top_off <= now {
            if self.next_follow <= self.next_top_off {
                self.follow_tick();
                self.next_follow += STEP_SECS;
            } else {
                self.top_off_tick();
                self.next_top_off += TOP_OFF_SECS;
            }
        }
    }

    /// VHUB `level1TimerTick`: walk the shown value toward the estimate.
    fn follow_tick(&mut self) {
        if !self.follow_on {
            return;
        }
        if self.charging {
            if self.estimate > self.shown && self.estimate < 100.0 {
                if self.estimate - 10.0 > self.shown {
                    self.shown += 1.0;
                }
                if self.shown >= 85.0 {
                    self.follow_on = false;
                    self.top_off_on = true;
                }
            }
        } else if self.estimate < self.shown && self.shown > 0.0 {
            self.shown -= 1.0;
        }
    }

    /// VHUB `level2TimerTick`: slow climb to 99 % at the end of charging.
    fn top_off_tick(&mut self) {
        if self.top_off_on {
            if self.shown < 99.0 && self.charging {
                self.shown += 1.0;
            }
            self.shown = self.shown.min(100.0);
        }
    }

    /// VHUB `setDisplayLevel`.
    fn apply(&mut self, r: BatteryReading, now: u64) {
        self.estimate = estimate(r);
        self.charging = r.charging;

        let topping_off = self.shown >= 85.0 && self.estimate >= 95.0 && self.charging;
        self.follow_on = !topping_off;
        self.top_off_on = topping_off;

        if !self.charging {
            self.full_count = 0;
            if r.raw_level == 0 {
                self.shown = 0.0;
            }
            if self.shown >= 15.0 && r.raw_level <= 15 && !self.low_battery {
                self.low_battery = true;
                self.shown = 15.0;
            }
        } else {
            self.low_battery = false;
            if r.raw_level == 100 {
                self.full_count = (self.full_count + 1).min(10);
                if self.full_count == FULL_READINGS {
                    self.shown = 100.0;
                }
            } else {
                self.full_count = 0;
            }
        }
        self.persist(now);
    }

    /// Remember the shown value after every reading, as VHUB does: the timestamp decides how
    /// far the value may move when tracking resumes later.
    fn persist(&mut self, now: u64) {
        let level = self.shown.round() as i32;
        if let Some(key) = &self.key {
            save(key, level, now);
        }
        self.saved = Some((level, now));
    }
}

fn estimate(r: BatteryReading) -> f32 {
    if r.voltage_mv > 0 {
        voltage_to_level(r.voltage_mv, r.charging)
    } else {
        r.raw_level.min(100) as f32
    }
}

/// VHUB `voltageToLevel`.
pub fn voltage_to_level(mv: u16, charging: bool) -> f32 {
    let top = *VOLTAGES.last().unwrap();
    let mut level = if mv > top {
        if charging { 99.0 } else { 100.0 }
    } else {
        match VOLTAGES.iter().position(|&v| mv < v) {
            Some(0) => 0.0,
            Some(i) => {
                let step = (VOLTAGES[i] - VOLTAGES[i - 1]) as f32 / 5.0;
                (mv - VOLTAGES[i - 1]) as f32 / step + ((i - 1) * 5) as f32
            }
            // mv == top exactly: VHUB's loop finds nothing and returns 0. Treat it as full.
            None => {
                if charging { 99.0 } else { 100.0 }
            }
        }
    };
    // 0 % and 15 % have special meaning in the display logic; VHUB nudges them off.
    if level == 0.0 || level == 15.0 {
        level += 1.0;
    }
    level.round()
}

/// VHUB `calculationBattery`: where to resume after `elapsed_secs` without readings.
fn resume(last_level: f32, estimate: f32, elapsed_secs: i64) -> f32 {
    if elapsed_secs > 1800 {
        return estimate;
    }
    if elapsed_secs < 60 {
        return last_level;
    }
    let secs = elapsed_secs as f32;
    let max = (last_level + 0.028 * secs).min(100.0);
    let drop = 0.014 * secs;
    let min = if drop > last_level { 0.0 } else { (last_level - drop).max(0.0) };
    if estimate > max {
        max
    } else if estimate < min {
        min
    } else {
        last_level
    }
}

// ---------------------------------------------------------------------------------------
// Persistence: %APPDATA%\GearLite\battery\<radio address>.txt = "<level> <unix time>"
// Shared by the window and the tray icon process.
// ---------------------------------------------------------------------------------------

fn path(key: &str) -> Option<PathBuf> {
    if cfg!(test) {
        return None; // unit tests must not touch the real saved state
    }
    let base = std::env::var_os("APPDATA")?;
    let safe: String = key.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    Some(PathBuf::from(base).join("GearLite").join("battery").join(format!("{safe}.txt")))
}

/// Newest saved value for this mouse from GearLite (window or tray) or VGN VHUB.
fn latest_record(key: &str) -> Option<(f32, u64)> {
    let ours = load(key).map(|(level, time)| (level as f32, time));
    match (ours, load_vhub(key)) {
        (Some(a), Some(b)) => Some(if b.1 > a.1 { b } else { a }),
        (a, b) => a.or(b),
    }
}

fn load(key: &str) -> Option<(i32, u64)> {
    let text = std::fs::read_to_string(path(key)?).ok()?;
    let mut it = text.split_whitespace();
    let level = it.next()?.parse::<i32>().ok()?.clamp(0, 100);
    let time = it.next()?.parse::<u64>().ok()?;
    Some((level, time))
}

fn save(key: &str, level: i32, time: u64) {
    if let Some(p) = path(key) {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = p.with_extension(format!("tmp.{}", std::process::id()));
        if std::fs::write(&tmp, format!("{level} {time}")).is_ok() {
            #[cfg(windows)]
            {
                use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING};
                let src = crate::platform::to_wide(&tmp.to_string_lossy());
                let dst = crate::platform::to_wide(&p.to_string_lossy());
                let ok = unsafe { MoveFileExW(src.as_ptr(), dst.as_ptr(), MOVEFILE_REPLACE_EXISTING) != 0 };
                if !ok {
                    let _ = std::fs::remove_file(&tmp);
                }
            }
            #[cfg(not(windows))]
            {
                if std::fs::rename(&tmp, &p).is_err() {
                    let _ = std::fs::remove_file(&tmp);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// VGN VHUB's own record (read-only): localStorage key `bat_<radio address>` holding
// `{"level":<number>,"time":<unix seconds>}`, stored by Chromium in a LevelDB folder.
// Reading it lets GearLite continue from VHUB's number when VHUB was used more recently.
// ---------------------------------------------------------------------------------------

fn vhub_dir() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    let base = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join("VGN VHUB").join("Local Storage").join("leveldb"))
}

fn load_vhub(key: &str) -> Option<(f32, u64)> {
    let needle = format!("bat_{key}");
    let mut best: Option<(f32, u64)> = None;
    for entry in std::fs::read_dir(vhub_dir()?).ok()?.flatten() {
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext != "log" && ext != "ldb" {
            continue;
        }
        // VHUB keeps the log open; std opens with read/write sharing, so this doesn't block it.
        let Ok(bytes) = std::fs::read(&path) else { continue };
        for rec in vhub_records(&bytes, needle.as_bytes()) {
            if best.is_none_or(|b| rec.1 > b.1) {
                best = Some(rec);
            }
        }
    }
    best
}

/// Every `bat_<addr>` record in raw LevelDB bytes, as (level, time).
fn vhub_records(bytes: &[u8], needle: &[u8]) -> Vec<(f32, u64)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(pos) = find(&bytes[from..], needle) {
        let start = from + pos + needle.len();
        let window = &bytes[start..(start + 64).min(bytes.len())];
        if let Some(rec) = parse_vhub_value(window) {
            out.push(rec);
        }
        from = start;
    }
    out
}

fn parse_vhub_value(w: &[u8]) -> Option<(f32, u64)> {
    let rest = &w[find(w, b"{\"level\":")? + 9..];
    let comma = rest.iter().position(|&b| b == b',')?;
    let level: f32 = std::str::from_utf8(&rest[..comma]).ok()?.parse().ok()?;
    let rest = &rest[comma..];
    let digits = &rest[find(rest, b"\"time\":")? + 7..];
    let end = digits.iter().position(|b| !b.is_ascii_digit()).unwrap_or(digits.len());
    let time: u64 = std::str::from_utf8(&digits[..end]).ok()?.parse().ok()?;
    // VHUB reads it back with parseInt, i.e. truncated.
    Some((level.trunc().clamp(0.0, 100.0), time))
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(raw: u8, charging: bool, mv: u16) -> BatteryReading {
        BatteryReading { raw_level: raw, charging, voltage_mv: mv }
    }

    #[test]
    fn voltage_table_matches_vhub() {
        assert_eq!(voltage_to_level(3000, false), 1.0); // below table: 0 → nudged to 1
        assert_eq!(voltage_to_level(3720, false), 30.0);
        assert_eq!(voltage_to_level(3740, false), 33.0); // halfway 3720..3760 → 32.5 → 33
        assert_eq!(voltage_to_level(4076, true), 94.0);
        assert_eq!(voltage_to_level(4200, true), 99.0);
        assert_eq!(voltage_to_level(4200, false), 100.0);
    }

    #[test]
    fn resume_limits_jumps() {
        assert_eq!(resume(50.0, 90.0, 30), 50.0); // < 1 min: keep
        assert_eq!(resume(50.0, 90.0, 4000), 90.0); // > 30 min: trust reading
        assert_eq!(resume(50.0, 90.0, 600), 50.0 + 0.028 * 600.0); // capped by charge speed
        assert_eq!(resume(50.0, 10.0, 600), 50.0 - 0.014 * 600.0); // capped by drain speed
        assert_eq!(resume(50.0, 52.0, 600), 50.0); // plausible: keep the old value
    }

    #[test]
    fn discharge_walks_down_one_percent_per_ten_seconds() {
        let mut b = BatteryEstimator::default();
        b.key = Some("t".into());
        b.shown = 60.0;
        b.estimate = 50.0;
        b.follow_on = true;
        b.next_follow = 10;
        b.next_top_off = 60;
        b.last_reading = 0;
        b.replay_ticks(35); // ticks at 10, 20, 30
        assert_eq!(b.shown, 57.0);
    }

    #[test]
    fn charging_needs_a_ten_percent_lead_and_full_needs_eight_readings() {
        let mut b = BatteryEstimator::default();
        b.key = Some("t".into());
        b.shown = 80.0;
        b.charging = true;
        b.estimate = 88.0; // lead of 8 % → no climb
        b.follow_on = true;
        b.next_follow = 10;
        b.next_top_off = 1000;
        b.replay_ticks(10);
        assert_eq!(b.shown, 80.0);

        b.shown = 97.0;
        b.saved = Some((97, 0));
        for i in 0..7 {
            b.apply(reading(100, true, 4120), i);
            assert_eq!(b.shown_level(), 97);
        }
        b.apply(reading(100, true, 4120), 8);
        assert_eq!(b.shown_level(), 100);
    }

    #[test]
    fn low_battery_snaps_to_fifteen_once() {
        let mut b = BatteryEstimator::default();
        b.key = Some("t".into());
        b.shown = 30.0;
        b.saved = Some((30, 0));
        b.apply(reading(14, false, 3600), 0);
        assert_eq!(b.shown_level(), 15);
    }

    #[test]
    fn reads_vhub_records_and_truncates_like_parse_int() {
        let mut bytes = b"\x00\x01_file://\x00\x01bat_32861d\x01".to_vec();
        bytes.extend_from_slice(br#"{"level":68.56,"time":1797150340}"#);
        bytes.extend_from_slice(b"junk\x00bat_32861d\x01");
        bytes.extend_from_slice(br#"{"level":40,"time":1797430303}"#);
        bytes.extend_from_slice(b"bat_ffffff\x01");
        bytes.extend_from_slice(br#"{"level":99,"time":1797999999}"#);
        let recs = vhub_records(&bytes, b"bat_32861d");
        assert_eq!(recs, vec![(68.0, 1797150340), (40.0, 1797430303)]);
    }

    #[test]
    fn offline_gap_is_replayed_not_restarted() {
        // VHUB keeps its state and timers while the mouse is away; so do we.
        let mut b = BatteryEstimator::default();
        assert_eq!(b.observe("m1", reading(80, false, 4000), 1000), 75);
        // Ten minutes later the mouse is back with a much lower voltage reading.
        assert_eq!(b.observe("m1", reading(50, false, 3800), 1600), 75);
        assert_eq!(b.observe("m1", reading(50, false, 3800), 1610), 74);
    }

    #[test]
    fn low_battery_flag_survives_a_restart() {
        let mut b = BatteryEstimator::default();
        b.observe("m1", reading(14, false, 3600), 1000); // snaps to 15 once
        b.observe("m1", reading(14, false, 3600), 100); // clock went back: restart
        assert!(b.low_battery);
    }

    #[test]
    fn clock_backward_reinitializes_cleanly() {
        let mut b = BatteryEstimator::default();
        assert_eq!(b.observe("m1", reading(80, false, 4000), 1000), 75);
        // Clock jumps backwards by 2 minutes; smoothing must reinitialize instead of freezing.
        assert_eq!(b.observe("m1", reading(50, false, 3800), 880), 40);
        assert_eq!(b.observe("m1", reading(40, false, 3720), 900), 40); // estimate drops to 30%
        assert_eq!(b.observe("m1", reading(40, false, 3720), 920), 38); // ticks at 910s & 920s walk down
    }
}
