//! Unified VGN / VXE / ATK mouse HID driver.
//!
//! Automatically detects and drives all 5 ATK HUB V3 / VHUB mouse protocols:
//! - **Compx / JmServe** (`0x3554`, `0x373B`, `0x391D`, UsagePage `0xFF02` / `0xFF04`)
//! - **BitMouse / NearLink** (`0x373B`, UsagePage `0xFF05`)
//! - **Holtek** (`0x373B`, UsagePage `0xFF10`)
//! - **HeChi** (`0x373B`, UsagePage `0xFFA0`)
//! - **Waizowl** (`0x373B`, PID `0x1282` / `0x1283`, UsagePage `0xFF02`)

pub mod battery;
pub mod bitmouse;
pub mod catalog;
pub mod compx;
pub mod hechi;
pub mod holtek;
pub mod types;
pub mod vgn;
pub mod waizowl;

pub use catalog::{MouseProtocol, SensorType};
pub use types::{
    status, MacroRepeatMode, MouseButtonFn, MouseMacro, MouseMacroStep, MouseState,
};

use crate::win_hid::{HidApi, HidDeviceInfo};
use battery::BatteryEstimator;
use bitmouse::BitMouseDriver;
use compx::CompxDriver;
use hechi::HeChiDriver;
use holtek::HoltekDriver;
use waizowl::WaizowlDriver;

enum Backend {
    None,
    Compx(CompxDriver),
    BitMouse(BitMouseDriver),
    Holtek(HoltekDriver),
    HeChi(HeChiDriver),
    Waizowl(WaizowlDriver),
}

pub struct MouseDriver {
    backend: Backend,
    pub state: MouseState,
    /// Battery smoothing state (Compx voltage curve). Moved between short-lived tray drivers.
    pub battery_model: BatteryEstimator,
}

/// Every supported mouse interface plugged in right now, cable before receiver.
///
/// A mouse with a 2.4 GHz receiver shows up twice while its cable is plugged in: once under
/// its own USB ID (the cable) and once behind the receiver, which then reports the mouse as
/// offline. VHUB lists these as two separate devices; GearLite picks the one that answers.
fn candidates(api: &HidApi) -> Vec<(&HidDeviceInfo, MouseProtocol, bool)> {
    let mut list: Vec<_> = api
        .device_list()
        .filter_map(|info| {
            let proto = catalog::detect_protocol(info)?;
            let is_dongle = catalog::lookup_usb(info.vendor_id(), info.product_id(), info.usage_page())
                .map(|m| m.is_dongle)
                .unwrap_or(false);
            Some((info, proto, is_dongle))
        })
        .collect();
    // Stable sort: keeps enumeration order inside each group.
    list.sort_by_key(|c| c.2);
    list
}

/// Compatibility alias for callers using the original GearLite name.
pub type VgnMouseDriver = MouseDriver;

impl MouseDriver {
    pub fn new() -> Self {
        Self {
            backend: Backend::None,
            state: MouseState::default(),
            battery_model: BatteryEstimator::default(),
        }
    }

    fn open_candidate(&mut self, api: &HidApi) -> Result<bool, String> {
        self.backend = Backend::None;
        self.state = MouseState::default();

        let list = candidates(api);
        if list.is_empty() {
            return Ok(false);
        }
        // Use the first interface whose mouse answers. Only Compx (VGN / VXE JmServe) has a
        // cheap "is the mouse there?" query; other protocols keep the first match.
        let mut last_err = None;
        for &(info, proto, _) in &list {
            if let Err(e) = self.open_info(api, info, proto) {
                last_err = Some(e);
                continue;
            }
            if proto != MouseProtocol::Compx || list.len() == 1 {
                return Ok(true);
            }
            if matches!(self.probe_online(), Ok(true)) {
                return Ok(true);
            }
        }
        // Nobody answered (e.g. the mouse is asleep): wait on the first interface that opens,
        // normally the receiver, and wake up when the mouse does.
        for &(info, proto, _) in &list {
            match self.open_info(api, info, proto) {
                Ok(()) => return Ok(true),
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or_else(|| "No usable mouse interface".into()))
    }

    /// True when another USB device of a supported mouse is plugged in — for example the
    /// cable was just connected while GearLite talks to the receiver. Compared by VID/PID so
    /// that several HID collections of the same receiver don't count as "another one".
    pub fn other_interface_present(&self, api: &HidApi) -> bool {
        let current = (self.state.vid, self.state.pid);
        candidates(api)
            .iter()
            .any(|(info, _, _)| (info.vendor_id(), info.product_id()) != current)
    }

    /// True when any supported mouse interface is plugged in.
    pub fn any_present(api: &HidApi) -> bool {
        !candidates(api).is_empty()
    }

    /// A VGN mouse that is plugged in but speaks a protocol GearLite doesn't know yet.
    pub fn unsupported_present(api: &HidApi) -> Option<&'static str> {
        api.device_list().find_map(vgn::unsupported_name)
    }

