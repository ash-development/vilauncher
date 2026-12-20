//! Read-only, lazy GitHub comparisons. No git fetch, build, or install writes. A fork GitHub
//! took down is compared on GTA HUB's copy of it (gtahub.rs), whose API answers in GitHub's shape.
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

pub(crate) type Key = (String, Option<String>, String, String);
#[derive(Clone, Serialize)]
pub(crate) struct Notes {
    base: String,
    head: String,
    url: String,
    total: usize,
    files: usize,
    partial: bool,
    category: &'static str,
    commits: Vec<Commit>,
}
#[derive(Clone, Serialize)]
struct Commit {
    sha: String,
    title: String,
    parent_count: usize,
}
#[derive(Deserialize)]
struct Compare {
    status: String,
    total_commits: usize,
    commits: Vec<ApiCommit>,
    files: Vec<File>,
    base_commit: Sha,
    merge_base_commit: Sha,
}
#[derive(Deserialize)]
struct Sha {
    sha: String,
}
#[derive(Deserialize)]
struct ApiCommit {
    sha: String,
    parents: Vec<Sha>,
    commit: Message,
}
#[derive(Deserialize)]
struct Message {
    message: String,
}
#[derive(Deserialize)]
struct File {
    filename: String,
    #[serde(default)]
    previous_filename: Option<String>,
}
/// Forgejo's comparison (GTA HUB): the commits in head and not in base, newest first, and the
/// files, without GitHub's status or merge base.
#[derive(Deserialize)]
struct CopyCompare {
    total_commits: usize,
    commits: Vec<ApiCommit>,
    #[serde(default)]
    files: Vec<File>,
}
type Cached = (Instant, Result<Notes, String>);
static CACHE: OnceLock<Mutex<HashMap<Key, Cached>>> = OnceLock::new();

fn sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
fn repository(s: &str) -> Option<&str> {
    let s = s
        .strip_prefix("https://github.com/")
        .unwrap_or(s)
        .trim_end_matches(".git");
    let parts: Vec<_> = s.split('/').collect();
    (parts.len() == 2
        && parts.iter().all(|p| {
            !p.is_empty()
                && *p != "."
                && *p != ".."
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        }))
    .then_some(s)
}

pub(crate) fn get(key: Key) -> Result<Notes, String> {
    // Serialize requests on a blocking worker: simultaneous opens share one request.
    // Bound both cache and traffic; failures are cached too (including rate limits).
    let mut cache = CACHE.get_or_init(Default::default).lock().unwrap();
    cached(&mut cache, key, fetch)
}

fn cached(
    cache: &mut HashMap<Key, Cached>,
    key: Key,
    fetch: impl FnOnce(&Key) -> Result<Notes, String>,
) -> Result<Notes, String> {
    let ttl = Duration::from_secs(15 * 60);
    cache.retain(|_, (at, _)| at.elapsed() < ttl);
    if let Some((_, result)) = cache.get(&key) {
        return result.clone();
    }
    if cache.len() >= 32 {
        return Err("rateLimit".into());
    }
    let result = fetch(&key);
    cache.insert(key, (Instant::now(), result.clone()));
    result
}

fn fetch(key: &Key) -> Result<Notes, String> {
    let (repo, _, base, head) = key;
    if !sha(base) || !sha(head) {
        return Err("missingBase".into());
    }
    if let Some(slug) = crate::gtahub::slug_of(repo) {
        return fetch_copy(&slug, base, head);
    }
    let repo = repository(repo).ok_or("unavailable")?;
    let endpoint =
        format!("https://api.github.com/repos/{repo}/compare/{base}...{head}?per_page=100");
    // Through `github`: it sends the last answer's ETag and waits out GitHub's rate limit
    // instead of asking again.
    let bytes = crate::github::get(&endpoint, 2_000_000).map_err(|e| {
        use crate::github::Error;
        match e {
            Error::Limited(_) | Error::Status(403 | 429) => "rateLimit",
            Error::Status(404 | 422) => "missingBase",
            Error::TooLarge => "unavailable",
            _ => "error",
        }
        .to_string()
    })?;
    let data: Compare = serde_json::from_slice(&bytes).map_err(|_| "error")?;
    let url = format!("https://github.com/{repo}/compare/{base}...{head}");
    summarize(&url, base, head, data)
}

/// The comparison on GTA HUB's copy of GitHub's `slug`. Forgejo gives no status, so the
/// update is a fast forward only when nothing in `base` is missing from `head`.
fn fetch_copy(slug: &str, base: &str, head: &str) -> Result<Notes, String> {
    let ask = |from: &str, to: &str| -> Result<CopyCompare, String> {
        let body = crate::gtahub::api(slug, &format!("/compare/{from}...{to}"), 2_000_000)
            .map_err(|_| "error".to_owned())?
            .ok_or_else(|| "missingBase".to_owned())?;
        serde_json::from_slice(&body).map_err(|_| "error".to_owned())
    };
    let behind = ask(head, base)?;
    let ahead = ask(base, head)?;
    let path = crate::gtahub::path_of(slug).ok_or("unavailable")?;
    let url = format!("{}/{path}/compare/{base}...{head}", crate::gtahub::HOST);
    summarize(&url, base, head, copy_comparison(base, ahead, &behind))
}

