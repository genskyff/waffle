//! Adds the raw numbers up into the totals and series that the templates draw.

use std::{cmp::Reverse, collections::BTreeMap, iter};

use serde::Serialize;
use time::{Date, Duration};

use crate::{
    color::themed,
    github::{self, DailyViews, Repository},
};

/// Languages get a row each up to this many. If there are more, the smallest share the last row.
const ROWS: usize = 7;

/// A repository with fewer bytes of code than this holds texts or data, so its commits are in no
/// language, not in that of a script or two.
const LEAST_CODE: u64 = 1000;

const OTHER: &str = "other";

/// Everything that a template can draw.
///
/// GitHub does not tell which language a commit is in. The commits of a repository are split over
/// its languages by the size they have today, so commits by language are estimates and fractions.
#[derive(Serialize)]
pub struct Stats {
    /// The year of the first commit.
    pub since: i32,
    pub commits: u64,
    pub additions: u64,
    pub deletions: u64,
    pub repositories: usize,
    pub stars: u64,
    /// The stars given in the last 90 days.
    pub new_stars: u64,
    pub forks: u64,
    /// The views in the last 14 days, in total and by day.
    pub views: u64,
    pub daily_views: Vec<u64>,
    /// The weeks up to the one in progress, from January of the year of the first commit or of
    /// the fifth year before this one, whichever is earlier.
    pub weeks: Vec<Week>,
    /// The same months. A week counts towards the month it starts in.
    pub months: Vec<Month>,
    /// Commits by day of the week, from Sunday, and hour of the day.
    pub hours: [[u64; 24]; 7],
    /// Largest first.
    pub languages: Vec<Language>,
    /// The largest languages, and the sum of the others if there are any.
    pub rows: Vec<Language>,
}

/// A week, dated by the Sunday it starts with.
#[derive(Serialize)]
pub struct Week {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub commits: u64,
    pub additions: u64,
    pub deletions: u64,
    /// The `id` of the language with the most commits.
    pub language: String,
}

#[derive(Serialize)]
pub struct Month {
    pub year: i32,
    pub month: u8,
    pub commits: u64,
    pub additions: u64,
    pub deletions: u64,
}

#[derive(Clone, Default, Serialize)]
pub struct Language {
    /// `l0`, `l1` and so on for the languages with a row of their own, `other` for the rest.
    pub id: String,
    pub name: String,
    /// GitHub's colour, adapted to the light and to the dark theme.
    pub light: String,
    pub dark: String,
    /// The size of the code in bytes, and its share of all code.
    pub size: u64,
    pub share: f64,
    /// Commits in total, and in each of the weeks and months.
    pub commits: f64,
    pub weeks: Vec<f64>,
    pub months: Vec<f64>,
}

impl Stats {
    pub fn new(repositories: &[Repository], today: Date) -> Self {
        let this_week = today - Duration::days(today.weekday().number_days_from_sunday().into());
        let since = repositories
            .iter()
            .flat_map(|repo| active_weeks(repo, this_week))
            .map(|week| week.start.year())
            .min()
            .unwrap_or(this_week.year());

        let mut weeks = weeks(since.min(this_week.year() - 5), this_week);
        let count = weeks.len();
        let index = |week: &github::Week| {
            count - 1 - (this_week - week.start.date()).whole_weeks() as usize
        };
        let mut languages = BTreeMap::new();
        let mut hours = [[0; 24]; 7];
        let mut views = BTreeMap::new();
        for repo in repositories {
            for week in active_weeks(repo, this_week) {
                let total = &mut weeks[index(week)];
                total.commits += week.commits;
                total.additions += week.additions;
                total.deletions += week.deletions;
            }
            let code: u64 = repo.languages.iter().map(|language| language.size).sum();
            for github::Language { name, color, size } in &repo.languages {
                let total = languages.entry(name).or_insert_with(|| {
                    let (light, dark) = themed(color.as_deref());
                    Language {
                        name: name.clone(),
                        light,
                        dark,
                        weeks: vec![0.0; count],
                        ..Language::default()
                    }
                });
                total.size += size;
                if code >= LEAST_CODE {
                    for week in active_weeks(repo, this_week) {
                        total.weeks[index(week)] +=
                            week.commits as f64 * *size as f64 / code as f64;
                    }
                }
            }
            for &(day, hour, commits) in &repo.punch_card {
                hours[day][hour] += commits;
            }
            for DailyViews { day, count } in &repo.views {
                *views.entry(day).or_insert(0) += count;
            }
        }

        let mut languages: Vec<_> = languages.into_values().collect();
        languages.sort_by_key(|language| Reverse(language.size));
        let named = if languages.len() > ROWS {
            ROWS - 1
        } else {
            languages.len()
        };
        let code: u64 = languages.iter().map(|language| language.size).sum();
        for (i, language) in languages.iter_mut().enumerate() {
            language.id = if i < named {
                format!("l{i}")
            } else {
                OTHER.into()
            };
            language.share = language.size as f64 / code as f64;
            language.commits = language.weeks.iter().sum();
            let mut commits = language.weeks.iter();
            language.months = by_month(&weeks)
                .map(|month| commits.by_ref().take(month.len()).sum())
                .collect();
        }
        let mut rows = languages[..named].to_vec();
        if named < languages.len() {
            rows.push(add_up(&languages[named..]));
        }
        for (i, week) in weeks.iter_mut().enumerate() {
            // The first of the largest, so that a tie goes to the language with more code.
            let main = languages
                .iter()
                .rev()
                .max_by(|a, b| a.weeks[i].total_cmp(&b.weeks[i]));
            let in_code: f64 = languages.iter().map(|language| language.weeks[i]).sum();
            week.language = main
                .filter(|main| main.weeks[i] > week.commits as f64 - in_code)
                .map_or(OTHER, |main| &main.id)
                .into();
        }

        let daily_views: Vec<_> = views.into_values().collect();
        Self {
            since,
            commits: weeks.iter().map(|week| week.commits).sum(),
            additions: weeks.iter().map(|week| week.additions).sum(),
            deletions: weeks.iter().map(|week| week.deletions).sum(),
            repositories: repositories.len(),
            stars: repositories.iter().map(|repo| repo.stars).sum(),
            new_stars: repositories.iter().map(|repo| repo.new_stars).sum(),
            forks: repositories.iter().map(|repo| repo.forks).sum(),
            views: daily_views.iter().sum(),
            // GitHub does not update all repositories at once, so together they cover more days.
            daily_views: daily_views[daily_views.len().saturating_sub(14)..].to_vec(),
            months: by_month(&weeks)
                .map(|weeks| Month {
                    year: weeks[0].year,
                    month: weeks[0].month,
                    commits: weeks.iter().map(|week| week.commits).sum(),
                    additions: weeks.iter().map(|week| week.additions).sum(),
                    deletions: weeks.iter().map(|week| week.deletions).sum(),
                })
                .collect(),
            weeks,
            hours,
            languages,
            rows,
        }
    }
}

