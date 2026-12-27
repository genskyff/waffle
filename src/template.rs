//! Finds the template to use and draws the images with it.
//!
//! A template is a Jinja file in `templates`. Its blocks `stats` and `langs` each draw an image
//! from the fields of [`Stats`].

use std::fs;

use anyhow::{Context, Result};
use minijinja::{
    AutoEscape, Environment, UndefinedBehavior, Value, escape_formatter, path_loader,
    syntax::SyntaxConfig, value::Serde,
};

use crate::stats::Stats;

const DIRECTORY: &str = "templates";
const EXTENSION: &str = "jinja";
const DEFAULT: &str = "A";

/// The template whose file is called `wanted`, or the default one if there is no such file.
pub fn choose(wanted: &str) -> Result<String> {
    let names = names().context("list templates")?;
    let wanted = wanted.trim();
    let wanted = wanted.strip_suffix(".jinja").unwrap_or(wanted);
    // Not left to the file system, which ignores case on some machines and not on others.
    if let Some(name) = names.iter().find(|name| name.eq_ignore_ascii_case(wanted)) {
        return Ok(name.clone());
    }
    if !wanted.is_empty() {
        println!("TEMPLATE is not one of {}", names.join(", "));
    }
    Ok(DEFAULT.into())
}

pub fn names() -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(DIRECTORY)? {
        let path = entry?.path();
        if path.extension().is_some_and(|it| it == EXTENSION)
            && let Some(name) = path.file_stem().and_then(|it| it.to_str())
        {
            names.push(name.into());
        }
    }
    names.sort();
    Ok(names)
}

/// Draws the images of the blocks `stats` and `langs`.
pub fn draw(template: &str, stats: &Stats) -> Result<[String; 2]> {
    let mut environment = Environment::new();
    environment.set_loader(path_loader(DIRECTORY));
    environment.set_syntax(
        SyntaxConfig::builder()
            .trim_blocks(true)
            .lstrip_blocks(true)
            .build()?,
    );
    environment.set_undefined_behavior(UndefinedBehavior::Strict);
    environment.set_auto_escape_callback(|_| AutoEscape::Html);
    environment.set_formatter(|out, state, value| {
        if value.is_number() && !value.is_integer() {
            let number = f64::try_from(value.clone())?;
            escape_formatter(out, state, &Value::from(round(number, 2)))
        } else {
            escape_formatter(out, state, value)
        }
    });
    environment.add_filter("digits", group_digits);
    environment.add_filter("compact", compact);
    environment.add_filter("nice", nice);
    environment.add_filter("smooth", smooth);

    let template = environment.get_template(&format!("{template}.{EXTENSION}"))?;
    let mut drawing = template.render_captured(Serde(stats))?;
    let mut image = |block| drawing.with_state_mut(|state| state.render_block(block));
    Ok([image("stats")?, image("langs")?])
}

