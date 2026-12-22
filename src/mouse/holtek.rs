//! Holtek HID mouse driver (VID `0x373B`, UsagePage `0xFF10`, Usage `0x01`).
//! Covers ATK X1 (PAW3395), ATK U2 Pro, ATK A9 Pro and their 1K/8K/Nano dongles.

use crate::win_hid::HidDevice;

use super::catalog::{feat, lookup_cid_mid, MouseProtocol};
use super::types::{DpiStage, MouseButtonFn, MouseState};

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    SetMouseInfo = 1,
    ResetDefaultSettings = 10,
    SetPairMode = 30,
    SetReportRate = 32,
    SetDpiStage = 33,
    SetRgb = 34,
    SetKeyMatrix = 36,
    SetDpiConfig = 37,
    SetDpiValue = 38,
    SetDpiColor = 39,
    SetSensorLift = 40,
    SetMouseSpecialOption = 42,
    SetMotionLessSleepTime = 43,
    SetKeyDebounce = 44,
    SetSensorAngle = 45,
    SetDpiValueByXy = 46,
    Set8kDongleRgb = 48,
    GetFirmwareVersion = 128,
    GetMouseInfo = 129,
    GetConfigData = 130,
    GetPairStatus = 158,
    GetKeyMatrix = 164,
    GetDpiConfig = 165,
    GetDpiValue = 166,
    GetDpiColor = 167,
    GetSensorLift = 168,
    GetMouseSpecialOption = 170,
    GetMotionLessSleepTime = 171,
    GetKeyDebounce = 172,
    GetSensorAngle = 173,
    GetDpiValueByXy = 174,
    Get8kDongleRgb = 176,
}

const OPT_MOTION_SYNC: u8 = 1;
const OPT_LINEAR: u8 = 2;
const OPT_RIPPLE: u8 = 4;
const OPT_CORDED: u8 = 8;
const OPT_SENSOR_ANGLE: u8 = 16;
const OPT_LONG_DIST: u8 = 32;
const OPT_XY_DPI: u8 = 64;

pub struct HoltekDriver {
    device: HidDevice,
    xy_dpi_supported: bool,
    /// Option bits as last read or written; `None` until they were read.
    special_opts: Option<u8>,
}

impl HoltekDriver {
    pub fn new(device: HidDevice) -> Self {
        Self {
            device,
            xy_dpi_supported: false,
            special_opts: None,
        }
    }

