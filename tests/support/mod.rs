//! Serves recorded pages from `tests/fixtures` so tests do not depend on the live websites.
//!
//! Fixtures use the same file names as the PHP package's tests: record new ones there.

use std::path::PathBuf;

use country_holiday::{Error, Fetch, Page};
use md5::{Digest, Md5};

pub struct Fixtures;

impl Fixtures {
    fn path(url: &str) -> PathBuf {
        let without_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
        let host_and_path = without_scheme.split(['?', '#']).next().unwrap_or_default();
        let slug = host_and_path
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        let hash = Md5::digest(url.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();

        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(format!("{slug}-{}.json", &hash[..8]))
    }
}

impl Fetch for Fixtures {
    async fn fetch(&self, url: &str) -> Result<Page, Error> {
        let file = Self::path(url);
        let content = std::fs::read_to_string(&file).map_err(|error| {
            Error::Fetch(format!("Missing fixture for {url} ({}): {error}", file.display()).into())
        })?;
        let fixture: serde_json::Value =
            serde_json::from_str(&content).map_err(|error| Error::Fetch(error.into()))?;

        Ok(Page {
            status: fixture["status"].as_u64().unwrap_or_default() as u16,
            body: fixture["body"].as_str().unwrap_or_default().to_string(),
        })
    }
}
