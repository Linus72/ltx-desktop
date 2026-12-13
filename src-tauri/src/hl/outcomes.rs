use crate::tr;
use serde_json::Value;
use std::collections::HashMap;

type Fields<'a> = HashMap<&'a str, &'a str>;

fn fields(desc: &str) -> Fields<'_> {
    desc.split('|').filter_map(|p| p.split_once(':')).collect()
}

fn when(s: &str) -> String {
    let (d, t) = s.split_once('-').unwrap_or((s, ""));
    if d.len() != 8 || !digits(d) {
        return s.to_string();
    }
    let mut out = if crate::i18n::english() {
        format!("{}/{}", &d[4..6], &d[6..8])
    } else {
        format!("{}.{}.", &d[6..8], &d[4..6])
    };
    if t.len() == 4 && digits(t) && t != "0000" {
        out.push_str(&format!(" {}:{} UTC", &t[0..2], &t[2..4]));
    } else if t == "0000" {
        out.push_str(" 00:00 UTC");
    }
    out
}

fn asset(f: &Fields) -> String {
    if let Some(p) = f.get("perp") {
        return p.rsplit(':').next().unwrap_or(p).to_string();
    }
    f.get("shortName")
        .or_else(|| f.get("underlying"))
        .or_else(|| f.get("instrument"))
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn template(v: &Value) -> &str {
    let n = v.get("name").and_then(|n| n.as_str()).unwrap_or("");
    n.strip_prefix("template:").unwrap_or(n)
}

fn desc(v: &Value) -> &str {
    v.get("description").and_then(|d| d.as_str()).unwrap_or("")
}

fn question_title(q: &Value) -> String {
    let f = fields(desc(q));
    match template(q) {
        "sportsContestResult" => format!("{} – {}", f.get("participantA").unwrap_or(&"?"), f.get("participantB").unwrap_or(&"?")),
        "sportsTournamentWinner" => f.get("competition").map(|c| c.to_string()).unwrap_or_else(|| tr!("Turnier")),
        "policyRateDecision" => tr!("Zinsentscheid {}", f.get("decisionLabel").unwrap_or(&"")).trim().to_string(),
        "Recurring" => {
            let a = asset(&f);
            match f.get("expiry") {
                Some(e) => tr!("{} am {}", a, when(e)),
                None => a,
            }
        }
        _ => f.get("shortName").map(|s| s.to_string()).unwrap_or_else(|| template(q).to_string()),
    }
}

fn bucket(q: &Value, index: usize) -> Option<String> {
    let f = fields(desc(q));
    let t: Vec<&str> = f.get("priceThresholds")?.split(',').collect();
    Some(if index == 0 {
        tr!("unter {}", t[0])
    } else if index >= t.len() {
        tr!("über {}", t[t.len() - 1])
    } else {
        format!("{}–{}", t[index - 1], t[index])
    })
}

fn clean_side(s: &str) -> String {
    let s = s.trim_start_matches("template:");
    match s {
        "Yes" => tr!("Ja"),
        "No" => tr!("Nein"),
        _ => s.to_string(),
    }
}

pub fn label(o: &Value, q: Option<&Value>) -> (String, String) {
    let f = fields(desc(o));
    let side0 = o
        .get("sideSpecs")
        .and_then(|s| s.get(0))
        .and_then(|s| s.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or("Yes");
    let qt = q.map(question_title);
    let get = |k: &str| f.get(k).copied().unwrap_or("?");
    let (title, side) = match template(o) {
        "priceTouch" => (tr!("{} erreicht {} bis {}", asset(&f), get("target"), when(get("time"))), tr!("Ja")),
        "binaryPrice" | "binaryPriceExternal" => {
            (tr!("{} über {} am {}", asset(&f), get("threshold"), when(get("time"))), tr!("Ja"))
        }
        "scalarPrice" => (tr!("{} {}–{} am {}", asset(&f), get("low"), get("high"), when(get("time"))), "Long".into()),
        "Recurring" if f.get("class") == Some(&"priceBinary") => {
            (tr!("{} über {} am {}", asset(&f), get("targetPrice"), when(get("expiry"))), tr!("Ja"))
        }
        "Recurring Named Outcome" => {
            let idx = f.get("index").and_then(|i| i.parse().ok()).unwrap_or(0);
            let b = q.and_then(|q| bucket(q, idx)).unwrap_or_else(|| tr!("Bereich {}", idx + 1));
            (qt.clone().unwrap_or_else(|| tr!("Preisbereich")), b)
        }
        "sportsContestWinner" => {
            let (a, b) = (get("participantA"), get("participantB"));
            (format!("{a} – {b}"), tr!("Sieg {}", a))
        }
        "sportsContestParticipant2" => (qt.clone().unwrap_or_default(), tr!("Sieg {}", get("participant"))),
        "sportsContestDraw2" => (qt.clone().unwrap_or_default(), tr!("Unentschieden")),
        "sportsTournamentParticipant" => (qt.clone().unwrap_or_else(|| tr!("Turnier")), get("participant").to_string()),
        "policyRateDecrease" => (qt.clone().unwrap_or_else(|| tr!("Zinsentscheid")), tr!("Senkung")),
        "policyRateIncrease" => (qt.clone().unwrap_or_else(|| tr!("Zinsentscheid")), tr!("Erhöhung")),
        "policyRateNoChange" => (qt.clone().unwrap_or_else(|| tr!("Zinsentscheid")), tr!("Keine Änderung")),
        "template fallback" | "Recurring Fallback" => (qt.clone().unwrap_or_else(|| "Outcome".into()), tr!("Sonstiges")),
        other => {
            let t = f.get("shortName").map(|s| s.to_string()).unwrap_or_else(|| other.to_string());
            (t, clean_side(side0))
        }
    };
    let tidy = |s: String| if s.contains('{') || s.is_empty() || s.contains('?') { s.replace(['{', '}'], "") } else { s };
    let title = if title.trim().is_empty() || title.contains('?') {
        qt.unwrap_or_else(|| format!("Outcome {}", o.get("outcome").and_then(|v| v.as_u64()).unwrap_or(0)))
    } else {
        title
    };
    (tidy(title), tidy(side))
}

fn digits(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_digit())
}

fn parse_when(s: &str) -> Option<i64> {
    let (d, t) = s.split_once('-').unwrap_or((s, "0000"));
    if d.len() != 8 || !digits(d) || !t.get(..4).is_some_and(digits) {
        return None;
    }
    let date = jiff::civil::Date::new(d[0..4].parse().ok()?, d[4..6].parse().ok()?, d[6..8].parse().ok()?).ok()?;
    let time = jiff::civil::Time::new(t[0..2].parse().ok()?, t[2..4].parse().ok()?, 0, 0).ok()?;
    Some(jiff::civil::DateTime::from_parts(date, time).to_zoned_datetime(jiff::tz::TimeZone::UTC).ok()?.timestamp().as_millisecond())
}

pub fn expiry(o: &Value, q: Option<&Value>) -> Option<i64> {
    let keys = [
        "expiry",
        "time",
        "scheduledStart",
        "scheduledDecision",
        "dateTime",
        "resolutionDeadline",
        "decisionDeadline",
        "deadline",
        "listingDeadline",
    ];
    let from = |v: &Value| {
        let f = fields(desc(v));
        keys.iter().find_map(|k| f.get(k).and_then(|x| parse_when(x)))
    };
    from(o).or_else(|| q.and_then(from))
}

pub fn second_side(o: &Value, first: &str) -> String {
    if first == "Ja" || first == crate::i18n::text("Ja") {
        return tr!("Nein");
    }
    let raw = o.get("sideSpecs").and_then(|s| s.get(1)).and_then(|s| s.get("name")).and_then(|v| v.as_str()).unwrap_or("");
    let s = clean_side(raw);
    if s.is_empty() || s.contains('{') {
        tr!("Gegenseite")
    } else {
        s
    }
}

pub fn questions_by_outcome(meta: &Value) -> HashMap<u64, Value> {
    let mut m = HashMap::new();
    for q in meta.get("questions").and_then(|q| q.as_array()).into_iter().flatten() {
        let ids = q
            .get("namedOutcomes")
            .and_then(|n| n.as_array())
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_u64())
            .chain(q.get("fallbackOutcome").and_then(|v| v.as_u64()));
        for id in ids {
            m.insert(id, q.clone());
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn o(name: &str, desc: &str, sides: [&str; 2]) -> Value {
        json!({"outcome": 1, "name": name, "description": desc, "sideSpecs": [{"name": sides[0]}, {"name": sides[1]}]})
    }

    #[test]
    fn templates_become_readable() {
        let touch = o("template:priceTouch", "perp:BTC|seconds:1|target:68000|time:20261201-0000", ["template:Yes", "template:No"]);
        assert_eq!(label(&touch, None), ("BTC erreicht 68000 bis 01.12. 00:00 UTC".into(), "Ja".into()));

        let bin = o("template:binaryPrice", "perp:xyz:SPCX|seconds:300|threshold:150|time:20261130-2100", ["template:Yes", "template:No"]);
        assert_eq!(label(&bin, None).0, "SPCX über 150 am 30.11. 21:00 UTC");

        let match_ = o(
            "template:sportsContestWinner",
            "participantA:Cleveland Browns|participantB:Las Vegas Raiders|scheduledStart:20261130-0120",
            ["template:{shortNameA}", "template:{shortNameB}"],
        );
        assert_eq!(label(&match_, None), ("Cleveland Browns – Las Vegas Raiders".into(), "Sieg Cleveland Browns".into()));

        let q = json!({"name": "template:sportsContestResult", "description": "participantA:Inter Milan|participantB:Genoa"});
        let draw = o("template:sportsContestDraw2", "", ["Yes", "No"]);
        assert_eq!(label(&draw, Some(&q)), ("Inter Milan – Genoa".into(), "Unentschieden".into()));
        let fb = o("template fallback", "other", ["Yes", "No"]);
        assert_eq!(label(&fb, Some(&q)).1, "Sonstiges");

        let rq = json!({"name": "Recurring", "description": "class:priceBucket|underlying:BTC|expiry:20261130-0600|priceThresholds:58358,60740|period:1d"});
        let named = o("Recurring Named Outcome", "index:1", ["Yes", "No"]);
        assert_eq!(label(&named, Some(&rq)), ("BTC am 30.11. 06:00 UTC".into(), "58358–60740".into()));

        let pq = json!({"name": "template:policyRateDecision", "description": "decisionLabel:December 2026|institution:FOMC"});
        assert_eq!(label(&o("template:policyRateDecrease", "", ["Yes", "No"]), Some(&pq)), ("Zinsentscheid December 2026".into(), "Senkung".into()));
    }

    #[test]
    fn expiry_reads_all_date_fields() {
        let ms = |s: &str| parse_when(s).unwrap();
        let team = o("Buffalo Bills", "participant:Buffalo Bills", ["Yes", "No"]);
        let season = json!({"description": "competition:NFL|resolutionDeadline:20270221-1200|season:2027"});
        assert_eq!(expiry(&team, Some(&season)), Some(ms("20270221-1200")));
        let game = o("x", "scheduledStart:20261211-2000|resolutionDeadline:20261212-1200", ["Yes", "No"]);
        assert_eq!(expiry(&game, None), Some(ms("20261211-2000")));
        let fed = json!({"description": "institution:FOMC|scheduledDecision:20270127-1900|decisionDeadline:20270128-1900"});
        assert_eq!(expiry(&o("x", "", ["Yes", "No"]), Some(&fed)), Some(ms("20270127-1900")));
        assert_eq!(expiry(&o("x", "deadline:20270101", ["Yes", "No"]), None), Some(ms("20270101-0000")));
        assert_eq!(expiry(&o("x", "participant:A", ["Yes", "No"]), None), None);
        assert_eq!(expiry(&o("x", "expiry:2027März", ["Yes", "No"]), None), None);
        assert_eq!(expiry(&o("x", "expiry:20270101-1ä0", ["Yes", "No"]), None), None);
        assert_eq!(when("2027März"), "2027März");
        assert_eq!(when("20270101-1ä0"), "01.01.");
        assert_eq!(expiry(&o("x", "expiry:20270101-1äü", ["Yes", "No"]), None), None);
        assert_eq!(ms("20261130-0600"), 1_796_018_400_000);
    }
}