    /// Send an 8-byte feature report command (report ID `0`) and read reply via interrupt input or feature get.
    fn xfer(&self, cmd: Cmd, args: &[u8], sync_feature: bool) -> Result<[u8; 64], String> {
        let mut req = [0u8; 9];
        req[0] = 0; // Report ID 0
        req[1] = cmd as u8;
        let copy = args.len().min(7);
        req[2..2 + copy].copy_from_slice(&args[..copy]);

        for _ in 0..4 {
            self.device.set_feature(&req)?;
            if sync_feature {
                std::thread::sleep(std::time::Duration::from_millis(5));
                let mut out = [0u8; 64];
                if self.device.get_feature(0, &mut out).is_ok() {
                    return Ok(out);
                }
            } else {
                for _ in 0..8 {
                    let mut buf = [0u8; 64];
                    let n = self.device.read_timeout(&mut buf, 150)?;
                    if n == 0 {
                        break;
                    }
                    if buf[0] == cmd as u8 {
                        return Ok(buf);
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        Err(format!("Timeout waiting for Holtek reply (cmd 0x{:02X})", cmd as u8))
    }

    fn send_no_reply(&self, cmd: Cmd, args: &[u8]) -> Result<(), String> {
        let mut req = [0u8; 9];
        req[0] = 0;
        req[1] = cmd as u8;
        let copy = args.len().min(7);
        req[2..2 + copy].copy_from_slice(&args[..copy]);
        self.device.set_feature(&req)
    }

    pub fn probe_online(&mut self, st: &mut MouseState) -> Result<bool, String> {
        let cfg = self.xfer(Cmd::GetConfigData, &[], false)?;
        st.online = cfg[9] != 0 || st.is_wired;
        Ok(st.online)
    }

    pub fn refresh_battery(&mut self, st: &mut MouseState) -> Result<(), String> {
        let cfg = self.xfer(Cmd::GetConfigData, &[], false)?;
        st.online = cfg[9] != 0 || st.is_wired;
        let raw_bat = cfg[8];
        st.battery_has_voltage = false;
        st.battery_charging = (raw_bat & 0x80) != 0;
        let lvl = (raw_bat & 0x7F).min(100);
        st.battery_level = lvl;
        st.battery_raw_level = lvl;
        st.battery_voltage_level = lvl;
        st.report_rate_hz = decode_rate(cfg[1]).min(st.max_report_rate);
        st.current_dpi_stage = cfg[2].min(7);
        Ok(())
    }

    pub fn refresh_tray_summary(&mut self, st: &mut MouseState) -> Result<(), String> {
        self.refresh_battery(st)?;
        if !st.online {
            return Ok(());
        }
        if let Ok(info) = self.xfer(Cmd::GetMouseInfo, &[], false) {
            st.cid = info[4];
            st.mid = info[5];
            if let Some(m) = lookup_cid_mid(MouseProtocol::Holtek, st.cid, st.mid) {
                st.product_name = m.name.into();
                st.sensor = m.sensor;
            }
        }
        if let Ok(dc) = self.xfer(Cmd::GetDpiConfig, &[], false) {
            st.max_dpi_stages = dc[1].clamp(1, 8);
        }
        let _ = self.read_dpi_values(st);
        Ok(())
    }

    pub fn refresh_all(&mut self, st: &mut MouseState) -> Result<(), String> {
        // 1. Firmware & connection type. ATK HUB knows three device types (0 = 1K receiver,
        //    1 = 8K receiver, 2 = wired), but the 8K Nano receiver (PID 0x1178) answers with
        //    another value; ATK HUB tells it apart by its USB ID ("receiver" filter). So a
        //    device already known as a receiver stays wireless whatever the byte says.
        if let Ok(ver) = self.xfer(Cmd::GetFirmwareVersion, &[], true) {
            let v_str = format!("v{:X}.{:02X}", ver[2], ver[1]);
            match ver[3] {
                0 => { st.is_wired = false; st.max_report_rate = 1000; st.fw_dongle = v_str; }
                1 => { st.is_wired = false; st.max_report_rate = 8000; st.fw_dongle = v_str; }
                _ if st.is_dongle => { st.is_wired = false; st.max_report_rate = 8000; st.fw_dongle = v_str; }
                _ => { st.is_wired = true; st.max_report_rate = 1000; st.fw_device = v_str; }
            }
        }

        // 2. Config & battery
        self.refresh_battery(st)?;
        if !st.online {
            return Ok(());
        }

        // 3. MouseInfo (version, profile, cid/mid)
        if let Ok(info) = self.xfer(Cmd::GetMouseInfo, &[], false) {
            st.fw_device = format!("v{:X}.{:02X}", info[2], info[1]);
            st.support_profiles = true;
            st.profile = info[3].min(3);
            st.cid = info[4];
            st.mid = info[5];
            if let Some(m) = lookup_cid_mid(MouseProtocol::Holtek, st.cid, st.mid) {
                st.product_name = m.name.into();
                st.sensor = m.sensor;
                st.features = m.features;
            }
        }
        st.min_debounce_ms = 1; // Holtek ATK X1/U2 Pro/A9 Pro have noZeroKeyDebounce

        // 4. Special options bitmask
        if let Ok(opt) = self.xfer(Cmd::GetMouseSpecialOption, &[], false) {
            let bits = opt[1];
            self.special_opts = Some(bits);
            st.motion_sync = (bits & OPT_MOTION_SYNC) != 0;
            st.angle_snapping = (bits & OPT_LINEAR) != 0;
            st.ripple_control = (bits & OPT_RIPPLE) != 0;
            st.sensor_mode = if (bits & OPT_CORDED) != 0 { 2 } else { 1 };
            st.angle_tune_enabled = (bits & OPT_SENSOR_ANGLE) != 0;
            st.long_range_supported = !st.is_wired;
            st.long_range_mode = (bits & OPT_LONG_DIST) != 0;
            self.xy_dpi_supported = (bits & OPT_XY_DPI) != 0;
        }

        // 5. DPI config, values & colors
        if let Ok(dc) = self.xfer(Cmd::GetDpiConfig, &[], false) {
            st.max_dpi_stages = dc[1].clamp(1, 8);
        }
        self.read_dpi_values(st)?;
        if let Ok(col) = self.xfer(Cmd::GetDpiColor, &[0, 0xFF], false) {
            for i in 0..8 {
                let o = 1 + i * 3;
                st.dpis[i].color = [col[o], col[o + 1], col[o + 2]];
            }
        }

        // 6. LOD, debounce, sleep, sensor angle
        if let Ok(lod) = self.xfer(Cmd::GetSensorLift, &[], false) {
            st.lod = lod[1].clamp(1, 3);
        }
        if let Ok(deb) = self.xfer(Cmd::GetKeyDebounce, &[], false) {
            st.debounce_ms = deb[1].clamp(1, 30);
        }
        if let Ok(slp) = self.xfer(Cmd::GetMotionLessSleepTime, &[], false) {
            st.sleep_time_raw = slp[1];
            st.sleep_time_secs = (slp[1] as u16) * 10;
        }
        if let Ok(ang) = self.xfer(Cmd::GetSensorAngle, &[], false) {
            st.angle_tune_supported = true;
            st.angle_tune_deg = ang[1] as i8;
        }

        // 7. 8K dongle RGB
        if !st.is_wired && st.max_report_rate >= 4000 && !st.has_feat(feat::NO_DONGLE_RGB) {
            if let Ok(dl) = self.xfer(Cmd::Get8kDongleRgb, &[], false) {
                st.dongle_led.supported = true;
                st.dongle_led.single_rgb = false;
                st.dongle_led.mode = dl[1];
                st.dongle_led.brightness = match dl[2] { 0..=64 => 0, 65..=192 => 1, _ => 2 };
                st.dongle_led.speed = match dl[3] { 0..=2 => 0, 3..=4 => 1, _ => 2 };
            }
        }

        // 8. Buttons (GetKeyMatrix: order left, right, center, side2(fwd), side1(back), bottom)
        if let Ok(km) = self.xfer(Cmd::GetKeyMatrix, &[0, 0xFF], false) {
            for i in 0..6 {
                let o = 1 + i * 4;
                st.buttons[i] = decode_holtek_button([km[o], km[o + 1], km[o + 2], km[o + 3]]);
            }
        }

        Ok(())
    }

    fn read_dpi_values(&mut self, st: &mut MouseState) -> Result<(), String> {
        if let Ok(xy) = self.xfer(Cmd::GetDpiValueByXy, &[0, 0xFF], false) {
            let mut valid = false;
            for i in 0..8 {
                let o = 1 + i * 4;
                let x = u16::from_le_bytes([xy[o], xy[o + 1]]) as u32;
                let y = u16::from_le_bytes([xy[o + 2], xy[o + 3]]) as u32;
                if (50..=50_000).contains(&x) {
                    valid = true;
                    st.dpis[i].x = x;
                    st.dpis[i].y = if (50..=50_000).contains(&y) { y } else { x };
                }
            }
            if valid {
                self.xy_dpi_supported = true;
                return Ok(());
            }
        }
        let std_dpi = self.xfer(Cmd::GetDpiValue, &[0, 0xFF], false)?;
        for i in 0..8 {
            let o = 1 + i * 2;
            let v = u16::from_le_bytes([std_dpi[o], std_dpi[o + 1]]) as u32;
            if (50..=50_000).contains(&v) {
                st.dpis[i] = DpiStage { x: v, y: v, color: st.dpis[i].color };
            }
        }
        Ok(())
    }

    /// Change options that share one byte. The state only changes once the mouse took it.
    fn update_opts(&mut self, st: &mut MouseState, change: impl FnOnce(&mut MouseState)) -> Result<(), String> {
        let mut next = st.clone();
        change(&mut next);
        self.write_special_opts(&next)?;
        *st = next;
        Ok(())
    }

    fn write_special_opts(&mut self, st: &MouseState) -> Result<(), String> {
        const KNOWN: u8 = OPT_MOTION_SYNC | OPT_LINEAR | OPT_RIPPLE | OPT_CORDED | OPT_SENSOR_ANGLE | OPT_LONG_DIST | OPT_XY_DPI;
        // Without the current byte the other options in it would be reset.
        let old = self.special_opts.ok_or("The mouse's options were not read yet; scan again")?;
        let mut bits = old & !KNOWN;
        if st.motion_sync { bits |= OPT_MOTION_SYNC; }
        if st.angle_snapping { bits |= OPT_LINEAR; }
        if st.ripple_control { bits |= OPT_RIPPLE; }
        if st.sensor_mode >= 2 { bits |= OPT_CORDED; }
        if st.angle_tune_enabled { bits |= OPT_SENSOR_ANGLE; }
        if st.long_range_mode { bits |= OPT_LONG_DIST; }
        if self.xy_dpi_supported { bits |= OPT_XY_DPI; }
        self.xfer(Cmd::SetMouseSpecialOption, &[0, 0, bits], true)?;
        self.special_opts = Some(bits);
        Ok(())
    }

    // === Setters ===

    pub fn set_report_rate(&mut self, hz: u32, st: &mut MouseState) -> Result<(), String> {
        let clamped = hz.min(st.max_report_rate).max(125);
        self.xfer(Cmd::SetReportRate, &[0, 0, encode_rate(clamped)], true)?;
        st.report_rate_hz = clamped;
        Ok(())
    }

    pub fn set_current_dpi_stage(&mut self, stage: u8, st: &mut MouseState) -> Result<(), String> {
        let s = stage.min(st.max_dpi_stages.saturating_sub(1));
        self.xfer(Cmd::SetDpiStage, &[0, 0, s], true)?;
        st.current_dpi_stage = s;
        Ok(())
    }

    pub fn set_max_dpi_stages(&mut self, count: u8, st: &mut MouseState) -> Result<(), String> {
        let n = count.clamp(1, 8);
        // Never leave the mouse on a level that is about to disappear.
        if st.current_dpi_stage >= n {
            self.xfer(Cmd::SetDpiStage, &[0, 0, n - 1], true)?;
            st.current_dpi_stage = n - 1;
        }
        self.xfer(Cmd::SetDpiConfig, &[0, 0, n], true)?;
        st.max_dpi_stages = n;
        Ok(())
    }

    pub fn set_dpi_xy(&mut self, index: usize, dpi_x: u32, dpi_y: u32, st: &mut MouseState) -> Result<(), String> {
        if index >= 8 { return Err("Invalid DPI stage".into()); }
        let x = st.sensor.snap_dpi(dpi_x) as u16;
        let y = st.sensor.snap_dpi(dpi_y) as u16;
        if self.xy_dpi_supported {
            let [x0, x1] = x.to_le_bytes();
            let [y0, y1] = y.to_le_bytes();
            self.xfer(Cmd::SetDpiValueByXy, &[0, index as u8, x0, x1, y0, y1], true)?;
        } else {
            let [x0, x1] = x.to_le_bytes();
            self.xfer(Cmd::SetDpiValue, &[0, index as u8, x0, x1], true)?;
        }
        st.dpis[index].x = x as u32;
        st.dpis[index].y = if self.xy_dpi_supported { y as u32 } else { x as u32 };
        Ok(())
    }

    pub fn set_dpi_color(&mut self, index: usize, rgb: [u8; 3], st: &mut MouseState) -> Result<(), String> {
        if index >= 8 { return Err("Invalid DPI stage".into()); }
        self.xfer(Cmd::SetDpiColor, &[0, index as u8, rgb[0], rgb[1], rgb[2]], true)?;
        st.dpis[index].color = rgb;
        Ok(())
    }

    pub fn set_lod(&mut self, lod: u8, st: &mut MouseState) -> Result<(), String> {
        self.xfer(Cmd::SetSensorLift, &[0, 0, lod], true)?;
        st.lod = lod;
        Ok(())
    }

    pub fn set_debounce(&mut self, ms: u8, st: &mut MouseState) -> Result<(), String> {
        let v = ms.clamp(1, 30);
        self.xfer(Cmd::SetKeyDebounce, &[0, 0, v], true)?;
        st.debounce_ms = v;
        Ok(())
    }

    pub fn set_motion_sync(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.update_opts(st, |s| s.motion_sync = on)
    }

    pub fn set_angle_snapping(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.update_opts(st, |s| s.angle_snapping = on)
    }

    pub fn set_ripple_control(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.update_opts(st, |s| s.ripple_control = on)
    }

    pub fn set_sensor_mode(&mut self, mode: u8, st: &mut MouseState) -> Result<(), String> {
        // One bit: 2 = Corded, anything else is the normal mode.
        self.update_opts(st, |s| s.sensor_mode = mode.clamp(1, 2))
    }

    pub fn set_long_range_mode(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.update_opts(st, |s| s.long_range_mode = on)
    }

    pub fn set_sleep_time_secs(&mut self, secs: u16, st: &mut MouseState) -> Result<(), String> {
        let raw = (secs / 10).clamp(1, 255) as u8;
        self.xfer(Cmd::SetMotionLessSleepTime, &[0, 0, raw], true)?;
        st.sleep_time_raw = raw;
        st.sleep_time_secs = (raw as u16) * 10;
        Ok(())
    }

    pub fn set_angle_tune(&mut self, enabled: bool, deg: i8, st: &mut MouseState) -> Result<(), String> {
        self.xfer(Cmd::SetSensorAngle, &[0, 0, deg as u8], true)?;
        st.angle_tune_deg = deg;
        self.update_opts(st, |s| s.angle_tune_enabled = enabled)
    }

    pub fn set_dpi_led(&mut self, mode: u8, brightness: u8, speed: u8, st: &mut MouseState) -> Result<(), String> {
        let hw_bri = match brightness { 0 => 16u8, 1 => 127, _ => 255 };
        let hw_spd = match speed { 0 => 1u8, 1 => 3, _ => 5 };
        self.xfer(Cmd::SetRgb, &[0, 0, mode, hw_bri, hw_spd, 8], true)?;
        st.dpi_led.mode = mode;
        st.dpi_led.enabled = mode != 0;
        st.dpi_led.brightness = brightness;
        st.dpi_led.speed = speed;
        Ok(())
    }

    pub fn set_dongle_led(&mut self, mode: u8, brightness: u8, speed: u8, st: &mut MouseState) -> Result<(), String> {
        let hw_bri = match brightness { 0 => 16u8, 1 => 127, _ => 255 };
        let hw_spd = match speed { 0 => 1u8, 1 => 3, _ => 5 };
        self.xfer(Cmd::Set8kDongleRgb, &[0, 0, mode, hw_bri, hw_spd, 8], true)?;
        st.dongle_led.mode = mode;
        st.dongle_led.brightness = brightness;
        st.dongle_led.speed = speed;
        Ok(())
    }

    pub fn set_profile(&mut self, profile: u8, st: &mut MouseState) -> Result<(), String> {
        self.xfer(Cmd::SetMouseInfo, &[0, 0, profile.min(3)], true)?;
        st.profile = profile.min(3);
        self.refresh_all(st)
    }

    pub fn set_button(&mut self, index: usize, func: MouseButtonFn, st: &mut MouseState) -> Result<(), String> {
        if index >= 6 { return Err("Invalid button index".into()); }
        let [v3, v2, v1, cls] = encode_holtek_button(func).ok_or("This mouse has no such button function")?;
        self.send_no_reply(Cmd::SetKeyMatrix, &[0, index as u8, v3, v2, v1, cls])?;
        st.buttons[index] = func;
        Ok(())
    }

    pub fn start_pairing(&mut self) -> Result<(), String> {
        self.xfer(Cmd::SetPairMode, &[0, 0, 1], true)?;
        Ok(())
    }

    pub fn get_pairing_status(&self) -> Result<(u8, u8), String> {
        let r = self.xfer(Cmd::GetPairStatus, &[], true)?;
        Ok((r[1], 0))
    }

    pub fn exit_pairing(&self) -> Result<(), String> {
        let _ = self.xfer(Cmd::SetPairMode, &[0, 0, 15], true);
        Ok(())
    }

    pub fn factory_reset(&mut self, st: &mut MouseState) -> Result<(), String> {
        self.xfer(Cmd::ResetDefaultSettings, &[255], true)?;
        std::thread::sleep(std::time::Duration::from_millis(450));
        self.refresh_all(st)
    }
}

pub fn decode_rate(raw: u8) -> u32 {
    match raw {
        1 => 1000,
        2 => 500,
        4 => 250,
        8 => 125,
        33 => 2000,
        65 => 4000,
        129 => 8000,
        _ => 1000,
    }
}

pub fn encode_rate(hz: u32) -> u8 {
    match hz {
        125 => 8,
        250 => 4,
        500 => 2,
        1000 => 1,
        2000 => 33,
        4000 => 65,
        8000 => 129,
        _ => 1,
    }
}

fn decode_holtek_button(raw: [u8; 4]) -> MouseButtonFn {
    let [v3, v2, v1, cls] = raw;
    match cls {
        1 => if v3 == 0 { MouseButtonFn::Disable } else { MouseButtonFn::Shortcut },
        2 => match v3 {
            240 => MouseButtonFn::LeftClick,
            241 => MouseButtonFn::RightClick,
            242 => MouseButtonFn::MiddleClick,
            243 => MouseButtonFn::Back,
            244 => MouseButtonFn::Forward,
            245 => MouseButtonFn::WheelUp,
            246 => MouseButtonFn::WheelDown,
            247 => MouseButtonFn::ScrollLeft,
            248 => MouseButtonFn::ScrollRight,
            _ => MouseButtonFn::Custom(cls, v3 as u16),
        },
        3 => MouseButtonFn::Shortcut,
        11 => match v3 {
            1 => MouseButtonFn::DpiPlus,
            2 => MouseButtonFn::DpiMinus,
            _ => MouseButtonFn::DpiCycle,
        },
        12 => MouseButtonFn::Firepower { interval_ms: v2, count: v1 },
        240 => match v1 {
            1 => MouseButtonFn::ProfileSwitch,
            2 => MouseButtonFn::ReportRateSwitch,
            3 => MouseButtonFn::DpiLock(0),
            _ => MouseButtonFn::Custom(cls, ((v1 as u16) << 8) | v3 as u16),
        },
        _ => MouseButtonFn::Custom(cls, ((v1 as u16) << 8) | v3 as u16),
    }
}

/// `None` for functions this mouse has no code for.
fn encode_holtek_button(func: MouseButtonFn) -> Option<[u8; 4]> {
    Some(match func {
        MouseButtonFn::Disable => [0, 0, 0, 1],
        MouseButtonFn::LeftClick => [240, 0, 0, 2],
        MouseButtonFn::RightClick => [241, 0, 0, 2],
        MouseButtonFn::MiddleClick => [242, 0, 0, 2],
        MouseButtonFn::Back => [243, 0, 0, 2],
        MouseButtonFn::Forward => [244, 0, 0, 2],
        MouseButtonFn::WheelUp => [245, 0, 0, 2],
        MouseButtonFn::WheelDown => [246, 0, 0, 2],
        MouseButtonFn::ScrollLeft => [247, 0, 0, 2],
        MouseButtonFn::ScrollRight => [248, 0, 0, 2],
        MouseButtonFn::DpiCycle => [3, 0, 0, 11],
        MouseButtonFn::DpiPlus => [1, 0, 0, 11],
        MouseButtonFn::DpiMinus => [2, 0, 0, 11],
        MouseButtonFn::ProfileSwitch => [3, 0, 1, 240],
        MouseButtonFn::ReportRateSwitch => [3, 0, 2, 240],
        MouseButtonFn::DpiLock(_) => [200, 0, 3, 240],
        MouseButtonFn::Firepower { interval_ms, count } => [240, interval_ms, count.max(1), 12],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_codes_match_what_the_ui_offers() {
        use MouseButtonFn::*;
        let st = MouseState { protocol: MouseProtocol::Holtek, ..Default::default() };
        for f in [
            LeftClick, RightClick, MiddleClick, Back, Forward, WheelUp, WheelDown, ScrollLeft, ScrollRight, DpiPlus,
            DpiMinus, DpiCycle, DpiLock(0), ProfileSwitch, ReportRateSwitch, TurnAround, Disable, Shortcut,
            Firepower { interval_ms: 50, count: 3 },
        ] {
            let code = encode_holtek_button(f);
            assert_eq!(code.is_some(), st.supports_button(f), "{f:?}");
            if let Some(c) = code {
                assert_eq!(decode_holtek_button(c), f);
            }
        }
    }
}
