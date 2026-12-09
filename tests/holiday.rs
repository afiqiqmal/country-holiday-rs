mod support;

use country_holiday::{CountryHoliday, Data, Entries, Error, HolidayKind, Month, Response};
use support::Fixtures;

const YEAR: i32 = 2026;

fn holiday(country: &str) -> CountryHoliday<Fixtures> {
    CountryHoliday::with_fetcher(country, Fixtures).year(YEAR)
}

fn regional(response: &Response) -> &[country_holiday::Regional] {
    match &response.data {
        Data::Regional(regions) => regions,
        Data::National(_) => panic!("expected regional data"),
    }
}

fn holidays(entries: &Entries) -> &[country_holiday::Holiday] {
    match entries {
        Entries::Holidays(holidays) => holidays,
        Entries::ByMonth(_) => panic!("expected a flat holiday list"),
    }
}

#[tokio::test]
async fn all_regions_of_each_country() {
    for country in ["malaysia", "albania", "nigeria", "jordan", "indonesia"] {
        let response = holiday(country).get().await.unwrap();
        assert!(response.status, "{country}: {:?}", response.error_messages);

        let response = holiday(country).from_all_states().get().await.unwrap();
        assert!(response.status, "{country}: {:?}", response.error_messages);
    }
}

#[tokio::test]
async fn specific_region() {
    let response = holiday("malaysia")
        .from_state("Selangor")
        .get()
        .await
        .unwrap();

    assert!(response.status);
    assert_eq!(regional(&response)[0].regional, "Selangor");
}

#[tokio::test]
async fn multiple_regions_keep_requested_names() {
    let response = holiday("malaysia")
        .from_states(["Selangor", "Malacca"])
        .get()
        .await
        .unwrap();

    assert!(response.status);
    assert_eq!(regional(&response)[0].regional, "Selangor");
    assert_eq!(regional(&response)[1].regional, "Malacca");
}

#[tokio::test]
async fn unknown_region_is_reported() {
    let response = holiday("malaysia")
        .from_states(["Selangor", "Malaccaa"])
        .get()
        .await
        .unwrap();

    assert!(!response.status);
    assert_eq!(regional(&response)[0].regional, "Selangor");
    assert_eq!(regional(&response)[1].regional, "Malaccaa");
    assert!(regional(&response)[1].collection.is_empty());
    assert_eq!(
        response.error_messages,
        ["Region 'Malaccaa' is not supported for this country."]
    );
}

#[tokio::test]
async fn sabah_is_supported() {
    let response = holiday("malaysia").from_state("Sabah").get().await.unwrap();

    assert!(response.status);
    assert!(!holidays(&regional(&response)[0].collection[0].data).is_empty());
}

#[tokio::test]
async fn holiday_types_are_classified() {
    let response = holiday("malaysia")
        .from_states(Vec::<String>::new())
        .get()
        .await
        .unwrap();
    let Data::National(entries) = &response.data else {
        panic!("expected national data")
    };
    let holidays = holidays(entries);

    assert!(!holidays.is_empty());
    assert!(
        holidays
            .iter()
            .all(|holiday| holiday.kind != HolidayKind::Unknown)
    );
    assert!(holidays.iter().any(|holiday| holiday.kind.id() == 1));
}

#[tokio::test]
async fn region_uses_site_slug() {
    let response = holiday("usa")
        .from_states(["Georgia", "District of Columbia"])
        .get()
        .await
        .unwrap();

    assert!(response.status, "{:?}", response.error_messages);
    assert!(!holidays(&regional(&response)[0].collection[0].data).is_empty());
    assert!(!holidays(&regional(&response)[1].collection[0].data).is_empty());
}

#[tokio::test]
async fn unknown_country_returns_error() {
    let response = holiday("united-states").get().await.unwrap();

    assert!(!response.status);
    assert!(!response.error_messages.is_empty());
}

#[tokio::test]
async fn country_name_cannot_change_the_request_path() {
    let error = holiday("../malaysia").get().await.unwrap_err();

    assert!(matches!(error, Error::CountryNotSupported(_)));
}

#[tokio::test]
async fn filter_and_group_by_month() {
    let response = holiday("malaysia")
        .from_state("Selangor")
        .filter_by_month(Month::August)
        .group_by_month()
        .get()
        .await
        .unwrap();
    let Entries::ByMonth(groups) = &regional(&response)[0].collection[0].data else {
        panic!("expected groups")
    };

    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].month, "August");
    assert!(
        groups[0]
            .data
            .iter()
            .any(|holiday| holiday.name == "National Day")
    );
}

#[tokio::test]
async fn serializes_like_the_php_package() {
    let response = holiday("malaysia")
        .from_state("Selangor")
        .get()
        .await
        .unwrap();
    let json = serde_json::to_value(&response).unwrap();
    let first = &json["data"][0]["collection"][0]["data"][0];

    assert_eq!(json["status"], true);
    assert_eq!(json["data"][0]["collection"][0]["year"], YEAR);
    assert_eq!(first["date"], "2026-01-01");
    assert_eq!(first["date_formatted"], "01 January 2026");
    assert_eq!(first["month"], "January");
    assert_eq!(first["day"], "Thursday");
    assert_eq!(first["is_holiday"], true);
    assert!(first["type"].is_string());
    assert!(first["type_id"].is_u64());
}
