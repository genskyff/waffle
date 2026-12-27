//! GitHub gives a language the same colour in both themes, and some of them vanish in one.

type Rgb = [f64; 3];

const BLACK: Rgb = [0.0, 0.0, 0.0];
const WHITE: Rgb = [255.0, 255.0, 255.0];
const GREY: Rgb = [139.0, 148.0, 158.0];

/// GitHub's page in the dark theme. In the light one it is white.
const DARK_PAGE: Rgb = [13.0, 17.0, 23.0];

/// A language colour for the light theme and for the dark one, no further from the original than
/// it takes to stand out from the page.
pub fn themed(color: Option<&str>) -> (String, String) {
    let color = color.and_then(parse).unwrap_or(GREY);
    (
        stand_out(color, WHITE, BLACK, 1.7),
        stand_out(color, DARK_PAGE, WHITE, 3.0),
    )
}

/// Mixes `ink` into the colour until its contrast with the page is at least `enough`.
fn stand_out(color: Rgb, page: Rgb, ink: Rgb, enough: f64) -> String {
    let mut amount = 0.0;
    loop {
        let [r, g, b] =
            [0, 1, 2].map(|i| (color[i] + (ink[i] - color[i]) * amount).round_ties_even());
        if contrast([r, g, b], page) >= enough {
            return format!("#{:02x}{:02x}{:02x}", r as u8, g as u8, b as u8);
        }
        amount += 0.04;
    }
}

/// Reads "#dea584".
fn parse(color: &str) -> Option<Rgb> {
    let rgb = u32::from_str_radix(color.strip_prefix('#')?, 16).ok()?;
    Some([rgb >> 16 & 0xff, rgb >> 8 & 0xff, rgb & 0xff].map(f64::from))
}

/// The contrast ratio that WCAG defines, from 1 to 21.
fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn luminance(color: Rgb) -> f64 {
    let [r, g, b] = color.map(|channel| {
        let channel = channel / 255.0;
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_only_colors_that_vanish() {
        // Rust stands out in both themes, JavaScript is too light for one, Lua too dark for the other.
        assert_eq!(
            themed(Some("#dea584")),
            ("#dea584".into(), "#dea584".into())
        );
        let (light, dark) = themed(Some("#f1e05a"));
        assert_ne!(light, "#f1e05a");
        assert_eq!(dark, "#f1e05a");
        let (light, dark) = themed(Some("#000080"));
        assert_eq!(light, "#000080");
        assert_ne!(dark, "#000080");
    }
}
