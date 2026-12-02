use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn read_json(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("failed to parse {}: {error}", path.display()))
}

fn read_text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map_err(|error| format!("failed to read {}: {error}", path.display()))
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Discount {
    #[serde(default)]
    pub after_discount: f64,
    #[serde(default)]
    pub before_discount: f64,
    #[serde(default)]
    pub discount_time: f64,
    #[serde(default)]
    pub enable: bool,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseItem {
    #[serde(default)]
    pub cost: f64,
    #[serde(default)]
    pub money_type: String,
    #[serde(default)]
    pub product_type: Option<String>,
    #[serde(default)]
    pub discount: Discount,
    #[serde(default)]
    pub limited_time: f64,
    #[serde(default)]
    pub start_time: f64,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct PrdOnlinePurchase {
    #[serde(default)]
    pub price: f64,
    #[serde(default)]
    pub days: i64,
    #[serde(default)]
    pub reward_point: f64,
    #[serde(default)]
    pub gear: i64,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct GearData {
    #[serde(default)]
    pub gear: i64,
    #[serde(default)]
    pub cost: f64,
    #[serde(default)]
    pub dp: f64,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub z: f64,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Charts {
    #[serde(default)]
    pub detected: Option<f64>,
    #[serde(default)]
    pub invaded: Option<f64>,
    #[serde(default)]
    pub massive: Option<f64>,
    #[serde(default)]
    pub reboot: Option<f64>,
}

impl Charts {
    pub fn get(&self, difficulty: &str) -> Option<f64> {
        match difficulty.to_ascii_lowercase().as_str() {
            "detected" => self.detected,
            "invaded" => self.invaded,
            "massive" => self.massive,
            "reboot" => self.reboot,
            _ => None,
        }
    }

    pub fn values(&self) -> [Option<f64>; 4] {
        [self.detected, self.invaded, self.massive, self.reboot]
    }
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct SongData {
    #[serde(default)]
    pub song_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub bpm: String,
    #[serde(default)]
    pub composer: String,
    #[serde(default)]
    pub illustrator: String,
    #[serde(default)]
    pub version: Version,
    #[serde(default)]
    pub genre: String,
    #[serde(default)]
    pub charts: Charts,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct RankRewardData {
    #[serde(default)]
    pub r#type: String,
    #[serde(default)]
    pub value: Value,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct RankReward {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub star: f64,
    #[serde(default)]
    pub reward: RankRewardData,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct GaugeValues {
    #[serde(default)]
    pub decrypted: f64,
    #[serde(default)]
    pub received: f64,
    #[serde(default)]
    pub lost: f64,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Gauge {
    #[serde(default, rename = "type")]
    pub kind: i64,
    #[serde(default)]
    pub values: GaugeValues,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct RankData {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub level: i64,
    #[serde(default, rename = "type")]
    pub kind: i64,
    #[serde(default)]
    pub borders: [f64; 2],
    #[serde(default)]
    pub star_borders: [f64; 2],
    #[serde(default)]
    pub until_time: f64,
    #[serde(default)]
    pub cost: f64,
    #[serde(default)]
    pub play_cost_type: String,
    #[serde(default)]
    pub charts: Vec<String>,
    #[serde(default)]
    pub rewards: Vec<RankReward>,
    #[serde(default)]
    pub gauge: Gauge,
    #[serde(default)]
    pub unlock_tag: BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct TimeSlot {
    #[serde(default)]
    pub start: String,
    #[serde(default)]
    pub end: String,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct BattleData {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub announcement: String,
    #[serde(default)]
    pub end_time: f64,
    #[serde(default)]
    pub season_id: String,
    #[serde(default)]
    pub season_start_time: f64,
    #[serde(default)]
    pub season_end_time: f64,
    #[serde(default)]
    pub time_slots: Vec<TimeSlot>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AnnouncementLink {
    #[serde(default)]
    pub addr: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AnnouncementData {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub level: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub send_time: f64,
    #[serde(default)]
    pub update_time: f64,
    #[serde(default)]
    pub link: Vec<AnnouncementLink>,
}

pub struct GameData {
    #[allow(dead_code)]
    pub titles: Vec<String>,
    #[allow(dead_code)]
    pub backgrounds: Vec<String>,
    #[allow(dead_code)]
    pub purchases: Map<String, Value>,
    pub gears: Vec<GearData>,
    pub songs: Vec<SongData>,
    pub ranks: Vec<RankData>,
    pub battle: BattleData,
    pub announcements: Vec<AnnouncementData>,
    pub song_meta: Value,
    pub translation: Value,
    pub prd_online_purchases: Vec<PrdOnlinePurchase>,
    pub catalog_metadata: Value,
    pub catalog_ios: String,
    pub catalog_ios_checksum: String,
    pub catalog_android: String,
    pub catalog_android_checksum: String,
    pub purchases_typed: BTreeMap<String, PurchaseItem>,
    pub assets_dir: PathBuf,
}

fn parse_typed<T: for<'de> Deserialize<'de> + Default>(value: &Value) -> T {
    serde_json::from_value(value.clone()).unwrap_or_default()
}

impl GameData {
    pub fn load(data_dir: &Path, assets_dir: PathBuf) -> Result<Self, String> {
        let purchases_value = read_json(&data_dir.join("purchases.json"))?;
        let purchases = purchases_value.as_object().cloned().unwrap_or_default();
        let mut purchases_typed = BTreeMap::new();
        for (key, value) in &purchases {
            purchases_typed.insert(key.clone(), parse_typed::<PurchaseItem>(value));
        }

        let catalog = data_dir.join("catalog");
        Ok(Self {
            titles: parse_typed(&read_json(&data_dir.join("titles.json"))?),
            backgrounds: parse_typed(&read_json(&data_dir.join("backgrounds.json"))?),
            purchases,
            purchases_typed,
            gears: parse_typed(&read_json(&data_dir.join("gears.json"))?),
            songs: parse_typed(&read_json(&data_dir.join("songs.json"))?),
            ranks: parse_typed(&read_json(&data_dir.join("ranks.json"))?),
            battle: parse_typed(&read_json(&data_dir.join("battle.json"))?),
            announcements: parse_typed(&read_json(&data_dir.join("announcements.json"))?),
            song_meta: read_json(&data_dir.join("songmeta.json"))?,
            translation: read_json(&data_dir.join("translation.json"))?,
            prd_online_purchases: parse_typed(&read_json(
                &data_dir.join("prdonline_purchases.json"),
            )?),
            catalog_metadata: read_json(&catalog.join("metadata.json"))?,
            catalog_ios: read_text(&catalog.join("ios/catalog.json"))?,
            catalog_ios_checksum: read_text(&catalog.join("ios/catalog_checksum.json"))?,
            catalog_android: read_text(&catalog.join("android/catalog.json"))?,
            catalog_android_checksum: read_text(&catalog.join("android/catalog_checksum.json"))?,
            assets_dir,
        })
    }

    pub fn purchase(&self, id: &str) -> Option<&PurchaseItem> {
        self.purchases_typed.get(id)
    }

    pub fn gear(&self, gear: i64) -> Option<&GearData> {
        self.gears.iter().find(|item| item.gear == gear)
    }

    pub fn song(&self, song_id: &str) -> Option<&SongData> {
        self.songs.iter().find(|song| song.song_id == song_id)
    }

    pub fn rank(&self, id: &str) -> Option<&RankData> {
        self.ranks.iter().find(|rank| rank.id == id)
    }

    pub fn chart_constant(&self, chart_id: &str) -> Option<f64> {
        let mut parts = chart_id.splitn(3, '/');
        let prefix = parts.next()?;
        let song_name = parts.next()?;
        let difficulty = parts.next()?;
        let song = self.song(&format!("{prefix}/{song_name}"))?;
        song.charts.get(difficulty)
    }

    pub fn max_chart_rating(&self, chart_id: &str) -> f64 {
        match self.chart_constant(chart_id) {
            Some(constant) => ((constant + 1.0) * 1000.0 + 0.00002).floor(),
            None => -1.0,
        }
    }

    pub fn highest_rating(&self) -> f64 {
        let mut highest: f64 = 0.0;
        for song in &self.songs {
            for constant in song.charts.values().into_iter().flatten() {
                highest = highest.max(((constant + 1.0) * 1000.0 + 0.00002).floor());
            }
        }
        highest
    }

    pub fn difficulty_number(&self, difficulty: &str) -> Option<u32> {
        match difficulty.to_ascii_lowercase().as_str() {
            "detected" => Some(0),
            "invaded" => Some(1),
            "massive" => Some(2),
            "reboot" => Some(3),
            _ => None,
        }
    }

    pub fn catalog(&self, platform: &str) -> Option<(&str, &str)> {
        match platform {
            "ios" => Some((&self.catalog_ios, &self.catalog_ios_checksum)),
            "android" => Some((&self.catalog_android, &self.catalog_android_checksum)),
            _ => None,
        }
    }

    pub fn asset_path(&self, platform: &str, asset_path: &str) -> Option<PathBuf> {
        let base = self.assets_dir.join(platform);
        let candidate = base.join(asset_path.trim_start_matches('/'));
        let canonical_base = base.canonicalize().ok()?;
        let canonical = candidate.canonicalize().ok()?;
        if !canonical.starts_with(&canonical_base) || !canonical.is_file() {
            return None;
        }
        Some(canonical)
    }
}

pub fn product_type_to_number(product_type: Option<&str>) -> i64 {
    match product_type {
        Some("main") => 0,
        Some("side") => 1,
        Some("single") => 2,
        Some("skin") => 3,
        _ => 0,
    }
}

pub fn purchase_cost(item: &PurchaseItem) -> f64 {
    let now = crate::util::now_secs() as f64;
    let discount_active = item.discount.enable
        && item.discount.after_discount > 0.0
        && (item.discount.discount_time == 0.0 || item.discount.discount_time > now);
    if discount_active {
        item.discount.after_discount
    } else {
        item.cost
    }
}