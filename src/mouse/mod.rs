//! VGN Mouse HID Driver (JmServe / Compx protocol)
//! Reverse-engineered from VGN VHUB for VGN Dragonfly F2 Master / F2 Master+
//! (VID 0x3554, PID 0xFB57 wired / 0xFB56 2.4GHz receiver) and compatible VGN mice.

pub mod battery;

use std::cell::Cell;

use crate::win_hid::{HidApi, HidDevice};
use battery::{BatteryEstimator, BatteryReading};

pub const REPORT_ID: u8 = 0x08;

// Known VGN / Compx USB Vendor IDs
pub const VID_COMPX: u16 = 0x3554; // 13652
pub const VID_VGN_NEW: u16 = 0x391D; // 14621

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    EncryptionData = 1,
    DeviceOnLine = 3,
    BatteryLevel = 4,
    WriteFlashData = 7,
    ReadFlashData = 8,
    ClearSetting = 9,
    /// Sent by the mouse on its own when something changes (see [`status`]).
    StatusChanged = 10,
    GetCurrentConfig = 14,
    SetCurrentConfig = 15,
    ReadVersionId = 18,
    SetLongRangeMode = 22,
    GetLongRangeMode = 23,
    GetDongleVersion = 29,
}

/// Bits of byte 5 in an unsolicited `StatusChanged` report (from VHUB's handler).
pub mod status {
    pub const DPI: u8 = 0x01;
    pub const REPORT_RATE: u8 = 0x02;
    pub const PROFILE: u8 = 0x04;
    pub const BATTERY: u8 = 0x40;
}

pub mod eeprom {
    pub const REPORT_RATE: u16 = 0;
    pub const MAX_DPI_STAGE: u16 = 2;
    pub const CURRENT_DPI: u16 = 4;
    pub const LOD: u16 = 10;
    pub const DPI_VALUE: u16 = 12;
    pub const DPI_COLOR: u16 = 44;
    pub const DPI_EFFECT_MODE: u16 = 76;
    pub const DPI_EFFECT_STATE: u16 = 82;
    pub const KEY_FUNCTION: u16 = 96;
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
    pub const SENSOR_FPS_20K: u16 = 225;
    #[allow(dead_code)]
    pub const WHEEL_DEBOUNCE: u16 = 227;
    pub const SHORTCUT_KEY: u16 = 256;
    pub const MACRO: u16 = 768;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SensorType {
    Paw3395,
    Paw3950,
    Paw3311,
}

impl SensorType {
    pub fn name(&self) -> &'static str {
        match self {
            SensorType::Paw3395 => "PAW3395",
            SensorType::Paw3950 => "PAW3950",
            SensorType::Paw3311 => "PAW3311",
        }
    }

    pub fn max_dpi(&self) -> u32 {
        match self {
            SensorType::Paw3950 => 42_000,
            SensorType::Paw3395 => 26_000,
            SensorType::Paw3311 => 12_000,
        }
    }

    pub fn lod_options(&self) -> &'static [(u8, &'static str)] {
        match self {
            SensorType::Paw3950 => &[(3, "0.7 mm"), (1, "1.0 mm"), (2, "2.0 mm")],
            SensorType::Paw3395 | SensorType::Paw3311 => &[(1, "1.0 mm"), (2, "2.0 mm")],
        }
    }
}

#[derive(Clone, Debug)]
pub struct DpiStage {
    pub x: u32,
    pub y: u32,
    pub color: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButtonFn {
    Disable,
    LeftClick,
    RightClick,
    MiddleClick,
    Back,
    Forward,
    DpiCycle,
    DpiPlus,
    DpiMinus,
    ReportRateSwitch,
    ProfileSwitch,
    DpiLock,
    Shortcut,
    Macro(u8),
    Custom(u8, u16),
}

impl MouseButtonFn {
    pub fn from_raw(fn_type: u8, param: u16) -> Self {
        match (fn_type, param) {
            (0, _) => Self::Disable,
            (1, 0x0100) | (1, 0x0001) => Self::LeftClick,
            (1, 0x0200) | (1, 0x0002) => Self::RightClick,
            (1, 0x0400) | (1, 0x0004) => Self::MiddleClick,
            (1, 0x0800) | (1, 0x0008) => Self::Back,
            (1, 0x1000) | (1, 0x0010) => Self::Forward,
            (2, 0x0100) | (2, 0x0001) => Self::DpiCycle,
            (2, 0x0200) | (2, 0x0002) => Self::DpiPlus,
            (2, 0x0300) | (2, 0x0003) => Self::DpiMinus,
            (5, _) => Self::Shortcut,
            (6, p) => Self::Macro((p & 0xFF) as u8),
            (7, _) => Self::ReportRateSwitch,
            (9, _) => Self::ProfileSwitch,
            (10, _) => Self::DpiLock,
            (t, p) => Self::Custom(t, p),
        }
    }

