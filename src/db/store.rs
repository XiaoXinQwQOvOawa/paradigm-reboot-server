use chrono::{DateTime, NaiveDateTime, Utc};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{Map, Value};
use sqlx::mysql::{MySqlPool, MySqlRow};
use sqlx::Row;
use std::cmp::Ordering;

use crate::util::{self, json_cmp, json_eq};

#[derive(Debug, Clone)]
pub enum SqlValue {
    Null,
    Int(i64),
    Text(String),
    Json(Value),
    Time(NaiveDateTime),
}

pub trait Document:
    Serialize + DeserializeOwned + Clone + Default + Send + Sync + 'static
{
    fn table() -> &'static str;
    fn columns() -> &'static [&'static str];
    fn sql_columns() -> &'static [(&'static str, &'static str)] {
        &[]
    }
    fn time_columns() -> &'static [&'static str] {
        &[]
    }
    fn literal_data_prefix() -> Option<&'static str> {
        None
    }
    fn from_row(row: &MySqlRow) -> Result<Self, sqlx::Error>;
    fn column_values(&self) -> Vec<SqlValue>;
    fn upsert_defaults(_filter: &Value) -> Self {
        Self::default()
    }
    fn normalize(&mut self) {}
}

pub fn row_opt<T>(row: &MySqlRow, name: &str) -> Option<T>
where
    T: for<'r> sqlx::Decode<'r, sqlx::MySql> + sqlx::Type<sqlx::MySql> + 'static,
{
    match row.try_get::<Option<T>, _>(name) {
        Ok(value) => value,
        Err(_) => None,
    }
}

pub fn row_text(row: &MySqlRow, name: &str) -> Option<String> {
    if let Some(value) = row_opt::<String>(row, name) {
        return Some(value);
    }
    row.try_get::<Option<Vec<u8>>, _>(name)
        .ok()
        .flatten()
        .map(|bytes| String::from_utf8_lossy(&bytes).to_string())
}

pub fn row_i64(row: &MySqlRow, name: &str) -> Option<i64> {
    row_opt::<i64>(row, name)
        .or_else(|| row_opt::<u64>(row, name).map(|v| v as i64))
        .or_else(|| row_opt::<i32>(row, name).map(|v| v as i64))
        .or_else(|| row_opt::<i8>(row, name).map(|v| v as i64))
}

pub fn row_bool(row: &MySqlRow, name: &str) -> Option<bool> {
    row_opt::<bool>(row, name).or_else(|| row_i64(row, name).map(|v| v != 0))
}

pub fn row_json(row: &MySqlRow, name: &str) -> Option<Value> {
    if let Ok(value) = row.try_get::<Option<Value>, _>(name) {
        if let Some(value) = value {
            return Some(value);
        }
    }
    if let Some(text) = row_text(row, name) {
        if text.is_empty() {
            return Some(Value::Object(Map::new()));
        }
        return serde_json::from_str(&text).ok();
    }
    None
}

pub fn row_time(row: &MySqlRow, name: &str) -> Option<DateTime<Utc>> {
    if let Some(value) = row_opt::<NaiveDateTime>(row, name) {
        return Some(util::db_to_utc(value));
    }
    if let Some(value) = row_opt::<DateTime<Utc>>(row, name) {
        return Some(value);
    }
    row_text(row, name)
        .and_then(|text| util::parse_datetime(&Value::String(text)))
}

#[allow(dead_code)]
pub fn column_type_names(_row: &MySqlRow) -> Vec<String> {
    Vec::new()
}

pub fn value_matches(value: &Value, expected: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(|item| json_eq(item, expected)),
        _ => json_eq(value, expected),
    }
}

