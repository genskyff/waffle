mod color;
mod github;
mod stats;
mod template;

use std::{env, fs};

use anyhow::{Context, Result};
use time::{Date, Month, OffsetDateTime};

use crate::{github::Repository, stats::Stats};

fn main() -> Result<()> {
    if env::args().nth(1).as_deref() == Some("examples") {
        return draw_examples();
    }

    let token = env::var("ACCESS_TOKEN").context("read ACCESS_TOKEN")?;
    let template = template::choose(&env::var("TEMPLATE").unwrap_or_default())?;
    println!("Drawing template {template}");

    let today = OffsetDateTime::now_utc().date();
    let repositories = github::collect(&token, today)?;
    let [stats, langs] = template::draw(&template, &Stats::new(&repositories, today))
        .with_context(|| format!("draw template {template}"))?;
    fs::write("stats.svg", stats).context("write stats.svg")?;
    fs::write("langs.svg", langs).context("write langs.svg")?;
    Ok(())
}

/// Draws every template with made-up data, for the README.
fn draw_examples() -> Result<()> {
    // The day after the last week in the data. With the real date, the images would change every week.
    let today = Date::from_calendar_date(2026, Month::December, 27)?;
    let stats = Stats::new(&example()?, today);
    for name in template::names()? {
        println!("Drawing template {name}");
        let [stats, langs] =
            template::draw(&name, &stats).with_context(|| format!("draw template {name}"))?;
        fs::write(format!("assets/{name}-stats.svg"), stats)?;
        fs::write(format!("assets/{name}-langs.svg"), langs)?;
    }
    Ok(())
}

/// The repositories of a made-up account.
fn example() -> Result<Vec<Repository>> {
    let file = fs::read("assets/example.json").context("read assets/example.json")?;
    serde_json::from_slice(&file).context("parse assets/example.json")
}
