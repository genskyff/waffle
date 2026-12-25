mod github;
mod svg;

use std::{env, fs};

use anyhow::{Context, Result};

fn main() -> Result<()> {
    let token = env::var("ACCESS_TOKEN").context("read ACCESS_TOKEN")?;
    let stats = github::collect(&token)?;
    fs::write("stats.svg", svg::stats(&stats)).context("write stats.svg")?;
    fs::write("langs.svg", svg::langs(&stats.languages)).context("write langs.svg")?;
    Ok(())
}