pub fn match_condition(values: &[Value], condition: &Value) -> bool {
    if let Value::Object(map) = condition {
        if map.contains_key("$exists") {
            let exists = !values.is_empty();
            return map
                .get("$exists")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
                == exists;
        }
        if let Some(Value::Array(list)) = map.get("$in") {
            return values
                .iter()
                .any(|value| list.iter().any(|item| value_matches(value, item)));
        }
        if let Some(Value::Array(list)) = map.get("$nin") {
            return values
                .iter()
                .all(|value| !list.iter().any(|item| value_matches(value, item)));
        }
        if let Some(expected) = map.get("$ne") {
            return values.iter().all(|value| !value_matches(value, expected));
        }
        if let Some(expected) = map.get("$gt") {
            return values
                .iter()
                .any(|value| json_cmp(value, expected) == Ordering::Greater);
        }
        if let Some(expected) = map.get("$gte") {
            return values
                .iter()
                .any(|value| json_cmp(value, expected) != Ordering::Less);
        }
        if let Some(expected) = map.get("$lt") {
            return values
                .iter()
                .any(|value| json_cmp(value, expected) == Ordering::Less);
        }
        if let Some(expected) = map.get("$lte") {
            return values
                .iter()
                .any(|value| json_cmp(value, expected) != Ordering::Greater);
        }
        return false;
    }
    if condition.is_null() {
        return values.iter().any(|value| value.is_null());
    }
    values.iter().any(|value| value_matches(value, condition))
}

pub fn matches(doc: &Value, filter: &Value) -> bool {
    let Some(filter) = filter.as_object() else {
        return true;
    };
    for (key, condition) in filter {
        match key.as_str() {
            "$and" => {
                if let Value::Array(items) = condition {
                    if !items.iter().all(|item| matches(doc, item)) {
                        return false;
                    }
                }
                continue;
            }
            "$or" => {
                if let Value::Array(items) = condition {
                    if !items.iter().any(|item| matches(doc, item)) {
                        return false;
                    }
                }
                continue;
            }
            "$nor" => {
                if let Value::Array(items) = condition {
                    if items.iter().any(|item| matches(doc, item)) {
                        return false;
                    }
                }
                continue;
            }
            _ => {}
        }
        let parts: Vec<&str> = key.split('.').collect();
        let values = util::get_path_values(doc, &parts);
        if !match_condition(&values, condition) {
            return false;
        }
    }
    true
}

fn cmp_by_sort(a: &Value, b: &Value, sort: &Value) -> Ordering {
    let Some(map) = sort.as_object() else {
        return Ordering::Equal;
    };
    for (key, direction) in map {
        let descending =
            direction.as_i64().unwrap_or(0) < 0 || direction.as_f64().unwrap_or(0.0) < 0.0;
        let ordering = match (util::get_path(a, key), util::get_path(b, key)) {
            (Some(x), Some(y)) => json_cmp(x, y),
            (Some(_), None) => Ordering::Greater,
            (None, Some(_)) => Ordering::Less,
            (None, None) => Ordering::Equal,
        };
        if ordering != Ordering::Equal {
            return if descending { ordering.reverse() } else { ordering };
        }
    }
    Ordering::Equal
}

