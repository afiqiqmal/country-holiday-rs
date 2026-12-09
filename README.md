# country-holiday

Public holiday dates for any country listed on [officeholidays.com](https://www.officeholidays.com/countries).

This is a Rust port of the PHP package [afiqiqmal/country-holiday](https://github.com/afiqiqmal/country-holiday). Both are maintained. Serialized responses give the same JSON as the PHP package.

## Install

```sh
cargo add country-holiday
# optional: a blocking API for non-async code
cargo add country-holiday --features blocking
```

## Usage

```rust
use country_holiday::{CountryHoliday, Month};

// Every region of a country, for the current year
let response = CountryHoliday::new("malaysia").get().await?;

// One or more regions (aliases such as "Malacca" work for Malaysia) for a given year
let response = CountryHoliday::new("malaysia").from_state("Selangor").year(2026).get().await?;
let response = CountryHoliday::new("usa").from_states(["Georgia", "District of Columbia"]).get().await?;

// Group or filter by month
let response = CountryHoliday::new("malaysia").group_by_month().get().await?;
let response = CountryHoliday::new("malaysia").filter_by_month(Month::January).get().await?;

// Without an async runtime (feature "blocking")
let response = CountryHoliday::new("malaysia").get_blocking()?;

println!("{}", serde_json::to_string_pretty(&response)?);
```

The country is an officeholidays.com slug (`malaysia`, `usa`, `indonesia`, ...). A country without regions returns its national list.

`get()` returns `Err` only when the country is not a valid slug. A region that cannot be fetched is listed in `error_messages` with an empty `collection`, and `status` is `false`.

To use your own HTTP client, cache or test fixtures, implement `Fetch` and pass it to `CountryHoliday::with_fetcher`.

## Differences from the PHP package

- Month filtering and grouping are also applied when some regions failed, and to the national list.
- The country name is case-insensitive.

## Sample

```json
{
  "status": true,
  "data": [
    {
      "regional": "Selangor",
      "collection": [
        {
          "year": 2026,
          "data": [
            {
              "day": "Thursday",
              "date": "2026-01-01",
              "date_formatted": "01 January 2026",
              "month": "January",
              "name": "New Year's Day",
              "description": "Regional Holiday",
              "comments": "Most states",
              "is_holiday": true,
              "type": "Regional Holiday",
              "type_id": 4
            }
          ]
        }
      ]
    }
  ],
  "error_messages": [],
  "developer": {
    "name": "Hafiq",
    "email": "hafiqiqmal93@gmail.com",
    "github": "https://github.com/afiqiqmal"
  }
}
```

## Tests

Tests run against recorded pages in `tests/fixtures`, shared with the PHP package. To record new pages, use the PHP package's `RECORD_FIXTURES=1` and copy the files here.

```sh
cargo test --all-features
```

## Source

Scraped from https://www.officeholidays.com/countries

## License

MIT