/// Formats a number with at most that many decimals.
fn round(number: f64, decimals: usize) -> String {
    let number = format!("{number:.decimals$}");
    if number.contains('.') {
        number.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        number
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

/// Formats 1234567 as "1.23M" and 56000 as "56K".
fn compact(n: u64) -> String {
    let (amount, unit) = match n {
        0..1000 => return n.to_string(),
        // From here on, thousands would be rounded to 1000K.
        1000..999_500 => (n as f64 / 1e3, "K"),
        _ => (n as f64 / 1e6, "M"),
    };
    let decimals = match amount {
        ..10.0 => 2,
        ..100.0 => 1,
        _ => 0,
    };
    round(amount, decimals) + unit
}

/// The smallest of 1, 2, 5, 10, 20, 50, … that is not less than `amount`.
fn nice(amount: f64) -> u64 {
    let mut power = 1;
    loop {
        for unit in [power, 2 * power, 5 * power] {
            if unit as f64 >= amount {
                return unit;
            }
        }
        power *= 10;
    }
}

/// Path data for a curve through the points, from left to right.
///
/// This is a monotone cubic after Fritsch and Carlson: it has its peaks and valleys at the points
/// and nowhere else, so a curve that rests on a baseline does not dip below it.
fn smooth(Serde(points): Serde<Vec<(f64, f64)>>) -> String {
    let slopes: Vec<_> = points
        .windows(2)
        .map(|pair| (pair[1].1 - pair[0].1) / (pair[1].0 - pair[0].0))
        .collect();
    let tangent = |i: usize| match (i.checked_sub(1).map(|i| slopes[i]), slopes.get(i)) {
        (Some(before), Some(after)) if before * after <= 0.0 => 0.0,
        (Some(before), Some(after)) => 2.0 * before * after / (before + after),
        (before, after) => before.or(after.copied()).unwrap_or(0.0),
    };
    let point = |x, y| format!("{},{}", round(x, 1), round(y, 1));

    let mut path = String::new();
    for (i, &(x, y)) in points.iter().enumerate() {
        if i == 0 {
            path += &format!("M{}", point(x, y));
            continue;
        }
        let (from_x, from_y) = points[i - 1];
        let third = (x - from_x) / 3.0;
        path += &format!(
            "C{} {} {}",
            point(from_x + third, from_y + third * tangent(i - 1)),
            point(x - third, y - third * tangent(i)),
            point(x, y)
        );
    }
    path
}

#[cfg(test)]
mod tests {
    use time::{Date, Duration};

    use super::*;
    use crate::{
        github::{DailyViews, Repository},
        stats::tests::{date, repository},
    };

    /// Eight years of work in more languages than have a row, on every day and at every hour.
    fn busy(today: Date) -> Vec<Repository> {
        let names = [
            "Rust", "C++", "F*", "Q#", "HTML+ERB", "Ren'Py", "R&D", "<T>", "C",
        ];
        let mut weeks = Vec::new();
        let mut start = date(2018, 12, 30);
        while start <= today {
            weeks.push((start, u64::from(start.day())));
            start += Duration::WEEK;
        }
        // An import, which is much larger than any other week.
        weeks[400].1 = 100_000;
        let repositories = names.iter().enumerate().map(|(i, name)| Repository {
            stars: 1000,
            new_stars: 10,
            forks: 100,
            punch_card: (0..7 * 24)
                .map(|n| (n / 24, n % 24, (n * i) as u64))
                .collect(),
            views: (10..24)
                .map(|day| DailyViews {
                    day: format!("2026-12-{day}T00:00:00Z"),
                    count: day % 5,
                })
                .collect(),
            ..repository(
                &[(name, 9000), ("Shell", 1000 * i as u64)],
                &weeks[weeks.len() * i / names.len()..],
            )
        });
        repositories.collect()
    }

    /// The first commit to a repository without any code, on the day the account was made.
    fn new(today: Date) -> Vec<Repository> {
        let sunday = today - Duration::days(today.weekday().number_days_from_sunday().into());
        vec![repository(&[], &[(sunday, 1)])]
    }

    #[test]
    fn every_template_draws_valid_images() {
        // The last day of a year, the first one of the next, and the start of its first week.
        for today in [date(2026, 12, 31), date(2027, 1, 1), date(2027, 1, 3)] {
            let example = crate::example().unwrap();
            for repositories in [busy(today), example, new(today), Vec::new()] {
                let stats = Stats::new(&repositories, today);
                for name in names().unwrap() {
                    for image in draw(&name, &stats).unwrap() {
                        let image = roxmltree::Document::parse(&image)
                            .unwrap_or_else(|error| panic!("{name}, {today}: {error}\n{image}"));
                        let svg = image.root_element();
                        assert_eq!(svg.tag_name().name(), "svg");
                        // Without it, the image stays in the light theme.
                        assert_eq!(svg.attribute("id"), Some("gh-dark-mode-only"));
                    }
                }
            }
        }
    }

    #[test]
    fn shows_the_last_full_week() {
        for (today, days) in [
            (date(2026, 12, 27), "Dec 20–26"),
            (date(2027, 1, 2), "Dec 20–26"),
            (date(2027, 1, 3), "Dec 27–Jan 2"),
            (date(2026, 11, 1), "Oct 25–31"),
        ] {
            let [stats, _] = draw("E", &Stats::new(&[], today)).unwrap();
            assert!(
                stats.contains(&format!(">commits, {days}</tspan>")),
                "{today}"
            );
        }
    }

    #[test]
    fn chooses_the_file_with_that_name() {
        for (wanted, name) in [
            ("A", "A"),
            ("B", "B"),
            (" e\n", "E"),
            ("B.jinja", "B"),
            ("", DEFAULT),
            ("Z", DEFAULT),
            ("B.svg", DEFAULT),
            ("shared", DEFAULT),
            ("shared/card", DEFAULT),
            ("../README", DEFAULT),
        ] {
            assert_eq!(choose(wanted).unwrap(), name, "{wanted:?}");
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
    fn shortens_thousands_and_millions() {
        assert_eq!(compact(999), "999");
        assert_eq!(compact(1000), "1K");
        assert_eq!(compact(29_249), "29.2K");
        assert_eq!(compact(765_260), "765K");
        assert_eq!(compact(999_999), "1M");
        assert_eq!(compact(1_639_262), "1.64M");
    }

    #[test]
    fn picks_the_smallest_nice_number() {
        assert_eq!(nice(0.0), 1);
        assert_eq!(nice(100.0), 100);
        assert_eq!(nice(100.1), 200);
        assert_eq!(nice(200.1), 500);
    }

    #[test]
    fn curves_do_not_leave_the_range_of_the_points() {
        let path = smooth(Serde(vec![(0.0, 9.0), (3.0, 9.0), (6.0, 0.0), (9.0, 9.0)]));
        assert_eq!(path, "M0,9C1,9 2,9 3,9C4,9 5,0 6,0C7,0 8,6 9,9");
        assert_eq!(smooth(Serde(vec![(1.0, 2.0)])), "M1,2");
    }
}
