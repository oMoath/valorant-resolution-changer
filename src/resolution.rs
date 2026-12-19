//! Resolution values, the built-in preset list and parsing of typed input.

use std::fmt;

/// A display resolution in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

impl Resolution {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// The form stored in `config.json` and shown in dropdowns: `1920x1080`.
    pub fn key(self) -> String {
        format!("{}x{}", self.width, self.height)
    }

    /// The form shown on buttons: `1920 × 1080`.
    pub fn label(self) -> String {
        format!("{} × {}", self.width, self.height)
    }

    /// A short aspect-ratio hint such as `16:9`, `4:3` or `1.45:1`.
    pub fn aspect_label(self) -> String {
        if self.width == 0 || self.height == 0 {
            return String::from("—");
        }
        let d = gcd(self.width, self.height);
        let (a, b) = (self.width / d, self.height / d);
        match (a, b) {
            (8, 5) => String::from("16:10"),
            (a, b) if a <= 21 && b <= 21 => format!("{a}:{b}"),
            _ => format!("{:.2}:1", f64::from(self.width) / f64::from(self.height)),
        }
    }
}

impl fmt::Display for Resolution {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{}", self.width, self.height)
    }
}

const fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// Preset resolutions shown on the main page, in display order.
pub const QUICK_LIST: [Resolution; 14] = [
    Resolution::new(1920, 1080),
    Resolution::new(2560, 1440),
    Resolution::new(1920, 1440),
    Resolution::new(1620, 1080),
    Resolution::new(1568, 1080),
    Resolution::new(1440, 1080),
    Resolution::new(1600, 1080),
    Resolution::new(1280, 1080),
    Resolution::new(1350, 1080),
    Resolution::new(1280, 1024),
    Resolution::new(1080, 1080),
    Resolution::new(1280, 960),
    Resolution::new(1024, 768),
    Resolution::new(800, 1080),
];

/// Most saved custom resolutions kept in the config.
pub const MAX_CUSTOM_RES: usize = 6;

/// Whether `key` (as in `1920x1080`) is one of the presets.
pub fn is_preset_key(key: &str) -> bool {
    QUICK_LIST.iter().any(|r| r.key() == key)
}

/// Turns Arabic-Indic digits (٠-٩ and ۰-۹) into 0-9. The Python version
/// accepted them, so this one does too.
fn to_ascii_digit(c: char) -> char {
    let zero = match c {
        '\u{0660}'..='\u{0669}' => 0x0660,
        '\u{06F0}'..='\u{06F9}' => 0x06F0,
        _ => return c,
    };
    char::from(b'0' + (c as u32 - zero) as u8)
}

/// Parses typed input like `1440x1080`, `1440 x 1080`, `1440,1080` or
/// `1440 1080`. Each number needs 2 to 5 digits. Same rules as the old regex
/// `^(\d{2,5})\s*[x, ]\s*(\d{2,5})$`, so a capital `X` doesn't count.
pub fn parse_resolution(text: &str) -> Option<Resolution> {
    let text: String = text.trim().chars().map(to_ascii_digit).collect();
    let digit = |c: char| c.is_ascii_digit();

    let rest = text.trim_start_matches(digit);
    let width = &text[..text.len() - rest.len()];
    let separator = rest.trim_end_matches(digit);
    let height = &rest[separator.len()..];

    let separator_ok = match separator.trim() {
        "x" | "," => true,
        "" => separator.contains(' '),
        _ => false,
    };
    if !separator_ok || !(2..=5).contains(&width.len()) || !(2..=5).contains(&height.len()) {
        return None;
    }
    Some(Resolution::new(width.parse().ok()?, height.parse().ok()?))
}

/// Parses a stored config key (`1920x1080`) the way the original did with
/// `split("x")` and `int()`. Malformed entries give `None`.
pub fn parse_key(key: &str) -> Option<Resolution> {
    let (w, h) = key.split_once('x')?;
    if h.contains('x') {
        return None;
    }
    Some(Resolution::new(
        w.trim().parse().ok()?,
        h.trim().parse().ok()?,
    ))
}

/// `1920x1080` → `1920 × 1080`; text that is not a stored key is returned
/// unchanged.
pub fn label_for_key(key: &str) -> String {
    parse_key(key).map_or_else(|| key.to_owned(), Resolution::label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_for_keys() {
        assert_eq!(label_for_key("1440x1080"), "1440 × 1080");
        assert_eq!(label_for_key("custom"), "custom");
    }

    #[test]
    fn parses_accepted_forms() {
        let r = Some(Resolution::new(1440, 1080));
        assert_eq!(parse_resolution("1440x1080"), r);
        assert_eq!(parse_resolution("  1440 x 1080  "), r);
        assert_eq!(parse_resolution("1440,1080"), r);
        assert_eq!(parse_resolution("1440 1080"), r);
        assert_eq!(parse_resolution("1440\t 1080"), r);
        assert_eq!(parse_resolution("1440\t,\t1080"), r);
        assert_eq!(parse_resolution("١٤٤٠x١٠٨٠"), r);
        assert_eq!(
            parse_resolution("10x99999"),
            Some(Resolution::new(10, 99_999))
        );
    }

    #[test]
    fn rejects_what_the_original_pattern_rejects() {
        for bad in [
            "",
            "1440",
            "1440X1080",
            "1440xx1080",
            "1440x 1080x",
            "1x1080",
            "1440x1",
            "123456x1080",
            "1440\t1080",
            "1440-1080",
            "1440x1080p",
            "a1440x1080",
            "1440×1080",
            "1440 × 1080",
        ] {
            assert_eq!(parse_resolution(bad), None, "{bad:?} should be rejected");
        }
    }

    #[test]
    fn keys_and_labels() {
        let r = Resolution::new(1568, 1080);
        assert_eq!(r.key(), "1568x1080");
        assert_eq!(r.label(), "1568 × 1080");
        assert_eq!(parse_key("1568x1080"), Some(r));
        assert_eq!(parse_key("1568-1080"), None);
        assert_eq!(parse_key("1x2x3"), None);
    }

    #[test]
    fn aspect_labels() {
        assert_eq!(Resolution::new(1920, 1080).aspect_label(), "16:9");
        assert_eq!(Resolution::new(1440, 1080).aspect_label(), "4:3");
        assert_eq!(Resolution::new(1280, 1024).aspect_label(), "5:4");
        assert_eq!(Resolution::new(1680, 1050).aspect_label(), "16:10");
        assert_eq!(Resolution::new(1620, 1080).aspect_label(), "3:2");
        assert_eq!(Resolution::new(1568, 1080).aspect_label(), "1.45:1");
        assert_eq!(Resolution::new(0, 1080).aspect_label(), "—");
    }

    #[test]
    fn presets_are_unique() {
        let mut keys: Vec<_> = QUICK_LIST.iter().map(|r| r.key()).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), QUICK_LIST.len());
        assert!(is_preset_key("1568x1080"));
        assert!(!is_preset_key("1234x1080"));
    }
}
