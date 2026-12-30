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

// Red is the brand, never a state: only as a solid shape with cream on it, like the icon.
pub const PRIMARY: Color32 = hex(0xc21628); // oklch(52% 0.2 24)
pub const PRIMARY_HOVER: Color32 = hex(0xcc2631); // oklch(55% 0.2 24)
pub const ON_PRIMARY: Color32 = hex(0xfaf4ed); // oklch(97% 0.012 72)
// Amber asks for attention: conflicts, failures and what deletes. Always next to the words that say so.
pub const ALERT: Color32 = hex(0xf5ad53); // oklch(80% 0.135 70)
pub const ALERT_FILL: Color32 = hex(0x3e290f); // oklch(30% 0.05 68)
// Dark enough for the comment color to stay readable on top; the outline carries the rest.
pub const ALERT_WORD: Color32 = hex(0x4f320e); // oklch(34.5% 0.065 68)
pub const FOCUS: Color32 = hex(0xf0dec9); // oklch(91% 0.035 72)

pub const ADDED: Color32 = hex(0x6fc082); // oklch(74% 0.12 150)
pub const MODIFIED: Color32 = hex(0x6db3e4); // oklch(74% 0.1 240)
pub const DELETED: Color32 = hex(0xa7a4a1); // oklch(72% 0.006 72)
pub const ADDED_FILL: Color32 = hex(0x173221); // oklch(29% 0.045 155)
pub const MODIFIED_FILL: Color32 = hex(0x163045); // oklch(30% 0.05 245)
pub const DELETED_FILL: Color32 = hex(0x363534); // oklch(33% 0.002 72)
pub const MODIFIED_WORD: Color32 = hex(0x023c62); // oklch(34.5% 0.085 245)
/// How much of its color a change keeps in the merge once it is settled.
pub const SETTLED: f32 = 0.4;
pub const SELECTION: Color32 = hex(0x423b67); // oklch(38% 0.075 290)

pub const SYNTAX_KEYWORD: Color32 = hex(0x86beee); // oklch(78% 0.09 245)
pub const SYNTAX_STRING: Color32 = hex(0xa2cd8b); // oklch(80% 0.1 135)
pub const SYNTAX_NUMBER: Color32 = hex(0xd8abe2); // oklch(80% 0.09 320)
pub const SYNTAX_COMMENT: Color32 = hex(0xa5a19c); // oklch(71% 0.008 72)
pub const SYNTAX_FUNCTION: Color32 = hex(0xe0db95); // oklch(88% 0.09 105)
pub const SYNTAX_TYPE: Color32 = hex(0x8bd0cb); // oklch(81% 0.07 190)

// The color of a commit hash, by its first digit: eight hues away from red and amber, light and then
// deep. It tells commits apart, never a state.
pub const HASH: [Color32; 16] = [
    hex(0xd8cc87), // oklch(84% 0.09 100)
    hex(0xb7d799), // oklch(84% 0.09 130)
    hex(0x96ddb6), // oklch(84% 0.09 160)
    hex(0x80ded7), // oklch(84% 0.09 190)
    hex(0x84d9f3), // oklch(84% 0.09 220)
    hex(0xa6cffa), // oklch(84% 0.075 250)
    hex(0xc5c4fa), // oklch(84% 0.075 285)
    hex(0xe9b7eb), // oklch(84% 0.09 325)
    hex(0xa99a3c), // oklch(68% 0.115 100)
    hex(0x81a657), // oklch(68% 0.115 130)
    hex(0x4eae80), // oklch(68% 0.115 160)
    hex(0x12aea8), // oklch(68% 0.115 190)
    hex(0x27a8c9), // oklch(68% 0.115 220)
    hex(0x5e9ddc), // oklch(68% 0.115 250)
    hex(0x918edc), // oklch(68% 0.115 285)
    hex(0xbc7fbf), // oklch(68% 0.115 325)
];

/// The lanes of the commit tree, in an order that keeps neighbors apart for color-blind readers too.
/// They only help to follow a line.
pub const LANES: [Color32; 5] = [
    hex(0x5ca5e1), // oklch(70% 0.115 245)
    hex(0xaaa23f), // oklch(70% 0.12 105)
    hex(0x8581d2), // oklch(64% 0.12 285)
    hex(0x59b47d), // oklch(70% 0.12 155)
    hex(0xb576c3), // oklch(66% 0.13 320)
];

/// From where a bar starts to where its value ends.
pub type Fade = [Color32; 2];

/// Commits, in time and by author: a blue a step toward violet from the one of a modified file.
pub const CHART_COMMITS: Fade = [hex(0x3f70ad), hex(0xb8d7ff)]; // oklch(54% 0.11 255), oklch(87% 0.065 255)
pub const CHART_COMMITS_OVER: Fade = [hex(0x5a8ed1), hex(0xdfedfe)]; // oklch(64% 0.115 255), oklch(94% 0.028 255)
/// Commits in an hour, from few to many, and the text on each.
pub const CHART_HOURS: [[Color32; 2]; 4] =
    [[hex(0x263951), TEXT], [hex(0x385c8a), TEXT], [hex(0x6b9ede), BG], [hex(0xb8d7ff), BG]];