    pub fn to_raw(self) -> (u8, u16) {
        match self {
            Self::Disable => (0, 0),
            Self::LeftClick => (1, 0x0100),
            Self::RightClick => (1, 0x0200),
            Self::MiddleClick => (1, 0x0400),
            Self::Back => (1, 0x0800),
            Self::Forward => (1, 0x1000),
            Self::DpiCycle => (2, 0x0100),
            Self::DpiPlus => (2, 0x0200),
            Self::DpiMinus => (2, 0x0300),
            Self::Shortcut => (5, 0x0000),
            Self::Macro(cycles) => (6, cycles as u16),
            Self::ReportRateSwitch => (7, 0x0000),
            Self::ProfileSwitch => (9, 0x0000),
            Self::DpiLock => (10, 0x0000),
            Self::Custom(t, p) => (t, p),
        }
    }
}

#[derive(Clone, Debug)]
pub struct MouseMacroStep {
    /// 0 = Key Down, 1 = Key Up
    pub is_up: bool,
    /// 1 = Keyboard HID usage, 2 = Consumer/Media, 3 = Mouse button
    pub key_type: u8,
    pub code: u16,
    pub delay_ms: u16,
}

#[derive(Clone, Debug)]
pub struct MouseMacro {
    pub name: String,
    pub steps: Vec<MouseMacroStep>,
    pub repeat_count: u8,
}

#[derive(Clone, Debug)]
pub struct MouseState {
    pub connected: bool,
    pub online: bool,
    pub product_name: String,
    pub vid: u16,
    pub pid: u16,
    pub cid: u8,
    pub mid: u8,
    pub conn_type: u8,
    pub is_wired: bool,
    pub max_report_rate: u32,
    pub sensor: SensorType,
    pub fw_device: String,
    pub fw_dongle: String,
    /// Percentage to show, smoothed the way VGN VHUB does it (see `battery.rs`).
    pub battery_level: u8,
    /// Percentage as reported by the mouse firmware.
    pub battery_raw_level: u8,
    /// Percentage derived from the cell voltage alone.
    pub battery_voltage_level: u8,
    pub battery_charging: bool,
    pub battery_voltage_mv: u16,
    /// 2.4 GHz radio address reported by `DeviceOnLine`; identifies the mouse.
    pub radio_addr: [u8; 3],
    pub profile: u8,
    pub support_profiles: bool,

    // Configurable parameters from EEPROM
    pub report_rate_hz: u32,
    pub max_dpi_stages: u8,
    pub current_dpi_stage: u8,
    pub dpis: [DpiStage; 8],
    pub lod: u8,
    pub debounce_ms: u8,
    pub motion_sync: bool,
    pub angle_snapping: bool,
    pub ripple_control: bool,
    pub sleep_time_raw: u8,
    pub performance_state: bool,
    pub performance_minutes: u8,
    pub sensor_mode: u8, // 0=LP, 1=HP, 2=Corded
    pub fps_20k_supported: bool,
    pub fps_20k: bool,
    pub angle_tune_supported: bool,
    pub angle_tune_enabled: bool,
    pub angle_tune_deg: i8,
    pub long_range_supported: bool,
    pub long_range_mode: bool,
    pub dpi_led_enabled: bool,
    pub dpi_led_mode: u8,

