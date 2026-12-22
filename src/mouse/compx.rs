//! Compx / JmServe HID mouse driver (VGN, VXE, and ATK Compx lineup).
//! Supports VIDs `0x3554`, `0x373B`, `0x391D`, UsagePages `0xFF02` & `0xFF04` (Report ID `0x08`).

use std::cell::Cell;

use crate::win_hid::HidDevice;

use super::battery::{BatteryEstimator, BatteryReading};
use super::catalog::{feat, lookup_cid_mid, MouseProtocol, SensorType};
use super::vgn;
use super::types::{status, DpiStage, MacroRepeatMode, MouseButtonFn, MouseMacro, MouseMacroStep, MouseState};

pub const REPORT_ID: u8 = 0x08;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    EncryptionData = 1,
    DeviceOnLine = 3,
    BatteryLevel = 4,
    SetWirelessDonglePair = 5,
    GetWirelessDonglePairResult = 6,
    WriteFlashData = 7,
    ReadFlashData = 8,
    ClearSetting = 9,
    StatusChanged = 10,
    GetCurrentConfig = 14,
    SetCurrentConfig = 15,
    GetMouseCidMid = 16,
    ReadVersionId = 18,
    DongleExitPair = 19,
    Set4kRgbMode = 20,
    Get4kRgbMode = 21,
    SetLongRangeMode = 22,
    GetLongRangeMode = 23,
    SetDongleLightMode = 24,
    GetDongleLightMode = 25,
    GetDongleVersion = 29,
}

pub mod eeprom {
    pub const REPORT_RATE: u16 = 0;
    pub const MAX_DPI_STAGE: u16 = 2;
    pub const CURRENT_DPI: u16 = 4;
    pub const BHOP: u16 = 6;
    pub const BUTTON_OP_MODE: u16 = 8;
    pub const LOD: u16 = 10;
    pub const DPI_VALUE: u16 = 12;
    pub const DPI_COLOR: u16 = 44;
    pub const DPI_EFFECT_MODE: u16 = 76;
    pub const DPI_EFFECT_BRIGHTNESS: u16 = 78;
    pub const DPI_EFFECT_SPEED: u16 = 80;
    pub const DPI_EFFECT_STATE: u16 = 82;
    pub const KEY_FUNCTION: u16 = 96;
    pub const DECORATION_LIGHT: u16 = 160;
    pub const DECORATION_LIGHT_STATE: u16 = 167;
    pub const DEBOUNCE_TIME: u16 = 169;
    pub const MOTION_SYNC: u16 = 171;
    pub const SLEEP_TIME: u16 = 173;
    pub const ANGLE_SNAPPING: u16 = 175;
    pub const RIPPLE_CONTROL: u16 = 177;
    pub const PERFORMANCE_STATE: u16 = 181;
    pub const PERFORMANCE_TIME: u16 = 183;
    pub const SENSOR_MODE: u16 = 185;
    pub const ANGLE_TUNE: u16 = 189;
    pub const ANGLE_TUNE_STATE: u16 = 191;
    pub const TURN_AROUND: u16 = 195;
    pub const SENSOR_FPS_20K: u16 = 225;
    pub const ROLLING_DELAY: u16 = 227;
    pub const SHORTCUT_KEY: u16 = 256;
    pub const MACRO: u16 = 768;
    // Extended ATK EEPROM addresses (PAW3955 Master / ATK HUB V3)
    pub const PAW3955_DPI_BASE: u16 = 6912;
    pub const DYNAMIC_SENSITIVITY: u16 = 6960;
    pub const DYNAMIC_SENSITIVITY_POINTS: u16 = 6964;
    pub const SENSOR_CENTER_POINT: u16 = 6984;
    pub const FAST_TRIGGER_DEBOUNCE: u16 = 6988;
    pub const SENSOR_CENTER_POINT_V2: u16 = 6992;
}

pub struct CompxDriver {
    device: HidDevice,
    flash: [u8; 256],
    button_op_mode_raw: u8,
    status_flags: Cell<u8>,
}

impl CompxDriver {
    pub fn new(device: HidDevice) -> Self {
        Self {
            device,
            flash: [0xFF; 256],
            button_op_mode_raw: 0x80,
            status_flags: Cell::new(0),
        }
    }

    pub fn calc_crc(bytes: &[u8]) -> u8 {
        if bytes.is_empty() {
            return 85;
        }
        let sum = bytes[..bytes.len() - 1]
            .iter()
            .fold(0u8, |acc, &b| acc.wrapping_add(b));
        85u8.wrapping_sub(sum)
    }

    pub fn calc_packet_crc(pkt16: &[u8; 16]) -> u8 {
        Self::calc_crc(pkt16).wrapping_sub(REPORT_ID)
    }

    #[inline]
    fn crc_valid(val: u8, crc: u8) -> bool {
        crc == 85u8.wrapping_sub(val)
    }

