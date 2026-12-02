use std::collections::HashMap;

use serde_json::json;

use crate::app::App;
use crate::error::AppResult;
use crate::models::{PlayResult, PlayStats, User};
use crate::services::{game_data, rank_play};
use crate::util::{self, iso};

#[derive(Clone, Debug, Default)]
pub struct ChartStats {
    pub play_times: i64,
    pub total_decrypted: i64,
    pub total_received: i64,
    pub total_lost: i64,
    pub max_rating: i64,
}

pub async fn get_all_plays(app: &App, user: &User) -> AppResult<Vec<PlayResult>> {
    Ok(app
        .store
        .find::<PlayResult>(&json!({ "userId": user.id_ }), None)
        .await?)
}

pub async fn get_chart_play_by_id(
    app: &App,
    user: &User,
    play_id: &str,
) -> AppResult<Option<PlayResult>> {
    Ok(app
        .store
        .find_one::<PlayResult>(&json!({ "userId": user.id_, "_id": play_id }))
        .await?)
}

pub async fn get_chart_play_by_only_id(
    app: &App,
    play_id: &str,
) -> AppResult<Option<PlayResult>> {
    Ok(app
        .store
        .find_one::<PlayResult>(&json!({ "_id": play_id }))
        .await?)
}

pub async fn get_latest_play_since(
    app: &App,
    user_id: &str,
    since: chrono::DateTime<chrono::Utc>,
) -> AppResult<Option<PlayResult>> {
    Ok(app
        .store
        .find_one_sorted::<PlayResult>(
            &json!({ "userId": user_id, "createdAt": { "$gte": iso(since) } }),
            &json!({ "createdAt": -1 }),
        )
        .await?)
}

#[allow(dead_code)]
pub async fn get_chart_plays(
    app: &App,
    user: &User,
    chart_id: &str,
) -> AppResult<Vec<PlayResult>> {
    Ok(app
        .store
        .find::<PlayResult>(
            &json!({ "userId": user.id_, "chartId": chart_id }),
            None,
        )
        .await?)
}

pub async fn get_chart_play_stats_for_charts(
    app: &App,
    user: &User,
    chart_ids: &[String],
) -> AppResult<HashMap<String, ChartStats>> {
    let mut stats: HashMap<String, ChartStats> = HashMap::new();
    if chart_ids.is_empty() {
        return Ok(stats);
    }
    let filter = json!({ "userId": user.id_, "chartId": { "$in": chart_ids } });
    let plays = app.store.find::<PlayResult>(&filter, None).await?;
    for play in plays {
        let entry = stats.entry(play.chart_id).or_default();
        entry.play_times += 1;
        entry.total_decrypted += play.stats.decrypted_plus + play.stats.decrypted;
        entry.total_received += play.stats.received;
        entry.total_lost += play.stats.lost;
        entry.max_rating = entry.max_rating.max(play.rating);
    }
    Ok(stats)
}

pub async fn get_best_plays(app: &App, user: &User) -> AppResult<Vec<PlayResult>> {
    let plays = app
        .store
        .find::<PlayResult>(
            &json!({ "userId": user.id_ }),
            Some(&json!({ "score": -1, "createdAt": -1 })),
        )
        .await?;
    let mut seen = std::collections::HashSet::new();
    Ok(plays
        .into_iter()
        .filter(|play| seen.insert(play.chart_id.clone()))
        .collect())
}

fn play_index(play: &PlayResult) -> (Vec<&str>, String) {
    let parts: Vec<&str> = play.chart_id.split('/').collect();
    let song_id = if parts.len() >= 2 {
        format!("{}/{}", parts[0], parts[1])
    } else {
        String::new()
    };
    (parts, song_id)
}

pub async fn get_best_plays_by_season(
    app: &App,
    user: &User,
) -> AppResult<(Vec<PlayResult>, Vec<PlayResult>)> {
    let plays = get_best_plays(app, user).await?;
    let mut season = Vec::new();
    let mut non_season = Vec::new();
    for play in plays {
        if !play.chart_id.contains('/') {
            non_season.push(play);
            continue;
        }
        let (_, song_id) = play_index(&play);
        if let Some(song) = app.data.song(&song_id) {
            if song.version.x >= 4.0 {
                season.push(play);
            } else {
                non_season.push(play);
            }
        }
    }
    Ok((season, non_season))
}

pub async fn get_chart_best_play(
    app: &App,
    user: &User,
    chart_id: &str,
) -> AppResult<Option<PlayResult>> {
    Ok(app
        .store
        .find_one_sorted::<PlayResult>(
            &json!({ "userId": user.id_, "chartId": chart_id }),
            &json!({ "score": -1 }),
        )
        .await?)
}

