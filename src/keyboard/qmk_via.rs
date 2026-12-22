//! Standard QMK / VIA Raw HID Driver (Usage Page 0xFF60, Usage 0x0061)
//! Supports VIA Protocol v9-v12, dynamic keymaps, 16-slot macros,
//! RGBLight / RGBMatrix / Backlight, live switch matrix tester, VIA JSON layout import,
//! and QMK-HE VIA Custom Channel extensions.

use crate::win_hid::{HidApi, HidDevice};

pub const VIA_USAGE_PAGE: u16 = 0xFF60;
pub const VIA_USAGE: u16 = 0x0061;
pub const VIA_PACKET_SIZE: usize = 32;

#[repr(u8)]
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub enum ViaCmd {
    GetProtocolVersion = 0x01,
    GetKeyboardValue = 0x02,
    SetKeyboardValue = 0x03,
    DynamicKeymapGetKeycode = 0x04,
    DynamicKeymapSetKeycode = 0x05,
    DynamicKeymapReset = 0x06,
    CustomSetValue = 0x07,
    CustomGetValue = 0x08,
    CustomSave = 0x09,
    EepromReset = 0x0B,
    MacroGetCount = 0x0C,
    MacroGetBufferSize = 0x0D,
    MacroGetBuffer = 0x0E,
    MacroSetBuffer = 0x0F,
    MacroReset = 0x10,
    DynamicKeymapGetLayerCount = 0x11,
    DynamicKeymapGetBuffer = 0x12,
    DynamicKeymapSetBuffer = 0x13,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QmkLightingKind {
    None,
    Backlight,
    RgbLight,
    RgbMatrix,
}

impl QmkLightingKind {
    pub fn channel(&self) -> u8 {
        match self {
            Self::None => 0,
            Self::Backlight => 1,
            Self::RgbLight => 2,
            Self::RgbMatrix => 3,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "None / Unsupported",
            Self::Backlight => "Single-Color Backlight",
            Self::RgbLight => "QMK RGBLight (Underglow)",
            Self::RgbMatrix => "QMK RGB Matrix (Per-Key)",
        }
    }
}

#[derive(Clone, Debug)]
pub struct LayoutKey {
    pub row: usize,
    pub col: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug)]
pub struct QmkLightingState {
    pub kind: QmkLightingKind,
    pub brightness: u8,
    pub effect: u8,
    pub speed: u8,
    pub hue: u8,
    pub sat: u8,
}

impl Default for QmkLightingState {
    fn default() -> Self {
        Self {
            kind: QmkLightingKind::None,
            brightness: 128,
            effect: 1,
            speed: 128,
            hue: 128,
            sat: 255,
        }
    }
}

#[derive(Clone, Debug)]
pub struct QmkState {
    pub connected: bool,
    pub product_name: String,
    pub manufacturer: String,
    pub vid: u16,
    pub pid: u16,
    pub protocol_version: u16,
    pub layer_count: usize,
    pub rows: usize,
    pub cols: usize,
    pub uptime_ms: u32,
    pub layout_options: u32,
    /// keymaps[layer][row][col]
    pub keymaps: Vec<Vec<Vec<u16>>>,
    /// Visual layout (either auto-generated from matrix or loaded from VIA JSON)
    pub layout: Vec<LayoutKey>,
    pub layout_name: String,
    pub macro_count: usize,
    pub macro_buffer_size: usize,
    pub macros: Vec<String>,
    /// Preserves raw bytes for non-text VIA action macros so saving other slots never corrupts them.
    pub macro_raw: Vec<Option<Vec<u8>>>,
    pub lighting: QmkLightingState,
    /// Live matrix state bits (true = currently pressed)
    pub matrix_pressed: Vec<Vec<bool>>,
    /// Whether keyboard responds to a QMK-HE VIA custom channel
    pub he_custom_channel: Option<u8>,
}