/// The weeks with commits, except for those that a wrong clock has put in the future.
fn active_weeks(repo: &Repository, this_week: Date) -> impl Iterator<Item = &github::Week> {
    repo.weeks
        .iter()
        .filter(move |week| week.commits > 0 && week.start.date() <= this_week)
}

/// The weeks that start in `first_year` or later, up to `last`.
fn weeks(first_year: i32, last: Date) -> Vec<Week> {
    let mut weeks: Vec<_> = iter::successors(Some(last), |week| Some(*week - Duration::WEEK))
        .take_while(|week| week.year() >= first_year)
        .map(|week| Week {
            year: week.year(),
            month: week.month().into(),
            day: week.day(),
            commits: 0,
            additions: 0,
            deletions: 0,
            language: String::new(),
        })
        .collect();
    weeks.reverse();
    weeks
}

fn by_month(weeks: &[Week]) -> impl Iterator<Item = &[Week]> {
    weeks.chunk_by(|a, b| a.month == b.month)
}

fn add_up(languages: &[Language]) -> Language {
    let add_up = |series: fn(&Language) -> &[f64]| {
        (0..series(&languages[0]).len())
            .map(|i| languages.iter().map(|language| series(language)[i]).sum())
            .collect()
    };
    Language {
        id: OTHER.into(),
        name: format!("{} others", languages.len()),
        light: "#afb8c1".into(),
        dark: "#768390".into(),
        size: languages.iter().map(|language| language.size).sum(),
        share: languages.iter().map(|language| language.share).sum(),
        commits: languages.iter().map(|language| language.commits).sum(),
        weeks: add_up(|language| &language.weeks),
        months: add_up(|language| &language.months),
    }
}

#[cfg(test)]
pub mod tests {
    use time::{OffsetDateTime, Time};

    use super::*;

    pub fn date(year: i32, month: u8, day: u8) -> Date {
        Date::from_calendar_date(year, month.try_into().unwrap(), day).unwrap()
    }

    pub fn repository(languages: &[(&str, u64)], weeks: &[(Date, u64)]) -> Repository {
        Repository {
            stars: 0,
            new_stars: 0,
            forks: 0,
            languages: languages
                .iter()
                .map(|&(name, size)| github::Language {
                    name: name.into(),
                    color: Some("#dea584".into()),
                    size,
                })
                .collect(),
            weeks: weeks
                .iter()
                .map(|&(start, commits)| github::Week {
                    start: OffsetDateTime::new_utc(start, Time::MIDNIGHT),
                    additions: 100 * commits,
                    deletions: 10 * commits,
                    commits,
                })
                .collect(),
            punch_card: Vec::new(),
            views: Vec::new(),
        }
    }

