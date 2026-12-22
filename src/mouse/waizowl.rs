//! Waizowl HID Feature Report driver (VID `0x373B`, PID `0x1282`/`0x1283`, UsagePage `0xFF02`).
//! Covers ATK Duckbill ELITE (PAW3955 Master) and its 8K dongle-U.

use crate::win_hid::HidDevice;

use super::catalog::SensorType;
use super::types::{DpiStage, MouseButtonFn, MouseState};

const REPORT_ID: u8 = 0x02;
const TYPE_SET: u8 = 0x80;
const TYPE_GET: u8 = 0x81;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    ControlData = 1,
    ControlPerformance = 2,
    ControlDpi = 3,
    ControlDpiColor = 4,
    ControlButtons = 5,
    ControlDpiButtons = 6,
    ControlDongleLight = 10,
}

const LOD_TABLE: [u8; 11] = [194, 196, 198, 201, 202, 204, 205, 208, 212, 215, 217];

pub struct WaizowlDriver {
    device: HidDevice,
    data_raw: [u8; 63],
    dpi_raw: [u8; 63],
    color_raw: [u8; 63],
}

impl WaizowlDriver {
    pub fn new(device: HidDevice) -> Self {
        Self {
            device,
            data_raw: [0; 63],
            dpi_raw: [0; 63],
            color_raw: [0; 63],
        }
    }

