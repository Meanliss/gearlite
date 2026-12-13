//! Sparklink / VGN Hall Effect (Magnetic Switch) Keyboard Driver
//! Protocol derived from @sparklinkplayjoy/protocol-keyboard-v2 in VGN VHUB.
//! Ready to auto-detect VGN / ATK / Sparklink HE keyboards (Neon75 HE, Neon68 Extreme,
//! Flash68, etc.) the moment one is plugged in.

use crate::win_hid::{HidApi, HidDevice};

use super::HeProfileConfig;

/// Known Sparklink / VGN Hall Effect keyboard Vendor IDs
#[allow(dead_code)]
pub const SPARKLINK_VIDS: &[u16] = &[
    0x391D, // VGN (14621): Neon68 Extreme, Flash68, Neon75 Air
    0x3151, // Rongyuan/Sparklink (12625): Neon75 HE
    0x1CA6, // Sparklink Extreme (7334): Neon75 Extreme
];

#[repr(u8)]
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub enum SparklinkProtocol {
    Device = 0x01,
    Global = 0x02,
    LayoutAndKey = 0x03,
    Performance = 0x04,
    Lighting = 0x05,
    HigherKey = 0x06,
    Macro = 0x07,
}

#[derive(Clone, Debug, Default)]
pub struct SparklinkHeState {
    pub connected: bool,
    pub product_name: String,
    pub vid: u16,
    pub pid: u16,
    pub profile: HeProfileConfig,
}

pub struct SparklinkHeDriver {
    device: Option<HidDevice>,
    pub state: SparklinkHeState,
}

impl SparklinkHeDriver {
    pub fn new() -> Self {
        Self {
            device: None,
            state: SparklinkHeState::default(),
        }
    }

    pub fn connect(&mut self, api: &HidApi) -> Result<bool, String> {
        self.device = None;
        self.state.connected = false;

        let candidate = api.device_list().find(|d| {
            let vid = d.vendor_id();
            let pid = d.product_id();
            // Exclude VGN mice (PID 0x1000..0x10FF on 0x391D, or 0x3554)
            let is_he_kb = (vid == 0x391D && (0x2000..=0x2AFF).contains(&pid))
                || vid == 0x3151
                || vid == 0x1CA6;
            is_he_kb && d.usage_page() >= 0xFF00 && d.usage_page() != 0xFF60 && d.output_report_len >= 65
        });

        let Some(info) = candidate else {
            self.state = SparklinkHeState::default();
            return Ok(false);
        };

        let dev = api
            .open_path(info.path())
            .map_err(|e| format!("Failed to open Sparklink HE keyboard: {e}"))?;

        self.device = Some(dev);
        self.state.connected = true;
        self.state.vid = info.vendor_id();
        self.state.pid = info.product_id();
        self.state.product_name = info
            .product_string()
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("Sparklink HE ({:04X}:{:04X})", self.state.vid, self.state.pid));

        Ok(true)
    }

    /// Build a Sparklink v2 64-byte HID command packet.
    fn send_sparklink_cmd(&self, proto: SparklinkProtocol, sub: u8, payload: &[u8]) -> Result<[u8; 64], String> {
        let dev = self
            .device
            .as_ref()
            .ok_or_else(|| "No Sparklink HE keyboard connected".to_string())?;

        let mut pkt = [0u8; 65];
        pkt[0] = 0x00; // Report ID
        pkt[1] = 0x55; // Sparklink v2 SOF header
        pkt[2] = proto as u8;
        pkt[3] = sub;
        let len = payload.len().min(58);
        pkt[4] = len as u8;
        pkt[5..5 + len].copy_from_slice(&payload[..len]);

        // Simple XOR/sum checksum at tail
        let sum = pkt[1..64].iter().fold(0u8, |a, &b| a.wrapping_add(b));
        pkt[64] = sum;

        dev.write(&pkt)
            .map_err(|e| format!("Sparklink write failed: {e}"))?;

        let mut resp = [0u8; 64];
        let n = dev
            .read_timeout(&mut resp, 200)
            .map_err(|e| format!("Sparklink read failed: {e}"))?;
        if n == 0 {
            return Err("Timeout waiting for Sparklink HE keyboard reply".into());
        }
        Ok(resp)
    }

    pub fn apply_global_performance(&mut self, cfg: &HeProfileConfig) -> Result<(), String> {
        // Pack actuation (0.01mm units), RT press/release (0.01mm units), deadzones
        let act = (cfg.global_actuation_mm * 100.0).round() as u16;
        let rt_p = (cfg.global_rt_press_mm * 100.0).round() as u16;
        let rt_r = (cfg.global_rt_release_mm * 100.0).round() as u16;
        let dz_t = (cfg.top_deadzone_mm * 100.0).round() as u16;
        let dz_b = (cfg.bottom_deadzone_mm * 100.0).round() as u16;

        let payload = [
            0x02, // PerformanceType::SetPerformance
            cfg.global_rt_enabled as u8,
            (act >> 8) as u8,
            (act & 0xFF) as u8,
            (rt_p >> 8) as u8,
            (rt_p & 0xFF) as u8,
            (rt_r >> 8) as u8,
            (rt_r & 0xFF) as u8,
            (dz_t >> 8) as u8,
            (dz_t & 0xFF) as u8,
            (dz_b >> 8) as u8,
            (dz_b & 0xFF) as u8,
        ];
        self.send_sparklink_cmd(SparklinkProtocol::Performance, 0x02, &payload)?;
        self.state.profile = cfg.clone();
        Ok(())
    }

    pub fn start_calibration(&self) -> Result<(), String> {
        // PerformanceType::AxisData (0x03), AxisDataType::Calibrate (0x02)
        self.send_sparklink_cmd(SparklinkProtocol::Performance, 0x03, &[0x02, 0x01])?;
        Ok(())
    }
}
