//! GTA HUB's copies of GitHub projects, for forks GitHub took down after a DMCA notice.
//!
//! GTA HUB (gtahub.st) is a third-party community site, not run by VILauncher. Its Forgejo
//! instance, git.gtahub.st, keeps a read-only copy of public GitHub repositories in its
//! `github` organisation, named `<owner>--<name>` and synced every few minutes, with their
//! releases. A copy is kept when the original disappears. VILauncher hosts nothing: when
//! GitHub refuses a project, its source and its releases are read from that copy instead,
//! through Forgejo's API (the same shape as Gitea's).

use std::collections::BTreeMap;
use std::io::Read;
use std::sync::Mutex;
use std::time::Duration;

use crate::release::{Asset, Release};

/// The Forgejo instance.
pub(crate) const HOST: &str = "https://git.gtahub.st";

/// The site, for the log and the docs.
pub(crate) const NAME: &str = "GTA HUB (git.gtahub.st)";

/// Answers already had this session, by `owner/name`: the copy's link, or None for no copy.
static KNOWN: Mutex<BTreeMap<String, Option<String>>> = Mutex::new(BTreeMap::new());

/// `github/<owner>--<name>`: where GTA HUB keeps its copy of GitHub's `owner/name`.
pub(crate) fn path_of(slug: &str) -> Option<String> {
    let (owner, name) = slug.split_once('/')?;
    let part = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            && s != "."
            && s != ".."
    };
    (part(owner) && part(name) && !name.contains('/')).then(|| format!("github/{owner}--{name}"))
}

/// Whether `link` is one of GTA HUB's copies (a mirror the list gave, or one found here).
pub(crate) fn is_copy(link: &str) -> bool {
    link.starts_with(&format!("{HOST}/github/"))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .user_agent(crate::brand::USER_AGENT)
        .build()
}

/// The body of a GET to GTA HUB's API, at most `max` bytes; None for a 404, Err otherwise.
fn get(url: &str, max: u64) -> Result<Option<Vec<u8>>, String> {
    match agent().get(url).call() {
        Ok(response) => {
            let mut body = Vec::new();
            response
                .into_reader()
                .take(max + 1)
                .read_to_end(&mut body)
                .map_err(|error| error.to_string())?;
            if body.len() as u64 > max {
                return Err(format!("{NAME} answered more than expected"));
            }
            Ok(Some(body))
        }
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Err(ureq::Error::Status(code, _)) => Err(format!("{NAME} answered {code}")),
        Err(error) => Err(format!("could not reach {NAME}: {error}")),
    }
}

/// The clone link of GTA HUB's copy of GitHub's `slug` (`owner/name`), when it has one with
/// commits in it. Asked once a session per project; an unanswered question is asked again.
pub(crate) fn copy_of(slug: &str) -> Option<String> {
    let path = path_of(slug)?;
    if let Some(known) = KNOWN.lock().unwrap().get(slug) {
        return known.clone();
    }
    let answer = match get(&format!("{HOST}/api/v1/repos/{path}"), 1 << 20) {
        Ok(Some(body)) => {
            let json: serde_json::Value = serde_json::from_slice(&body).ok()?;
            (json["empty"].as_bool() != Some(true)).then(|| format!("{HOST}/{path}"))
        }
        Ok(None) => None,
        // Offline or busy: not remembered, so the next look asks again.
        Err(_) => return None,
    };
    KNOWN
        .lock()
        .unwrap()
        .insert(slug.to_owned(), answer.clone());
    answer
}

/// A GET to the API of GTA HUB's copy of GitHub's `slug`: `rest` is what follows the
/// repository (`/commits?limit=20`). None when there is no such copy or path (404).
pub(crate) fn api(slug: &str, rest: &str, max: u64) -> Result<Option<Vec<u8>>, String> {
    let Some(path) = path_of(slug) else {
        return Ok(None);
    };
    get(&format!("{HOST}/api/v1/repos/{path}{rest}"), max)
}

/// GitHub's `owner/name` of one of GTA HUB's copies (`{HOST}/github/<owner>--<name>`).
pub(crate) fn slug_of(link: &str) -> Option<String> {
    let rest = link
        .strip_prefix(&format!("{HOST}/github/"))?
        .trim_end_matches('/')
        .trim_end_matches(".git");
    let (owner, name) = rest.split_once("--")?;
    let slug = format!("{owner}/{name}");
    (path_of(&slug).as_deref() == Some(&format!("github/{rest}")[..])).then_some(slug)
}