    fn xfer(&self, cmd: Cmd, op_type: u8, len: u8, buf_in: Option<&[u8; 63]>) -> Result<[u8; 63], String> {
        let mut out = [0u8; 64];
        out[0] = REPORT_ID;
        if let Some(src) = buf_in {
            out[1..64].copy_from_slice(src);
        }
        out[1] = len;
        out[2] = op_type;
        out[3] = cmd as u8;

        for _ in 0..4 {
            self.device.set_feature(&out)?;
            std::thread::sleep(std::time::Duration::from_millis(8));
            let mut resp = [0u8; 63];
            if self.device.get_feature(REPORT_ID, &mut resp).is_ok() && resp[2] == cmd as u8 {
                return Ok(resp);
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        Err(format!("Timeout waiting for Waizowl reply (cmd 0x{:02X})", cmd as u8))
    }

    /// Change part of a settings block. The mouse only takes blocks as a whole, so the block
    /// is read again first: it may have changed on the mouse (DPI button), and writing one
    /// that was never read would wipe the settings next to the one being changed.
    fn update(&self, cmd: Cmd, len: u8, change: impl FnOnce(&mut [u8; 63])) -> Result<[u8; 63], String> {
        let mut raw = self.xfer(cmd, TYPE_GET, len, None)?;
        change(&mut raw);
        self.xfer(cmd, TYPE_SET, len, Some(&raw))?;
        Ok(raw)
    }

    fn update_perf(&self, change: impl FnOnce(&mut [u8; 63])) -> Result<(), String> {
        self.update(Cmd::ControlPerformance, 17, change).map(|_| ())
    }

    fn update_dpi(&mut self, change: impl FnOnce(&mut [u8; 63])) -> Result<(), String> {
        self.dpi_raw = self.update(Cmd::ControlDpi, 35, change)?;
        Ok(())
    }

    pub fn probe_online(&mut self, st: &mut MouseState) -> Result<bool, String> {
        let r = self.xfer(Cmd::ControlData, TYPE_GET, 14, None)?;
        self.data_raw = r;
        st.online = r[5] != 2;
        Ok(st.online)
    }

    pub fn refresh_battery(&mut self, st: &mut MouseState) -> Result<(), String> {
        if !self.probe_online(st)? {
            return Ok(());
        }
        let r = &self.data_raw;
        st.battery_has_voltage = false;
        let lvl = r[4].min(100);
        st.battery_level = lvl;
        st.battery_raw_level = lvl;
        st.battery_voltage_level = lvl;
        st.battery_charging = r[5] == 1;
        st.current_dpi_stage = r[3].min(7);
        st.fw_device = fmt_ver(r[6]);
        st.fw_dongle = fmt_ver(r[7]);
        st.support_profiles = true;
        st.profile = r[8].min(3);
        st.report_rate_hz = decode_wz_rate(r[10]).min(st.max_report_rate);
        st.conn_type = r[14];
        st.is_wired = matches!(st.conn_type, 2 | 3 | 6 | 7);
        st.mid = r[15];
        st.cid = 17;
        Ok(())
    }

    pub fn refresh_tray_summary(&mut self, st: &mut MouseState) -> Result<(), String> {
        self.refresh_battery(st)?;
        if !st.online {
            return Ok(());
        }
        self.dpi_raw = self.xfer(Cmd::ControlDpi, TYPE_GET, 35, None)?;
        self.parse_dpi(st);
        Ok(())
    }

    pub fn refresh_all(&mut self, st: &mut MouseState) -> Result<(), String> {
        st.product_name = "ATK Duckbill ELITE".into();
        st.sensor = SensorType::Paw3955Master;
        st.max_report_rate = 8000;
        self.refresh_battery(st)?;
        if !st.online {
            return Ok(());
        }

        // Performance block
        let perf = self.xfer(Cmd::ControlPerformance, TYPE_GET, 17, None)?;
        st.sleep_time_secs = u16::from_le_bytes([perf[3], perf[4]]);
        st.sleep_time_raw = (st.sleep_time_secs / 10).min(255) as u8;
        let fc = perf[6];
        st.ripple_control = (fc & 0x01) != 0;
        st.motion_sync = (fc & 0x02) != 0;
        st.angle_snapping = (fc & 0x04) != 0;
        st.sensor_mode = if (fc & 0x20) != 0 { 2 } else if (fc & 0x40) != 0 { 1 } else { 0 };
        st.angle_tune_supported = true;
        st.angle_tune_enabled = perf[7] != 0;
        st.angle_tune_deg = perf[8] as i8;
        st.lod = decode_wz_lod(perf[9]);
        let deb_sum: u16 = perf[10..15].iter().map(|&b| b as u16).sum();
        st.debounce_ms = (deb_sum / 5).min(30) as u8;
        st.bhop.supported = true;
        st.bhop.enabled = perf[16] != 0;
        st.bhop.time_ms = u16::from_le_bytes([perf[17], perf[18]]);

        // DPI & colors
        let dpi = self.xfer(Cmd::ControlDpi, TYPE_GET, 35, None)?;
        self.dpi_raw = dpi;
        let col = self.xfer(Cmd::ControlDpiColor, TYPE_GET, 25, None)?;
        self.color_raw = col;
        self.parse_dpi(st);

        // Dongle LED
        if !st.is_wired {
            if let Ok(dl) = self.xfer(Cmd::ControlDongleLight, TYPE_GET, 9, None) {
                st.dongle_led.supported = true;
                st.dongle_led.single_rgb = false;
                st.dongle_led.mode = dl[3];
                st.dongle_led.speed = dl[4].min(2);
                st.dongle_led.color = [dl[5], dl[6], dl[7]];
                st.dongle_led.brightness = match dl[8] { 0..=45 => 0, 46..=80 => 1, _ => 2 };
            }
        }

        // Buttons (left=0, middle=1, right=2, back=3, forward=4; dpi button separate)
        if let Ok(b) = self.xfer(Cmd::ControlButtons, TYPE_GET, 33, None) {
            let map = [0usize, 2, 1, 4, 3]; // UI 0=L,1=R,2=M,3=Fwd,4=Back
            for (ui_i, &wz_i) in map.iter().enumerate() {
                let o = 3 + wz_i * 5;
                st.buttons[ui_i] = decode_wz_button(&b[o..o + 5]);
            }
        }
        if let Ok(db) = self.xfer(Cmd::ControlDpiButtons, TYPE_GET, 6, None) {
            st.buttons[5] = decode_wz_button(&db[3..8]);
        }

        Ok(())
    }

    fn parse_dpi(&self, st: &mut MouseState) {
        st.current_dpi_stage = self.dpi_raw[3].min(7);
        st.max_dpi_stages = self.dpi_raw[4].clamp(1, 8);
        for i in 0..8 {
            let x = u16::from_le_bytes([self.dpi_raw[5 + i * 2], self.dpi_raw[6 + i * 2]]) as u32;
            let y = u16::from_le_bytes([self.dpi_raw[21 + i * 2], self.dpi_raw[22 + i * 2]]) as u32;
            let co = 3 + i * 3;
            st.dpis[i] = DpiStage {
                x: if x > 0 { x } else { 800 },
                y: if y > 0 { y } else { 800 },
                color: [self.color_raw[co], self.color_raw[co + 1], self.color_raw[co + 2]],
            };
        }
    }

    // === Setters ===

    pub fn set_report_rate(&mut self, hz: u32, st: &mut MouseState) -> Result<(), String> {
        let clamped = hz.min(st.max_report_rate).max(125);
        let code = encode_wz_rate(clamped);
        self.data_raw = self.update(Cmd::ControlData, 14, |b| b[10..12].fill(code))?;
        st.report_rate_hz = clamped;
        Ok(())
    }

    pub fn set_current_dpi_stage(&mut self, stage: u8, st: &mut MouseState) -> Result<(), String> {
        let s = stage.min(st.max_dpi_stages.saturating_sub(1));
        self.update_dpi(|b| b[3] = s)?;
        st.current_dpi_stage = s;
        Ok(())
    }

    pub fn set_max_dpi_stages(&mut self, count: u8, st: &mut MouseState) -> Result<(), String> {
        let n = count.clamp(1, 8);
        // Never leave the mouse on a level that no longer exists.
        self.update_dpi(|b| {
            b[4] = n;
            b[3] = b[3].min(n - 1);
        })?;
        st.max_dpi_stages = n;
        st.current_dpi_stage = self.dpi_raw[3];
        Ok(())
    }

    pub fn set_dpi_xy(&mut self, index: usize, dpi_x: u32, dpi_y: u32, st: &mut MouseState) -> Result<(), String> {
        if index >= 8 { return Err("Invalid DPI stage".into()); }
        let x = st.sensor.snap_dpi(dpi_x) as u16;
        let y = st.sensor.snap_dpi(dpi_y) as u16;
        self.update_dpi(|b| {
            b[5 + index * 2..7 + index * 2].copy_from_slice(&x.to_le_bytes());
            b[21 + index * 2..23 + index * 2].copy_from_slice(&y.to_le_bytes());
        })?;
        st.dpis[index].x = x as u32;
        st.dpis[index].y = y as u32;
        Ok(())
    }

    pub fn set_dpi_color(&mut self, index: usize, rgb: [u8; 3], st: &mut MouseState) -> Result<(), String> {
        if index >= 8 { return Err("Invalid DPI stage".into()); }
        let co = 3 + index * 3;
        self.color_raw = self.update(Cmd::ControlDpiColor, 25, |b| b[co..co + 3].copy_from_slice(&rgb))?;
        st.dpis[index].color = rgb;
        Ok(())
    }

    pub fn set_lod(&mut self, lod: u8, st: &mut MouseState) -> Result<(), String> {
        let idx = (lod.saturating_sub(1) as usize).min(LOD_TABLE.len() - 1);
        self.update_perf(|b| b[9] = LOD_TABLE[idx])?;
        st.lod = (idx + 1) as u8;
        Ok(())
    }

    pub fn set_debounce(&mut self, ms: u8, st: &mut MouseState) -> Result<(), String> {
        let v = ms.min(30);
        self.update_perf(|b| b[10..15].fill(v))?;
        st.debounce_ms = v;
        Ok(())
    }

    pub fn set_motion_sync(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.update_perf(|b| if on { b[6] |= 0x02 } else { b[6] &= !0x02 })?;
        st.motion_sync = on;
        Ok(())
    }

    pub fn set_angle_snapping(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.update_perf(|b| if on { b[6] |= 0x04 } else { b[6] &= !0x04 })?;
        st.angle_snapping = on;
        Ok(())
    }

    pub fn set_ripple_control(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.update_perf(|b| if on { b[6] |= 0x01 } else { b[6] &= !0x01 })?;
        st.ripple_control = on;
        Ok(())
    }

    pub fn set_sensor_mode(&mut self, mode: u8, st: &mut MouseState) -> Result<(), String> {
        let bits = match mode {
            0 => 0,
            1 => 0x40,
            _ => 0x20,
        };
        self.update_perf(|b| b[6] = (b[6] & !0x60) | bits)?;
        st.sensor_mode = mode.min(2);
        Ok(())
    }

    pub fn set_sleep_time_secs(&mut self, secs: u16, st: &mut MouseState) -> Result<(), String> {
        self.update_perf(|b| b[3..5].copy_from_slice(&secs.to_le_bytes()))?;
        st.sleep_time_secs = secs;
        st.sleep_time_raw = (secs / 10).min(255) as u8;
        Ok(())
    }

    pub fn set_angle_tune(&mut self, enabled: bool, deg: i8, st: &mut MouseState) -> Result<(), String> {
        self.update_perf(|b| b[7..9].copy_from_slice(&[enabled as u8, deg as u8]))?;
        st.angle_tune_enabled = enabled;
        st.angle_tune_deg = deg;
        Ok(())
    }

    pub fn set_bhop(&mut self, enabled: bool, time_ms: u16, st: &mut MouseState) -> Result<(), String> {
        self.update_perf(|b| {
            b[16] = enabled as u8;
            b[17..19].copy_from_slice(&time_ms.to_le_bytes());
        })?;
        st.bhop.enabled = enabled;
        st.bhop.time_ms = time_ms;
        Ok(())
    }

    pub fn set_dongle_led(&mut self, mode: u8, color: [u8; 3], brightness: u8, speed: u8, st: &mut MouseState) -> Result<(), String> {
        let mut raw = [0u8; 63];
        raw[3] = mode;
        raw[4] = speed.min(2);
        raw[5..8].copy_from_slice(&color);
        raw[8] = match brightness { 0 => 30, 1 => 60, _ => 100 };
        self.xfer(Cmd::ControlDongleLight, TYPE_SET, 9, Some(&raw))?;
        st.dongle_led.mode = mode;
        st.dongle_led.color = color;
        st.dongle_led.brightness = brightness;
        st.dongle_led.speed = speed;
        Ok(())
    }

    pub fn set_profile(&mut self, profile: u8, st: &mut MouseState) -> Result<(), String> {
        self.data_raw = self.update(Cmd::ControlData, 14, |b| b[8] = profile.min(3))?;
        st.profile = profile.min(3);
        self.refresh_all(st)
    }

    pub fn set_button(&mut self, ui_index: usize, func: MouseButtonFn, st: &mut MouseState) -> Result<(), String> {
        if ui_index >= 6 { return Err("Invalid button index".into()); }
        let enc = encode_wz_button(func).ok_or("This mouse has no such button function")?;
        if ui_index == 5 {
            self.update(Cmd::ControlDpiButtons, 6, |b| b[3..8].copy_from_slice(&enc))?;
        } else {
            let o = 3 + [0usize, 2, 1, 4, 3][ui_index] * 5;
            self.update(Cmd::ControlButtons, 33, |b| b[o..o + 5].copy_from_slice(&enc))?;
        }
        st.buttons[ui_index] = func;
        Ok(())
    }

    pub fn start_pairing(&mut self) -> Result<(), String> {
        self.set_pairing(1)
    }

    pub fn get_pairing_status(&self) -> Result<(u8, u8), String> {
        let r = self.xfer(Cmd::ControlPerformance, TYPE_GET, 17, None)?;
        Ok((r[5], 0))
    }

    pub fn exit_pairing(&mut self) -> Result<(), String> {
        let _ = self.set_pairing(0);
        Ok(())
    }

    /// The pairing switch lives in the performance block. Without a paired mouse there may be
    /// no settings to read; the receiver then gets an otherwise empty block.
    fn set_pairing(&self, on: u8) -> Result<(), String> {
        let mut raw = self.xfer(Cmd::ControlPerformance, TYPE_GET, 17, None).unwrap_or([0; 63]);
        raw[5] = on;
        self.xfer(Cmd::ControlPerformance, TYPE_SET, 17, Some(&raw)).map(|_| ())
    }

    pub fn factory_reset(&mut self, st: &mut MouseState) -> Result<(), String> {
        let mut raw = [0u8; 63];
        raw[15] = 1;
        self.xfer(Cmd::ControlPerformance, TYPE_SET, 17, Some(&raw))?;
        std::thread::sleep(std::time::Duration::from_millis(450));
        self.refresh_all(st)
    }
}

fn fmt_ver(raw: u8) -> String {
    if raw == 0 {
        return "--".into();
    }
    let s = raw.to_string();
    if s.len() == 3 {
        format!("v{}.{}.{}", &s[0..1], &s[1..2], &s[2..3])
    } else {
        format!("v{raw}")
    }
}

fn decode_wz_rate(raw: u8) -> u32 {
    match raw {
        0 => 8000,
        1 => 4000,
        2 => 2000,
        6 => 1000,
        7 => 500,
        8 => 250,
        9 => 125,
        _ => 1000,
    }
}

fn encode_wz_rate(hz: u32) -> u8 {
    match hz {
        8000 => 0,
        4000 => 1,
        2000 => 2,
        1000 => 6,
        500 => 7,
        250 => 8,
        125 => 9,
        _ => 6,
    }
}

pub fn decode_wz_lod(raw: u8) -> u8 {
    LOD_TABLE
        .iter()
        .enumerate()
        .min_by_key(|&(_, &v)| (v as i16 - raw as i16).abs())
        .map(|(i, _)| (i + 1) as u8)
        .unwrap_or(4)
}

fn decode_wz_button(b: &[u8]) -> MouseButtonFn {
    match b[0] {
        1 => match b[1] {
            1 => MouseButtonFn::LeftClick,
            2 => MouseButtonFn::RightClick,
            3 => MouseButtonFn::MiddleClick,
            4 => MouseButtonFn::Back,
            5 => MouseButtonFn::Forward,
            6 => MouseButtonFn::WheelUp,
            7 => MouseButtonFn::WheelDown,
            _ => MouseButtonFn::Custom(1, b[1] as u16),
        },
        2 => match b[1] {
            1 => MouseButtonFn::DpiPlus,
            2 => MouseButtonFn::DpiMinus,
            _ => MouseButtonFn::DpiCycle,
        },
        3 if b[3] == 5 => MouseButtonFn::Disable,
        4 | 5 => MouseButtonFn::Shortcut,
        8 => MouseButtonFn::ProfileSwitch,
        t => MouseButtonFn::Custom(t, b[1] as u16),
    }
}

/// `None` for functions this mouse has no code for.
fn encode_wz_button(func: MouseButtonFn) -> Option<[u8; 5]> {
    Some(match func {
        MouseButtonFn::LeftClick => [1, 1, 1, 0, 0],
        MouseButtonFn::RightClick => [1, 2, 1, 1, 0],
        MouseButtonFn::MiddleClick => [1, 3, 1, 2, 0],
        MouseButtonFn::Back => [1, 4, 1, 3, 0],
        MouseButtonFn::Forward => [1, 5, 1, 4, 0],
        MouseButtonFn::WheelUp => [1, 6, 1, 0, 0],
        MouseButtonFn::WheelDown => [1, 7, 1, 0, 0],
        MouseButtonFn::DpiPlus => [2, 1, 0, 0, 0],
        MouseButtonFn::DpiMinus => [2, 2, 0, 0, 0],
        MouseButtonFn::DpiCycle => [2, 3, 0, 0, 0],
        MouseButtonFn::ProfileSwitch => [8, 0, 0, 0, 0],
        MouseButtonFn::Disable => [3, 0, 0, 5, 0],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::catalog::MouseProtocol;

    #[test]
    fn button_codes_match_what_the_ui_offers() {
        use MouseButtonFn::*;
        let st = MouseState { protocol: MouseProtocol::Waizowl, ..Default::default() };
        for f in [
            LeftClick, RightClick, MiddleClick, Back, Forward, WheelUp, WheelDown, ScrollLeft, ScrollRight, DpiPlus,
            DpiMinus, DpiCycle, DpiLock(0), ProfileSwitch, ReportRateSwitch, TurnAround, Disable, Shortcut,
            Firepower { interval_ms: 50, count: 3 },
        ] {
            let code = encode_wz_button(f);
            assert_eq!(code.is_some(), st.supports_button(f), "{f:?}");
            if let Some(c) = code {
                assert_eq!(decode_wz_button(&c), f);
            }
        }
    }
}
