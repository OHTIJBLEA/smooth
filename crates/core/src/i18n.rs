//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use crate::config::Lang;
use std::sync::{OnceLock, RwLock};

static LANGUAGE: RwLock<Lang> = RwLock::new(Lang::En);

pub fn set_language(lang: Lang) {
    *LANGUAGE.write().unwrap() = lang;
}
pub fn language() -> Lang {
    *LANGUAGE.read().unwrap()
}
pub fn russian() -> bool {
    language() == Lang::Ru
}
fn polish() -> bool {
    language() == Lang::Pl
}

type Table = HashMap<&'static str, &'static str>;
fn load(source: &'static str) -> Table {
    source.lines().filter_map(|line| line.split_once(" = ")).collect()
}
fn table() -> &'static Table {
    static PL: OnceLock<Table> = OnceLock::new();
    PL.get_or_init(|| load(include_str!("pl.txt")))
}
pub fn tr(en: &'static str) -> &'static str {
    static RU: OnceLock<Table> = OnceLock::new();
    let translations = match language() {
        Lang::Ru => RU.get_or_init(|| load(include_str!("ru.txt"))),
        Lang::Pl => table(),
        _ => return en,
    };
    translations.get(en).copied().unwrap_or(en)
}
pub fn russian_complete() -> bool {
    let ru = load(include_str!("ru.txt"));
    table().keys().all(|key| ru.get(key).is_some_and(|value| !value.is_empty()))
}
pub fn known(en: &str) -> bool {
    table().contains_key(en) && include_str!("ru.txt").lines().any(|l| l.split_once(" = ").is_some_and(|(key, _)| key == en))
}

/// `n` of something, with Polish plural forms: `plural(5, "app", "apps", ["aplikacja", "aplikacje", "aplikacji"])`.
pub fn plural(n: u64, one: &str, many: &str, pl: [&str; 3]) -> String {
    let word = if russian() {
        let forms = match one {
            "window" => ["окно", "окна", "окон"],
            "agent waits for you" => ["агент ждёт ответа", "агента ждут ответа", "агентов ждут ответа"],
            "agent at work" => ["агент работает", "агента работают", "агентов работают"],
            "item" => ["элемент", "элемента", "элементов"],
            "character" => ["символ", "символа", "символов"],
            "day" => ["день", "дня", "дней"],
            "account with limits" => ["аккаунт с лимитами", "аккаунта с лимитами", "аккаунтов с лимитами"],
            "reset left to use" => ["сброс доступен", "сброса доступны", "сбросов доступно"],
            _ => [one, many, many],
        };
        match (n % 10, n % 100) {
            (1, t) if t != 11 => forms[0],
            (2..=4, t) if !(12..=14).contains(&t) => forms[1],
            _ => forms[2],
        }
    } else if polish() {
        match (n, n % 10, n % 100) {
            (1, ..) => pl[0],
            (_, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
            _ => pl[2],
        }
    } else if n == 1 {
        one
    } else {
        many
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];

const MONTHS_RU: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
const MONTHS_RU_NOM: [&str; 12] = ["Январь", "Февраль", "Март", "Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь", "Октябрь", "Ноябрь", "Декабрь"];
const DAYS_RU: [&str; 7] = ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"];
const SHORT_RU: [&str; 7] = ["пн", "вт", "ср", "чт", "пт", "сб", "вс"];

pub fn weekday(w: usize) -> &'static str {
    if russian() {
        DAYS_RU[w % 7]
    } else if polish() {
        DAYS_PL[w % 7]
    } else {
        DAYS[w % 7]
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    if russian() {
        SHORT_RU[w % 7]
    } else if polish() {
        SHORT_PL[w % 7]
    } else {
        &DAYS[w % 7][..3]
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    if russian() {
        MONTHS_RU_NOM[i]
    } else if polish() {
        MONTHS_PL_NOM[i]
    } else {
        MONTHS[i]
    }
}
/// Polish names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `czwartek, 24 grudnia`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    if russian() {
        format!("{}, {} {}", weekday(d.weekday()), d.d, MONTHS_RU[i])
    } else if polish() {
        format!("{}, {} {}", weekday(d.weekday()), d.d, MONTHS_PL[i])
    } else {
        format!("{}, {} {}", weekday(d.weekday()), MONTHS[i], d.d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let p = ["plik", "pliki", "plików"];
        let f = |n| plural(n, "file", "files", p);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        set_language(Lang::Pl);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "czwartek, 24 grudnia");
        set_language(Lang::Ru);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "четверг, 24 декабря");
        assert_eq!(plural(21, "window", "windows", p), "21 окно");
        assert_eq!(plural(12, "window", "windows", p), "12 окон");
        assert_eq!(plural(22, "window", "windows", p), "22 окна");
        set_language(Lang::En);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
    }
}
