//! ATK / VXE / VGN mouse device catalog, protocol identification, and sensor codecs.
//!
//! Extracted from ATK HUB V3 (3.2.36) so GearLite identifies all 300+ ATK / VXE / VGN mice
//! and wireless receivers (Compx, BitMouse NearLink, Holtek, HeChi, Waizowl) with zero
//! external files or runtime allocations.

use super::vgn;
use crate::win_hid::HidDeviceInfo;

pub const VID_COMPX: u16 = 0x3554;
pub const VID_ATK: u16 = 0x373B;
pub const VID_VGN_NEW: u16 = 0x391D;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseProtocol {
    /// Compx / JmServe 16-byte HID protocol (UsagePage 0xFF02 & 0xFF04, Report ID 0x08).
    /// Covers VGN Dragonfly, VXE R1 / MAD R, ATK F1 / X1 / Z1 / U2 / A9 / Y9 / Duckbill Ultra...
    Compx,
    /// BitMouse / NearLink 63-byte HID protocol (VID 0x373B, UsagePage 0xFF05, Report ID 0x08).
    /// Covers ATK NearLink (NK) mice & latest flagships (ATK ZERO, A9 Ultimate 3.0, F1 V3+, X1 2.0+...).
    BitMouse,
    /// Holtek 64-byte Feature Report protocol (VID 0x373B, UsagePage 0xFF10).
    /// Covers ATK X1 (PAW3395), ATK U2 Pro, ATK A9 Pro.
    Holtek,
    /// HeChi 63-byte HID protocol (VID 0x373B, UsagePage 0xFFA0, Report ID 0x0B).
    /// Covers ATK A9 PRO MAX (HeChi variant).
    HeChi,
    /// Waizowl 63-byte Feature Report protocol (VID 0x373B, PID 0x1282/0x1283, UsagePage 0xFF02).
    /// Covers ATK Duckbill ELITE.
    Waizowl,
}

impl MouseProtocol {
    pub fn name(self) -> &'static str {
        match self {
            Self::Compx => "Compx / VHUB",
            Self::BitMouse => "BitMouse (NearLink)",
            Self::Holtek => "Holtek",
            Self::HeChi => "HeChi",
            Self::Waizowl => "Waizowl",
        }
    }
}

/// Bitmask constants describing hardware capabilities of a mouse or receiver.
#[allow(dead_code)]
pub mod feat {
    pub const ATHLETICS_MAX: u32 = 1 << 0;
    pub const XY_DPI: u32 = 1 << 1;
    pub const DPI_RGB: u32 = 1 << 2;
    pub const SENSOR_ANGLE: u32 = 1 << 3;
    pub const SENSOR_CENTER_POINT: u32 = 1 << 4;
    pub const DYNAMIC_SENSITIVITY: u32 = 1 << 5;
    pub const MOUSE_BHOP: u32 = 1 << 6;
    pub const FAR_DISTANCE: u32 = 1 << 7;
    pub const BOTTOM_BUTTON: u32 = 1 << 8;
    pub const KEY_DEBOUNCE: u32 = 1 << 9;
    pub const DECORATION_LIGHT: u32 = 1 << 10;
    pub const FAST_TRIGGER: u32 = 1 << 11;
    pub const DPI_TOGGLE: u32 = 1 << 12;
    pub const SCROLL_REVERSE: u32 = 1 << 13;
    pub const SENSOR_CENTER_POINT_V2: u32 = 1 << 14;
    pub const TURN_AROUND: u32 = 1 << 15;
    pub const FPS_13K: u32 = 1 << 16;
    pub const SINGLE_RGB_DONGLE: u32 = 1 << 17;
    pub const NO_DONGLE_RGB: u32 = 1 << 18;
    pub const NO_ZERO_DEBOUNCE: u32 = 1 << 19;
    pub const HALL_SWITCH_1: u32 = 1 << 20;
    pub const HALL_SWITCH_2: u32 = 1 << 21;
    /// VGN: a button can hold a fixed DPI while pressed (key class 10, value = DPI).
    pub const DPI_LOCK: u32 = 1 << 22;
    /// VGN: scroll wheel debounce at EEPROM 227, 10..=100.
    pub const WHEEL_DEBOUNCE: u32 = 1 << 23;

    pub const DEFAULT_ON: u32 = ATHLETICS_MAX
        | XY_DPI
        | DPI_RGB
        | SENSOR_ANGLE
        | SENSOR_CENTER_POINT
        | DYNAMIC_SENSITIVITY
        | MOUSE_BHOP
        | FAR_DISTANCE
        | BOTTOM_BUTTON
        | KEY_DEBOUNCE;
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SensorType {
    Paw3955Master,
    Paw3950Ultra,
    Paw3950Dm,
    Paw3950,
    Paw3395Ultra,
    Paw3395,
    Paw3395Se,
    Paw3315,
    Paw3311,
    Core26k,
    Paw3320,
    /// VGN mice VHUB calls "3950": 50..=42000 in steps of 50, never doubled.
    VgnPaw3950,
    /// VGN mice VHUB caps at 36000: steps of 50 up to 26000, then 100 (doubled).
    Vgn36k,
    /// VGN "GT" / "Turbo+" mice: 1 DPI steps up to 50000 in the extended EEPROM block.
    VgnPaw3955,
}

impl SensorType {
    pub fn name(self) -> &'static str {
        match self {
            Self::Paw3955Master => "PAW3955 Master",
            Self::Paw3950Ultra => "PAW3950 Ultra",
            Self::Paw3950Dm => "PAW3950 DM",
            Self::Paw3950 => "PAW3950",
            Self::Paw3395Ultra => "PAW3395 Ultra",
            Self::Paw3395 => "PAW3395",
            Self::Paw3395Se => "PAW3395 SE",
            Self::Paw3315 => "PAW3315",
            Self::Paw3311 => "PAW3311",
            Self::Core26k => "CORE 26K",
            Self::Paw3320 => "PAW3320",
            Self::VgnPaw3950 => "PAW3950 (VGN 42K)",
            Self::Vgn36k => "VGN 36K",
            Self::VgnPaw3955 => "PAW3955 (VGN 50K)",
        }
    }

    pub fn max_dpi(self) -> u32 {
        match self {
            Self::Paw3955Master => 45_000,
            Self::Paw3950Ultra => 42_000,
            Self::Paw3950Dm | Self::Paw3950 => 36_000,
            Self::Paw3395Ultra | Self::Paw3395 | Self::Core26k => 26_000,
            Self::Paw3395Se | Self::Paw3315 => 18_000,
            Self::Paw3311 => 12_000,
            Self::Paw3320 => 10_000,
            Self::VgnPaw3950 => 42_000,
            Self::Vgn36k => 36_000,
            Self::VgnPaw3955 => 50_000,
        }
    }

    /// DPI levels live in the 6-byte extended EEPROM block instead of the classic 4-byte one.
    pub fn uses_extended_dpi(self) -> bool {
        matches!(self, Self::Paw3955Master | Self::VgnPaw3955)
    }

    /// Whether the lift-off distance can be changed at all.
    pub fn has_lod(self) -> bool {
        !matches!(self, Self::Paw3311)
    }

    /// Snap a user DPI value to the hardware step supported by this sensor.
    pub fn snap_dpi(self, dpi: u32) -> u32 {
        let clamped = dpi.clamp(50, self.max_dpi());
        match self {
            Self::Paw3955Master => {
                if clamped >= 40_000 { (clamped / 2) * 2 } else { clamped }
            }
            Self::Paw3950Ultra => {
                if clamped <= 10_000 {
                    ((clamped + 5) / 10) * 10
                } else if clamped <= 30_000 {
                    ((clamped + 25) / 50) * 50
                } else {
                    ((clamped + 50) / 100) * 100
                }
            }
            Self::Paw3950 | Self::Paw3950Dm | Self::Paw3395Ultra | Self::Paw3395 => {
                if clamped <= 30_000 {
                    ((clamped + 25) / 50) * 50
                } else {
                    ((clamped + 50) / 100) * 100
                }
            }
            Self::Paw3315 | Self::Paw3395Se | Self::Paw3311 => {
                let s = ((clamped + 25) / 50) * 50;
                if s > 10_000 { ((s + 50) / 100) * 100 } else { s }
            }
            Self::Core26k => ((clamped + 25) / 50) * 50,
            Self::Paw3320 => ((clamped + 100) / 200) * 200,
            Self::VgnPaw3950 => ((clamped + 25) / 50) * 50,
            Self::Vgn36k => {
                let s = ((clamped + 25) / 50) * 50;
                if s > 26_000 { ((s + 50) / 100) * 100 } else { s }
            }
            // 42001 does not exist: doubling starts right above 42000.
            Self::VgnPaw3955 => if clamped > 42_000 { clamped & !1 } else { clamped },
        }
    }

    pub fn dpi_ui_step(self) -> f64 {
        match self {
            Self::Paw3955Master | Self::VgnPaw3955 => 10.0,
            Self::Paw3950Ultra => 10.0,
            Self::Paw3320 => 200.0,
            _ => 50.0,
        }
    }

    /// True if this sensor uses ATK's 11-level Ultimate LOD (0.7–1.7 mm in 0.1 mm steps, raw 1..=11).
    pub fn is_ultimate_lod(self) -> bool {
        matches!(self, Self::Paw3950Ultra | Self::Paw3955Master | Self::VgnPaw3955)
    }