    // 6 buttons: Left, Right, Middle, Forward, Back, DPI
    pub buttons: [MouseButtonFn; 6],
    pub macros: [MouseMacro; 6],
}

impl Default for MouseState {
    fn default() -> Self {
        let default_dpis = [
            DpiStage { x: 400, y: 400, color: [255, 0, 0] },
            DpiStage { x: 800, y: 800, color: [0, 128, 255] },
            DpiStage { x: 1600, y: 1600, color: [0, 220, 100] },
            DpiStage { x: 3200, y: 3200, color: [255, 220, 0] },
            DpiStage { x: 6400, y: 6400, color: [0, 240, 255] },
            DpiStage { x: 8000, y: 8000, color: [220, 0, 255] },
            DpiStage { x: 12000, y: 12000, color: [255, 120, 0] },
            DpiStage { x: 16000, y: 16000, color: [255, 255, 255] },
        ];
        let empty_macro = MouseMacro {
            name: String::new(),
            steps: Vec::new(),
            repeat_count: 1,
        };
        Self {
            connected: false,
            online: false,
            product_name: "No VGN Mouse Detected".into(),
            vid: 0,
            pid: 0,
            cid: 0,
            mid: 0,
            conn_type: 0,
            is_wired: false,
            max_report_rate: 8000,
            sensor: SensorType::Paw3950,
            fw_device: "--".into(),
            fw_dongle: "--".into(),
            battery_level: 0,
            battery_raw_level: 0,
            battery_voltage_level: 0,
            battery_charging: false,
            battery_voltage_mv: 0,
            radio_addr: [0; 3],
            profile: 0,
            support_profiles: false,
            report_rate_hz: 1000,
            max_dpi_stages: 4,
            current_dpi_stage: 1,
            dpis: default_dpis,
            lod: 1,
            debounce_ms: 4,
            motion_sync: false,
            angle_snapping: false,
            ripple_control: false,
            sleep_time_raw: 6,
            performance_state: false,
            performance_minutes: 6,
            sensor_mode: 1,
            fps_20k_supported: false,
            fps_20k: false,
            angle_tune_supported: false,
            angle_tune_enabled: false,
            angle_tune_deg: 0,
            long_range_supported: false,
            long_range_mode: false,
            dpi_led_enabled: true,
            dpi_led_mode: 1,
            buttons: [
                MouseButtonFn::LeftClick,
                MouseButtonFn::RightClick,
                MouseButtonFn::MiddleClick,
                MouseButtonFn::Forward,
                MouseButtonFn::Back,
                MouseButtonFn::DpiCycle,
            ],
            macros: std::array::from_fn(|_| empty_macro.clone()),
        }
    }
}

pub struct VgnMouseDriver {
    device: Option<HidDevice>,
    flash: [u8; 4096],
    pub state: MouseState,
    /// Battery smoothing state. Long-lived owners (the tray loop) move it between drivers.
    pub battery_model: BatteryEstimator,
    /// `StatusChanged` bits seen but not handled yet.
    status_flags: Cell<u8>,
}

impl VgnMouseDriver {
    pub fn new() -> Self {
        Self {
            device: None,
            flash: [0xFF; 4096],
            state: MouseState::default(),
            battery_model: BatteryEstimator::default(),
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

    fn calc_packet_crc(pkt16: &[u8; 16]) -> u8 {
        Self::calc_crc(pkt16).wrapping_sub(REPORT_ID)
    }

    fn open_candidate(&mut self, api: &HidApi) -> Result<bool, String> {
        self.device = None;
        self.state = MouseState::default();

        let candidate = api.device_list().find(|d| {
            let vid = d.vendor_id();
            if vid != VID_COMPX && vid != VID_VGN_NEW {
                return false;
            }
            let path = d.path().to_ascii_lowercase();
            (d.usage_page() == 0xFF02 && d.usage() == 0x0002)
                || path.contains("mi_01&col05")
        });

        let Some(info) = candidate else {
            return Ok(false);
        };

        let vid = info.vendor_id();
        let pid = info.product_id();
        let product = info
            .product_string()
            .map(|s| s.to_string())
            .unwrap_or_else(|| match (vid, pid) {
                (VID_COMPX, 0xFB57) => "VGN Dragonfly F2 Master+".into(),
                (VID_COMPX, 0xFB56) => "VGN F2 Master+ (2.4GHz)".into(),
                _ => format!("VGN Mouse ({vid:04X}:{pid:04X})"),
            });

        let dev = api
            .open_path(info.path())
            .map_err(|e| format!("Failed to open VGN mouse HID: {e}"))?;

        self.device = Some(dev);
        self.state.connected = true;
        self.state.vid = vid;
        self.state.pid = pid;
        self.state.product_name = product;
        Ok(true)
    }

    pub fn disconnect(&mut self) {
        self.device = None;
        self.state = MouseState::default();
        self.battery_model.reset();
        self.status_flags.set(0);
    }

    pub fn connect(&mut self, api: &HidApi) -> Result<bool, String> {
        if !self.open_candidate(api)? {
            return Ok(false);
        }
        if let Err(e) = self.refresh_all() {
            self.disconnect();
            return Err(e);
        }
        Ok(true)
    }

    /// Lightweight connection for the background tray daemon: reads only online status,
    /// battery, report rate, DPI stage count/index, and the active DPI value (~4–5 HID packets
    /// instead of a full ~35-packet EEPROM + macro dump).
    pub fn connect_for_tray(&mut self, api: &HidApi) -> Result<bool, String> {
        if !self.open_candidate(api)? {
            return Ok(false);
        }
        if let Err(e) = self.refresh_tray_summary() {
            self.disconnect();
            return Err(e);
        }
        Ok(true)
    }

    fn refresh_tray_summary(&mut self) -> Result<(), String> {
        self.refresh_battery()?;
        if !self.state.online {
            return Ok(());
        }
        // Read report rate (0..2), max DPI stages (2..4), current DPI stage (4..6) in 1 packet.
        self.read_flash_range(eeprom::REPORT_RATE, eeprom::CURRENT_DPI + 2)?;
        self.state.max_dpi_stages = self.flash[eeprom::MAX_DPI_STAGE as usize].clamp(1, 8);
        self.state.current_dpi_stage = self.flash[eeprom::CURRENT_DPI as usize].min(7);
        // Read configured DPI stages (up to 4 packets max) so tooltip & DPI switches stay exact.
        let dpi_end = eeprom::DPI_VALUE + (self.state.max_dpi_stages as u16) * 4;
        self.read_flash_range(eeprom::DPI_VALUE, dpi_end)?;
        self.parse_flash_into_state();
        Ok(())
    }

    /// Cheap wake check (`DeviceOnLine` only) before doing a full `refresh_all()`.
    pub fn probe_online(&mut self) -> Result<bool, String> {
        if self.device.is_none() {
            return Ok(false);
        }
        let online_resp = self.send_cmd(Command::DeviceOnLine, &[])?;
        if online_resp[1] != 0 {
            return Err(format!("DeviceOnLine rejected by mouse (status {})", online_resp[1]));
        }
        self.state.online = online_resp[5] == 1;
        self.state.radio_addr = [online_resp[8], online_resp[7], online_resp[6]];
        if !self.state.online {
            self.battery_model.reset();
        }
        Ok(self.state.online)
    }

    fn send_packet(&self, pkt: &[u8; 16]) -> Result<[u8; 16], String> {
        let dev = self
            .device
            .as_ref()
            .ok_or_else(|| "Mouse not connected".to_string())?;

        let mut out = [0u8; 17];
        out[0] = REPORT_ID;
        out[1..17].copy_from_slice(pkt);

        let check_len = if pkt[0] == Command::ReadFlashData as u8 || pkt[0] == Command::WriteFlashData as u8 {
            5
        } else {
            3
        };

        for _attempt in 0..5 {
            dev.write(&out)
                .map_err(|e| format!("HID write failed: {e}"))?;

            // Read responses until matching command arrives (ignoring unsolicited status packets)
            for _ in 0..8 {
                let mut buf = [0u8; 32];
                let n = dev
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

    /// Remember a `StatusChanged` report seen while waiting for another reply.
    fn note_status(&self, report: &[u8]) {
        if report[0] == Command::StatusChanged as u8 && report.len() > 5 {
            self.status_flags.set(self.status_flags.get() | report[5]);
        }
    }

    /// Read any reports the mouse sent on its own (DPI button pressed, charger plugged in,
    /// profile switched…) and refresh what they say changed. Never blocks.
    /// Returns the `status` bits that were handled.
    pub fn poll_status(&mut self) -> Result<u8, String> {
        let Some(dev) = self.device.as_ref() else { return Ok(0) };
        for _ in 0..16 {
            let mut buf = [0u8; 32];
            let n = dev.read_timeout(&mut buf, 0).map_err(|e| format!("HID read failed: {e}"))?;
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
                    self.state.profile = prof[5];
                }
            }
            self.parse_flash_into_state();
            for i in 0..6 {
                if matches!(self.state.buttons[i], MouseButtonFn::Macro(_)) {
                    let _ = self.read_macro_slot(i);
                }
            }
        } else if flags & (status::DPI | status::REPORT_RATE) != 0 {
            if flags & status::REPORT_RATE != 0 {
                self.read_flash_range(eeprom::REPORT_RATE, eeprom::REPORT_RATE + 2)?;
            }
            if flags & status::DPI != 0 {
                self.read_flash_range(eeprom::CURRENT_DPI, eeprom::CURRENT_DPI + 2)?;
            }
            self.parse_flash_into_state();
        }
        if flags & status::BATTERY != 0 {
            self.refresh_battery()?;
        }
        Ok(flags)
    }

    /// Ask whether the mouse is awake and, if so, read its battery.
    pub fn refresh_battery(&mut self) -> Result<(), String> {
        if self.device.is_none() {
            return Ok(());
        }
        let online_resp = self.send_cmd(Command::DeviceOnLine, &[])?;
        if online_resp[1] != 0 {
            return Err(format!("DeviceOnLine rejected by mouse (status {})", online_resp[1]));
        }
        self.state.online = online_resp[5] == 1;
        self.state.radio_addr = [online_resp[8], online_resp[7], online_resp[6]];
        if !self.state.online {
            // Like VHUB: start the smoothing again from the saved value once it wakes up.
            self.battery_model.reset();
            return Ok(());
        }
        let bat = self.send_cmd(Command::BatteryLevel, &[])?;
        if bat[1] == 0 {
            let reading = BatteryReading {
                raw_level: bat[5].min(100),
                charging: bat[6] == 1,
                voltage_mv: ((bat[7] as u16) << 8) | (bat[8] as u16),
            };
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let key = self.battery_key();
            self.state.battery_level = self.battery_model.observe(&key, reading, now);
            self.state.battery_voltage_level = self.battery_model.voltage_level();
            self.state.battery_raw_level = reading.raw_level;
            self.state.battery_charging = reading.charging;
            self.state.battery_voltage_mv = reading.voltage_mv;
        }
        Ok(())
    }

    /// Which saved battery state belongs to this mouse: its radio address (as VHUB uses),
    /// or the USB IDs when the mouse doesn't report one.
    fn battery_key(&self) -> String {
        let a = self.state.radio_addr;
        if a == [0, 0, 0] || a == [0xFF, 0xFF, 0xFF] {
            format!("{:04x}{:04x}", self.state.vid, self.state.pid)
        } else {
            format!("{:02x}{:02x}{:02x}", a[0], a[1], a[2])
        }
    }

    pub fn refresh_all(&mut self) -> Result<(), String> {
        // 1. EncryptionData -> CID, MID, connection type, sensor detection
        let enc = self.send_cmd(Command::EncryptionData, &[0x1A, 0x2B, 0x3C, 0x4D, 0, 0, 0, 0])?;
        if enc[1] == 0 {
            let cid = enc[9];
            let mid = enc[10];
            let conn_type = enc[11];
            self.state.cid = cid;
            self.state.mid = mid;
            self.state.conn_type = conn_type;

            match conn_type {
                2 => {
                    self.state.is_wired = true;
                    self.state.max_report_rate = 1000;
                }
                3 => {
                    self.state.is_wired = true;
                    self.state.max_report_rate = 8000;
                }
                0 => {
                    self.state.is_wired = false;
                    self.state.max_report_rate = 1000;
                }
                1 => {
                    self.state.is_wired = false;
                    self.state.max_report_rate = 4000;
                }
                4 => {
                    self.state.is_wired = false;
                    self.state.max_report_rate = 2000;
                }
                5 => {
                    self.state.is_wired = false;
                    self.state.max_report_rate = 8000;
                }
                _ => {
                    self.state.max_report_rate = 8000;
                }
            }

            self.state.fps_20k_supported = cid == 118 && mid > 16 && ![25, 26, 27].contains(&mid);

            // High-DPI PAW3950 MIDs from JmServe
            const PAW3950_MIDS: &[u8] = &[
                1, 2, 3, 6, 7, 8, 21, 22, 23, 24, 32, 33, 34, 35, 38, 39, 40, 41, 42, 46, 48, 56,
            ];
            if [64337, 64336, 62737, 4152, 6706].contains(&self.state.pid) {
                self.state.sensor = SensorType::Paw3311;
                self.state.max_report_rate = 1000;
            } else if (cid == 109 || cid == 118) && PAW3950_MIDS.contains(&mid) {
                self.state.sensor = SensorType::Paw3950;
            } else {
                self.state.sensor = SensorType::Paw3395;
            }
        }

        // 2. Online & Battery
        self.refresh_battery()?;
        if !self.state.online {
            return Ok(());
        }

        // 3. Firmware versions
        if let Ok(ver) = self.send_cmd(Command::ReadVersionId, &[]) {
            if ver[1] == 0 {
                self.state.fw_device = format!("v{}.{:02X}", ver[5], ver[6]);
            }
        }
        if let Ok(dver) = self.send_cmd(Command::GetDongleVersion, &[]) {
            if dver[1] == 0 {
                self.state.fw_dongle = format!("v{}.{:02X}", dver[5], dver[6]);
            }
        }

        // 4. Current onboard profile
        if let Ok(prof) = self.send_cmd(Command::GetCurrentConfig, &[]) {
            self.state.support_profiles = prof[1] == 0;
            if prof[1] == 0 {
                self.state.profile = prof[5];
            }
        }

        // 5. Long-range RF mode (wireless only)
        if !self.state.is_wired {
            if let Ok(lr) = self.send_cmd(Command::GetLongRangeMode, &[]) {
                self.state.long_range_supported = lr[1] == 0;
                if lr[1] == 0 {
                    self.state.long_range_mode = lr[5] == 1;
                }
            }
        } else {
            self.state.long_range_supported = false;
        }

        // 6. Read 256-byte EEPROM config block (in 10-byte chunks)
        self.read_flash_range(0, 256)?;
        self.parse_flash_into_state();

        // 7. Read macro headers for any buttons bound to Macro
        for i in 0..6 {
            if matches!(self.state.buttons[i], MouseButtonFn::Macro(_)) {
                let _ = self.read_macro_slot(i);
            }
        }

        Ok(())
    }

    fn read_flash_range(&mut self, start: u16, end: u16) -> Result<(), String> {
        let mut addr = start;
        while addr < end {
            let len = ((end - addr).min(10)) as u8;
            let mut pkt = [0u8; 16];
            pkt[0] = Command::ReadFlashData as u8;
            pkt[2] = (addr >> 8) as u8;
            pkt[3] = (addr & 0xFF) as u8;
            pkt[4] = len;
            pkt[15] = Self::calc_packet_crc(&pkt);

            let resp = self.send_packet(&pkt)?;
            if resp[1] != 0 {
                return Err(format!("Mouse rejected EEPROM read at 0x{addr:04X} (status {})", resp[1]));
            }
            let rlen = (resp[4] as usize).min(10);
            for j in 0..rlen {
                let idx = addr as usize + j;
                if idx < self.flash.len() {
                    self.flash[idx] = resp[5 + j];
                }
            }
            addr += len as u16;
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
        self.parse_flash_into_state();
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
        self.parse_flash_into_state();
        Ok(())
    }

    fn decode_dpi(&self, val: u32, ex: u8) -> u32 {
        let mut dpi = (val + 1) * 50;
        if (ex & 1) != 0 {
            dpi *= 2;
        }
        if (ex & 2) != 0 {
            dpi *= 2;
        }
        dpi
    }

    fn encode_dpi(&self, dpi: u32) -> (u32, u8) {
        let clamped = dpi.clamp(50, self.state.sensor.max_dpi());
        let snapped = ((clamped + 25) / 50) * 50;
        match self.state.sensor {
            SensorType::Paw3950 => {
                // PAW3950 supports 50..42000 directly with step=50, dpiEx=0
                ((snapped / 50).saturating_sub(1), 0)
            }
            SensorType::Paw3395 => {
                if snapped <= 26_000 {
                    ((snapped / 50).saturating_sub(1), 0)
                } else {
                    (((snapped / 2) / 50).saturating_sub(1), 1)
                }
            }
            SensorType::Paw3311 => ((snapped / 50).saturating_sub(1), 0),
        }
    }

    fn parse_flash_into_state(&mut self) {
        let f = &self.flash;
        // Report rate
        let rr_raw = f[eeprom::REPORT_RATE as usize];
        let rr = if rr_raw >= 16 {
            (rr_raw as u32 / 16) * 2000
        } else if rr_raw > 0 {
            1000 / rr_raw as u32
        } else {
            1000
        };
        self.state.report_rate_hz = rr.min(self.state.max_report_rate);

        self.state.max_dpi_stages = f[eeprom::MAX_DPI_STAGE as usize].clamp(1, 8);
        self.state.current_dpi_stage = f[eeprom::CURRENT_DPI as usize].min(7);
        self.state.lod = f[eeprom::LOD as usize];

        for i in 0..8 {
            let addr = eeprom::DPI_VALUE as usize + i * 4;
            let x_ex = f[addr + 2] & 0x03;
            let x_hi = (f[addr + 2] & 0x0C) >> 2;
            let x_val = f[addr] as u32 + ((x_hi as u32) << 8);

            let y_ex = (f[addr + 2] & 0x30) >> 4;
            let y_hi = (f[addr + 2] & 0xC0) >> 6;
            let y_val = f[addr + 1] as u32 + ((y_hi as u32) << 8);

            let caddr = eeprom::DPI_COLOR as usize + i * 4;
            self.state.dpis[i] = DpiStage {
                x: self.decode_dpi(x_val, x_ex),
                y: self.decode_dpi(y_val, y_ex),
                color: [f[caddr], f[caddr + 1], f[caddr + 2]],
            };
        }

        self.state.dpi_led_mode = f[eeprom::DPI_EFFECT_MODE as usize];
        self.state.dpi_led_enabled = f[eeprom::DPI_EFFECT_STATE as usize] == 1;
        self.state.debounce_ms = f[eeprom::DEBOUNCE_TIME as usize].min(30);
        self.state.motion_sync = f[eeprom::MOTION_SYNC as usize] == 1;
        self.state.sleep_time_raw = f[eeprom::SLEEP_TIME as usize];
        self.state.angle_snapping = f[eeprom::ANGLE_SNAPPING as usize] == 1;
        self.state.ripple_control = f[eeprom::RIPPLE_CONTROL as usize] == 1;
        self.state.performance_state = f[eeprom::PERFORMANCE_STATE as usize] == 1;
        self.state.performance_minutes = f[eeprom::PERFORMANCE_TIME as usize];
        self.state.sensor_mode = f[eeprom::SENSOR_MODE as usize];

        let fps_a = eeprom::SENSOR_FPS_20K as usize;
        if f[fps_a].wrapping_add(f[fps_a + 1]) == 85 {
            self.state.fps_20k = f[fps_a] == 1;
        }

        let ang_a = eeprom::ANGLE_TUNE as usize;
        let ang_s = eeprom::ANGLE_TUNE_STATE as usize;
        if f[ang_a].wrapping_add(f[ang_a + 1]) == 85 && f[ang_s].wrapping_add(f[ang_s + 1]) == 85 {
            self.state.angle_tune_supported =
                !(self.state.mid <= 16 || [25, 26, 27].contains(&self.state.mid));
            self.state.angle_tune_deg = f[ang_a] as i8;
            self.state.angle_tune_enabled = f[ang_s] == 1;
        } else {
            self.state.angle_tune_supported = false;
        }

        for i in 0..6 {
            let kaddr = eeprom::KEY_FUNCTION as usize + i * 4;
            let param = ((f[kaddr + 1] as u16) << 8) | (f[kaddr + 2] as u16);
            self.state.buttons[i] = MouseButtonFn::from_raw(f[kaddr], param);
        }
    }

    // === Public Setters ===

    pub fn set_report_rate(&mut self, hz: u32) -> Result<(), String> {
        let clamped = hz.min(self.state.max_report_rate).max(125);
        let raw = if clamped <= 1000 {
            (1000 / clamped) as u8
        } else {
            ((clamped / 2000) * 16) as u8
        };
        self.write_eeprom_u8(eeprom::REPORT_RATE, raw)
    }

    pub fn set_current_dpi_stage(&mut self, stage: u8) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::CURRENT_DPI, stage.min(self.state.max_dpi_stages.saturating_sub(1)))
    }

    pub fn set_max_dpi_stages(&mut self, count: u8) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::MAX_DPI_STAGE, count.clamp(1, 8))
    }

