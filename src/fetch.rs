use std::future::Future;

use crate::Error;

const USER_AGENT: &str = concat!(
    "Mozilla/5.0 (compatible; country-holiday/",
    env!("CARGO_PKG_VERSION"),
    ")"
);

/// A fetched page: HTTP status code and body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub status: u16,
    pub body: String,
}

/// Fetches pages over HTTP. Implement it to plug in your own client, caching or test fixtures.
pub trait Fetch: Send + Sync {
    /// Fetch `url` with a GET request. Non-2xx responses are returned as a [`Page`], not an error.
    fn fetch(&self, url: &str) -> impl Future<Output = Result<Page, Error>> + Send;
}

/// Default [`Fetch`] implementation backed by [`reqwest`].
#[derive(Debug, Clone)]
pub struct HttpFetcher {
    client: reqwest::Client,
}

impl HttpFetcher {
    /// Create a fetcher with a default client.
    ///
    /// # Panics
    ///
    /// Panics if the TLS backend cannot be initialised, like [`reqwest::Client::new`].
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .build()
            .expect("failed to initialise the HTTP client");

        Self::with_client(client)
    }

    /// Use a preconfigured [`reqwest::Client`] (proxy, timeouts, user agent, ...).
    pub fn with_client(client: reqwest::Client) -> Self {
        Self { client }
    }
}

impl Default for HttpFetcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Fetch for HttpFetcher {
    async fn fetch(&self, url: &str) -> Result<Page, Error> {
        let response = self.client.get(url).send().await?;
        let status = response.status().as_u16();
        let body = response.text().await?;

        Ok(Page { status, body })
    }
}
