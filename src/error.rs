/// Errors returned by this crate.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The country is not a valid officeholidays.com slug.
    #[error("Holiday provider not found for country: {0}")]
    CountryNotSupported(String),

    /// The region is not listed for the country.
    #[error("Region '{0}' is not supported for this country.")]
    RegionNotSupported(String),

    /// The page was fetched but did not return HTTP 200.
    #[error("Failed to retrieve holidays from {url} (HTTP {status}).")]
    Status { url: String, status: u16 },

    /// The HTTP request failed.
    #[error(transparent)]
    Http(#[from] reqwest::Error),

    /// A custom [`Fetch`](crate::Fetch) implementation failed.
    #[error(transparent)]
    Fetch(Box<dyn std::error::Error + Send + Sync>),

    /// The runtime for [`CountryHoliday::get_blocking`](crate::CountryHoliday::get_blocking) could not start.
    #[cfg(feature = "blocking")]
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
