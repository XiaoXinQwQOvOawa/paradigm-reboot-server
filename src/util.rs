use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Utc};
use rand::RngCore;
use serde_json::Value;

pub fn new_id() -> String {
    let mut bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn now() -> DateTime<Utc> {
    Utc::now()
}

pub fn now_millis() -> i64 {
    Utc::now().timestamp_millis()
}

pub fn now_secs() -> i64 {
    Utc::now().timestamp()
}

pub fn db_to_utc(value: NaiveDateTime) -> DateTime<Utc> {
    match Local.from_local_datetime(&value).single() {
        Some(local) => local.with_timezone(&Utc),
        None => Utc.from_utc_datetime(&value),
    }
}

pub fn utc_to_db(value: DateTime<Utc>) -> NaiveDateTime {
    value.with_timezone(&Local).naive_local()
}

pub fn millis(value: &DateTime<Utc>) -> i64 {
    value.timestamp_millis()
}

pub fn secs(value: &DateTime<Utc>) -> f64 {
    value.timestamp_millis() as f64 / 1000.0
}

pub fn parse_datetime(value: &Value) -> Option<DateTime<Utc>> {
    match value {
        Value::String(text) => DateTime::parse_from_rfc3339(text)
            .ok()
            .map(|d| d.with_timezone(&Utc))
            .or_else(|| {
                NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S%.f")
                    .ok()
                    .map(db_to_utc)
            }),
        Value::Number(number) => number
            .as_i64()
            .map(|ms| Utc.timestamp_millis_opt(ms).single())
            .flatten(),
        _ => None,
    }
}

pub fn get_path<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    if path.is_empty() {
        return Some(value);
    }
    let mut current = value;
    for part in path.split('.') {
        match current {
            Value::Object(map) => current = map.get(part)?,
            Value::Array(items) => {
                let index: usize = part.parse().ok()?;
                current = items.get(index)?;
            }
            _ => return None,
        }
    }
    Some(current)
}

pub fn get_path_values(value: &Value, parts: &[&str]) -> Vec<Value> {
    if parts.is_empty() {
        return vec![value.clone()];
    }
    match value {
        Value::Null => vec![],
        Value::Array(items) => items
            .iter()
            .flat_map(|item| get_path_values(item, parts))
            .collect(),
        Value::Object(map) => {
            let (head, rest) = (parts[0], &parts[1..]);
            let Some(child) = map.get(head) else {
                return vec![];
            };
            if !rest.is_empty() {
                if let Value::Array(items) = child {
                    return items
                        .iter()
                        .flat_map(|item| get_path_values(item, rest))
                        .collect();
                }
            }
            get_path_values(child, rest)
        }
        _ => vec![],
    }
}

pub fn set_path(target: &mut Value, path: &str, value: Value) {
    let parts: Vec<&str> = path.split('.').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return;
    }
    let mut current = target;
    for part in &parts[..parts.len() - 1] {
        if !current.is_object() {
            *current = Value::Object(Default::default());
        }
        let map = current.as_object_mut().unwrap();
        if !map.get(*part).map(|v| v.is_object()).unwrap_or(false) {
            map.insert((*part).to_string(), Value::Object(Default::default()));
        }
        current = map.get_mut(*part).unwrap();
    }
    if !current.is_object() {
        *current = Value::Object(Default::default());
    }
    current
        .as_object_mut()
        .unwrap()
        .insert(parts[parts.len() - 1].to_string(), value);
}

pub fn json_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            x.as_f64().unwrap_or(0.0) == y.as_f64().unwrap_or(0.0)
        }
        _ => a == b,
    }
}

pub fn json_cmp(a: &Value, b: &Value) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let num = |v: &Value| -> Option<f64> {
        match v {
            Value::Number(n) => n.as_f64(),
            Value::String(s) => s.parse::<f64>().ok(),
            Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            _ => None,
        }
    };
    if let (Some(x), Some(y)) = (num(a), num(b)) {
        return x.partial_cmp(&y).unwrap_or(Ordering::Equal);
    }
    let text = |v: &Value| -> Option<String> {
        match v {
            Value::String(s) => Some(s.clone()),
            other => Some(other.to_string()),
        }
    };
    match (text(a), text(b)) {
        (Some(x), Some(y)) => x.cmp(&y),
        _ => Ordering::Equal,
    }
}

pub fn as_i64(value: &Value) -> Option<i64> {
    match value {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

pub fn as_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

pub fn iso(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn load_dotenv(path: &str) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((raw_key, raw_value)) = line.split_once('=') else {
            continue;
        };
        let key = raw_key.trim();
        if key.is_empty() {
            continue;
        }
        if std::env::var_os(key).is_some() {
            continue;
        }
        let mut value = raw_value.trim();
        if value.len() >= 2
            && ((value.starts_with('"') && value.ends_with('"'))
                || (value.starts_with('\'') && value.ends_with('\'')))
        {
            value = &value[1..value.len() - 1];
        }
        std::env::set_var(key, value);
    }
}