//! HTML parsing for officeholidays.com pages.

use chrono::NaiveDate;
use scraper::{ElementRef, Html, Selector};

use crate::{Holiday, HolidayKind};

/// Text with runs of ASCII whitespace collapsed and trimmed, like Symfony's `Crawler::text()`.
fn normalized_text(element: ElementRef<'_>) -> String {
    element
        .text()
        .collect::<String>()
        .split_ascii_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// PHP's default `trim()` characters.
fn php_trim(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

fn month_from_name(name: &str) -> Option<u32> {
    const MONTHS: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    let name = name.to_ascii_lowercase();

    MONTHS
        .iter()
        .position(|month| {
            *month == name
                || (name.len() == 3 && month.starts_with(&name))
                || (name == "sept" && *month == "september")
        })
        .map(|index| index as u32 + 1)
}

/// Parse "<month> <day> <year>", e.g. "Jan 01 2026" or "January 1 2026".
fn parse_month_day_year(text: &str) -> Option<NaiveDate> {
    let mut parts = text.split_whitespace();
    let month = month_from_name(parts.next()?)?;
    let day = parts.next()?.parse().ok()?;
    let year = parts.next()?.parse().ok()?;

    if parts.next().is_some() {
        return None;
    }

    NaiveDate::from_ymd_opt(year, month, day)
}

fn child_elements(element: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    element.children().filter_map(ElementRef::wrap).collect()
}

/// Holidays listed in the `.country-table` of a country or region page.
pub(crate) fn holidays(html: &str, year: i32) -> Vec<Holiday> {
    let document = Html::parse_document(html);
    let rows = Selector::parse(".country-table tr").expect("valid selector");

    document
        .select(&rows)
        .filter_map(|row| holiday(row, year))
        .collect()
}

fn holiday(row: ElementRef<'_>, year: i32) -> Option<Holiday> {
    let cells = child_elements(row);

    if cells.first()?.value().name() != "td" || cells.len() < 4 {
        return None;
    }

    // The date cell reads e.g. "Jan 01"; its <time> child holds "2026-01-01" as a fallback.
    let raw = cells[1].text().collect::<String>();
    let first_line = php_trim(&raw).split('\n').next().unwrap_or_default();
    let date = parse_month_day_year(&format!("{first_line} {year}")).or_else(|| {
        let child = child_elements(cells[1]).into_iter().next()?;
        NaiveDate::parse_from_str(&normalized_text(child), "%Y-%m-%d").ok()
    })?;

    let class = row.value().attr("class").map(php_trim).unwrap_or_default();

    Some(Holiday {
        day: normalized_text(cells[0]),
        date,
        date_formatted: date.format("%d %B %Y").to_string(),
        month: date.format("%B").to_string(),
        name: normalized_text(cells[2]),
        description: normalized_text(cells[3]),
        comments: cells
            .get(4)
            .map(|cell| normalized_text(*cell))
            .unwrap_or_default(),
        kind: HolidayKind::from_class(class),
    })
}

/// Regions of a country page as (name, URL slug), in page order.
pub(crate) fn regions(html: &str) -> Vec<(String, String)> {
    let document = Html::parse_document(html);
    let options = Selector::parse("select.region_select option").expect("valid selector");
    let mut regions: Vec<(String, String)> = Vec::new();

    for option in document.select(&options) {
        let Some(value) = option
            .value()
            .attr("value")
            .filter(|value| !value.is_empty() && *value != "all")
        else {
            continue;
        };

        // Direct text only, like Symfony's `Crawler::innerText()`.
        let name = option
            .children()
            .filter_map(|node| node.value().as_text().map(|text| text.to_string()))
            .collect::<String>()
            .split_ascii_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let slug = value.trim_start_matches('/').to_string();

        match regions.iter_mut().find(|(existing, _)| *existing == name) {
            Some(entry) => entry.1 = slug,
            None => regions.push((name, slug)),
        }
    }

    regions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_short_and_long_month_names() {
        assert_eq!(
            parse_month_day_year("Jan 01 2026"),
            NaiveDate::from_ymd_opt(2026, 1, 1)
        );
        assert_eq!(
            parse_month_day_year("September 7 2026"),
            NaiveDate::from_ymd_opt(2026, 9, 7)
        );
        assert_eq!(
            parse_month_day_year("Sept 7 2026"),
            NaiveDate::from_ymd_opt(2026, 9, 7)
        );
        assert_eq!(parse_month_day_year("Foo 7 2026"), None);
        assert_eq!(parse_month_day_year(" 2026"), None);
    }
}