#[allow(clippy::too_many_arguments)]
pub async fn submit_play(
    app: &App,
    user: &mut User,
    chart_id: &str,
    score: i64,
    grade: i64,
    combo: i64,
    max_combo: i64,
    decrypted_plus: i64,
    decrypted: i64,
    received: i64,
    lost: i64,
) -> AppResult<PlayResult> {
    let rating = match app.data.chart_constant(chart_id) {
        Some(constant) => calculate_play_rating(score as f64, constant),
        None => 0,
    };

    let play = PlayResult {
        user_id: user.id_.clone(),
        chart_id: chart_id.to_string(),
        score,
        grade,
        combo,
        max_combo,
        rating,
        stats: PlayStats {
            decrypted,
            decrypted_plus,
            received,
            lost,
        },
        ..Default::default()
    };
    let created = app.store.insert::<PlayResult>(play).await?;

    update_player_rating(app, user).await?;
    rank_play::add_play_result_to_rank_play(app, user, &created).await?;

    Ok(created)
}

pub fn calculate_play_rating(score: f64, chart_const: f64) -> i64 {
    if !chart_const.is_finite() || chart_const == 0.0 {
        return 0;
    }

    const REWARDS: [(f64, f64); 6] = [
        (900_000.0, 3.0),
        (930_000.0, 1.0),
        (950_000.0, 1.0),
        (970_000.0, 1.0),
        (980_000.0, 1.0),
        (990_000.0, 1.0),
    ];

    let mut rating = 0.0f64;
    if score >= 1_009_000.0 {
        rating = chart_const * 10.0 + 7.0 + ((score - 1_009_000.0) / 1000.0).powf(1.35) * 3.0;
    } else if score >= 1_000_000.0 {
        rating = 10.0 * (chart_const + (2.0 * (score - 1_000_000.0)) / 30_000.0);
    } else {
        for (threshold, reward) in REWARDS {
            if score >= threshold {
                rating += reward;
            }
        }
        rating += 10.0 * (chart_const * (score / 1_000_000.0).powf(1.5) - 0.9);
    }

    (rating.max(0.0) * 100.0 + 0.00002).floor() as i64
}

pub async fn update_player_rating(app: &App, user: &mut User) -> AppResult<()> {
    let (mut season, mut other) = get_best_plays_by_season(app, user).await?;
    season.sort_by(|a, b| b.rating.cmp(&a.rating));
    other.sort_by(|a, b| b.rating.cmp(&a.rating));

    let mut selected: Vec<&PlayResult> = Vec::new();
    selected.extend(season.iter().take(15));
    selected.extend(other.iter().take(35));

    let total: i64 = selected.iter().map(|play| play.rating).sum();
    let final_rating = ((total as f64 / 50.0) * 100.0).floor() as i64;
    let previous = user.rating;

    let updated = app
        .store
        .find_by_id_and_update::<User>(
            &user.id_,
            &json!({ "rating": final_rating }),
            false,
        )
        .await?;
    if let Some(updated) = updated {
        user.rating = updated.rating;
    }

    if final_rating != previous {
        sqlx::query(
            "INSERT INTO rating_history (id, user_id, rating, created_at) VALUES (?, ?, ?, ?)",
        )
        .bind(util::new_id())
        .bind(&user.id_)
        .bind(final_rating)
        .bind(util::utc_to_db(util::now()))
        .execute(&app.pool)
        .await?;
    }
    Ok(())
}

pub async fn recalculate_all_ratings(app: &App) -> AppResult<()> {
    tracing::info!("Starting rating recalculation");

    let plays = app
        .store
        .find::<PlayResult>(&json!({}), None)
        .await?;
    for play in plays {
        if let Some(constant) = app.data.chart_constant(&play.chart_id) {
            let new_rating = calculate_play_rating(play.score as f64, constant);
            if new_rating != play.rating {
                app.store
                    .update_one::<PlayResult>(
                        &json!({ "_id": play.id_ }),
                        &json!({ "$set": { "rating": new_rating } }),
                    )
                    .await?;
            }
        }
    }

    let users = app.store.find::<User>(&json!({}), None).await?;
    for mut user in users {
        update_player_rating(app, &mut user).await?;
    }
    tracing::info!("Rating recalculation complete");
    Ok(())
}

#[allow(dead_code)]
pub fn chart_max_rating(app: &App, chart_id: &str) -> f64 {
    app.data.max_chart_rating(chart_id)
}

#[allow(dead_code)]
pub fn season_split_filter(play: &PlayResult, data: &game_data::GameData) -> Option<bool> {
    let (_, song_id) = play_index(play);
    data.song(&song_id).map(|song| song.version.x >= 4.0)
}
#[cfg(test)]
mod tests {
    use super::calculate_play_rating;

    #[test]
    fn matches_the_typescript_formula() {
        assert_eq!(calculate_play_rating(1_000_000.0, 10.5), 10500);
        assert_eq!(calculate_play_rating(1_005_000.0, 10.5), 10833);
        assert_eq!(calculate_play_rating(1_009_000.0, 10.5), 11200);
        assert_eq!(calculate_play_rating(1_000_000.0, 6.0), 6000);
        assert_eq!(calculate_play_rating(990_000.0, 10.5), 10242);
        assert_eq!(calculate_play_rating(0.0, 10.5), 0);
        assert_eq!(calculate_play_rating(1_000_000.0, 0.0), 0);
    }
}
