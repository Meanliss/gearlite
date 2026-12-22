//! Shared state and domain types across all VGN / VXE / ATK mouse protocols.

use super::catalog::{feat, MouseProtocol, SensorType};
use super::vgn::Look;

/// Bits returned by `poll_status()` indicating what the mouse changed on its own.
pub mod status {
    pub const DPI: u8 = 0x01;
    pub const REPORT_RATE: u8 = 0x02;
    pub const PROFILE: u8 = 0x04;
    pub const DPI_LIGHT: u8 = 0x08;
    pub const LIGHT: u8 = 0x20;
    pub const BATTERY: u8 = 0x40;
}

#[derive(Clone, Debug)]
pub struct DpiStage {
    pub x: u32,
    pub y: u32,
    pub color: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacroRepeatMode {
    /// Run `n` times per press (1..=99).
    Count(u8),
    /// Repeat while button is held, stop immediately on release.
    StopOnRelease,
    /// Toggle repeating until this same button is pressed again.
    ToggleOnPress,
    /// Repeat until any key/button is pressed.
    UntilAnyKey,
}

impl Default for MacroRepeatMode {
    fn default() -> Self {
        Self::Count(1)
    }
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
    /// Hold this DPI while the button is down.
    DpiLock(u16),
    WheelUp,
    WheelDown,
    ScrollLeft,
    ScrollRight,
    Firepower { interval_ms: u8, count: u8 },
    ReportRateSwitch,
    ProfileSwitch,
    TurnAround,
    Shortcut,
    Macro(u8, MacroRepeatMode),
    Custom(u8, u16),
}

impl MouseButtonFn {
    /// Parse a Compx 3-byte button record `(key_class, val1, val2)`.
    pub fn from_compx_raw(fn_type: u8, param: u16) -> Self {
        let v1 = (param >> 8) as u8;
        let v2 = (param & 0xFF) as u8;
        match (fn_type, v1) {
            (0, _) => Self::Disable,
            (1, 0) => Self::Disable,
            (1, 1) => Self::LeftClick,
            (1, 2) => Self::RightClick,
            (1, 4) => Self::MiddleClick,
            (1, 8) => Self::Back,
            (1, 16) => Self::Forward,
            (2, 1) => Self::DpiCycle,
            (2, 2) => Self::DpiPlus,
            (2, 3) => Self::DpiMinus,
            (3, 1) => Self::ScrollLeft,
            (3, 2) => Self::ScrollRight,
            (4, _) => Self::Firepower { interval_ms: v1, count: v2 },
            (5, _) => Self::Shortcut,
            (6, _) => {
                let mode = match v2 {
                    254 => MacroRepeatMode::StopOnRelease,
                    253 => MacroRepeatMode::ToggleOnPress,
                    255 => MacroRepeatMode::UntilAnyKey,
                    n => MacroRepeatMode::Count(n.max(1)),
                };
                Self::Macro(v1, mode)
            }
            (7, _) => Self::ReportRateSwitch,
            (9, _) => Self::ProfileSwitch,
            (10, _) => Self::DpiLock(param),
            (11, 1) => Self::WheelUp,
            (11, 2) => Self::WheelDown,
            (12, _) => Self::TurnAround,
            (t, _) => Self::Custom(t, param),
        }
    }

    /// Encode to Compx 3-byte button record `(key_class, (val1 << 8) | val2)`.
    pub fn to_compx_raw(self) -> (u8, u16) {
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
            Self::ScrollLeft => (3, 0x0100),
            Self::ScrollRight => (3, 0x0200),
            Self::Firepower { interval_ms, count } => (4, ((interval_ms as u16) << 8) | count as u16),
            Self::Shortcut => (5, 0x0000),
            Self::Macro(slot, mode) => {
                let v2 = match mode {
                    MacroRepeatMode::StopOnRelease => 254u8,
                    MacroRepeatMode::ToggleOnPress => 253u8,
                    MacroRepeatMode::UntilAnyKey => 255u8,
                    MacroRepeatMode::Count(n) => n.clamp(1, 99),
                };
                (6, ((slot as u16) << 8) | v2 as u16)
            }
            Self::ReportRateSwitch => (7, 0x0000),
            Self::ProfileSwitch => (9, 0x0000),
            Self::DpiLock(dpi) => (10, dpi),
            Self::WheelUp => (11, 0x0100),
            Self::WheelDown => (11, 0x0200),
            Self::TurnAround => (12, 0x0000),
            Self::Custom(t, p) => (t, p),
        }
    }
}

