//! Every color, font and spacing of the app. The reasons are in DESIGN.md.

use eframe::egui::{Color32, FontFamily, FontId};

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

// Neutrals are ink, not wine: a tint across every surface reads as red. The text is the cream of the icon.
pub const BG: Color32 = hex(0x0f0e0d); // oklch(16.5% 0.002 72)
pub const BG_SIDE: Color32 = hex(0x171615); // oklch(20% 0.002 72)
pub const BG_RAISED: Color32 = hex(0x222121); // oklch(25% 0.002 72)
pub const BG_HOVER: Color32 = hex(0x2b2a29); // oklch(28.5% 0.002 72)
pub const LINE: Color32 = hex(0x31302f); // oklch(31% 0.002 72)
pub const LINE_STRONG: Color32 = hex(0x656360); // oklch(50% 0.006 72)
pub const TEXT: Color32 = hex(0xeee7de); // oklch(93% 0.014 72)
pub const TEXT_SOFT: Color32 = hex(0xb2ada7); // oklch(75% 0.01 72)
pub const TEXT_OFF: Color32 = hex(0x75716d); // oklch(55% 0.008 72)

// Crimson means conflict or danger, on text, icons and edges; large areas take CONFLICT_FILL.
// The primary action is cream.
pub const CRIMSON: Color32 = hex(0xfe545c); // oklch(68% 0.205 22)
pub const CRIMSON_DEEP: Color32 = hex(0xa91225); // oklch(47% 0.18 23)
pub const PRIMARY: Color32 = hex(0xf0dec9); // oklch(91% 0.035 72)
pub const PRIMARY_HOVER: Color32 = hex(0xfdf0e0); // oklch(96% 0.025 72)
pub const ON_PRIMARY: Color32 = hex(0x181613); // oklch(20% 0.006 72)
pub const ON_DEEP: Color32 = hex(0xfaf4ed); // oklch(97% 0.012 72)
pub const FOCUS: Color32 = hex(0xeeba70); // oklch(82% 0.11 75)

pub const ADDED: Color32 = hex(0x6fc082); // oklch(74% 0.12 150)
pub const MODIFIED: Color32 = hex(0x6db3e4); // oklch(74% 0.1 240)
pub const DELETED: Color32 = hex(0xa7a4a1); // oklch(72% 0.006 72)
pub const CONFLICT_FILL: Color32 = hex(0x421b1d); // oklch(28% 0.06 18)
pub const ADDED_FILL: Color32 = hex(0x173221); // oklch(29% 0.045 155)
pub const MODIFIED_FILL: Color32 = hex(0x163045); // oklch(30% 0.05 245)
pub const DELETED_FILL: Color32 = hex(0x363534); // oklch(33% 0.002 72)
// Dark enough for the comment color to stay readable on top; the underline carries the rest.
pub const CONFLICT_WORD: Color32 = hex(0x67141e); // oklch(34% 0.115 20)
pub const MODIFIED_WORD: Color32 = hex(0x023c62); // oklch(34.5% 0.085 245)
pub const SELECTION: Color32 = hex(0x6a5438); // oklch(46% 0.05 72)

pub const SYNTAX_KEYWORD: Color32 = hex(0x86beee); // oklch(78% 0.09 245)
pub const SYNTAX_STRING: Color32 = hex(0xa2cd8b); // oklch(80% 0.1 135)
pub const SYNTAX_NUMBER: Color32 = hex(0xebb077); // oklch(80% 0.1 65)
pub const SYNTAX_COMMENT: Color32 = hex(0xa5a19c); // oklch(71% 0.008 72)
pub const SYNTAX_FUNCTION: Color32 = hex(0xecce83); // oklch(86% 0.1 88)
pub const SYNTAX_TYPE: Color32 = hex(0x8bd0cb); // oklch(81% 0.07 190)

pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_6: f32 = 24.0;
pub const RADIUS: u8 = 6;
pub const RADIUS_LG: u8 = 10;
/// Height of buttons, fields and menu items.
pub const CONTROL: f32 = 32.0;
/// Height of a line of code.
pub const CODE_LINE: f32 = 20.0;

pub const TEXT_SM: f32 = 13.0;
pub const TEXT_MD: f32 = 14.0;
pub const TEXT_LG: f32 = 18.0;
pub const TEXT_XL: f32 = 22.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    Semibold,
}

pub const WEIGHTS: [(Weight, f32, &str); 3] = [
    (Weight::Regular, 400.0, "regular"),
    (Weight::Medium, 500.0, "medium"),
    (Weight::Semibold, 600.0, "semibold"),
];

pub fn ui_family(weight: Weight) -> FontFamily {
    match weight {
        Weight::Regular => FontFamily::Proportional,
        other => FontFamily::Name(WEIGHTS[other as usize].2.into()),
    }
}

pub fn ui_font(size: f32, weight: Weight) -> FontId {
    FontId::new(size, ui_family(weight))
}

pub fn code_font() -> FontId {
    FontId::new(TEXT_SM, FontFamily::Monospace)
}
