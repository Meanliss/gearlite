//! BitMouse / NearLink HID mouse driver (VID `0x373B`, UsagePage `0xFF05`, Usage `0x01`).
//! Covers all ATK NearLink (NK) mice and newest flagships (ATK ZERO, A9 Ultimate 3.0,
//! Ghost Ultimate, Phantom Ultimate, F1 V3 Ultimate+, X1 Ultimate 2.0+, Flux 9, VXE V3/R2/R1 NK).

use std::cell::Cell;

use crate::win_hid::HidDevice;

use super::catalog::{feat, lookup_cid_mid, MouseProtocol, SensorType};
use super::types::{status, DpiStage, MacroRepeatMode, MouseButtonFn, MouseMacro, MouseState};

pub const REPORT_ID: u8 = 0x08;
const CMD_CODE: u8 = 114; // 0x72
const REPORT_EVENT_CODE: u8 = 115; // 0x73

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    SetReportRate = 1,
    SetDpi = 2,
    SetSilentHeight = 3,
    SetButtonKey = 5,
    SetMacroKey = 6,
    GetBatteryLevel = 7,
    GetCurrentMouseConfig = 9,
    SetCurrentMouseConfig = 10,
    SetLinearCorrection = 11,
    SetRippleControl = 12,
    SetMotionSync = 13,
    GetBatteryChargingStatus = 15,
    Reset = 19,
    SetLedLightEffect = 20,
    SetSensorSleepTime = 21,
    SetStabilizationTime = 22,
    GetAddressData = 23,
    GetDeviceType = 26,
    SetFarDistance = 27,
    GetDeviceVersion = 28,
    SetSensorModel = 31,
    SetSensorAngle = 33,
    MouseBhop = 34,
    GetMouseOnlineStatus = 35,
    SetPerformanceMode = 37,
    MouseScrollReverse = 39,
    MouseCidMid = 74,
    GetDongleConnectStatus = 129,
    SetDonglePairMode = 130,
    ClearDonglePairInfo = 131,
    GetDonglePairStatus = 132,
    SetDongleLightEffect = 133,
    GetDongleLightEffect = 134,
    GetDongleVersion = 136,
    VirtualCenterV1 = 170,
    DynamicSensitivity = 171,
    DynamicSensitivityPreset = 172,
    GetChargeRemainingTime = 174,
    SetComboDpiToggle = 175,
    GetMouseFeatureSupport = 177,
    VirtualCenterV2 = 183,
    Turn180Setting = 186,
}

pub struct BitMouseDriver {
    device: HidDevice,
    is_receiver: bool,
    status_flags: Cell<u8>,
}

impl BitMouseDriver {
    pub fn new(device: HidDevice, is_receiver: bool) -> Self {
        Self {
            device,
            is_receiver,
            status_flags: Cell::new(0),
        }
    }

    pub fn build_packet(
        cmd: Cmd,
        param_len: u8,
        cmd_len: u8,
        payload: &[u8],
        target: u8,
    ) -> [u8; 63] {
        let mut pkt = [0u8; 63];
        pkt[1] = CMD_CODE;
        pkt[2] = param_len;
        pkt[3] = 0;
        pkt[4] = target;
        pkt[5] = cmd as u8;
        pkt[6] = cmd_len;
        let copy = payload.len().min(63 - 7);
        pkt[7..7 + copy].copy_from_slice(&payload[..copy]);
        pkt[0] = pkt[1..].iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        pkt
    }