    /// Discrete LOD options for standard (non-Ultimate) sensors.
    pub fn lod_options(self) -> &'static [(u8, &'static str)] {
        match self {
            Self::Paw3950 | Self::Paw3950Dm | Self::VgnPaw3950 => {
                &[(3, "0.7 mm"), (1, "1.0 mm"), (2, "2.0 mm")]
            }
            Self::Paw3950Ultra | Self::Paw3955Master | Self::VgnPaw3955 => &[
                (1, "0.7 mm"), (2, "0.8 mm"), (3, "0.9 mm"), (4, "1.0 mm"),
                (5, "1.1 mm"), (6, "1.2 mm"), (7, "1.3 mm"), (8, "1.4 mm"),
                (9, "1.5 mm"), (10, "1.6 mm"), (11, "1.7 mm"),
            ],
            _ => &[(1, "1.0 mm"), (2, "2.0 mm")],
        }
    }

    /// Supports independent X/Y DPI on classic sensors.
    pub fn supports_xy_dpi(self) -> bool {
        matches!(
            self,
            Self::Paw3395
                | Self::Paw3395Ultra
                | Self::Paw3950
                | Self::Paw3950Dm
                | Self::Paw3950Ultra
                | Self::Paw3955Master
                | Self::VgnPaw3950
                | Self::Vgn36k
                | Self::VgnPaw3955
        )
    }

    /// Decode Compx/HeChi classic 3-byte EEPROM DPI triplet `(x_lo, y_lo, dpi_ex)` to logical `(x, y)`.
    pub fn decode_compx_dpi(self, x_lo: u8, y_lo: u8, ex: u8) -> (u32, u32) {
        let x_hi = ((ex & 0x0C) >> 2) as u32;
        let y_hi = ((ex & 0xC0) >> 6) as u32;
        let x_raw = (x_lo as u32) | (x_hi << 8);
        let y_raw = (y_lo as u32) | (y_hi << 8);
        match self {
            Self::Paw3950Ultra => {
                let mut x = if (ex & 0x02) != 0 { x_raw * 50 + 10_050 } else { (x_raw + 1) * 10 };
                let mut y = if (ex & 0x20) != 0 { y_raw * 50 + 10_050 } else { (y_raw + 1) * 10 };
                if (ex & 0x01) != 0 { x *= 2; }
                if (ex & 0x10) != 0 { y *= 2; }
                (x, y)
            }
            Self::Paw3950
            | Self::Paw3950Dm
            | Self::Paw3395Ultra
            | Self::Paw3395
            | Self::VgnPaw3950
            | Self::Vgn36k => {
                let mut x = (x_raw + 1) * 50;
                let mut y = (y_raw + 1) * 50;
                if (ex & 0x01) != 0 { x *= 2; }
                if (ex & 0x10) != 0 { y *= 2; }
                (x, y)
            }
            Self::Core26k => {
                let x_step = if (ex & 0x02) != 0 { 100 } else { 50 };
                let y_step = if (ex & 0x20) != 0 { 100 } else { 50 };
                let x = (x_raw + 1) * x_step * if (ex & 0x01) != 0 { 2 } else { 1 };
                let y = (y_raw + 1) * y_step * if (ex & 0x10) != 0 { 2 } else { 1 };
                (x, y)
            }
            Self::Paw3315 => (
                decode_lut_dpi(&LUT_PAW3315, x_lo, (ex & 0x02) != 0, 16_000),
                decode_lut_dpi(&LUT_PAW3315, y_lo, (ex & 0x20) != 0, 16_000),
            ),
            Self::Paw3395Se | Self::Paw3311 => (
                decode_lut_dpi(&LUT_PAW3395SE, x_lo, (ex & 0x02) != 0, 18_000),
                decode_lut_dpi(&LUT_PAW3395SE, y_lo, (ex & 0x20) != 0, 18_000),
            ),
            Self::Paw3320 => (
                ((39 * x_lo as u32 + 100) / 200) * 200,
                ((38 * y_lo as u32 + 100) / 200) * 200,
            ),
            Self::Paw3955Master | Self::VgnPaw3955 => (x_raw, y_raw),
        }
    }

    /// Encode logical `(dpi_x, dpi_y)` to Compx/HeChi classic 3-byte EEPROM triplet `(x_lo, y_lo, dpi_ex)`.
    pub fn encode_compx_dpi(self, dpi_x: u32, dpi_y: u32) -> (u8, u8, u8) {
        let x = self.snap_dpi(dpi_x);
        let y = self.snap_dpi(dpi_y);
        match self {
            Self::Paw3950Ultra => {
                let enc_one = |v: u32| -> (u32, u8) {
                    if v <= 10_000 {
                        ((v / 10).saturating_sub(1), 0)
                    } else if v <= 30_000 {
                        ((v.saturating_sub(10_050)) / 50, 0x02)
                    } else {
                        (((v / 2).saturating_sub(10_050)) / 50, 0x03)
                    }
                };
                let (xv, xf) = enc_one(x);
                let (yv, yf) = enc_one(y);
                let ex = (((yv >> 8) & 0x03) as u8) << 6
                    | (((xv >> 8) & 0x03) as u8) << 2
                    | xf
                    | (yf << 4);
                ((xv & 0xFF) as u8, (yv & 0xFF) as u8, ex)
            }
            Self::Paw3950
            | Self::Paw3950Dm
            | Self::Paw3395Ultra
            | Self::Paw3395
            | Self::VgnPaw3950
            | Self::Vgn36k => {
                // Highest DPI stored in steps of 50; above it the value is halved and flagged.
                let single_max = match self {
                    Self::VgnPaw3950 => 42_000,
                    Self::Vgn36k => 26_000,
                    _ => 30_000,
                };
                let enc_one = |v: u32| -> (u32, u8) {
                    if v <= single_max {
                        ((v / 50).saturating_sub(1), 0)
                    } else {
                        ((v / 100).saturating_sub(1), 1)
                    }
                };
                let (xv, xf) = enc_one(x);
                let (yv, yf) = enc_one(y);
                let ex = (((yv >> 8) & 0x03) as u8) << 6
                    | (((xv >> 8) & 0x03) as u8) << 2
                    | xf
                    | (yf << 4);
                ((xv & 0xFF) as u8, (yv & 0xFF) as u8, ex)
            }
            Self::Core26k => {
                let xv = (x / 50).saturating_sub(1);
                let yv = (y / 50).saturating_sub(1);
                let ex = (((yv >> 8) & 0x03) as u8) << 6 | (((xv >> 8) & 0x03) as u8) << 2;
                ((xv & 0xFF) as u8, (yv & 0xFF) as u8, ex)
            }
            Self::Paw3315 => {
                let (xh, xd) = encode_lut_dpi(&LUT_PAW3315, x);
                let (yh, yd) = encode_lut_dpi(&LUT_PAW3315, y);
                let ex = (if xd { 0x02 } else { 0 }) | (if yd { 0x20 } else { 0 });
                (xh, yh, ex)
            }
            Self::Paw3395Se | Self::Paw3311 => {
                let (xh, xd) = encode_lut_dpi(&LUT_PAW3395SE, x);
                let (yh, yd) = encode_lut_dpi(&LUT_PAW3395SE, y);
                let ex = (if xd { 0x02 } else { 0 }) | (if yd { 0x20 } else { 0 });
                (xh, yh, ex)
            }
            Self::Paw3320 => (((x + 19) / 39) as u8, ((y + 19) / 38) as u8, 0),
            Self::Paw3955Master | Self::VgnPaw3955 => ((x & 0xFF) as u8, (y & 0xFF) as u8, 0),
        }
    }
}

fn decode_lut_dpi(lut: &[u8; 200], hex: u8, doubled: bool, fallback: u32) -> u32 {
    if let Some(pos) = lut.iter().position(|&h| h == hex) {
        let base = ((pos as u32) + 1) * 50;
        if doubled { base * 2 } else { base }
    } else {
        fallback
    }
}

fn encode_lut_dpi(lut: &[u8; 200], dpi: u32) -> (u8, bool) {
    if dpi > 10_000 {
        let half = (dpi / 2).clamp(5_050, 9_000);
        let idx = ((half + 25) / 50).saturating_sub(1).min(199) as usize;
        (lut[idx], true)
    } else {
        let idx = ((dpi + 25) / 50).saturating_sub(1).min(199) as usize;
        (lut[idx], false)
    }
}

/// Hardware DPI register LUT for PAW3315 (index `i` -> `(i + 1) * 50` DPI).
const LUT_PAW3315: [u8; 200] = [
      1,   2,   3,   4,   5,   6,   8,   9,  10,  11,  12,  14,  15,  16,  17,  19,  20,  21,  22,  23,
     25,  26,  27,  28,  29,  30,  32,  33,  34,  35,  36,  38,  39,  40,  41,  42,  44,  45,  46,  47,
     48,  50,  51,  52,  53,  54,  55,  57,  58,  59,  60,  61,  63,  64,  65,  66,  67,  69,  70,  71,
     72,  73,  75,  76,  77,  78,  79,  80,  82,  83,  84,  85,  86,  88,  89,  90,  91,  92,  94,  95,
     96,  97,  98, 100, 101, 102, 103, 104, 105, 107, 108, 109, 110, 111, 113, 114, 115, 116, 117, 119,
    120, 121, 122, 123, 125, 126, 127, 128, 129, 131, 132, 133, 134, 135, 136, 138, 139, 140, 141, 142,
    144, 145, 146, 147, 148, 150, 151, 152, 153, 154, 156, 157, 158, 159, 160, 161, 163, 164, 165, 166,
    167, 169, 170, 171, 172, 173, 175, 176, 177, 178, 179, 181, 182, 183, 184, 185, 186, 188, 189, 190,
    191, 192, 194, 195, 196, 197, 198, 200, 201, 202, 203, 204, 206, 207, 208, 209, 210, 211, 213, 214,
    215, 216, 217, 219, 220, 221, 222, 223, 225, 226, 227, 228, 229, 231, 232, 233, 234, 235, 237, 238,
];

