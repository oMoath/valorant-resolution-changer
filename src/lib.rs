//! Valorant Resolution Changer: a one-click display resolution switcher for Windows.
//!
//! The binary in `main.rs` only wires these modules together; everything that
//! can be tested without a window lives here.

#[cfg(not(windows))]
compile_error!("Valorant Resolution Changer only supports Windows.");

pub mod app;
pub mod config;
pub mod display;
pub mod gpu;
pub mod hotkey;
pub mod icon;
pub mod resolution;
pub mod theme;
pub mod update;
pub mod win;

/// Window title and data folder name. The single-instance check looks the
/// running window up by this exact title, so keep the two in sync.
pub const APP_NAME: &str = "Valorant Resolution Changer";

/// Version from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Public GitHub repository, from `Cargo.toml` (`package.repository`).
pub const REPO_URL: &str = env!("CARGO_PKG_REPOSITORY");

/// `owner/name` part of [`REPO_URL`], used for the GitHub API.
pub fn repo_slug() -> &'static str {
    REPO_URL
        .trim_end_matches('/')
        .strip_prefix("https://github.com/")
        .unwrap_or(REPO_URL)
}

/// Link to the repository's releases page.
pub fn releases_url() -> String {
    format!("{REPO_URL}/releases")
}

/// Link to open a new issue on the repository.
pub fn new_issue_url() -> String {
    format!("{REPO_URL}/issues/new/choose")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repo_slug_is_owner_and_name() {
        let slug = repo_slug();
        assert_eq!(slug.split('/').count(), 2, "slug was {slug}");
        assert!(!slug.contains("github.com"));
    }
}
