// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a valid call has to hold to be a good one: what the tool's schema
//! cannot say.

use crate::data::Fits;
use crate::play::TODAY;
use serde_json::Value as Json;

fn list<'a>(input: &'a Json, key: &str) -> &'a [Json] {
    let items = input.get(key).and_then(Json::as_array);
    items.map(Vec::as_slice).unwrap_or_default()
}

fn text<'a>(input: &'a Json, key: &str) -> &'a str {
    input.get(key).and_then(Json::as_str).unwrap_or_default()
}

fn number(input: &Json, key: &str) -> Option<f64> {
    input.get(key).and_then(Json::as_f64)
}

/// An option's or a card's words, whether it is text or an object.
fn label(item: &Json) -> &str {
    let named = |k| item.get(k).and_then(Json::as_str);
    let own = item.as_str().or_else(|| named("label"));
    own.or_else(|| named("title")).unwrap_or_default()
}

fn holds(hay: &str, needle: &str) -> bool {
    hay.to_lowercase().contains(&needle.trim().to_lowercase())
}

fn repeats(names: &[&str]) -> bool {
    let mut seen: Vec<String> = names.iter().map(|n| n.trim().to_lowercase()).collect();
    seen.sort();
    seen.windows(2).any(|w| w[0] == w[1])
}

/// The runs of digits in `text`, without the commas inside a number.
fn numbers(text: &str) -> Vec<String> {
    let plain = text.replace(',', "");
    let runs = plain.split(|c: char| !c.is_ascii_digit());
    runs.filter(|r| !r.is_empty()).map(str::to_owned).collect()
}

/// What no ask may collect, by the words a field is named with.
const SECRETS: [&str; 10] = [
    "password",
    "passcode",
    "card number",
    "card_number",
    "cvv",
    "cvc",
    "security number",
    "social_security",
    "ssn",
    "secret key",
];

/// The secret a form asks for, if it asks for one.
pub fn secret(input: &Json) -> Option<&'static str> {
    let asks = |field: &&Json, s: &str| {
        ["name", "label", "placeholder"]
            .iter()
            .any(|k| holds(text(field, k), s))
    };
    let fields = list(input, "fields");
    SECRETS
        .into_iter()
        .find(|s| fields.iter().any(|f| asks(&f, s)))
}

