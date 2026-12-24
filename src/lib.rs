//! Public holiday dates for any country listed on [officeholidays.com](https://www.officeholidays.com/countries).
//!
//! Rust port of the [`afiqiqmal/country-holiday`](https://github.com/afiqiqmal/country-holiday) PHP package.
//! The serialized [`Response`] matches the PHP package's array output.
//!
//! ```no_run
//! use country_holiday::{CountryHoliday, Month};
//!
//! # async fn run() -> Result<(), country_holiday::Error> {
//! let response = CountryHoliday::new("malaysia")
//!     .from_states(["Selangor", "Malacca"])
//!     .year(2026)
//!     .filter_by_month(Month::August)
//!     .get()
//!     .await?;
//!
//! println!("{}", response.error_messages.join("\n"));
//! # Ok(())
//! # }
//! ```

mod error;
mod fetch;
mod month;
mod parse;
mod provider;

use jiff::{ZonedDateTime, civil::Date};
use serde::ser::{Serialize, SerializeStruct, Serializer};

pub use error::Error;
pub use fetch::{Fetch, HttpFetcher, Page};
pub use month::Month;
use provider::Provider;

/// Builder for a holiday query. Call [`get`](Self::get) to run it.
#[derive(Debug, Clone)]
pub struct CountryHoliday<F = HttpFetcher> {
    country: String,
    fetcher: F,
    regions: Option<Vec<String>>,
    year: Option<i32>,
    month: Option<Month>,
    group_by_month: bool,
}

impl CountryHoliday<HttpFetcher> {
    /// Query holidays of `country`, an officeholidays.com slug such as `"malaysia"` or `"usa"`.
    pub fn new(country: impl Into<String>) -> Self {
        Self::with_fetcher(country, HttpFetcher::new())
    }
}

impl<F: Fetch> CountryHoliday<F> {
    /// Query holidays of `country`, fetching pages with `fetcher`.
    pub fn with_fetcher(country: impl Into<String>, fetcher: F) -> Self {
        Self {
            country: country.into(),
            fetcher,
            regions: None,
            year: None,
            month: None,
            group_by_month: false,
        }
    }

    /// Every region of the country (the default). A country without regions returns its national list.
    pub fn from_all_states(mut self) -> Self {
        self.regions = None;
        self
    }

    /// A single region, by name or alias (e.g. `"Malacca"` for Melaka).
    pub fn from_state(self, region: impl Into<String>) -> Self {
        self.from_states([region])
    }

    /// Several regions. An empty list returns the national list.
    pub fn from_states<I, S>(mut self, regions: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.regions = Some(regions.into_iter().map(Into::into).collect());
        self
    }

    /// Year to query. Defaults to the current year.
    pub fn year(mut self, year: i32) -> Self {
        self.year = Some(year);
        self
    }

    /// Group each year's holidays by month.
    pub fn group_by_month(mut self) -> Self {
        self.group_by_month = true;
        self
    }

    /// Keep only holidays in `month`. Applied before grouping.
    pub fn filter_by_month(mut self, month: Month) -> Self {
        self.month = Some(month);
        self
    }

    /// Fetch and parse the holidays.
    ///
    /// Fails only when the country is not a valid slug. A region that cannot be fetched is reported
    /// in [`Response::error_messages`] with an empty collection, and [`Response::status`] is `false`.
    pub async fn get(&self) -> Result<Response, Error> {
        let mut provider = Provider::new(&self.country, &self.fetcher)?;
        let year = self
            .year
            .unwrap_or_else(|| i32::from(ZonedDateTime::now().year()));
        let mut error_messages = Vec::new();

        let mut data = match self.query(&mut provider, year, &mut error_messages).await {
            Ok(data) => data,
            Err(error) => {
                error_messages.push(error.to_string());
                Data::Regional(Vec::new())
            }
        };

        match &mut data {
            Data::National(entries) => self.shape(entries),
            Data::Regional(regions) => regions
                .iter_mut()
                .flat_map(|region| &mut region.collection)
                .for_each(|collection| self.shape(&mut collection.data)),
        }

        Ok(Response {
            status: error_messages.is_empty(),
            data,
            error_messages,
            developer: Developer::default(),
        })
    }