    /// Whether this mouse can store key combinations and macros for its buttons.
    pub fn supports_shortcuts(&self) -> bool {
        matches!(self.state.protocol, MouseProtocol::Compx | MouseProtocol::BitMouse)
    }

    /// Whether the interface in use is a 2.4 GHz receiver.
    pub fn on_receiver(&self) -> bool {
        self.state.is_dongle
    }

    fn open_info(&mut self, api: &HidApi, info: &HidDeviceInfo, proto: MouseProtocol) -> Result<(), String> {
        self.backend = Backend::None;
        self.state = MouseState::default();

        let vid = info.vendor_id();
        let pid = info.product_id();
        let up = info.usage_page();
        let usb_meta = catalog::lookup_usb(vid, pid, up);
        let is_dongle = usb_meta.map(|m| m.is_dongle).unwrap_or(false);

        let product = usb_meta
            .filter(|m| !m.name.is_empty() && !m.is_dongle)
            .map(|m| m.name.to_string())
            .or_else(|| info.product_string().map(|s| s.to_string()))
            .or_else(|| usb_meta.filter(|m| !m.name.is_empty()).map(|m| m.name.to_string()))
            .unwrap_or_else(|| format!("ATK / VGN Mouse ({vid:04X}:{pid:04X})"));

        let dev = api
            .open_path(info.path())
            .map_err(|e| format!("Failed to open {} mouse HID: {e}", proto.name()))?;

        self.state.connected = true;
        self.state.protocol = proto;
        self.state.is_dongle = is_dongle;
        // A receiver means a wireless link by definition; a mouse that shows up under its
        // own USB ID is on its cable.
        self.state.is_wired = !is_dongle;
        if let Some(meta) = usb_meta.filter(|m| m.is_dongle) {
            self.state.receiver_name = meta.name.to_string();
        }
        self.state.vid = vid;
        self.state.pid = pid;
        self.state.product_name = product;
        if let Some(meta) = usb_meta {
            self.state.sensor = meta.sensor;
            self.state.features = meta.features;
        }

        self.backend = match proto {
            MouseProtocol::Compx => Backend::Compx(CompxDriver::new(dev)),
            MouseProtocol::BitMouse => Backend::BitMouse(BitMouseDriver::new(dev, is_dongle)),
            MouseProtocol::Holtek => Backend::Holtek(HoltekDriver::new(dev)),
            MouseProtocol::HeChi => Backend::HeChi(HeChiDriver::new(dev)),
            MouseProtocol::Waizowl => Backend::Waizowl(WaizowlDriver::new(dev)),
        };
        Ok(())
    }