    fn send_raw(
        &self,
        cmd: Cmd,
        param_len: u8,
        cmd_len: u8,
        payload: &[u8],
        dongle_cmd: bool,
    ) -> Result<[u8; 64], String> {
        let target = if self.is_receiver && !dongle_cmd { 1 } else { 0 };
        let pkt = Self::build_packet(cmd, param_len, cmd_len, payload, target);

        let mut out = [0u8; 64];
        out[0] = REPORT_ID;
        out[1..64].copy_from_slice(&pkt);

        for _attempt in 0..4 {
            self.device
                .write(&out)
                .map_err(|e| format!("HID write failed: {e}"))?;

            for _ in 0..10 {
                let mut buf = [0u8; 64];
                let n = self
                    .device
                    .read_timeout(&mut buf, 180)
                    .map_err(|e| format!("HID read failed: {e}"))?;
                if n < 6 {
                    break;
                }
                let raw = if buf[0] == REPORT_ID && n >= 7 {
                    &buf[1..n]
                } else {
                    &buf[..n]
                };
                if raw.len() < 5 {
                    continue;
                }
                self.note_unsolicited(raw);
                if raw[1] == 2 {
                    continue;
                }
                if raw[4] == cmd as u8 {
                    // Align to BitMouse JS layout by shifting +1 byte (`aligned[1..] = raw[0..63]`).
                    let mut aligned = [0u8; 64];
                    let copy = raw.len().min(63);
                    aligned[1..1 + copy].copy_from_slice(&raw[..copy]);
                    return Ok(aligned);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }

        Err(format!("Timeout waiting for BitMouse reply (cmd 0x{:02X})", cmd as u8))
    }

    fn note_unsolicited(&self, raw: &[u8]) {
        if raw.len() >= 3 && raw[1] == REPORT_EVENT_CODE {
            match raw[2] {
                1 => self.status_flags.set(self.status_flags.get() | status::DPI),
                2 => self.status_flags.set(self.status_flags.get() | status::PROFILE),
                _ => {}
            }
        }
    }

    fn get_address_data(&self, addr: u16, len: usize) -> Result<Vec<u8>, String> {
        let mut out = Vec::with_capacity(len);
        let mut off = 0usize;
        while off < len {
            let chunk = (len - off).min(10) as u8;
            let a = addr + off as u16;
            let payload = [(a & 0xFF) as u8, (a >> 8) as u8, chunk];
            let resp = self.send_raw(Cmd::GetAddressData, 10, 13, &payload, false)?;
            if resp[2] == 255 {
                return Err(format!("BitMouse rejected memory read at 0x{a:04X}"));
            }
            let rlen = (resp[9] as usize).min(chunk as usize).min(64 - 10);
            out.extend_from_slice(&resp[10..10 + rlen]);
            off += chunk as usize;
        }
        Ok(out)
    }

    pub fn probe_online(&mut self, st: &mut MouseState) -> Result<bool, String> {
        if !self.is_receiver {
            st.online = true;
            return Ok(true);
        }
        let r = self.send_raw(Cmd::GetDongleConnectStatus, 3, 1, &[], true)?;
        if r[2] == 255 || r[7] == 0 {
            st.online = false;
            return Ok(false);
        }
        if let Ok(m) = self.send_raw(Cmd::GetMouseOnlineStatus, 3, 1, &[], false) {
            st.online = m[2] != 255;
        } else {
            st.online = true;
        }
        Ok(st.online)
    }

    pub fn refresh_battery(&mut self, st: &mut MouseState) -> Result<(), String> {
        if !self.probe_online(st)? {
            return Ok(());
        }
        let bat = self.send_raw(Cmd::GetBatteryLevel, 2, 1, &[], false)?;
        let chg = self.send_raw(Cmd::GetBatteryChargingStatus, 2, 1, &[], false)?;
        let lvl = bat[7].min(100);
        st.battery_has_voltage = false;
        st.battery_level = lvl;
        st.battery_raw_level = lvl;
        st.battery_voltage_level = lvl;
        st.battery_charging = chg[7] == 1;
        st.battery_voltage_mv = 0;
        if let Ok(rem) = self.send_raw(Cmd::GetChargeRemainingTime, 6, 4, &[], false) {
            if rem[2] != 255 {
                let mins = i32::from_le_bytes([rem[7], rem[8], rem[9], rem[10]]);
                st.charge_remaining_min = if mins > 0 && mins < 10_000 { Some(mins) } else { None };
            }
        }
        Ok(())
    }

    pub fn refresh_tray_summary(&mut self, st: &mut MouseState) -> Result<(), String> {
        self.refresh_battery(st)?;
        if !st.online {
            return Ok(());
        }
        if let Ok(cm) = self.send_raw(Cmd::MouseCidMid, 8, 6, &[0], false) {
            if cm[2] != 255 {
                st.cid = cm[8];
                st.mid = u32::from_le_bytes([cm[9], cm[10], cm[11], cm[12]]) as u8;
                apply_bitmouse_identity(st);
            }
        }
        if let Ok(cfg) = self.send_raw(Cmd::GetCurrentMouseConfig, 20, 18, &[], false) {
            st.report_rate_hz = decode_report_rate(cfg[9]);
        }
        let _ = self.read_dpi_table(st);
        Ok(())
    }

    pub fn poll_status(&mut self, st: &mut MouseState) -> Result<u8, String> {
        for _ in 0..16 {
            let mut buf = [0u8; 64];
            let n = self.device.read_timeout(&mut buf, 0).map_err(|e| format!("HID read failed: {e}"))?;
            if n < 6 {
                break;
            }
            let raw = if buf[0] == REPORT_ID && n >= 7 { &buf[1..n] } else { &buf[..n] };
            self.note_unsolicited(raw);
        }
        let flags = self.status_flags.replace(0);
        if flags & status::PROFILE != 0 {
            let _ = self.refresh_all(st);
        } else if flags & status::DPI != 0 {
            let _ = self.read_dpi_table(st);
        }
        Ok(flags)
    }

    pub fn refresh_all(&mut self, st: &mut MouseState) -> Result<(), String> {
        // 1. Device connection type
        if let Ok(dt) = self.send_raw(Cmd::GetDeviceType, 2, 1, &[], true) {
            if dt[2] != 255 {
                st.conn_type = dt[7];
                match st.conn_type {
                    2 => { st.is_wired = true; st.max_report_rate = 1000; }
                    6 => { st.is_wired = true; st.max_report_rate = 2000; }
                    7 => { st.is_wired = true; st.max_report_rate = 4000; }
                    3 => { st.is_wired = true; st.max_report_rate = 8000; }
                    0 => { st.is_wired = false; st.max_report_rate = 1000; }
                    4 => { st.is_wired = false; st.max_report_rate = 2000; }
                    1 => { st.is_wired = false; st.max_report_rate = 4000; }
                    5 => { st.is_wired = false; st.max_report_rate = 8000; }
                    _ => { st.is_wired = !self.is_receiver; st.max_report_rate = 8000; }
                }
            }
        } else {
            st.is_wired = !self.is_receiver;
        }

        // 2. Online & battery
        self.refresh_battery(st)?;
        if !st.online {
            return Ok(());
        }

        // 3. CID/MID & identity
        if let Ok(cm) = self.send_raw(Cmd::MouseCidMid, 8, 6, &[0], false) {
            if cm[2] != 255 {
                st.cid = cm[8];
                st.mid = u32::from_le_bytes([cm[9], cm[10], cm[11], cm[12]]) as u8;
                apply_bitmouse_identity(st);
            }
        }

        // 4. Versions
        if let Ok(v) = self.send_raw(Cmd::GetDeviceVersion, 5, 3, &[], false) {
            if v[2] != 255 {
                st.fw_device = format!("v{}.{}.{}", v[7], v[8], v[9]);
            }
        }
        if self.is_receiver {
            if let Ok(dv) = self.send_raw(Cmd::GetDongleVersion, 5, 3, &[], true) {
                if dv[2] != 255 {
                    st.fw_dongle = format!("v{}.{}.{}", dv[7], dv[8], dv[9]);
                }
            }
        }

        // 5. Runtime firmware feature flags (cmd 177)
        if let Ok(fs) = self.send_raw(Cmd::GetMouseFeatureSupport, 3, 1, &[], false) {
            if fs[2] == 0 && fs[6] >= 1 {
                let bits = fs[7];
                if (bits & 1) != 0 { st.features |= feat::DPI_TOGGLE; st.dpi_toggle_supported = true; }
                if (bits & 2) != 0 { st.features |= feat::SCROLL_REVERSE; st.scroll_reverse_supported = true; }
                if (bits & 4) != 0 { st.features |= feat::SENSOR_CENTER_POINT_V2; }
                if (bits & 8) != 0 { st.features |= feat::FPS_13K; st.fps_13k_supported = true; }
                if (bits & 16) != 0 { st.features |= feat::TURN_AROUND; }
            }
        }

        // 6. Core config (cmd 9)
        let cfg = self.send_raw(Cmd::GetCurrentMouseConfig, 20, 18, &[], false)?;
        st.support_profiles = true;
        st.profile = cfg[7].min(3);
        st.report_rate_hz = decode_report_rate(cfg[9]).min(st.max_report_rate);
        st.lod = cfg[12].saturating_add(1);
        st.motion_sync = cfg[13] == 1;
        st.angle_snapping = cfg[14] == 1;
        st.ripple_control = cfg[15] == 1;
        st.sleep_time_secs = u16::from_le_bytes([cfg[16], cfg[17]]);
        st.sleep_time_raw = (st.sleep_time_secs / 10).min(255) as u8;
        st.debounce_ms = cfg[18].min(30);
        st.min_debounce_ms = if st.has_feat(feat::NO_ZERO_DEBOUNCE) { 1 } else { 0 };
        if st.dpi_toggle_supported {
            st.dpi_toggle_enabled = cfg[24] != 0;
        }

        // 7. DPI stages & colors (addr 1..70)
        self.read_dpi_table(st)?;

        // 8. Sensor mode (cmd 37 if fps13K else addr 74)
        if st.fps_13k_supported {
            if let Ok(pm) = self.send_raw(Cmd::SetPerformanceMode, 5, 3, &[0], false) {
                if pm[2] != 255 {
                    st.sensor_mode = match (pm[8], pm[9]) {
                        (2, 0) => 3, // 13K Max
                        (2, _) => 2, // 20K Max
                        (1, _) => 1, // High performance
                        _ => 0,      // Base
                    };
                }
            }
        } else if let Ok(b) = self.get_address_data(74, 1) {
            if let Some(&m) = b.first() {
                st.sensor_mode = match m {
                    5 => 2, // GameHighPerformance -> Max
                    4 | 2 => 1, // Game / HighPerformance -> HP
                    _ => 0, // Auth / LowPerformance -> Base
                };
            }
        }

        // 9. Long-range RF (addr 75)
        st.long_range_supported = !st.is_wired && st.has_feat(feat::FAR_DISTANCE);
        if st.long_range_supported {
            if let Ok(b) = self.get_address_data(75, 1) {
                if let Some(&v) = b.first() {
                    st.long_range_mode = v == 1;
                }
            }
        }

        // 10. DPI LED (addr 76..79)
        st.dpi_led.supported = st.has_feat(feat::DPI_RGB);
        if st.dpi_led.supported {
            if let Ok(b) = self.get_address_data(76, 3) {
                if b.len() == 3 {
                    st.dpi_led.mode = match b[0] { 2 => 1, 1 => 2, _ => 0 };
                    st.dpi_led.enabled = st.dpi_led.mode != 0;
                    st.dpi_led.brightness = match b[1] { 0..=120 => 0, 121..=210 => 1, _ => 2 };
                    st.dpi_led.speed = match b[2] { 0..=12 => 0, 13..=17 => 1, _ => 2 };
                }
            }
        }

        // 11. Dongle LED (cmd 134)
        if self.is_receiver && !st.has_feat(feat::NO_DONGLE_RGB) {
            if let Ok(dl) = self.send_raw(Cmd::GetDongleLightEffect, 11, 9, &[], true) {
                if dl[2] != 255 {
                    st.dongle_led.supported = true;
                    st.dongle_led.single_rgb = st.has_feat(feat::SINGLE_RGB_DONGLE);
                    st.dongle_led.mode = dl[8];
                    st.dongle_led.brightness = match dl[9] { 0..=30 => 0, 31..=75 => 1, _ => 2 };
                    st.dongle_led.speed = dl[10].min(2);
                    st.dongle_led.color = [dl[12], dl[13], dl[14]];
                    st.dongle_led.sleep_idx = dl[15].min(2);
                }
            }
        }

        // 12. Sensor angle (addr 2692..2694)
        if st.has_feat(feat::SENSOR_ANGLE) {
            if let Ok(b) = self.get_address_data(2692, 2) {
                if b.len() == 2 {
                    st.angle_tune_supported = true;
                    st.angle_tune_enabled = b[0] == 1;
                    st.angle_tune_deg = b[1] as i8;
                }
            }
        }

        // 13. Bhop (cmd 34)
        if st.has_feat(feat::MOUSE_BHOP) {
            if let Ok(bh) = self.send_raw(Cmd::MouseBhop, 6, 4, &[0], false) {
                if bh[2] == 0 {
                    st.bhop.supported = true;
                    st.bhop.enabled = bh[8] == 1;
                    st.bhop.time_ms = u16::from_le_bytes([bh[9], bh[10]]);
                }
            }
        }

        // 14. Scroll reverse (cmd 39)
        if st.scroll_reverse_supported {
            if let Ok(sr) = self.send_raw(Cmd::MouseScrollReverse, 4, 2, &[0], false) {
                if sr[2] == 0 {
                    st.scroll_reverse = sr[8] == 1;
                }
            }
        }

        // 15. Sensor Center Point V1/V2 (cmd 170 / 183)
        if st.has_feat(feat::SENSOR_CENTER_POINT_V2) {
            if let Ok(cp) = self.send_raw(Cmd::VirtualCenterV2, 6, 4, &[0], false) {
                if cp[2] == 0 {
                    st.center_point.supported = true;
                    st.center_point.is_v2 = true;
                    st.center_point.enabled = cp[8] == 1;
                    st.center_point.x = decode_bm_center(cp[10]);
                    st.center_point.y = -decode_bm_center(cp[9]);
                }
            }
        } else if st.sensor == SensorType::Paw3955Master && st.has_feat(feat::SENSOR_CENTER_POINT) {
            if let Ok(cp) = self.send_raw(Cmd::VirtualCenterV1, 6, 4, &[0], false) {
                if cp[2] == 0 {
                    st.center_point.supported = true;
                    st.center_point.is_v2 = false;
                    st.center_point.enabled = cp[8] == 1;
                    st.center_point.x = 0;
                    st.center_point.y = -decode_bm_center(cp[9]);
                }
            }
        }

        // 16. Dynamic sensitivity (cmd 171 / 172)
        if st.sensor == SensorType::Paw3955Master && st.has_feat(feat::DYNAMIC_SENSITIVITY) {
            if let Ok(pr) = self.send_raw(Cmd::DynamicSensitivityPreset, 4, 2, &[0], false) {
                if pr[2] == 0 {
                    st.dynamic_sens.supported = true;
                    let pid = pr[8].min(4);
                    st.dynamic_sens.enabled = pid != 0;
                    st.dynamic_sens.mode = if pid == 0 { 0 } else { pid - 1 };
                }
            }
            if let Ok(ds) = self.send_raw(Cmd::DynamicSensitivity, 27, 25, &[0], false) {
                if ds[2] == 0 {
                    st.dynamic_sens.supported = true;
                    st.dynamic_sens.window_ms = u16::from_le_bytes([ds[10], ds[11]]).clamp(4, 64);
                    for i in 0..5 {
                        let off = 12 + i * 4;
                        let spd = u16::from_le_bytes([ds[off], ds[off + 1]]);
                        let scl = u16::from_le_bytes([ds[off + 2], ds[off + 3]]);
                        st.dynamic_sens.points[i] = (spd, (scl as f32) / 100.0);
                    }
                }
            }
        }

        // 17. 180° Turn-Around (cmd 186)
        if st.has_feat(feat::TURN_AROUND) {
            if let Ok(ta) = self.send_raw(Cmd::Turn180Setting, 3, 1, &[0], false) {
                if ta[2] == 0 && ta[6] >= 7 {
                    let dur = u16::from_le_bytes([ta[10], ta[11]]);
                    let cnt = u16::from_le_bytes([ta[12], ta[13]]);
                    if (10..=60000).contains(&dur) && cnt >= 1 {
                        st.turn_around.supported = true;
                        st.turn_around.enabled = ta[8] == 1;
                        st.turn_around.direction = if ta[9] == 0 { 1 } else { 0 };
                        st.turn_around.duration_ms = dur;
                        st.turn_around.count = cnt;
                    }
                }
            }
        }

        // 18. Buttons (addr 82..112: 6 * 5 bytes)
        if let Ok(kb) = self.get_address_data(82, 30) {
            if kb.len() >= 30 {
                // BitMouse button order in memory: 0=left, 1=right, 2=center, 3=back(side1), 4=forward(side2), 5=bottom
                // GearLite UI button order: 0=left, 1=right, 2=middle, 3=forward, 4=back, 5=dpi
                let map_idx = [0usize, 1, 2, 4, 3, 5];
                for (ui_i, &bm_i) in map_idx.iter().enumerate() {
                    let off = bm_i * 5;
                    st.buttons[ui_i] = decode_bm_button(&kb[off..off + 5], ui_i);
                }
            }
        }

        Ok(())
    }

    fn read_dpi_table(&self, st: &mut MouseState) -> Result<(), String> {
        let raw = self.get_address_data(1, 66)?;
        if raw.len() < 66 {
            return Err("Incomplete BitMouse DPI table".into());
        }
        st.current_dpi_stage = raw[0].min(7);
        st.max_dpi_stages = raw[1].clamp(1, 8);
        for i in 0..8 {
            let off = 2 + i * 8;
            let x = u16::from_le_bytes([raw[off], raw[off + 1]]) as u32;
            let y = u16::from_le_bytes([raw[off + 2], raw[off + 3]]) as u32;
            // BGR stored at off+4=B, off+5=G, off+6=R
            let color = [raw[off + 6], raw[off + 5], raw[off + 4]];
            st.dpis[i] = DpiStage {
                x: if x > 0 { x } else { 800 },
                y: if y > 0 { y } else { 800 },
                color,
            };
        }
        Ok(())
    }

    fn write_dpi_stage(&self, idx: usize, stage: &DpiStage, active: bool) -> Result<(), String> {
        let x = stage.x.min(65535) as u16;
        let y = stage.y.min(65535) as u16;
        let payload = [
            idx as u8,
            (x & 0xFF) as u8,
            (x >> 8) as u8,
            (y & 0xFF) as u8,
            (y >> 8) as u8,
            stage.color[2], // B
            stage.color[1], // G
            stage.color[0], // R
            0,
            active as u8,
        ];
        self.send_raw(Cmd::SetDpi, 12, 10, &payload, false)?;
        Ok(())
    }

    // === Setters ===

    pub fn set_report_rate(&mut self, hz: u32, st: &mut MouseState) -> Result<(), String> {
        let clamped = hz.min(st.max_report_rate).max(125);
        let raw = encode_report_rate(clamped);
        self.send_raw(Cmd::SetReportRate, 3, 1, &[raw], false)?;
        st.report_rate_hz = clamped;
        Ok(())
    }

    pub fn set_current_dpi_stage(&mut self, stage: u8, st: &mut MouseState) -> Result<(), String> {
        let idx = stage.min(st.max_dpi_stages.saturating_sub(1)) as usize;
        self.write_dpi_stage(idx, &st.dpis[idx], true)?;
        st.current_dpi_stage = idx as u8;
        Ok(())
    }

    pub fn set_max_dpi_stages(&mut self, count: u8, st: &mut MouseState) -> Result<(), String> {
        let n = count.clamp(1, 8);
        // BitMouse updates stage count by writing each stage with enable flag and re-activating current.
        let cur = st.current_dpi_stage.min(n - 1) as usize;
        for i in 0..(n as usize) {
            self.write_dpi_stage(i, &st.dpis[i], i == cur)?;
        }
        st.max_dpi_stages = n;
        st.current_dpi_stage = cur as u8;
        Ok(())
    }

    pub fn set_dpi_xy(&mut self, index: usize, dpi_x: u32, dpi_y: u32, st: &mut MouseState) -> Result<(), String> {
        if index >= 8 { return Err("Invalid DPI stage".into()); }
        let mut stage = st.dpis[index].clone();
        stage.x = st.sensor.snap_dpi(dpi_x);
        stage.y = st.sensor.snap_dpi(dpi_y);
        self.write_dpi_stage(index, &stage, st.current_dpi_stage as usize == index)?;
        st.dpis[index] = stage;
        Ok(())
    }

    pub fn set_dpi_color(&mut self, index: usize, rgb: [u8; 3], st: &mut MouseState) -> Result<(), String> {
        if index >= 8 { return Err("Invalid DPI stage".into()); }
        let mut stage = st.dpis[index].clone();
        stage.color = rgb;
        self.write_dpi_stage(index, &stage, st.current_dpi_stage as usize == index)?;
        st.dpis[index] = stage;
        Ok(())
    }

    pub fn set_dpi_led(&mut self, mode: u8, brightness: u8, speed: u8, st: &mut MouseState) -> Result<(), String> {
        let hw_mode = match mode { 1 => 2u8, 2 => 1, _ => 0 };
        let hw_bri = match brightness { 0 => 85u8, 1 => 170, _ => 255 };
        let hw_spd = match speed { 0 => 10u8, 1 => 15, _ => 20 };
        self.send_raw(Cmd::SetLedLightEffect, 6, 3, &[hw_mode, hw_bri, hw_spd], false)?;
        st.dpi_led.mode = mode;
        st.dpi_led.enabled = mode != 0;
        st.dpi_led.brightness = brightness;
        st.dpi_led.speed = speed;
        Ok(())
    }

    pub fn set_dongle_led(&mut self, mode: u8, color: [u8; 3], brightness: u8, speed: u8, sleep_idx: u8, st: &mut MouseState) -> Result<(), String> {
        let hw_bri = match brightness { 0 => 10u8, 1 => 50, _ => 100 };
        let payload = [1, mode, hw_bri, speed, 0, color[0], color[1], color[2], sleep_idx];
        self.send_raw(Cmd::SetDongleLightEffect, 11, 9, &payload, true)?;
        st.dongle_led.mode = mode;
        st.dongle_led.color = color;
        st.dongle_led.brightness = brightness;
        st.dongle_led.speed = speed;
        st.dongle_led.sleep_idx = sleep_idx;
        Ok(())
    }

    pub fn set_lod(&mut self, lod: u8, st: &mut MouseState) -> Result<(), String> {
        self.send_raw(Cmd::SetSilentHeight, 4, 2, &[0, lod.saturating_sub(1)], false)?;
        st.lod = lod;
        Ok(())
    }

    pub fn set_debounce(&mut self, ms: u8, st: &mut MouseState) -> Result<(), String> {
        let v = ms.clamp(st.min_debounce_ms, 30);
        self.send_raw(Cmd::SetStabilizationTime, 3, 1, &[v], false)?;
        st.debounce_ms = v;
        Ok(())
    }

    pub fn set_motion_sync(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.send_raw(Cmd::SetMotionSync, 3, 1, &[on as u8], false)?;
        st.motion_sync = on;
        Ok(())
    }

    pub fn set_angle_snapping(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.send_raw(Cmd::SetLinearCorrection, 3, 1, &[on as u8], false)?;
        st.angle_snapping = on;
        Ok(())
    }

    pub fn set_ripple_control(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.send_raw(Cmd::SetRippleControl, 3, 1, &[on as u8], false)?;
        st.ripple_control = on;
        Ok(())
    }

    pub fn set_sleep_time_secs(&mut self, secs: u16, st: &mut MouseState) -> Result<(), String> {
        let [lo, hi] = secs.to_le_bytes();
        self.send_raw(Cmd::SetSensorSleepTime, 5, 2, &[lo, hi], false)?;
        st.sleep_time_secs = secs;
        st.sleep_time_raw = (secs / 10).min(255) as u8;
        Ok(())
    }

    pub fn set_sensor_mode(&mut self, mode: u8, st: &mut MouseState) -> Result<(), String> {
        if st.fps_13k_supported {
            let (m, corded) = match mode {
                3 => (2u8, 0u8), // 13K Max
                2 => (2, 1),     // 20K Max
                1 => (1, 0),     // Athletics
                _ => (0, 0),     // Base
            };
            self.send_raw(Cmd::SetPerformanceMode, 5, 3, &[1, m, corded], false)?;
        } else {
            let raw = match mode {
                2 => 5u8, // GameHighPerformance
                1 => 4,   // Game
                _ => 0,   // Auth
            };
            self.send_raw(Cmd::SetSensorModel, 3, 1, &[raw], false)?;
        }
        st.sensor_mode = mode;
        Ok(())
    }

    pub fn set_angle_tune(&mut self, enabled: bool, deg: i8, st: &mut MouseState) -> Result<(), String> {
        self.send_raw(Cmd::SetSensorAngle, 4, 2, &[enabled as u8, deg as u8], false)?;
        st.angle_tune_enabled = enabled;
        st.angle_tune_deg = deg;
        Ok(())
    }

    pub fn set_long_range_mode(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.send_raw(Cmd::SetFarDistance, 3, 1, &[on as u8], false)?;
        st.long_range_mode = on;
        Ok(())
    }

    pub fn set_dpi_toggle_enabled(&mut self, enabled: bool, st: &mut MouseState) -> Result<(), String> {
        self.send_raw(Cmd::SetComboDpiToggle, 3, 1, &[enabled as u8], false)?;
        st.dpi_toggle_enabled = enabled;
        Ok(())
    }

    pub fn set_scroll_reverse(&mut self, enabled: bool, st: &mut MouseState) -> Result<(), String> {
        self.send_raw(Cmd::MouseScrollReverse, 4, 2, &[1, enabled as u8], false)?;
        st.scroll_reverse = enabled;
        Ok(())
    }

    pub fn set_bhop(&mut self, enabled: bool, time_ms: u16, st: &mut MouseState) -> Result<(), String> {
        let [lo, hi] = time_ms.to_le_bytes();
        self.send_raw(Cmd::MouseBhop, 6, 4, &[1, enabled as u8, lo, hi], false)?;
        st.bhop.enabled = enabled;
        st.bhop.time_ms = time_ms;
        Ok(())
    }

    pub fn set_center_point(&mut self, enabled: bool, x: i8, y: i8, st: &mut MouseState) -> Result<(), String> {
        let cx = x.clamp(-100, 100);
        let cy = y.clamp(-100, 100);
        if st.center_point.is_v2 {
            let py = encode_bm_center(-cy);
            let px = encode_bm_center(cx);
            self.send_raw(Cmd::VirtualCenterV2, 6, 4, &[1, enabled as u8, py, px], false)?;
            st.center_point.enabled = enabled;
            st.center_point.x = cx;
            st.center_point.y = cy;
        } else {
            let py = encode_bm_center(-cy);
            self.send_raw(Cmd::VirtualCenterV1, 6, 4, &[1, enabled as u8, py, 1], false)?;
            st.center_point.enabled = enabled;
            st.center_point.x = 0;
            st.center_point.y = cy;
        }
        Ok(())
    }

    pub fn set_dynamic_sensitivity(&mut self, enabled: bool, mode: u8, points: [(u16, f32); 5], st: &mut MouseState) -> Result<(), String> {
        let preset_id = if !enabled { 0 } else { (mode.min(3)) + 1 };
        self.send_raw(Cmd::DynamicSensitivityPreset, 4, 2, &[1, preset_id], false)?;
        if enabled && mode == 3 {
            let mut payload = [0u8; 25];
            payload[0] = 1;
            payload[1] = 1;
            payload[2] = 5;
            let [wlo, whi] = st.dynamic_sens.window_ms.clamp(4, 64).to_le_bytes();
            payload[3] = wlo;
            payload[4] = whi;
            for (i, &(spd, ratio)) in points.iter().enumerate() {
                let off = 5 + i * 4;
                let s = if i == 0 { 0u16 } else { spd };
                let r = (ratio.clamp(0.1, 6.0) * 100.0).round() as u16;
                payload[off..off + 2].copy_from_slice(&s.to_le_bytes());
                payload[off + 2..off + 4].copy_from_slice(&r.to_le_bytes());
            }
            self.send_raw(Cmd::DynamicSensitivity, 27, 25, &payload, false)?;
        }
        st.dynamic_sens.enabled = enabled;
        st.dynamic_sens.mode = mode.min(3);
        st.dynamic_sens.points = points;
        Ok(())
    }

    pub fn set_turn_around(&mut self, direction: u8, count: u16, duration_ms: u16, st: &mut MouseState) -> Result<(), String> {
        let hw_dir = if direction == 1 { 0u8 } else { 1u8 };
        let dur = duration_ms.clamp(10, 60000);
        let cnt = count.clamp(1, 65535);
        let [d0, d1] = dur.to_le_bytes();
        let [c0, c1] = cnt.to_le_bytes();
        self.send_raw(Cmd::Turn180Setting, 9, 7, &[1, 1, hw_dir, d0, d1, c0, c1], false)?;
        st.turn_around.enabled = true;
        st.turn_around.direction = direction.min(1);
        st.turn_around.count = cnt;
        st.turn_around.duration_ms = dur;
        Ok(())
    }

    pub fn set_profile(&mut self, profile: u8, st: &mut MouseState) -> Result<(), String> {
        self.send_raw(Cmd::SetCurrentMouseConfig, 3, 1, &[profile.min(3)], false)?;
        st.profile = profile.min(3);
        self.refresh_all(st)
    }

    pub fn set_button(&mut self, ui_index: usize, func: MouseButtonFn, st: &mut MouseState) -> Result<(), String> {
        if ui_index >= 6 { return Err("Invalid button index".into()); }
        let bm_idx = [0u8, 1, 2, 4, 3, 5][ui_index];
        if !st.supports_button(func) {
            return Err("This mouse has no such button function".into());
        }
        let b = encode_bm_button(func);
        self.send_raw(Cmd::SetButtonKey, 8, 5, &[bm_idx, b[0], b[1], b[2], b[3]], false)?;
        st.buttons[ui_index] = func;
        Ok(())
    }

    pub fn set_button_shortcut(&mut self, ui_index: usize, keys: &[(u8, u16)], st: &mut MouseState) -> Result<(), String> {
        if ui_index >= 6 || keys.is_empty() { return Err("Invalid shortcut".into()); }
        let bm_idx = [0u8, 1, 2, 4, 3, 5][ui_index];
        // Check if media key or keyboard combo
        if keys.len() == 1 && keys[0].0 == 2 {
            let [lo, hi] = keys[0].1.to_le_bytes();
            // SystemKey (class 2): [idx, 2, 0, lo, hi]
            self.send_raw(Cmd::SetButtonKey, 8, 5, &[bm_idx, 2, 0, lo, hi], false)?;
        } else {
            let mut mods = 0u8;
            let mut key0 = 0u8;
            let mut key1 = 0u8;
            for &(_, code) in keys {
                match code {
                    0xE0 => mods |= 1,
                    0xE1 => mods |= 2,
                    0xE2 => mods |= 4,
                    0xE3 => mods |= 8,
                    0xE4 => mods |= 16,
                    0xE5 => mods |= 32,
                    0xE6 => mods |= 64,
                    0xE7 => mods |= 128,
                    c => {
                        if key0 == 0 { key0 = c as u8; } else if key1 == 0 { key1 = c as u8; }
                    }
                }
            }
            // Keyboard (class 3): [idx, 3, mods, key0, key1]
            self.send_raw(Cmd::SetButtonKey, 8, 5, &[bm_idx, 3, mods, key0, key1], false)?;
        }
        st.buttons[ui_index] = MouseButtonFn::Shortcut;
        st.shortcuts[ui_index] = keys.to_vec();
        Ok(())
    }

    pub fn write_macro_slot(&mut self, ui_index: usize, mac: &MouseMacro, st: &mut MouseState) -> Result<(), String> {
        if ui_index >= 6 || mac.steps.is_empty() { return Err("Invalid macro".into()); }
        let bm_idx = [0u8, 1, 2, 4, 3, 5][ui_index];
        let start_type = match mac.repeat_mode {
            MacroRepeatMode::StopOnRelease => 1u8,
            MacroRepeatMode::UntilAnyKey => 2,
            MacroRepeatMode::ToggleOnPress => 3,
            MacroRepeatMode::Count(_) => 4,
        };
        let run_count = mac.repeat_count.clamp(1, 99);
        let last = mac.steps.len().min(70) - 1;
        for (i, step) in mac.steps.iter().take(70).enumerate() {
            let key_type = if step.key_type == 3 { 1u8 } else { 0u8 };
            let key_status = if step.is_up { 1u8 } else { 0u8 };
            let [dlo, dhi] = step.delay_ms.to_le_bytes();
            let macro_id = if i == last { (ui_index + 1) as u8 } else { 0 };
            let payload = [
                bm_idx,
                i as u8,
                key_type,
                key_status,
                (step.code & 0xFF) as u8,
                0,
                dlo,
                dhi,
                macro_id,
                start_type,
                run_count,
            ];
            self.send_raw(Cmd::SetMacroKey, 14, 11, &payload, false)?;
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        st.macros[ui_index] = mac.clone();
        st.buttons[ui_index] = MouseButtonFn::Macro(ui_index as u8, mac.repeat_mode);
        Ok(())
    }

    pub fn start_pairing(&mut self) -> Result<(), String> {
        let _ = self.send_raw(Cmd::ClearDonglePairInfo, 3, 0, &[], true);
        self.send_raw(Cmd::SetDonglePairMode, 3, 0, &[], true)?;
        Ok(())
    }

    pub fn get_pairing_status(&self) -> Result<(u8, u8), String> {
        let r = self.send_raw(Cmd::GetDonglePairStatus, 3, 1, &[], true)?;
        Ok((r[7], 0))
    }

    pub fn exit_pairing(&self) -> Result<(), String> {
        let _ = self.send_raw(Cmd::ClearDonglePairInfo, 3, 0, &[], true);
        Ok(())
    }

    pub fn factory_reset(&mut self, st: &mut MouseState) -> Result<(), String> {
        self.send_raw(Cmd::Reset, 2, 1, &[], false)?;
        std::thread::sleep(std::time::Duration::from_millis(450));
        self.refresh_all(st)
    }
}

fn apply_bitmouse_identity(st: &mut MouseState) {
    if let Some(info) = lookup_cid_mid(MouseProtocol::BitMouse, st.cid, st.mid) {
        if !info.name.is_empty() && info.name != "Mouse" {
            st.product_name = info.name.into();
        }
        st.sensor = info.sensor;
        let dongle_bits = st.features & (feat::SINGLE_RGB_DONGLE | feat::NO_DONGLE_RGB);
        st.features = info.features | dongle_bits;
    }
}

pub fn decode_report_rate(raw: u8) -> u32 {
    match raw {
        0 => 1000,
        1 => 500,
        2 => 250,
        3 => 125,
        4 => 8000,
        5 => 4000,
        6 => 2000,
        _ => 1000,
    }
}

pub fn encode_report_rate(hz: u32) -> u8 {
    match hz {
        125 => 3,
        250 => 2,
        500 => 1,
        1000 => 0,
        2000 => 6,
        4000 => 5,
        8000 => 4,
        _ => 0,
    }
}

pub fn encode_bm_center(val: i8) -> u8 {
    let v = val.clamp(-100, 100) as i32;
    if v == 0 {
        0
    } else if v > 0 {
        v as u8
    } else {
        (101 + ((-v - 1) * 100 + 49) / 99) as u8
    }
}

pub fn decode_bm_center(raw: u8) -> i8 {
    let r = raw.min(201) as i32;
    if r == 0 {
        0
    } else if r <= 100 {
        r as i8
    } else {
        (-1 - ((r - 101) * 99 + 50) / 100).max(-100) as i8
    }
}

fn decode_bm_button(b: &[u8], ui_idx: usize) -> MouseButtonFn {
    match b[0] {
        0 => match ui_idx {
            0 => MouseButtonFn::LeftClick,
            1 => MouseButtonFn::RightClick,
            2 => MouseButtonFn::MiddleClick,
            3 => MouseButtonFn::Forward,
            4 => MouseButtonFn::Back,
            _ => MouseButtonFn::DpiCycle,
        },
        1 => match b[2] {
            0 => MouseButtonFn::LeftClick,
            1 => MouseButtonFn::RightClick,
            2 => MouseButtonFn::MiddleClick,
            3 => MouseButtonFn::Back,
            4 => MouseButtonFn::Forward,
            5 => MouseButtonFn::DpiCycle,
            _ => MouseButtonFn::Custom(1, b[2] as u16),
        },
        2 | 3 => MouseButtonFn::Shortcut,
        4 => MouseButtonFn::Macro(b[3].saturating_sub(1), MacroRepeatMode::Count(1)),
        5 => MouseButtonFn::Firepower {
            count: b[2],
            interval_ms: u16::from_le_bytes([b[3], b[4]]).min(255) as u8,
        },
        6 => MouseButtonFn::TurnAround,
        10 => MouseButtonFn::DpiCycle,
        11 => MouseButtonFn::DpiPlus,
        12 => MouseButtonFn::DpiMinus,
        13 => MouseButtonFn::WheelUp,
        14 => MouseButtonFn::WheelDown,
        15 => MouseButtonFn::ScrollLeft,
        16 => MouseButtonFn::ScrollRight,
        17..=21 => MouseButtonFn::ProfileSwitch,
        255 => MouseButtonFn::Disable,
        t => MouseButtonFn::Custom(t, ((b[1] as u16) << 8) | b[2] as u16),
    }
}

fn encode_bm_button(func: MouseButtonFn) -> [u8; 4] {
    // Returns [keyClass, byte2, byte3, byte4] matching SetButtonKey payload bytes 1..5
    match func {
        MouseButtonFn::LeftClick => [1, 0, 0, 0],
        MouseButtonFn::RightClick => [1, 0, 1, 0],
        MouseButtonFn::MiddleClick => [1, 0, 2, 0],
        MouseButtonFn::Back => [1, 0, 3, 0],
        MouseButtonFn::Forward => [1, 0, 4, 0],
        MouseButtonFn::DpiCycle => [10, 0, 0, 0],
        MouseButtonFn::DpiPlus => [11, 0, 0, 0],
        MouseButtonFn::DpiMinus => [12, 0, 0, 0],
        MouseButtonFn::WheelUp => [13, 0, 0, 0],
        MouseButtonFn::WheelDown => [14, 0, 0, 0],
        MouseButtonFn::ScrollLeft => [15, 0, 0, 0],
        MouseButtonFn::ScrollRight => [16, 0, 0, 0],
        MouseButtonFn::ProfileSwitch => [21, 0, 0, 0],
        MouseButtonFn::TurnAround => [6, 0, 0, 0],
        MouseButtonFn::Firepower { interval_ms, count } => [5, count.max(1), interval_ms, 0],
        MouseButtonFn::Disable => [255, 0, 0, 0],
        _ => [0, 0, 0, 0],
    }
}