fn build_coarse_where(
    columns: &[(&'static str, &'static str)],
    time_columns: &[&'static str],
    filter: &Value,
) -> (String, Vec<SqlValue>) {
    let mut conditions: Vec<String> = Vec::new();
    let mut params: Vec<SqlValue> = Vec::new();

    fn lookup<'a>(
        columns: &[(&'static str, &'static str)],
        key: &str,
    ) -> Option<&'static str> {
        columns
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, column)| *column)
    }

    fn to_sql(value: &Value, is_time: bool) -> SqlValue {
        if is_time {
            if let Some(datetime) = util::parse_datetime(value) {
                return SqlValue::Time(util::utc_to_db(datetime));
            }
        }
        sql_value_from_json(value)
    }

    fn walk(
        node: &Value,
        columns: &[(&'static str, &'static str)],
        time_columns: &[&'static str],
        conditions: &mut Vec<String>,
        params: &mut Vec<SqlValue>,
    ) {
        let Some(map) = node.as_object() else {
            return;
        };
        for (key, value) in map {
            if key == "$and" {
                if let Value::Array(items) = value {
                    for item in items {
                        walk(item, columns, time_columns, conditions, params);
                    }
                }
                continue;
            }
            if key == "$or" || key == "$nor" {
                continue;
            }
            let Some(column) = lookup(columns, key) else {
                continue;
            };
            let is_time = time_columns.contains(&column);
            if value.is_null() {
                conditions.push(format!("`{column}` IS NULL"));
                continue;
            }
            if let Value::Object(ops) = value {
                if let Some(Value::Array(items)) = ops.get("$in") {
                    if items.is_empty() {
                        conditions.push("1 = 0".into());
                    } else {
                        let placeholders = vec!["?"; items.len()].join(",");
                        conditions.push(format!("`{column}` IN ({placeholders})"));
                        for item in items {
                            params.push(to_sql(item, is_time));
                        }
                    }
                    continue;
                }
                let mut handled = false;
                for (operator, sql_operator) in
                    [("$gt", ">"), ("$gte", ">="), ("$lt", "<"), ("$lte", "<=")]
                {
                    if let Some(expected) = ops.get(operator) {
                        conditions.push(format!("`{column}` {sql_operator} ?"));
                        params.push(to_sql(expected, is_time));
                        handled = true;
                        break;
                    }
                }
                if handled {
                    continue;
                }
                continue;
            }
            conditions.push(format!("`{column}` = ?"));
            params.push(to_sql(value, is_time));
        }
    }

    walk(filter, columns, time_columns, &mut conditions, &mut params);
    if conditions.is_empty() {
        (String::new(), params)
    } else {
        (format!("WHERE {}", conditions.join(" AND ")), params)
    }
}

pub fn sql_value_from_json(value: &Value) -> SqlValue {
    match value {
        Value::Null => SqlValue::Null,
        Value::Bool(flag) => SqlValue::Int(if *flag { 1 } else { 0 }),
        Value::Number(number) => {
            if let Some(int) = number.as_i64() {
                SqlValue::Int(int)
            } else {
                SqlValue::Int(number.as_f64().unwrap_or(0.0) as i64)
            }
        }
        Value::String(text) => SqlValue::Text(text.clone()),
        Value::Array(_) | Value::Object(_) => SqlValue::Json(value.clone()),
    }
}

fn bind_query<'q>(
    mut query: sqlx::query::Query<'q, sqlx::MySql, sqlx::mysql::MySqlArguments>,
    params: Vec<SqlValue>,
) -> sqlx::query::Query<'q, sqlx::MySql, sqlx::mysql::MySqlArguments> {
    for param in params {
        query = match param {
            SqlValue::Null => query.bind(Option::<String>::None),
            SqlValue::Int(value) => query.bind(value),
            SqlValue::Text(value) => query.bind(value),
            SqlValue::Json(value) => query.bind(value.to_string()),
            SqlValue::Time(value) => query.bind(value),
        };
    }
    query
}

#[allow(dead_code)]
fn date_of(value: &DateTime<Utc>) -> SqlValue {
    SqlValue::Time(util::utc_to_db(*value))
}

fn get_path_mut<'a>(root: &'a mut Value, path: &str) -> Option<&'a mut Value> {
    if path.is_empty() {
        return Some(root);
    }
    let mut current = root;
    for part in path.split('.') {
        match current {
            Value::Object(map) => {
                current = map.get_mut(part)?;
            }
            Value::Array(items) => {
                let index: usize = part.parse().ok()?;
                current = items.get_mut(index)?;
            }
            _ => return None,
        }
    }
    Some(current)
}

fn set_simple_path(target: &mut Value, path: &str, value: Value) {
    util::set_path(target, path, value);
}

fn ensure_array<'a>(root: &'a mut Value, path: &str) -> Option<&'a mut Vec<Value>> {
    if get_path_mut(root, path).map(|v| v.is_array()).unwrap_or(false) {
        return get_path_mut(root, path).and_then(|v| v.as_array_mut());
    }
    util::set_path(root, path, Value::Array(Vec::new()));
    get_path_mut(root, path).and_then(|v| v.as_array_mut())
}

