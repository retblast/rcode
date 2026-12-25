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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_palette_rgb_from_hex_valid_and_invalid() -> Result<()> {
        let c = Rgb::from_hex("#357BD4")?;
        assert_eq!(c, Rgb::new(0x35, 0x7b, 0xd4));
        assert!(Rgb::from_hex("357bd4").is_err());
        assert!(Rgb::from_hex("#12345").is_err());
        assert!(Rgb::from_hex("#zzzzzz").is_err());
        Ok(())
    }

    #[test]
    fn test_palette_presets_all_parse() -> Result<()> {
        for preset in PRESETS {
            let _rgb = Rgb::from_hex(preset.hex)?;
        }
        Ok(())
    }
}
