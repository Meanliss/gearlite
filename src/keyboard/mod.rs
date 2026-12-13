//! Unified Keyboard Architecture:
//! - Full QMK / VIA v12 driver (live for custom QMK boards like Salane Okayu)
//! - Modular Hall Effect (HE) layer supporting both:
//!     1) QMK-HE via VIA Custom Channels (0x07 / 0x08)
//!     2) Sparklink / VGN HE protocol (0x04 Performance / 0x06 HigherKey)

pub mod keycodes;
pub mod qmk_via;
pub mod sparklink_he;

use serde::{Deserialize, Serialize};

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardProtocolKind {
    None,
    QmkVia,
    QmkViaHallEffect,
    SparklinkHe,
}

#[allow(dead_code)]
impl KeyboardProtocolKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "Not Connected",
            Self::QmkVia => "QMK / VIA (Mechanical)",
            Self::QmkViaHallEffect => "QMK / VIA + Hall Effect",
            Self::SparklinkHe => "Sparklink / VGN Hall Effect",
        }
    }
}

/// Standardized Hall Effect (Magnetic Switch) parameters shared across
/// QMK-HE and Sparklink/VGN HE backends.
#[allow(dead_code)]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HeKeyConfig {
    /// Actuation travel distance in mm (0.1 .. 4.0)
    pub actuation_mm: f32,
    /// Rapid Trigger enabled on this key
    pub rapid_trigger: bool,
    /// Rapid Trigger press sensitivity in mm (0.05 .. 2.0)
    pub rt_press_mm: f32,
    /// Rapid Trigger release sensitivity in mm (0.05 .. 2.0)
    pub rt_release_mm: f32,
    /// Continuous Rapid Trigger (reset only at top deadzone)
    pub continuous_rt: bool,
    /// Top & bottom deadzones in mm
    pub top_deadzone_mm: f32,
    pub bottom_deadzone_mm: f32,
}

impl Default for HeKeyConfig {
    fn default() -> Self {
        Self {
            actuation_mm: 1.5,
            rapid_trigger: true,
            rt_press_mm: 0.2,
            rt_release_mm: 0.2,
            continuous_rt: true,
            top_deadzone_mm: 0.1,
            bottom_deadzone_mm: 0.1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SocdPair {
    pub key_a: String,
    pub key_b: String,
    /// 0 = Last Input Priority (Snap Tap), 1 = Neutral, 2 = Key A Priority
    pub mode: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeProfileConfig {
    pub global_actuation_mm: f32,
    pub global_rt_enabled: bool,
    pub global_rt_press_mm: f32,
    pub global_rt_release_mm: f32,
    pub top_deadzone_mm: f32,
    pub bottom_deadzone_mm: f32,
    pub polling_rate_hz: u32,
    pub socd_pairs: Vec<SocdPair>,
    /// Optional VIA custom channel ID for QMK-HE keyboards (default 0x0A or user-configured)
    pub qmk_he_channel: u8,
}

impl Default for HeProfileConfig {
    fn default() -> Self {
        Self {
            global_actuation_mm: 1.2,
            global_rt_enabled: true,
            global_rt_press_mm: 0.15,
            global_rt_release_mm: 0.15,
            top_deadzone_mm: 0.1,
            bottom_deadzone_mm: 0.1,
            polling_rate_hz: 8000,
            socd_pairs: vec![SocdPair {
                key_a: "A".into(),
                key_b: "D".into(),
                mode: 0,
            }],
            qmk_he_channel: 0x0A,
        }
    }
}