fn deep_equal(a: &Value, b: &Value) -> bool {
    json_eq(a, b)
}

fn set_value(
    root: &mut Value,
    path: &str,
    value: Value,
    literal_prefix: Option<&'static str>,
    array_filters: &[Value],
    filter: &Value,
) {
    if let Some(prefix) = literal_prefix {
        if let Some(key) = path.strip_prefix(prefix) {
            if !root.is_object() {
                *root = Value::Object(Map::new());
            }
            let map = root.as_object_mut().unwrap();
            let data = map
                .entry("data")
                .or_insert_with(|| Value::Object(Map::new()));
            if !data.is_object() {
                *data = Value::Object(Map::new());
            }
            data.as_object_mut()
                .unwrap()
                .insert(key.to_string(), value);
            return;
        }
    }

    if let Some((array_path, filter_name, rest)) = split_array_filter(path) {
        if let Some(Value::Array(items)) = get_path_mut(root, array_path) {
            let mut condition_field: Option<String> = None;
            let mut expected = Value::Null;
            for item in array_filters {
                if let Some(map) = item.as_object() {
                    for (key, val) in map {
                        if let Some(field) = key.strip_prefix(&format!("{filter_name}.")) {
                            condition_field = Some(field.to_string());
                            expected = val.clone();
                        }
                    }
                }
            }
            for element in items.iter_mut() {
                let ok = match &condition_field {
                    Some(field) => util::get_path(element, field)
                        .map(|v| json_eq(v, &expected))
                        .unwrap_or(false),
                    None => true,
                };
                if ok {
                    if let Some(rest) = rest {
                        set_simple_path(element, rest, value.clone());
                    }
                }
            }
        }
        return;
    }

    if let Some((array_path, rest)) = split_positional(path) {
        let condition_field = find_positional_condition(filter, array_path);
        if let Some(Value::Array(items)) = get_path_mut(root, array_path) {
            if let Some((field, expected)) = condition_field {
                if let Some(element) = items.iter_mut().find(|element| {
                    util::get_path(element, &field)
                        .map(|v| json_eq(v, &expected))
                        .unwrap_or(false)
                }) {
                    if let Some(rest) = &rest {
                        set_simple_path(element, rest, value);
                    }
                }
            } else if let Some(element) = items.first_mut() {
                if let Some(rest) = &rest {
                    set_simple_path(element, rest, value);
                }
            }
        }
        return;
    }

    set_simple_path(root, path, value);
}

fn split_array_filter(path: &str) -> Option<(&str, &str, Option<&str>)> {
    let start = path.find(".$[")?;
    let rest = &path[start + 3..];
    let end = rest.find(']')?;
    let filter_name = &rest[..end];
    let after = &rest[end + 1..];
    let remainder = after.strip_prefix('.').map(|s| s);
    Some((&path[..start], filter_name, remainder))
}

fn split_positional(path: &str) -> Option<(&str, Option<&str>)> {
    let marker = path.find(".$")?;
    let after = &path[marker + 2..];
    if after.starts_with('[') {
        return None;
    }
    if after.is_empty() {
        return Some((&path[..marker], None));
    }
    if let Some(rest) = after.strip_prefix('.') {
        return Some((&path[..marker], Some(rest)));
    }
    None
}

fn find_positional_condition(filter: &Value, array_path: &str) -> Option<(String, Value)> {
    let mut found: Option<(String, Value)> = None;
    fn walk(node: &Value, array_path: &str, found: &mut Option<(String, Value)>) {
        let Some(map) = node.as_object() else {
            return;
        };
        for (key, value) in map {
            if key == "$and" {
                if let Value::Array(items) = value {
                    for item in items {
                        walk(item, array_path, found);
                    }
                }
                continue;
            }
            if let Some(field) = key.strip_prefix(&format!("{array_path}.")) {
                *found = Some((field.to_string(), value.clone()));
            }
        }
    }
    walk(filter, array_path, &mut found);
    found
}