#[derive(Clone, Debug)]
pub struct MouseMacroStep {
    /// false = Key Down, true = Key Up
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
    pub repeat_mode: MacroRepeatMode,
}

#[derive(Clone, Copy, Debug)]
pub struct DpiLedConfig {
    pub supported: bool,
    pub enabled: bool,
    /// 0 = Off, 1 = Steady, 2 = Breathing
    pub mode: u8,
    /// 0 = Low, 1 = Medium, 2 = High
    pub brightness: u8,
    /// 0 = Slow, 1 = Medium, 2 = Fast
    pub speed: u8,
}

impl Default for DpiLedConfig {
    fn default() -> Self {
        Self { supported: true, enabled: true, mode: 1, brightness: 2, speed: 1 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DongleLedConfig {
    pub supported: bool,
    /// Single-LED 4K/8K dongle (modes: 0=Off, 1=Connection/PollingRate, 2=Battery, 3=LowBattery).
    pub single_rgb: bool,
    pub mode: u8,
    pub color: [u8; 3],
    /// 0 = Low, 1 = Medium, 2 = High
    pub brightness: u8,
    /// 0 = Slow, 1 = Medium, 2 = Fast
    pub speed: u8,
    /// Sleep time index (0 = 1 min, 1 = 5 min, 2 = 10 min)
    pub sleep_idx: u8,
}

impl Default for DongleLedConfig {
    fn default() -> Self {
        Self {
            supported: false,
            single_rgb: true,
            mode: 1,
            color: [0, 180, 255],
            brightness: 2,
            speed: 1,
            sleep_idx: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DecorationLedConfig {
    pub supported: bool,
    pub mode: u8,
    pub color: [u8; 3],
    pub brightness: u8,
    pub speed: u8,
}

impl Default for DecorationLedConfig {
    fn default() -> Self {
        Self { supported: false, mode: 0, color: [0, 180, 255], brightness: 2, speed: 1 }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FastTriggerConfig {
    pub supported: bool,
    pub left_enabled: bool,
    pub right_enabled: bool,
    pub left_ms: u8,
    pub right_ms: u8,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BhopConfig {
    pub supported: bool,
    pub enabled: bool,
    pub time_ms: u16,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SensorCenterPointConfig {
    pub supported: bool,
    /// V2 supports both X and Y (`-100..=100`); V1 supports Y only (`-100..=100`).
    pub is_v2: bool,
    pub enabled: bool,
    pub x: i8,
    pub y: i8,
}

#[derive(Clone, Copy, Debug)]
pub struct DynamicSensitivityConfig {
    pub supported: bool,
    pub enabled: bool,
    /// 0 = Classic, 1 = Natural, 2 = Jump, 3 = Custom
    pub mode: u8,
    pub window_ms: u16,
    /// 5 control points `(speed_ips, multiplier_ratio)`
    pub points: [(u16, f32); 5],
}

impl Default for DynamicSensitivityConfig {
    fn default() -> Self {
        Self {
            supported: false,
            enabled: false,
            mode: 0,
            window_ms: 20,
            points: [(0, 1.0), (65, 1.0), (130, 1.0), (195, 1.0), (250, 1.0)],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TurnAroundConfig {
    pub supported: bool,
    pub enabled: bool,
    /// 0 = Left, 1 = Right
    pub direction: u8,
    pub count: u16,
    pub duration_ms: u16,
}

impl Default for TurnAroundConfig {
    fn default() -> Self {
        Self { supported: false, enabled: true, direction: 1, count: 1000, duration_ms: 200 }
    }
}

#[derive(Clone, Debug)]
pub struct MouseState {
    pub connected: bool,
    pub online: bool,
    pub protocol: MouseProtocol,
    pub is_dongle: bool,
    /// USB name of the receiver when connected through one (e.g. "ATK 8K Nano Dongle").
    pub receiver_name: String,
    pub product_name: String,
    /// Body colour and picture of this exact model, when known.
    pub look: Look,
    pub vid: u16,
    pub pid: u16,
    pub cid: u8,
    pub mid: u8,
    pub conn_type: u8,
    pub is_wired: bool,
    pub max_report_rate: u32,
    pub sensor: SensorType,
    pub features: u32,
    pub fw_device: String,
    pub fw_dongle: String,

    /// Percentage to show (VHUB-smoothed on Compx with voltage; direct calibrated % on other protocols).
    pub battery_level: u8,
    /// Percentage as reported directly by the mouse firmware.
    pub battery_raw_level: u8,
    /// Percentage derived from cell voltage alone (when `battery_has_voltage` is true).
    pub battery_voltage_level: u8,
    pub battery_charging: bool,
    pub battery_voltage_mv: u16,
    pub battery_has_voltage: bool,
    /// Estimated remaining charge time in minutes (reported by BitMouse NearLink).
    pub charge_remaining_min: Option<i32>,

    /// 2.4 GHz radio address reported by `DeviceOnLine`; identifies the mouse.
    pub radio_addr: [u8; 3],
    pub profile: u8,
    pub support_profiles: bool,

    // Core settings
    pub report_rate_hz: u32,
    pub max_dpi_stages: u8,
    /// How many DPI levels this model can store.
    pub dpi_stage_limit: u8,
    pub current_dpi_stage: u8,
    pub dpis: [DpiStage; 8],
    pub lod: u8,
    pub debounce_ms: u8,
    pub min_debounce_ms: u8,
    pub motion_sync: bool,
    pub angle_snapping: bool,
    pub ripple_control: bool,
    /// Sleep timer in seconds (e.g. 10, 30, 60, 120, 300, 600, 900).
    pub sleep_time_secs: u16,
    /// Legacy raw value (`sleep_time_secs / 10`) kept for Compx compatibility.
    pub sleep_time_raw: u8,
    pub performance_state: bool,
    pub performance_minutes: u8,
    /// 0 = Power saving / Base, 1 = High performance / Athletics, 2 = Maximum / Corded (20K), 3 = Maximum (13K)
    pub sensor_mode: u8,
    pub fps_20k_supported: bool,
    pub fps_20k: bool,
    pub fps_13k_supported: bool,
    pub angle_tune_supported: bool,
    pub angle_tune_enabled: bool,
    pub angle_tune_deg: i8,
    pub long_range_supported: bool,
    pub long_range_mode: bool,

    // Lighting
    pub dpi_led: DpiLedConfig,
    pub dongle_led: DongleLedConfig,
    pub decoration_led: DecorationLedConfig,

    // Deep ATK features
    pub dpi_toggle_supported: bool,
    pub dpi_toggle_enabled: bool,
    pub fast_trigger: FastTriggerConfig,
    pub bhop: BhopConfig,
    pub rolling_delay_supported: bool,
    pub rolling_delay: u8,
    /// Lowest and highest scroll debounce this model accepts.
    pub rolling_delay_range: (u8, u8),
    pub scroll_reverse_supported: bool,
    pub scroll_reverse: bool,
    pub center_point: SensorCenterPointConfig,
    pub dynamic_sens: DynamicSensitivityConfig,
    pub turn_around: TurnAroundConfig,

    // 6 buttons: Left, Right, Middle, Forward, Back, DPI
    pub buttons: [MouseButtonFn; 6],
    pub macros: [MouseMacro; 6],
    /// Keys each button sends when it is a shortcut, as (type, code); empty when unknown.
    pub shortcuts: [Vec<(u8, u16)>; 6],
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
            repeat_mode: MacroRepeatMode::Count(1),
        };
        Self {
            connected: false,
            online: false,
            protocol: MouseProtocol::Compx,
            is_dongle: false,
            receiver_name: String::new(),
            product_name: "No Mouse Detected".into(),
            look: Look::default(),
            vid: 0,
            pid: 0,
            cid: 0,
            mid: 0,
            conn_type: 0,
            is_wired: false,
            max_report_rate: 8000,
            sensor: SensorType::Paw3950,
            features: feat::DEFAULT_ON,
            fw_device: "--".into(),
            fw_dongle: "--".into(),
            battery_level: 0,
            battery_raw_level: 0,
            battery_voltage_level: 0,
            battery_charging: false,
            battery_voltage_mv: 0,
            battery_has_voltage: false,
            charge_remaining_min: None,
            radio_addr: [0; 3],
            profile: 0,
            support_profiles: false,
            report_rate_hz: 1000,
            max_dpi_stages: 4,
            dpi_stage_limit: 8,
            current_dpi_stage: 1,
            dpis: default_dpis,
            lod: 1,
            debounce_ms: 4,
            min_debounce_ms: 0,
            motion_sync: false,
            angle_snapping: false,
            ripple_control: false,
            sleep_time_secs: 60,
            sleep_time_raw: 6,
            performance_state: false,
            performance_minutes: 6,
            sensor_mode: 1,
            fps_20k_supported: false,
            fps_20k: false,
            fps_13k_supported: false,
            angle_tune_supported: false,
            angle_tune_enabled: false,
            angle_tune_deg: 0,
            long_range_supported: false,
            long_range_mode: false,
            dpi_led: DpiLedConfig::default(),
            dongle_led: DongleLedConfig::default(),
            decoration_led: DecorationLedConfig::default(),
            dpi_toggle_supported: false,
            dpi_toggle_enabled: true,
            fast_trigger: FastTriggerConfig::default(),
            bhop: BhopConfig::default(),
            rolling_delay_supported: false,
            rolling_delay: 0,
            rolling_delay_range: (0, 20),
            scroll_reverse_supported: false,
            scroll_reverse: false,
            center_point: SensorCenterPointConfig::default(),
            dynamic_sens: DynamicSensitivityConfig::default(),
            turn_around: TurnAroundConfig::default(),
            buttons: [
                MouseButtonFn::LeftClick,
                MouseButtonFn::RightClick,
                MouseButtonFn::MiddleClick,
                MouseButtonFn::Forward,
                MouseButtonFn::Back,
                MouseButtonFn::DpiCycle,
            ],
            macros: std::array::from_fn(|_| empty_macro.clone()),
            shortcuts: Default::default(),
        }
    }
}

impl MouseState {
    pub fn has_feat(&self, bit: u32) -> bool {
        (self.features & bit) != 0
    }

    /// Whether this mouse has a button code for `func`. Asking it for anything else would
    /// either be ignored or bind something different from what the UI says.
    pub fn supports_button(&self, func: MouseButtonFn) -> bool {
        use MouseButtonFn::*;
        use MouseProtocol::*;
        match (func, self.protocol) {
            (DpiLock(_), Compx) => self.has_feat(feat::DPI_LOCK),
            (DpiLock(_), p) => p == Holtek,
            (ReportRateSwitch, p) => !matches!(p, BitMouse | Waizowl),
            (Firepower { .. } | ScrollLeft | ScrollRight, p) => p != Waizowl,
            // Need more than a button code, which only these two can store (see `set_button_shortcut`).
            (Shortcut | Macro(..) | TurnAround | Custom(..), p) => !matches!(p, Holtek | Waizowl | HeChi),
            _ => true,
        }
    }
}
