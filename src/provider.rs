use crate::{Error, Fetch, Holiday, parse};

const BASE_URL: &str = "https://www.officeholidays.com/countries";

const MALAYSIA_REGIONS: [&str; 16] = [
    "Johor",
    "Kedah",
    "Kelantan",
    "Kuala Lumpur",
    "Labuan",
    "Melaka",
    "Negeri Sembilan",
    "Pahang",
    "Penang",
    "Perak",
    "Perlis",
    "Putrajaya",
    "Sabah",
    "Sarawak",
    "Selangor",
    "Terengganu",
];

const MALAYSIA_ALIASES: [(&str, &str); 4] = [
    ("Johore", "Johor"),
    ("KL", "Kuala Lumpur"),
    ("Malacca", "Melaka"),
    ("Pulau Pinang", "Penang"),
];

/// Where a country's regions come from.
enum Regions {
    /// Built-in list, used for Malaysia.
    Malaysia,
    /// Scraped from the country page on first use: (name, URL slug).
    Scraped(Option<Vec<(String, String)>>),
}

pub(crate) struct Provider<'a, F> {
    fetcher: &'a F,
    country: String,
    regions: Regions,
}

impl<'a, F: Fetch> Provider<'a, F> {
    /// The country becomes part of the request URL, so only URL slug characters are allowed.
    pub(crate) fn new(country: &str, fetcher: &'a F) -> Result<Self, Error> {
        if country.is_empty()
            || !country
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err(Error::CountryNotSupported(country.to_string()));
        }

        let country = country.to_ascii_lowercase();
        let regions = if country == "malaysia" {
            Regions::Malaysia
        } else {
            Regions::Scraped(None)
        };

        Ok(Self {
            fetcher,
            country,
            regions,
        })
    }

    pub(crate) async fn supported_regions(&mut self) -> Result<Vec<String>, Error> {
        match &self.regions {
            Regions::Malaysia => Ok(MALAYSIA_REGIONS
                .iter()
                .map(|region| region.to_string())
                .collect()),
            Regions::Scraped(_) => Ok(self
                .scraped_regions()
                .await?
                .iter()
                .map(|(name, _)| name.clone())
                .collect()),
        }
    }

    async fn scraped_regions(&mut self) -> Result<&[(String, String)], Error> {
        if let Regions::Scraped(None) = self.regions {
            let html = self.page(&format!("{BASE_URL}/{}", self.country)).await?;
            self.regions = Regions::Scraped(Some(parse::regions(&html)));
        }

        match &self.regions {
            Regions::Scraped(Some(regions)) => Ok(regions),
            _ => Ok(&[]),
        }
    }

    /// Holidays of the whole country (`None`) or of one region.
    pub(crate) async fn holidays(
        &mut self,
        region: Option<&str>,
        year: i32,
    ) -> Result<Vec<Holiday>, Error> {
        let url = match region {
            None => format!("{BASE_URL}/{}/{year}", self.country),
            Some(region) => {
                let slug = self.region_slug(region).await?;
                format!("{BASE_URL}/{}/{slug}/{year}", self.country)
            }
        };

        Ok(parse::holidays(&self.page(&url).await?, year))
    }

    async fn region_slug(&mut self, region: &str) -> Result<String, Error> {
        let (region, slug) = match self.regions {
            Regions::Malaysia => {
                let region = MALAYSIA_ALIASES
                    .iter()
                    .find(|(alias, _)| alias.eq_ignore_ascii_case(region))
                    .map_or(region, |(_, official)| official);
                let slug = MALAYSIA_REGIONS
                    .iter()
                    .find(|name| name.eq_ignore_ascii_case(region))
                    .map(|name| name.replace(' ', "-"));

                (region, slug)
            }
            Regions::Scraped(_) => {
                let slug = self
                    .scraped_regions()
                    .await?
                    .iter()
                    .find(|(name, _)| name.to_lowercase() == region.to_lowercase())
                    .map(|(_, slug)| slug.clone());

                (region, slug)
            }
        };

        slug.ok_or_else(|| Error::RegionNotSupported(region.to_string()))
    }

    async fn page(&self, url: &str) -> Result<String, Error> {
        let page = self.fetcher.fetch(url).await?;

        if page.status != 200 {
            return Err(Error::Status {
                url: url.to_string(),
                status: page.status,
            });
        }

        Ok(page.body)
    }
}