    fn send_packet(&self, pkt: &[u8; 16]) -> Result<[u8; 16], String> {
        let mut out = [0u8; 17];
        out[0] = REPORT_ID;
        out[1..17].copy_from_slice(pkt);

        let check_len = if pkt[0] == Command::ReadFlashData as u8
            || pkt[0] == Command::WriteFlashData as u8
        {
            5
        } else {
            3
        };

        for _attempt in 0..5 {
            self.device
                .write(&out)
                .map_err(|e| format!("HID write failed: {e}"))?;

            for _ in 0..8 {
                let mut buf = [0u8; 32];
                let n = self
                    .device
                    .read_timeout(&mut buf, 120)
                    .map_err(|e| format!("HID read failed: {e}"))?;
                if n == 0 {
                    break;
                }
                let slice = if buf[0] == REPORT_ID && n >= 17 {
                    &buf[1..17]
                } else if n >= 16 {
                    &buf[0..16]
                } else {
                    continue;
                };
                self.note_status(slice);
                if slice[0] == pkt[0]
                    && (slice[1] == 1 || slice[..check_len] == pkt[..check_len])
                {
                    let mut resp = [0u8; 16];
                    resp.copy_from_slice(slice);
                    return Ok(resp);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        Err(format!("Timeout waiting for mouse reply (cmd 0x{:02X})", pkt[0]))
    }

    fn send_cmd(&self, cmd: Command, payload: &[u8]) -> Result<[u8; 16], String> {
        let mut pkt = [0u8; 16];
        pkt[0] = cmd as u8;
        let len = payload.len().min(10);
        pkt[4] = len as u8;
        pkt[5..5 + len].copy_from_slice(&payload[..len]);
        pkt[15] = Self::calc_packet_crc(&pkt);
        self.send_packet(&pkt)
    }

    fn note_status(&self, report: &[u8]) {
        if report[0] == Command::StatusChanged as u8 && report.len() > 5 {
            self.status_flags.set(self.status_flags.get() | report[5]);
        }
    }

    fn read_eeprom_bytes(&self, addr: u16, len: usize) -> Result<Vec<u8>, String> {
        let mut out = Vec::with_capacity(len);
        let mut offset = 0usize;
        while offset < len {
            let chunk = ((len - offset).min(10)) as u8;
            let cur = addr + offset as u16;
            let mut pkt = [0u8; 16];
            pkt[0] = Command::ReadFlashData as u8;
            pkt[2] = (cur >> 8) as u8;
            pkt[3] = (cur & 0xFF) as u8;
            pkt[4] = chunk;
            pkt[15] = Self::calc_packet_crc(&pkt);

            let resp = self.send_packet(&pkt)?;
            if resp[1] != 0 {
                return Err(format!("Mouse rejected EEPROM read at 0x{cur:04X} (status {})", resp[1]));
            }
            let rlen = (resp[4] as usize).min(chunk as usize);
            out.extend_from_slice(&resp[5..5 + rlen]);
            offset += chunk as usize;
        }
        Ok(out)
    }

    fn read_flash_range(&mut self, start: u16, end: u16) -> Result<(), String> {
        let bytes = self.read_eeprom_bytes(start, (end - start) as usize)?;
        for (i, &b) in bytes.iter().enumerate() {
            let idx = start as usize + i;
            if idx < self.flash.len() {
                self.flash[idx] = b;
            }
        }
        Ok(())
    }

    fn write_eeprom_u8(&mut self, addr: u16, val: u8) -> Result<(), String> {
        let mut pkt = [0u8; 16];
        pkt[0] = Command::WriteFlashData as u8;
        pkt[2] = (addr >> 8) as u8;
        pkt[3] = (addr & 0xFF) as u8;
        pkt[4] = 2;
        pkt[5] = val;
        pkt[6] = 85u8.wrapping_sub(val);
        pkt[15] = Self::calc_packet_crc(&pkt);

        let resp = self.send_packet(&pkt)?;
        if resp[1] != 0 {
            return Err(format!("Mouse rejected EEPROM write at 0x{addr:04X} (status {})", resp[1]));
        }
        let a = addr as usize;
        if a + 1 < self.flash.len() {
            self.flash[a] = val;
            self.flash[a + 1] = pkt[6];
        }
        Ok(())
    }

    fn write_eeprom_slice(&mut self, addr: u16, data: &[u8]) -> Result<(), String> {
        for (chunk_idx, chunk) in data.chunks(10).enumerate() {
            let cur_addr = addr + (chunk_idx * 10) as u16;
            let mut pkt = [0u8; 16];
            pkt[0] = Command::WriteFlashData as u8;
            pkt[2] = (cur_addr >> 8) as u8;
            pkt[3] = (cur_addr & 0xFF) as u8;
            pkt[4] = chunk.len() as u8;
            pkt[5..5 + chunk.len()].copy_from_slice(chunk);
            pkt[15] = Self::calc_packet_crc(&pkt);

            let resp = self.send_packet(&pkt)?;
            if resp[1] != 0 {
                return Err(format!("Mouse rejected EEPROM write at 0x{cur_addr:04X} (status {})", resp[1]));
            }
        }
        let start = addr as usize;
        if start + data.len() <= self.flash.len() {
            self.flash[start..start + data.len()].copy_from_slice(data);
        }
        Ok(())
    }

    pub fn probe_online(&mut self, st: &mut MouseState, bat: &mut BatteryEstimator) -> Result<bool, String> {
        let online_resp = self.send_cmd(Command::DeviceOnLine, &[])?;
        if online_resp[1] != 0 {
            return Err(format!("DeviceOnLine rejected by mouse (status {})", online_resp[1]));
        }
        st.online = online_resp[5] == 1;
        st.radio_addr = [online_resp[8], online_resp[7], online_resp[6]];
        // Like VHUB, keep the battery smoothing state while the mouse is asleep or on its
        // other connection; it continues from there when the mouse answers again.
        let _ = bat;
        Ok(st.online)
    }

    pub fn refresh_battery(&mut self, st: &mut MouseState, bat: &mut BatteryEstimator) -> Result<(), String> {
        if !self.probe_online(st, bat)? {
            return Ok(());
        }
        let resp = self.send_cmd(Command::BatteryLevel, &[])?;
        if resp[1] == 0 {
            let reading = BatteryReading {
                raw_level: resp[5].min(100),
                charging: resp[6] == 1,
                voltage_mv: ((resp[7] as u16) << 8) | (resp[8] as u16),
            };
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let key = battery_key(st);
            st.battery_has_voltage = reading.voltage_mv > 0;
            st.battery_level = bat.observe(&key, reading, now);
            st.battery_voltage_level = bat.voltage_level();
            st.battery_raw_level = reading.raw_level;
            st.battery_charging = reading.charging;
            st.battery_voltage_mv = reading.voltage_mv;
        }
        Ok(())
    }

    pub fn refresh_tray_summary(&mut self, st: &mut MouseState, bat: &mut BatteryEstimator) -> Result<(), String> {
        self.refresh_battery(st, bat)?;
        if !st.online {
            return Ok(());
        }
        // Identify model/sensor via CID/MID so DPI decode is exact even on PAW3950Ultra/PAW3955Master!
        if let Ok(cm) = self.send_cmd(Command::GetMouseCidMid, &[]) {
            if cm[1] == 0 && (cm[5] != 0 || cm[6] != 0) {
                st.cid = cm[5];
                st.mid = cm[6];
                apply_cid_mid_identity(st);
            }
        }
        self.read_flash_range(eeprom::REPORT_RATE, eeprom::CURRENT_DPI + 2)?;
        st.max_dpi_stages = self.flash[eeprom::MAX_DPI_STAGE as usize].clamp(1, 8);
        st.current_dpi_stage = self.flash[eeprom::CURRENT_DPI as usize].min(7);
        if st.sensor.uses_extended_dpi() {
            // Also decodes the report rate shown in the tray tooltip.
            self.parse_flash_into_state(st);
            let idx = st.current_dpi_stage as usize;
            let _ = self.read_paw3955_dpi_stage(idx, st);
        } else {
            let dpi_end = eeprom::DPI_VALUE + (st.max_dpi_stages as u16) * 4;
            self.read_flash_range(eeprom::DPI_VALUE, dpi_end)?;
            self.parse_flash_into_state(st);
        }
        Ok(())
    }

    pub fn poll_status(&mut self, st: &mut MouseState, bat: &mut BatteryEstimator) -> Result<u8, String> {
        for _ in 0..16 {
            let mut buf = [0u8; 32];
            let n = self.device.read_timeout(&mut buf, 0).map_err(|e| format!("HID read failed: {e}"))?;
            if n == 0 {
                break;
            }
            let slice = if buf[0] == REPORT_ID && n >= 17 { &buf[1..17] } else { &buf[..n.min(16)] };
            if slice.len() >= 6 {
                self.note_status(slice);
            }
        }
        let flags = self.status_flags.replace(0);
        if flags & status::PROFILE != 0 {
            self.read_flash_range(0, 256)?;
            if let Ok(prof) = self.send_cmd(Command::GetCurrentConfig, &[]) {
                if prof[1] == 0 {
                    st.profile = prof[5];
                }
            }
            self.parse_flash_into_state(st);
            if st.sensor.uses_extended_dpi() {
                let _ = self.read_all_paw3955_dpi(st);
            }
            self.read_button_slots(st);
        } else if flags & (status::DPI | status::REPORT_RATE | status::DPI_LIGHT | status::LIGHT) != 0 {
            if flags & status::REPORT_RATE != 0 {
                self.read_flash_range(eeprom::REPORT_RATE, eeprom::REPORT_RATE + 2)?;
            }
            if flags & status::DPI != 0 {
                self.read_flash_range(eeprom::CURRENT_DPI, eeprom::CURRENT_DPI + 2)?;
            }
            if flags & status::DPI_LIGHT != 0 {
                self.read_flash_range(eeprom::DPI_EFFECT_MODE, eeprom::DPI_EFFECT_STATE + 2)?;
            }
            if flags & status::LIGHT != 0 {
                self.read_flash_range(eeprom::DECORATION_LIGHT, eeprom::DECORATION_LIGHT_STATE + 2)?;
            }
            self.parse_flash_into_state(st);
        }
        if flags & status::BATTERY != 0 {
            self.refresh_battery(st, bat)?;
        }
        Ok(flags)
    }

    pub fn refresh_all(&mut self, st: &mut MouseState, bat: &mut BatteryEstimator) -> Result<(), String> {
        // 1. EncryptionData -> connection type, fallback CID/MID
        let enc = self.send_cmd(Command::EncryptionData, &[0x1A, 0x2B, 0x3C, 0x4D, 0, 0, 0, 0])?;
        if enc[1] == 0 {
            st.cid = enc[9];
            st.mid = enc[10];
            st.conn_type = enc[11];
            match st.conn_type {
                2 => { st.is_wired = true; st.max_report_rate = 1000; }
                6 => { st.is_wired = true; st.max_report_rate = 2000; }
                7 => { st.is_wired = true; st.max_report_rate = 4000; }
                3 => { st.is_wired = true; st.max_report_rate = 8000; }
                0 => { st.is_wired = false; st.max_report_rate = 1000; }
                4 => { st.is_wired = false; st.max_report_rate = 2000; }
                1 => { st.is_wired = false; st.max_report_rate = 4000; }
                5 => { st.is_wired = false; st.max_report_rate = 8000; }
                _ => { st.max_report_rate = 8000; }
            }
            // The receiver remembers its mouse, so the name and picture are right even while
            // the mouse sleeps.
            apply_cid_mid_identity(st);
        }

        // 2. Online & Battery
        self.refresh_battery(st, bat)?;
        if !st.online {
            return Ok(());
        }

        // 3. Authoritative CID/MID (GetMouseCidMid = 0x10)
        if let Ok(cm) = self.send_cmd(Command::GetMouseCidMid, &[]) {
            if cm[1] == 0 && (cm[5] != 0 || cm[6] != 0) {
                st.cid = cm[5];
                st.mid = cm[6];
            }
        }
        apply_cid_mid_identity(st);

        // 4. Firmware versions & runtime feature flags
        if let Ok(ver) = self.send_cmd(Command::ReadVersionId, &[]) {
            if ver[1] == 0 {
                st.fw_device = format!("v{:X}.{:02X}", ver[5], ver[6]);
                // The same bit announces a 13K FPS sensor mode, but how that mode is stored on
                // these mice is unknown (writing it fell back to "Corded"), so it isn't offered.
                if (ver[7] & 0x01) != 0 {
                    st.features |= feat::TURN_AROUND;
                }
            }
        }
        if let Ok(dver) = self.send_cmd(Command::GetDongleVersion, &[]) {
            if dver[1] == 0 {
                st.fw_dongle = format!("v{:X}.{:02X}", dver[5], dver[6]);
            }
        }

        // 5. Profiles
        if let Ok(prof) = self.send_cmd(Command::GetCurrentConfig, &[]) {
            st.support_profiles = prof[1] == 0;
            if prof[1] == 0 {
                st.profile = prof[5];
            }
        }

        // 6. Long-range RF (wireless only)
        if !st.is_wired && st.has_feat(feat::FAR_DISTANCE) {
            if let Ok(lr) = self.send_cmd(Command::GetLongRangeMode, &[]) {
                st.long_range_supported = lr[1] == 0;
                if lr[1] == 0 {
                    st.long_range_mode = lr[5] == 1;
                }
            }
        } else {
            st.long_range_supported = false;
        }

        // 7. Dongle indicator RGB (wireless dongles that support LED)
        let allow_dongle_rgb = !st.is_wired && !st.has_feat(feat::NO_DONGLE_RGB) && (st.max_report_rate >= 4000 || st.has_feat(feat::SINGLE_RGB_DONGLE));
        if allow_dongle_rgb {
            if st.has_feat(feat::SINGLE_RGB_DONGLE) {
                if let Ok(r) = self.send_cmd(Command::Get4kRgbMode, &[]) {
                    if r[1] == 0 {
                        st.dongle_led.supported = true;
                        st.dongle_led.single_rgb = true;
                        st.dongle_led.mode = r[5].min(3);
                    }
                }
            } else if let Ok(r) = self.send_cmd(Command::GetDongleLightMode, &[]) {
                if r[1] == 0 {
                    st.dongle_led.supported = true;
                    st.dongle_led.single_rgb = false;
                    st.dongle_led.mode = r[5];
                    st.dongle_led.color = [r[6], r[7], r[8]];
                    st.dongle_led.speed = decode_059(r[9]);
                    st.dongle_led.brightness = decode_059(r[10]);
                    st.dongle_led.sleep_idx = match r[11] { 1 => 0, 5 => 1, 10 => 2, _ => 0 };
                }
            }
        }

        // 8. Core 256-byte EEPROM dump
        self.read_flash_range(0, 256)?;
        self.parse_flash_into_state(st);

        // 9. Extended ATK EEPROM blocks (only when supported by sensor / model!)
        if st.sensor.uses_extended_dpi() {
            let _ = self.read_all_paw3955_dpi(st);
            let _ = self.read_dynamic_sensitivity(st);
        }
        if st.has_feat(feat::FAST_TRIGGER) {
            if let Ok(ft) = self.read_eeprom_bytes(eeprom::FAST_TRIGGER_DEBOUNCE, 4) {
                if ft.len() == 4 {
                    if Self::crc_valid(ft[0], ft[1]) {
                        st.fast_trigger.supported = true;
                        st.fast_trigger.left_ms = ft[0].min(20);
                    }
                    if Self::crc_valid(ft[2], ft[3]) {
                        st.fast_trigger.supported = true;
                        st.fast_trigger.right_ms = ft[2].min(20);
                    }
                }
            }
        }
        if st.has_feat(feat::SENSOR_CENTER_POINT_V2) {
            if let Ok(cp) = self.read_eeprom_bytes(eeprom::SENSOR_CENTER_POINT_V2, 5) {
                if cp.len() == 5 && Self::crc_valid(cp[0], cp[1]) {
                    let x = cp[2] as i8;
                    let y = cp[3] as i8;
                    if Self::crc_valid((x as i16 + y as i16) as u8, cp[4]) && x.abs() <= 100 && y.abs() <= 100 {
                        st.center_point.supported = true;
                        st.center_point.is_v2 = true;
                        st.center_point.enabled = cp[0] == 1;
                        st.center_point.x = x;
                        st.center_point.y = y;
                    }
                }
            }
        } else if st.sensor == SensorType::Paw3955Master && st.has_feat(feat::SENSOR_CENTER_POINT) {
            if let Ok(cp) = self.read_eeprom_bytes(eeprom::SENSOR_CENTER_POINT, 4) {
                if cp.len() == 4 && Self::crc_valid(cp[0], cp[1]) && Self::crc_valid(cp[2], cp[3]) {
                    st.center_point.supported = true;
                    st.center_point.is_v2 = false;
                    st.center_point.enabled = cp[0] == 1;
                    st.center_point.x = 0;
                    st.center_point.y = -decode_center_v1(cp[2]);
                }
            }
        }

        // 10. Macros and shortcuts bound to buttons
        self.read_button_slots(st);

        Ok(())
    }

    fn parse_flash_into_state(&mut self, st: &mut MouseState) {
        let f = &self.flash;
        let rr_raw = f[eeprom::REPORT_RATE as usize];
        let rr = if rr_raw >= 16 {
            (rr_raw as u32 / 16) * 2000
        } else if rr_raw > 0 {
            1000 / rr_raw as u32
        } else {
            1000
        };
        st.report_rate_hz = rr.min(st.max_report_rate);

        st.max_dpi_stages = f[eeprom::MAX_DPI_STAGE as usize].clamp(1, 8);
        st.current_dpi_stage = f[eeprom::CURRENT_DPI as usize].min(7);
        st.lod = f[eeprom::LOD as usize];

        // Bhop (addr 6..8)
        let bh_v = f[eeprom::BHOP as usize];
        let bh_c = f[eeprom::BHOP as usize + 1];
        if Self::crc_valid(bh_v, bh_c) && (st.cid == 1 || st.has_feat(feat::MOUSE_BHOP)) && st.mid != 26 {
            let ms = (bh_v as u16) * 10;
            st.bhop.supported = true;
            st.bhop.enabled = ms > 0;
            st.bhop.time_ms = ms;
        }

        // Button Operation Mode (addr 8..10): bit 7 = DPI toggle, bits 0..1 = Fast Trigger L/R
        let op_v = f[eeprom::BUTTON_OP_MODE as usize];
        let op_c = f[eeprom::BUTTON_OP_MODE as usize + 1];
        if Self::crc_valid(op_v, op_c) {
            self.button_op_mode_raw = op_v;
            if st.has_feat(feat::DPI_TOGGLE) {
                st.dpi_toggle_supported = true;
                st.dpi_toggle_enabled = (op_v & 0x80) != 0;
            }
            if st.has_feat(feat::FAST_TRIGGER) {
                st.fast_trigger.supported = true;
                st.fast_trigger.left_enabled = (op_v & 0x01) != 0;
                st.fast_trigger.right_enabled = (op_v & 0x02) != 0;
            }
        }

        // DPI stages & colors
        for i in 0..8 {
            let caddr = eeprom::DPI_COLOR as usize + i * 4;
            let color = [f[caddr], f[caddr + 1], f[caddr + 2]];
            if !st.sensor.uses_extended_dpi() {
                let addr = eeprom::DPI_VALUE as usize + i * 4;
                let (x, y) = st.sensor.decode_compx_dpi(f[addr], f[addr + 1], f[addr + 2]);
                st.dpis[i] = DpiStage { x, y, color };
            } else {
                st.dpis[i].color = color;
            }
        }

        // DPI indicator LED (addr 76..84)
        st.dpi_led.supported = st.has_feat(feat::DPI_RGB);
        let dpi_en = f[eeprom::DPI_EFFECT_STATE as usize] == 1;
        st.dpi_led.enabled = dpi_en;
        st.dpi_led.mode = if dpi_en { f[eeprom::DPI_EFFECT_MODE as usize].clamp(1, 2) } else { 0 };
        st.dpi_led.brightness = match f[eeprom::DPI_EFFECT_BRIGHTNESS as usize] {
            0..=64 => 0,
            65..=192 => 1,
            _ => 2,
        };
        st.dpi_led.speed = match f[eeprom::DPI_EFFECT_SPEED as usize] {
            0..=2 => 0,
            3..=4 => 1,
            _ => 2,
        };

        // Decoration LED (addr 160..167)
        if st.has_feat(feat::DECORATION_LIGHT) {
            let d = &f[eeprom::DECORATION_LIGHT as usize..eeprom::DECORATION_LIGHT as usize + 7];
            if Self::calc_crc(d) == d[6] {
                st.decoration_led.supported = true;
                // A separate byte switches the light off without losing its mode.
                let s = eeprom::DECORATION_LIGHT_STATE as usize;
                let off = f[s] == 0 && Self::crc_valid(f[s], f[s + 1]);
                st.decoration_led.mode = if off { 0 } else { d[0] };
                st.decoration_led.color = [d[1], d[2], d[3]];
                st.decoration_led.speed = decode_059(d[4]);
                st.decoration_led.brightness = decode_059(d[5]);
            }
        }

        st.debounce_ms = f[eeprom::DEBOUNCE_TIME as usize].min(30);
        st.min_debounce_ms = if st.has_feat(feat::NO_ZERO_DEBOUNCE) { 1 } else { 0 };
        st.motion_sync = f[eeprom::MOTION_SYNC as usize] == 1;
        st.sleep_time_raw = f[eeprom::SLEEP_TIME as usize];
        st.sleep_time_secs = (st.sleep_time_raw as u16) * 10;
        st.angle_snapping = f[eeprom::ANGLE_SNAPPING as usize] == 1;
        st.ripple_control = f[eeprom::RIPPLE_CONTROL as usize] == 1;
        st.performance_state = f[eeprom::PERFORMANCE_STATE as usize] == 1;
        st.performance_minutes = f[eeprom::PERFORMANCE_TIME as usize];
        st.sensor_mode = f[eeprom::SENSOR_MODE as usize];

        let fps_a = eeprom::SENSOR_FPS_20K as usize;
        if Self::crc_valid(f[fps_a], f[fps_a + 1]) {
            st.fps_20k = f[fps_a] == 1;
        }

        // Rolling delay (addr 227..229)
        let rd_a = eeprom::ROLLING_DELAY as usize;
        // VGN mice other than the PAW3955 ones hold a valid value here but ignore it.
        let vgn_ignores_it = vgn::lookup(st.vid, st.pid, st.cid, st.mid).is_some() && !st.has_feat(feat::WHEEL_DEBOUNCE);
        if Self::crc_valid(f[rd_a], f[rd_a + 1]) && !vgn_ignores_it {
            st.rolling_delay_supported = true;
            st.rolling_delay = f[rd_a];
        }

        // Sensor angle (addr 189..193)
        let ang_a = eeprom::ANGLE_TUNE as usize;
        let ang_s = eeprom::ANGLE_TUNE_STATE as usize;
        if st.has_feat(feat::SENSOR_ANGLE)
            && Self::crc_valid(f[ang_a], f[ang_a + 1])
            && Self::crc_valid(f[ang_s], f[ang_s + 1])
        {
            st.angle_tune_supported = st.cid == 1 || !(st.mid <= 16 || [25, 26, 27].contains(&st.mid));
            st.angle_tune_deg = f[ang_a] as i8;
            st.angle_tune_enabled = f[ang_s] == 1;
        } else {
            st.angle_tune_supported = false;
        }

        // Turn-Around 180° (addr 195..200)
        if st.has_feat(feat::TURN_AROUND) {
            let ta = &f[eeprom::TURN_AROUND as usize..eeprom::TURN_AROUND as usize + 5];
            let sum = ta[..4].iter().fold(0u8, |a, &b| a.wrapping_add(b));
            let w0 = u16::from_le_bytes([ta[0], ta[1]]);
            let dur = u16::from_le_bytes([ta[2], ta[3]]);
            let count = w0 & 0x7FFF;
            if ta[4] == 85u8.wrapping_sub(sum) && (100..=6000).contains(&count) && (100..=1000).contains(&dur) {
                st.turn_around.supported = true;
                st.turn_around.direction = (w0 >> 15) as u8;
                st.turn_around.count = count;
                st.turn_around.duration_ms = dur;
            }
        }

        for i in 0..6 {
            let kaddr = eeprom::KEY_FUNCTION as usize + i * 4;
            let param = ((f[kaddr + 1] as u16) << 8) | (f[kaddr + 2] as u16);
            st.buttons[i] = MouseButtonFn::from_compx_raw(f[kaddr], param);
        }
    }

    fn read_paw3955_dpi_stage(&self, idx: usize, st: &mut MouseState) -> Result<(), String> {
        let addr = eeprom::PAW3955_DPI_BASE + (idx as u16) * 6;
        let b = self.read_eeprom_bytes(addr, 6)?;
        if b.len() == 6 {
            let (x, y) = decode_paw3955_dpi(&b);
            st.dpis[idx].x = x;
            st.dpis[idx].y = y;
        }
        Ok(())
    }

    fn read_all_paw3955_dpi(&self, st: &mut MouseState) -> Result<(), String> {
        for i in 0..8 {
            self.read_paw3955_dpi_stage(i, st)?;
        }
        Ok(())
    }

    fn read_dynamic_sensitivity(&self, st: &mut MouseState) -> Result<(), String> {
        if !st.has_feat(feat::DYNAMIC_SENSITIVITY) {
            return Ok(());
        }
        let hdr = self.read_eeprom_bytes(eeprom::DYNAMIC_SENSITIVITY, 4)?;
        if hdr.len() == 4 && Self::crc_valid(hdr[0], hdr[1]) && Self::crc_valid(hdr[2], hdr[3]) {
            st.dynamic_sens.supported = true;
            st.dynamic_sens.enabled = hdr[0] == 1;
            st.dynamic_sens.mode = hdr[2].min(3);
            for i in 0..5 {
                if let Ok(pt) = self.read_eeprom_bytes(eeprom::DYNAMIC_SENSITIVITY_POINTS + (i as u16) * 4, 4) {
                    if pt.len() == 4 && Self::calc_crc(&pt) == pt[3] {
                        let ratio_raw = u16::from_le_bytes([pt[0], pt[1]]);
                        let speed = if i == 0 { 0 } else { pt[2] as u16 };
                        st.dynamic_sens.points[i] = (speed, (ratio_raw as f32) / 100.0);
                    }
                }
            }
        }
        Ok(())
    }

    // === Setters ===

    pub fn set_report_rate(&mut self, hz: u32, st: &mut MouseState) -> Result<(), String> {
        let clamped = hz.min(st.max_report_rate).max(125);
        let raw = if clamped <= 1000 { (1000 / clamped) as u8 } else { ((clamped / 2000) * 16) as u8 };
        self.write_eeprom_u8(eeprom::REPORT_RATE, raw)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_current_dpi_stage(&mut self, stage: u8, st: &mut MouseState) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::CURRENT_DPI, stage.min(st.max_dpi_stages.saturating_sub(1)))?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_max_dpi_stages(&mut self, count: u8, st: &mut MouseState) -> Result<(), String> {
        let count = count.clamp(1, st.dpi_stage_limit);
        // Never leave the mouse on a level that is about to disappear.
        if st.current_dpi_stage >= count {
            self.write_eeprom_u8(eeprom::CURRENT_DPI, count - 1)?;
        }
        self.write_eeprom_u8(eeprom::MAX_DPI_STAGE, count)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_dpi_xy(&mut self, index: usize, dpi_x: u32, dpi_y: u32, st: &mut MouseState) -> Result<(), String> {
        if index >= 8 {
            return Err("Invalid DPI stage".into());
        }
        if st.sensor.uses_extended_dpi() {
            let x = st.sensor.snap_dpi(dpi_x);
            let y = st.sensor.snap_dpi(dpi_y);
            let data = encode_paw3955_dpi(st.sensor, x, y);
            let addr = eeprom::PAW3955_DPI_BASE + (index as u16) * 6;
            self.write_eeprom_slice(addr, &data)?;
            st.dpis[index].x = x;
            st.dpis[index].y = y;
            return Ok(());
        }
        let (x_lo, y_lo, ex) = st.sensor.encode_compx_dpi(dpi_x, dpi_y);
        let mut data = [x_lo, y_lo, ex, 0];
        data[3] = Self::calc_crc(&data);
        let addr = eeprom::DPI_VALUE + (index as u16) * 4;
        self.write_eeprom_slice(addr, &data)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_dpi_color(&mut self, index: usize, rgb: [u8; 3], st: &mut MouseState) -> Result<(), String> {
        if index >= 8 {
            return Err("Invalid DPI stage".into());
        }
        let mut data = [rgb[0], rgb[1], rgb[2], 0];
        data[3] = Self::calc_crc(&data);
        let addr = eeprom::DPI_COLOR + (index as u16) * 4;
        self.write_eeprom_slice(addr, &data)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_dpi_led(&mut self, mode: u8, brightness: u8, speed: u8, st: &mut MouseState) -> Result<(), String> {
        let enabled = mode != 0;
        let hw_mode = if mode == 2 { 2u8 } else { 1u8 };
        let hw_bri = match brightness { 0 => 16u8, 1 => 128, _ => 255 };
        let hw_spd = match speed { 0 => 1u8, 1 => 3, _ => 5 };
        let buf = [
            hw_mode, 85u8.wrapping_sub(hw_mode),
            hw_bri, 85u8.wrapping_sub(hw_bri),
            hw_spd, 85u8.wrapping_sub(hw_spd),
            enabled as u8, 85u8.wrapping_sub(enabled as u8),
        ];
        self.write_eeprom_slice(eeprom::DPI_EFFECT_MODE, &buf)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_dongle_led(&mut self, mode: u8, color: [u8; 3], brightness: u8, speed: u8, sleep_idx: u8, st: &mut MouseState) -> Result<(), String> {
        if st.dongle_led.single_rgb {
            let mut payload = [0u8; 10];
            payload[0] = mode.min(3);
            let resp = self.send_cmd(Command::Set4kRgbMode, &payload)?;
            if resp[1] != 0 {
                return Err(format!("Dongle rejected LED mode (status {})", resp[1]));
            }
            st.dongle_led.mode = mode.min(3);
            return Ok(());
        }
        let mut payload = [0u8; 10];
        payload[0] = mode;
        payload[1] = color[0];
        payload[2] = color[1];
        payload[3] = color[2];
        payload[4] = encode_059(speed);
        payload[5] = encode_059(brightness);
        payload[6] = match sleep_idx { 0 => 1, 1 => 5, _ => 10 };
        let resp = self.send_cmd(Command::SetDongleLightMode, &payload)?;
        if resp[1] != 0 {
            return Err(format!("Dongle rejected RGB config (status {})", resp[1]));
        }
        st.dongle_led.mode = mode;
        st.dongle_led.color = color;
        st.dongle_led.brightness = brightness;
        st.dongle_led.speed = speed;
        st.dongle_led.sleep_idx = sleep_idx;
        Ok(())
    }

    pub fn set_decoration_led(&mut self, mode: u8, color: [u8; 3], brightness: u8, speed: u8, st: &mut MouseState) -> Result<(), String> {
        // Only mice that keep a valid on/off byte get it written.
        let s = eeprom::DECORATION_LIGHT_STATE as usize;
        let has_switch = self.flash[s] <= 1 && Self::crc_valid(self.flash[s], self.flash[s + 1]);
        if has_switch {
            let on = (mode != 0) as u8;
            if self.flash[s] != on {
                self.write_eeprom_u8(eeprom::DECORATION_LIGHT_STATE, on)?;
            }
        }
        if mode != 0 || !has_switch {
            let mut data = [mode, color[0], color[1], color[2], encode_059(speed), encode_059(brightness), 0];
            data[6] = Self::calc_crc(&data);
            self.write_eeprom_slice(eeprom::DECORATION_LIGHT, &data)?;
        }
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_lod(&mut self, lod: u8, st: &mut MouseState) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::LOD, lod)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_debounce(&mut self, ms: u8, st: &mut MouseState) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::DEBOUNCE_TIME, ms.clamp(st.min_debounce_ms, 30))?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_motion_sync(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::MOTION_SYNC, on as u8)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_angle_snapping(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::ANGLE_SNAPPING, on as u8)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_ripple_control(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::RIPPLE_CONTROL, on as u8)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_sleep_time_secs(&mut self, secs: u16, st: &mut MouseState) -> Result<(), String> {
        let raw = (secs / 10).clamp(1, 255) as u8;
        self.write_eeprom_u8(eeprom::SLEEP_TIME, raw)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_sensor_mode(&mut self, mode: u8, st: &mut MouseState) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::SENSOR_MODE, mode.min(2))?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_performance_state(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::PERFORMANCE_STATE, on as u8)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_performance_minutes(&mut self, mins: u8, st: &mut MouseState) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::PERFORMANCE_TIME, mins.clamp(1, 60))?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_fps_20k(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::SENSOR_FPS_20K, on as u8)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_angle_tune(&mut self, enabled: bool, deg: i8, st: &mut MouseState) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::ANGLE_TUNE_STATE, enabled as u8)?;
        self.write_eeprom_u8(eeprom::ANGLE_TUNE, deg as u8)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_dpi_toggle_enabled(&mut self, enabled: bool, st: &mut MouseState) -> Result<(), String> {
        let next = if enabled { self.button_op_mode_raw | 0x80 } else { self.button_op_mode_raw & 0x7F };
        self.write_eeprom_u8(eeprom::BUTTON_OP_MODE, next)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_fast_trigger(&mut self, left_on: bool, right_on: bool, left_ms: u8, right_ms: u8, st: &mut MouseState) -> Result<(), String> {
        let mut next = self.button_op_mode_raw & !0x03;
        if left_on { next |= 0x01; }
        if right_on { next |= 0x02; }
        self.write_eeprom_u8(eeprom::BUTTON_OP_MODE, next)?;
        let l = left_ms.min(20);
        let r = right_ms.min(20);
        let buf = [l, 85u8.wrapping_sub(l), r, 85u8.wrapping_sub(r)];
        self.write_eeprom_slice(eeprom::FAST_TRIGGER_DEBOUNCE, &buf)?;
        st.fast_trigger.left_enabled = left_on;
        st.fast_trigger.right_enabled = right_on;
        st.fast_trigger.left_ms = l;
        st.fast_trigger.right_ms = r;
        Ok(())
    }

    pub fn set_bhop(&mut self, enabled: bool, time_ms: u16, st: &mut MouseState) -> Result<(), String> {
        let raw = if enabled { ((time_ms / 10).clamp(1, 250)) as u8 } else { 0 };
        self.write_eeprom_u8(eeprom::BHOP, raw)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_rolling_delay(&mut self, delay: u8, st: &mut MouseState) -> Result<(), String> {
        let (lo, hi) = st.rolling_delay_range;
        self.write_eeprom_u8(eeprom::ROLLING_DELAY, delay.clamp(lo, hi))?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_center_point(&mut self, enabled: bool, x: i8, y: i8, st: &mut MouseState) -> Result<(), String> {
        let cx = x.clamp(-100, 100);
        let cy = y.clamp(-100, 100);
        if st.center_point.is_v2 {
            let sw = enabled as u8;
            let crc_xy = 85u8.wrapping_sub((cx as i16 + cy as i16) as u8);
            let buf = [sw, 85u8.wrapping_sub(sw), cx as u8, cy as u8, crc_xy];
            self.write_eeprom_slice(eeprom::SENSOR_CENTER_POINT_V2, &buf)?;
            st.center_point.enabled = enabled;
            st.center_point.x = cx;
            st.center_point.y = cy;
        } else {
            let sw = enabled as u8;
            let pos = encode_center_v1(-cy);
            let buf = [sw, 85u8.wrapping_sub(sw), pos, 85u8.wrapping_sub(pos)];
            self.write_eeprom_slice(eeprom::SENSOR_CENTER_POINT, &buf)?;
            st.center_point.enabled = enabled;
            st.center_point.x = 0;
            st.center_point.y = cy;
        }
        Ok(())
    }

    pub fn set_dynamic_sensitivity(&mut self, enabled: bool, mode: u8, points: [(u16, f32); 5], st: &mut MouseState) -> Result<(), String> {
        let sw = enabled as u8;
        let m = mode.min(3);
        let hdr = [sw, 85u8.wrapping_sub(sw), m, 85u8.wrapping_sub(m)];
        self.write_eeprom_slice(eeprom::DYNAMIC_SENSITIVITY, &hdr)?;
        let dev_pts: [(u16, f32); 5] = match m {
            0 => [(0, 1.0), (10, 1.1), (20, 1.2), (30, 1.3), (40, 1.4)],
            1 => [(0, 1.0), (10, 1.4), (20, 1.5), (30, 1.5), (40, 1.5)],
            2 => [(0, 1.0), (10, 1.0), (20, 1.5), (30, 1.5), (40, 1.5)],
            _ => points,
        };
        for (i, &(spd, ratio)) in dev_pts.iter().enumerate() {
            let r_raw = (ratio.clamp(0.1, 6.0) * 100.0).round() as u16;
            let b0 = (r_raw & 0xFF) as u8;
            let b1 = (r_raw >> 8) as u8;
            let b2 = if i == 0 { 0 } else { spd.clamp(2, 250) as u8 };
            let mut pt = [b0, b1, b2, 0];
            pt[3] = Self::calc_crc(&pt);
            self.write_eeprom_slice(eeprom::DYNAMIC_SENSITIVITY_POINTS + (i as u16) * 4, &pt)?;
        }
        st.dynamic_sens.enabled = enabled;
        st.dynamic_sens.mode = m;
        st.dynamic_sens.points = dev_pts;
        Ok(())
    }

    pub fn set_turn_around(&mut self, direction: u8, count: u16, duration_ms: u16, st: &mut MouseState) -> Result<(), String> {
        let dir = direction.min(1);
        let cnt = count.clamp(100, 6000);
        let dur = duration_ms.clamp(100, 1000);
        let w0 = cnt | ((dir as u16) << 15);
        let [b0, b1] = w0.to_le_bytes();
        let [b2, b3] = dur.to_le_bytes();
        let mut buf = [b0, b1, b2, b3, 0];
        buf[4] = Self::calc_crc(&buf);
        self.write_eeprom_slice(eeprom::TURN_AROUND, &buf)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_long_range_mode(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        let mut payload = [0u8; 10];
        payload[0] = on as u8;
        let resp = self.send_cmd(Command::SetLongRangeMode, &payload)?;
        if resp[1] != 0 {
            return Err(format!("Mouse rejected long-range mode (status {})", resp[1]));
        }
        st.long_range_mode = on;
        Ok(())
    }

    pub fn set_profile(&mut self, profile: u8, st: &mut MouseState) -> Result<(), String> {
        let resp = self.send_cmd(Command::SetCurrentConfig, &[profile])?;
        if resp[1] != 0 {
            return Err(format!("Mouse rejected profile switch (status {})", resp[1]));
        }
        st.profile = profile;
        self.read_flash_range(0, 256)?;
        self.parse_flash_into_state(st);
        if st.sensor.uses_extended_dpi() {
            let _ = self.read_all_paw3955_dpi(st);
        }
        self.read_button_slots(st);
        Ok(())
    }

    pub fn set_button(&mut self, index: usize, func: MouseButtonFn, st: &mut MouseState) -> Result<(), String> {
        if index >= 6 {
            return Err("Invalid button index".into());
        }
        if !st.supports_button(func) {
            return Err("This mouse has no such button function".into());
        }
        let (t, p) = func.to_compx_raw();
        let mut data = [t, (p >> 8) as u8, (p & 0xFF) as u8, 0];
        data[3] = Self::calc_crc(&data);
        let addr = eeprom::KEY_FUNCTION + (index as u16) * 4;
        self.write_eeprom_slice(addr, &data)?;
        self.parse_flash_into_state(st);
        Ok(())
    }

    pub fn set_button_shortcut(&mut self, index: usize, keys: &[(u8, u16)], st: &mut MouseState) -> Result<(), String> {
        if index >= 6 || keys.is_empty() || keys.len() > 4 {
            return Err("Invalid shortcut".into());
        }
        let mut buf = Vec::with_capacity(keys.len() * 6 + 2);
        buf.push((keys.len() * 2) as u8);
        for (ktype, code) in keys.iter().map(|&(t, c)| key_to_wire(t, c)) {
            buf.push(ktype | 0x80);
            buf.push((code & 0xFF) as u8);
            buf.push((code >> 8) as u8);
        }
        for (ktype, code) in keys.iter().rev().map(|&(t, c)| key_to_wire(t, c)) {
            buf.push(ktype | 0x40);
            buf.push((code & 0xFF) as u8);
            buf.push((code >> 8) as u8);
        }
        buf.push(0);
        let crc = Self::calc_crc(&buf);
        *buf.last_mut().unwrap() = crc;

        let addr = eeprom::SHORTCUT_KEY + (index as u16) * 32;
        self.write_eeprom_slice(addr, &buf)?;
        st.shortcuts[index] = keys.to_vec();
        self.set_button(index, MouseButtonFn::Shortcut, st)
    }

    /// Read what the buttons that need more than a function code (macros, shortcuts) do.
    fn read_button_slots(&mut self, st: &mut MouseState) {
        for i in 0..6 {
            match st.buttons[i] {
                MouseButtonFn::Macro(_, _) => {
                    let _ = self.read_macro_slot(i, st);
                }
                MouseButtonFn::Shortcut => {
                    let addr = eeprom::SHORTCUT_KEY + (i as u16) * 32;
                    st.shortcuts[i] = self.read_eeprom_bytes(addr, 32).map(|b| parse_shortcut(&b)).unwrap_or_default();
                }
                _ => {}
            }
        }
    }

    pub fn read_macro_slot(&mut self, index: usize, st: &mut MouseState) -> Result<(), String> {
        if index >= 6 {
            return Err("Invalid macro slot".into());
        }
        let base = eeprom::MACRO + (index as u16) * 384;
        let hdr = self.read_eeprom_bytes(base, 32)?;
        if hdr.len() < 32 {
            return Ok(());
        }
        let raw_name_len = hdr[0];
        let raw_ctx_len = hdr[31];
        let (repeat_count, repeat_mode) = match st.buttons[index] {
            MouseButtonFn::Macro(_, m) => match m {
                MacroRepeatMode::Count(c) => (c.max(1), m),
                other => (1, other),
            },
            _ => (1, MacroRepeatMode::Count(1)),
        };
        if raw_name_len == 0xFF || raw_ctx_len == 0xFF {
            st.macros[index] = MouseMacro {
                name: String::new(),
                steps: Vec::new(),
                repeat_count,
                repeat_mode,
            };
            return Ok(());
        }
        let name_len = (raw_name_len as usize).min(30);
        let ctx_len = (raw_ctx_len as usize).min(70);
        let name = String::from_utf8_lossy(&hdr[1..1 + name_len]).to_string();
        let mut steps = Vec::with_capacity(ctx_len);
        if ctx_len > 0 {
            let body = self.read_eeprom_bytes(base + 32, ctx_len * 5 + 1)?;
            for i in 0..ctx_len {
                let off = i * 5;
                if off + 5 > body.len() {
                    break;
                }
                let meta = body[off];
                let status = meta >> 6;
                let is_up = status != 2;
                let raw_code = (body[off + 1] as u16) | ((body[off + 2] as u16) << 8);
                let (key_type, code) = key_from_wire(meta & 0x0F, raw_code);
                let delay_ms = ((body[off + 3] as u16) << 8) | (body[off + 4] as u16);
                steps.push(MouseMacroStep { is_up, key_type, code, delay_ms });
            }
        }
        st.macros[index] = MouseMacro { name, steps, repeat_count, repeat_mode };
        Ok(())
    }

    pub fn write_macro_slot(&mut self, index: usize, mac: &MouseMacro, st: &mut MouseState) -> Result<(), String> {
        if index >= 6 {
            return Err("Invalid macro slot".into());
        }
        if mac.steps.len() > 70 {
            return Err("Macro is longer than the 70 steps the mouse can store".into());
        }
        let name_bytes = utf8_prefix(&mac.name, 30).as_bytes();
        let name_len = name_bytes.len();
        let step_count = mac.steps.len();

        let mut buf = vec![0xFFu8; 33 + step_count * 5];
        buf[0] = name_len as u8;
        buf[1..1 + name_len].copy_from_slice(&name_bytes[..name_len]);
        buf[31] = step_count as u8;

        let mut tmp = Vec::with_capacity(step_count * 5 + 1);
        for s in &mac.steps {
            let (key_type, code) = key_to_wire(s.key_type, s.code);
            let status: u8 = if s.is_up { 1 } else { 2 };
            tmp.push((status << 6) | (key_type & 0x0F));
            tmp.push((code & 0xFF) as u8);
            tmp.push((code >> 8) as u8);
            tmp.push((s.delay_ms >> 8) as u8);
            tmp.push((s.delay_ms & 0xFF) as u8);
        }
        tmp.push(0);
        let crc = Self::calc_crc(&tmp).wrapping_sub(step_count as u8);
        *tmp.last_mut().unwrap() = crc;

        buf[32..32 + tmp.len()].copy_from_slice(&tmp);

        let addr = eeprom::MACRO + (index as u16) * 384;
        self.write_eeprom_slice(addr, &buf)?;
        st.macros[index] = mac.clone();
        let mode = match mac.repeat_mode {
            MacroRepeatMode::Count(_) => MacroRepeatMode::Count(mac.repeat_count.max(1)),
            other => other,
        };
        self.set_button(index, MouseButtonFn::Macro(index as u8, mode), st)
    }

    pub fn start_pairing(&mut self, st: &MouseState) -> Result<(), String> {
        let resp = self.send_cmd(Command::SetWirelessDonglePair, &[st.cid, st.mid])?;
        if resp[1] != 0 {
            return Err(format!("Dongle rejected pairing (status {})", resp[1]));
        }
        Ok(())
    }

    pub fn get_pairing_status(&self) -> Result<(u8, u8), String> {
        let resp = self.send_cmd(Command::GetWirelessDonglePairResult, &[])?;
        if resp[1] != 0 {
            return Err(format!("Failed to query pairing status ({})", resp[1]));
        }
        Ok((resp[5], resp[6]))
    }

    pub fn exit_pairing(&self) -> Result<(), String> {
        let _ = self.send_cmd(Command::DongleExitPair, &[]);
        Ok(())
    }

    pub fn factory_reset(&mut self, st: &mut MouseState, bat: &mut BatteryEstimator) -> Result<(), String> {
        let resp = self.send_cmd(Command::ClearSetting, &[])?;
        if resp[1] != 0 {
            return Err(format!("Mouse rejected factory reset (status {})", resp[1]));
        }
        std::thread::sleep(std::time::Duration::from_millis(450));
        self.refresh_all(st, bat)
    }
}

/// Modifier keys travel as key type 0 with one bit per key (Ctrl 1, Shift 2, Alt 4, Win 8,
/// right-hand ones 16..=128), not as their HID usage 0xE0..=0xE7.
fn key_to_wire(key_type: u8, code: u16) -> (u8, u16) {
    match (key_type, code) {
        (1, 0xE0..=0xE7) => (0, 1 << (code - 0xE0)),
        other => other,
    }
}

fn key_from_wire(key_type: u8, code: u16) -> (u8, u16) {
    if key_type == 0 && code.is_power_of_two() && code <= 0x80 {
        (1, 0xE0 + code.trailing_zeros() as u16)
    } else {
        (key_type, code)
    }
}

/// Keys of a shortcut slot: a count, then every key going down, then every key going up.
/// Empty when the slot is damaged, or was written by GearLite 0.2.1 or older, which stored
/// Ctrl / Shift / Alt / Win in a form the mouse does not understand.
fn parse_shortcut(slot: &[u8]) -> Vec<(u8, u16)> {
    let count = *slot.first().unwrap_or(&0) as usize;
    if count == 0 || count % 2 != 0 || 1 + count * 3 > slot.len() {
        return Vec::new();
    }
    let raw = slot[1..1 + count / 2 * 3].chunks_exact(3).map(|k| (k[0] & 0x0F, u16::from_le_bytes([k[1], k[2]])));
    if raw.clone().any(|(t, c)| t == 1 && (0xE0..=0xE7).contains(&c)) {
        return Vec::new();
    }
    raw.map(|(t, c)| key_from_wire(t, c)).collect()
}

/// Longest start of `s` that fits in `max` bytes without cutting a character in half.
fn utf8_prefix(s: &str, max: usize) -> &str {
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn apply_cid_mid_identity(st: &mut MouseState) {
    st.look = vgn::look_of(st.vid, st.pid, st.cid, st.mid);
    if let Some(m) = vgn::lookup(st.vid, st.pid, st.cid, st.mid) {
        if !m.name.is_empty() {
            st.product_name = m.name.into();
        }
        st.sensor = m.sensor;
        let dongle_bits = st.features & (feat::SINGLE_RGB_DONGLE | feat::NO_DONGLE_RGB);
        st.features = m.features | dongle_bits;
        st.fps_20k_supported = m.sensor == SensorType::VgnPaw3955
            || (st.cid == 118 && st.mid > 16 && ![25, 26, 27].contains(&st.mid));
        match m.sensor {
            SensorType::VgnPaw3955 => {
                st.max_report_rate = 8000;
                st.dpi_stage_limit = 6;
                st.rolling_delay_range = (10, 100);
            }
            SensorType::Paw3311 => st.max_report_rate = 1000,
            _ => {}
        }
        return;
    }
    if let Some(info) = lookup_cid_mid(MouseProtocol::Compx, st.cid, st.mid) {
        if !info.name.is_empty() && info.name != "Mouse" {
            st.product_name = info.name.into();
        }
        st.sensor = info.sensor;
        // Preserve dongle-specific flags from USB entry while merging mouse features
        let dongle_bits = st.features & (feat::SINGLE_RGB_DONGLE | feat::NO_DONGLE_RGB);
        st.features = info.features | dongle_bits;
        st.fps_20k_supported = false;
    }
}

fn battery_key(st: &MouseState) -> String {
    let a = st.radio_addr;
    if a == [0, 0, 0] || a == [0xFF, 0xFF, 0xFF] {
        format!("{:04x}{:04x}", st.vid, st.pid)
    } else {
        format!("{:02x}{:02x}{:02x}", a[0], a[1], a[2])
    }
}

pub fn decode_paw3955_dpi(b: &[u8]) -> (u32, u32) {
    let x_base = u16::from_le_bytes([b[0], b[1]]) as u32;
    let y_base = u16::from_le_bytes([b[2], b[3]]) as u32;
    let flags = b[4];
    let x = (x_base + 1) * if (flags & 0x01) != 0 { 2 } else { 1 };
    let y = (y_base + 1) * if (flags & 0x10) != 0 { 2 } else { 1 };
    (x, y)
}

pub fn encode_paw3955_dpi(sensor: SensorType, x: u32, y: u32) -> [u8; 6] {
    // First DPI stored as half its value plus a "doubled" flag.
    let doubled_from = if sensor == SensorType::VgnPaw3955 { 42_002 } else { 40_000 };
    let enc = |v: u32| -> (u16, bool) {
        let c = v.max(1);
        if c < doubled_from {
            ((c - 1) as u16, false)
        } else {
            let half = (c & !1) / 2;
            ((half - 1).min(65535) as u16, true)
        }
    };
    let (xb, xm) = enc(x);
    let (yb, ym) = enc(y);
    let flags = (if xm { 0x01 } else { 0 }) | (if ym { 0x10 } else { 0 });
    let mut out = [(xb & 0xFF) as u8, (xb >> 8) as u8, (yb & 0xFF) as u8, (yb >> 8) as u8, flags, 0];
    out[5] = CompxDriver::calc_crc(&out);
    out
}

pub fn encode_center_v1(val: i8) -> u8 {
    let c = val.clamp(-100, 100);
    if c >= 0 { c as u8 } else { (100 - c as i16) as u8 }
}

pub fn decode_center_v1(raw: u8) -> i8 {
    let r = raw.min(200);
    if r <= 100 { r as i8 } else { -((r - 100) as i8) }
}

fn encode_059(level: u8) -> u8 {
    match level { 0 => 0, 1 => 5, _ => 9 }
}

fn decode_059(raw: u8) -> u8 {
    match raw { 0..=2 => 0, 3..=7 => 1, _ => 2 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_use_vhub_bit_codes_both_ways() {
        assert_eq!(key_to_wire(1, 0xE0), (0, 1)); // Ctrl
        assert_eq!(key_to_wire(1, 0xE1), (0, 2)); // Shift
        assert_eq!(key_to_wire(1, 0xE3), (0, 8)); // Win
        assert_eq!(key_to_wire(1, 0xE7), (0, 128)); // right Win
        // Everything else is untouched
        assert_eq!(key_to_wire(1, 0x06), (1, 0x06));
        assert_eq!(key_to_wire(2, 0x00E9), (2, 0x00E9));
        for code in 0xE0..=0xE7 {
            let (t, c) = key_to_wire(1, code);
            assert_eq!(key_from_wire(t, c), (1, code));
        }
        assert_eq!(key_from_wire(1, 0x04), (1, 0x04));
    }

    #[test]
    fn shortcut_slots_are_read_back() {
        // Ctrl+C the way VHUB writes it: Ctrl down, C down, C up, Ctrl up.
        let mut slot = vec![4, 0x80, 1, 0, 0x81, 0x06, 0, 0x41, 0x06, 0, 0x40, 1, 0, 0];
        slot.resize(32, 0xFF);
        assert_eq!(parse_shortcut(&slot), [(1, 0xE0), (1, 0x06)]);
        // Volume up
        assert_eq!(parse_shortcut(&[2, 0x82, 0xE9, 0, 0x42, 0xE9, 0, 0]), [(2, 0xE9)]);
        // Written by an older GearLite: reported as unknown so it can be set again
        assert!(parse_shortcut(&[4, 0x81, 0xE0, 0, 0x81, 0x06, 0, 0x41, 0x06, 0, 0x41, 0xE0, 0]).is_empty());
        // Erased memory
        assert!(parse_shortcut(&[0xFF; 32]).is_empty());
        assert!(parse_shortcut(&[]).is_empty());
    }

    #[test]
    fn macro_names_are_cut_between_characters() {
        assert_eq!(utf8_prefix("gg", 30), "gg");
        let name = "nạp đạn nhanh rồi đổi súng"; // 26 characters, more than 30 bytes
        let cut = utf8_prefix(name, 30);
        assert!(cut.len() <= 30 && name.starts_with(cut));
        assert_eq!(utf8_prefix("đ", 1), "");
    }

    #[test]
    fn identity_sets_limits_of_the_real_model() {
        let mut st = MouseState { vid: 0x391D, pid: 0x1A1A, cid: 118, mid: 59, ..MouseState::default() };
        apply_cid_mid_identity(&mut st);
        assert_eq!(st.product_name, "VGN Dragonfly 3 MasterGT");
        assert_eq!((st.dpi_stage_limit, st.rolling_delay_range), (6, (10, 100)));
        assert!(st.fps_20k_supported && st.supports_button(MouseButtonFn::DpiLock(400)));

        let mut st = MouseState { vid: 0x3554, pid: 0xFB56, cid: 118, mid: 32, ..MouseState::default() };
        apply_cid_mid_identity(&mut st);
        assert_eq!(st.product_name, "VGN Dragonfly F2 Master+");
        assert_eq!((st.sensor.max_dpi(), st.dpi_stage_limit), (42_000, 8));
        assert!(st.fps_20k_supported && !st.supports_button(MouseButtonFn::DpiLock(400)));

        // ATK mice still come from the ATK HUB table
        let mut st = MouseState { vid: 0x373B, pid: 0x102E, cid: 2, mid: 42, ..MouseState::default() };
        apply_cid_mid_identity(&mut st);
        assert_eq!((st.product_name.as_str(), st.sensor), ("ATK F1 Ultimate", SensorType::Paw3950Ultra));
    }
}