    #[test]
    fn counts_every_week_and_month_up_to_today() {
        let repo = repository(&[], &[(date(2026, 11, 29), 3), (date(2026, 12, 6), 4)]);
        let stats = Stats::new(&[repo], date(2026, 12, 16));

        let weeks: Vec<_> = stats
            .weeks
            .iter()
            .map(|week| (week.year, week.month, week.day, week.commits))
            .collect();
        assert_eq!(weeks[0], (2021, 1, 3, 0));
        assert_eq!(
            weeks[weeks.len() - 3..],
            [(2026, 11, 29, 3), (2026, 12, 6, 4), (2026, 12, 13, 0)]
        );
        let months: Vec<_> = stats
            .months
            .iter()
            .map(|month| (month.year, month.month, month.commits))
            .collect();
        assert_eq!(months.len(), 6 * 12);
        assert_eq!(months[0], (2021, 1, 0));
        assert_eq!(months[70..], [(2026, 11, 3), (2026, 12, 4)]);
        assert_eq!((stats.since, stats.commits), (2026, 7));
        assert_eq!((stats.additions, stats.deletions), (700, 70));
    }

    #[test]
    fn goes_back_to_the_first_commit() {
        let repo = repository(&[], &[(date(2015, 6, 7), 1)]);
        let stats = Stats::new(&[repo], date(2026, 12, 16));
        assert_eq!((stats.since, stats.weeks[0].year), (2015, 2015));
    }

    #[test]
    fn ignores_commits_from_the_future() {
        let repo = repository(&[], &[(date(2026, 12, 13), 1), (date(2030, 1, 6), 1)]);
        let stats = Stats::new(&[repo], date(2026, 12, 16));
        assert_eq!(stats.commits, 1);
    }

    #[test]
    fn merges_languages_across_repositories() {
        let repos = [
            repository(&[("C", 30), ("Rust", 20)], &[]),
            repository(&[("Rust", 25)], &[]),
            repository(&[], &[]),
        ];
        let stats = Stats::new(&repos, date(2026, 12, 16));
        let sizes: Vec<_> = stats
            .languages
            .iter()
            .map(|language| (language.name.as_str(), language.size))
            .collect();
        assert_eq!(sizes, [("Rust", 45), ("C", 30)]);
    }

    #[test]
    fn splits_commits_over_the_languages_of_a_repository() {
        let weeks = [date(2026, 11, 29), date(2026, 12, 6)];
        let repos = [
            repository(
                &[("Shell", 1000), ("Rust", 3000)],
                &[(weeks[0], 8), (weeks[1], 8)],
            ),
            // Too little code, so these commits are in no language.
            repository(&[("Batchfile", 999)], &[(weeks[0], 5), (weeks[1], 7)]),
        ];
        let stats = Stats::new(&repos, date(2026, 12, 6));

        let commits: Vec<_> = stats
            .languages
            .iter()
            .map(|language| (language.name.as_str(), language.commits))
            .collect();
        assert_eq!(
            commits,
            [("Rust", 12.0), ("Shell", 4.0), ("Batchfile", 0.0)]
        );
        let rust = &stats.languages[0];
        assert_eq!(rust.weeks[rust.weeks.len() - 2..], [6.0, 6.0]);
        assert_eq!(rust.months[70..], [6.0, 6.0]);
        // Six commits in Rust are more than five in no language, but not more than seven.
        let main = stats.weeks.iter().rev().take(2).map(|week| &week.language);
        assert_eq!(main.collect::<Vec<_>>(), ["other", "l0"]);
    }

    #[test]
    fn adds_up_the_smallest_languages() {
        let week = date(2026, 12, 13);
        let sizes = [50, 20, 11, 8, 5, 3, 2, 1].map(|size| 1000 * size);
        let languages = ["a", "b", "c", "d", "e", "f", "g", "h"]
            .into_iter()
            .zip(sizes);
        let languages: Vec<_> = languages.collect();
        let repo = |count| repository(&languages[..count], &[(week, 100)]);

        let stats = Stats::new(&[repo(8)], week);
        assert_eq!((stats.languages.len(), stats.rows.len()), (8, 7));
        let others = &stats.rows[6];
        assert_eq!(
            (others.name.as_str(), others.id.as_str()),
            ("2 others", "other")
        );
        assert_eq!((others.size, others.commits), (3000, 3.0));
        assert_eq!(others.months.last(), Some(&3.0));

        let stats = Stats::new(&[repo(7)], week);
        let ids: Vec<_> = stats.rows.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(ids, ["l0", "l1", "l2", "l3", "l4", "l5", "l6"]);
    }

    #[test]
    fn keeps_the_last_fourteen_days_of_views() {
        // GitHub had counted a day less for the second repository.
        let repos = [2, 1].map(|first| Repository {
            views: (first..first + 14)
                .map(|day| DailyViews {
                    day: format!("2026-12-{day:02}T00:00:00Z"),
                    count: day,
                })
                .collect(),
            ..repository(&[], &[])
        });
        let stats = Stats::new(&repos, date(2026, 12, 16));
        assert_eq!(stats.daily_views.len(), 14);
        assert_eq!(stats.daily_views[0], 4);
        assert_eq!(stats.daily_views[13], 15);
        assert_eq!(stats.views, (1..=14).sum::<u64>() + (2..=15).sum::<u64>());
    }
}