pub fn apply_update(
    doc: &mut Value,
    update: &Value,
    literal_prefix: Option<&'static str>,
    array_filters: &[Value],
    filter: &Value,
    insert: bool,
) {
    let Some(update_map) = update.as_object() else {
        return;
    };
    if update_map.is_empty() {
        return;
    }
    let has_operators = update_map.keys().any(|key| key.starts_with('$'));
    let operations: Map<String, Value> = if has_operators {
        update_map.clone()
    } else {
        let mut map = Map::new();
        map.insert("$set".into(), update.clone());
        map
    };

    for (operator, payload) in &operations {
        let Some(fields) = payload.as_object() else {
            continue;
        };
        for (path, value) in fields {
            match operator.as_str() {
                "$set" => set_value(
                    doc,
                    path,
                    value.clone(),
                    literal_prefix,
                    array_filters,
                    filter,
                ),
                "$setOnInsert" => {
                    if insert {
                        set_value(
                            doc,
                            path,
                            value.clone(),
                            literal_prefix,
                            array_filters,
                            filter,
                        );
                    }
                }
                "$inc" => {
                    let current = util::get_path(doc, path)
                        .and_then(util::as_f64)
                        .unwrap_or(0.0);
                    let delta = util::as_f64(value).unwrap_or(0.0);
                    let result = current + delta;
                    let new_value = if result.fract() == 0.0 {
                        Value::from(result as i64)
                    } else {
                        Value::from(result)
                    };
                    set_value(doc, path, new_value, literal_prefix, array_filters, filter);
                }
                "$push" | "$addToSet" => {
                    let values = if let Some(items) = value.get("$each").and_then(|v| v.as_array())
                    {
                        items.clone()
                    } else {
                        vec![value.clone()]
                    };
                    if let Some(array) = ensure_array(doc, path) {
                        let adding = operator == "$addToSet";
                        for item in values {
                            if adding && array.iter().any(|existing| deep_equal(existing, &item)) {
                                continue;
                            }
                            array.push(item);
                        }
                    }
                }
                "$pull" => {
                    let Some(Value::Array(array)) = get_path_mut(doc, path) else {
                        continue;
                    };
                    let target = value.clone();
                    array.retain(|item| !deep_equal(item, &target));
                }
                _ => {}
            }
        }
    }
}

pub struct DocumentStore {
    pool: MySqlPool,
}

