//! VGN model tables, taken from VGN VHUB 4.0.6: which mouse a CID/MID pair is, what its
//! sensor can do, its body colour and the name of its product picture inside VHUB.
//!
//! The same MID means different mice on different USB IDs (MID 2 is a "Y2 Ultra" on `0x3554`
//! but a "Dragonfly 3 SE" on `0x391D`), so the USB ID is part of the key.

use super::catalog::{feat, SensorType, VID_COMPX, VID_VGN_NEW};
use crate::win_hid::HidDeviceInfo;

/// How a mouse looks: body colour for the drawn picture, and VHUB's product photo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub body: [u8; 3],
    /// File name inside VHUB's `dist/renderer/assets/`; empty when VHUB has no picture.
    pub photo: &'static str,
}

impl Default for Look {
    fn default() -> Self {
        Self { body: BLACK, photo: "" }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct VgnModel {
    pub name: &'static str,
    pub sensor: SensorType,
    pub features: u32,
    pub look: Look,
}

const BLACK: [u8; 3] = [44, 45, 50];
const WHITE: [u8; 3] = [226, 228, 233];
const PINK: [u8; 3] = [238, 182, 200];
const GREEN: [u8; 3] = [158, 196, 170];
const ROSE: [u8; 3] = [206, 66, 100];
const BLUE: [u8; 3] = [120, 166, 222];
const ORANGE: [u8; 3] = [240, 140, 62];
const MAGENTA: [u8; 3] = [190, 52, 132];
const RED: [u8; 3] = [192, 42, 48];
const RACING_GREEN: [u8; 3] = [32, 84, 64];

const fn look(body: [u8; 3], photo: &'static str) -> Look {
    Look { body, photo }
}

const F1_WHITE: Look = look(WHITE, "f1-white-DaZs-j-J.webp");
const F1_BLACK: Look = look(BLACK, "f1-black-C4MLr_Rg.webp");
const F1SE_WHITE: Look = look(WHITE, "white-CWQpLh43.webp");
const F1SE_BLACK: Look = look(BLACK, "black-m04nlkxl.webp");
const F1SE_BLUE: Look = look(BLUE, "blue-DGg8T_vA.webp");
const F1SE_ROSE: Look = look(ROSE, "rosered-CdHczlQw.webp");
const F1PRO_WHITE: Look = look(WHITE, "white-BINKdBEd.webp");
const F1PRO_BLACK: Look = look(BLACK, "black-BQyBgv_B.webp");
const F1PRO_CUJOH: Look = look(BLUE, "cujoh-DGH1nBqI.webp");
const F1PRO_TARNISHED: Look = look(BLACK, "tarnished-DxMnM7-H.webp");
const MOBA_WHITE: Look = look(WHITE, "white-C36ie-Bx.webp");
const MOBA_BLACK: Look = look(BLACK, "black-eAQMeNQ8.webp");
const F2_BLACK: Look = look(BLACK, "black-Be7BV-3r.webp");
const F2_WHITE: Look = look(WHITE, "white-BT-HrTRB.webp");
const F2_PINK: Look = look(PINK, "pink-DUkMRLqx.webp");
const F2_GREEN: Look = look(GREEN, "green-Bu0vY9m8.webp");
const F2_MAGENTA: Look = look(MAGENTA, "magenta-d17DbfKG.webp");
const F2_BLACKFAN: Look = look(BLACK, "blackfan-Bt71TKPr.webp");
const F2_SUPERCAR: Look = look(RED, "supercar-red-CPZQ9m5o.webp");
const F2_RACING_GREEN: Look = look(RACING_GREEN, "racingGreen-BaQX04MS.webp");
const Y2_WHITE: Look = look(WHITE, "y2-white-BsIgKr2W.webp");
const Y2M_BLACK: Look = look(BLACK, "y2-master-black-B8rcSBAz.webp");
const Y2M_WHITE: Look = look(WHITE, "y2-master-white-C6lGqz13.webp");
const Y2M_PINK: Look = look(PINK, "y2-master-pink-Br_OC9Gw.webp");
const Y2M_BLUE: Look = look(BLUE, "y2-master-blue-DBBnreoJ.webp");
const Y2M_ORANGE: Look = look(ORANGE, "y2-master-orange-A3Teoa30.webp");
const D3_BLACK: Look = look(BLACK, "black-CqDl5kAc.webp");
const D3_ROSE: Look = look(ROSE, "roseRed-CdvVeNE3.webp");
const D3_WHITE: Look = look(WHITE, "white-DEpQ4qic.webp");
const D3_ORANGE: Look = look(ORANGE, "orange-ARhgHfWW.webp");
const D3_PANDA: Look = look(WHITE, "panda--UheYhG7.webp");
const F1V2_WHITE: Look = look(WHITE, "white-CdZzbxAN.webp");

/// CID 118 on VID `0x3554`.
const JM_MODELS: &[(u8, &str, Look)] = &[
    (1, "VGN Dragonfly F2 Ultra+", F2_BLACK),
    (2, "VGN Dragonfly Y2 Ultra", Y2_WHITE),
    (3, "VGN Dragonfly Y2 Ultra+", Y2_WHITE),
    (4, "VGN Dragonfly Y2 Pro", Y2_WHITE),
    (5, "VGN Dragonfly Y2 Pro+", Y2_WHITE),
    (6, "VGN Dragonfly F2 Ultra+", F2_WHITE),
    (7, "VGN Dragonfly F2 Ultra+", F2_GREEN),
    (8, "VGN Dragonfly F2 Ultra+", F2_PINK),
    (9, "VGN Dragonfly F2 Pro Max", F2_BLACK),
    (10, "VGN Dragonfly F2 Pro Max", F2_WHITE),
    (11, "VGN Dragonfly F2 Pro Max", F2_GREEN),
    (12, "VGN Dragonfly F2 Pro Max", F2_PINK),
    (13, "VGN Dragonfly F1 SE", F1SE_BLACK),
    (14, "VGN Dragonfly F1 SE", F1SE_WHITE),
    (15, "VGN Dragonfly F1 SE", F1SE_ROSE),
    (16, "VGN Dragonfly F1 SE", F1SE_BLUE),
    (17, "VGN Dragonfly Y2 Master", Y2M_BLACK),
    (18, "VGN Dragonfly Y2 Master", Y2M_WHITE),
    (19, "VGN Dragonfly Y2 Master", Y2M_PINK),
    (20, "VGN Dragonfly Y2 Master", Y2M_BLUE),
    (55, "VGN Dragonfly Y2 Master", Y2M_ORANGE),
    (21, "VGN Dragonfly Y2 Master+", Y2M_BLACK),
    (22, "VGN Dragonfly Y2 Master+", Y2M_WHITE),
    (23, "VGN Dragonfly Y2 Master+", Y2M_PINK),
    (24, "VGN Dragonfly Y2 Master+", Y2M_BLUE),
    (56, "VGN Dragonfly Y2 Master+", Y2M_ORANGE),
    (25, "VGN Dragonfly Y2 Pro Max", Y2M_WHITE),
    (26, "VGN Dragonfly Y2 Pro Max", Y2M_PINK),
    (27, "VGN Dragonfly Y2 Pro Max", Y2M_BLUE),
    (28, "VGN Dragonfly F2 Master", F2_BLACK),
    (29, "VGN Dragonfly F2 Master", F2_WHITE),
    (30, "VGN Dragonfly F2 Master", F2_PINK),
    (31, "VGN Dragonfly F2 Master", F2_GREEN),
    (36, "VGN Dragonfly F2 Master", F2_MAGENTA),
    (37, "VGN Dragonfly F2 Master", F2_BLACKFAN),
    (32, "VGN Dragonfly F2 Master+", F2_BLACK),
    (33, "VGN Dragonfly F2 Master+", F2_WHITE),
    (34, "VGN Dragonfly F2 Master+", F2_PINK),
    (35, "VGN Dragonfly F2 Master+", F2_GREEN),
    (38, "VGN Dragonfly F2 Master+", F2_MAGENTA),
    (39, "VGN Dragonfly F2 Master+", F2_BLACKFAN),
    (46, "VGN Dragonfly F2 Master+", F2_SUPERCAR),
];

/// VID `0x391D`, plus `0x3554:FB58/FB59` (Dragonfly 3 Master).
const DRAGONFLY3_MODELS: &[(u8, &str, Look)] = &[
    (40, "VGN Dragonfly 3 Master+", D3_BLACK),
    (41, "VGN Dragonfly 3 Master+", D3_ROSE),
    (42, "VGN Dragonfly 3 Master+", D3_WHITE),
    (48, "VGN Dragonfly 3 Master+", D3_ORANGE),
    (43, "VGN Dragonfly 3 Master", D3_BLACK),
    (44, "VGN Dragonfly 3 Master", D3_ROSE),
    (45, "VGN Dragonfly 3 Master", D3_WHITE),
    (47, "VGN Dragonfly 3 Master", D3_ORANGE),
    (57, "VGN Dragonfly 3 MasterGT", D3_WHITE),
    // VHUB lists a pink MasterGT but ships no picture of it.
    (58, "VGN Dragonfly 3 MasterGT", look(PINK, "")),
    (59, "VGN Dragonfly 3 MasterGT", D3_BLACK),
    (60, "VGN Dragonfly 3 MasterGT", D3_ORANGE),
    (61, "VGN Dragonfly 3 MasterGT", D3_PANDA),
    (62, "VGN Dragonfly Y2 V2 MasterGT", Y2M_WHITE),
    (63, "VGN Dragonfly Y2 V2 MasterGT", Y2M_PINK),
    (64, "VGN Dragonfly F2 MasterGT", F2_BLACKFAN),
    (65, "VGN Dragonfly F2 MasterGT", F2_WHITE),
    (66, "VGN Dragonfly F2 MasterGT", F2_RACING_GREEN),
    (67, "VGN Dragonfly F2 Turbo+", F2_WHITE),
    (76, "VGN Dragonfly F1 V2 SE+", F1V2_WHITE),
];

/// CID 2 on VID `0x3554`: the first F1 generation. Their names are already in the ATK table.
const F1_LOOKS: &[(u8, Look)] = &[
    (1, F1PRO_WHITE),
    (2, F1PRO_BLACK),
    (3, F1PRO_WHITE),
    (4, F1PRO_BLACK),
    (5, MOBA_WHITE),
    (6, MOBA_BLACK),
    (19, F1_WHITE),
    (20, F1_BLACK),
    (21, F1_WHITE),
    (22, F1_BLACK),
    (23, F1PRO_WHITE),
    (24, F1PRO_BLACK),
    (25, F1PRO_WHITE),
    (26, F1PRO_BLACK),
    (33, MOBA_WHITE),
    (48, F1PRO_TARNISHED),
    (52, F1PRO_CUJOH),
];

/// USB IDs of the PAW3955 "GT" / "Turbo+" mice and receivers.
const PIDS_3955: &[u16] = &[0x101D, 0x1A1A, 0x1034, 0x1A2F, 0x1032, 0x102D, 0x1036, 0x1A31];
/// USB IDs of the office-grade PAW3311 mice and receivers (F1 SE, F1 V2 SE+).
const PIDS_3311: &[u16] = &[0xF511, 0xFB51, 0xFB50, 0x1038, 0x1A32];

const MIDS_42K: &[u8] = &[1, 2, 3, 6, 7, 8, 21, 22, 23, 24, 32, 33, 34, 35, 38, 39, 40, 41, 42, 46, 48, 56];
const MIDS_36K: &[u8] = &[
    4, 5, 9, 10, 11, 12, 17, 18, 19, 20, 25, 26, 27, 28, 29, 30, 31, 36, 37, 43, 44, 45, 47, 55,
];

/// Centre point and dynamic sensitivity are ATK HUB features VHUB knows nothing about.
const VGN_FEATURES: u32 = feat::DEFAULT_ON & !(feat::SENSOR_CENTER_POINT | feat::DYNAMIC_SENSITIVITY);
pub const FEATURES_3311: u32 = VGN_FEATURES & !(feat::XY_DPI | feat::SENSOR_ANGLE);
pub const FEATURES_3955: u32 = VGN_FEATURES | feat::DPI_LOCK | feat::WHEEL_DEBOUNCE;

fn is_dragonfly3(vid: u16, pid: u16) -> bool {
    vid == VID_VGN_NEW || (vid == VID_COMPX && matches!(pid, 0xFB58 | 0xFB59))
}

fn sensor_of(vid: u16, pid: u16, cid: u8, mid: u8) -> (SensorType, u32) {
    if vid == VID_VGN_NEW && PIDS_3955.contains(&pid) {
        (SensorType::VgnPaw3955, FEATURES_3955)
    } else if PIDS_3311.contains(&pid) {
        (SensorType::Paw3311, FEATURES_3311)
    } else if matches!(cid, 109 | 118) && MIDS_42K.contains(&mid) {
        (SensorType::VgnPaw3950, VGN_FEATURES)
    } else if matches!(cid, 109 | 118) && MIDS_36K.contains(&mid) {
        (SensorType::Vgn36k, VGN_FEATURES)
    } else {
        (SensorType::Paw3395, VGN_FEATURES)
    }
}

/// Identify a VGN mouse. `None` for ATK / VXE mice and the first F1 generation (CID 2),
/// which the ATK HUB table already covers.
pub fn lookup(vid: u16, pid: u16, cid: u8, mid: u8) -> Option<VgnModel> {
    if vid != VID_COMPX && vid != VID_VGN_NEW {
        return None;
    }
    // Early F1 SE receivers answer 0/0; VHUB treats them as the white F1 SE.
    let (cid, mid) = if pid == 0xFB50 && (cid, mid) == (0, 0) { (118, 14) } else { (cid, mid) };
    let (sensor, features) = sensor_of(vid, pid, cid, mid);
    let find = |table: &'static [(u8, &'static str, Look)], mid: u8| {
        table.iter().find(|m| m.0 == mid).map(|&(_, name, look)| (name, look))
    };
    let known = if is_dragonfly3(vid, pid) {
        // The F2 Turbo+ is recognised by its USB ID, whatever MID it reports.
        let mid = if matches!(pid, 0x1036 | 0x1A31) { 67 } else { mid };
        find(DRAGONFLY3_MODELS, mid)
    } else if cid == 118 {
        find(JM_MODELS, mid)
    } else {
        None
    };
    match known {
        Some((name, look)) => Some(VgnModel { name, sensor, features, look }),
        // A newer VGN mouse than this table: still use the right sensor, keep the USB name.
        None if is_dragonfly3(vid, pid) || matches!(cid, 109 | 118) || PIDS_3311.contains(&pid) => {
            Some(VgnModel { name: "", sensor, features, look: Look::default() })
        }
        None => None,
    }
}

