//! Comprehensive QMK / VIA v12 keycode definitions, human-readable labels,
//! and categorized picker tables.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyCategory {
    Basic,
    Modifiers,
    Navigation,
    Function,
    Layers,
    Media,
    QmkSpecial,
    RgbLight,
    Macros,
}

impl KeyCategory {
    pub const ALL: &'static [KeyCategory] = &[
        Self::Basic,
        Self::Modifiers,
        Self::Navigation,
        Self::Function,
        Self::Layers,
        Self::Media,
        Self::QmkSpecial,
        Self::RgbLight,
        Self::Macros,
    ];
}

#[derive(Clone, Copy, Debug)]
pub struct KeyDef {
    pub code: u16,
    pub short: &'static str,
    pub name: &'static str,
    pub cat: KeyCategory,
}

pub const KEY_DEFS: &[KeyDef] = &[
    // Basic
    KeyDef { code: 0x0000, short: "NO", name: "KC_NO (Disabled)", cat: KeyCategory::Basic },
    KeyDef { code: 0x0001, short: "TRNS", name: "KC_TRNS (Transparent)", cat: KeyCategory::Basic },
    KeyDef { code: 0x0004, short: "A", name: "KC_A", cat: KeyCategory::Basic },
    KeyDef { code: 0x0005, short: "B", name: "KC_B", cat: KeyCategory::Basic },
    KeyDef { code: 0x0006, short: "C", name: "KC_C", cat: KeyCategory::Basic },
    KeyDef { code: 0x0007, short: "D", name: "KC_D", cat: KeyCategory::Basic },
    KeyDef { code: 0x0008, short: "E", name: "KC_E", cat: KeyCategory::Basic },
    KeyDef { code: 0x0009, short: "F", name: "KC_F", cat: KeyCategory::Basic },
    KeyDef { code: 0x000A, short: "G", name: "KC_G", cat: KeyCategory::Basic },
    KeyDef { code: 0x000B, short: "H", name: "KC_H", cat: KeyCategory::Basic },
    KeyDef { code: 0x000C, short: "I", name: "KC_I", cat: KeyCategory::Basic },
    KeyDef { code: 0x000D, short: "J", name: "KC_J", cat: KeyCategory::Basic },
    KeyDef { code: 0x000E, short: "K", name: "KC_K", cat: KeyCategory::Basic },
    KeyDef { code: 0x000F, short: "L", name: "KC_L", cat: KeyCategory::Basic },
    KeyDef { code: 0x0010, short: "M", name: "KC_M", cat: KeyCategory::Basic },
    KeyDef { code: 0x0011, short: "N", name: "KC_N", cat: KeyCategory::Basic },
    KeyDef { code: 0x0012, short: "O", name: "KC_O", cat: KeyCategory::Basic },
    KeyDef { code: 0x0013, short: "P", name: "KC_P", cat: KeyCategory::Basic },
    KeyDef { code: 0x0014, short: "Q", name: "KC_Q", cat: KeyCategory::Basic },
    KeyDef { code: 0x0015, short: "R", name: "KC_R", cat: KeyCategory::Basic },
    KeyDef { code: 0x0016, short: "S", name: "KC_S", cat: KeyCategory::Basic },
    KeyDef { code: 0x0017, short: "T", name: "KC_T", cat: KeyCategory::Basic },
    KeyDef { code: 0x0018, short: "U", name: "KC_U", cat: KeyCategory::Basic },
    KeyDef { code: 0x0019, short: "V", name: "KC_V", cat: KeyCategory::Basic },
    KeyDef { code: 0x001A, short: "W", name: "KC_W", cat: KeyCategory::Basic },
    KeyDef { code: 0x001B, short: "X", name: "KC_X", cat: KeyCategory::Basic },
    KeyDef { code: 0x001C, short: "Y", name: "KC_Y", cat: KeyCategory::Basic },
    KeyDef { code: 0x001D, short: "Z", name: "KC_Z", cat: KeyCategory::Basic },
    KeyDef { code: 0x001E, short: "1", name: "KC_1", cat: KeyCategory::Basic },
    KeyDef { code: 0x001F, short: "2", name: "KC_2", cat: KeyCategory::Basic },
    KeyDef { code: 0x0020, short: "3", name: "KC_3", cat: KeyCategory::Basic },
    KeyDef { code: 0x0021, short: "4", name: "KC_4", cat: KeyCategory::Basic },
    KeyDef { code: 0x0022, short: "5", name: "KC_5", cat: KeyCategory::Basic },
    KeyDef { code: 0x0023, short: "6", name: "KC_6", cat: KeyCategory::Basic },
    KeyDef { code: 0x0024, short: "7", name: "KC_7", cat: KeyCategory::Basic },
    KeyDef { code: 0x0025, short: "8", name: "KC_8", cat: KeyCategory::Basic },
    KeyDef { code: 0x0026, short: "9", name: "KC_9", cat: KeyCategory::Basic },
    KeyDef { code: 0x0027, short: "0", name: "KC_0", cat: KeyCategory::Basic },
    KeyDef { code: 0x0028, short: "Ent", name: "KC_ENT (Enter)", cat: KeyCategory::Basic },
    KeyDef { code: 0x0029, short: "Esc", name: "KC_ESC (Escape)", cat: KeyCategory::Basic },
    KeyDef { code: 0x002A, short: "BkSp", name: "KC_BSPC (Backspace)", cat: KeyCategory::Basic },
    KeyDef { code: 0x002B, short: "Tab", name: "KC_TAB", cat: KeyCategory::Basic },
    KeyDef { code: 0x002C, short: "Space", name: "KC_SPC (Space)", cat: KeyCategory::Basic },
    KeyDef { code: 0x002D, short: "-", name: "KC_MINS (- _)", cat: KeyCategory::Basic },
    KeyDef { code: 0x002E, short: "=", name: "KC_EQL (= +)", cat: KeyCategory::Basic },
    KeyDef { code: 0x002F, short: "[", name: "KC_LBRC ([ {)", cat: KeyCategory::Basic },
    KeyDef { code: 0x0030, short: "]", name: "KC_RBRC (] })", cat: KeyCategory::Basic },
    KeyDef { code: 0x0031, short: "\\", name: "KC_BSLS (\\ |)", cat: KeyCategory::Basic },
    KeyDef { code: 0x0033, short: ";", name: "KC_SCLN (; :)", cat: KeyCategory::Basic },
    KeyDef { code: 0x0034, short: "'", name: "KC_QUOT (' \")", cat: KeyCategory::Basic },
    KeyDef { code: 0x0035, short: "`", name: "KC_GRV (` ~)", cat: KeyCategory::Basic },
    KeyDef { code: 0x0036, short: ",", name: "KC_COMM (, <)", cat: KeyCategory::Basic },
    KeyDef { code: 0x0037, short: ".", name: "KC_DOT (. >)", cat: KeyCategory::Basic },
    KeyDef { code: 0x0038, short: "/", name: "KC_SLSH (/ ?)", cat: KeyCategory::Basic },
    KeyDef { code: 0x0039, short: "Caps", name: "KC_CAPS (Caps Lock)", cat: KeyCategory::Basic },

    // Modifiers
    KeyDef { code: 0x00E0, short: "LCtl", name: "KC_LCTL (Left Ctrl)", cat: KeyCategory::Modifiers },
    KeyDef { code: 0x00E1, short: "LSft", name: "KC_LSFT (Left Shift)", cat: KeyCategory::Modifiers },
    KeyDef { code: 0x00E2, short: "LAlt", name: "KC_LALT (Left Alt)", cat: KeyCategory::Modifiers },
    KeyDef { code: 0x00E3, short: "LWin", name: "KC_LGUI (Left Win/Cmd)", cat: KeyCategory::Modifiers },
    KeyDef { code: 0x00E4, short: "RCtl", name: "KC_RCTL (Right Ctrl)", cat: KeyCategory::Modifiers },
    KeyDef { code: 0x00E5, short: "RSft", name: "KC_RSFT (Right Shift)", cat: KeyCategory::Modifiers },
    KeyDef { code: 0x00E6, short: "RAlt", name: "KC_RALT (Right Alt)", cat: KeyCategory::Modifiers },
    KeyDef { code: 0x00E7, short: "RWin", name: "KC_RGUI (Right Win/Cmd)", cat: KeyCategory::Modifiers },
    KeyDef { code: 0x0065, short: "App", name: "KC_APP (Menu)", cat: KeyCategory::Modifiers },

    // Navigation
    KeyDef { code: 0x0046, short: "PrtSc", name: "KC_PSCR (Print Screen)", cat: KeyCategory::Navigation },
    KeyDef { code: 0x0047, short: "ScrLk", name: "KC_SCRL (Scroll Lock)", cat: KeyCategory::Navigation },
    KeyDef { code: 0x0048, short: "Pause", name: "KC_PAUS (Pause)", cat: KeyCategory::Navigation },
    KeyDef { code: 0x0049, short: "Ins", name: "KC_INS (Insert)", cat: KeyCategory::Navigation },
    KeyDef { code: 0x004A, short: "Home", name: "KC_HOME", cat: KeyCategory::Navigation },
    KeyDef { code: 0x004B, short: "PgUp", name: "KC_PGUP (Page Up)", cat: KeyCategory::Navigation },
    KeyDef { code: 0x004C, short: "Del", name: "KC_DEL (Delete)", cat: KeyCategory::Navigation },
    KeyDef { code: 0x004D, short: "End", name: "KC_END", cat: KeyCategory::Navigation },
    KeyDef { code: 0x004E, short: "PgDn", name: "KC_PGDN (Page Down)", cat: KeyCategory::Navigation },
    KeyDef { code: 0x004F, short: "Right", name: "KC_RGHT (Right Arrow)", cat: KeyCategory::Navigation },
    KeyDef { code: 0x0050, short: "Left", name: "KC_LEFT (Left Arrow)", cat: KeyCategory::Navigation },
    KeyDef { code: 0x0051, short: "Down", name: "KC_DOWN (Down Arrow)", cat: KeyCategory::Navigation },
    KeyDef { code: 0x0052, short: "Up", name: "KC_UP (Up Arrow)", cat: KeyCategory::Navigation },

    // Function
    KeyDef { code: 0x003A, short: "F1", name: "KC_F1", cat: KeyCategory::Function },
    KeyDef { code: 0x003B, short: "F2", name: "KC_F2", cat: KeyCategory::Function },
    KeyDef { code: 0x003C, short: "F3", name: "KC_F3", cat: KeyCategory::Function },
    KeyDef { code: 0x003D, short: "F4", name: "KC_F4", cat: KeyCategory::Function },
    KeyDef { code: 0x003E, short: "F5", name: "KC_F5", cat: KeyCategory::Function },
    KeyDef { code: 0x003F, short: "F6", name: "KC_F6", cat: KeyCategory::Function },
    KeyDef { code: 0x0040, short: "F7", name: "KC_F7", cat: KeyCategory::Function },
    KeyDef { code: 0x0041, short: "F8", name: "KC_F8", cat: KeyCategory::Function },
    KeyDef { code: 0x0042, short: "F9", name: "KC_F9", cat: KeyCategory::Function },
    KeyDef { code: 0x0043, short: "F10", name: "KC_F10", cat: KeyCategory::Function },
    KeyDef { code: 0x0044, short: "F11", name: "KC_F11", cat: KeyCategory::Function },
    KeyDef { code: 0x0045, short: "F12", name: "KC_F12", cat: KeyCategory::Function },
    KeyDef { code: 0x0068, short: "F13", name: "KC_F13", cat: KeyCategory::Function },
    KeyDef { code: 0x0069, short: "F14", name: "KC_F14", cat: KeyCategory::Function },
    KeyDef { code: 0x006A, short: "F15", name: "KC_F15", cat: KeyCategory::Function },
    KeyDef { code: 0x006B, short: "F16", name: "KC_F16", cat: KeyCategory::Function },

    // Layers (QMK v12 keycode ranges: MO=0x5220, TG=0x5260, TO=0x5200, DF=0x5240, TT=0x52C0)
    KeyDef { code: 0x5220, short: "MO(0)", name: "Momentary Layer 0", cat: KeyCategory::Layers },
    KeyDef { code: 0x5221, short: "MO(1)", name: "Momentary Layer 1", cat: KeyCategory::Layers },
    KeyDef { code: 0x5222, short: "MO(2)", name: "Momentary Layer 2", cat: KeyCategory::Layers },
    KeyDef { code: 0x5223, short: "MO(3)", name: "Momentary Layer 3", cat: KeyCategory::Layers },
    KeyDef { code: 0x5260, short: "TG(0)", name: "Toggle Layer 0", cat: KeyCategory::Layers },
    KeyDef { code: 0x5261, short: "TG(1)", name: "Toggle Layer 1", cat: KeyCategory::Layers },
    KeyDef { code: 0x5262, short: "TG(2)", name: "Toggle Layer 2", cat: KeyCategory::Layers },
    KeyDef { code: 0x5263, short: "TG(3)", name: "Toggle Layer 3", cat: KeyCategory::Layers },
    KeyDef { code: 0x5200, short: "TO(0)", name: "Switch To Layer 0", cat: KeyCategory::Layers },
    KeyDef { code: 0x5201, short: "TO(1)", name: "Switch To Layer 1", cat: KeyCategory::Layers },
    KeyDef { code: 0x5202, short: "TO(2)", name: "Switch To Layer 2", cat: KeyCategory::Layers },
    KeyDef { code: 0x5203, short: "TO(3)", name: "Switch To Layer 3", cat: KeyCategory::Layers },
    KeyDef { code: 0x5240, short: "DF(0)", name: "Default Layer 0", cat: KeyCategory::Layers },
    KeyDef { code: 0x5241, short: "DF(1)", name: "Default Layer 1", cat: KeyCategory::Layers },
    KeyDef { code: 0x52C1, short: "TT(1)", name: "Tap-Toggle Layer 1", cat: KeyCategory::Layers },
    KeyDef { code: 0x52C2, short: "TT(2)", name: "Tap-Toggle Layer 2", cat: KeyCategory::Layers },

    // Media & System
    KeyDef { code: 0x00A8, short: "Mute", name: "KC_MUTE (Volume Mute)", cat: KeyCategory::Media },
    KeyDef { code: 0x00A9, short: "Vol+", name: "KC_VOLU (Volume Up)", cat: KeyCategory::Media },
    KeyDef { code: 0x00AA, short: "Vol-", name: "KC_VOLD (Volume Down)", cat: KeyCategory::Media },
    KeyDef { code: 0x00AB, short: "Next", name: "KC_MNXT (Next Track)", cat: KeyCategory::Media },
    KeyDef { code: 0x00AC, short: "Prev", name: "KC_MPRV (Prev Track)", cat: KeyCategory::Media },
    KeyDef { code: 0x00AD, short: "Stop", name: "KC_MSTP (Media Stop)", cat: KeyCategory::Media },
    KeyDef { code: 0x00AE, short: "Play", name: "KC_MPLY (Play/Pause)", cat: KeyCategory::Media },
    KeyDef { code: 0x00BD, short: "Bri+", name: "KC_BRIU (Brightness Up)", cat: KeyCategory::Media },
    KeyDef { code: 0x00BE, short: "Bri-", name: "KC_BRID (Brightness Down)", cat: KeyCategory::Media },
    KeyDef { code: 0x00B2, short: "Calc", name: "KC_CALC (Calculator)", cat: KeyCategory::Media },

    // QMK Special (v12 quantum keycodes)
    KeyDef { code: 0x7C16, short: "GrvEsc", name: "QK_GESC (Grave / Escape)", cat: KeyCategory::QmkSpecial },
    KeyDef { code: 0x7C00, short: "BOOT", name: "QK_BOOT (Jump to Bootloader)", cat: KeyCategory::QmkSpecial },
    KeyDef { code: 0x7C01, short: "DEBUG", name: "QK_DEBUG", cat: KeyCategory::QmkSpecial },
    KeyDef { code: 0x7C02, short: "EECLR", name: "EE_CLR (Clear EEPROM)", cat: KeyCategory::QmkSpecial },
    KeyDef { code: 0x7C03, short: "REBOOT", name: "QK_REBOOT", cat: KeyCategory::QmkSpecial },
    KeyDef { code: 0x7C73, short: "CW_TOG", name: "Caps Word Toggle", cat: KeyCategory::QmkSpecial },
    KeyDef { code: 0x7013, short: "NKRO", name: "Magic Toggle NKRO", cat: KeyCategory::QmkSpecial },

    // RGBLight / Underglow (QMK v12 keycodes 0x7820..0x782A)
    KeyDef { code: 0x7820, short: "RGBTog", name: "UG_TOGG (RGB Toggle)", cat: KeyCategory::RgbLight },
    KeyDef { code: 0x7821, short: "RGBMod", name: "UG_NEXT (RGB Mode +)", cat: KeyCategory::RgbLight },
    KeyDef { code: 0x7822, short: "RGBRmd", name: "UG_PREV (RGB Mode -)", cat: KeyCategory::RgbLight },
    KeyDef { code: 0x7823, short: "Hue+", name: "UG_HUEU (Hue +)", cat: KeyCategory::RgbLight },
    KeyDef { code: 0x7824, short: "Hue-", name: "UG_HUED (Hue -)", cat: KeyCategory::RgbLight },
    KeyDef { code: 0x7825, short: "Sat+", name: "UG_SATU (Saturation +)", cat: KeyCategory::RgbLight },
    KeyDef { code: 0x7826, short: "Sat-", name: "UG_SATD (Saturation -)", cat: KeyCategory::RgbLight },
    KeyDef { code: 0x7827, short: "Val+", name: "UG_VALU (Brightness +)", cat: KeyCategory::RgbLight },
    KeyDef { code: 0x7828, short: "Val-", name: "UG_VALD (Brightness -)", cat: KeyCategory::RgbLight },
    KeyDef { code: 0x7829, short: "Spd+", name: "UG_SPDU (Speed +)", cat: KeyCategory::RgbLight },
    KeyDef { code: 0x782A, short: "Spd-", name: "UG_SPDD (Speed -)", cat: KeyCategory::RgbLight },

    // VIA Macros (v12: QK_MACRO_0 = 0x7700..0x770F)
    KeyDef { code: 0x7700, short: "M0", name: "VIA Macro 0", cat: KeyCategory::Macros },
    KeyDef { code: 0x7701, short: "M1", name: "VIA Macro 1", cat: KeyCategory::Macros },
    KeyDef { code: 0x7702, short: "M2", name: "VIA Macro 2", cat: KeyCategory::Macros },
    KeyDef { code: 0x7703, short: "M3", name: "VIA Macro 3", cat: KeyCategory::Macros },
    KeyDef { code: 0x7704, short: "M4", name: "VIA Macro 4", cat: KeyCategory::Macros },
    KeyDef { code: 0x7705, short: "M5", name: "VIA Macro 5", cat: KeyCategory::Macros },
    KeyDef { code: 0x7706, short: "M6", name: "VIA Macro 6", cat: KeyCategory::Macros },
    KeyDef { code: 0x7707, short: "M7", name: "VIA Macro 7", cat: KeyCategory::Macros },
    KeyDef { code: 0x7708, short: "M8", name: "VIA Macro 8", cat: KeyCategory::Macros },
    KeyDef { code: 0x7709, short: "M9", name: "VIA Macro 9", cat: KeyCategory::Macros },
    KeyDef { code: 0x770A, short: "M10", name: "VIA Macro 10", cat: KeyCategory::Macros },
    KeyDef { code: 0x770B, short: "M11", name: "VIA Macro 11", cat: KeyCategory::Macros },
    KeyDef { code: 0x770C, short: "M12", name: "VIA Macro 12", cat: KeyCategory::Macros },
    KeyDef { code: 0x770D, short: "M13", name: "VIA Macro 13", cat: KeyCategory::Macros },
    KeyDef { code: 0x770E, short: "M14", name: "VIA Macro 14", cat: KeyCategory::Macros },
    KeyDef { code: 0x770F, short: "M15", name: "VIA Macro 15", cat: KeyCategory::Macros },
];