/// Files, by extension and by how often they change.
pub const CHART_FILES: Fade = [hex(0x695ca3), hex(0xbcb3fa)]; // oklch(52% 0.11 290), oklch(80% 0.1 290)
/// The authors that share a bar.
pub const CHART_OTHERS: Fade = [hex(0x4e4d4b), hex(0x7d7a76)]; // oklch(42% 0.004 72), oklch(58% 0.006 72)
/// Branches lose color as they age.
pub const CHART_AGES: [Fade; 4] = [
    [hex(0x29889c), hex(0x72e9da)], // oklch(58% 0.09 215), oklch(86% 0.11 185)
    [hex(0x237486), hex(0x55c2bc)], // oklch(52% 0.08 215), oklch(75% 0.1 190)
    [hex(0x316673), hex(0x4c9f9e)], // oklch(48% 0.06 215), oklch(65% 0.08 195)
    [hex(0x415d64), hex(0x507e80)], // oklch(46% 0.035 215), oklch(56% 0.05 200)
];
/// From top to bottom. Close enough to be felt as light, not seen as color.
pub const PANEL: Fade = [hex(0x1d1b1a), hex(0x131312)]; // oklch(22.5% 0.003 72), oklch(18.5% 0.002 72)
/// Where a column could reach, stronger at the base.
pub const TRACK: Fade = [Color32::TRANSPARENT, LINE];

/// A color of state as a bar: it starts sunk in the panel.
pub fn state_fade(color: Color32) -> Fade {
    [color.lerp_to_gamma(BG_SIDE, 0.45), color]
}

pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_6: f32 = 24.0;
/// Of a mark inside a line of code.
pub const RADIUS_SM: u8 = 3;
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

#[cfg(test)]
mod tests {
    use eframe::egui::{Rgba, ecolor::hsv_from_rgb};

    use super::*;

    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |color: Color32| {
            let [r, g, b, _] = Rgba::from(color).to_array();
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        light(a).max(light(b)) / light(a).min(light(b))
    }

    #[test]
    fn spec_0019_ca_01_text_can_be_read_on_the_brand_and_on_a_conflict() {
        let mut pairs = vec![(ON_PRIMARY, PRIMARY), (ON_PRIMARY, PRIMARY_HOVER)];
        pairs.extend([BG, BG_SIDE, BG_RAISED, BG_HOVER, ALERT_FILL, PANEL[0]].map(|fill| (ALERT, fill)));
        pairs.extend([BG, BG_HOVER].into_iter().flat_map(|fill| [(MODIFIED, fill), (ADDED, fill)]));
        for fill in [ALERT_FILL, ALERT_WORD] {
            let code = [SYNTAX_KEYWORD, SYNTAX_STRING, SYNTAX_NUMBER, SYNTAX_COMMENT, SYNTAX_FUNCTION];
            pairs.extend(code.map(|color| (color, fill)));
            pairs.extend([TEXT, SYNTAX_TYPE].map(|color| (color, fill)));
        }
        for (text, fill) in pairs {
            assert!(contrast(text, fill) >= 4.5, "{text:?} on {fill:?}: {}", contrast(text, fill));
        }
    }

    #[test]
    fn spec_0019_ca_02_only_the_brand_is_red_and_only_what_needs_attention_is_amber() {
        // As the eye reads them: on the encoded values, not on the linear ones.
        let hsv =
            |color: Color32| hsv_from_rgb([color.r(), color.g(), color.b()].map(|c| f32::from(c) / 255.0));
        let chroma = |c: Color32| c.r().max(c.g()).max(c.b()) - c.r().min(c.g()).min(c.b());
        let apart = |a: Color32, b: Color32| {
            let gap = (hsv(a).0 - hsv(b).0).abs() * 360.0;
            gap.min(360.0 - gap)
        };
        assert!(apart(ALERT, PRIMARY) >= 30.0);
        let mut others = vec![ADDED, MODIFIED, DELETED, FOCUS, SELECTION];
        others.extend([ADDED_FILL, MODIFIED_FILL, DELETED_FILL, MODIFIED_WORD]);
        others.extend([SYNTAX_KEYWORD, SYNTAX_STRING, SYNTAX_NUMBER, SYNTAX_COMMENT]);
        others.extend([SYNTAX_FUNCTION, SYNTAX_TYPE]);
        others.extend(HASH);
        others.extend(LANES);
        others.extend(CHART_AGES.into_iter().flatten());
        others.extend([CHART_COMMITS, CHART_COMMITS_OVER, CHART_FILES, CHART_OTHERS].into_iter().flatten());
        others.extend(CHART_HOURS.map(|[fill, _]| fill));
        // The cream and the neutrals are too pale to have a hue the eye would name.
        for color in others.into_iter().filter(|color| chroma(*color) > 43) {
            assert!(apart(color, PRIMARY) >= 40.0, "{color:?} is red");
            assert!(apart(color, ALERT) >= 15.0, "{color:?} is amber");
        }
    }
}
