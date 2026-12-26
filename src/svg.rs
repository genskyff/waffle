//! Draws the images as grids of small squares, like the contribution calendar on a GitHub profile.

use crate::github::{Language, Stats};

const CARD: &str = include_str!("../assets/card.svg");

/// The left edge of the content, and the distance from one square to the next.
const LEFT: u64 = 20;
const PITCH: u64 = 10;

/// Contributions as a column of squares per year, with the other numbers below.
pub fn stats(stats: &Stats) -> String {
    const TOP: u64 = 72;
    const YEARS: usize = 5;
    const YEAR_WIDTH: u64 = 73;
    const SQUARES_WIDE: u64 = 6;
    const SQUARES_HIGH: u64 = 9;

    let years = &stats.years[stats.years.len().saturating_sub(YEARS)..];
    let busiest = years.iter().map(|&(_, count)| count).max().unwrap_or(0);
    let unit = round_unit(busiest, SQUARES_WIDE * SQUARES_HIGH);

    let mut body = String::new();
    for (i, &(year, count)) in years.iter().enumerate() {
        let class = if i + 1 == years.len() {
            "this-year"
        } else {
            "year"
        };
        let left = LEFT + YEAR_WIDTH * i as u64;
        body += &format!("<g class=\"{class}\">\n");
        for n in 0..SQUARES_WIDE * SQUARES_HIGH {
            let x = left + PITCH * (n % SQUARES_WIDE);
            let y = TOP + PITCH * (SQUARES_HIGH - 1 - n / SQUARES_WIDE);
            body += &square(x, y, count.saturating_sub(unit * n), unit);
        }
        let middle = left + PITCH * SQUARES_WIDE / 2 - 1;
        let count = group_digits(count);
        body += &format!("<text x=\"{middle}\" y=\"66\">{count}</text>\n");
        body += &format!("<text x=\"{middle}\" y=\"176\">{year}</text>\n</g>\n");
    }
    for (x, value, label) in [
        (LEFT, stats.lines_changed, "lines changed"),
        (117, stats.repos, "repositories"),
        (203, stats.stars, "stars"),
        (253, stats.forks, "forks"),
        (301, stats.views, "14-day views"),
    ] {
        let value = group_digits(value);
        body += &format!("<text class=\"value\" x=\"{x}\" y=\"208\">{value}</text>\n");
        body += &format!("<text x=\"{x}\" y=\"224\">{label}</text>\n");
    }

    let total = stats.years.iter().map(|&(_, count)| count).sum();
    let subject = format!("contributions since {}", stats.years[0].0);
    card(&group_digits(total), &subject, &group_digits(unit), &body)
}

/// A row of squares per language, largest first, with the smallest ones added up in the last row.
pub fn langs(languages: &[Language]) -> String {
    const TOP: u64 = 60;
    const ROWS: usize = 7;
    const ROW_HEIGHT: u64 = 26;
    const SQUARES: u64 = 20;

    let total: u64 = languages.iter().map(|language| language.size).sum();
    let named = if languages.len() > ROWS {
        ROWS - 1
    } else {
        languages.len()
    };
    let (named, rest) = languages.split_at(named);
    let others = (!rest.is_empty()).then(|| Language {
        name: format!("{} others", rest.len()),
        color: None,
        size: rest.iter().map(|language| language.size).sum(),
    });

    let mut body = String::new();
    for (i, Language { name, color, size }) in named.iter().chain(&others).enumerate() {
        let color = color.as_deref().unwrap_or("#8b949e");
        let percent = 100.0 * *size as f64 / total as f64;
        let y = TOP + ROW_HEIGHT * i as u64;
        let baseline = y + 8;
        body += &format!("<g fill=\"{color}\">\n");
        body += &format!("<text class=\"language\" x=\"{LEFT}\" y=\"{baseline}\">{name}</text>\n");
        for n in 0..SQUARES {
            let x = 124 + PITCH * n;
            body += &square(x, y, (SQUARES * size).saturating_sub(total * n), total);
        }
        body += &format!(
            "<text class=\"percent\" x=\"370\" y=\"{baseline}\">{percent:.1}%</text>\n</g>\n"
        );
    }

    let count = languages.len().to_string();
    let unit = format!("{}%", 100 / SQUARES);
    card(&count, "languages by size of code", &unit, &body)
}