    pub fn set_dpi_xy(&mut self, index: usize, dpi_x: u32, dpi_y: u32) -> Result<(), String> {
        if index >= 8 {
            return Err("Invalid DPI stage".into());
        }
        let (x_val, x_ex) = self.encode_dpi(dpi_x);
        let (y_val, y_ex) = self.encode_dpi(dpi_y);
        let x_hi = ((x_val >> 8) & 0x03) as u8;
        let y_hi = ((y_val >> 8) & 0x03) as u8;
        let mut data = [0u8; 4];
        data[0] = (x_val & 0xFF) as u8;
        data[1] = (y_val & 0xFF) as u8;
        data[2] = (x_hi << 2) | (y_hi << 6) | (x_ex & 0x03) | ((y_ex & 0x03) << 4);
        data[3] = Self::calc_crc(&data);
        let addr = eeprom::DPI_VALUE + (index as u16) * 4;
        self.write_eeprom_slice(addr, &data)
    }

    pub fn set_dpi_color(&mut self, index: usize, rgb: [u8; 3]) -> Result<(), String> {
        if index >= 8 {
            return Err("Invalid DPI stage".into());
        }
        let mut data = [rgb[0], rgb[1], rgb[2], 0];
        data[3] = Self::calc_crc(&data);
        let addr = eeprom::DPI_COLOR + (index as u16) * 4;
        self.write_eeprom_slice(addr, &data)
    }

