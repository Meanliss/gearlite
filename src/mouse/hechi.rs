//! HeChi HID mouse driver (VID `0x373B`, UsagePage `0xFFA0`, Usage `0x02`, Report ID `0x0B`).
//! Covers ATK A9 PRO MAX (HeChi variant) and its 1K/8K dongles.

use crate::win_hid::HidDevice;

use super::catalog::SensorType;
use super::types::{DpiStage, MouseButtonFn, MouseState};

pub const REPORT_ID: u8 = 0x0B;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    GetMouseInfo = 19,
    GetSleepStatus = 20,
    GetButtonInfo = 21,
    SetButtonInfo = 22,
    GetMouseConfig = 23,
    SetMouseConfig = 24,
    GetMouseDpiValues = 25,
    SetMouseDpiValues = 26,
    StartPairing = 27,
    GetPairingStatus = 28,
    ToggleCurrentConfig = 33,
    ResetMouseConfig = 48,
    GetSensorAngle = 51,
    SetSensorAngle = 52,
}

pub struct HeChiDriver {
    device: HidDevice,
    /// MouseConfig block as last read or written.
    cfg_raw: [u8; 30],
}

impl HeChiDriver {
    pub fn new(device: HidDevice) -> Self {
        Self {
            device,
            cfg_raw: [0u8; 30],
        }
    }