impl Default for QmkState {
    fn default() -> Self {
        Self {
            connected: false,
            product_name: "No QMK / VIA Keyboard Detected".into(),
            manufacturer: String::new(),
            vid: 0,
            pid: 0,
            protocol_version: 0,
            layer_count: 0,
            rows: 0,
            cols: 0,
            uptime_ms: 0,
            layout_options: 0,
            keymaps: Vec::new(),
            layout: Vec::new(),
            layout_name: "Auto Matrix".into(),
            macro_count: 0,
            macro_buffer_size: 0,
            macros: Vec::new(),
            macro_raw: Vec::new(),
            lighting: QmkLightingState::default(),
            matrix_pressed: Vec::new(),
            he_custom_channel: None,
        }
    }
}

/// Whether `resp` answers `sent`. Reads of a buffer are also matched by offset, so two chunks
/// can't be swapped.
fn is_reply_to(sent: &[u8], resp: &[u8; VIA_PACKET_SIZE]) -> bool {
    let same = match sent[0] {
        c if c == ViaCmd::DynamicKeymapGetBuffer as u8 || c == ViaCmd::MacroGetBuffer as u8 => 4,
        c if c == ViaCmd::DynamicKeymapGetKeycode as u8 => 4,
        c if c == ViaCmd::GetKeyboardValue as u8 => 2,
        c if c == ViaCmd::CustomGetValue as u8 => 3,
        _ => 1,
    };
    resp[0] == 0xFF || resp[..same] == sent[..same]
}

/// Keys that tell whether a keymap read in one block was cut into rows correctly: a few that
/// do something on each layer, plus two corners.
fn keys_to_verify(layer: &[Vec<u16>]) -> Vec<(usize, usize)> {
    let (rows, cols) = (layer.len(), layer.first().map_or(0, Vec::len));
    if rows == 0 || cols == 0 {
        return Vec::new();
    }
    let all = (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c)));
    let used: Vec<_> = all.filter(|&(r, c)| r > 0 && layer[r][c] > 1).collect();
    let mut keys = vec![(rows - 1, 0), (rows - 1, cols - 1)];
    keys.extend([0, used.len() / 2, used.len().wrapping_sub(1)].iter().filter_map(|&i| used.get(i).copied()));
    keys.sort_unstable();
    keys.dedup();
    keys
}

pub struct QmkViaDriver {
    device: Option<HidDevice>,
    pub state: QmkState,
}

impl QmkViaDriver {
    pub fn new() -> Self {
        Self {
            device: None,
            state: QmkState::default(),
        }
    }

    pub fn connect(&mut self, api: &HidApi) -> Result<bool, String> {
        self.device = None;
        self.state.connected = false;

        let candidate = api
            .device_list()
            .find(|d| d.usage_page() == VIA_USAGE_PAGE && d.usage() == VIA_USAGE);

        let Some(info) = candidate else {
            self.state = QmkState::default();
            return Ok(false);
        };

        let vid = info.vendor_id();
        let pid = info.product_id();
        let product = info
            .product_string()
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("QMK Keyboard ({vid:04X}:{pid:04X})"));
        let manufacturer = info
            .manufacturer_string()
            .map(|s| s.to_string())
            .unwrap_or_default();

        let dev = api
            .open_path(info.path())
            .map_err(|e| format!("Failed to open QMK VIA HID: {e}"))?;

        self.device = Some(dev);
        self.state.connected = true;
        self.state.vid = vid;
        self.state.pid = pid;
        self.state.product_name = product;
        self.state.manufacturer = manufacturer;