    pub fn disconnect(&mut self) {
        self.backend = Backend::None;
        self.state = MouseState::default();
        self.battery_model.reset();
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

    /// Lightweight connection for the background tray daemon (~2–5 HID packets, ~2 MB RAM).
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

    pub fn refresh_tray_summary(&mut self) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Ok(()),
            Backend::Compx(d) => d.refresh_tray_summary(&mut self.state, &mut self.battery_model),
            Backend::BitMouse(d) => d.refresh_tray_summary(&mut self.state),
            Backend::Holtek(d) => d.refresh_tray_summary(&mut self.state),
            Backend::HeChi(d) => d.refresh_tray_summary(&mut self.state),
            Backend::Waizowl(d) => d.refresh_tray_summary(&mut self.state),
        }
    }

    pub fn probe_online(&mut self) -> Result<bool, String> {
        match &mut self.backend {
            Backend::None => Ok(false),
            Backend::Compx(d) => d.probe_online(&mut self.state, &mut self.battery_model),
            Backend::BitMouse(d) => d.probe_online(&mut self.state),
            Backend::Holtek(d) => d.probe_online(&mut self.state),
            Backend::HeChi(d) => d.probe_online(&mut self.state),
            Backend::Waizowl(d) => d.probe_online(&mut self.state),
        }
    }

    pub fn poll_status(&mut self) -> Result<u8, String> {
        match &mut self.backend {
            Backend::Compx(d) => d.poll_status(&mut self.state, &mut self.battery_model),
            Backend::BitMouse(d) => d.poll_status(&mut self.state),
            _ => Ok(0),
        }
    }

    pub fn refresh_battery(&mut self) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Ok(()),
            Backend::Compx(d) => d.refresh_battery(&mut self.state, &mut self.battery_model),
            Backend::BitMouse(d) => d.refresh_battery(&mut self.state),
            Backend::Holtek(d) => d.refresh_battery(&mut self.state),
            Backend::HeChi(d) => d.refresh_battery(&mut self.state),
            Backend::Waizowl(d) => d.refresh_battery(&mut self.state),
        }
    }

    pub fn refresh_all(&mut self) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Ok(()),
            Backend::Compx(d) => d.refresh_all(&mut self.state, &mut self.battery_model),
            Backend::BitMouse(d) => d.refresh_all(&mut self.state),
            Backend::Holtek(d) => d.refresh_all(&mut self.state),
            Backend::HeChi(d) => d.refresh_all(&mut self.state),
            Backend::Waizowl(d) => d.refresh_all(&mut self.state),
        }
    }

    // === Unified Setters ===

    pub fn set_report_rate(&mut self, hz: u32) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_report_rate(hz, &mut self.state),
            Backend::BitMouse(d) => d.set_report_rate(hz, &mut self.state),
            Backend::Holtek(d) => d.set_report_rate(hz, &mut self.state),
            Backend::HeChi(d) => d.set_report_rate(hz, &mut self.state),
            Backend::Waizowl(d) => d.set_report_rate(hz, &mut self.state),
        }
    }

    pub fn set_current_dpi_stage(&mut self, stage: u8) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_current_dpi_stage(stage, &mut self.state),
            Backend::BitMouse(d) => d.set_current_dpi_stage(stage, &mut self.state),
            Backend::Holtek(d) => d.set_current_dpi_stage(stage, &mut self.state),
            Backend::HeChi(d) => d.set_current_dpi_stage(stage, &mut self.state),
            Backend::Waizowl(d) => d.set_current_dpi_stage(stage, &mut self.state),
        }
    }

    pub fn set_max_dpi_stages(&mut self, count: u8) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_max_dpi_stages(count, &mut self.state),
            Backend::BitMouse(d) => d.set_max_dpi_stages(count, &mut self.state),
            Backend::Holtek(d) => d.set_max_dpi_stages(count, &mut self.state),
            Backend::HeChi(d) => d.set_max_dpi_stages(count, &mut self.state),
            Backend::Waizowl(d) => d.set_max_dpi_stages(count, &mut self.state),
        }
    }

    pub fn set_dpi_xy(&mut self, index: usize, dpi_x: u32, dpi_y: u32) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_dpi_xy(index, dpi_x, dpi_y, &mut self.state),
            Backend::BitMouse(d) => d.set_dpi_xy(index, dpi_x, dpi_y, &mut self.state),
            Backend::Holtek(d) => d.set_dpi_xy(index, dpi_x, dpi_y, &mut self.state),
            Backend::HeChi(d) => d.set_dpi_xy(index, dpi_x, dpi_y, &mut self.state),
            Backend::Waizowl(d) => d.set_dpi_xy(index, dpi_x, dpi_y, &mut self.state),
        }
    }

    pub fn set_dpi_color(&mut self, index: usize, rgb: [u8; 3]) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_dpi_color(index, rgb, &mut self.state),
            Backend::BitMouse(d) => d.set_dpi_color(index, rgb, &mut self.state),
            Backend::Holtek(d) => d.set_dpi_color(index, rgb, &mut self.state),
            Backend::HeChi(d) => d.set_dpi_color(index, rgb, &mut self.state),
            Backend::Waizowl(d) => d.set_dpi_color(index, rgb, &mut self.state),
        }
    }

    pub fn set_dpi_led(&mut self, mode: u8, brightness: u8, speed: u8) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_dpi_led(mode, brightness, speed, &mut self.state),
            Backend::BitMouse(d) => d.set_dpi_led(mode, brightness, speed, &mut self.state),
            Backend::Holtek(d) => d.set_dpi_led(mode, brightness, speed, &mut self.state),
            _ => Err("DPI LED control is not supported on this mouse".into()),
        }
    }

    pub fn set_dongle_led(&mut self, mode: u8, color: [u8; 3], brightness: u8, speed: u8, sleep_idx: u8) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_dongle_led(mode, color, brightness, speed, sleep_idx, &mut self.state),
            Backend::BitMouse(d) => d.set_dongle_led(mode, color, brightness, speed, sleep_idx, &mut self.state),
            Backend::Holtek(d) => d.set_dongle_led(mode, brightness, speed, &mut self.state),
            Backend::Waizowl(d) => d.set_dongle_led(mode, color, brightness, speed, &mut self.state),
            _ => Err("Dongle LED control is not supported on this receiver".into()),
        }
    }

    pub fn set_decoration_led(&mut self, mode: u8, color: [u8; 3], brightness: u8, speed: u8) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.set_decoration_led(mode, color, brightness, speed, &mut self.state),
            _ => Err("Decoration LED is not supported on this mouse".into()),
        }
    }

    pub fn set_lod(&mut self, lod: u8) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_lod(lod, &mut self.state),
            Backend::BitMouse(d) => d.set_lod(lod, &mut self.state),
            Backend::Holtek(d) => d.set_lod(lod, &mut self.state),
            Backend::HeChi(d) => d.set_lod(lod, &mut self.state),
            Backend::Waizowl(d) => d.set_lod(lod, &mut self.state),
        }
    }

    pub fn set_debounce(&mut self, ms: u8) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_debounce(ms, &mut self.state),
            Backend::BitMouse(d) => d.set_debounce(ms, &mut self.state),
            Backend::Holtek(d) => d.set_debounce(ms, &mut self.state),
            Backend::HeChi(d) => d.set_debounce(ms, &mut self.state),
            Backend::Waizowl(d) => d.set_debounce(ms, &mut self.state),
        }
    }

    pub fn set_motion_sync(&mut self, on: bool) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_motion_sync(on, &mut self.state),
            Backend::BitMouse(d) => d.set_motion_sync(on, &mut self.state),
            Backend::Holtek(d) => d.set_motion_sync(on, &mut self.state),
            Backend::HeChi(d) => d.set_motion_sync(on, &mut self.state),
            Backend::Waizowl(d) => d.set_motion_sync(on, &mut self.state),
        }
    }

    pub fn set_angle_snapping(&mut self, on: bool) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_angle_snapping(on, &mut self.state),
            Backend::BitMouse(d) => d.set_angle_snapping(on, &mut self.state),
            Backend::Holtek(d) => d.set_angle_snapping(on, &mut self.state),
            Backend::HeChi(d) => d.set_angle_snapping(on, &mut self.state),
            Backend::Waizowl(d) => d.set_angle_snapping(on, &mut self.state),
        }
    }

    pub fn set_ripple_control(&mut self, on: bool) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_ripple_control(on, &mut self.state),
            Backend::BitMouse(d) => d.set_ripple_control(on, &mut self.state),
            Backend::Holtek(d) => d.set_ripple_control(on, &mut self.state),
            Backend::HeChi(d) => d.set_ripple_control(on, &mut self.state),
            Backend::Waizowl(d) => d.set_ripple_control(on, &mut self.state),
        }
    }

    pub fn set_sleep_time_secs(&mut self, secs: u16) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_sleep_time_secs(secs, &mut self.state),
            Backend::BitMouse(d) => d.set_sleep_time_secs(secs, &mut self.state),
            Backend::Holtek(d) => d.set_sleep_time_secs(secs, &mut self.state),
            Backend::HeChi(d) => d.set_sleep_time_secs(secs, &mut self.state),
            Backend::Waizowl(d) => d.set_sleep_time_secs(secs, &mut self.state),
        }
    }

    pub fn set_sensor_mode(&mut self, mode: u8) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_sensor_mode(mode, &mut self.state),
            Backend::BitMouse(d) => d.set_sensor_mode(mode, &mut self.state),
            Backend::Holtek(d) => d.set_sensor_mode(mode, &mut self.state),
            Backend::HeChi(d) => d.set_sensor_mode(mode, &mut self.state),
            Backend::Waizowl(d) => d.set_sensor_mode(mode, &mut self.state),
        }
    }

    pub fn set_performance_state(&mut self, on: bool) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.set_performance_state(on, &mut self.state),
            _ => Err("Competitive timer is not supported on this mouse".into()),
        }
    }

    pub fn set_performance_minutes(&mut self, mins: u8) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.set_performance_minutes(mins, &mut self.state),
            _ => Err("Competitive timer is not supported on this mouse".into()),
        }
    }

    pub fn set_fps_20k(&mut self, on: bool) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.set_fps_20k(on, &mut self.state),
            _ => Err("20K FPS toggle is not supported on this mouse".into()),
        }
    }

    pub fn set_angle_tune(&mut self, enabled: bool, deg: i8) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_angle_tune(enabled, deg, &mut self.state),
            Backend::BitMouse(d) => d.set_angle_tune(enabled, deg, &mut self.state),
            Backend::Holtek(d) => d.set_angle_tune(enabled, deg, &mut self.state),
            Backend::HeChi(d) => d.set_angle_tune(enabled, deg, &mut self.state),
            Backend::Waizowl(d) => d.set_angle_tune(enabled, deg, &mut self.state),
        }
    }

    pub fn set_long_range_mode(&mut self, on: bool) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_long_range_mode(on, &mut self.state),
            Backend::BitMouse(d) => d.set_long_range_mode(on, &mut self.state),
            Backend::Holtek(d) => d.set_long_range_mode(on, &mut self.state),
            Backend::HeChi(d) => d.set_long_range_mode(on, &mut self.state),
            _ => Err("Long-range wireless mode is not supported on this mouse".into()),
        }
    }

    pub fn set_dpi_toggle_enabled(&mut self, on: bool) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.set_dpi_toggle_enabled(on, &mut self.state),
            Backend::BitMouse(d) => d.set_dpi_toggle_enabled(on, &mut self.state),
            _ => Err("DPI button toggle is not supported on this mouse".into()),
        }
    }

    pub fn set_fast_trigger(&mut self, left_on: bool, right_on: bool, left_ms: u8, right_ms: u8) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.set_fast_trigger(left_on, right_on, left_ms, right_ms, &mut self.state),
            _ => Err("Fast Trigger is not supported on this mouse".into()),
        }
    }

    pub fn set_bhop(&mut self, enabled: bool, time_ms: u16) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.set_bhop(enabled, time_ms, &mut self.state),
            Backend::BitMouse(d) => d.set_bhop(enabled, time_ms, &mut self.state),
            Backend::Waizowl(d) => d.set_bhop(enabled, time_ms, &mut self.state),
            _ => Err("Bhop anti-bounce is not supported on this mouse".into()),
        }
    }

    pub fn set_rolling_delay(&mut self, delay: u8) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.set_rolling_delay(delay, &mut self.state),
            _ => Err("Scroll delay is not supported on this mouse".into()),
        }
    }

    pub fn set_scroll_reverse(&mut self, enabled: bool) -> Result<(), String> {
        match &mut self.backend {
            Backend::BitMouse(d) => d.set_scroll_reverse(enabled, &mut self.state),
            _ => Err("Scroll direction reverse is not supported on this mouse".into()),
        }
    }

    pub fn set_center_point(&mut self, enabled: bool, x: i8, y: i8) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.set_center_point(enabled, x, y, &mut self.state),
            Backend::BitMouse(d) => d.set_center_point(enabled, x, y, &mut self.state),
            _ => Err("Sensor center point is not supported on this mouse".into()),
        }
    }

    pub fn set_dynamic_sensitivity(&mut self, enabled: bool, mode: u8, points: [(u16, f32); 5]) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.set_dynamic_sensitivity(enabled, mode, points, &mut self.state),
            Backend::BitMouse(d) => d.set_dynamic_sensitivity(enabled, mode, points, &mut self.state),
            _ => Err("Dynamic sensitivity is not supported on this mouse".into()),
        }
    }

    pub fn set_turn_around(&mut self, direction: u8, count: u16, duration_ms: u16) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.set_turn_around(direction, count, duration_ms, &mut self.state),
            Backend::BitMouse(d) => d.set_turn_around(direction, count, duration_ms, &mut self.state),
            _ => Err("180° turn-around is not supported on this mouse".into()),
        }
    }

    pub fn set_profile(&mut self, profile: u8) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_profile(profile, &mut self.state),
            Backend::BitMouse(d) => d.set_profile(profile, &mut self.state),
            Backend::Holtek(d) => d.set_profile(profile, &mut self.state),
            Backend::HeChi(d) => d.set_profile(profile, &mut self.state),
            Backend::Waizowl(d) => d.set_profile(profile, &mut self.state),
        }
    }

    pub fn set_button(&mut self, index: usize, func: MouseButtonFn) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.set_button(index, func, &mut self.state),
            Backend::BitMouse(d) => d.set_button(index, func, &mut self.state),
            Backend::Holtek(d) => d.set_button(index, func, &mut self.state),
            Backend::HeChi(d) => d.set_button(index, func, &mut self.state),
            Backend::Waizowl(d) => d.set_button(index, func, &mut self.state),
        }
    }

    pub fn set_button_shortcut(&mut self, index: usize, keys: &[(u8, u16)]) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.set_button_shortcut(index, keys, &mut self.state),
            Backend::BitMouse(d) => d.set_button_shortcut(index, keys, &mut self.state),
            _ => Err("Shortcut combos are not supported on this mouse protocol yet".into()),
        }
    }

    pub fn write_macro_slot(&mut self, index: usize, mac: &MouseMacro) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.write_macro_slot(index, mac, &mut self.state),
            Backend::BitMouse(d) => d.write_macro_slot(index, mac, &mut self.state),
            _ => Err("Onboard macros are not supported on this mouse protocol yet".into()),
        }
    }

    pub fn start_pairing(&mut self) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.start_pairing(&self.state),
            Backend::BitMouse(d) => d.start_pairing(),
            Backend::Holtek(d) => d.start_pairing(),
            Backend::HeChi(d) => d.start_pairing(),
            Backend::Waizowl(d) => d.start_pairing(),
            Backend::None => Err("Mouse not connected".into()),
        }
    }

    pub fn get_pairing_status(&self) -> Result<(u8, u8), String> {
        match &self.backend {
            Backend::Compx(d) => d.get_pairing_status(),
            Backend::BitMouse(d) => d.get_pairing_status(),
            Backend::Holtek(d) => d.get_pairing_status(),
            Backend::HeChi(d) => d.get_pairing_status(),
            Backend::Waizowl(d) => d.get_pairing_status(),
            Backend::None => Err("Mouse not connected".into()),
        }
    }

    pub fn exit_pairing(&mut self) -> Result<(), String> {
        match &mut self.backend {
            Backend::Compx(d) => d.exit_pairing(),
            Backend::BitMouse(d) => d.exit_pairing(),
            Backend::Holtek(d) => d.exit_pairing(),
            Backend::Waizowl(d) => d.exit_pairing(),
            _ => Ok(()),
        }
    }

    pub fn factory_reset(&mut self) -> Result<(), String> {
        match &mut self.backend {
            Backend::None => Err("Mouse not connected".into()),
            Backend::Compx(d) => d.factory_reset(&mut self.state, &mut self.battery_model),
            Backend::BitMouse(d) => d.factory_reset(&mut self.state),
            Backend::Holtek(d) => d.factory_reset(&mut self.state),
            Backend::HeChi(d) => d.factory_reset(&mut self.state),
            Backend::Waizowl(d) => d.factory_reset(&mut self.state),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win_hid::HidDeviceInfo;

    fn fake_hid(vid: u16, pid: u16, up: u16, usage: u16) -> HidDeviceInfo {
        HidDeviceInfo {
            path: String::new(),
            vendor_id: vid,
            product_id: pid,
            usage_page: up,
            usage,
            input_report_len: 65,
            output_report_len: 65,
            feature_report_len: 65,
            manufacturer: None,
            product: None,
        }
    }

    #[test]
    fn protocol_detection_covers_all_five_atk_and_vgn_stacks() {
        assert_eq!(catalog::detect_protocol(&fake_hid(0x3554, 0xFB57, 0xFF02, 2)), Some(MouseProtocol::Compx));
        assert_eq!(catalog::detect_protocol(&fake_hid(0x373B, 0x10B6, 0xFF04, 2)), Some(MouseProtocol::Compx));
        assert_eq!(catalog::detect_protocol(&fake_hid(0x373B, 0x1154, 0xFF05, 1)), Some(MouseProtocol::BitMouse));
        assert_eq!(catalog::detect_protocol(&fake_hid(0x373B, 0x10D8, 0xFF10, 1)), Some(MouseProtocol::Holtek));
        assert_eq!(catalog::detect_protocol(&fake_hid(0x373B, 0x1147, 0xFFA0, 2)), Some(MouseProtocol::HeChi));
        assert_eq!(catalog::detect_protocol(&fake_hid(0x373B, 0x1282, 0xFF02, 2)), Some(MouseProtocol::Waizowl));
        assert_eq!(catalog::detect_protocol(&fake_hid(0x373B, 0x1283, 0xFF02, 2)), Some(MouseProtocol::Waizowl));
        // Unrelated vendor must not match
        assert_eq!(catalog::detect_protocol(&fake_hid(0x046D, 0xC547, 0xFF00, 1)), None);
    }

    #[test]
    fn catalog_identifies_atk_models_by_cid_mid() {
        let f1 = catalog::lookup_cid_mid(MouseProtocol::Compx, 2, 42).expect("ATK F1 Ultimate");
        assert_eq!(f1.name, "ATK F1 Ultimate");
        assert_eq!(f1.sensor, SensorType::Paw3950Ultra);
        assert!(f1.sensor.is_ultimate_lod());

        let zero = catalog::lookup_cid_mid(MouseProtocol::BitMouse, 1, 1).expect("ATK ZERO");
        assert_eq!(zero.name, "ATK ZERO");
        assert_eq!(zero.sensor, SensorType::Paw3950Ultra);

        let x1_hk = catalog::lookup_cid_mid(MouseProtocol::Holtek, 1, 1).expect("ATK X1 Holtek");
        assert_eq!(x1_hk.name, "ATK X1");
        assert_eq!(x1_hk.sensor, SensorType::Paw3395);
    }

    #[test]
    fn dpi_roundtrip_all_sensors() {
        // PAW3950 Ultra: 10 DPI up to 10k, 50 DPI 10050..30k, 100 DPI 30100..42k
        for &dpi in &[400u32, 810, 1600, 3200, 10_000, 10_050, 26_000, 30_000, 32_000, 42_000] {
            let (xl, yl, ex) = SensorType::Paw3950Ultra.encode_compx_dpi(dpi, dpi);
            let (dx, dy) = SensorType::Paw3950Ultra.decode_compx_dpi(xl, yl, ex);
            assert_eq!((dx, dy), (dpi, dpi), "PAW3950Ultra failed at {dpi}");
        }
        // Asymmetric X/Y on PAW3950 Ultra
        let (xl, yl, ex) = SensorType::Paw3950Ultra.encode_compx_dpi(800, 1650);
        assert_eq!(SensorType::Paw3950Ultra.decode_compx_dpi(xl, yl, ex), (800, 1650));

        // PAW3950 / PAW3395 classic
        for &dpi in &[400u32, 800, 1600, 26_000, 36_000] {
            let (xl, yl, ex) = SensorType::Paw3950.encode_compx_dpi(dpi, dpi);
            assert_eq!(SensorType::Paw3950.decode_compx_dpi(xl, yl, ex), (dpi, dpi));
        }

        // PAW3955 Master 6-byte extended EEPROM
        for &dpi in &[400u32, 801, 1600, 39_999, 40_000, 45_000] {
            let enc = compx::encode_paw3955_dpi(SensorType::Paw3955Master, dpi, dpi);
            assert_eq!(compx::CompxDriver::calc_crc(&enc), enc[5]);
            assert_eq!(compx::decode_paw3955_dpi(&enc), (dpi, dpi), "PAW3955 failed at {dpi}");
        }

        // VGN PAW3955: single steps up to 42000, then every other value
        for &(dpi, flag) in &[(1u32, 0u8), (801, 0), (40_000, 0), (42_000, 0), (42_002, 0x11), (50_000, 0x11)] {
            let enc = compx::encode_paw3955_dpi(SensorType::VgnPaw3955, dpi, dpi);
            assert_eq!(enc[4], flag, "VGN PAW3955 flag at {dpi}");
            assert_eq!(compx::decode_paw3955_dpi(&enc), (dpi, dpi), "VGN PAW3955 failed at {dpi}");
        }
        assert_eq!(SensorType::VgnPaw3955.snap_dpi(42_001), 42_000);

        // VGN 42K never uses the "doubled" flag, VGN 36K does above 26000 (as VHUB writes them)
        for &dpi in &[50u32, 800, 26_050, 30_000, 30_050, 42_000] {
            let (xl, yl, ex) = SensorType::VgnPaw3950.encode_compx_dpi(dpi, dpi);
            assert_eq!(ex & 0x11, 0);
            assert_eq!(SensorType::VgnPaw3950.decode_compx_dpi(xl, yl, ex), (dpi, dpi));
        }
        for &(dpi, flag) in &[(800u32, 0u8), (26_000, 0), (26_100, 0x11), (36_000, 0x11)] {
            let (xl, yl, ex) = SensorType::Vgn36k.encode_compx_dpi(dpi, dpi);
            assert_eq!(ex & 0x11, flag, "VGN 36K flag at {dpi}");
            assert_eq!(SensorType::Vgn36k.decode_compx_dpi(xl, yl, ex), (dpi, dpi));
        }

        // PAW3395SE & PAW3315 hardware LUTs
        for sensor in [SensorType::Paw3395Se, SensorType::Paw3315] {
            for &dpi in &[400u32, 800, 1600, 3200, 6400, 10_000, 12_000, 16_000] {
                let (xl, yl, ex) = sensor.encode_compx_dpi(dpi, dpi);
                assert_eq!(sensor.decode_compx_dpi(xl, yl, ex), (dpi, dpi), "{sensor:?} failed at {dpi}");
            }
        }
    }

    #[test]
    fn compx_checksum_and_center_point_roundtrip() {
        let mut pkt = [0u8; 16];
        pkt[0] = compx::Command::GetMouseCidMid as u8;
        pkt[15] = compx::CompxDriver::calc_packet_crc(&pkt);
        // 85 - 8 - 16 = 61
        assert_eq!(pkt[15], 61);

        for v in [-100i8, -50, -1, 0, 1, 50, 100] {
            assert_eq!(compx::decode_center_v1(compx::encode_center_v1(v)), v);
            assert_eq!(bitmouse::decode_bm_center(bitmouse::encode_bm_center(v)), v);
        }
    }

    #[test]
    fn bitmouse_packet_checksum_and_rates() {
        let pkt = bitmouse::BitMouseDriver::build_packet(bitmouse::Cmd::GetBatteryLevel, 2, 1, &[], 1);
        let sum = pkt[1..].iter().fold(0u8, |a, &b| a.wrapping_add(b));
        assert_eq!(pkt[0], sum);
        assert_eq!(pkt[1], 114);
        assert_eq!(pkt[4], 1);
        assert_eq!(pkt[5], 7);

        for &hz in &[125u32, 250, 500, 1000, 2000, 4000, 8000] {
            assert_eq!(bitmouse::decode_report_rate(bitmouse::encode_report_rate(hz)), hz);
            assert_eq!(holtek::decode_rate(holtek::encode_rate(hz)), hz);
        }
    }

    #[test]
    fn compx_button_functions_roundtrip() {
        let funcs = [
            MouseButtonFn::Disable,
            MouseButtonFn::LeftClick,
            MouseButtonFn::RightClick,
            MouseButtonFn::MiddleClick,
            MouseButtonFn::Back,
            MouseButtonFn::Forward,
            MouseButtonFn::DpiCycle,
            MouseButtonFn::DpiPlus,
            MouseButtonFn::DpiMinus,
            MouseButtonFn::DpiLock(400),
            MouseButtonFn::DpiLock(50_000),
            MouseButtonFn::WheelUp,
            MouseButtonFn::WheelDown,
            MouseButtonFn::ScrollLeft,
            MouseButtonFn::ScrollRight,
            MouseButtonFn::Firepower { interval_ms: 50, count: 3 },
            MouseButtonFn::ReportRateSwitch,
            MouseButtonFn::ProfileSwitch,
            MouseButtonFn::TurnAround,
            MouseButtonFn::Macro(2, MacroRepeatMode::Count(5)),
            MouseButtonFn::Macro(2, MacroRepeatMode::StopOnRelease),
            MouseButtonFn::Macro(2, MacroRepeatMode::ToggleOnPress),
            MouseButtonFn::Macro(2, MacroRepeatMode::UntilAnyKey),
        ];
        for f in funcs {
            let (t, p) = f.to_compx_raw();
            assert_eq!(MouseButtonFn::from_compx_raw(t, p), f);
        }
    }

    #[test]
    fn waizowl_lod_table_decodes_all_levels() {
        assert_eq!(waizowl::decode_wz_lod(194), 1);  // 0.7 mm
        assert_eq!(waizowl::decode_wz_lod(201), 4);  // 1.0 mm
        assert_eq!(waizowl::decode_wz_lod(217), 11); // 1.7 mm
    }
}
