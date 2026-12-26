//! Read the weather widgets and the town catalog on gismeteo.ru.
use super::{attr, Hour, Sky, Town, Weather};
use crate::date::{Date, DAY};

const SITE: &str = "https://www.gismeteo.ru";

pub fn search_url(name: &str) -> String {
    format!("{SITE}/search/{}/", crate::search::encode(name))
}

pub fn url(town: &Town) -> Option<String> {
    let slug = &town.gismeteo;
    let (name, id) = slug.rsplit_once('-')?;
    if name.is_empty() || id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return None;
    }
    Some(format!("{SITE}/weather-{slug}/"))
}

pub fn towns(html: &str) -> Vec<Town> {
    html.split("class=\"catalog-group-items\"").skip(1).filter_map(|item| {
        let (_, rest) = item.split_once("<a ")?;
        let (tag, body) = rest.split_once('>')?;
        let slug = attr(tag, "href")?.strip_prefix("/weather-")?.strip_suffix('/')?;
        let name = body.split_once("</a>")?.0.rsplit('>').next()?.trim();
        let links = body.split_once("class=\"breadcrumbs-links\"").map_or("", |(_, links)| links.split("</div>").next().unwrap_or_default());
        let region = links.split("class=\"breadcrumbs-link\"").skip(1)
            .filter_map(|a| Some(a.split_once('>')?.1.split_once('<')?.0.trim()))
            .collect::<Vec<_>>().join(", ");
        let town = Town { name: name.into(), region, gismeteo: slug.into() };
        url(&town).filter(|_| !name.is_empty()).map(|_| town)
    }).collect()
}

/// A saved city may have namesakes in different regions.
pub fn resolve(saved: &Town, results: &[Town]) -> Option<Town> {
    let matches = |t: &&Town| t.name.to_lowercase() == saved.name.to_lowercase();
    let mut regional = results.iter().filter(matches).filter(|t| t.region.ends_with(&saved.region));
    let town = regional.next()?;
    regional.next().is_none().then(|| town.clone())
}

fn sky(description: &str) -> Sky {
    let text = description.to_lowercase();
    if text.contains("гроз") || text.contains("град") {
        Sky::Storm
    } else if text.contains("снег") || text.contains("метел") || text.contains("позем") {
        Sky::Snow
    } else if text.contains("дожд") || text.contains("ливн") || text.contains("морос") {
        Sky::Rain
    } else if text.contains("туман") || text.contains("дымка") {
        Sky::Fog
    } else if text.contains("малооблач") || text.contains("прояснен") || text.contains("переменная") {
        Sky::Partly
    } else if text.contains("ясно") || text.contains("безоблач") {
        Sky::Clear
    } else {
        Sky::Cloudy
    }
}

fn widget<'a>(html: &'a str, name: &str) -> Option<&'a str> {
    let body = html.split_once(&format!("data-widget=\"{name}\""))?.1;
    Some(body.split_once("</section>")?.0)
}

fn row<'a>(body: &'a str, name: &str) -> Option<&'a str> {
    let row = body.split_once(&format!("data-row=\"{name}\""))?.1;
    row.split("class=\"widget-row ").next()
}

fn value(tag: &str) -> Option<f32> {
    attr(tag, "value")?.parse::<f32>().ok().filter(|v| v.is_finite())
}

fn temperatures(body: &str) -> Option<Vec<f32>> {
    row(body, "temperature-air")?.split("<temperature-value ").skip(1)
        .filter_map(|s| s.split_once('>').map(|v| v.0))
        .filter(|tag| tag.contains("from-unit=\"c\"")).map(value).collect()
}

fn conditions(body: &str) -> Option<Vec<(Sky, bool)>> {
    row(body, "icon-tooltip")?.split("data-tooltip=\"").skip(1).map(|item| {
        let (text, rest) = item.split_once('"')?;
        let icon = rest.split_once("href=\"#")?.1;
        Some((sky(text), !icon.starts_with("n_")))
    }).collect()
}

fn hours(html: &str, now: i64, offset: i64) -> Option<Vec<Hour>> {
    let body = widget(html, "weather-parameters")?;
    let times: Vec<i64> = body.split("class=\"row-item-time\"").skip(1)
        .map(|s| attr(s.split_once('>')?.0, "timestamp")?.parse().ok()).collect::<Option<_>>()?;
    let temps = temperatures(body)?;
    let skies = conditions(body)?;
    if times.len() != temps.len() || times.len() != skies.len() {
        return None;
    }
    let amounts: Vec<_> = row(body, "precipitation-bars").unwrap_or_default().split("class=\"row-item\"").skip(1).map(|item| {
        let tag = item.split_once("<precipitation-value ")?.1.split_once('>')?.0;
        value(tag).filter(|v| *v > 0.0)
    }).collect();
    Some(times.into_iter().enumerate().filter(|(_, t)| *t >= now && *t <= now + DAY).map(|(i, t)| {
        let (sky, day) = skies[i];
        let precipitation_mm = (amounts.len() == temps.len()).then(|| amounts[i]).flatten();
        Hour { hour: ((t + offset).rem_euclid(DAY) / 3600) as u8, temp: temps[i], sky, day, precipitation_mm }
    }).collect())
}