    pub fn set_lod(&mut self, lod: u8) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::LOD, lod)
    }

    pub fn set_debounce(&mut self, ms: u8) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::DEBOUNCE_TIME, ms.min(30))
    }

    pub fn set_motion_sync(&mut self, on: bool) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::MOTION_SYNC, on as u8)
    }

    pub fn set_angle_snapping(&mut self, on: bool) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::ANGLE_SNAPPING, on as u8)
    }

    pub fn set_ripple_control(&mut self, on: bool) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::RIPPLE_CONTROL, on as u8)
    }

    pub fn set_sleep_time(&mut self, raw: u8) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::SLEEP_TIME, raw)
    }

    pub fn set_sensor_mode(&mut self, mode: u8) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::SENSOR_MODE, mode.min(2))
    }

    pub fn set_performance_state(&mut self, on: bool) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::PERFORMANCE_STATE, on as u8)
    }

    pub fn set_performance_minutes(&mut self, mins: u8) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::PERFORMANCE_TIME, mins.clamp(1, 60))
    }

    pub fn set_fps_20k(&mut self, on: bool) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::SENSOR_FPS_20K, on as u8)
    }

    pub fn set_angle_tune(&mut self, enabled: bool, deg: i8) -> Result<(), String> {
        self.write_eeprom_u8(eeprom::ANGLE_TUNE_STATE, enabled as u8)?;
        self.write_eeprom_u8(eeprom::ANGLE_TUNE, deg as u8)
    }

    pub fn set_long_range_mode(&mut self, on: bool) -> Result<(), String> {
        let mut payload = [0u8; 10];
        payload[0] = on as u8;
        let resp = self.send_cmd(Command::SetLongRangeMode, &payload)?;
        if resp[1] != 0 {
            return Err(format!("Mouse rejected long-range mode (status {})", resp[1]));
        }
        self.state.long_range_mode = on;
        Ok(())
    }

    pub fn set_profile(&mut self, profile: u8) -> Result<(), String> {
        let resp = self.send_cmd(Command::SetCurrentConfig, &[profile])?;
        if resp[1] != 0 {
            return Err(format!("Mouse rejected profile switch (status {})", resp[1]));
        }
        self.state.profile = profile;
        self.read_flash_range(0, 256)?;
        self.parse_flash_into_state();
        for i in 0..6 {
            if matches!(self.state.buttons[i], MouseButtonFn::Macro(_)) {
                let _ = self.read_macro_slot(i);
            }
        }
        Ok(())
    }

    pub fn set_button(&mut self, index: usize, func: MouseButtonFn) -> Result<(), String> {
        if index >= 6 {
            return Err("Invalid button index".into());
        }
        let (t, p) = func.to_raw();
        let mut data = [t, (p >> 8) as u8, (p & 0xFF) as u8, 0];
        data[3] = Self::calc_crc(&data);
        let addr = eeprom::KEY_FUNCTION + (index as u16) * 4;
        self.write_eeprom_slice(addr, &data)
    }

    /// Bind a keyboard shortcut combo (list of (type=1 keyboard / 2 media, HID usage code)) to a button
    pub fn set_button_shortcut(&mut self, index: usize, keys: &[(u8, u16)]) -> Result<(), String> {
        if index >= 6 || keys.is_empty() || keys.len() > 4 {
            return Err("Invalid shortcut".into());
        }
        let mut buf = Vec::with_capacity(keys.len() * 6 + 2);
        buf.push((keys.len() * 2) as u8);
        for &(ktype, code) in keys {
            buf.push(ktype | 0x80); // press
            buf.push((code & 0xFF) as u8);
            buf.push((code >> 8) as u8);
        }
        for &(ktype, code) in keys.iter().rev() {
            buf.push(ktype | 0x40); // release
            buf.push((code & 0xFF) as u8);
            buf.push((code >> 8) as u8);
        }
        buf.push(0);
        let crc = Self::calc_crc(&buf);
        *buf.last_mut().unwrap() = crc;

        let addr = eeprom::SHORTCUT_KEY + (index as u16) * 32;
        self.write_eeprom_slice(addr, &buf)?;
        self.set_button(index, MouseButtonFn::Shortcut)
    }

    pub fn read_macro_slot(&mut self, index: usize) -> Result<(), String> {
        if index >= 6 {
            return Err("Invalid macro slot".into());
        }
        let base = eeprom::MACRO + (index as u16) * 384;
        self.read_flash_range(base, base + 32)?;
        let raw_name_len = self.flash[base as usize];
        let raw_ctx_len = self.flash[base as usize + 31];
        let repeat_count = match self.state.buttons[index] {
            MouseButtonFn::Macro(c) => c.max(1),
            _ => 1,
        };
        // Erased EEPROM is filled with 0xFF; treat as an empty slot rather than 70 garbage steps.
        if raw_name_len == 0xFF || raw_ctx_len == 0xFF {
            self.state.macros[index] = MouseMacro {
                name: String::new(),
                steps: Vec::new(),
                repeat_count,
            };
            return Ok(());
        }
        let name_len = (raw_name_len as usize).min(30);
        let ctx_len = (raw_ctx_len as usize).min(70);
        if ctx_len > 0 {
            let end = base + 32 + (ctx_len as u16) * 5 + 1;
            self.read_flash_range(base + 32, end)?;
        }
        let name = String::from_utf8_lossy(&self.flash[base as usize + 1..base as usize + 1 + name_len])
            .to_string();
        let mut steps = Vec::with_capacity(ctx_len);
        for i in 0..ctx_len {
            let off = base as usize + 32 + i * 5;
            let meta = self.flash[off];
            let status = meta >> 6;
            let is_up = status != 2;
            let key_type = meta & 0x0F;
            let code = (self.flash[off + 1] as u16) | ((self.flash[off + 2] as u16) << 8);
            let delay_ms = ((self.flash[off + 3] as u16) << 8) | (self.flash[off + 4] as u16);
            steps.push(MouseMacroStep {
                is_up,
                key_type,
                code,
                delay_ms,
            });
        }
        self.state.macros[index] = MouseMacro {
            name,
            steps,
            repeat_count,
        };
        Ok(())
    }

    pub fn write_macro_slot(&mut self, index: usize, mac: &MouseMacro) -> Result<(), String> {
        if index >= 6 {
            return Err("Invalid macro slot".into());
        }
        let name_bytes = mac.name.as_bytes();
        let name_len = name_bytes.len().min(30);
        let step_count = mac.steps.len().min(70);

        let mut buf = vec![0xFFu8; 33 + step_count * 5];
        buf[0] = name_len as u8;
        buf[1..1 + name_len].copy_from_slice(&name_bytes[..name_len]);
        buf[31] = step_count as u8;

        let mut tmp = Vec::with_capacity(step_count * 5 + 1);
        for s in mac.steps.iter().take(step_count) {
            let status: u8 = if s.is_up { 1 } else { 2 };
            tmp.push((status << 6) | (s.key_type & 0x0F));
            tmp.push((s.code & 0xFF) as u8);
            tmp.push((s.code >> 8) as u8);
            tmp.push((s.delay_ms >> 8) as u8);
            tmp.push((s.delay_ms & 0xFF) as u8);
        }
        tmp.push(0);
        let crc = Self::calc_crc(&tmp).wrapping_sub(step_count as u8);
        *tmp.last_mut().unwrap() = crc;

        buf[32..32 + tmp.len()].copy_from_slice(&tmp);

        let addr = eeprom::MACRO + (index as u16) * 384;
        self.write_eeprom_slice(addr, &buf)?;
        self.state.macros[index] = mac.clone();
        self.set_button(index, MouseButtonFn::Macro(mac.repeat_count.max(1)))
    }

    pub fn factory_reset(&mut self) -> Result<(), String> {
        let resp = self.send_cmd(Command::ClearSetting, &[])?;
        if resp[1] != 0 {
            return Err(format!("Mouse rejected factory reset (status {})", resp[1]));
        }
        std::thread::sleep(std::time::Duration::from_millis(450));
        self.refresh_all()
    }
}