impl DocumentStore {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }

    #[allow(dead_code)]
    pub fn pool(&self) -> &MySqlPool {
        &self.pool
    }

    pub async fn fetch_raw<T: Document>(
        &self,
        filter: &Value,
    ) -> Result<Vec<(Value, T)>, sqlx::Error> {
        let (where_sql, params) =
            build_coarse_where(T::sql_columns(), T::time_columns(), filter);
        let sql = format!("SELECT * FROM `{}` {}", T::table(), where_sql);
        let query = bind_query(sqlx::query(&sql), params);
        let rows = query.fetch_all(&self.pool).await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in &rows {
            let doc = T::from_row(row)?;
            let value = serde_json::to_value(&doc)
                .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
            if matches(&value, filter) {
                out.push((value, doc));
            }
        }
        Ok(out)
    }

    pub async fn find<T: Document>(
        &self,
        filter: &Value,
        sort: Option<&Value>,
    ) -> Result<Vec<T>, sqlx::Error> {
        let mut rows = self.fetch_raw::<T>(filter).await?;
        if let Some(sort) = sort {
            rows.sort_by(|a, b| cmp_by_sort(&a.0, &b.0, sort));
        }
        Ok(rows.into_iter().map(|(_, doc)| doc).collect())
    }

    pub async fn find_one<T: Document>(
        &self,
        filter: &Value,
    ) -> Result<Option<T>, sqlx::Error> {
        let rows = self.fetch_raw::<T>(filter).await?;
        Ok(rows.into_iter().next().map(|(_, doc)| doc))
    }

    pub async fn find_one_sorted<T: Document>(
        &self,
        filter: &Value,
        sort: &Value,
    ) -> Result<Option<T>, sqlx::Error> {
        let mut rows = self.fetch_raw::<T>(filter).await?;
        if rows.is_empty() {
            return Ok(None);
        }
        rows.sort_by(|a, b| cmp_by_sort(&a.0, &b.0, sort));
        Ok(rows.into_iter().next().map(|(_, doc)| doc))
    }

    pub async fn find_by_id<T: Document>(&self, id: &str) -> Result<Option<T>, sqlx::Error> {
        self.find_one(&serde_json::json!({ "_id": id })).await
    }

    async fn insert_row<T: Document>(&self, doc: &T) -> Result<(), sqlx::Error> {
        let values = doc.column_values();
        let columns: Vec<String> = T::columns().iter().map(|c| format!("`{c}`")).collect();
        let placeholders = vec!["?"; columns.len()].join(", ");
        let sql = format!(
            "INSERT INTO `{}` ({}) VALUES ({})",
            T::table(),
            columns.join(", "),
            placeholders
        );
        bind_query(sqlx::query(&sql), values)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn update_row<T: Document>(&self, doc: &T) -> Result<(), sqlx::Error> {
        let mut values = doc.column_values();
        if values.is_empty() {
            return Ok(());
        }
        let id = values.remove(0);
        let assignments = T::columns()[1..]
            .iter()
            .map(|column| format!("`{column}` = ?"))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "UPDATE `{}` SET {} WHERE `id` = ?",
            T::table(),
            assignments
        );
        let mut all = values;
        all.push(id);
        bind_query(sqlx::query(&sql), all)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    fn prepare<T: Document>(&self, mut doc: T, insert: bool) -> Result<T, sqlx::Error> {
        doc.normalize();
        let mut value = serde_json::to_value(&doc)
            .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
        if !value.is_object() {
            return Err(sqlx::Error::Protocol("document must be an object".into()));
        }
        let now = util::now();
        let id = value
            .get("_id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(util::new_id);
        value["_id"] = Value::String(id.clone());
        value["id"] = Value::String(id.clone());
        let created_is_zero = value
            .get("createdAt")
            .and_then(util::parse_datetime)
            .map(|dt| dt.timestamp_millis() <= 0)
            .unwrap_or(true);
        if insert && created_is_zero {
            value["createdAt"] = Value::String(util::iso(now));
        }
        value["updatedAt"] = Value::String(util::iso(now));
        let doc: T = serde_json::from_value(value)
            .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
        Ok(doc)
    }

    pub async fn insert<T: Document>(&self, doc: T) -> Result<T, sqlx::Error> {
        let doc = self.prepare(doc, true)?;
        self.insert_row(&doc).await?;
        Ok(doc)
    }

    pub async fn find_by_id_and_update<T: Document>(
        &self,
        id: &str,
        update: &Value,
        upsert: bool,
    ) -> Result<Option<T>, sqlx::Error> {
        self.find_one_and_update(&serde_json::json!({ "_id": id }), update, upsert)
            .await
    }

    pub async fn find_one_and_update<T: Document>(
        &self,
        filter: &Value,
        update: &Value,
        upsert: bool,
    ) -> Result<Option<T>, sqlx::Error> {
        let existing = self.find_one::<T>(filter).await?;
        if let Some(doc) = existing {
            let mut value = serde_json::to_value(&doc)
                .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
            apply_update(
                &mut value,
                update,
                T::literal_data_prefix(),
                &[],
                filter,
                false,
            );
            // The original store always bumps `updatedAt` and rewrites the row
            // for findOneAndUpdate, even when the payload did not change.
            value["updatedAt"] = Value::String(util::iso(util::now()));
            let mut updated: T = serde_json::from_value(value)
                .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
            updated.normalize();
            self.update_row(&updated).await?;
            return Ok(Some(updated));
        }
        if !upsert {
            return Ok(None);
        }
        let mut base = serde_json::to_value(T::upsert_defaults(filter))
            .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
        apply_update(
            &mut base,
            update,
            T::literal_data_prefix(),
            &[],
            filter,
            true,
        );
        let base: T = serde_json::from_value(base)
            .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
        let created = self.prepare(base, true)?;
        self.insert_row(&created).await?;
        Ok(Some(created))
    }

    #[allow(dead_code)]
    pub async fn find_one_and_update_with_options<T: Document>(
        &self,
        filter: &Value,
        update: &Value,
        array_filters: &[Value],
    ) -> Result<Option<T>, sqlx::Error> {
        let Some(doc) = self.find_one::<T>(filter).await? else {
            return Ok(None);
        };
        let mut value = serde_json::to_value(&doc)
            .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
        let before = value.clone();
        apply_update(
            &mut value,
            update,
            T::literal_data_prefix(),
            array_filters,
            filter,
            false,
        );
        if value == before {
            return Ok(Some(doc));
        }
        value["updatedAt"] = Value::String(util::iso(util::now()));
        let mut updated: T = serde_json::from_value(value)
            .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
        updated.normalize();
        self.update_row(&updated).await?;
        Ok(Some(updated))
    }

    pub async fn update_one<T: Document>(
        &self,
        filter: &Value,
        update: &Value,
    ) -> Result<u64, sqlx::Error> {
        let Some(doc) = self.find_one::<T>(filter).await? else {
            return Ok(0);
        };
        let mut value = serde_json::to_value(&doc)
            .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
        let before = value.clone();
        apply_update(
            &mut value,
            update,
            T::literal_data_prefix(),
            &[],
            filter,
            false,
        );
        if value == before {
            return Ok(0);
        }
        value["updatedAt"] = Value::String(util::iso(util::now()));
        let mut updated: T = serde_json::from_value(value)
            .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
        updated.normalize();
        self.update_row(&updated).await?;
        Ok(1)
    }

    pub async fn update_one_with_options<T: Document>(
        &self,
        filter: &Value,
        update: &Value,
        array_filters: &[Value],
    ) -> Result<u64, sqlx::Error> {
        let Some(doc) = self.find_one::<T>(filter).await? else {
            return Ok(0);
        };
        let mut value = serde_json::to_value(&doc)
            .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
        let before = value.clone();
        apply_update(
            &mut value,
            update,
            T::literal_data_prefix(),
            array_filters,
            filter,
            false,
        );
        if value == before {
            return Ok(0);
        }
        value["updatedAt"] = Value::String(util::iso(util::now()));
        let mut updated: T = serde_json::from_value(value)
            .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
        updated.normalize();
        self.update_row(&updated).await?;
        Ok(1)
    }

    async fn delete_by_ids<T: Document>(&self, ids: &[String]) -> Result<u64, sqlx::Error> {
        if ids.is_empty() {
            return Ok(0);
        }
        let placeholders = vec!["?"; ids.len()].join(",");
        let sql = format!(
            "DELETE FROM `{}` WHERE `id` IN ({placeholders})",
            T::table()
        );
        let mut query = sqlx::query(&sql);
        for id in ids {
            query = query.bind(id.clone());
        }
        let result = query.execute(&self.pool).await?;
        Ok(result.rows_affected())
    }

    pub async fn delete_one<T: Document>(&self, filter: &Value) -> Result<u64, sqlx::Error> {
        match self.find_one::<T>(filter).await? {
            None => Ok(0),
            Some(doc) => {
                let value = serde_json::to_value(&doc)
                    .map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
                let id = value
                    .get("_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                self.delete_by_ids::<T>(&[id]).await
            }
        }
    }

    pub async fn delete_many<T: Document>(&self, filter: &Value) -> Result<u64, sqlx::Error> {
        let docs = self.find::<T>(filter, None).await?;
        let ids: Vec<String> = docs
            .iter()
            .filter_map(|doc| {
                serde_json::to_value(doc)
                    .ok()
                    .and_then(|v| v.get("_id").and_then(|id| id.as_str()).map(String::from))
            })
            .collect();
        self.delete_by_ids::<T>(&ids).await
    }

    #[allow(dead_code)]
    pub async fn count<T: Document>(&self, filter: &Value) -> Result<u64, sqlx::Error> {
        Ok(self.find::<T>(filter, None).await?.len() as u64)
    }
}

#[allow(dead_code)]
pub fn datetime_value(value: &DateTime<Utc>) -> SqlValue {
    date_of(value)
}
#[cfg(test)]
mod tests {
    use super::{apply_update, matches};
    use serde_json::json;

    #[test]
    fn set_inc_and_nested_paths() {
        let mut doc = json!({ "eco": { "ac": 10 }, "owned": { "titles": [] } });
        apply_update(
            &mut doc,
            &json!({ "$inc": { "eco.ac": 5 }, "$set": { "profile.name": "cat" } }),
            None,
            &[],
            &json!({}),
            false,
        );
        assert_eq!(doc["eco"]["ac"], 15);
        assert_eq!(doc["profile"]["name"], "cat");
    }

    #[test]
    fn push_add_to_set_and_pull() {
        let mut doc = json!({ "items": ["a"] });
        apply_update(&mut doc, &json!({ "$push": { "items": "b" } }), None, &[], &json!({}), false);
        apply_update(&mut doc, &json!({ "$addToSet": { "items": { "$each": ["b", "c"] } } }), None, &[], &json!({}), false);
        assert_eq!(doc["items"], json!(["a", "b", "c"]));
        apply_update(&mut doc, &json!({ "$pull": { "items": "b" } }), None, &[], &json!({}), false);
        assert_eq!(doc["items"], json!(["a", "c"]));
    }

    #[test]
    fn positional_update_uses_filter() {
        let mut doc = json!({ "ranksResult": [{ "id": "a", "totalScore": 1 }, { "id": "b", "totalScore": 2 }] });
        let filter = json!({ "_id": "u", "ranksResult.id": "a" });
        apply_update(
            &mut doc,
            &json!({ "$set": { "ranksResult.$.totalScore": 9 } }),
            None,
            &[],
            &filter,
            false,
        );
        assert_eq!(doc["ranksResult"][0]["totalScore"], 9);
        assert_eq!(doc["ranksResult"][1]["totalScore"], 2);
    }

    #[test]
    fn array_filter_update() {
        let mut doc = json!({ "owned": { "titles": [{ "id": "x", "new": true }, { "id": "y", "new": true }] } });
        apply_update(
            &mut doc,
            &json!({ "$set": { "owned.titles.$[item].new": false } }),
            None,
            &[json!({ "item.id": "y" })],
            &json!({}),
            false,
        );
        assert_eq!(doc["owned"]["titles"][0]["new"], true);
        assert_eq!(doc["owned"]["titles"][1]["new"], false);
    }

    #[test]
    fn literal_data_prefix_writes_top_level_keys() {
        let mut doc = json!({ "data": {} });
        apply_update(
            &mut doc,
            &json!({ "$set": { "data./sp/storm_rage_mail": 1 } }),
            Some("data."),
            &[],
            &json!({}),
            false,
        );
        assert_eq!(doc["data"]["/sp/storm_rage_mail"], 1);
    }

    #[test]
    fn mongo_style_filters() {
        let doc = json!({
            "expireAt": "2030-01-01T00:00:00.000Z",
            "broadcast": false,
            "receipents": ["u1", "u2"],
            "stats": { "lost": 0 }
        });
        assert!(matches(&doc, &json!({ "receipents": "u1" })));
        assert!(matches(&doc, &json!({ "expireAt": { "$gt": "2020-01-01T00:00:00.000Z" } })));
        assert!(matches(&doc, &json!({ "$or": [{ "broadcast": true }, { "receipents": "u2" }] })));
        assert!(matches(&doc, &json!({ "stats.lost": { "$exists": true } })));
        assert!(!matches(&doc, &json!({ "missing": { "$exists": true } })));
        assert!(!matches(&doc, &json!({ "receipents": "u3" })));
    }
}