/// Colour and picture, also for the first F1 generation.
pub fn look_of(vid: u16, pid: u16, cid: u8, mid: u8) -> Look {
    if let Some(m) = lookup(vid, pid, cid, mid) {
        return m.look;
    }
    if vid == VID_COMPX && cid == 2 {
        if let Some(l) = F1_LOOKS.iter().find(|l| l.0 == mid) {
            return l.1;
        }
    }
    Look::default()
}

/// VGN mice VHUB drives over protocols GearLite does not speak yet.
const UNSUPPORTED: &[(u16, u16, &str)] = &[
    (0x9981, 0x6002, "VGN Dragonfly King"),
    (0x9981, 0x7002, "VGN Dragonfly King"),
    (0x372E, 0x10AC, "VGN Dragonfly King"),
    (0x372E, 0x10AD, "VGN Dragonfly King"),
    (0x3837, 0x4042, "VGN Dragonfly 3 SE"),
    (VID_VGN_NEW, 0x1001, "VGN Dragonfly 3 SE"),
    (VID_VGN_NEW, 0x1A01, "VGN Dragonfly 3 SE"),
    (VID_VGN_NEW, 0x1003, "VGN Dragonfly 3 Pro"),
    (VID_VGN_NEW, 0x1A03, "VGN Dragonfly 3 Pro"),
    (VID_VGN_NEW, 0x1004, "VGN Dragonfly 3 Pro Max"),
    (VID_VGN_NEW, 0x1A04, "VGN Dragonfly 3 Pro Max"),
    (VID_VGN_NEW, 0x1008, "VGN Dragonfly Y2 V2 Pro Max"),
    (VID_VGN_NEW, 0x1A08, "VGN Dragonfly Y2 V2 Pro Max"),
    (VID_VGN_NEW, 0x100A, "VGN Dragonfly Y2 V2 Pro"),
    (VID_VGN_NEW, 0x1A09, "VGN Dragonfly Y2 V2 Pro"),
    (VID_VGN_NEW, 0x100B, "VGN Dragonfly Y2 V2 Plus"),
    (VID_VGN_NEW, 0x1A0A, "VGN Dragonfly Y2 V2 Plus"),
    (VID_VGN_NEW, 0x1017, "VGN Dragonfly F1 V2 Pro"),
    (VID_VGN_NEW, 0x1A14, "VGN Dragonfly F1 V2 Pro"),
    (VID_VGN_NEW, 0x1019, "VGN Dragonfly F1 V2 SE"),
    (VID_VGN_NEW, 0x1A16, "VGN Dragonfly F1 V2 SE"),
    (VID_VGN_NEW, 0x1018, "VGN Dragonfly F1 V2 Plus"),
    (VID_VGN_NEW, 0x1A15, "VGN Dragonfly F1 V2 Plus"),
    (VID_VGN_NEW, 0x101B, "VGN Dragonfly F1 V2 Extreme"),
    (VID_VGN_NEW, 0x1A18, "VGN Dragonfly F1 V2 Extreme"),
    (VID_VGN_NEW, 0x102E, "VGN Falcon 3 Extreme"),
    (VID_VGN_NEW, 0x1A2A, "VGN Falcon 3 Extreme"),
    (VID_VGN_NEW, 0x1037, "VGN Falcon 3 Extreme+"),
    (VID_VGN_NEW, 0x1A29, "VGN Falcon 3 Extreme+"),
    (VID_VGN_NEW, 0x1028, "VGN Dragonfly 3 Ultra"),
    (VID_VGN_NEW, 0x1A25, "VGN Dragonfly 3 Ultra"),
    (VID_VGN_NEW, 0x102F, "VGN Dragonfly F1 V5 Ultra"),
    (VID_VGN_NEW, 0x1A2B, "VGN Dragonfly F1 V5 Ultra"),
    (VID_VGN_NEW, 0x1025, "VGN Dragonfly F1 V5 Turbo"),
    (VID_VGN_NEW, 0x1A22, "VGN Dragonfly F1 V5 Turbo"),
    (VID_VGN_NEW, 0x1026, "VGN Dragonfly F1 V5 Turbo+"),
    (VID_VGN_NEW, 0x1A23, "VGN Dragonfly F1 V5 Turbo+"),
];

