//! The landing page props: the GitHub profile, the EVE pilot, the featured
//! projects, the public repositories and the stack.

use serde::Serialize;

use crate::featured::FeaturedSource;
use crate::github::Repository;

/// Languages that say nothing about what is being built.
pub const NON_APP_LANGUAGES: [&str; 4] = ["Dockerfile", "Shell", "HTML", "CSS"];

/// One `featured` entry, its GitHub fields from the matching public
/// repository (null while the source is closed).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeaturedProject {
    pub name: String,
    pub description: String,
    pub logo: Option<String>,
    pub logo_dark: Option<String>,
    pub site_url: Option<String>,
    pub github_url: Option<String>,
    pub language: Option<String>,
    pub stargazers_count: Option<i64>,
}

/// The repositories the page lists: public, not forks, and not dot
/// repositories like `.github`, in GitHub's order.
pub fn public_repositories(all: &[Repository]) -> Vec<Repository> {
    all.iter()
        .filter(|repository| {
            !repository.is_private && !repository.is_fork && !repository.name.starts_with('.')
        })
        .cloned()
        .collect()
}

/// The three most used languages over every repository the token sees,
/// private ones included, forks and non-app languages left out. Ties keep
/// the order the languages first appear in.
pub fn stack_languages(all: &[Repository]) -> Vec<String> {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for repository in all {
        let Some(language) = repository.language.as_deref() else {
            continue;
        };
        if repository.is_fork || NON_APP_LANGUAGES.contains(&language) {
            continue;
        }
        match counts.iter_mut().find(|(seen, _)| *seen == language) {
            Some((_, count)) => *count += 1,
            None => counts.push((language, 1)),
        }
    }
    // A stable sort: ties keep their order.
    counts.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
    counts
        .into_iter()
        .take(3)
        .map(|(language, _)| language.to_owned())
        .collect()
}

/// The featured projects, each matched by `fullName` to a public
/// repository. GitHub names ignore case, and so does the match: a rename
/// that only changes the case must not make a project look closed source.
pub fn featured_projects(
    sources: &[FeaturedSource],
    public: &[Repository],
) -> Vec<FeaturedProject> {
    sources
        .iter()
        .map(|source| {
            let repository = source.repository.and_then(|full_name| {
                public
                    .iter()
                    .find(|repository| repository.full_name.eq_ignore_ascii_case(full_name))
            });
            FeaturedProject {
                name: source.name.to_owned(),
                description: source.description.to_owned(),
                logo: source.logo.map(str::to_owned),
                logo_dark: source.logo_dark.map(str::to_owned),
                site_url: source.site_url.map(str::to_owned),
                github_url: repository.map(|repository| repository.html_url.clone()),
                language: repository.and_then(|repository| repository.language.clone()),
                stargazers_count: repository.map(|repository| repository.stargazers_count),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::featured::FeaturedSource;
    use crate::github::Owner;

    fn repository(full_name: &str, language: Option<&str>) -> Repository {
        let (owner, name) = full_name.split_once('/').expect("owner/name");
        Repository {
            id: 1,
            name: name.to_owned(),
            full_name: full_name.to_owned(),
            owner: Owner {
                login: owner.to_owned(),
                avatar_url: String::new(),
            },
            description: None,
            html_url: format!("https://github.com/{full_name}"),
            homepage: None,
            language: language.map(str::to_owned),
            stargazers_count: 4,
            forks_count: 0,
            open_issues_count: 0,
            is_private: false,
            is_fork: false,
            is_archived: false,
            pushed_at: None,
            topics: Vec::new(),
        }
    }

    #[test]
    fn private_forked_and_dot_repositories_are_not_listed() {
        let mut private = repository("a/private", None);
        private.is_private = true;
        let mut fork = repository("a/fork", None);
        fork.is_fork = true;
        let all = [
            repository("a/one", None),
            private,
            fork,
            repository("a/.github", None),
            repository("a/.dotfiles", None),
            repository("a/two.dots", None),
        ];
        let names: Vec<String> = public_repositories(&all)
            .into_iter()
            .map(|repository| repository.full_name)
            .collect();
        assert_eq!(names, ["a/one", "a/two.dots"]);
    }

    #[test]
    fn the_stack_keeps_first_seen_order_on_ties() {
        let all = [
            repository("a/1", Some("TypeScript")),
            repository("a/2", Some("Rust")),
            repository("a/3", Some("Rust")),
            repository("a/4", Some("CSS")),
            repository("a/5", Some("CSS")),
            repository("a/6", Some("Go")),
            repository("a/7", Some("TypeScript")),
            repository("a/8", Some("PHP")),
        ];
        assert_eq!(stack_languages(&all), ["TypeScript", "Rust", "Go"]);
        assert_eq!(stack_languages(&all[..1]), ["TypeScript"]);
        assert_eq!(stack_languages(&[]), Vec::<String>::new());
    }

    #[test]
    fn featured_projects_take_their_stats_from_the_public_repository() {
        let sources = [
            FeaturedSource {
                logo: Some("/logos/a.svg"),
                logo_dark: Some("/logos/a-dark.svg"),
                site_url: Some("https://a.example"),
                repository: Some("a/one"),
                ..FeaturedSource::new("One", "First")
            },
            FeaturedSource {
                repository: Some("a/missing"),
                ..FeaturedSource::new("Two", "Second")
            },
            FeaturedSource::new("Three", "Third"),
        ];
        let featured = featured_projects(&sources, &[repository("a/one", Some("Rust"))]);
        assert_eq!(
            serde_json::to_value(&featured).expect("json"),
            serde_json::json!([
                {
                    "name": "One",
                    "description": "First",
                    "logo": "/logos/a.svg",
                    "logoDark": "/logos/a-dark.svg",
                    "siteUrl": "https://a.example",
                    "githubUrl": "https://github.com/a/one",
                    "language": "Rust",
                    "stargazersCount": 4,
                },
                {
                    "name": "Two",
                    "description": "Second",
                    "logo": null,
                    "logoDark": null,
                    "siteUrl": null,
                    "githubUrl": null,
                    "language": null,
                    "stargazersCount": null,
                },
                {
                    "name": "Three",
                    "description": "Third",
                    "logo": null,
                    "logoDark": null,
                    "siteUrl": null,
                    "githubUrl": null,
                    "language": null,
                    "stargazersCount": null,
                },
            ])
        );
    }
}
