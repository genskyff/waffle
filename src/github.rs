//! Collects the numbers shown on the images from the GitHub API.
//!
//! The Actions log of a public repository is public too, so error messages must not name
//! repositories: some of them are private.

use std::{cmp::Reverse, collections::BTreeMap, thread, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use ureq::{
    Agent, Body,
    http::{Response, StatusCode},
};

const API: &str = "https://api.github.com";
const REST_API_VERSION: &str = "2026-03-10";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

const POLL_ROUNDS: u32 = 24;
const POLL_INTERVAL: Duration = Duration::from_secs(5);

const PROFILE_QUERY: &str = "
query {
  viewer {
    login
    contributionsCollection { contributionYears }
    repositories(first: 100, ownerAffiliations: OWNER, isFork: false) {
      totalCount
      nodes {
        nameWithOwner
        stargazerCount
        forkCount
        languages(first: 100) { edges { size node { name color } } }
      }
    }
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
    pub stars: u64,
    pub forks: u64,
    pub lines_changed: u64,
    pub views: u64,
    pub repos: u64,
    /// Largest first.
    pub languages: Vec<Language>,
}

pub struct Language {
    pub name: String,
    pub color: Option<String>,
    pub size: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    login: String,
    contributions_collection: ContributionYears,
    repositories: RepositoryConnection,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ContributionYears {
    /// Newest first.
    contribution_years: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RepositoryConnection {
    total_count: usize,
    nodes: Vec<Repository>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    name_with_owner: String,
    stargazer_count: u64,
    fork_count: u64,
    languages: Option<LanguageConnection>,
}

#[derive(Deserialize)]
struct LanguageConnection {
    edges: Option<Vec<LanguageEdge>>,
}

#[derive(Deserialize)]
struct LanguageEdge {
    size: u64,
    node: LanguageNode,
}

#[derive(Deserialize)]
struct LanguageNode {
    name: String,
    color: Option<String>,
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

#[derive(Deserialize)]
struct Views {
    count: u64,
}

#[derive(Deserialize)]
struct Contributor {
    author: Option<Account>,
    weeks: Vec<Week>,
}

#[derive(Deserialize)]
struct Account {
    login: String,
}

#[derive(Deserialize)]
struct Week {
    #[serde(rename = "a")]
    additions: u64,
    #[serde(rename = "d")]
    deletions: u64,
}

/// Contributions count everywhere; everything else covers only the repositories the user owns,
/// has committed to and did not fork.
pub fn collect(token: &str) -> Result<Stats> {
    let client = Client::new(token);
    let profile: Profile = client
        .query_viewer(PROFILE_QUERY, json!({}))
        .context("query profile")?;
    let RepositoryConnection {
        total_count,
        nodes: owned,
    } = profile.repositories;
    ensure!(
        owned.len() == total_count,
        "GitHub returned {} of {total_count} repositories",
        owned.len()
    );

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

    let (repos, lines_changed) = client
        .contributed(&profile.login, owned)
        .context("get contributor statistics")?;
    let mut views = 0;
    for repo in &repos {
        views += client
            .views(&repo.name_with_owner)
            .context("get repository views")?;
    }

    Ok(Stats {
        years,
        stars: repos.iter().map(|repo| repo.stargazer_count).sum(),
        forks: repos.iter().map(|repo| repo.fork_count).sum(),
        lines_changed,
        views,
        repos: repos.len() as u64,
        languages: merge_languages(repos.into_iter()),
    })
}

fn merge_languages(repos: impl Iterator<Item = Repository>) -> Vec<Language> {
    let mut merged = BTreeMap::new();
    for LanguageEdge { size, node } in repos.filter_map(|repo| repo.languages?.edges).flatten() {
        merged.entry(node.name).or_insert((node.color, 0)).1 += size;
    }
    let mut languages: Vec<_> = merged
        .into_iter()
        .map(|(name, (color, size))| Language { name, color, size })
        .collect();
    languages.sort_by_key(|language| Reverse(language.size));
    languages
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

    fn get(&self, repo: &str, resource: &str) -> Result<Response<Body>, ureq::Error> {
        self.agent
            .get(format!("{API}/repos/{repo}/{resource}"))
            .header("Authorization", &self.authorization)
            .header("X-GitHub-Api-Version", REST_API_VERSION)
            .call()
    }

    fn views(&self, repo: &str) -> Result<u64> {
        let views: Views = self.get(repo, "traffic/views")?.body_mut().read_json()?;
        Ok(views.count)
    }

    /// The repositories `login` has committed to, and the additions plus deletions made there.
    ///
    /// GitHub computes these in the background once asked and answers 202 until they are ready,
    /// so every repository gets its first request before the slow ones are asked again.
    fn contributed(
        &self,
        login: &str,
        mut repos: Vec<Repository>,
    ) -> Result<(Vec<Repository>, u64)> {
        let mut contributed = Vec::new();
        let mut lines_changed = 0;
        for _ in 0..POLL_ROUNDS {
            let mut pending = Vec::new();
            for repo in repos {
                let mut response = self.get(&repo.name_with_owner, "stats/contributors")?;
                match response.status() {
                    StatusCode::ACCEPTED => {
                        pending.push(repo);
                        continue;
                    }
                    // The repository is empty.
                    StatusCode::NO_CONTENT => continue,
                    _ => {}
                }
                let contributors: Vec<Contributor> = response.body_mut().read_json()?;
                let own = contributors.into_iter().find(|c| {
                    c.author
                        .as_ref()
                        .is_some_and(|author| author.login == login)
                });
                if let Some(Contributor { weeks, .. }) = own {
                    lines_changed += weeks
                        .iter()
                        .map(|week| week.additions + week.deletions)
                        .sum::<u64>();
                    contributed.push(repo);
                }
            }
            if pending.is_empty() {
                return Ok((contributed, lines_changed));
            }
            repos = pending;
            thread::sleep(POLL_INTERVAL);
        }
        bail!("GitHub is still computing {} repositories", repos.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_languages_across_repositories() {
        let repo = |languages: Value| -> Repository {
            serde_json::from_value(json!({
                "nameWithOwner": "me/repo",
                "stargazerCount": 0,
                "forkCount": 0,
                "languages": languages,
            }))
            .unwrap()
        };
        let edge = |name: &str, size: u64| json!({ "size": size, "node": { "name": name, "color": "#dea584" } });

        let merged = merge_languages(
            [
                repo(json!({ "edges": [edge("C", 30), edge("Rust", 20)] })),
                repo(json!({ "edges": [edge("Rust", 25)] })),
                repo(Value::Null),
            ]
            .into_iter(),
        );

        let sizes: Vec<_> = merged.iter().map(|l| (l.name.as_str(), l.size)).collect();
        assert_eq!(sizes, [("Rust", 45), ("C", 30)]);
    }
}