/// Hardware DPI register LUT for PAW3395 SE / PAW3311 (index `i` -> `(i + 1) * 50` DPI).
const LUT_PAW3395SE: [u8; 200] = [
      1,   2,   3,   4,   5,   6,   8,   9,  10,  11,  12,  14,  15,  16,  17,  18,  19,  21,  22,  23,
     24,  25,  27,  28,  29,  30,  31,  32,  34,  35,  36,  37,  38,  39,  41,  42,  43,  44,  45,  47,
     48,  49,  50,  51,  52,  54,  55,  56,  57,  58,  59,  61,  62,  63,  64,  65,  67,  68,  69,  70,
     71,  72,  74,  75,  76,  77,  78,  79,  81,  82,  83,  84,  85,  87,  88,  89,  90,  91,  92,  94,
     95,  96,  97,  98,  99, 101, 102, 103, 104, 105, 107, 108, 109, 110, 111, 112, 114, 115, 116, 117,
    118, 119, 121, 122, 123, 124, 125, 127, 128, 129, 130, 131, 132, 134, 135, 136, 137, 138, 139, 141,
    142, 143, 144, 145, 147, 148, 149, 150, 151, 152, 154, 155, 156, 157, 158, 159, 161, 162, 163, 164,
    165, 167, 168, 169, 170, 171, 172, 174, 175, 176, 177, 178, 179, 181, 182, 183, 184, 185, 187, 188,
    189, 190, 191, 192, 194, 195, 196, 197, 198, 199, 201, 202, 203, 204, 205, 207, 208, 209, 210, 211,
    212, 214, 215, 216, 217, 218, 219, 221, 222, 223, 224, 225, 227, 228, 229, 230, 231, 232, 234, 235,
];

#[derive(Clone, Copy, Debug)]
pub struct ModelInfo {
    pub name: &'static str,
    pub sensor: SensorType,
    pub features: u32,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct UsbDeviceEntry {
    pub vid: u16,
    pub pid: u16,
    pub usage_page: u16,
    pub protocol: MouseProtocol,
    pub is_dongle: bool,
    pub name: &'static str,
    pub sensor: SensorType,
    pub features: u32,
}

/// Detect which mouse protocol an enumerated HID interface belongs to, if any.
pub fn detect_protocol(info: &HidDeviceInfo) -> Option<MouseProtocol> {
    let vid = info.vendor_id();
    let pid = info.product_id();
    let up = info.usage_page();
    let usage = info.usage();
    let path = info.path().to_ascii_lowercase();

    // 1. ATK Duckbill ELITE (Waizowl protocol uses VID 0x373B, UP 0xFF02, PID 0x1282 / 0x1283)
    if vid == VID_ATK && (pid == 0x1282 || pid == 0x1283) && up == 0xFF02 && usage == 0x0002 {
        return Some(MouseProtocol::Waizowl);
    }

    // 2. BitMouse / NearLink (VID 0x373B, UP 0xFF05, Usage 0x01)
    if vid == VID_ATK && up == 0xFF05 && usage == 0x0001 {
        return Some(MouseProtocol::BitMouse);
    }

    // 3. Holtek (VID 0x373B, UP 0xFF10, Usage 0x01)
    if vid == VID_ATK && up == 0xFF10 && usage == 0x0001 {
        return Some(MouseProtocol::Holtek);
    }

    // 4. HeChi (VID 0x373B, UP 0xFFA0, Usage 0x02)
    if vid == VID_ATK && up == 0xFFA0 && usage == 0x0002 {
        return Some(MouseProtocol::HeChi);
    }

    // 5. Compx / JmServe (VGN / VXE / ATK: VID 0x3554 / 0x373B / 0x391D, UP 0xFF02 or 0xFF04, Usage 0x02)
    if vid == VID_COMPX || vid == VID_ATK || vid == VID_VGN_NEW {
        if ((up == 0xFF02 || up == 0xFF04) && usage == 0x0002)
            || (vid != VID_ATK && path.contains("mi_01&col05"))
        {
            return Some(MouseProtocol::Compx);
        }
    }

    None
}

pub fn lookup_usb(vid: u16, pid: u16, usage_page: u16) -> Option<&'static UsbDeviceEntry> {
    USB_DEVICES
        .iter()
        .find(|e| e.vid == vid && e.pid == pid && e.usage_page == usage_page)
        .or_else(|| USB_DEVICES.iter().find(|e| e.vid == vid && e.pid == pid))
}