/// The releases of GTA HUB's copy of `slug`, newest first, drafts left out; empty when there
/// is no copy or it has none.
pub(crate) fn releases(slug: &str) -> Result<Vec<Release>, String> {
    let Some(path) = path_of(slug) else {
        return Ok(Vec::new());
    };
    match get(
        &format!("{HOST}/api/v1/repos/{path}/releases?limit=20"),
        8 * 1024 * 1024,
    )? {
        Some(body) => parse_releases(&body),
        None => Ok(Vec::new()),
    }
}

/// Forgejo's release list: full releases first, then pre-releases, each newest first.
pub(crate) fn parse_releases(body: &[u8]) -> Result<Vec<Release>, String> {
    let json: serde_json::Value =
        serde_json::from_slice(body).map_err(|error| format!("{NAME}'s answer: {error}"))?;
    let list = json
        .as_array()
        .ok_or_else(|| format!("{NAME}'s answer is not a release list"))?;
    let mut full = Vec::new();
    let mut pre = Vec::new();
    for r in list {
        if r["draft"].as_bool() == Some(true) {
            continue;
        }
        let Some(tag) = r["tag_name"]
            .as_str()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        else {
            continue;
        };
        let assets = r["assets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| {
                let name = a["name"].as_str()?.to_owned();
                let url = a["browser_download_url"].as_str()?;
                // Only the copy's own release downloads.
                if !is_copy(url) || !crate::build_zip::valid_component(&name) {
                    return None;
                }
                Some(Asset {
                    name,
                    url: url.to_owned(),
                    size: a["size"].as_u64().unwrap_or(0),
                    digest: None,
                })
            })
            .collect();
        let release = Release {
            tag: tag.to_owned(),
            assets,
        };
        if r["prerelease"].as_bool() == Some(true) {
            pre.push(release);
        } else {
            full.push(release);
        }
    }
    full.extend(pre);
    Ok(full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_link_names_its_github_repo() {
        assert_eq!(
            slug_of(&format!("{HOST}/github/o--r")).as_deref(),
            Some("o/r")
        );
        assert_eq!(
            slug_of(&format!("{HOST}/github/ByBogdy--victory-bogdy.git")).as_deref(),
            Some("ByBogdy/victory-bogdy")
        );
        assert_eq!(slug_of(&format!("{HOST}/someone/o--r")), None);
        assert_eq!(slug_of(&format!("{HOST}/github/no-separator")), None);
        assert_eq!(slug_of(&format!("{HOST}/github/o--r/extra")), None);
        assert_eq!(slug_of("https://github.com/o/r"), None);
    }

    #[test]
    fn a_github_repo_has_its_place_on_gtahub() {
        assert_eq!(
            path_of("ByBogdy/victory-bogdy").as_deref(),
            Some("github/ByBogdy--victory-bogdy")
        );
        assert_eq!(path_of("x"), None);
        assert_eq!(path_of("a/../b"), None);
        assert_eq!(path_of("a/b/c"), None);
        assert!(is_copy("https://git.gtahub.st/github/o--r"));
        assert!(!is_copy("https://git.gtahub.st/someone/o--r"));
        assert!(!is_copy("https://example.org/github/o--r"));
    }

    #[test]
    fn releases_are_read_full_first_with_only_the_copys_downloads() {
        // Trimmed from git.gtahub.st/api/v1/repos/github/ByBogdy--victory-bogdy/releases.
        let body = br#"[
          {"tag_name":"v2.5.0-rc","draft":false,"prerelease":true,"assets":[]},
          {"tag_name":"secret","draft":true,"prerelease":false,"assets":[]},
          {"tag_name":"v2.4.0","draft":false,"prerelease":false,"assets":[
            {"name":"victory-bogdy-v2.4.0-windows-x64-x86-64-v3.zip","size":158760692,
             "browser_download_url":"https://git.gtahub.st/github/ByBogdy--victory-bogdy/releases/download/v2.4.0/victory-bogdy-v2.4.0-windows-x64-x86-64-v3.zip"},
            {"name":"elsewhere.zip","size":1,"browser_download_url":"https://example.org/elsewhere.zip"}
          ]}
        ]"#;
        let list = parse_releases(body).unwrap();
        let tags: Vec<&str> = list.iter().map(|r| r.tag.as_str()).collect();
        assert_eq!(tags, ["v2.4.0", "v2.5.0-rc"]);
        assert_eq!(list[0].assets.len(), 1);
        assert_eq!(list[0].assets[0].size, 158760692);
        assert!(list[0].assets[0].digest.is_none());
    }
}
