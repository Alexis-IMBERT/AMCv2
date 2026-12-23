/// Color of a symbol or of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }
}

impl Color {
    pub const BLACK: Self = Self::new(0, 0, 0);
    pub const WHITE: Self = Self::new(255, 255, 255);

    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    /// Reads `#f00`, `#ff0000`, `#ffff00000000` or a common name.
    pub fn parse(text: &str) -> Option<Self> {
        let Some(digits) = text.strip_prefix('#') else {
            return named(text);
        };
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) || !matches!(digits.len(), 3 | 6 | 9 | 12)
        {
            return None;
        }
        let length = digits.len() / 3;
        let largest = f64::from(16u32.pow(length as u32) - 1);
        let level = |i: usize| {
            let level = u32::from_str_radix(&digits[i * length..(i + 1) * length], 16).ok()?;
            Some((f64::from(level) / largest * 255.0).round() as u8)
        };
        Some(Self::new(level(0)?, level(1)?, level(2)?))
    }
}

/// Names of GTK, which are those of X11.
fn named(name: &str) -> Option<Color> {
    Some(match name.to_ascii_lowercase().as_str() {
        "black" => Color::BLACK,
        "white" => Color::WHITE,
        "red" => Color::new(255, 0, 0),
        "green" => Color::new(0, 255, 0),
        "blue" => Color::new(0, 0, 255),
        "yellow" => Color::new(255, 255, 0),
        "cyan" => Color::new(0, 255, 255),
        "magenta" => Color::new(255, 0, 255),
        "orange" => Color::new(255, 165, 0),
        "purple" => Color::new(160, 32, 240),
        "brown" => Color::new(165, 42, 42),
        "pink" => Color::new(255, 192, 203),
        "gray" | "grey" => Color::new(190, 190, 190),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_colors() {
        let red = Some(Color::new(255, 0, 0));
        for text in ["red", "Red", "#f00", "#ff0000", "#FFFF00000000"] {
            assert_eq!(Color::parse(text), red, "{text}");
        }
        for text in ["", "#", "#ff", "#gg0000", "#é0000", "reddish"] {
            assert_eq!(Color::parse(text), None, "{text}");
        }
    }
}
