use serde_json::Value;

fn count(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Number(number)) => {
            if let Some(int) = number.as_i64() {
                (0..=0x7fffffff).contains(&int)
            } else {
                false
            }
        }
        _ => false,
    }
}

fn integer(value: Option<&Value>) -> Option<i64> {
    value.and_then(|value| match value {
        Value::Number(number) => number.as_i64(),
        _ => None,
    })
}

pub fn is_client_message(value: &Value) -> bool {
    let Some(map) = value.as_object() else {
        return false;
    };
    let timestamp_ok = map
        .get("timestamp")
        .and_then(|value| value.as_i64())
        .map(|value| value.abs() < 9_007_199_254_740_992)
        .unwrap_or(false);
    if !timestamp_ok {
        return false;
    }
    if let Some(nonce) = map.get("nonce") {
        match nonce.as_str() {
            Some(text) if !text.is_empty() => {}
            _ => return false,
        }
    }
    let Some(data) = map.get("data").and_then(|value| value.as_object()) else {
        return false;
    };
    let action = map.get("action").and_then(|value| value.as_str()).unwrap_or("");
    match action {
        "heartbeat" | "cancelGame" | "gameIsOver" | "playerReady" => true,
        "startMatch" => {
            count(data.get("playerLevel"))
                && data.get("isHiddenInfo").and_then(|v| v.as_bool()).is_some()
                && data.get("isHiddenRating").and_then(|v| v.as_bool()).is_some()
        }
        "banChart" => integer(data.get("chartIndex"))
            .map(|index| index >= -1)
            .unwrap_or(false),
        "updateScore" => {
            ["score", "totalNote", "near", "received", "lost"]
                .iter()
                .all(|key| count(data.get(*key)))
                && data.get("hasMiss").and_then(|v| v.as_bool()).is_some()
        }
        "donePlaying" => {
            data.get("resultId")
                .and_then(|value| value.as_str())
                .map(|value| !value.is_empty())
                .unwrap_or(false)
                && data
                    .get("judgeDetails")
                    .and_then(|value| value.as_array())
                    .map(|items| items.len() == 4 && items.iter().all(|item| count(Some(item))))
                    .unwrap_or(false)
        }
        _ => false,
    }
}

pub fn judge_details(value: &Value) -> [i64; 4] {
    let mut out = [0i64; 4];
    if let Some(items) = value
        .get("data")
        .and_then(|data| data.get("judgeDetails"))
        .and_then(|value| value.as_array())
    {
        for (index, item) in items.iter().take(4).enumerate() {
            out[index] = item.as_i64().unwrap_or(0);
        }
    }
    out
}

pub fn grade_from_score(score: i64) -> &'static str {
    if score >= 1_009_000 {
        "INF+"
    } else if score >= 1_000_000 {
        "INF"
    } else if score >= 990_000 {
        "AAA+"
    } else if score >= 980_000 {
        "AAA"
    } else if score >= 970_000 {
        "AA+"
    } else if score >= 950_000 {
        "AA"
    } else if score >= 930_000 {
        "A+"
    } else if score >= 900_000 {
        "A"
    } else if score >= 850_000 {
        "B"
    } else if score >= 800_000 {
        "C"
    } else {
        "D"
    }
}

pub fn normalize_chart_id(chart_id: &str) -> String {
    chart_id.trim().to_lowercase()
}