fn card(total: &str, subject: &str, unit: &str, body: &str) -> String {
    CARD.replace("{{ total }}", total)
        .replace("{{ subject }}", subject)
        .replace("{{ unit }}", unit)
        .replace("{{ body }}", body)
}

/// A square that stands for `unit`, shaded by how much of it is there.
fn square(x: u64, y: u64, amount: u64, unit: u64) -> String {
    let class = match amount {
        0 => " class=\"empty\"",
        _ if amount >= unit => "",
        _ if 2 * amount > unit => " class=\"over-half\"",
        _ => " class=\"under-half\"",
    };
    format!("<use href=\"#square\"{class} x=\"{x}\" y=\"{y}\"/>\n")
}

/// The smallest of 1, 2, 5, 10, 20, 50, … with which `squares` squares can show `amount`.
fn round_unit(amount: u64, squares: u64) -> u64 {
    let mut power = 1;
    loop {
        for unit in [power, 2 * power, 5 * power] {
            if unit * squares >= amount {
                return unit;
            }
        }
        power *= 10;
    }
}

/// Formats 1234567 as "1,234,567".
fn group_digits(n: u64) -> String {
    if n < 1000 {
        n.to_string()
    } else {
        format!("{},{:03}", group_digits(n / 1000), n % 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn language(name: &str, size: u64) -> Language {
        Language {
            name: name.into(),
            color: Some("#dea584".into()),
            size,
        }
    }

    #[test]
    fn groups_digits_by_thousands() {
        assert_eq!(group_digits(0), "0");
        assert_eq!(group_digits(999), "999");
        assert_eq!(group_digits(1000), "1,000");
        assert_eq!(group_digits(12_034_005), "12,034,005");
    }

    #[test]
    fn picks_the_smallest_round_unit() {
        assert_eq!(round_unit(0, 27), 1);
        assert_eq!(round_unit(2700, 27), 100);
        assert_eq!(round_unit(2701, 27), 200);
        assert_eq!(round_unit(5401, 27), 500);
    }

    #[test]
    fn draws_the_latest_years_with_the_total_of_all() {
        let stats = Stats {
            years: (2016..=2026).map(|year| (year, 1000)).collect(),
            stars: 1,
            forks: 2,
            lines_changed: 3456,
            views: 4,
            repos: 5,
            languages: Vec::new(),
        };

        let image = super::stats(&stats);
        assert!(!image.contains("{{"));
        assert!(image.contains(">11,000</tspan>"));
        assert!(image.contains(">contributions since 2016</tspan>"));
        assert!(image.contains(">20 per</text>"));
        assert!(!image.contains(">2021</text>"));
        assert!(image.contains(">2022</text>"));
        assert_eq!(image.matches(">1,000</text>").count(), 5);
        // 1000 contributions fill 50 of the 54 squares of each year.
        assert_eq!(image.matches("class=\"empty\"").count(), 5 * 4);
        assert!(image.contains(">3,456</text>"));
    }

    #[test]
    fn adds_up_the_smallest_languages() {
        let sizes = [50, 20, 11, 8, 5, 3, 2, 1];
        let languages: Vec<_> = sizes.iter().map(|&size| language("Rust", size)).collect();

        let image = langs(&languages);
        assert!(!image.contains("{{"));
        assert!(image.contains(">8</tspan>"));
        assert_eq!(image.matches(">Rust</text>").count(), 6);
        assert!(image.contains(">2 others</text>"));
        assert!(image.contains(">50.0%</text>"));
        // 11 % is two squares of 5 % and less than half of a third one, 8 % one and more than half.
        assert_eq!(image.matches("class=\"under-half\"").count(), 1);
        assert_eq!(image.matches("class=\"over-half\"").count(), 3);

        assert!(!langs(&languages[..7]).contains("others"));
    }
}
