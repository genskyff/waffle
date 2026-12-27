//! Collects the raw numbers behind the images from the GitHub API.
//!
//! The Actions log of a public repository is public too, so error messages must not name
//! repositories: some of them are private. The names are left out of the result as well, so that
//! no template can show them.

use std::{thread, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use time::{Date, OffsetDateTime};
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

#[derive(Deserialize)]
pub struct Repository {
    pub stars: u64,
    /// The stars given in the last 90 days.
    pub new_stars: u64,
    pub forks: u64,
    pub languages: Vec<Language>,
    /// What the user did there.
    pub weeks: Vec<Week>,
    /// The commits of all authors as day of the week, from Sunday, hour and count.
    pub punch_card: Vec<(usize, usize, u64)>,
    pub views: Vec<DailyViews>,
}

#[derive(Deserialize)]
pub struct Language {
    pub name: String,
    pub color: Option<String>,
    pub size: u64,
}

#[derive(Deserialize)]
pub struct Week {
    /// The Sunday it starts with.
    #[serde(rename = "w", with = "time::serde::timestamp")]
    pub start: OffsetDateTime,
    #[serde(rename = "a")]
    pub additions: u64,
    #[serde(rename = "d")]
    pub deletions: u64,
    #[serde(rename = "c")]
    pub commits: u64,
}

#[derive(Deserialize)]
pub struct DailyViews {
    #[serde(rename = "timestamp")]
    pub day: String,
    pub count: u64,
}

#[derive(Deserialize)]
struct Profile {
    login: String,
    repositories: RepositoryConnection,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RepositoryConnection {
    total_count: usize,
    nodes: Vec<RepositoryNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RepositoryNode {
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
struct NewStars {
    /// A Sunday, which `days` starts with.
    #[serde(with = "time::serde::timestamp")]
    week: OffsetDateTime,
    days: Vec<u64>,
}

#[derive(Deserialize)]
struct Views {
    views: Vec<DailyViews>,
}

#[derive(Deserialize)]
struct Contributor {
    author: Option<User>,
    weeks: Vec<Week>,
}

#[derive(Deserialize)]
struct User {
    login: String,
}

/// Covers only the repositories the user owns, has committed to and did not fork.
pub fn collect(token: &str, today: Date) -> Result<Vec<Repository>> {
    let client = Client::new(token);
    let profile = client.profile().context("query profile")?;
    let RepositoryConnection {
        total_count,
        nodes: owned,
    } = profile.repositories;
    ensure!(
        owned.len() == total_count,
        "GitHub returned {} of {total_count} repositories",
        owned.len()
    );

    let contributors = client
        .statistics(&owned, "contributors")
        .context("get contributor statistics")?;
    let (contributed, weeks): (Vec<_>, Vec<_>) = owned
        .into_iter()
        .zip(contributors)
        .filter_map(|(repo, contributors)| {
            let own = contributors.into_iter().find(|c: &Contributor| {
                c.author
                    .as_ref()
                    .is_some_and(|author| author.login == profile.login)
            })?;
            Some((repo, own.weeks))
        })
        .unzip();
    let punch_cards = client
        .statistics(&contributed, "punch_card")
        .context("get punch cards")?;

    let mut repositories = Vec::new();
    for ((repo, weeks), punch_card) in contributed.into_iter().zip(weeks).zip(punch_cards) {
        repositories.push(Repository {
            stars: repo.stargazer_count,
            new_stars: client
                .new_stars(&repo.name_with_owner, today)
                .context("get star history")?,
            forks: repo.fork_count,
            views: client
                .views(&repo.name_with_owner)
                .context("get repository views")?,
            languages: repo
                .languages
                .and_then(|languages| languages.edges)
                .into_iter()
                .flatten()
                .map(|LanguageEdge { size, node }| Language {
                    name: node.name,
                    color: node.color,
                    size,
                })
                .collect(),
            weeks,
            punch_card,
        });
    }

    Ok(repositories)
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

    fn profile(&self) -> Result<Profile> {
        let mut body: Value = self
            .agent
            .post(format!("{API}/graphql"))
            .header("Authorization", &self.authorization)
            .send_json(json!({ "query": PROFILE_QUERY }))?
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

    fn views(&self, repo: &str) -> Result<Vec<DailyViews>> {
        let views: Views = self.get(repo, "traffic/views")?.body_mut().read_json()?;
        Ok(views.views)
    }

    /// The stars given in the 90 days up to `today`.
    ///
    /// GitHub also lists who gave each star and when, but only to tokens that can write.
    fn new_stars(&self, repo: &str, today: Date) -> Result<u64> {
        // The latest 30 weeks.
        let history: Vec<NewStars> = self
            .get(repo, "stargazers/history")?
            .body_mut()
            .read_json()?;
        let first_day = today - time::Duration::days(89);
        Ok(history
            .iter()
            .flat_map(|NewStars { week, days }| {
                let first = (first_day - week.date()).whole_days().max(0) as usize;
                days.iter().skip(first)
            })
            .sum())
    }

    /// Lists `stats/{resource}` of every repository.
    ///
    /// GitHub computes these in the background once asked and answers 202 until they are ready,
    /// so every repository gets its first request before the slow ones are asked again.
    fn statistics<T: DeserializeOwned>(
        &self,
        repos: &[RepositoryNode],
        resource: &str,
    ) -> Result<Vec<Vec<T>>> {
        let mut statistics: Vec<_> = repos.iter().map(|_| Vec::new()).collect();
        let mut pending: Vec<_> = repos.iter().zip(&mut statistics).collect();
        for _ in 0..POLL_ROUNDS {
            let mut computing = Vec::new();
            for (repo, result) in pending {
                let mut response = self.get(&repo.name_with_owner, &format!("stats/{resource}"))?;
                match response.status() {
                    StatusCode::ACCEPTED => computing.push((repo, result)),
                    // The repository is empty.
                    StatusCode::NO_CONTENT => {}
                    _ => *result = response.body_mut().read_json()?,
                }
            }
            if computing.is_empty() {
                return Ok(statistics);
            }
            pending = computing;
            thread::sleep(POLL_INTERVAL);
        }
        bail!("GitHub is still computing {} repositories", pending.len());
    }
}