fn days(html: &str, today: Date) -> Option<Vec<(Date, f32, f32, Sky)>> {
    let body = widget(html, "weather-parameters")?;
    let first = body.split_once("class=\"date\"")?.1.split_once('>')?.1.split_whitespace().next()?.parse::<u8>().ok()?;
    let temps = temperatures(body)?;
    let skies = conditions(body)?;
    if first != today.d || temps.len() != 2 * skies.len() {
        return None;
    }
    Some(temps.chunks_exact(2).zip(skies).enumerate().map(|(i, (pair, (sky, _)))| {
        (today.add(i as i64), pair[0].min(pair[1]), pair[0].max(pair[1]), sky)
    }).collect())
}

pub fn weather(current: &str, today: &str, tomorrow: &str, weekly: &str, now: i64) -> Option<Weather> {
    let state: serde_json::Value = serde_json::from_str(current.split_once("window.M.state = ")?.1.lines().next()?.trim()).ok()?;
    let offset = state["city"]["timeZone"].as_i64()?.clamp(-720, 840) * 60;
    let body = widget(current, "weather-now")?;
    let mut temperatures = body.split("<temperature-value ").skip(1);
    let temp = value(temperatures.next()?.split_once('>')?.0)?;
    let feels = value(temperatures.next()?.split_once('>')?.0)?;
    let wind = value(body.split_once("<speed-value ")?.1.split_once('>')?.0)?;
    let humidity = body.split_once("Влажность")?.1.split_once("class=\"item-value\"")?.1.split_once('>')?.1.split_once('<')?.0.trim().parse::<f32>().ok()?;
    let description = body.split_once("class=\"now-desc\"")?.1.split_once('>')?.1.split_once('<')?.0.trim().to_owned();
    let mut forecast = hours(today, now, offset).unwrap_or_default();
    forecast.extend(hours(tomorrow, now, offset).unwrap_or_default());
    Some(Weather {
        temp, feels, wind, humidity,
        sky: sky(&description),
        description,
        day: body.contains("/d_"),
        hours: forecast,
        days: days(weekly, Date::of(now + offset)).unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_an_old_setting_by_region() {
        let html = r#"<div class="catalog-group-items"><a href="/weather-springfield-1/"><div></div>Springfield</a>
        <div class="breadcrumbs-links"><a class="breadcrumbs-link">Illinois</a><a class="breadcrumbs-link">USA</a></div></div>
        <div class="catalog-group-items"><a href="/weather-springfield-2/">Springfield</a>
        <div class="breadcrumbs-links"><a class="breadcrumbs-link">Massachusetts</a><a class="breadcrumbs-link">USA</a></div></div>"#;
        let saved = crate::config::Config::parse("[weather.town]\nname='Springfield'\nregion='Illinois, USA'\nlat=39.8\nlon=-89.6").weather.town.unwrap();
        let results = towns(html);
        assert_eq!(results.len(), 2);
        assert_eq!(resolve(&saved, &results).unwrap().gismeteo, "springfield-1");
        assert!(resolve(&Town { region: "USA".into(), ..saved }, &results).is_none());
    }

    #[test]
    fn forecasts_use_the_towns_time_and_keep_the_columns_aligned() {
        let current = r#"window.M.state = {"city":{"timeZone":240}}
        <div data-widget="weather-now" style="url('/d_c3.webp')"><temperature-value value="-3"><temperature-value value="-8">
        <div class="now-desc">Пасмурно</div><speed-value value="4"><div>Влажность</div><div class="item-value">77</div></section>"#;
        let today = r##"<div data-widget="weather-parameters"><time-value class="row-item-time" timestamp="0"><time-value class="row-item-time" timestamp="10800">
        <div data-row="icon-tooltip"><div data-tooltip="ясно"><use href="#n_c0"></use><div data-tooltip="снег"><use href="#d_c3"></use>
        <div class="widget-row chart" data-row="temperature-air"><temperature-value value="-1" from-unit="c"><temperature-value value="-6" from-unit="c">
        <div
        class="widget-row chart" data-row="temperature-heat-index"><temperature-value value="-7" from-unit="c">
        <div class="widget-row bars" data-row="precipitation-bars"><div class="row-item">0</div><div class="row-item"><precipitation-value value="0.3"></div></section>"##;
        let weekly = r##"<div data-widget="weather-parameters"><div class="date">1 янв</div>
        <div data-row="icon-tooltip"><div data-tooltip="снег"><use href="#d_c3"></use>
        <div data-row="temperature-air"><temperature-value value="-1" from-unit="c"><temperature-value value="-6" from-unit="c"></section>"##;
        let w = weather(current, today, "", weekly, 3600).unwrap();
        assert_eq!((w.temp, w.feels, w.wind, w.humidity), (-3.0, -8.0, 4.0, 77.0));
        assert_eq!(w.hours, [Hour { hour: 7, temp: -6.0, sky: Sky::Snow, day: true, precipitation_mm: Some(0.3) }]);
        assert_eq!(w.days, [(Date::new(1970, 1, 1), -6.0, -1.0, Sky::Snow)]);
        assert!(weather(current, "", "", "", 3600).unwrap().days.is_empty());
        assert!(weather("", today, "", weekly, 3600).is_none());
    }
}
