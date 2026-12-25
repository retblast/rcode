use crate::error::{Error, Result};

pub const DEFAULT_ACCENT: Rgb = Rgb::new(0x35, 0x7b, 0xd4);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(raw: &str) -> Result<Self> {
        let trimmed = raw.trim();
        let Some(hex) = trimmed.strip_prefix('#') else {
            return Err(Error::invalid_color(raw));
        };
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::invalid_color(raw));
        }
        let r = u8::from_str_radix(&hex[0..2], 16).map_err(|_| Error::invalid_color(raw))?;
        let g = u8::from_str_radix(&hex[2..4], 16).map_err(|_| Error::invalid_color(raw))?;
        let b = u8::from_str_radix(&hex[4..6], 16).map_err(|_| Error::invalid_color(raw))?;
        Ok(Self { r, g, b })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn mix(self, other: Self, weight: f32) -> Self {
        let w = weight.clamp(0.0, 1.0);
        let inv = 1.0 - w;
        let r = (f32::from(self.r) * w + f32::from(other.r) * inv).round() as u8;
        let g = (f32::from(self.g) * w + f32::from(other.g) * inv).round() as u8;
        let b = (f32::from(self.b) * w + f32::from(other.b) * inv).round() as u8;
        Self { r, g, b }
    }

    pub fn relative_luminance(self) -> f64 {
        let lin = |channel: u8| {
            let s = f64::from(channel) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(self.r) + 0.7152 * lin(self.g) + 0.0722 * lin(self.b)
    }

    pub fn contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }
}

