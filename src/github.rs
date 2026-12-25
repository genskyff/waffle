//! Collects the numbers shown on the images from the GitHub API.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use ureq::Agent;

const API: &str = "https://api.github.com";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

const PROFILE_QUERY: &str = "
query {
  viewer {
    contributionsCollection { contributionYears }
  }
}";

/// A fine-grained token sees contributions to private repositories only in totals like this one:
/// GitHub leaves them out of the lists by repository without an error.
const YEAR_QUERY: &str = "
query ($from: DateTime!, $to: DateTime!) {
  viewer {
    contributionsCollection(from: $from, to: $to) {
      contributionCalendar { totalContributions }
    }
  }
}";

pub struct Stats {
    /// Contributions by year, oldest first.
    pub years: Vec<(u32, u64)>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    contributions_collection: ContributionYears,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ContributionYears {
    /// Newest first.
    contribution_years: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Year {
    contributions_collection: YearContributions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct YearContributions {
    contribution_calendar: Calendar,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Calendar {
    total_contributions: u64,
}

pub fn collect(token: &str) -> Result<Stats> {
    let client = Client::new(token);
    let profile: Profile = client
        .query_viewer(PROFILE_QUERY, json!({}))
        .context("query profile")?;

    let mut years = Vec::new();
    for year in profile
        .contributions_collection
        .contribution_years
        .into_iter()
        .rev()
    {
        // GitHub counts the whole day `to` falls on, so ending at the next January 1st would
        // count that day in both years.
        let range = json!({
            "from": format!("{year}-01-01T00:00:00Z"),
            "to": format!("{year}-12-31T23:59:59Z"),
        });
        let Year {
            contributions_collection: collection,
        } = client
            .query_viewer(YEAR_QUERY, range)
            .with_context(|| format!("query contributions in {year}"))?;
        years.push((year, collection.contribution_calendar.total_contributions));
    }

    Ok(Stats { years })
}

struct Client {
    agent: Agent,
    authorization: String,
}

impl Client {
    fn new(token: &str) -> Self {
        Self {
            agent: Agent::config_builder()
                .timeout_global(Some(REQUEST_TIMEOUT))
                .build()
                .into(),
            authorization: format!("Bearer {token}"),
        }
    }

    /// Runs a GraphQL query whose only root field is `viewer`.
    fn query_viewer<T: DeserializeOwned>(&self, query: &str, variables: Value) -> Result<T> {
        let mut body: Value = self
            .agent
            .post(format!("{API}/graphql"))
            .header("Authorization", &self.authorization)
            .send_json(json!({ "query": query, "variables": variables }))?
            .body_mut()
            .read_json()?;
        if let Some(errors) = body.get("errors") {
            bail!("GraphQL errors: {errors}");
        }
        Ok(serde_json::from_value(body["data"]["viewer"].take())?)
    }
}