/// Name of a VGN mouse that is plugged in but that GearLite cannot control yet.
pub fn unsupported_name(info: &HidDeviceInfo) -> Option<&'static str> {
    let id = (info.vendor_id(), info.product_id());
    UNSUPPORTED.iter().find(|u| (u.0, u.1) == id).map(|u| u.2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::catalog::{lookup_usb, VID_ATK};

    #[test]
    fn same_mid_means_different_mice_per_usb_id() {
        let f2 = lookup(VID_COMPX, 0xFB56, 118, 32).unwrap();
        assert_eq!(f2.name, "VGN Dragonfly F2 Master+");
        assert_eq!(f2.sensor, SensorType::VgnPaw3950);
        assert_eq!(f2.sensor.max_dpi(), 42_000);
        assert_eq!(f2.look, F2_BLACK);

        // MID 43 is only a Dragonfly 3 on the Dragonfly 3 USB IDs.
        assert_eq!(lookup(VID_COMPX, 0xFB58, 118, 43).unwrap().name, "VGN Dragonfly 3 Master");
        assert_eq!(lookup(VID_VGN_NEW, 0x1A05, 118, 43).unwrap().sensor, SensorType::Vgn36k);
        assert_eq!(lookup(VID_COMPX, 0xFB56, 118, 43).unwrap().name, "");
    }

    #[test]
    fn sensor_follows_usb_id_before_mid() {
        let gt = lookup(VID_VGN_NEW, 0x1A1A, 118, 57).unwrap();
        assert_eq!(gt.sensor, SensorType::VgnPaw3955);
        assert!(gt.sensor.uses_extended_dpi());
        assert_eq!(gt.features & feat::DPI_LOCK, feat::DPI_LOCK);
        // Reports MID 3, but the USB ID says Turbo+.
        assert_eq!(lookup(VID_VGN_NEW, 0x1A31, 118, 3).unwrap().name, "VGN Dragonfly F2 Turbo+");

        let se = lookup(VID_COMPX, 0xFB50, 0, 0).unwrap();
        assert_eq!((se.name, se.sensor), ("VGN Dragonfly F1 SE", SensorType::Paw3311));
        assert_eq!(se.features & (feat::XY_DPI | feat::SENSOR_ANGLE), 0);
        assert!(!se.sensor.has_lod());
    }

    #[test]
    fn atk_mice_are_left_to_the_atk_table() {
        assert!(lookup(VID_ATK, 0x102E, 2, 42).is_none());
        assert!(lookup(VID_COMPX, 0xF502, 2, 1).is_none());
        assert_eq!(look_of(VID_COMPX, 0xF502, 2, 2), F1PRO_BLACK);
        assert_eq!(look_of(VID_ATK, 0x102E, 2, 2), Look::default());
    }

    #[test]
    fn tables_have_no_duplicate_ids() {
        for table in [JM_MODELS, DRAGONFLY3_MODELS] {
            for (i, a) in table.iter().enumerate() {
                assert!(!table[i + 1..].iter().any(|b| b.0 == a.0), "MID {} twice", a.0);
            }
        }
        for (i, a) in UNSUPPORTED.iter().enumerate() {
            assert!(!UNSUPPORTED[i + 1..].iter().any(|b| (b.0, b.1) == (a.0, a.1)));
            assert!(lookup_usb(a.0, a.1, 0).is_none(), "{} is in the supported table", a.2);
        }
    }

    #[test]
    fn every_supported_receiver_is_known_as_one() {
        for pid in [0xFB50, 0xFB3E, 0xFB49, 0xFB52, 0xFB54, 0xFB56, 0xFB58] {
            assert!(lookup_usb(VID_COMPX, pid, 0).is_some_and(|e| e.is_dongle), "{pid:04X}");
        }
        for pid in [0x1A05, 0x1A1A, 0x1A2F, 0x102D, 0x1A32, 0x1A31] {
            assert!(lookup_usb(VID_VGN_NEW, pid, 0).is_some_and(|e| e.is_dongle), "{pid:04X}");
        }
        for pid in [0x1005, 0x101D, 0x1034, 0x1032, 0x1038, 0x1036] {
            assert!(lookup_usb(VID_VGN_NEW, pid, 0).is_some_and(|e| !e.is_dongle), "{pid:04X}");
        }
    }
}