impl Default for Rgb {
    fn default() -> Self {
        DEFAULT_ACCENT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccentPreset {
    pub name: &'static str,
    pub hex: &'static str,
}

pub const PRESETS: &[AccentPreset] = &[
    AccentPreset {
        name: "Blue",
        hex: "#3584e4",
    },
    AccentPreset {
        name: "Teal",
        hex: "#009192",
    },
    AccentPreset {
        name: "Green",
        hex: "#329652",
    },
    AccentPreset {
        name: "Amber",
        hex: "#d58d13",
    },
    AccentPreset {
        name: "Orange",
        hex: "#d04c25",
    },
    AccentPreset {
        name: "Rose",
        hex: "#ce4774",
    },
    AccentPreset {
        name: "Violet",
        hex: "#855cd6",
    },
    AccentPreset {
        name: "Slate",
        hex: "#607386",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccentPalette {
    pub accent: Rgb,
    pub ink: Rgb,
    pub glass_base: Rgb,
    pub utility_base: Rgb,
    pub frost_base: Rgb,
    pub droplet_tint: Rgb,
}

impl AccentPalette {
    pub fn from_accent(accent: Rgb) -> Self {
        let deep = Rgb::new(0x10, 0x20, 0x2e);
        let mut ink = accent.mix(deep, 0.66);
        let paper = Rgb::new(0xff, 0xfe, 0xfc);
        if ink.contrast_ratio(paper) < 4.5 {
            ink = ink.mix(deep, 0.35);
        }
        if ink.contrast_ratio(paper) < 4.5 {
            ink = deep;
        }
        let glass_base = accent.mix(Rgb::new(0xfa, 0xfa, 0xf9), 0.08);
        let utility_base = accent.mix(Rgb::new(0xec, 0xee, 0xf2), 0.08);
        let frost_base = accent.mix(Rgb::new(0xfd, 0xff, 0xfd), 0.08);
        let droplet_tint = accent.mix(Rgb::new(0xe5, 0xf2, 0xfb), 0.18);
        Self {
            accent,
            ink,
            glass_base,
            utility_base,
            frost_base,
            droplet_tint,
        }
    }

    pub fn to_css(self, ui_font: &str, mono_font: &str, serif_font: &str) -> String {
        let accent = self.accent.to_hex();
        let ink = self.ink.to_hex();
        let glass = self.glass_base.to_hex();
        let utility = self.utility_base.to_hex();
        let frost = self.frost_base.to_hex();
        let droplet = self.droplet_tint.to_hex();

        let mut css = format!(
            "\
.rcode-frame {{
	background: linear-gradient(145deg, alpha({glass}, 0.80), alpha({utility}, 0.72));
}}
.rcode-sidebar {{
	background: linear-gradient(145deg, alpha(#ffffff, 0.16), alpha({accent}, 0.10));
}}
.rcode-tree-row.selected,
.rcode-seg-btn:checked,
.rcode-tab.current,
.rcode-tab.peer,
.rcode-icon-btn:checked,
.rcode-icon-btn.selected,
.rcode-status-btn:checked {{
	color: {ink};
}}
.rcode-accent-dot,
.rcode-dirty-dot {{
	background-color: {accent};
}}
.rcode-droplet {{
	color: {ink};
	background: linear-gradient(180deg, alpha(#ffffff, 0.90), alpha({droplet}, 0.86));
}}
.rcode-droplet:hover {{
	background: linear-gradient(180deg, alpha(#ffffff, 0.96), alpha({droplet}, 0.96));
}}
.rcode-git-badge {{
	color: {ink};
}}
popover > contents {{
	background-color: alpha({frost}, 0.92);
}}
.rcode-menu-item:hover,
.rcode-menu-item:focus {{
	background-color: alpha({accent}, 0.14);
	color: {ink};
}}
.rcode-search-entry:focus-within {{
	border-color: {accent};
	box-shadow: 0 0 0 2px alpha({accent}, 0.22);
}}
button:focus-visible,
togglebutton:focus-visible,
menubutton:focus-visible {{
	outline-color: {ink};
}}
"
        );

        if !ui_font.trim().is_empty() {
            css.push_str(&format!(
                "window.rcode-window {{ font-family: \"{}\", system-ui, sans-serif; }}\n",
                escape_css_str(ui_font)
            ));
        }
        if !mono_font.trim().is_empty() {
            css.push_str(&format!(
				".rcode-editor-view, .rcode-term-output, .rcode-term-entry, .rcode-term-prompt, .rcode-term-cwd {{ font-family: \"{}\", monospace; }}\n",
				escape_css_str(mono_font)
			));
        }
        if !serif_font.trim().is_empty() {
            css.push_str(&format!(
                ".rcode-serif {{ font-family: \"{}\", serif; }}\n",
                escape_css_str(serif_font)
            ));
        }

        css
    }
}

impl Default for AccentPalette {
    fn default() -> Self {
        Self::from_accent(DEFAULT_ACCENT)
    }
}

fn escape_css_str(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_palette_rgb_from_hex_valid_and_invalid() -> Result<()> {
        let c = Rgb::from_hex("#357BD4")?;
        assert_eq!(c, Rgb::new(0x35, 0x7b, 0xd4));
        assert_eq!(c.to_hex(), "#357bd4");
        assert!(Rgb::from_hex("357bd4").is_err());
        assert!(Rgb::from_hex("#12345").is_err());
        assert!(Rgb::from_hex("#zzzzzz").is_err());
        Ok(())
    }

    #[test]
    fn test_palette_accent_ink_meets_wcag_contrast_on_paper() -> Result<()> {
        let paper = Rgb::new(0xff, 0xfe, 0xfc);
        for preset in PRESETS {
            let accent = Rgb::from_hex(preset.hex)?;
            let palette = AccentPalette::from_accent(accent);
            assert!(
                palette.ink.contrast_ratio(paper) >= 4.5,
                "preset {} ink failed 4.5:1",
                preset.name
            );
        }
        let very_light = Rgb::from_hex("#f4f6f8")?;
        let palette = AccentPalette::from_accent(very_light);
        assert!(palette.ink.contrast_ratio(paper) >= 4.5);
        Ok(())
    }

    #[test]
    fn test_palette_to_css_contains_accent_and_font_overrides() -> Result<()> {
        let palette = AccentPalette::from_accent(Rgb::from_hex("#009192")?);
        let css = palette.to_css("Inter", "JetBrains Mono", "");
        assert!(css.contains("#009192"));
        assert!(css.contains("Inter"));
        assert!(css.contains("JetBrains Mono"));
        assert!(!css.contains(".rcode-serif"));
        Ok(())
    }
}