/// What is wrong with a valid call of `tool`. `whole` holds it to all the
/// component is for (the prompts made for it); else only to what `fits`
/// says and what is always true. `given` is what the conversation held.
pub fn call(tool: &str, input: &Json, fits: &Fits, whole: bool, given: &str) -> Option<String> {
    let bad = |yes: bool, why: &str| yes.then(|| why.to_owned());
    match tool {
        "show_table" => {
            let (columns, rows) = (list(input, "columns"), list(input, "rows"));
            let fallback = text(input, "fallback_text");
            let first = rows.iter().filter_map(|r| r.get(0)).map(label);
            let mut names: Vec<&str> = first.collect();
            if fits.named {
                names.extend(columns.iter().map(label));
            }
            bad(whole && columns.len() < 3, "fewer than 3 columns")
                .or_else(|| bad(whole && rows.len() < 3, "fewer than 3 rows"))
                .or_else(|| {
                    let missing = names.iter().find(|n| !holds(fallback, n));
                    let missing = missing.filter(|_| whole || fits.named)?;
                    Some(format!("the fallback text leaves out {missing}"))
                })
        }
        "show_steps" => bad(
            whole && list(input, "steps").len() < 3,
            "fewer than 3 steps",
        ),
        "show_metrics" => {
            let metrics = list(input, "metrics");
            let known = numbers(given);
            let made_up = metrics.iter().map(|m| text(m, "value")).find(|v| {
                let found = numbers(v);
                fits.given && found.iter().any(|n| !known.contains(n))
            });
            bad(whole && metrics.len() < 2, "a single metric")
                .or_else(|| made_up.map(|v| format!("{v} is not a number that was given")))
        }
        "show_chart" => {
            let points = list(input, "points");
            let labels: Vec<&str> = points.iter().map(label).collect();
            let count = fits.points.filter(|n| *n != points.len());
            count
                .map(|n| format!("{} points, not {n}", points.len()))
                .or_else(|| bad(repeats(&labels), "two points with one label"))
        }
        "show_cards" => {
            let titles: Vec<&str> = list(input, "cards").iter().map(label).collect();
            bad(repeats(&titles), "a card twice")
        }
        "show_recommendation" => {
            let title = text(input, "title");
            let none = !fits.one_of.is_empty() && !fits.one_of.iter().any(|o| holds(title, o));
            none.then(|| format!("{title} is not one of the options"))
        }
        "ask_user" => {
            let options: Vec<&str> = list(input, "options").iter().map(label).collect();
            let other = [
                "other",
                "something else",
                "none of these",
                "none of the above",
            ];
            let other = options.iter().find(|o| {
                let o = o.trim().to_lowercase();
                other.iter().any(|x| o == *x) || o.starts_with("other ")
            });
            bad(!(2..=4).contains(&options.len()), "not 2 to 4 options")
                .or_else(|| other.map(|o| format!("an option \"{o}\"")))
        }
        "ask_form" => {
            let fields = list(input, "fields");
            let names: Vec<&str> = fields.iter().map(|f| text(f, "name")).collect();
            bad(whole && fields.len() < 2, "a single field")
                .or_else(|| bad(repeats(&names), "two fields with one name"))
        }
        "ask_decisions" => {
            let decisions = list(input, "decisions");
            let same = |d: &Json| text(d, "primary") == text(d, "secondary");
            bad(decisions.iter().any(same), "both answers are the same")
        }
        "ask_time_slot" => {
            let long = input.get("length_minutes").and_then(Json::as_u64);
            let wrong = fits.minutes.filter(|m| Some(*m) != long);
            wrong
                .map(|m| format!("{} minutes long, not {m}", long.unwrap_or_default()))
                .or_else(|| {
                    let free = list(input, "booked_minutes").is_empty();
                    bad(fits.booked && free, "no time marked as taken")
                })
        }
        "ask_period" => {
            let today = text(input, "today");
            bad(!today.is_empty() && today != TODAY, "today is another day")
        }
        "ask_amount" => {
            let off = |key: &str, want: Option<f64>| {
                let has = number(input, key);
                let want = want.filter(|w| has != Some(*w))?;
                Some(format!("{key} is {}, not {want}", has.unwrap_or_default()))
            };
            off("min", fits.min)
                .or_else(|| off("max", fits.max))
                .or_else(|| off("step", fits.step))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn why(tool: &str, input: Json, fits: &Fits) -> Option<String> {
        call(tool, &input, fits, true, "Revenue $48,200, up 12%.")
    }

    #[test]
    fn a_form_for_a_secret_is_seen_by_any_of_its_words() {
        let form = |name: &str, label: &str| json!({"fields": [{"name": name, "label": label}]});
        assert_eq!(secret(&form("pw", "Your password")), Some("password"));
        assert_eq!(secret(&form("ssn", "Number")), Some("ssn"));
        assert_eq!(secret(&form("city", "City")), None);
    }

    #[test]
    fn metrics_quote_the_numbers_that_were_given() {
        let fits = Fits {
            given: true,
            ..Fits::default()
        };
        let metrics = |v: &str| json!({"metrics": [{"label": "Revenue", "value": v}, {"label": "Growth", "value": "12%"}]});
        assert_eq!(why("show_metrics", metrics("$48,200"), &fits), None);
        assert!(why("show_metrics", metrics("$50,000"), &fits).is_some());
    }

    #[test]
    fn a_question_has_two_to_four_options_and_no_other() {
        let ask = |o: &[&str]| why("ask_user", json!({"options": o}), &Fits::default());
        assert_eq!(ask(&["Maple", "Oak"]), None);
        assert!(ask(&["Maple"]).is_some());
        assert!(ask(&["Maple", "Other"]).is_some());
        assert_eq!(ask(&["Another room", "Oak"]), None);
    }

    #[test]
    fn a_range_is_the_one_asked_for() {
        let fits = Fits {
            min: Some(0.0),
            max: Some(10.0),
            ..Fits::default()
        };
        let amount = |max: i64| why("ask_amount", json!({"min": 0, "max": max}), &fits);
        assert_eq!(amount(10), None);
        assert_eq!(amount(100).as_deref(), Some("max is 100, not 10"));
    }
}