pub fn lookup_cid_mid(proto: MouseProtocol, cid: u8, mid: u8) -> Option<ModelInfo> {
    let table: &[(u8, u8, &'static str, SensorType, u32)] = match proto {
        MouseProtocol::Compx => COMPX_MODELS,
        MouseProtocol::BitMouse => BITMOUSE_MODELS,
        MouseProtocol::Holtek => HOLTEK_MODELS,
        MouseProtocol::HeChi => HECHI_MODELS,
        MouseProtocol::Waizowl => WAIZOWL_MODELS,
    };
    table
        .iter()
        .find(|&&(c, m, _, _, _)| c == cid && m == mid)
        .map(|&(_, _, name, sensor, features)| ModelInfo { name, sensor, features })
}

const COMPX_MODELS: &[(u8, u8, &str, SensorType, u32)] = &[
    (1, 2, "ATK Duckbill Ultra", SensorType::Paw3950Ultra, 0x000003FF),
    (1, 3, "ATK A9 Ultimate", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 4, "ATK ZERO EX", SensorType::Paw3950Ultra, 0x000002FB),
    (1, 5, "ATK Y9 Ultimate", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 6, "ATK A9 ULTRA MAX 2.0", SensorType::Paw3395Ultra, 0x000803FB),
    (1, 7, "ATK F1 EXTREME 2.0", SensorType::Paw3950Ultra, 0x000002FB),
    (1, 8, "ATK F1 Ultimate 2.0", SensorType::Paw3950Ultra, 0x000002FB),
    (1, 9, "ATK X1 EXTREME 2.0", SensorType::Paw3950Ultra, 0x000002FF),
    (1, 10, "ATK X1 Ultimate 2.0", SensorType::Paw3950Ultra, 0x000002FF),
    (1, 11, "ATK X1 Ultra Max 2.0", SensorType::Paw3395Ultra, 0x000003FF),
    (1, 12, "ATK F1 Ultra Max 2.0", SensorType::Paw3395Ultra, 0x000003FB),
    (1, 13, "ATK F1 LEVIATAN 2.0", SensorType::Paw3950Ultra, 0x000002FB),
    (1, 15, "ATK A9 Ultra Max 2.0 Tri-Mode", SensorType::Paw3395Ultra, 0x000803FB),
    (1, 16, "ATK U2 Ultimate 2.0", SensorType::Paw3950Ultra, 0x000003FF),
    (1, 17, "ATK U2 Mini 2.0", SensorType::Paw3950Ultra, 0x000003FF),
    (1, 18, "ATK U2 Ultra Max 2.0", SensorType::Paw3395Ultra, 0x000003FF),
    (1, 19, "ATK Z1 Ultimate 2.0", SensorType::Paw3950Ultra, 0x000003FF),
    (1, 20, "VXE R1 Ultra", SensorType::Paw3395Ultra, 0x000003FF),
    (1, 21, "ATK A9 Air", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 22, "ATK X1 EXTREME GT", SensorType::Paw3950Ultra, 0x000002FF),
    (1, 23, "ATK Ghost EXTREME", SensorType::Paw3950Ultra, 0x000003FF),
    (1, 24, "ATK Ghost Ultimate", SensorType::Paw3950Ultra, 0x000003FF),
    (1, 25, "ATK Duckbill EXTREME", SensorType::Paw3950Ultra, 0x000003FF),
    (1, 26, "ATK ZERO", SensorType::Paw3950Ultra, 0x000002FF),
    (1, 27, "ATK A9 Mini", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 28, "ATK A9 Mini", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 30, "ATK PHANTOM EXTREME", SensorType::Paw3955Master, 0x000002FF),
    (1, 31, "ATK A9 Mini +", SensorType::Paw3955Master, 0x000003FB),
    (1, 32, "ATK X1 Ultra Max 2.0", SensorType::Paw3950Ultra, 0x000003FF),
    (1, 33, "ATK F1 Ultra Max 2.0", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 37, "ATK A9 Ultra Max 2.0 Tri-Mode", SensorType::Paw3950Ultra, 0x000803FB),
    (1, 38, "ATK A9 ULTRA MAX 2.0", SensorType::Paw3950Ultra, 0x000803FB),
    (1, 39, "ATK A9 Ultimate +", SensorType::Paw3955Master, 0x000003FB),
    (1, 40, "ATK A9 Air +", SensorType::Paw3955Master, 0x000003FB),
    (1, 42, "ATK X1 Air +", SensorType::Paw3955Master, 0x000012FF),
    (1, 45, "ATK X1 EXTREME 2.0 +", SensorType::Paw3955Master, 0x000012FF),
    (1, 46, "ATK X1 Ultimate 2.0 +", SensorType::Paw3955Master, 0x000012FF),
    (1, 47, "ATK ZERO EX +", SensorType::Paw3955Master, 0x000012FB),
    (1, 48, "ATK Ghost EXTREME +", SensorType::Paw3955Master, 0x000003FF),
    (1, 49, "ATK Ghost Ultimate +", SensorType::Paw3955Master, 0x000003FF),
    (1, 50, "ATK U2 Ultimate 2.0 +", SensorType::Paw3955Master, 0x000003FF),
    (1, 51, "ATK U2 Mini 2.0 +", SensorType::Paw3955Master, 0x000003FF),
    (1, 52, "ATK A9 Mini +", SensorType::Paw3955Master, 0x000003FB),
    (1, 53, "ATK A9 Ultimate +", SensorType::Paw3955Master, 0x000003FB),
    (1, 54, "ATK A9 Air +", SensorType::Paw3955Master, 0x000003FB),
    (1, 55, "ATK PHANTOM ULTIMATE", SensorType::Paw3955Master, 0x000012FB),
    (1, 58, "ATK F1 V3 EXTREME +", SensorType::Paw3955Master, 0x000012FB),
    (1, 59, "ATK F1 Ultimate 2.0 +", SensorType::Paw3955Master, 0x000012FB),
    (1, 60, "ATK F1 V3 LEVIATAN +", SensorType::Paw3955Master, 0x000012FB),
    (1, 61, "ATK X1 Air +", SensorType::Paw3955Master, 0x000012FF),
    (1, 62, "ATK F1 V3 ULTIMATE +", SensorType::Paw3955Master, 0x000012FB),
    (1, 63, "ATK F1 V3 ULTIMATE +", SensorType::Paw3955Master, 0x00001AFB),
    (1, 64, "ATK F1 V3 ULTIMATE +", SensorType::Paw3955Master, 0x000012FB),
    (1, 66, "ATK Y9 Ultimate +", SensorType::Paw3955Master, 0x000003FB),
    (1, 67, "ATK Z1 Ultimate 2.0 +", SensorType::Paw3955Master, 0x000003FF),
    (1, 71, "ATK A9 Wireless Charging", SensorType::Paw3955Master, 0x000003FB),
    (1, 75, "ATK A9 Ultimate Silent", SensorType::Paw3955Master, 0x000013FB),
    (1, 76, "ATK X1 Ultimate 2.0 Silent", SensorType::Paw3955Master, 0x000012FF),
    (1, 80, "ATK ARC 01 ULTIMATE+", SensorType::Paw3955Master, 0x000043FB),
    (1, 84, "Mouse", SensorType::Paw3955Master, 0x000043FB),
    (1, 85, "ATK F1 V3 ULTIMATE", SensorType::Paw3950Ultra, 0x000002FB),
    (1, 86, "Mouse", SensorType::Paw3955Master, 0x00000BFF),
    (1, 87, "ATK X1 Ultra Max 2.0", SensorType::Paw3950Dm, 0x000003FF),
    (1, 88, "Mouse", SensorType::Paw3955Master, 0x000003FB),
    (1, 90, "ATK F1 V3 PIKACHU Edition", SensorType::Paw3955Master, 0x000012FB),
    (1, 91, "ATK A9 Mini SPRIGATITO Edition", SensorType::Paw3955Master, 0x000003FB),
    (1, 92, "Mouse", SensorType::Paw3955Master, 0x000043FB),
    (1, 94, "Mouse", SensorType::Paw3955Master, 0x000043FB),
    (2, 1, "ATK Dragonfly F1 PRO", SensorType::Paw3395, 0x000003FF),
    (2, 2, "ATK Dragonfly F1 PRO", SensorType::Paw3395, 0x000003FF),
    (2, 3, "ATK Dragonfly F1 PRO MAX", SensorType::Paw3395, 0x000003FF),
    (2, 4, "ATK Dragonfly F1 PRO MAX", SensorType::Paw3395, 0x000003FF),
    (2, 5, "ATK Dragonfly F1 MOBA", SensorType::Paw3395, 0x000003FF),
    (2, 6, "ATK Dragonfly F1 MOBA", SensorType::Paw3395, 0x000003FF),
    (2, 7, "VXE R1 PRO", SensorType::Paw3395, 0x000003FF),
    (2, 8, "VXE R1 PRO", SensorType::Paw3395, 0x000003FF),
    (2, 11, "VXE R1", SensorType::Paw3395, 0x000003FF),
    (2, 12, "VXE R1", SensorType::Paw3395, 0x000003FF),
    (2, 19, "ATK Dragonfly F1S", SensorType::Paw3395, 0x000003FF),
    (2, 20, "ATK Dragonfly F1S", SensorType::Paw3395, 0x000003FF),
    (2, 27, "VXE R1 PRO MAX", SensorType::Paw3395, 0x000003FF),
    (2, 28, "VXE R1 PRO MAX", SensorType::Paw3395, 0x000003FF),
    (2, 29, "VXE R1SE", SensorType::Paw3395Se, 0x000003FF),
    (2, 30, "VXE R1SE", SensorType::Paw3395Se, 0x000003FF),
    (2, 31, "VXE R1SE+", SensorType::Paw3395Se, 0x000003FF),
    (2, 32, "VXE R1SE+", SensorType::Paw3395Se, 0x000003FF),
    (2, 33, "ATK Dragonfly F1 MOBA", SensorType::Paw3395, 0x000003FF),
    (2, 34, "VXE R1 PRO MAX", SensorType::Paw3395, 0x000003FF),
    (2, 36, "ATK F1 PRO", SensorType::Paw3950, 0x000003FF),
    (2, 37, "ATK F1 PRO MAX", SensorType::Paw3950, 0x000003FF),
    (2, 38, "ATK X1 PRO", SensorType::Paw3950, 0x000003FF),
    (2, 39, "ATK X1 PRO MAX", SensorType::Paw3950, 0x000003FF),
    (2, 40, "ATK Z1 PRO", SensorType::Paw3950, 0x000003FF),
    (2, 41, "ATK Z1 PRO MAX", SensorType::Paw3950, 0x000003FF),
    (2, 42, "ATK F1 Ultimate", SensorType::Paw3950Ultra, 0x000002FB),
    (2, 43, "ATK X1 Ultra", SensorType::Paw3950Ultra, 0x000003FF),
    (2, 44, "ATK FIERCE X", SensorType::Paw3950Ultra, 0x000003FF),
    (2, 45, "ATK F1 Ultra", SensorType::Paw3950Ultra, 0x000002FB),
    (2, 46, "ATK X1 Ultimate", SensorType::Paw3950Ultra, 0x000002FF),
    (2, 47, "MAD R MAJOR", SensorType::Paw3950, 0x000002FF),
    (2, 48, "ATK Dragonfly F1 PRO MAX Elden", SensorType::Paw3395, 0x000003FF),
    (2, 49, "MAD R", SensorType::Paw3395, 0x000002FF),
    (2, 50, "ATK F1 EXTREME", SensorType::Paw3950Ultra, 0x000002FB),
    (2, 52, "ATK Dragonfly F1 PRO MAX JOJO", SensorType::Paw3395, 0x000003FF),
    (2, 53, "ATK Z1 Ultra", SensorType::Paw3950Ultra, 0x000003FF),
    (2, 54, "MAD R +", SensorType::Paw3395, 0x000002FF),
    (2, 55, "MAD R MAJOR+", SensorType::Paw3950, 0x000002FF),
    (2, 56, "ATK F1 LEVIATAN", SensorType::Paw3950Ultra, 0x000002FF),
    (2, 57, "VXE R1 NK", SensorType::Paw3395Se, 0x0000037F),
    (2, 63, "VXE R1S+", SensorType::Paw3311, 0x000003FF),
    (2, 64, "ATK U2 MINI", SensorType::Paw3950, 0x000003FF),
    (2, 65, "ATK U2 Ultimate", SensorType::Paw3950Ultra, 0x000003FF),
    (2, 66, "ATK U2 Ultra", SensorType::Paw3950, 0x000003FF),
    (2, 67, "VXE R1 NK", SensorType::Paw3395Se, 0x0000037F),
    (2, 70, "ATK X1 EXTREME", SensorType::Paw3950Ultra, 0x000003FF),
    (2, 72, "VXE V3 NK", SensorType::Paw3311, 0x0000037F),
    (2, 73, "VXE V3 PRO NK", SensorType::Paw3395Se, 0x0000037F),
    (2, 76, "ATK X1 S NK", SensorType::Paw3395, 0x0000037F),
    (2, 77, "ATK X1 SE NK", SensorType::Paw3395Se, 0x0000037F),
    (2, 78, "ATK U2 Plus NK", SensorType::Paw3395, 0x0000037F),
    (2, 79, "ATK U2 NK", SensorType::Paw3395Se, 0x0000037F),
    (2, 83, "ATK A9 Plus NK", SensorType::Paw3395, 0x0000037B),
    (2, 84, "ATK A9 NK", SensorType::Paw3395Se, 0x0000037B),
    (2, 85, "ATK A9 Pro Max", SensorType::Paw3395Ultra, 0x000003FB),
    (2, 87, "ATK A9 Ultra", SensorType::Paw3950Ultra, 0x000003FB),
    (2, 88, "ATK A9 SE NK", SensorType::Paw3311, 0x0000037B),
    (2, 89, "ATK X1 Lite", SensorType::Paw3395, 0x0000037F),
    (2, 90, "ATK X1E", SensorType::Paw3395Se, 0x000003FF),
    (2, 92, "ATK U2 SE NK", SensorType::Paw3311, 0x0000037F),
    (2, 93, "DRAGONFLY F1 V2 Plus NK", SensorType::Paw3395, 0x0000037F),
    (2, 94, "DRAGONFLY F1 V2 NK", SensorType::Paw3395Se, 0x0000037F),
    (2, 95, "DRAGONFLY F1 V2 SE NK", SensorType::Paw3311, 0x0000037F),
    (2, 96, "ATK Y9 Plus NK", SensorType::Paw3395, 0x0000037F),
    (2, 97, "ATK Y9 NK", SensorType::Paw3395Se, 0x0000037F),
    (2, 98, "ATK Y9 SE NK", SensorType::Paw3311, 0x0000037F),
    (2, 99, "ATK A9", SensorType::Paw3395Se, 0x000003FB),
    (2, 100, "ATK U2 Pro Max", SensorType::Paw3395Ultra, 0x000003FF),
    (2, 104, "ATK Dragonfly F1 PRO", SensorType::Paw3395, 0x000003FF),
    (2, 105, "ATK Dragonfly F1 PRO MAX", SensorType::Paw3395, 0x000003FF),
    (2, 106, "ATK Dragonfly F1 MOBA", SensorType::Paw3395, 0x000003FF),
    (2, 107, "ATK A9 X", SensorType::Paw3395Se, 0x000003FF),
    (2, 108, "ATK Y9 PRO MAX", SensorType::Paw3950, 0x000003FB),
    (2, 109, "ATK U2", SensorType::Paw3395Se, 0x000003FF),
    (2, 110, "DRAGONFLY F1 V2 PRO MAX", SensorType::Paw3395Ultra, 0x000003FF),
    (2, 114, "VXE R1 Ultra", SensorType::Paw3395, 0x000003FF),
    (2, 115, "ATK A9 NB ULTRA", SensorType::Paw3950Ultra, 0x000003FB),
    (2, 116, "VXE R1SE+", SensorType::Paw3395Se, 0x000003FF),
    (2, 117, "VXE R1 S NK", SensorType::Paw3311, 0x0000037F),
    (2, 120, "ATK A9 NB", SensorType::Paw3395Se, 0x000003FB),
    (2, 121, "VXE X3", SensorType::Paw3315, 0x000003FF),
    (2, 122, "VXE X3 Pro", SensorType::Paw3395Se, 0x000003FF),
    (2, 123, "VXE X3 Turbo", SensorType::Paw3395Se, 0x000007FF),
    (2, 124, "ATK U2 Plus NK", SensorType::Paw3950Ultra, 0x0000037F),
    (2, 125, "VXE R1 PRO", SensorType::Paw3950Ultra, 0x000003FF),
    (2, 126, "VXE R1 PRO MAX", SensorType::Paw3950Ultra, 0x000003FF),
    (2, 127, "VXE R1", SensorType::Paw3950Ultra, 0x000003FF),
    (2, 128, "ATK U2 Pro Max", SensorType::Paw3950Ultra, 0x000003F5),
    (2, 129, "ATK A9 NB ULTRA +", SensorType::Paw3955Master, 0x000003BB),
    (2, 130, "VXE R1SE+ Silent", SensorType::Paw3395Se, 0x0000037F),
    (2, 131, "Flow 7", SensorType::Paw3950Ultra, 0x000003FF),
    (2, 132, "ATK X1 S NK", SensorType::Paw3950Ultra, 0x0008037F),
    (2, 133, "MAD R+", SensorType::Paw3950Ultra, 0x000002FF),
    (2, 134, "ATK A9 MAG", SensorType::Paw3955Master, 0x000003CB),
    (2, 135, "ATK X1 MAG", SensorType::Paw3955Master, 0x000003CB),
    (2, 136, "VXE R1SE+", SensorType::Core26k, 0x000003FF),
    (2, 137, "VXE R1SE+ Silent", SensorType::Core26k, 0x000003F7),
];

const BITMOUSE_MODELS: &[(u8, u8, &str, SensorType, u32)] = &[
    (1, 1, "ATK ZERO", SensorType::Paw3950Ultra, 0x000002FB),
    (1, 2, "ATK A9 Ultimate 3.0", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 3, "ATK Ghost Ultimate", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 4, "ATK A9 Mini +", SensorType::Paw3955Master, 0x000003FB),
    (1, 6, "ATK A9 Air +", SensorType::Paw3955Master, 0x000003FB),
    (1, 7, "ATK A9 ULTRA MAX 2.0 +", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 8, "ATK ZERO +", SensorType::Paw3955Master, 0x000002FB),
    (1, 9, "ATK A9 Ultimate +", SensorType::Paw3955Master, 0x000003FB),
    (1, 10, "ATK PHANTOM ULTIMATE", SensorType::Paw3955Master, 0x000002FB),
    (1, 11, "Mouse", SensorType::Paw3955Master, 0x000002FB),
    (1, 12, "ATK X1 ULTIMATE 2.0+", SensorType::Paw3955Master, 0x000002FB),
    (1, 13, "ATK X1 Ultra Max 2.0 + Tri-Mode", SensorType::Paw3955Master, 0x000002FB),
    (1, 14, "ATK X1 Air+", SensorType::Paw3955Master, 0x000002FB),
    (1, 15, "ATK A9 Ultimate +", SensorType::Paw3955Master, 0x000003FB),
    (1, 16, "ATK A9 Mini", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 17, "ATK F1 V3 ULTIMATE+", SensorType::Paw3955Master, 0x000002FB),
    (1, 18, "ATK F1 V3 ULTIMATE+", SensorType::Paw3955Master, 0x000002FB),
    (1, 19, "ATK F1 V3 ULTRA MAX", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 20, "Mouse", SensorType::Paw3955Master, 0x000002FB),
    (1, 21, "ATK PHANTOM ULTIMATE", SensorType::Paw3955Master, 0x000002FB),
    (1, 22, "ATK A9 Ultimate", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 23, "Mouse", SensorType::Paw3955Master, 0x000003FB),
    (1, 24, "ATK ZERO + GENGAR EDITION", SensorType::Paw3955Master, 0x000002FB),
    (1, 25, "Mouse", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 26, "ATK A9 Air", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 27, "ATK F1 V3 ULTIMATE", SensorType::Paw3950Ultra, 0x0000037B),
    (1, 28, "ATK F1 V3 ULTIMATE+", SensorType::Paw3955Master, 0x0000027B),
    (1, 29, "Mouse", SensorType::Paw3950Ultra, 0x000003FB),
    (1, 30, "Mouse", SensorType::Paw3955Master, 0x000003FB),
    (1, 31, "Mouse", SensorType::Paw3955Master, 0x000003FB),
    (1, 33, "Mouse", SensorType::Paw3955Master, 0x000003FB),
    (1, 34, "Mouse", SensorType::Paw3955Master, 0x001003FB),
    (1, 35, "ATK Flux 9", SensorType::Paw3955Master, 0x002001FB),
    (1, 36, "ATK PHANTOM ULTIMATE", SensorType::Paw3955Master, 0x000002FB),
    (1, 38, "Mouse", SensorType::Paw3955Master, 0x000003FB),
    (2, 1, "ATK A9 Pro Max 2.0 NK", SensorType::Paw3395Ultra, 0x0008037B),
    (2, 2, "ATK A9 SE NK", SensorType::Paw3311, 0x00080370),
    (2, 3, "ATK A9 2.0 NK", SensorType::Paw3395Se, 0x00080370),
    (2, 4, "ATK A9 Plus NK", SensorType::Paw3395Ultra, 0x0000037A),
    (2, 5, "VXE V3 NK", SensorType::Paw3311, 0x00080370),
    (2, 6, "VXE V3 PRO NK", SensorType::Paw3395Se, 0x00080370),
    (2, 7, "VXE V3 Plus", SensorType::Paw3395Ultra, 0x00080372),
    (2, 8, "VXE R1 NK", SensorType::Paw3395Se, 0x00080374),
    (2, 9, "VXE R1 S NK", SensorType::Paw3311, 0x00080374),
    (2, 13, "ATK A9 Plus NK", SensorType::Paw3950Ultra, 0x0008037A),
    (2, 14, "ATK A9 Pro Max 2.0 NK", SensorType::Paw3950Ultra, 0x0008037B),
    (2, 15, "VXE V3 PRO Max", SensorType::Core26k, 0x00080370),
    (2, 16, "ATK X1 SE Nearlink", SensorType::Paw3395Se, 0x00080374),
    (2, 17, "VXE R1 PRO MAX 2.0 NK", SensorType::Paw3950Ultra, 0x00080374),
    (2, 18, "Mouse", SensorType::Paw3950Ultra, 0x0000037F),
    (2, 19, "VXE R2 SE NK", SensorType::Paw3315, 0x00000374),
    (2, 20, "ATK A9 NB ULTRA", SensorType::Paw3950Ultra, 0x0000037F),
    (2, 21, "VXE V3 NK", SensorType::Paw3315, 0x00080370),
    (2, 22, "VXE R1 SE+", SensorType::Core26k, 0x00080374),
    (2, 23, "Mouse", SensorType::Paw3950Ultra, 0x0000037F),
    (2, 25, "ATK U2 Plus NK", SensorType::Paw3950Ultra, 0x0008037F),
    (2, 26, "ATK A9 Plus NK", SensorType::Paw3950Dm, 0x0008037A),
    (2, 27, "ATK A9 Pro Max 2.0 NK", SensorType::Paw3950Dm, 0x0008037B),
    (2, 28, "VXE R1 NK", SensorType::Core26k, 0x00080374),
    (2, 29, "ATK A9 3.0 NK", SensorType::Core26k, 0x00080370),
    (2, 30, "VXE V3 PRO NK", SensorType::Core26k, 0x00080370),
    (2, 31, "VXE R1 S NK", SensorType::Paw3315, 0x00080374),
    (2, 32, "ATK A9 SE 3.0 NK", SensorType::Paw3315, 0x00080370),
    (2, 33, "ATK X1 SE NK", SensorType::Core26k, 0x00080370),
    (2, 34, "ATK A9 Plus 3.0 NK", SensorType::Paw3950Ultra, 0x0008037B),
    (2, 35, "ATK A9 Pro Max 3.0 NK", SensorType::Paw3950Ultra, 0x0000037B),
    (2, 36, "Mouse", SensorType::Paw3950Ultra, 0x000003FB),
    (2, 37, "Mouse", SensorType::Paw3950Ultra, 0x000003FB),
    (2, 38, "ATK A9 3.0 NK", SensorType::Core26k, 0x00080370),
    (2, 39, "ATK A9 SE 3.0 NK", SensorType::Paw3315, 0x00080370),
    (2, 40, "ATK A9 Plus 3.0 NK", SensorType::Paw3950Ultra, 0x0008037B),
    (2, 41, "ATK A9 Pro Max 3.0 NK", SensorType::Paw3950Ultra, 0x0000037B),
    (2, 42, "VXE R1 SE+", SensorType::Core26k, 0x00080370),
    (2, 43, "VXE R1 NK", SensorType::Core26k, 0x00080370),
    (2, 44, "VXE R1 S NK", SensorType::Paw3315, 0x00080374),
    (2, 45, "VXE V3 NK", SensorType::Paw3315, 0x00080370),
    (2, 46, "Mouse", SensorType::Core26k, 0x00080370),
    (2, 47, "Mouse", SensorType::Core26k, 0x00080374),
    (2, 48, "VXE V3 Silent NK", SensorType::Paw3315, 0x00080370),
    (2, 49, "VXE V3 Pro Silent NK", SensorType::Core26k, 0x00080370),
    (2, 50, "ATK X1 V3 SE NK", SensorType::Core26k, 0x00080374),
    (5, 3, "Mouse", SensorType::Paw3955Master, 0x000003FB),
    (8, 1, "ATK ZERO +", SensorType::Paw3955Master, 0x000002FB),
];

const HOLTEK_MODELS: &[(u8, u8, &str, SensorType, u32)] = &[
    (1, 1, "ATK X1", SensorType::Paw3395, 0x000803FF),
    (2, 1, "ATK U2 Pro", SensorType::Paw3395Ultra, 0x000803FF),
    (2, 2, "ATK A9 Pro", SensorType::Paw3395Ultra, 0x000803FB),
];

const HECHI_MODELS: &[(u8, u8, &str, SensorType, u32)] = &[
    (0, 0, "ATK A9 PRO MAX", SensorType::Paw3395Ultra, 0x000003FB),
];

const WAIZOWL_MODELS: &[(u8, u8, &str, SensorType, u32)] = &[
    (17, 1, "ATK Duckbill ELITE", SensorType::Paw3955Master, 0x0000037B),
];

const USB_DEVICES: &[UsbDeviceEntry] = &[
    // VGN mice from VHUB 4.0.6. The exact model and sensor follow from CID/MID, see `vgn`.
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB57, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "VGN Dragonfly F2 Master", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB56, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN USB receiver", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xF511, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "VGN Dragonfly F1 SE", sensor: SensorType::Paw3311, features: vgn::FEATURES_3311 },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB51, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "VGN Dragonfly F1 SE", sensor: SensorType::Paw3311, features: vgn::FEATURES_3311 },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB50, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN USB receiver", sensor: SensorType::Paw3311, features: vgn::FEATURES_3311 },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB3D, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "VGN Dragonfly Y2 Ultra", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB3E, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN USB receiver", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB49, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN USB receiver", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB4A, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN UFO Pro receiver", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB4B, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN UFO Ultra receiver", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB53, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "VGN Dragonfly Y2 Master", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB52, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN USB receiver", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB55, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "VGN Dragonfly Y2 Pro Max", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB54, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN USB receiver", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB59, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "VGN Dragonfly 3 Master", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_COMPX, pid: 0xFB58, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN USB receiver", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_VGN_NEW, pid: 0x1005, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "VGN Dragonfly 3 Master", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_VGN_NEW, pid: 0x1A05, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN USB receiver", sensor: SensorType::Paw3395, features: feat::DEFAULT_ON },
    UsbDeviceEntry { vid: VID_VGN_NEW, pid: 0x101D, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "VGN Dragonfly 3 MasterGT", sensor: SensorType::VgnPaw3955, features: vgn::FEATURES_3955 },
    UsbDeviceEntry { vid: VID_VGN_NEW, pid: 0x1A1A, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN USB receiver", sensor: SensorType::VgnPaw3955, features: vgn::FEATURES_3955 },
    UsbDeviceEntry { vid: VID_VGN_NEW, pid: 0x1034, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "VGN Dragonfly Y2 V2 MasterGT", sensor: SensorType::VgnPaw3955, features: vgn::FEATURES_3955 },
    UsbDeviceEntry { vid: VID_VGN_NEW, pid: 0x1A2F, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN USB receiver", sensor: SensorType::VgnPaw3955, features: vgn::FEATURES_3955 },
    UsbDeviceEntry { vid: VID_VGN_NEW, pid: 0x1032, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "VGN Dragonfly F2 MasterGT", sensor: SensorType::VgnPaw3955, features: vgn::FEATURES_3955 },
    UsbDeviceEntry { vid: VID_VGN_NEW, pid: 0x102D, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN USB receiver", sensor: SensorType::VgnPaw3955, features: vgn::FEATURES_3955 },
    UsbDeviceEntry { vid: VID_VGN_NEW, pid: 0x1036, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "VGN Dragonfly F2 Turbo+", sensor: SensorType::VgnPaw3955, features: vgn::FEATURES_3955 },
    UsbDeviceEntry { vid: VID_VGN_NEW, pid: 0x1A31, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN USB receiver", sensor: SensorType::VgnPaw3955, features: vgn::FEATURES_3955 },
    UsbDeviceEntry { vid: VID_VGN_NEW, pid: 0x1038, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "VGN Dragonfly F1 V2 SE+", sensor: SensorType::Paw3311, features: vgn::FEATURES_3311 },
    UsbDeviceEntry { vid: VID_VGN_NEW, pid: 0x1A32, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: true, name: "VGN USB receiver", sensor: SensorType::Paw3311, features: vgn::FEATURES_3311 },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF2FE, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF2FF, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF400, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF401, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF402, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF403, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF404, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF405, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF406, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF408, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF40A, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF40C, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF40D, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF40E, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF40F, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF410, usage_page: 0xFF02, protocol: MouseProtocol::Compx, is_dongle: false, name: "", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF502, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Dragonfly F1 PRO", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF503, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Mouse 1K Dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF505, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Mouse 4K Dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF506, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Dragonfly F1 PRO MAX", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF50A, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Dragonfly F1S", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF50B, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Mouse 1K Dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF58A, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Mouse 1K Dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF58C, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE R1 PRO", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF58D, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Mouse 4K Dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF58E, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Mouse 1K Dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xF58F, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE R1", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x3554, pid: 0xFB12, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "VXE Mouse 1K Dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x0005, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3955Master, features: 0x000043FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1014, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 PRO", sensor: SensorType::Paw3950, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1015, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 PRO MAX", sensor: SensorType::Paw3950, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1016, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 PRO", sensor: SensorType::Paw3950, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1017, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 PRO MAX", sensor: SensorType::Paw3950, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1018, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Z1 PRO", sensor: SensorType::Paw3950, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1019, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Z1 PRO MAX", sensor: SensorType::Paw3950, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x101A, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "ATK Mouse 1K Dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x101B, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "ATK Mouse 8K Dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x102E, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 Ultimate", sensor: SensorType::Paw3950Ultra, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x102F, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 Ultra", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1030, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK FIERCE X", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1031, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "ATK 8K Dongle Light Version", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x103C, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 Ultra", sensor: SensorType::Paw3950Ultra, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x103D, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 Ultimate", sensor: SensorType::Paw3950Ultra, features: 0x000002FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x103E, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "MAD R MAJOR", sensor: SensorType::Paw3950, features: 0x000002FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x103F, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "MAD R", sensor: SensorType::Paw3395, features: 0x000002FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1040, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "MAD 8K Dongle", sensor: SensorType::Paw3395, features: 0x000403FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1045, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 EXTREME", sensor: SensorType::Paw3950Ultra, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x104A, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Z1 Ultra", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x104B, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "MAD R +", sensor: SensorType::Paw3395, features: 0x000002FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x104C, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "MAD R MAJOR+", sensor: SensorType::Paw3950, features: 0x000002FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x104D, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "MAD 1K Dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x105B, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 LEVIATAN", sensor: SensorType::Paw3950Ultra, features: 0x000002FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1065, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE R1 NK", sensor: SensorType::Paw3395Se, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1067, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "R1 NK", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1068, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "R1 NK", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1069, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "R1 NK", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x106A, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "R1 NK", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1084, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE R1S+", sensor: SensorType::Paw3311, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1085, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse 1k dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1086, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2 MINI", sensor: SensorType::Paw3950, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1087, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2 Ultimate", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x10AC, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2 Ultra", sensor: SensorType::Paw3950, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x10C7, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE R1 NK", sensor: SensorType::Paw3395Se, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x10C9, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "NK Mouse Dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x10CA, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "R1 NK", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x10CB, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "R1 NK", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x10CC, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "R1 NK", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x10D8, usage_page: 0xFF10, protocol: MouseProtocol::Holtek, is_dongle: false, name: "ATK X1", sensor: SensorType::Paw3395, features: 0x000803FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x10E7, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE V3 NK", sensor: SensorType::Paw3311, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x10E8, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE V3 PRO NK", sensor: SensorType::Paw3395Se, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x10E9, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 EXTREME", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x10EC, usage_page: 0xFF10, protocol: MouseProtocol::Holtek, is_dongle: false, name: "ATK U2 Pro", sensor: SensorType::Paw3395Ultra, features: 0x000803FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x10F0, usage_page: 0xFF10, protocol: MouseProtocol::Holtek, is_dongle: true, name: "ATK Mouse 1K Dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x10F1, usage_page: 0xFF10, protocol: MouseProtocol::Holtek, is_dongle: true, name: "ATK Mouse 8K Dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x10FD, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Y9 PRO MAX", sensor: SensorType::Paw3950, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1106, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 S NK", sensor: SensorType::Paw3395, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1107, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 SE NK", sensor: SensorType::Paw3395Se, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x110D, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2 Plus NK", sensor: SensorType::Paw3395, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x110E, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2 NK", sensor: SensorType::Paw3395Se, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1115, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Plus NK", sensor: SensorType::Paw3395, features: 0x0000037B },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1116, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 NK", sensor: SensorType::Paw3395Se, features: 0x0000037B },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1117, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Pro Max", sensor: SensorType::Paw3395Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1119, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Ultra", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x111A, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse -8K NANO dongle", sensor: SensorType::Paw3395, features: 0x000403FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x111B, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse -8K NANO dongle", sensor: SensorType::Paw3395, features: 0x000403FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x112D, usage_page: 0xFF10, protocol: MouseProtocol::Holtek, is_dongle: false, name: "ATK A9 Pro", sensor: SensorType::Paw3395Ultra, features: 0x000803FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1135, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 SE NK", sensor: SensorType::Paw3311, features: 0x0000037B },
    UsbDeviceEntry { vid: 0x373B, pid: 0x113E, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 Lite", sensor: SensorType::Paw3395, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x113F, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1E", sensor: SensorType::Paw3395Se, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1147, usage_page: 0xFFA0, protocol: MouseProtocol::HeChi, is_dongle: false, name: "ATK A9 PRO MAX", sensor: SensorType::Paw3395Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1148, usage_page: 0xFFA0, protocol: MouseProtocol::HeChi, is_dongle: true, name: "Mouse 1K Dongle", sensor: SensorType::Paw3395, features: 0x000403FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1149, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2 SE NK", sensor: SensorType::Paw3311, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x114A, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "DRAGONFLY F1 V2 Plus NK", sensor: SensorType::Paw3395, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x114B, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "DRAGONFLY F1 V2 NK", sensor: SensorType::Paw3395Se, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x114C, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "DRAGONFLY F1 V2 SE NK", sensor: SensorType::Paw3311, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1154, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK ZERO", sensor: SensorType::Paw3950Ultra, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1155, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k dongle-L1", sensor: SensorType::Paw3950Ultra, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1157, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9", sensor: SensorType::Paw3395Se, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1158, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2 Pro Max", sensor: SensorType::Paw3395Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1159, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "ATK 8K Dongle Light Version", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x115B, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Y9 Plus NK", sensor: SensorType::Paw3395, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x115C, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Y9 NK", sensor: SensorType::Paw3395Se, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x115D, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Y9 SE NK", sensor: SensorType::Paw3311, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x115E, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse 8k dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1178, usage_page: 0xFF10, protocol: MouseProtocol::Holtek, is_dongle: true, name: "ATK 8K Nano Dongle", sensor: SensorType::Paw3395, features: 0x000403FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1196, usage_page: 0xFFA0, protocol: MouseProtocol::HeChi, is_dongle: true, name: "Mouse 8K Dongle", sensor: SensorType::Paw3395, features: 0x000403FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11A0, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 X", sensor: SensorType::Paw3395Se, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11A6, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Duckbill Ultra", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11A7, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "ATK Mouse 8K Dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11A9, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse 4k dongle", sensor: SensorType::Paw3395, features: 0x000403FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11AA, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2", sensor: SensorType::Paw3395Se, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11AB, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "DRAGONFLY F1 V2 PRO MAX", sensor: SensorType::Paw3395Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11B3, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Flow 7", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11B6, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Ultimate", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11C8, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse -8K TypeC dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11CC, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK ZERO EX", sensor: SensorType::Paw3950Ultra, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11CD, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse -8K TypeC dongle", sensor: SensorType::Paw3395, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11CE, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse-8K NANO dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11CF, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Y9 Ultimate", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11D2, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE R1 Ultra", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11D8, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse 8k dongle-H", sensor: SensorType::Paw3395, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11D9, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse 8k dongle-L", sensor: SensorType::Paw3395, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11DB, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Pro Max 2.0 NK", sensor: SensorType::Paw3395Ultra, features: 0x0008037B },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11DC, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "NK mouse 8K NANO dongle", sensor: SensorType::Paw3950Ultra, features: 0x000403FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11DD, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 ULTRA MAX 2.0", sensor: SensorType::Paw3395Ultra, features: 0x000803FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11E3, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 EXTREME 2.0", sensor: SensorType::Paw3950Ultra, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11E4, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 Ultimate 2.0", sensor: SensorType::Paw3950Ultra, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11E5, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 EXTREME 2.0", sensor: SensorType::Paw3950Ultra, features: 0x000002FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11E7, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 Ultimate 2.0", sensor: SensorType::Paw3950Ultra, features: 0x000002FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11EC, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 Ultra Max 2.0", sensor: SensorType::Paw3395Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11ED, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 Ultra Max 2.0", sensor: SensorType::Paw3395Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11F0, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 LEVIATAN 2.0", sensor: SensorType::Paw3950Ultra, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11F2, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Ultra Max 2.0 Tri-Mode", sensor: SensorType::Paw3395Ultra, features: 0x000803FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11F3, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 NB ULTRA", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11F4, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse -8K TOWER dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11F5, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2 Ultimate 2.0", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11F6, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2 Mini 2.0", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11F7, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2 Ultra Max 2.0", sensor: SensorType::Paw3395Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11F9, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE R1 Ultra", sensor: SensorType::Paw3395Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11FD, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse 8k NANO dongle-L", sensor: SensorType::Paw3395, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x11FE, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse 8k NANO dongle-L", sensor: SensorType::Paw3395, features: 0x000403FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1201, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Z1 Ultimate 2.0", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x120A, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Air", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x120B, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 EXTREME GT", sensor: SensorType::Paw3950Ultra, features: 0x000002FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x120D, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Ghost EXTREME", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x120E, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Ghost Ultimate", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1211, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Ultimate 3.0", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1213, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE V3 NK", sensor: SensorType::Paw3311, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1214, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE V3 PRO NK", sensor: SensorType::Paw3395Se, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1215, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE V3 Plus", sensor: SensorType::Paw3395Ultra, features: 0x00080372 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1216, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "NK mouse NANO dongle", sensor: SensorType::Paw3950Ultra, features: 0x000403FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x121F, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE R1 S NK", sensor: SensorType::Paw3311, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1222, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 SE NK", sensor: SensorType::Paw3311, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1223, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 2.0 NK", sensor: SensorType::Paw3395Se, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1224, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Plus NK", sensor: SensorType::Paw3395Ultra, features: 0x0000037A },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1230, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Duckbill EXTREME", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x123A, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK Ghost Ultimate", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1245, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 NB", sensor: SensorType::Paw3395Se, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1246, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse -1K TOWER dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1248, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE X3", sensor: SensorType::Paw3315, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1249, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE X3 Pro", sensor: SensorType::Paw3395Se, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x124A, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE X3 Turbo", sensor: SensorType::Paw3395Se, features: 0x000007FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x124C, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE R1 NK", sensor: SensorType::Paw3395Se, features: 0x00080374 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x124D, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE R1 S NK", sensor: SensorType::Paw3311, features: 0x00080374 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x124E, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK ZERO", sensor: SensorType::Paw3950Ultra, features: 0x000002FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x124F, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k dongle-L0", sensor: SensorType::Paw3950Ultra, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1251, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Mini +", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1256, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Mini", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x125A, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Mini", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1263, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Plus NK", sensor: SensorType::Paw3950Ultra, features: 0x0008037A },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1264, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Pro Max 2.0 NK", sensor: SensorType::Paw3950Ultra, features: 0x0008037B },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1266, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK PHANTOM EXTREME", sensor: SensorType::Paw3955Master, features: 0x000002FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1268, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Mini", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1269, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Mini +", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x126C, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2 Plus NK", sensor: SensorType::Paw3950Ultra, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x126D, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2 Pro Max", sensor: SensorType::Paw3950Ultra, features: 0x000003F5 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x126E, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 Ultra Max 2.0", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x126F, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 ULTRA MAX 2.0", sensor: SensorType::Paw3950Ultra, features: 0x000803FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1270, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Ultra Max 2.0 Tri-Mode", sensor: SensorType::Paw3950Ultra, features: 0x000803FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1271, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE R1", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1272, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE R1 PRO", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1273, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE R1 PRO MAX", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1274, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 Ultra Max 2.0", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1278, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse 8k dongle-L", sensor: SensorType::Paw3395, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1279, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse 8k NANO dongle-L", sensor: SensorType::Paw3395, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x127A, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse 8k NANO dongle-L", sensor: SensorType::Paw3395, features: 0x000403FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x127B, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE V3 PRO Max", sensor: SensorType::Core26k, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x127C, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 Air +", sensor: SensorType::Paw3955Master, features: 0x000012FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x127E, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Ultimate +", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x127F, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Air +", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1282, usage_page: 0xFF02, protocol: MouseProtocol::Waizowl, is_dongle: false, name: "ATK Duckbill ELITE", sensor: SensorType::Paw3955Master, features: 0x0000037B },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1283, usage_page: 0xFF02, protocol: MouseProtocol::Waizowl, is_dongle: true, name: "Wireless mouse 8k dongle-U", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1285, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 EXTREME 2.0 +", sensor: SensorType::Paw3955Master, features: 0x000012FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1286, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 Ultimate 2.0 +", sensor: SensorType::Paw3955Master, features: 0x000012FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1287, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Ultimate +", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1288, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Air +", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1289, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK ZERO EX +", sensor: SensorType::Paw3955Master, features: 0x000012FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x128A, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Ghost EXTREME +", sensor: SensorType::Paw3955Master, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x128B, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Ghost Ultimate +", sensor: SensorType::Paw3955Master, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x128C, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2 Ultimate 2.0 +", sensor: SensorType::Paw3955Master, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x128D, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK U2 Mini 2.0 +", sensor: SensorType::Paw3955Master, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x128E, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Mini +", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x128F, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 ULTRA MAX 2.0 +", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1290, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k dongle-M1", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1291, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k NANO dongle-M1", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1292, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Ultimate +", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1293, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Air +", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1296, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK PHANTOM ULTIMATE", sensor: SensorType::Paw3955Master, features: 0x000012FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1299, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK X1 SE Nearlink", sensor: SensorType::Paw3395Se, features: 0x00080374 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x129A, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE R1 PRO MAX 2.0 NK", sensor: SensorType::Paw3950Ultra, features: 0x00080374 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x129B, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 V3 EXTREME +", sensor: SensorType::Paw3955Master, features: 0x000012FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x129C, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 Ultimate 2.0 +", sensor: SensorType::Paw3955Master, features: 0x000012FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x129D, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 V3 LEVIATAN +", sensor: SensorType::Paw3955Master, features: 0x000012FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x129E, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK ZERO +", sensor: SensorType::Paw3955Master, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12A2, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 Air +", sensor: SensorType::Paw3955Master, features: 0x000012FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12A3, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3950Ultra, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12A7, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 V3 ULTIMATE +", sensor: SensorType::Paw3955Master, features: 0x000012FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12A8, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 V3 ULTIMATE +", sensor: SensorType::Paw3955Master, features: 0x00001AFB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12A9, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 V3 ULTIMATE +", sensor: SensorType::Paw3955Master, features: 0x000012FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12AB, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 NB ULTRA +", sensor: SensorType::Paw3955Master, features: 0x000003BB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12AF, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Y9 Ultimate +", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12AF, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k NANO dongle-L", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12B0, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK Z1 Ultimate 2.0 +", sensor: SensorType::Paw3955Master, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12B1, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE R2 SE NK", sensor: SensorType::Paw3315, features: 0x00000374 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12B3, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Ultimate Silent", sensor: SensorType::Paw3955Master, features: 0x000013FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12B4, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 Ultimate 2.0 Silent", sensor: SensorType::Paw3955Master, features: 0x000012FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12BF, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE R1SE+ Silent", sensor: SensorType::Paw3395Se, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12C6, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Wireless Charging", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12CC, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse 8k dongle-H", sensor: SensorType::Paw3395, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12CD, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k NANO dongle-M1", sensor: SensorType::Paw3950Ultra, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12CE, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK PHANTOM ULTIMATE", sensor: SensorType::Paw3955Master, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12D0, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 NB ULTRA", sensor: SensorType::Paw3950Ultra, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12D1, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse -8K TOWER dongle", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12D2, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE V3 NK", sensor: SensorType::Paw3315, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12D7, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "Flow 7", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12D8, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3955Master, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12D9, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK X1 ULTIMATE 2.0+", sensor: SensorType::Paw3955Master, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12DA, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "ATK Wireless Charging dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12DC, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE R1 SE+", sensor: SensorType::Core26k, features: 0x00080374 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12DE, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK X1 Ultra Max 2.0 + Tri-Mode", sensor: SensorType::Paw3955Master, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12E1, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3950Ultra, features: 0x0000037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12E3, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK U2 Plus NK", sensor: SensorType::Paw3950Ultra, features: 0x0008037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12E9, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse 8k NANO dongle-M", sensor: SensorType::Paw3395, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12EA, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k dongle-G", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12EC, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK X1 Air+", sensor: SensorType::Paw3955Master, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12F1, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Ultimate +", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12F5, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k dongle-M1", sensor: SensorType::Paw3950Ultra, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12F7, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK ARC 01 ULTIMATE+", sensor: SensorType::Paw3955Master, features: 0x000043FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12F9, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3955Master, features: 0x000043FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12FA, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 V3 ULTIMATE", sensor: SensorType::Paw3950Ultra, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12FB, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3955Master, features: 0x00000BFF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x12FF, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 Ultra Max 2.0", sensor: SensorType::Paw3950Dm, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1300, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Plus NK", sensor: SensorType::Paw3950Dm, features: 0x0008037A },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1301, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Pro Max 2.0 NK", sensor: SensorType::Paw3950Dm, features: 0x0008037B },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1302, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k dongle-O", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1303, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "Wireless mouse 8k dongle-M", sensor: SensorType::Paw3395, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1304, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK F1 V3 ULTIMATE+", sensor: SensorType::Paw3955Master, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1305, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 3.0 NK", sensor: SensorType::Core26k, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1306, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE V3 PRO NK", sensor: SensorType::Core26k, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1307, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK F1 V3 ULTRA MAX", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1308, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK F1 V3 ULTIMATE+", sensor: SensorType::Paw3955Master, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x130B, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3955Master, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x130E, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK X1 SE NK", sensor: SensorType::Core26k, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x130F, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 SE 3.0 NK", sensor: SensorType::Paw3315, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1310, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE R1 S NK", sensor: SensorType::Paw3315, features: 0x00080374 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1311, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE R1 NK", sensor: SensorType::Core26k, features: 0x00080374 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1312, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK PHANTOM ULTIMATE", sensor: SensorType::Paw3955Master, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1314, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Ultimate", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1315, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k NANO dongle-M1", sensor: SensorType::Paw3950Ultra, features: 0x000403FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1316, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x131A, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 S NK", sensor: SensorType::Paw3950Ultra, features: 0x0008037F },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1324, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1325, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1326, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x132A, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK F1 V3 PIKACHU Edition", sensor: SensorType::Paw3955Master, features: 0x000012FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x132B, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "MAD R+", sensor: SensorType::Paw3950Ultra, features: 0x000002FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1331, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK ZERO + GENGAR EDITION", sensor: SensorType::Paw3955Master, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1332, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k dongle-G", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1337, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Plus 3.0 NK", sensor: SensorType::Paw3950Ultra, features: 0x0008037B },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1338, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Pro Max 3.0 NK", sensor: SensorType::Paw3950Ultra, features: 0x0000037B },
    UsbDeviceEntry { vid: 0x373B, pid: 0x133B, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 Mini SPRIGATITO Edition", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x133C, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x133D, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x133E, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k NANO dongle-A1", sensor: SensorType::Paw3950Ultra, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x133F, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "NK mouse NANO dongle", sensor: SensorType::Paw3950Ultra, features: 0x000403FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1340, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK A9 MAG", sensor: SensorType::Paw3955Master, features: 0x000003CB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1341, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "ATK X1 MAG", sensor: SensorType::Paw3955Master, features: 0x000003CB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1342, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: true, name: "ATK Wireless Charging-S dongle", sensor: SensorType::Paw3395, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1343, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Air", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1344, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK F1 V3 ULTIMATE", sensor: SensorType::Paw3950Ultra, features: 0x0000037B },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1345, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK F1 V3 ULTIMATE+", sensor: SensorType::Paw3955Master, features: 0x0000027B },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1346, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k dongle-M2", sensor: SensorType::Paw3950Ultra, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1347, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k NANO dongle-M1", sensor: SensorType::Paw3950Ultra, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1348, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k NANO dongle-M1", sensor: SensorType::Paw3950Ultra, features: 0x000403FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x134B, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k dongle", sensor: SensorType::Paw3950Ultra, features: 0x000203FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x134C, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3950Ultra, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x134D, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 SE 3.0 NK", sensor: SensorType::Paw3315, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x134E, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 3.0 NK", sensor: SensorType::Core26k, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x134F, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Plus 3.0 NK", sensor: SensorType::Paw3950Ultra, features: 0x0008037B },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1350, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK A9 Pro Max 3.0 NK", sensor: SensorType::Paw3950Ultra, features: 0x0000037B },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1357, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1358, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE R1SE+", sensor: SensorType::Core26k, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1359, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "VXE R1SE+ Silent", sensor: SensorType::Core26k, features: 0x000003F7 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x135A, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x135B, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE R1 S NK", sensor: SensorType::Paw3315, features: 0x00080374 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x135C, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE R1 NK", sensor: SensorType::Core26k, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x135D, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE V3 NK", sensor: SensorType::Paw3315, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x135E, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Core26k, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1363, usage_page: 0xFF04, protocol: MouseProtocol::Compx, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3955Master, features: 0x000043FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1366, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE V3 Silent NK", sensor: SensorType::Paw3315, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1367, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE V3 Pro Silent NK", sensor: SensorType::Core26k, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1368, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "VXE R1 SE+", sensor: SensorType::Core26k, features: 0x00080370 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1369, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Core26k, features: 0x00080374 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1371, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3955Master, features: 0x000003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1372, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK Flux 9", sensor: SensorType::Paw3955Master, features: 0x002001FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1374, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3955Master, features: 0x001003FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1375, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: true, name: "Wireless mouse 8k dongle-O", sensor: SensorType::Paw3950Ultra, features: 0x000003FF },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1376, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK X1 V3 SE NK", sensor: SensorType::Core26k, features: 0x00080374 },
    UsbDeviceEntry { vid: 0x373B, pid: 0x137E, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "ATK PHANTOM ULTIMATE", sensor: SensorType::Paw3955Master, features: 0x000002FB },
    UsbDeviceEntry { vid: 0x373B, pid: 0x1385, usage_page: 0xFF05, protocol: MouseProtocol::BitMouse, is_dongle: false, name: "Mouse", sensor: SensorType::Paw3955Master, features: 0x000003FB },
];