/// Forgejo's two comparisons as GitHub's one: `ahead` is base...head, `behind` head...base.
fn copy_comparison(base: &str, ahead: CopyCompare, behind: &CopyCompare) -> Compare {
    let status = match (ahead.total_commits, behind.total_commits) {
        (0, 0) => "identical",
        (_, 0) => "ahead",
        (0, _) => "behind",
        _ => "diverged",
    };
    let mut commits = ahead.commits;
    // Oldest first, as GitHub lists them.
    commits.reverse();
    Compare {
        status: status.into(),
        total_commits: ahead.total_commits,
        commits,
        files: ahead.files,
        base_commit: Sha { sha: base.into() },
        merge_base_commit: Sha { sha: base.into() },
    }
}

fn maintenance(path: &str) -> bool {
    path.starts_with(".github/")
        || path.starts_with("docs/")
        || matches!(
            path,
            "README.md" | "LICENSE" | "LICENSE.md" | ".gitignore" | "CONTRIBUTING.md" | "AGENTS.md"
        )
}
fn summarize(url: &str, base: &str, head: &str, data: Compare) -> Result<Notes, String> {
    // A three-dot comparison is only the installed-to-new delta for a fast forward.
    if data.status != "ahead" || data.base_commit.sha != base || data.merge_base_commit.sha != base
    {
        return Err("diverged".into());
    }
    let partial = data.files.len() >= 300 || data.total_commits > data.commits.len();
    let category = if !partial
        && !data.files.is_empty()
        && data.files.iter().all(|f| {
            maintenance(&f.filename) && f.previous_filename.as_deref().is_none_or(maintenance)
        }) {
        "maintenance"
    } else {
        "other"
    };
    Ok(Notes {
        base: base.into(),
        head: head.into(),
        url: url.into(),
        total: data.total_commits,
        files: data.files.len(),
        partial,
        category,
        commits: data
            .commits
            .into_iter()
            .take(100)
            .map(|c| Commit {
                sha: c.sha,
                parent_count: c.parents.len(),
                title: c.commit.message.lines().next().unwrap_or("").to_owned(),
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn comparison(status: &str, paths: &[(&str, Option<&str>)]) -> Compare {
        Compare {
            status: status.into(),
            total_commits: 2,
            base_commit: Sha {
                sha: "a".repeat(40),
            },
            merge_base_commit: Sha {
                sha: "a".repeat(40),
            },
            commits: (0..2)
                .map(|_| ApiCommit {
                    sha: "b".repeat(40),
                    parents: vec![Sha {
                        sha: "a".repeat(40),
                    }],
                    commit: Message {
                        message: "Title\nBody".into(),
                    },
                })
                .collect(),
            files: paths
                .iter()
                .map(|(p, old)| File {
                    filename: (*p).into(),
                    previous_filename: old.map(str::to_owned),
                })
                .collect(),
        }
    }
    #[test]
    fn workflows_are_maintenance_without_runtime_claims() {
        let n = summarize(
            &format!(
                "https://github.com/owner/repo/compare/{}...{}",
                "a".repeat(40),
                "b".repeat(40)
            ),
            &"a".repeat(40),
            &"b".repeat(40),
            comparison("ahead", &[(".github/workflows/game-requests.yml", None)]),
        )
        .unwrap();
        assert_eq!(n.category, "maintenance");
        assert_eq!(n.files, 1);
        assert_eq!(n.total, 2);
        assert_eq!(n.commits[0].title, "Title");
        assert!(n
            .url
            .ends_with(&format!("{}...{}", "a".repeat(40), "b".repeat(40))));
    }

    #[test]
    fn parent_counts_and_complete_titles_survive_the_comparison() {
        let mut c = comparison("ahead", &[("src/game.cpp", None)]);
        let long_title = format!("Merge is only a word here: {}", "long title ".repeat(50));
        c.commits[0].commit.message = format!("{long_title}\n\nBody is not a title");
        c.commits[1].commit.message = "Integrate changes without a merge prefix".into();
        c.commits[1].parents.push(Sha {
            sha: "c".repeat(40),
        });
        let n = summarize("u", &"a".repeat(40), &"b".repeat(40), c).unwrap();
        assert_eq!(n.total, 2);
        assert_eq!(n.commits[0].parent_count, 1);
        assert_eq!(n.commits[0].title, long_title);
        assert_eq!(n.commits[1].parent_count, 2);
        let json = serde_json::to_value(&n).unwrap();
        assert_eq!(json["commits"][1]["parent_count"], 2);
    }

    #[test]
    fn github_parents_are_required_instead_of_guessing_from_titles() {
        let c: ApiCommit = serde_json::from_str(r#"{"sha":"abc","parents":[{"sha":"one"},{"sha":"two"},{"sha":"three"}],"commit":{"message":"Integrate"}}"#).unwrap();
        assert_eq!(c.parents.len(), 3);
        assert!(serde_json::from_str::<ApiCommit>(
            r#"{"sha":"abc","commit":{"message":"Merge branch"}}"#
        )
        .is_err());
    }
    #[test]
    fn unknown_and_renamed_source_are_not_maintenance() {
        for paths in [
            vec![("src/game.cpp", None)],
            vec![("docs/old.cpp", Some("src/game.cpp"))],
        ] {
            assert_eq!(
                summarize(
                    "u",
                    &"a".repeat(40),
                    &"b".repeat(40),
                    comparison("ahead", &paths)
                )
                .unwrap()
                .category,
                "other"
            );
        }
    }
    #[test]
    fn incomplete_and_diverged_are_conservative() {
        let mut c = comparison("ahead", &[("docs/a.md", None)]);
        c.total_commits = 101;
        let n = summarize("u", &"a".repeat(40), &"b".repeat(40), c).unwrap();
        assert!(n.partial);
        assert_eq!(n.category, "other");
        for status in ["diverged", "behind", "identical"] {
            assert!(summarize(
                "u",
                &"a".repeat(40),
                &"b".repeat(40),
                comparison(status, &[])
            )
            .is_err());
        }
    }
    #[test]
    fn a_copys_comparison_reads_as_githubs_only_for_a_fast_forward() {
        // Shaped as git.gtahub.st's /compare/<base>...<head> answers (Forgejo): newest first.
        let ahead = || -> CopyCompare {
            serde_json::from_str(&format!(
                r#"{{"total_commits":2,"commits":[
                    {{"sha":"{c}","parents":[{{"sha":"{b}"}}],"commit":{{"message":"Second\nbody"}}}},
                    {{"sha":"{b}","parents":[{{"sha":"{a}"}}],"commit":{{"message":"First"}}}}],
                  "files":[{{"filename":"docs/ROADMAP.md","status":"modified"}}]}}"#,
                a = "a".repeat(40),
                b = "b".repeat(40),
                c = "c".repeat(40)
            ))
            .unwrap()
        };
        let none: CopyCompare =
            serde_json::from_str(r#"{"total_commits":0,"commits":[],"files":[]}"#).unwrap();
        let (base, head) = ("a".repeat(40), "c".repeat(40));
        let n = summarize("u", &base, &head, copy_comparison(&base, ahead(), &none)).unwrap();
        assert!(n.url.starts_with("u"));
        assert_eq!(n.total, 2);
        assert_eq!(n.commits[0].title, "First");
        assert_eq!(n.commits[1].title, "Second");
        assert_eq!(n.category, "maintenance");
        // Something in base that head lacks: not the update's own delta.
        let one: CopyCompare =
            serde_json::from_str(r#"{"total_commits":1,"commits":[],"files":[]}"#).unwrap();
        assert!(summarize("u", &base, &head, copy_comparison(&base, ahead(), &one)).is_err());
    }

    #[test]
    fn hosts_and_refs_are_restricted() {
        for bad in [
            "https://gitlab.com/o/r",
            "https://github.com/o/r?x",
            "../r",
            "o/r/extra",
        ] {
            assert!(repository(bad).is_none());
        }
        assert_eq!(repository("https://github.com/o/r.git"), Some("o/r"));
        assert!(!sha("main"));
        assert!(sha(&"a".repeat(40)));
    }

    #[test]
    fn failures_are_cached_and_endpoints_and_branch_are_part_of_key() {
        let mut cache = HashMap::new();
        let key = ("o/r".into(), None, "a".repeat(40), "b".repeat(40));
        assert!(cached(&mut cache, key.clone(), |_| Err("rateLimit".into())).is_err());
        assert_eq!(
            cached(&mut cache, key.clone(), |_| panic!(
                "must reuse cached failure"
            ))
            .err()
            .as_deref(),
            Some("rateLimit")
        );
        for changed in [
            ("other/r".into(), None, key.2.clone(), key.3.clone()),
            (
                key.0.clone(),
                Some("dev".into()),
                key.2.clone(),
                key.3.clone(),
            ),
            (key.0.clone(), None, "c".repeat(40), key.3.clone()),
            (key.0.clone(), None, key.2.clone(), "c".repeat(40)),
        ] {
            let mut called = false;
            let _ = cached(&mut cache, changed, |_| {
                called = true;
                Err("error".into())
            });
            assert!(called);
        }
        cache.get_mut(&key).unwrap().0 = Instant::now() - Duration::from_secs(901);
        let mut called = false;
        let _ = cached(&mut cache, key, |_| {
            called = true;
            Err("error".into())
        });
        assert!(called);
    }
}