pub fn short_label(kc: u16) -> std::borrow::Cow<'static, str> {
    use std::borrow::Cow;
    if let Some(def) = KEY_DEFS.iter().find(|k| k.code == kc) {
        return Cow::Borrowed(def.short);
    }
    // QMK Layer-Tap LT(layer, kc): 0x4000..0x4FFF
    if (0x4000..=0x4FFF).contains(&kc) {
        let layer = (kc >> 8) & 0x0F;
        let basic = kc & 0xFF;
        return Cow::Owned(format!("LT{layer}\n{}", short_label(basic)));
    }
    // QMK Mod-Tap MT(mod, kc): 0x2000..0x3FFF
    if (0x2000..=0x3FFF).contains(&kc) {
        let basic = kc & 0xFF;
        return Cow::Owned(format!("MT\n{}", short_label(basic)));
    }
    // QMK Modded keycode: 0x0100..0x1FFF
    if (0x0100..=0x1FFF).contains(&kc) {
        let mods = (kc >> 8) & 0x1F;
        let basic = kc & 0xFF;
        let mut p = String::new();
        if mods & 0x01 != 0 { p.push('C'); }
        if mods & 0x02 != 0 { p.push('S'); }
        if mods & 0x04 != 0 { p.push('A'); }
        if mods & 0x08 != 0 { p.push('G'); }
        return Cow::Owned(format!("{p}+{}", short_label(basic)));
    }
    // MO / TG / TO / DF fallback for older VIA v9/v11
    if (0x5220..=0x523F).contains(&kc) {
        return Cow::Owned(format!("MO({})", kc - 0x5220));
    }
    if (0x5260..=0x527F).contains(&kc) {
        return Cow::Owned(format!("TG({})", kc - 0x5260));
    }
    if (0x7700..=0x771F).contains(&kc) {
        return Cow::Owned(format!("M{}", kc - 0x7700));
    }
    Cow::Owned(format!("0x{kc:04X}"))
}
