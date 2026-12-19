//! Checking GitHub for a newer release.

use std::time::Duration;

use serde::Deserialize;
use ureq::tls::{TlsConfig, TlsProvider};

use crate::{VERSION, repo_slug};

/// The latest published release.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub html_url: String,
}

/// What the update check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateCheck {
    UpToDate { latest: String },
    Available(Release),
    Failed(String),
}

/// Asks the GitHub API for the latest release of this repository.
pub fn fetch_latest_release() -> Result<Release, String> {
    let config = ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(10)))
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        repo_slug()
    );

    let mut response = agent
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .header(
            "User-Agent",
            &format!("valorant-resolution-changer/{VERSION}"),
        )
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(404) => String::from("No releases have been published yet."),
            ureq::Error::StatusCode(code) => format!("GitHub answered with HTTP {code}."),
            _ => String::from("Couldn't reach GitHub. Check your connection."),
        })?;
    response
        .body_mut()
        .read_json::<Release>()
        .map_err(|_| String::from("GitHub sent a response this version can't read."))
}

/// Runs the full check and compares against this build's version.
pub fn check_for_update() -> UpdateCheck {
    match fetch_latest_release() {
        Ok(release) if is_newer(&release.tag_name, VERSION) => UpdateCheck::Available(release),
        Ok(release) => UpdateCheck::UpToDate {
            latest: release.tag_name,
        },
        Err(message) => UpdateCheck::Failed(message),
    }
}

/// Numeric parts of a version tag: `v2.1.0` → `[2, 1, 0]`.
fn version_parts(tag: &str) -> Vec<u64> {
    tag.trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-', '+'])
        .map_while(|part| part.parse::<u64>().ok())
        .collect()
}

/// Whether `latest` is a higher version than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    let (mut a, mut b) = (version_parts(latest), version_parts(current));
    let len = a.len().max(b.len());
    a.resize(len, 0);
    b.resize(len, 0);
    a > b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("v2.0.1", "2.0.0"));
        assert!(is_newer("v2.1", "2.0.9"));
        assert!(is_newer("3.0.0", "2.99.99"));
        assert!(!is_newer("v2.0.0", "2.0.0"));
        assert!(!is_newer("v2.0", "2.0.0"));
        assert!(!is_newer("v1.9.9", "2.0.0"));
        assert!(!is_newer("nightly", "2.0.0"));
    }
}