        if let Err(e) = self.refresh_all() {
            self.device = None;
            self.state = QmkState::default();
            return Err(e);
        }
        Ok(true)
    }

    pub fn send_recv(&self, payload: &[u8]) -> Result<[u8; VIA_PACKET_SIZE], String> {
        let dev = self
            .device
            .as_ref()
            .ok_or_else(|| "QMK keyboard not connected".to_string())?;

        let mut out = [0u8; VIA_PACKET_SIZE + 1];
        out[0] = 0x00; // Report ID 0 for VIA Raw HID
        let n = payload.len().min(VIA_PACKET_SIZE);
        out[1..1 + n].copy_from_slice(&payload[..n]);

        let read = |timeout_ms: i32| -> Result<Option<[u8; VIA_PACKET_SIZE]>, String> {
            let mut buf = [0u8; VIA_PACKET_SIZE + 1];
            let r = dev.read_timeout(&mut buf, timeout_ms).map_err(|e| format!("VIA read failed: {e}"))?;
            let mut resp = [0u8; VIA_PACKET_SIZE];
            let r = r.min(VIA_PACKET_SIZE);
            resp[..r].copy_from_slice(&buf[..r]);
            Ok((r > 0).then_some(resp))
        };
        // A reply that came after its timeout would be taken for the answer to this command,
        // and every later one would be off by one: throw away what is still queued.
        for _ in 0..32 {
            if read(0)?.is_none() {
                break;
            }
        }
        dev.write(&out)
            .map_err(|e| format!("VIA write failed: {e}"))?;
        // The keyboard answers with the same bytes it was sent, or 0xFF for "unknown command".
        for _ in 0..8 {
            let Some(resp) = read(300)? else { break };
            if is_reply_to(&out[1..], &resp) {
                return Ok(resp);
            }
        }
        Err("VIA read timeout".into())
    }

    fn send_recv_checked(&self, payload: &[u8]) -> Result<[u8; VIA_PACKET_SIZE], String> {
        let cmd = *payload.first().ok_or_else(|| "Empty VIA payload".to_string())?;
        let resp = self.send_recv(payload)?;
        if resp[0] == 0xFF {
            return Err(format!("Keyboard does not support VIA command 0x{cmd:02X}"));
        }
        if resp[0] != cmd {
            return Err(format!("Unexpected VIA reply 0x{:02X} for cmd 0x{cmd:02X}", resp[0]));
        }
        Ok(resp)
    }

    pub fn refresh_all(&mut self) -> Result<(), String> {
        // 1. Protocol version
        let proto = self.send_recv_checked(&[ViaCmd::GetProtocolVersion as u8])?;
        self.state.protocol_version = ((proto[1] as u16) << 8) | (proto[2] as u16);

        // 2. Layer count
        let lc = self.send_recv_checked(&[ViaCmd::DynamicKeymapGetLayerCount as u8])?;
        self.state.layer_count = (lc[1] as usize).clamp(1, 16);

        // 3. Uptime & Layout options
        if let Ok(up) = self.send_recv_checked(&[ViaCmd::GetKeyboardValue as u8, 0x01]) {
            self.state.uptime_ms = u32::from_be_bytes([up[2], up[3], up[4], up[5]]);
        }
        if let Ok(lo) = self.send_recv_checked(&[ViaCmd::GetKeyboardValue as u8, 0x02]) {
            self.state.layout_options = u32::from_be_bytes([lo[2], lo[3], lo[4], lo[5]]);
        }

        // 4. Auto-probe matrix dimensions if not set by JSON
        if self.state.rows == 0 || self.state.cols == 0 {
            self.probe_matrix_dimensions()?;
        }

        // 5. Read all layers
        self.read_all_keymaps()?;

        // 6. Build default visual layout if no VIA JSON was imported
        if self.state.layout.is_empty() {
            self.build_auto_layout();
        }

        // 7. Read Macros
        if let Ok(mc) = self.send_recv_checked(&[ViaCmd::MacroGetCount as u8]) {
            self.state.macro_count = mc[1] as usize;
        }
        if let Ok(ms) = self.send_recv_checked(&[ViaCmd::MacroGetBufferSize as u8]) {
            self.state.macro_buffer_size = ((ms[1] as usize) << 8) | (ms[2] as usize);
        }
        let _ = self.read_macros();

        // 8. Probe Lighting channel (RGBMatrix -> RGBLight -> Backlight)
        self.probe_lighting();

        // 9. Init matrix press state
        self.state.matrix_pressed = vec![vec![false; self.state.cols]; self.state.rows];

        Ok(())
    }

    fn probe_matrix_dimensions(&mut self) -> Result<(), String> {
        // Fast probe: scan row 0 to find column width (stop after 2 trailing zeros past col 11),
        // then check first 2 columns of rows 1..7 -> ~25 packets (~0.1s) instead of 144 packets!
        let mut max_c = 1usize;
        let mut trailing_zeros = 0usize;
        for c in 0..18usize {
            let resp = self.send_recv(&[ViaCmd::DynamicKeymapGetKeycode as u8, 0, 0, c as u8])?;
            let kc = ((resp[4] as u16) << 8) | (resp[5] as u16);
            if kc != 0 && kc != 0xFFFF {
                max_c = c + 1;
                trailing_zeros = 0;
            } else {
                trailing_zeros += 1;
                if c >= 12 && trailing_zeros >= 2 {
                    break;
                }
            }
        }

        let mut max_r = 1usize;
        for r in 1..8usize {
            let mut row_active = false;
            for &c in &[0usize, 1, 2, 6] {
                if c >= max_c {
                    continue;
                }
                let resp = self.send_recv(&[ViaCmd::DynamicKeymapGetKeycode as u8, 0, r as u8, c as u8])?;
                let kc = ((resp[4] as u16) << 8) | (resp[5] as u16);
                if kc != 0 && kc != 0xFFFF {
                    row_active = true;
                    break;
                }
            }
            if row_active {
                max_r = r + 1;
            } else if r >= 4 {
                break;
            }
        }

        self.state.rows = max_r.max(1);
        self.state.cols = max_c.max(1);
        Ok(())
    }

    pub fn read_all_keymaps(&mut self) -> Result<(), String> {
        let layers = self.state.layer_count;
        let rows = self.state.rows;
        let cols = self.state.cols;
        let total_bytes = layers
            .checked_mul(rows)
            .and_then(|v| v.checked_mul(cols))
            .and_then(|v| v.checked_mul(2))
            .ok_or_else(|| "Keymap matrix dimensions overflow".to_string())?;
        if total_bytes > u16::MAX as usize {
            return Err(format!("Keymap buffer too large ({total_bytes} bytes)"));
        }

        // Use fast VIA bulk buffer read (0x12) in 28-byte chunks
        let mut raw = vec![0u8; total_bytes];
        let mut offset = 0usize;
        let mut bulk_ok = true;
        while offset < total_bytes {
            let chunk = (total_bytes - offset).min(28);
            let resp = self.send_recv(&[
                ViaCmd::DynamicKeymapGetBuffer as u8,
                (offset >> 8) as u8,
                (offset & 0xFF) as u8,
                chunk as u8,
            ]);
            match resp {
                Ok(r) if r[0] == ViaCmd::DynamicKeymapGetBuffer as u8 => {
                    raw[offset..offset + chunk].copy_from_slice(&r[4..4 + chunk]);
                    offset += chunk;
                }
                _ => {
                    bulk_ok = false;
                    break;
                }
            }
        }

        let get_key = |l: usize, r: usize, c: usize| -> Result<u16, String> {
            let resp = self.send_recv_checked(&[ViaCmd::DynamicKeymapGetKeycode as u8, l as u8, r as u8, c as u8])?;
            Ok(((resp[4] as u16) << 8) | (resp[5] as u16))
        };
        let mut keymaps = vec![vec![vec![0u16; cols]; rows]; layers];
        if bulk_ok {
            for l in 0..layers {
                for r in 0..rows {
                    for c in 0..cols {
                        let idx = ((l * rows + r) * cols + c) * 2;
                        keymaps[l][r][c] = ((raw[idx] as u16) << 8) | (raw[idx + 1] as u16);
                    }
                }
            }
            // The block has no row marks. The matrix size is a guess unless a VIA file gave
            // it, and with a wrong one every key after the first row would be shown in the
            // wrong place, so compare with keys asked for by position.
            'check: for (l, layer) in keymaps.iter().enumerate() {
                for (r, c) in keys_to_verify(layer) {
                    if get_key(l, r, c)? != layer[r][c] {
                        bulk_ok = false;
                        break 'check;
                    }
                }
            }
        }
        if !bulk_ok {
            for l in 0..layers {
                for r in 0..rows {
                    for c in 0..cols {
                        keymaps[l][r][c] = get_key(l, r, c)?;
                    }
                }
            }
        }
        self.state.keymaps = keymaps;
        Ok(())
    }

    pub fn set_keycode(&mut self, layer: usize, row: usize, col: usize, kc: u16) -> Result<(), String> {
        let resp = self.send_recv(&[
            ViaCmd::DynamicKeymapSetKeycode as u8,
            layer as u8,
            row as u8,
            col as u8,
            (kc >> 8) as u8,
            (kc & 0xFF) as u8,
        ])?;
        if resp[0] == 0xFF {
            return Err("Keyboard rejected keycode write".into());
        }
        if layer < self.state.keymaps.len()
            && row < self.state.keymaps[layer].len()
            && col < self.state.keymaps[layer][row].len()
        {
            self.state.keymaps[layer][row][col] = kc;
        }
        Ok(())
    }

    fn build_auto_layout(&mut self) {
        let mut keys = Vec::new();
        let rows = self.state.rows;
        let cols = self.state.cols;
        // Special ergonomic 60% preset when matrix is 5x14 (like Salane Okayu!)
        let is_60 = rows == 5 && cols == 14;
        for r in 0..rows {
            for c in 0..cols {
                // Skip permanently-unused matrix holes on layer 0 & layer 1
                let kc0 = self.state.keymaps.get(0).and_then(|l| l.get(r)).and_then(|row| row.get(c)).copied().unwrap_or(0);
                let kc1 = self.state.keymaps.get(1).and_then(|l| l.get(r)).and_then(|row| row.get(c)).copied().unwrap_or(0);
                if kc0 == 0 && kc1 == 0 {
                    continue;
                }
                let (x, w) = if is_60 && r == 4 && c == 6 {
                    // Spacebar centered visually
                    (3.5, 6.25)
                } else {
                    (c as f32, 1.0)
                };
                keys.push(LayoutKey {
                    row: r,
                    col: c,
                    x,
                    y: r as f32,
                    w,
                    h: 1.0,
                });
            }
        }
        self.state.layout = keys;
        self.state.layout_name = format!("Auto Matrix ({rows}x{cols})");
    }

    /// Parse a standard VIA v2/v3 keyboard JSON file (extracts `name`, `matrix`, and `layouts.keymap`).
    pub fn load_via_json(&mut self, json_text: &str) -> Result<(), String> {
        let v: serde_json::Value =
            serde_json::from_str(json_text).map_err(|e| format!("Invalid JSON: {e}"))?;

        let new_name = v
            .get("name")
            .and_then(|n| n.as_str())
            .map(|s| s.to_string());
        let mut new_rows = self.state.rows;
        let mut new_cols = self.state.cols;
        if let Some(mat) = v.get("matrix") {
            if let (Some(r), Some(c)) = (
                mat.get("rows").and_then(|x| x.as_u64()),
                mat.get("cols").and_then(|x| x.as_u64()),
            ) {
                if !(1..=32).contains(&r) || !(1..=32).contains(&c) {
                    return Err(format!("Unsupported matrix dimensions ({r}x{c}) in VIA JSON"));
                }
                new_rows = r as usize;
                new_cols = c as usize;
            }
        }
        let total_bytes = self
            .state
            .layer_count
            .max(1)
            .checked_mul(new_rows)
            .and_then(|x| x.checked_mul(new_cols))
            .and_then(|x| x.checked_mul(2))
            .unwrap_or(usize::MAX);
        if total_bytes > u16::MAX as usize {
            return Err("Matrix dimensions in VIA JSON exceed VIA keymap buffer limit".into());
        }

        let keymap = v
            .get("layouts")
            .and_then(|l| l.get("keymap"))
            .and_then(|k| k.as_array())
            .ok_or_else(|| "JSON missing layouts.keymap array".to_string())?;

        let mut parsed = Vec::new();
        let mut cur_y = 0.0f32;
        for row_val in keymap {
            let Some(arr) = row_val.as_array() else {
                continue;
            };
            let mut cur_x = 0.0f32;
            let mut next_w = 1.0f32;
            let mut next_h = 1.0f32;
            for item in arr {
                if let Some(obj) = item.as_object() {
                    if let Some(dx) = obj.get("x").and_then(|v| v.as_f64()) {
                        cur_x += dx as f32;
                    }
                    if let Some(dy) = obj.get("y").and_then(|v| v.as_f64()) {
                        cur_y += dy as f32;
                    }
                    if let Some(w) = obj.get("w").and_then(|v| v.as_f64()) {
                        next_w = w as f32;
                    }
                    if let Some(h) = obj.get("h").and_then(|v| v.as_f64()) {
                        next_h = h as f32;
                    }
                } else if let Some(s) = item.as_str() {
                    // Format "row,col" optionally followed by "\n\n\noption,choice"
                    let top = s.lines().next().unwrap_or("");
                    let mut parts = top.split(',');
                    if let (Some(rs), Some(cs)) = (parts.next(), parts.next()) {
                        if let (Ok(row), Ok(col)) = (rs.trim().parse::<usize>(), cs.trim().parse::<usize>()) {
                            // Only include first occurrence of (row, col) to avoid overlapping alt-layout keys
                            if !parsed.iter().any(|k: &LayoutKey| k.row == row && k.col == col) {
                                parsed.push(LayoutKey {
                                    row,
                                    col,
                                    x: cur_x,
                                    y: cur_y,
                                    w: next_w,
                                    h: next_h,
                                });
                            }
                        }
                    }
                    cur_x += next_w;
                    next_w = 1.0;
                    next_h = 1.0;
                }
            }
            cur_y += 1.0;
        }

        if parsed.is_empty() {
            return Err("No valid matrix keys found in VIA JSON".into());
        }

        let prev_name = self.state.layout_name.clone();
        let prev_rows = self.state.rows;
        let prev_cols = self.state.cols;
        let prev_layout = self.state.layout.clone();

        if let Some(name) = new_name {
            self.state.layout_name = name;
        }
        self.state.rows = new_rows;
        self.state.cols = new_cols;
        self.state.layout = parsed;

        if self.state.connected {
            if let Err(e) = self.read_all_keymaps() {
                self.state.layout_name = prev_name;
                self.state.rows = prev_rows;
                self.state.cols = prev_cols;
                self.state.layout = prev_layout;
                return Err(e);
            }
            self.state.matrix_pressed = vec![vec![false; self.state.cols]; self.state.rows];
        }
        Ok(())
    }

    // === QMK Lighting (Channel 1 Backlight / 2 RGBLight / 3 RGBMatrix) ===

    fn probe_lighting(&mut self) {
        self.state.lighting = QmkLightingState::default();
        for kind in [QmkLightingKind::RgbMatrix, QmkLightingKind::RgbLight, QmkLightingKind::Backlight] {
            let ch = kind.channel();
            if let Ok(r) = self.send_recv(&[ViaCmd::CustomGetValue as u8, ch, 1]) {
                if r[0] == ViaCmd::CustomGetValue as u8 {
                    self.state.lighting.kind = kind;
                    self.state.lighting.brightness = r[3];
                    if let Ok(eff) = self.send_recv(&[ViaCmd::CustomGetValue as u8, ch, 2]) {
                        if eff[0] == ViaCmd::CustomGetValue as u8 {
                            self.state.lighting.effect = eff[3];
                        }
                    }
                    if let Ok(spd) = self.send_recv(&[ViaCmd::CustomGetValue as u8, ch, 3]) {
                        if spd[0] == ViaCmd::CustomGetValue as u8 {
                            self.state.lighting.speed = spd[3];
                        }
                    }
                    if let Ok(col) = self.send_recv(&[ViaCmd::CustomGetValue as u8, ch, 4]) {
                        if col[0] == ViaCmd::CustomGetValue as u8 {
                            self.state.lighting.hue = col[3];
                            self.state.lighting.sat = col[4];
                        }
                    }
                    break;
                }
            }
        }
    }

    pub fn set_lighting_brightness(&mut self, val: u8) -> Result<(), String> {
        let ch = self.state.lighting.kind.channel();
        if ch == 0 { return Ok(()); }
        self.send_recv_checked(&[ViaCmd::CustomSetValue as u8, ch, 1, val])?;
        self.state.lighting.brightness = val;
        Ok(())
    }

    pub fn set_lighting_effect(&mut self, val: u8) -> Result<(), String> {
        let ch = self.state.lighting.kind.channel();
        if ch == 0 { return Ok(()); }
        self.send_recv_checked(&[ViaCmd::CustomSetValue as u8, ch, 2, val])?;
        self.state.lighting.effect = val;
        Ok(())
    }

    pub fn set_lighting_speed(&mut self, val: u8) -> Result<(), String> {
        let ch = self.state.lighting.kind.channel();
        if ch == 0 { return Ok(()); }
        self.send_recv_checked(&[ViaCmd::CustomSetValue as u8, ch, 3, val])?;
        self.state.lighting.speed = val;
        Ok(())
    }

    pub fn set_lighting_color(&mut self, hue: u8, sat: u8) -> Result<(), String> {
        let ch = self.state.lighting.kind.channel();
        if ch == 0 { return Ok(()); }
        self.send_recv_checked(&[ViaCmd::CustomSetValue as u8, ch, 4, hue, sat])?;
        self.state.lighting.hue = hue;
        self.state.lighting.sat = sat;
        Ok(())
    }

    pub fn save_lighting(&self) -> Result<(), String> {
        let ch = self.state.lighting.kind.channel();
        if ch == 0 { return Ok(()); }
        self.send_recv_checked(&[ViaCmd::CustomSave as u8, ch])?;
        Ok(())
    }

    // === QMK VIA Macros ===

    pub fn read_macros(&mut self) -> Result<(), String> {
        let count = self.state.macro_count;
        let buf_size = self.state.macro_buffer_size.min(4096);
        if count == 0 || buf_size == 0 {
            self.state.macros.clear();
            self.state.macro_raw.clear();
            return Ok(());
        }
        let mut raw = vec![0u8; buf_size];
        let mut offset = 0usize;
        // Stop early once we've collected `count` null terminators!
        let mut null_seen = 0usize;
        while offset < buf_size && null_seen < count {
            let chunk = (buf_size - offset).min(28);
            let resp = self.send_recv_checked(&[
                ViaCmd::MacroGetBuffer as u8,
                (offset >> 8) as u8,
                (offset & 0xFF) as u8,
                chunk as u8,
            ])?;
            for i in 0..chunk {
                let b = resp[4 + i];
                raw[offset + i] = b;
                if b == 0 {
                    null_seen += 1;
                }
            }
            offset += chunk;
        }

        let mut macros = Vec::with_capacity(count);
        let mut macro_raw = Vec::with_capacity(count);
        let mut start = 0usize;
        for _ in 0..count {
            let end = raw[start..].iter().position(|&b| b == 0).map(|p| start + p).unwrap_or(raw.len());
            let slot = &raw[start..end];
            let has_action_bytes = slot.iter().any(|&b| b < 0x20 && !matches!(b, b'\t' | b'\n' | b'\r'));
            match std::str::from_utf8(slot) {
                Ok(s) if !has_action_bytes => {
                    macros.push(s.to_string());
                    macro_raw.push(None);
                }
                _ => {
                    // Keep exact raw bytes so writing other text macros never corrupts VIA action macros.
                    macros.push(String::from_utf8_lossy(slot).to_string());
                    macro_raw.push(Some(slot.to_vec()));
                }
            }
            start = (end + 1).min(raw.len());
        }
        self.state.macros = macros;
        self.state.macro_raw = macro_raw;
        Ok(())
    }

    pub fn write_macros(&mut self) -> Result<(), String> {
        let buf_size = self.state.macro_buffer_size;
        if buf_size == 0 {
            return Err("Keyboard has 0 macro buffer".into());
        }
        let mut raw = Vec::new();
        for (i, m) in self.state.macros.iter().enumerate() {
            if let Some(Some(bytes)) = self.state.macro_raw.get(i) {
                raw.extend_from_slice(bytes);
            } else {
                raw.extend_from_slice(m.as_bytes());
            }
            raw.push(0);
        }
        if raw.len() > buf_size {
            return Err(format!("Macros exceed EEPROM limit ({} / {} bytes)", raw.len(), buf_size));
        }
        // Write only the active bytes + trailing null
        let mut offset = 0usize;
        while offset < raw.len() {
            let chunk = (raw.len() - offset).min(28);
            let mut pkt = vec![
                ViaCmd::MacroSetBuffer as u8,
                (offset >> 8) as u8,
                (offset & 0xFF) as u8,
                chunk as u8,
            ];
            pkt.extend_from_slice(&raw[offset..offset + chunk]);
            self.send_recv_checked(&pkt)?;
            offset += chunk;
        }
        // QMK plays no macro at all while the last byte of the buffer isn't 0: it marks an
        // unfinished write (VIA sets it to 0xFF first), and fresh memory looks the same.
        let [hi, lo] = ((buf_size - 1) as u16).to_be_bytes();
        self.send_recv_checked(&[ViaCmd::MacroSetBuffer as u8, hi, lo, 1, 0])?;
        Ok(())
    }

    // === Live Switch Matrix Tester ===

    pub fn poll_matrix_state(&mut self) -> Result<(), String> {
        if self.device.is_none() || self.state.rows == 0 || self.state.cols == 0 {
            return Ok(());
        }
        let resp = self.send_recv(&[ViaCmd::GetKeyboardValue as u8, 0x03])?;
        if resp[0] != ViaCmd::GetKeyboardValue as u8 {
            return Ok(());
        }
        if self.state.matrix_pressed.len() != self.state.rows
            || self.state.matrix_pressed.first().map(|r| r.len()) != Some(self.state.cols)
        {
            self.state.matrix_pressed = vec![vec![false; self.state.cols]; self.state.rows];
        }
        let bytes_per_row = (self.state.cols + 7) / 8;
        for r in 0..self.state.rows {
            let row_off = 2 + r * bytes_per_row;
            if row_off + bytes_per_row > resp.len() || r >= self.state.matrix_pressed.len() {
                break;
            }
            for c in 0..self.state.cols {
                if c >= self.state.matrix_pressed[r].len() {
                    break;
                }
                // QMK VIA packs matrix row bits big-endian per row
                let byte_idx = bytes_per_row - 1 - (c / 8);
                let bit = c % 8;
                let pressed = (resp[row_off + byte_idx] & (1 << bit)) != 0;
                self.state.matrix_pressed[r][c] = pressed;
            }
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub fn set_layout_options(&mut self, opts: u32) -> Result<(), String> {
        let b = opts.to_be_bytes();
        self.send_recv_checked(&[ViaCmd::SetKeyboardValue as u8, 0x02, b[0], b[1], b[2], b[3]])?;
        self.state.layout_options = opts;
        Ok(())
    }

    pub fn eeprom_reset(&mut self) -> Result<(), String> {
        self.send_recv_checked(&[ViaCmd::EepromReset as u8])?;
        std::thread::sleep(std::time::Duration::from_millis(250));
        self.refresh_all()
    }

    /// QMK-HE VIA Custom Channel helper: send custom value to a QMK Hall Effect firmware
    pub fn send_he_custom_value(&self, channel: u8, value_id: u8, data: &[u8]) -> Result<[u8; VIA_PACKET_SIZE], String> {
        let mut pkt = vec![ViaCmd::CustomSetValue as u8, channel, value_id];
        pkt.extend_from_slice(data);
        self.send_recv_checked(&pkt)
    }

    pub fn save_he_custom_channel(&self, channel: u8) -> Result<(), String> {
        self.send_recv_checked(&[ViaCmd::CustomSave as u8, channel])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_replies_are_not_mistaken_for_the_current_one() {
        let sent = [ViaCmd::DynamicKeymapGetBuffer as u8, 0, 28, 28, 0, 0];
        let mut resp = [0u8; VIA_PACKET_SIZE];
        resp[..4].copy_from_slice(&[ViaCmd::DynamicKeymapGetBuffer as u8, 0, 0, 28]);
        assert!(!is_reply_to(&sent, &resp), "chunk at another offset");
        resp[2] = 28;
        assert!(is_reply_to(&sent, &resp));
        resp[0] = 0xFF;
        assert!(is_reply_to(&sent, &resp), "unknown command");
    }

    #[test]
    fn a_wrong_matrix_width_is_noticed() {
        // A 3 x 5 keyboard whose last column is empty in row 0, so it was taken for 3 x 4.
        let real = |r: usize, c: usize| if (r, c) == (0, 4) { 0 } else { (0x10 + r * 5 + c) as u16 };
        let block: Vec<u16> = (0..3).flat_map(|r| (0..5).map(move |c| real(r, c))).collect();
        let cut = |cols: usize| -> Vec<Vec<u16>> { (0..3).map(|r| block[r * cols..][..cols].to_vec()).collect() };
        let wrong = |m: &[Vec<u16>]| keys_to_verify(m).iter().any(|&(r, c)| m[r][c] != real(r, c));
        assert!(!wrong(&cut(5)));
        assert!(wrong(&cut(4)));
        assert!(keys_to_verify(&[]).is_empty());
        assert_eq!(keys_to_verify(&[vec![1]]), [(0, 0)]);
    }
}