    fn send_cmd(&self, cmd: Cmd, payload: &[u8]) -> Result<[u8; 63], String> {
        let mut out = [0u8; 64];
        out[0] = REPORT_ID;
        out[1] = cmd as u8;
        let len = payload.len().min(61);
        out[2] = len as u8;
        out[3..3 + len].copy_from_slice(&payload[..len]);

        for _ in 0..4 {
            self.device.write(&out)?;
            for _ in 0..8 {
                let mut buf = [0u8; 64];
                let n = self.device.read_timeout(&mut buf, 180)?;
                if n < 3 {
                    break;
                }
                let slice = if buf[0] == REPORT_ID && n >= 4 {
                    &buf[1..n]
                } else {
                    &buf[..n]
                };
                if slice[0] == cmd as u8 {
                    let mut resp = [0u8; 63];
                    let copy = slice.len().min(63);
                    resp[..copy].copy_from_slice(&slice[..copy]);
                    return Ok(resp);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        Err(format!("Timeout waiting for HeChi reply (cmd 0x{:02X})", cmd as u8))
    }

    pub fn probe_online(&mut self, st: &mut MouseState) -> Result<bool, String> {
        let r = self.send_cmd(Cmd::GetSleepStatus, &[])?;
        st.online = r[3] != 0;
        Ok(st.online)
    }

    pub fn refresh_battery(&mut self, st: &mut MouseState) -> Result<(), String> {
        if !self.probe_online(st)? {
            return Ok(());
        }
        let info = self.send_cmd(Cmd::GetMouseInfo, &[])?;
        // baseOffset = 3: +0=mode, +7..8=recvVer, +9..10=mouseVer, +11=cid, +12=mid, +13=charge, +14=bat%, +16=online, +17=profile
        st.conn_type = info[3];
        st.is_wired = matches!(st.conn_type, 2 | 3 | 6 | 7);
        st.max_report_rate = match st.conn_type {
            0 | 2 => 1000,
            4 | 6 => 2000,
            1 | 7 => 4000,
            _ => 8000,
        };
        st.fw_dongle = format!("v{}.{:02}", info[11], info[10]);
        st.fw_device = format!("v{}.{:02}", info[13], info[12]);
        st.cid = info[14];
        st.mid = info[15];
        st.battery_has_voltage = false;
        st.battery_charging = info[16] == 1;
        let lvl = info[17].min(100);
        st.battery_level = lvl;
        st.battery_raw_level = lvl;
        st.battery_voltage_level = lvl;
        st.support_profiles = true;
        st.profile = info[20].min(3);
        Ok(())
    }

    pub fn refresh_tray_summary(&mut self, st: &mut MouseState) -> Result<(), String> {
        self.refresh_battery(st)?;
        if !st.online {
            return Ok(());
        }
        let cfg = self.send_cmd(Cmd::GetMouseConfig, &[])?;
        self.cfg_raw.copy_from_slice(&cfg[3..33]);
        self.parse_cfg(st);
        self.read_dpi_values(st)
    }

    pub fn refresh_all(&mut self, st: &mut MouseState) -> Result<(), String> {
        st.product_name = "ATK A9 PRO MAX".into();
        st.sensor = SensorType::Paw3395Ultra;
        self.refresh_battery(st)?;
        if !st.online {
            return Ok(());
        }

        let cfg = self.send_cmd(Cmd::GetMouseConfig, &[])?;
        self.cfg_raw.copy_from_slice(&cfg[3..33]);
        self.parse_cfg(st);

        self.read_dpi_values(st)?;

        if let Ok(ang) = self.send_cmd(Cmd::GetSensorAngle, &[]) {
            st.angle_tune_supported = true;
            st.angle_tune_deg = ang[3] as i8;
            st.angle_tune_enabled = ang[4] == 1;
        }

        if let Ok(btns) = self.send_cmd(Cmd::GetButtonInfo, &[]) {
            // HeChi order: left(0), center(1), right(2), side1/back(3), side2/fwd(4), bottom(5)
            // UI order: left(0), right(1), middle(2), forward(3), back(4), dpi(5)
            let map = [0usize, 2, 1, 4, 3, 5];
            for (ui_i, &hc_i) in map.iter().enumerate() {
                let o = 3 + hc_i * 3;
                let param = ((btns[o + 1] as u16) << 8) | (btns[o + 2] as u16);
                st.buttons[ui_i] = if btns[o] == 255 {
                    MouseButtonFn::Disable
                } else {
                    MouseButtonFn::from_compx_raw(btns[o], param)
                };
            }
        }
        Ok(())
    }

    fn parse_cfg(&self, st: &mut MouseState) {
        let c = &self.cfg_raw;
        st.report_rate_hz = decode_hechi_rate(c[0]).min(st.max_report_rate);
        st.max_dpi_stages = c[2].clamp(1, 8);
        st.current_dpi_stage = c[3].min(7);
        st.lod = c[6].clamp(1, 3);
        st.debounce_ms = c[7].min(30);
        st.motion_sync = c[8] == 1;
        st.angle_snapping = c[10] == 1;
        st.ripple_control = c[11] == 1;
        st.performance_state = c[13] == 1;
        st.performance_minutes = c[14];
        st.sensor_mode = c[15].min(2);
        st.long_range_supported = !st.is_wired;
        st.long_range_mode = c[16] == 1;
        st.sleep_time_raw = c[25];
        st.sleep_time_secs = (c[25] as u16) * 10;
    }

    /// Change single bytes of the config block. The mouse only takes the block as a whole, so
    /// it is read again first: it may have changed on the mouse (DPI button), and writing a
    /// block that was never read would wipe every other setting.
    fn update_cfg(&mut self, change: impl FnOnce(&mut [u8; 30])) -> Result<(), String> {
        let cfg = self.send_cmd(Cmd::GetMouseConfig, &[])?;
        let mut next = [0u8; 30];
        next.copy_from_slice(&cfg[3..33]);
        change(&mut next);
        self.send_cmd(Cmd::SetMouseConfig, &next)?;
        self.cfg_raw = next;
        Ok(())
    }

    fn read_dpi_values(&self, st: &mut MouseState) -> Result<(), String> {
        let r = self.send_cmd(Cmd::GetMouseDpiValues, &[])?;
        let count = (r[1].saturating_sub(1) / 6).min(8) as usize;
        for i in 0..count {
            let o = 3 + i * 6;
            // HeChi uses PAW3950Ultra triplet encoding in ATK HUB
            let (x, y) = SensorType::Paw3950Ultra.decode_compx_dpi(r[o], r[o + 1], r[o + 2]);
            st.dpis[i] = DpiStage { x, y, color: [r[o + 3], r[o + 4], r[o + 5]] };
        }
        Ok(())
    }

    fn write_all_dpis(&self, st: &MouseState) -> Result<(), String> {
        let mut payload = [0u8; 48];
        for i in 0..8 {
            let (xl, yl, ex) = SensorType::Paw3950Ultra.encode_compx_dpi(st.dpis[i].x, st.dpis[i].y);
            let o = i * 6;
            payload[o] = xl;
            payload[o + 1] = yl;
            payload[o + 2] = ex;
            payload[o + 3..o + 6].copy_from_slice(&st.dpis[i].color);
        }
        self.send_cmd(Cmd::SetMouseDpiValues, &payload)?;
        Ok(())
    }

    // === Setters ===

    pub fn set_report_rate(&mut self, hz: u32, st: &mut MouseState) -> Result<(), String> {
        let clamped = hz.min(st.max_report_rate).max(125);
        let raw = encode_hechi_rate(clamped);
        self.update_cfg(|c| c[..2].fill(raw))?;
        st.report_rate_hz = clamped;
        Ok(())
    }

    pub fn set_current_dpi_stage(&mut self, stage: u8, st: &mut MouseState) -> Result<(), String> {
        let s = stage.min(st.max_dpi_stages.saturating_sub(1));
        self.update_cfg(|c| c[3] = s)?;
        st.current_dpi_stage = s;
        Ok(())
    }

    pub fn set_max_dpi_stages(&mut self, count: u8, st: &mut MouseState) -> Result<(), String> {
        let n = count.clamp(1, 8);
        // Never leave the mouse on a level that no longer exists.
        self.update_cfg(|c| {
            c[2] = n;
            c[3] = c[3].min(n - 1);
        })?;
        st.max_dpi_stages = n;
        st.current_dpi_stage = self.cfg_raw[3];
        Ok(())
    }

    pub fn set_dpi_xy(&mut self, index: usize, dpi_x: u32, dpi_y: u32, st: &mut MouseState) -> Result<(), String> {
        if index >= 8 { return Err("Invalid DPI stage".into()); }
        st.dpis[index].x = st.sensor.snap_dpi(dpi_x);
        st.dpis[index].y = st.sensor.snap_dpi(dpi_y);
        self.write_all_dpis(st)
    }

    pub fn set_dpi_color(&mut self, index: usize, rgb: [u8; 3], st: &mut MouseState) -> Result<(), String> {
        if index >= 8 { return Err("Invalid DPI stage".into()); }
        st.dpis[index].color = rgb;
        self.write_all_dpis(st)
    }

    pub fn set_lod(&mut self, lod: u8, st: &mut MouseState) -> Result<(), String> {
        self.update_cfg(|c| c[6] = lod)?;
        st.lod = lod;
        Ok(())
    }

    pub fn set_debounce(&mut self, ms: u8, st: &mut MouseState) -> Result<(), String> {
        let v = ms.min(30);
        self.update_cfg(|c| c[7] = v)?;
        st.debounce_ms = v;
        Ok(())
    }

    pub fn set_motion_sync(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.update_cfg(|c| c[8] = on as u8)?;
        st.motion_sync = on;
        Ok(())
    }

    pub fn set_angle_snapping(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.update_cfg(|c| c[10] = on as u8)?;
        st.angle_snapping = on;
        Ok(())
    }

    pub fn set_ripple_control(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.update_cfg(|c| c[11] = on as u8)?;
        st.ripple_control = on;
        Ok(())
    }

    pub fn set_sensor_mode(&mut self, mode: u8, st: &mut MouseState) -> Result<(), String> {
        self.update_cfg(|c| c[15] = mode.min(2))?;
        st.sensor_mode = mode.min(2);
        Ok(())
    }

    pub fn set_long_range_mode(&mut self, on: bool, st: &mut MouseState) -> Result<(), String> {
        self.update_cfg(|c| c[16] = on as u8)?;
        st.long_range_mode = on;
        Ok(())
    }

    pub fn set_sleep_time_secs(&mut self, secs: u16, st: &mut MouseState) -> Result<(), String> {
        let raw = (secs / 10).clamp(1, 255) as u8;
        self.update_cfg(|c| c[25] = raw)?;
        st.sleep_time_raw = raw;
        st.sleep_time_secs = (raw as u16) * 10;
        Ok(())
    }

    pub fn set_angle_tune(&mut self, enabled: bool, deg: i8, st: &mut MouseState) -> Result<(), String> {
        self.send_cmd(Cmd::SetSensorAngle, &[deg as u8, enabled as u8])?;
        st.angle_tune_enabled = enabled;
        st.angle_tune_deg = deg;
        Ok(())
    }

    pub fn set_profile(&mut self, profile: u8, st: &mut MouseState) -> Result<(), String> {
        self.send_cmd(Cmd::ToggleCurrentConfig, &[profile.min(3)])?;
        st.profile = profile.min(3);
        self.refresh_all(st)
    }

    pub fn set_button(&mut self, ui_index: usize, func: MouseButtonFn, st: &mut MouseState) -> Result<(), String> {
        if ui_index >= 6 { return Err("Invalid button index".into()); }
        if !st.supports_button(func) { return Err("This mouse has no such button function".into()); }
        // All six buttons are written at once. Start from what the mouse has now, so functions
        // GearLite doesn't know stay as they are.
        // HeChi order: left(0), center(1), right(2), side1/back(3), side2/fwd(4), bottom(5)
        let btns = self.send_cmd(Cmd::GetButtonInfo, &[])?;
        let mut payload = [0u8; 18];
        payload.copy_from_slice(&btns[3..21]);
        let o = [0usize, 2, 1, 4, 3, 5][ui_index] * 3;
        let (class, param) = if func == MouseButtonFn::Disable { (255, 0) } else { func.to_compx_raw() };
        payload[o] = class;
        payload[o + 1..o + 3].copy_from_slice(&param.to_be_bytes());
        self.send_cmd(Cmd::SetButtonInfo, &payload)?;
        st.buttons[ui_index] = func;
        Ok(())
    }

    pub fn start_pairing(&mut self) -> Result<(), String> {
        self.send_cmd(Cmd::StartPairing, &[])?;
        Ok(())
    }

    pub fn get_pairing_status(&self) -> Result<(u8, u8), String> {
        let r = self.send_cmd(Cmd::GetPairingStatus, &[])?;
        Ok((r[3], 0))
    }

    pub fn factory_reset(&mut self, st: &mut MouseState) -> Result<(), String> {
        self.send_cmd(Cmd::ResetMouseConfig, &[255])?;
        std::thread::sleep(std::time::Duration::from_millis(450));
        self.refresh_all(st)
    }
}

fn decode_hechi_rate(raw: u8) -> u32 {
    match raw {
        1 => 1000,
        2 => 500,
        4 => 250,
        8 => 125,
        16 => 2000,
        32 => 4000,
        64 => 8000,
        _ => 1000,
    }
}

fn encode_hechi_rate(hz: u32) -> u8 {
    match hz {
        125 => 8,
        250 => 4,
        500 => 2,
        1000 => 1,
        2000 => 16,
        4000 => 32,
        8000 => 64,
        _ => 1,
    }
}