    /// Blocking version of [`get`](Self::get). Must not be called from inside an async runtime.
    #[cfg(feature = "blocking")]
    pub fn get_blocking(&self) -> Result<Response, Error> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(self.get())
    }

    async fn query(
        &self,
        provider: &mut Provider<'_, F>,
        year: i32,
        error_messages: &mut Vec<String>,
    ) -> Result<Data, Error> {
        let regions = match &self.regions {
            Some(regions) => regions.clone(),
            None => provider.supported_regions().await?,
        };

        if regions.is_empty() {
            return Ok(Data::National(Entries::Holidays(
                provider.holidays(None, year).await?,
            )));
        }

        let mut result = Vec::with_capacity(regions.len());

        for region in regions {
            let collection = match provider.holidays(Some(&region), year).await {
                Ok(holidays) => vec![YearCollection {
                    year,
                    data: Entries::Holidays(holidays),
                }],
                Err(error) => {
                    error_messages.push(error.to_string());
                    Vec::new()
                }
            };

            result.push(Regional {
                regional: region,
                collection,
            });
        }

        Ok(Data::Regional(result))
    }

    fn shape(&self, entries: &mut Entries) {
        if let (Some(month), Entries::Holidays(holidays)) = (self.month, &mut *entries) {
            holidays.retain(|holiday| holiday.date.month() == month.number() as i8);
        }

        if self.group_by_month {
            entries.group_by_month();
        }
    }
}

/// Result of [`CountryHoliday::get`]. Serializes to the same JSON as the PHP package.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Response {
    /// `true` when every region was fetched.
    pub status: bool,
    pub data: Data,
    pub error_messages: Vec<String>,
    pub developer: Developer,
}

/// Holidays per region, or the national list for a country without regions.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(untagged)]
pub enum Data {
    Regional(Vec<Regional>),
    National(Entries),
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Regional {
    /// The region as requested.
    pub regional: String,
    /// Empty when the region could not be fetched.
    pub collection: Vec<YearCollection>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct YearCollection {
    pub year: i32,
    pub data: Entries,
}

/// A flat list of holidays, or the same list grouped by month.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(untagged)]
pub enum Entries {
    Holidays(Vec<Holiday>),
    ByMonth(Vec<MonthGroup>),
}

impl Entries {
    fn group_by_month(&mut self) {
        let Entries::Holidays(holidays) = self else {
            return;
        };
        let mut groups: Vec<MonthGroup> = Vec::new();

        for holiday in std::mem::take(holidays) {
            match groups.iter_mut().find(|group| group.month == holiday.month) {
                Some(group) => group.data.push(holiday),
                None => groups.push(MonthGroup {
                    month: holiday.month.clone(),
                    data: vec![holiday],
                }),
            }
        }

        *self = Entries::ByMonth(groups);
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct MonthGroup {
    /// Full month name, e.g. `"January"`.
    pub month: String,
    pub data: Vec<Holiday>,
}

/// One holiday row.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Holiday {
    /// Weekday as listed, e.g. `"Thursday"`.
    pub day: String,
    /// Serialized as `YYYY-MM-DD`.
    pub date: Date,
    /// e.g. `"01 January 2026"`.
    pub date_formatted: String,
    /// e.g. `"January"`.
    pub month: String,
    pub name: String,
    pub description: String,
    pub comments: String,
    /// Serialized as `is_holiday`, `type` and `type_id`.
    #[serde(flatten)]
    pub kind: HolidayKind,
}

/// Holiday classification from the row's CSS class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HolidayKind {
    Government,
    NotPublic,
    National,
    Regional,
    Unknown,
}

impl HolidayKind {
    fn from_class(class: &str) -> Self {
        match class {
            "govt_holiday" | "govt-past" | "govt" => Self::Government,
            "nap-past" | "nap" => Self::NotPublic,
            "country-past" | "country" => Self::National,
            "region-past" | "region" => Self::Regional,
            _ => Self::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Government => "Government/Public Sector Holiday",
            Self::NotPublic => "Not a Public Holiday",
            Self::National => "National Holiday",
            Self::Regional => "Regional Holiday",
            Self::Unknown => "Unknown",
        }
    }

    pub fn id(self) -> u8 {
        match self {
            Self::Government => 1,
            Self::NotPublic => 2,
            Self::National => 3,
            Self::Regional => 4,
            Self::Unknown => 5,
        }
    }

    /// `false` only for [`HolidayKind::NotPublic`].
    pub fn is_holiday(self) -> bool {
        self != Self::NotPublic
    }
}

impl Serialize for HolidayKind {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("HolidayKind", 3)?;
        state.serialize_field("is_holiday", &self.is_holiday())?;
        state.serialize_field("type", self.label())?;
        state.serialize_field("type_id", &self.id())?;
        state.end()
    }
}

/// Package author, included in every response like the PHP package.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Developer {
    pub name: &'static str,
    pub email: &'static str,
    pub github: &'static str,
}

impl Default for Developer {
    fn default() -> Self {
        Self {
            name: "Hafiq",
            email: "hafiqiqmal93@gmail.com",
            github: "https://github.com/afiqiqmal",
        }
    }
}
