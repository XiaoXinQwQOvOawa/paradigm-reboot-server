use serde_json::json;

use crate::app::App;
use crate::error::AppResult;
use crate::models::{PlayResult, RankPlay, User};

pub async fn get_current_rank_play_session(
    app: &App,
    user: &User,
) -> AppResult<Option<RankPlay>> {
    if user.current_rank_session.is_empty() {
        return Ok(None);
    }
    Ok(app.store.find_by_id::<RankPlay>(&user.current_rank_session).await?)
}

pub async fn create_rank_play(app: &App, user: &User, rank_id: &str) -> AppResult<RankPlay> {
    let session = RankPlay {
        user_id: user.id_.clone(),
        rank_id: rank_id.to_string(),
        score: 0,
        ..Default::default()
    };
    Ok(app.store.insert::<RankPlay>(session).await?)
}

pub async fn add_play_result_to_rank_play(
    app: &App,
    user: &User,
    play_result: &PlayResult,
) -> AppResult<()> {
    if user.current_rank_session.is_empty() {
        return Ok(());
    }
    app.store
        .find_by_id_and_update::<RankPlay>(
            &user.current_rank_session,
            &json!({
                "$inc": { "score": play_result.score },
                "$addToSet": { "resultIds": play_result.id_ }
            }),
            false,
        )
        .await?;
    Ok(())
}