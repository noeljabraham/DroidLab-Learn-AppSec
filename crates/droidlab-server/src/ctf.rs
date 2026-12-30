use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{
        sse::{Event as SseEvent, Sse},
        IntoResponse,
    },
    routing::{get, post},
    Json, Router,
};
use droidlab_core::{
    certificates::render_certificate_pdf,
    challenges::sanitize_for_public,
    flags::{ct_eq, digest_token, verify_flag_submission},
    scoring::{difficulty_points, dynamic_challenge_value, ScoreRow},
    templates::{find_template, TEMPLATES},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::time::Duration;
use tokio_stream::StreamExt;
use uuid::Uuid;

use crate::classroom::{authenticate, random_token, AppState, AuthUser};
use crate::db::{get_i64, get_str, now_iso};

fn require_organizer(user: &AuthUser) -> Result<(), (StatusCode, Json<Value>)> {
    if user.role != "administrator" && user.role != "instructor" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({"detail": "Organizer or administrator role required"})),
        ));
    }
    Ok(())
}

async fn audit_ctf(
    state: &AppState,
    cid: &str,
    actor: &str,
    action: &str,
    target: &str,
    details: &str,
) {
    sqlx::query(&state.q("insert into ctf_audit values(?,?,?,?,?,?,?)"))
        .bind(Uuid::new_v4().to_string())
        .bind(cid)
        .bind(actor)
        .bind(action)
        .bind(target)
        .bind(details)
        .bind(now_iso())
        .execute(&state.pool)
        .await
        .ok();
}

async fn solver_key(
    state: &AppState,
    cid: &str,
    participant_id: &str,
    mode: &str,
) -> Result<(String, String), (StatusCode, Json<Value>)> {
    if mode != "team" {
        return Ok((participant_id.to_string(), String::new()));
    }
    let row = sqlx::query(&state.q(
        "select team_id from team_members where competition_id=? and participant_id=?",
    ))
    .bind(cid)
    .bind(participant_id)
    .fetch_optional(&state.pool)
    .await
    .unwrap_or(None)
    .ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({"detail": "Join or create a team before competing in team mode"})),
        )
    })?;
    let tid = get_str(&row, 0);
    Ok((tid.clone(), tid))
}

pub async fn list_templates() -> Json<Value> {
    Json(json!({ "templates": TEMPLATES }))
}

pub async fn list_public_challenges(State(state): State<AppState>) -> Json<Value> {
    let mut keys: Vec<String> = state.challenges.keys().cloned().collect();
    keys.sort();
    let list: Vec<Value> = keys
        .iter()
        .map(|k| sanitize_for_public(&state.challenges[k], false))
        .collect();
    Json(json!({ "challenges": list }))
}

#[derive(Deserialize)]
pub struct CreateCompetition {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_inst")]
    pub institution: String,
    #[serde(default)]
    pub rules: String,
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default = "default_scoring")]
    pub scoring_mode: String,
    #[serde(default = "default_decay")]
    pub decay: i64,
    #[serde(default = "default_min_pts")]
    pub min_points: i64,
    #[serde(default)]
    pub wrong_penalty: i64,
    #[serde(default = "default_fb")]
    pub first_blood_bonus: i64,
    #[serde(default = "default_cat")]
    pub category_bonus: i64,
    #[serde(default)]
    pub start_at: Option<String>,
    #[serde(default)]
    pub end_at: Option<String>,
    #[serde(default = "default_tz")]
    pub timezone: String,
    #[serde(default)]
    pub freeze_at: Option<String>,
    #[serde(default = "default_true")]
    pub public_scoreboard: bool,
    #[serde(default = "default_true")]
    pub spectator_mode: bool,
    #[serde(default)]
    pub rehearsal: bool,
    #[serde(default)]
    pub invite_code: String,
    #[serde(default = "default_one")]
    pub min_team_size: i64,
    #[serde(default = "default_four")]
    pub max_team_size: i64,
    #[serde(default)]
    pub allow_multi_team: bool,
    #[serde(default = "default_classifications")]
    pub allowed_classifications: Vec<String>,
    #[serde(default)]
    pub template_id: String,
    #[serde(default)]
    pub challenge_ids: Vec<String>,
}

fn default_inst() -> String { "DroidLab".into() }
fn default_mode() -> String { "individual".into() }
fn default_scoring() -> String { "fixed".into() }
fn default_decay() -> i64 { 10 }
fn default_min_pts() -> i64 { 50 }
fn default_fb() -> i64 { 25 }
fn default_cat() -> i64 { 50 }
fn default_tz() -> String { "UTC".into() }
fn default_true() -> bool { true }
fn default_one() -> i64 { 1 }
fn default_four() -> i64 { 4 }
fn default_classifications() -> Vec<String> {
    vec![
        "server_verified".into(),
        "local_machine_verified".into(),
        "instructor_reviewed".into(),
        "supervised_practical".into(),
        "browser_simulation".into(),
    ]
}

pub async fn create_competition(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreateCompetition>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await?;
    require_organizer(&user)?;

    let cid = format!("comp-{}", &random_token()[..8]);
    let mut mode = body.mode;
    let mut scoring_mode = body.scoring_mode;
    let mut min_ts = body.min_team_size;
    let mut max_ts = body.max_team_size;
    let mut fb_bonus = body.first_blood_bonus;
    let mut wp = body.wrong_penalty;
    let mut selected_ids = body.challenge_ids;

    if !body.template_id.is_empty() {
        let tpl = find_template(&body.template_id).ok_or_else(|| {
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({"detail": "Unknown template_id"})),
            )
        })?;
        mode = tpl.mode.to_string();
        scoring_mode = tpl.scoring_mode.to_string();
        min_ts = tpl.min_team_size;
        max_ts = tpl.max_team_size;
        fb_bonus = tpl.first_blood_bonus;
        wp = tpl.wrong_penalty;
        if selected_ids.is_empty() {
            selected_ids = tpl.challenges.iter().map(|s| (*s).to_string()).collect();
        }
    }

    for ch_id in &selected_ids {
        if !state.challenges.contains_key(ch_id) {
            return Err((
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({"detail": format!("Unknown challenge: {ch_id}")})),
            ));
        }
    }

    sqlx::query(&state.q(
        "insert into competitions values(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
    ))
    .bind(&cid)
    .bind(&body.name)
    .bind(&body.description)
    .bind(&body.institution)
    .bind(&body.rules)
    .bind(&mode)
    .bind("draft")
    .bind(&body.start_at)
    .bind(&body.end_at)
    .bind(&body.timezone)
    .bind(&scoring_mode)
    .bind(body.decay)
    .bind(body.min_points)
    .bind(wp)
    .bind(fb_bonus)
    .bind(body.category_bonus)
    .bind(&body.freeze_at)
    .bind(0i64)
    .bind(if body.public_scoreboard { 1i64 } else { 0i64 })
    .bind(if body.spectator_mode { 1i64 } else { 0i64 })
    .bind(if body.rehearsal { 1i64 } else { 0i64 })
    .bind(&body.invite_code)
    .bind(min_ts)
    .bind(max_ts)
    .bind(0i64)
    .bind(if body.allow_multi_team { 1i64 } else { 0i64 })
    .bind(serde_json::to_string(&body.allowed_classifications).unwrap_or_default())
    .bind(&body.template_id)
    .bind(&user.alias)
    .bind(now_iso())
    .execute(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"detail": e.to_string()}))))?;

    for (idx, ch_id) in selected_ids.iter().enumerate() {
        let ch = &state.challenges[ch_id];
        let pts = if ch.points > 0 {
            ch.points
        } else {
            difficulty_points(&ch.difficulty)
        };
        sqlx::query(&state.q(
            "insert into competition_challenges values(?,?,?,?,?,?,?,?,?,?,?)",
        ))
        .bind(&cid)
        .bind(ch_id)
        .bind(&ch.category)
        .bind(pts)
        .bind(body.min_points)
        .bind("")
        .bind(0i64)
        .bind(None::<String>)
        .bind(0i64)
        .bind(0i64)
        .bind(idx as i64)
        .execute(&state.pool)
        .await
        .ok();
    }
    audit_ctf(&state, &cid, &user.alias, "create_competition", &cid, &body.name).await;
    Ok(Json(json!({"id": cid, "status": "draft", "challenges": selected_ids})))
}

pub async fn list_competitions(State(state): State<AppState>) -> Json<Value> {
    let rows = sqlx::query(
        "select id, name, description, institution, mode, status, start_at, end_at, scoring_mode, rehearsal, public_scoreboard, frozen, created_at from competitions order by created_at desc",
    )
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();

    let comps: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": get_str(&r, 0),
                "name": get_str(&r, 1),
                "description": get_str(&r, 2),
                "institution": get_str(&r, 3),
                "mode": get_str(&r, 4),
                "status": get_str(&r, 5),
                "start_at": get_str(&r, 6),
                "end_at": get_str(&r, 7),
                "scoring_mode": get_str(&r, 8),
                "rehearsal": get_i64(&r, 9) != 0,
                "public_scoreboard": get_i64(&r, 10) != 0,
                "frozen": get_i64(&r, 11) != 0,
                "created_at": get_str(&r, 12),
            })
        })
        .collect();
    Json(json!({ "competitions": comps }))
}

#[derive(Deserialize)]
pub struct LifecycleCmd {
    pub action: String,
}

pub async fn lifecycle(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(cid): Path<String>,
    Json(cmd): Json<LifecycleCmd>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await?;
    require_organizer(&user)?;
    let _ = sqlx::query(&state.q("select status from competitions where id=?"))
        .bind(&cid)
        .fetch_optional(&state.pool)
        .await
        .unwrap_or(None)
        .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Not found"}))))?;

    match cmd.action.as_str() {
        "freeze" => {
            sqlx::query(&state.q(
                "update competitions set frozen=1, freeze_at=coalesce(freeze_at, ?) where id=?",
            ))
            .bind(now_iso())
            .bind(&cid)
            .execute(&state.pool)
            .await
            .ok();
        }
        "unfreeze" => {
            sqlx::query(&state.q("update competitions set frozen=0 where id=?"))
                .bind(&cid)
                .execute(&state.pool)
                .await
                .ok();
        }
        "schedule" | "start" | "pause" | "resume" | "end" => {
            let new_status = match cmd.action.as_str() {
                "schedule" => "scheduled",
                "start" | "resume" => "running",
                "pause" => "paused",
                "end" => "ended",
                _ => "draft",
            };
            sqlx::query(&state.q("update competitions set status=? where id=?"))
                .bind(new_status)
                .bind(&cid)
                .execute(&state.pool)
                .await
                .ok();
        }
        _ => {
            return Err((
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({"detail": "Unknown lifecycle action"})),
            ))
        }
    }
    audit_ctf(&state, &cid, &user.alias, &format!("lifecycle:{}", cmd.action), &cid, "").await;
    let updated = sqlx::query(&state.q("select status, frozen from competitions where id=?"))
        .bind(&cid)
        .fetch_one(&state.pool)
        .await
        .unwrap();
    Ok(Json(json!({
        "status": get_str(&updated, 0),
        "frozen": get_i64(&updated, 1) != 0
    })))
}

#[derive(Deserialize)]
pub struct AssignChallenge {
    pub challenge_id: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub points: Option<i64>,
    #[serde(default = "default_min_pts")]
    pub min_points: i64,
    #[serde(default)]
    pub unlock_after: String,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub release_at: Option<String>,
    #[serde(default)]
    pub max_attempts: i64,
    #[serde(default)]
    pub cooldown_sec: i64,
    #[serde(default)]
    pub order_idx: i64,
}

pub async fn assign_challenges(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(cid): Path<String>,
    Json(items): Json<Vec<AssignChallenge>>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await?;
    require_organizer(&user)?;
    for item in &items {
        let ch = state.challenges.get(&item.challenge_id).ok_or_else(|| {
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({"detail": format!("Unknown challenge: {}", item.challenge_id)})),
            )
        })?;
        let pts = item.points.unwrap_or_else(|| {
            if ch.points > 0 { ch.points } else { difficulty_points(&ch.difficulty) }
        });
        sqlx::query(&state.q(
            "insert into competition_challenges values(?,?,?,?,?,?,?,?,?,?,?) on conflict(competition_id, challenge_id) do update set category=excluded.category, points=excluded.points, min_points=excluded.min_points, unlock_after=excluded.unlock_after, hidden=excluded.hidden, release_at=excluded.release_at, max_attempts=excluded.max_attempts, cooldown_sec=excluded.cooldown_sec, order_idx=excluded.order_idx",
        ))
        .bind(&cid)
        .bind(&item.challenge_id)
        .bind(item.category.clone().unwrap_or_else(|| ch.category.clone()))
        .bind(pts)
        .bind(item.min_points)
        .bind(&item.unlock_after)
        .bind(if item.hidden { 1i64 } else { 0i64 })
        .bind(&item.release_at)
        .bind(item.max_attempts)
        .bind(item.cooldown_sec)
        .bind(item.order_idx)
        .execute(&state.pool)
        .await
        .ok();
    }
    Ok(Json(json!({ "assigned": items.len() })))
}

#[derive(Deserialize)]
pub struct RegisterParticipant {
    pub alias: String,
    #[serde(default)]
    pub institution: String,
    #[serde(default)]
    pub invite_code: String,
}

pub async fn register_participant(
    State(state): State<AppState>,
    Path(cid): Path<String>,
    Json(body): Json<RegisterParticipant>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let comp = sqlx::query(&state.q("select invite_code, status from competitions where id=?"))
        .bind(&cid)
        .fetch_optional(&state.pool)
        .await
        .unwrap_or(None)
        .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Competition not found"}))))?;
    let inv = get_str(&comp, 0);
    let status = get_str(&comp, 1);
    if status == "ended" {
        return Err((StatusCode::FORBIDDEN, Json(json!({"detail": "Competition has ended"}))));
    }
    if !inv.is_empty() && !ct_eq(body.invite_code.trim(), &inv) {
        return Err((StatusCode::FORBIDDEN, Json(json!({"detail": "Invalid competition invite code"}))));
    }
    if sqlx::query(&state.q("select 1 from participants where competition_id=? and alias=?"))
        .bind(&cid)
        .bind(&body.alias)
        .fetch_optional(&state.pool)
        .await
        .unwrap_or(None)
        .is_some()
    {
        return Err((StatusCode::CONFLICT, Json(json!({"detail": "Alias already registered"}))));
    }

    let pid = format!("p-{}", &random_token()[..10]);
    let tok = random_token();
    sqlx::query(&state.q("insert into participants values(?,?,?,?,?,?,0,?)"))
        .bind(&pid)
        .bind(&cid)
        .bind(&body.alias)
        .bind(&body.institution)
        .bind("student")
        .bind(digest_token(&tok))
        .bind(now_iso())
        .execute(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"detail": e.to_string()}))))?;

    Ok(Json(json!({
        "participant_id": pid,
        "alias": body.alias,
        "credential": tok
    })))
}

#[derive(Deserialize)]
pub struct TeamCmd {
    pub action: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub institution: String,
    #[serde(default)]
    pub invite_code: String,
    #[serde(default)]
    pub team_id: String,
}

pub async fn manage_team(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(cid): Path<String>,
    Json(cmd): Json<TeamCmd>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await?;
    let comp = sqlx::query(&state.q(
        "select mode, min_team_size, max_team_size, team_lock, allow_multi_team from competitions where id=?",
    ))
    .bind(&cid)
    .fetch_optional(&state.pool)
    .await
    .unwrap_or(None)
    .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Not found"}))))?;

    let max_sz = get_i64(&comp, 2);
    let locked = get_i64(&comp, 3) != 0;
    let allow_multi = get_i64(&comp, 4) != 0;

    if matches!(cmd.action.as_str(), "lock" | "unlock" | "approve") {
        require_organizer(&user)?;
        let q = match cmd.action.as_str() {
            "lock" => "update teams set locked=1 where competition_id=? and id=?",
            "unlock" => "update teams set locked=0 where competition_id=? and id=?",
            _ => "update teams set approved=1 where competition_id=? and id=?",
        };
        sqlx::query(&state.q(q))
            .bind(&cid)
            .bind(&cmd.team_id)
            .execute(&state.pool)
            .await
            .ok();
        return Ok(Json(json!({"ok": true})));
    }

    if user.role != "participant" || user.room_or_comp != cid {
        return Err((StatusCode::FORBIDDEN, Json(json!({"detail": "Participant required"}))));
    }
    if locked {
        return Err((StatusCode::FORBIDDEN, Json(json!({"detail": "Teams locked"}))));
    }
    if !allow_multi
        && sqlx::query(&state.q(
            "select team_id from team_members where competition_id=? and participant_id=?",
        ))
        .bind(&cid)
        .bind(&user.id)
        .fetch_optional(&state.pool)
        .await
        .unwrap_or(None)
        .is_some()
    {
        return Err((StatusCode::CONFLICT, Json(json!({"detail": "Already in a team"}))));
    }

    if cmd.action == "create" {
        let name = cmd.name.trim();
        if name.len() < 2 {
            return Err((StatusCode::UNPROCESSABLE_ENTITY, Json(json!({"detail": "Team name required"}))));
        }
        let tid = format!("t-{}", &random_token()[..8]);
        let inv = random_token()[..8].to_uppercase();
        sqlx::query(&state.q("insert into teams values(?,?,?,?,?,?,1,0,0,?)"))
            .bind(&tid)
            .bind(&cid)
            .bind(name)
            .bind(&cmd.institution)
            .bind(&user.id)
            .bind(&inv)
            .bind(now_iso())
            .execute(&state.pool)
            .await
            .map_err(|_| (StatusCode::CONFLICT, Json(json!({"detail": "Team name exists"}))))?;
        sqlx::query(&state.q("insert into team_members values(?,?,?,?,?)"))
            .bind(&cid)
            .bind(&tid)
            .bind(&user.id)
            .bind("captain")
            .bind(now_iso())
            .execute(&state.pool)
            .await
            .ok();
        return Ok(Json(json!({"team_id": tid, "name": name, "invite_code": inv})));
    }

    let trow = sqlx::query(&state.q(
        "select id, name, locked, disqualified from teams where competition_id=? and invite_code=?",
    ))
    .bind(&cid)
    .bind(cmd.invite_code.trim().to_uppercase())
    .fetch_optional(&state.pool)
    .await
    .unwrap_or(None)
    .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Invalid team invite code"}))))?;

    let tid = get_str(&trow, 0);
    let tname = get_str(&trow, 1);
    if get_i64(&trow, 2) != 0 || get_i64(&trow, 3) != 0 {
        return Err((StatusCode::FORBIDDEN, Json(json!({"detail": "Team locked or disqualified"}))));
    }
    let cnt_row = sqlx::query(&state.q(
        "select count(*) from team_members where competition_id=? and team_id=?",
    ))
    .bind(&cid)
    .bind(&tid)
    .fetch_one(&state.pool)
    .await
    .unwrap();
    if get_i64(&cnt_row, 0) >= max_sz {
        return Err((StatusCode::CONFLICT, Json(json!({"detail": "Team is full"}))));
    }
    sqlx::query(&state.q("insert into team_members values(?,?,?,?,?)"))
        .bind(&cid)
        .bind(&tid)
        .bind(&user.id)
        .bind("member")
        .bind(now_iso())
        .execute(&state.pool)
        .await
        .ok();
    Ok(Json(json!({"team_id": tid, "name": tname, "joined": true})))
}

pub async fn challenge_board(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(cid): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await.ok();
    let comp = sqlx::query(&state.q(
        "select mode, scoring_mode, decay, min_points, status from competitions where id=?",
    ))
    .bind(&cid)
    .fetch_optional(&state.pool)
    .await
    .unwrap_or(None)
    .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Not found"}))))?;

    let mode = get_str(&comp, 0);
    let scoring_mode = get_str(&comp, 1);
    let decay = get_i64(&comp, 2);
    let comp_min = get_i64(&comp, 3);
    let status = get_str(&comp, 4);

    let mut sk = String::new();
    if let Some(ref u) = user {
        if u.role == "participant" && u.room_or_comp == cid {
            if let Ok((s, _)) = solver_key(&state, &cid, &u.id, &mode).await {
                sk = s;
            }
        }
    }

    let solved_set: HashSet<String> = if !sk.is_empty() {
        sqlx::query(&state.q(
            "select challenge_id from solves where competition_id=? and solver_key=?",
        ))
        .bind(&cid)
        .bind(&sk)
        .fetch_all(&state.pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| get_str(&r, 0))
        .collect()
    } else {
        HashSet::new()
    };

    let solve_counts: HashMap<String, i64> = sqlx::query(&state.q(
        "select challenge_id, count(*) from solves where competition_id=? group by challenge_id",
    ))
    .bind(&cid)
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|r| (get_str(&r, 0), get_i64(&r, 1)))
    .collect();

    let rows = sqlx::query(&state.q(
        "select challenge_id, category, points, min_points, unlock_after, hidden from competition_challenges where competition_id=? order by order_idx, challenge_id",
    ))
    .bind(&cid)
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();

    let mut board = Vec::new();
    for r in rows {
        let ch_id = get_str(&r, 0);
        let cat = get_str(&r, 1);
        let pts = get_i64(&r, 2);
        let min_pts = get_i64(&r, 3);
        let unlock_after = get_str(&r, 4);
        let hidden = get_i64(&r, 5) != 0;
        if hidden && user.as_ref().map(|u| u.role == "participant").unwrap_or(true) {
            continue;
        }
        let Some(ch) = state.challenges.get(&ch_id) else {
            continue;
        };
        let solved = solved_set.contains(&ch_id);
        let scount = *solve_counts.get(&ch_id).unwrap_or(&0);
        let cur_pts = if scoring_mode == "dynamic" {
            dynamic_challenge_value(pts, scount, comp_min.max(min_pts), decay)
        } else {
            pts
        };
        let mut pub_ch = sanitize_for_public(ch, solved || status == "ended");
        pub_ch["category"] = Value::String(cat);
        pub_ch["points"] = Value::from(cur_pts);
        pub_ch["solve_count"] = Value::from(scount);
        pub_ch["solved"] = Value::Bool(solved);
        pub_ch["locked"] = Value::Bool(!unlock_after.is_empty() && !solved_set.contains(&unlock_after));
        board.push(pub_ch);
    }

    Ok(Json(json!({ "competition_id": cid, "status": status, "challenges": board })))
}

pub async fn unlock_hint(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((cid, chid, idx)): Path<(String, String, usize)>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await?;
    if user.role != "participant" || user.room_or_comp != cid {
        return Err((StatusCode::FORBIDDEN, Json(json!({"detail": "Participant required"}))));
    }
    let ch = state
        .challenges
        .get(&chid)
        .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Challenge not found"}))))?;
    let hint = ch
        .hints
        .get(idx)
        .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Hint not found"}))))?;

    let comp = sqlx::query(&state.q("select mode, status from competitions where id=?"))
        .bind(&cid)
        .fetch_one(&state.pool)
        .await
        .map_err(|_| (StatusCode::NOT_FOUND, Json(json!({"detail": "Not found"}))))?;
    let mode = get_str(&comp, 0);
    let status = get_str(&comp, 1);
    if status != "running" && status != "paused" {
        return Err((StatusCode::FORBIDDEN, Json(json!({"detail": "Competition not active"}))));
    }
    let (sk, _) = solver_key(&state, &cid, &user.id, &mode).await?;
    sqlx::query(&state.q(
        "insert into hint_unlocks values(?,?,?,?,?,?) on conflict do nothing",
    ))
    .bind(&cid)
    .bind(&chid)
    .bind(&sk)
    .bind(idx as i64)
    .bind(hint.cost)
    .bind(now_iso())
    .execute(&state.pool)
    .await
    .ok();

    Ok(Json(json!({
        "challenge_id": chid,
        "index": idx,
        "cost": hint.cost,
        "text": hint.text
    })))
}

#[derive(Deserialize)]
pub struct SubmitAttempt {
    pub challenge_id: String,
    #[serde(default)]
    pub flag: String,
    #[serde(default = "default_cls")]
    pub classification: String,
    #[serde(default)]
    pub evidence: HashMap<String, Value>,
}

fn default_cls() -> String {
    "server_verified".into()
}

pub async fn submit_flag(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(cid): Path<String>,
    Json(body): Json<SubmitAttempt>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await?;
    if user.role != "participant" || user.room_or_comp != cid {
        return Err((StatusCode::FORBIDDEN, Json(json!({"detail": "Participant required"}))));
    }
    if user.disqualified {
        return Err((StatusCode::FORBIDDEN, Json(json!({"detail": "Disqualified"}))));
    }
    let ch = state
        .challenges
        .get(&body.challenge_id)
        .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Challenge not found"}))))?;

    let comp = sqlx::query(&state.q(
        "select mode, status, start_at, end_at, scoring_mode, decay, min_points, allowed_classifications from competitions where id=?",
    ))
    .bind(&cid)
    .fetch_optional(&state.pool)
    .await
    .unwrap_or(None)
    .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Not found"}))))?;

    let mode = get_str(&comp, 0);
    let status = get_str(&comp, 1);
    let scoring_mode = get_str(&comp, 4);
    let decay = get_i64(&comp, 5);
    let comp_min = get_i64(&comp, 6);
    let allowed_cls: Vec<String> = serde_json::from_str(&get_str(&comp, 7)).unwrap_or_default();

    if status != "running" {
        return Err((StatusCode::FORBIDDEN, Json(json!({"detail": format!("Competition is {status}")}))));
    }
    if !allowed_cls.contains(&body.classification) {
        return Err((StatusCode::FORBIDDEN, Json(json!({"detail": "Classification not allowed"}))));
    }

    let (sk, team_id) = solver_key(&state, &cid, &user.id, &mode).await?;
    let cc = sqlx::query(&state.q(
        "select points, min_points from competition_challenges where competition_id=? and challenge_id=?",
    ))
    .bind(&cid)
    .bind(&body.challenge_id)
    .fetch_optional(&state.pool)
    .await
    .unwrap_or(None)
    .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Challenge not in competition"}))))?;

    let base_pts = get_i64(&cc, 0);
    let ch_min = get_i64(&cc, 1);

    if sqlx::query(&state.q(
        "select 1 from solves where competition_id=? and challenge_id=? and solver_key=?",
    ))
    .bind(&cid)
    .bind(&body.challenge_id)
    .bind(&sk)
    .fetch_optional(&state.pool)
    .await
    .unwrap_or(None)
    .is_some()
    {
        return Ok(Json(json!({
            "accepted": true,
            "duplicate": true,
            "points_awarded": 0,
            "is_first_blood": false,
            "feedback": "Challenge already solved. Duplicate submissions award 0 points."
        })));
    }

    let (accepted, feedback) = if !body.flag.trim().is_empty() {
        let (ok, reason) = verify_flag_submission(
            &body.flag,
            &cid,
            &body.challenge_id,
            &sk,
            &ch.flag_mechanism,
            &ch.assessment.static_flag,
            &allowed_cls,
        );
        (
            ok,
            if ok {
                "Flag accepted!".to_string()
            } else {
                format!("Flag rejected ({reason}).")
            },
        )
    } else if !body.evidence.is_empty() && !ch.assessment.expected_evidence.is_empty() {
        let ok = ch
            .assessment
            .expected_evidence
            .iter()
            .all(|(k, v)| body.evidence.get(k) == Some(v));
        (
            ok,
            if ok {
                "Evidence verified".to_string()
            } else {
                "Evidence verification failed".to_string()
            },
        )
    } else {
        (false, "Incorrect flag or incomplete evidence.".to_string())
    };

    let cur_ts = now_iso();
    let mut is_fb = false;
    let mut awarded = 0i64;

    if accepted {
        let prior_row = sqlx::query(&state.q(
            "select count(*) from solves where competition_id=? and challenge_id=?",
        ))
        .bind(&cid)
        .bind(&body.challenge_id)
        .fetch_one(&state.pool)
        .await
        .unwrap();
        let prior = get_i64(&prior_row, 0);
        is_fb = prior == 0;
        awarded = if scoring_mode == "dynamic" {
            dynamic_challenge_value(base_pts, prior + 1, comp_min.max(ch_min), decay)
        } else {
            base_pts
        };
        let res = sqlx::query(&state.q(
            "insert into solves values(?,?,?,?,?,?,?,?) on conflict do nothing",
        ))
        .bind(&cid)
        .bind(&body.challenge_id)
        .bind(&sk)
        .bind(&user.id)
        .bind(&team_id)
        .bind(awarded)
        .bind(if is_fb { 1i64 } else { 0i64 })
        .bind(&cur_ts)
        .execute(&state.pool)
        .await
        .unwrap();
        if res.rows_affected() == 0 {
            return Ok(Json(json!({
                "accepted": true,
                "duplicate": true,
                "points_awarded": 0,
                "is_first_blood": false,
                "feedback": "Challenge already solved."
            })));
        }
    }

    let flag_hash = if !body.flag.trim().is_empty() {
        digest_token(body.flag.trim())
    } else {
        "evidence".to_string()
    };
    sqlx::query(&state.q("insert into submissions values(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)"))
        .bind(Uuid::new_v4().to_string())
        .bind(&cid)
        .bind(&body.challenge_id)
        .bind(&ch.version)
        .bind(&user.id)
        .bind(&team_id)
        .bind(&sk)
        .bind(flag_hash)
        .bind(if accepted { 1i64 } else { 0i64 })
        .bind(if is_fb { 1i64 } else { 0i64 })
        .bind(awarded)
        .bind(&body.classification)
        .bind(serde_json::to_string(&body.evidence).unwrap_or_default())
        .bind(&feedback)
        .bind(&cur_ts)
        .execute(&state.pool)
        .await
        .ok();

    Ok(Json(json!({
        "accepted": accepted,
        "duplicate": false,
        "points_awarded": awarded,
        "is_first_blood": is_fb,
        "feedback": feedback,
        "explanation": if accepted { ch.assessment.explanation.clone() } else { String::new() }
    })))
}

async fn compute_sb(state: &AppState, cid: &str, include_frozen: bool) -> Vec<ScoreRow> {
    let Ok(Some(comp)) = sqlx::query(&state.q(
        "select mode, scoring_mode, decay, min_points, wrong_penalty, first_blood_bonus, category_bonus, freeze_at, frozen from competitions where id=?",
    ))
    .bind(cid)
    .fetch_optional(&state.pool)
    .await else {
        return vec![];
    };

    let mode = get_str(&comp, 0);
    let scoring_mode = get_str(&comp, 1);
    let decay = get_i64(&comp, 2);
    let min_points = get_i64(&comp, 3);
    let wrong_penalty = get_i64(&comp, 4);
    let fb_bonus = get_i64(&comp, 5);
    let cat_bonus = get_i64(&comp, 6);
    let freeze_at = get_str(&comp, 7);
    let frozen = get_i64(&comp, 8) != 0;
    let cutoff = if !include_frozen && frozen && !freeze_at.is_empty() {
        Some(freeze_at)
    } else {
        None
    };

    let ch_rows = sqlx::query(&state.q(
        "select challenge_id, category, points, min_points from competition_challenges where competition_id=?",
    ))
    .bind(cid)
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();

    let mut ch_cfg = HashMap::new();
    let mut cat_totals: HashMap<String, i64> = HashMap::new();
    for r in ch_rows {
        let ch_id = get_str(&r, 0);
        let cat = get_str(&r, 1);
        let pts = get_i64(&r, 2);
        let mpts = get_i64(&r, 3);
        *cat_totals.entry(cat.clone()).or_default() += 1;
        ch_cfg.insert(ch_id, (cat, pts, mpts));
    }

    let mut entities: HashMap<String, (String, String)> = HashMap::new();
    if mode == "team" {
        for r in sqlx::query(&state.q(
            "select id, name, institution, disqualified from teams where competition_id=?",
        ))
        .bind(cid)
        .fetch_all(&state.pool)
        .await
        .unwrap_or_default()
        {
            if get_i64(&r, 3) == 0 {
                entities.insert(get_str(&r, 0), (get_str(&r, 1), get_str(&r, 2)));
            }
        }
    } else {
        for r in sqlx::query(&state.q(
            "select id, alias, institution, disqualified from participants where competition_id=? and role='student'",
        ))
        .bind(cid)
        .fetch_all(&state.pool)
        .await
        .unwrap_or_default()
        {
            if get_i64(&r, 3) == 0 {
                entities.insert(get_str(&r, 0), (get_str(&r, 1), get_str(&r, 2)));
            }
        }
    }

    let solves = sqlx::query(&state.q(
        "select challenge_id, solver_key, points, is_first_blood, solved_at from solves where competition_id=?",
    ))
    .bind(cid)
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();

    let mut solve_counts: HashMap<String, i64> = HashMap::new();
    for r in &solves {
        let solved_at = get_str(r, 4);
        if let Some(ref cut) = cutoff {
            if solved_at > *cut {
                continue;
            }
        }
        let sk = get_str(r, 1);
        if entities.contains_key(&sk) {
            *solve_counts.entry(get_str(r, 0)).or_default() += 1;
        }
    }

    let mut cur_val: HashMap<String, i64> = HashMap::new();
    for (ch_id, (_, pts, mpts)) in &ch_cfg {
        let val = if scoring_mode == "dynamic" {
            dynamic_challenge_value(*pts, *solve_counts.get(ch_id).unwrap_or(&0), min_points.max(*mpts), decay)
        } else {
            *pts
        };
        cur_val.insert(ch_id.clone(), val);
    }

    struct Stat {
        base: i64,
        solves: i64,
        first_bloods: i64,
        fb_bonus: i64,
        hints: i64,
        wrong: i64,
        adjustments: i64,
        last_solve_at: String,
        categories: HashMap<String, i64>,
    }

    let mut stats: HashMap<String, Stat> = entities
        .keys()
        .map(|sk| {
            (
                sk.clone(),
                Stat {
                    base: 0,
                    solves: 0,
                    first_bloods: 0,
                    fb_bonus: 0,
                    hints: 0,
                    wrong: 0,
                    adjustments: 0,
                    last_solve_at: String::new(),
                    categories: HashMap::new(),
                },
            )
        })
        .collect();

    for r in &solves {
        let solved_at = get_str(r, 4);
        if let Some(ref cut) = cutoff {
            if solved_at > *cut {
                continue;
            }
        }
        let ch_id = get_str(r, 0);
        let sk = get_str(r, 1);
        let fixed_pts = get_i64(r, 2);
        let is_fb = get_i64(r, 3) != 0;
        if let Some(st) = stats.get_mut(&sk) {
            let pts = if scoring_mode == "dynamic" {
                *cur_val.get(&ch_id).unwrap_or(&fixed_pts)
            } else {
                fixed_pts
            };
            st.base += pts;
            st.solves += 1;
            if is_fb {
                st.first_bloods += 1;
                st.fb_bonus += fb_bonus;
            }
            if solved_at > st.last_solve_at {
                st.last_solve_at = solved_at;
            }
            if let Some((cat, _, _)) = ch_cfg.get(&ch_id) {
                *st.categories.entry(cat.clone()).or_default() += 1;
            }
        }
    }

    for r in sqlx::query(&state.q(
        "select solver_key, cost, unlocked_at from hint_unlocks where competition_id=?",
    ))
    .bind(cid)
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default()
    {
        if let Some(ref cut) = cutoff {
            if get_str(&r, 2) > *cut {
                continue;
            }
        }
        if let Some(st) = stats.get_mut(&get_str(&r, 0)) {
            st.hints += get_i64(&r, 1);
        }
    }

    if wrong_penalty > 0 {
        for r in sqlx::query(&state.q(
            "select solver_key, created_at from submissions where competition_id=? and accepted=0",
        ))
        .bind(cid)
        .fetch_all(&state.pool)
        .await
        .unwrap_or_default()
        {
            if let Some(ref cut) = cutoff {
                if get_str(&r, 1) > *cut {
                    continue;
                }
            }
            if let Some(st) = stats.get_mut(&get_str(&r, 0)) {
                st.wrong += wrong_penalty;
            }
        }
    }

    for r in sqlx::query(&state.q(
        "select solver_key, delta, created_at from score_adjustments where competition_id=?",
    ))
    .bind(cid)
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default()
    {
        if let Some(ref cut) = cutoff {
            if get_str(&r, 2) > *cut {
                continue;
            }
        }
        if let Some(st) = stats.get_mut(&get_str(&r, 0)) {
            st.adjustments += get_i64(&r, 1);
        }
    }

    let mut rows: Vec<ScoreRow> = stats
        .into_iter()
        .map(|(sk, st)| {
            let mut cb = 0;
            if cat_bonus > 0 {
                for (cat, tot) in &cat_totals {
                    if *tot > 0 && *st.categories.get(cat).unwrap_or(&0) >= *tot {
                        cb += cat_bonus;
                    }
                }
            }
            let total = (st.base + st.fb_bonus + cb - st.hints - st.wrong + st.adjustments).max(0);
            let (name, inst) = entities.get(&sk).cloned().unwrap_or_default();
            ScoreRow {
                rank: 0,
                solver_key: sk,
                display_name: name,
                institution: inst,
                score: total,
                solves: st.solves,
                first_bloods: st.first_bloods,
                hint_penalties: st.hints,
                wrong_penalties: st.wrong,
                adjustments: st.adjustments,
                category_bonus: cb,
                last_solve_at: st.last_solve_at,
                category_counts: st.categories,
            }
        })
        .collect();

    rows.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| {
                let ta = if a.last_solve_at.is_empty() { "~" } else { &a.last_solve_at };
                let tb = if b.last_solve_at.is_empty() { "~" } else { &b.last_solve_at };
                ta.cmp(tb)
            })
            .then_with(|| a.solver_key.cmp(&b.solver_key))
    });
    for (i, r) in rows.iter_mut().enumerate() {
        r.rank = i + 1;
    }
    rows
}

#[derive(Deserialize)]
pub struct SbQuery {
    #[serde(default)]
    pub anonymous: bool,
}

pub async fn get_scoreboard(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(cid): Path<String>,
    Query(q): Query<SbQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await.ok();
    let is_org = user
        .as_ref()
        .map(|u| u.role == "administrator" || u.role == "instructor")
        .unwrap_or(false);
    let comp = sqlx::query(&state.q(
        "select name, status, frozen, freeze_at, public_scoreboard from competitions where id=?",
    ))
    .bind(&cid)
    .fetch_optional(&state.pool)
    .await
    .unwrap_or(None)
    .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Not found"}))))?;

    if get_i64(&comp, 4) == 0 && user.is_none() {
        return Err((StatusCode::FORBIDDEN, Json(json!({"detail": "Scoreboard is private"}))));
    }
    let mut rows = compute_sb(&state, &cid, is_org).await;
    if q.anonymous && !is_org {
        for r in &mut rows {
            r.display_name = format!("Competitor #{}", r.rank);
            r.institution.clear();
        }
    }
    Ok(Json(json!({
        "competition_id": cid,
        "name": get_str(&comp, 0),
        "status": get_str(&comp, 1),
        "frozen": get_i64(&comp, 2) != 0,
        "freeze_at": get_str(&comp, 3),
        "scoreboard": rows
    })))
}

pub async fn sse_events(
    State(state): State<AppState>,
    Path(cid): Path<String>,
) -> Sse<impl tokio_stream::Stream<Item = Result<SseEvent, Infallible>>> {
    let stream = tokio_stream::wrappers::IntervalStream::new(tokio::time::interval(Duration::from_secs(3)))
        .then(move |_| {
            let st = state.clone();
            let c = cid.clone();
            async move {
                let sb = compute_sb(&st, &c, false).await;
                let payload = json!({ "scoreboard": &sb[..sb.len().min(25)], "ts": now_iso() });
                Ok::<_, Infallible>(SseEvent::default().data(payload.to_string()))
            }
        });
    Sse::new(stream)
}

#[derive(Deserialize)]
pub struct ExportQuery {
    #[serde(default = "default_csv")]
    pub format: String,
}
fn default_csv() -> String { "csv".into() }

pub async fn export_results(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(cid): Path<String>,
    Query(q): Query<ExportQuery>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await?;
    require_organizer(&user)?;
    let sb = compute_sb(&state, &cid, true).await;
    if q.format == "json" {
        return Ok((
            [(header::CONTENT_TYPE, "application/json")],
            json!({ "competition_id": cid, "scoreboard": sb }).to_string(),
        ));
    }
    let mut wtr = csv::Writer::from_writer(vec![]);
    let _ = wtr.write_record(["Rank", "SolverKey", "Name", "Institution", "Score", "Solves", "FirstBloods", "LastSolveUTC"]);
    for r in sb {
        let _ = wtr.write_record([
            r.rank.to_string(),
            r.solver_key,
            r.display_name,
            r.institution,
            r.score.to_string(),
            r.solves.to_string(),
            r.first_bloods.to_string(),
            r.last_solve_at,
        ]);
    }
    let body = String::from_utf8(wtr.into_inner().unwrap_or_default()).unwrap_or_default();
    Ok(([(header::CONTENT_TYPE, "text/csv")], body))
}

#[derive(Deserialize)]
pub struct IssueCertCmd {
    pub solver_key: String,
    pub cert_type: String,
    pub recipient: String,
    #[serde(default = "default_inst")]
    pub institution: String,
    pub achievement: String,
    #[serde(default = "default_cls")]
    pub verification_tier: String,
}

pub async fn issue_ctf_cert(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(cid): Path<String>,
    Json(body): Json<IssueCertCmd>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await?;
    require_organizer(&user)?;
    let uid = Uuid::new_v4().to_string();
    sqlx::query(&state.q("insert into ctf_certificates values(?,?,?,?,?,?,?,?,?,1)"))
        .bind(&uid)
        .bind(&cid)
        .bind(&body.solver_key)
        .bind(&body.cert_type)
        .bind(&body.recipient)
        .bind(&body.institution)
        .bind(&body.achievement)
        .bind(&body.verification_tier)
        .bind(now_iso())
        .execute(&state.pool)
        .await
        .ok();
    audit_ctf(&state, &cid, &user.alias, "issue_certificate", &uid, &body.recipient).await;
    Ok(Json(json!({
        "uid": uid,
        "verify_url": format!("/ctf/verify/{uid}"),
        "pdf_url": format!("/ctf/certificates/{uid}/pdf")
    })))
}

pub async fn download_cert_pdf(
    State(state): State<AppState>,
    Path(uid): Path<String>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let row = sqlx::query(&state.q(
        "select uid, recipient, institution, cert_type, achievement, stamp, verification_tier from ctf_certificates where uid=? and valid=1",
    ))
    .bind(&uid)
    .fetch_optional(&state.pool)
    .await
    .unwrap_or(None)
    .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Certificate not found"}))))?;

    let pdf = render_certificate_pdf(
        &get_str(&row, 0),
        &get_str(&row, 1),
        &get_str(&row, 2),
        &get_str(&row, 3),
        &get_str(&row, 4),
        &get_str(&row, 5),
        &get_str(&row, 6),
        &format!("/ctf/verify/{uid}"),
    );
    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"droidlab-cert-{}.pdf\"", &uid[..8.min(uid.len())]),
            ),
        ],
        pdf,
    ))
}

pub async fn verify_ctf_cert(
    State(state): State<AppState>,
    Path(uid): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let row = sqlx::query(&state.q(
        "select uid, competition_id, cert_type, recipient, institution, achievement, verification_tier, stamp, valid from ctf_certificates where uid=?",
    ))
    .bind(&uid)
    .fetch_optional(&state.pool)
    .await
    .unwrap_or(None)
    .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Not found"}))))?;
    if get_i64(&row, 8) == 0 {
        return Err((StatusCode::NOT_FOUND, Json(json!({"detail": "Revoked"}))));
    }
    Ok(Json(json!({
        "uid": get_str(&row, 0),
        "competition_id": get_str(&row, 1),
        "cert_type": get_str(&row, 2),
        "recipient": get_str(&row, 3),
        "institution": get_str(&row, 4),
        "achievement": get_str(&row, 5),
        "verification_tier": get_str(&row, 6),
        "issued_at": get_str(&row, 7),
        "valid": true
    })))
}

pub async fn revoke_ctf_cert(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(uid): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await?;
    require_organizer(&user)?;
    sqlx::query(&state.q("update ctf_certificates set valid=0 where uid=?"))
        .bind(&uid)
        .execute(&state.pool)
        .await
        .ok();
    Ok(Json(json!({"uid": uid, "valid": false})))
}

pub fn ctf_router() -> Router<AppState> {
    Router::new()
        .route("/ctf/templates", get(list_templates))
        .route("/ctf/challenges", get(list_public_challenges))
        .route("/ctf/competitions", get(list_competitions).post(create_competition))
        .route("/ctf/competitions/{cid}/lifecycle", post(lifecycle))
        .route("/ctf/competitions/{cid}/challenges", post(assign_challenges))
        .route("/ctf/competitions/{cid}/register", post(register_participant))
        .route("/ctf/competitions/{cid}/teams", post(manage_team))
        .route("/ctf/competitions/{cid}/board", get(challenge_board))
        .route("/ctf/competitions/{cid}/hints/{chid}/{idx}", post(unlock_hint))
        .route("/ctf/competitions/{cid}/submit", post(submit_flag))
        .route("/ctf/competitions/{cid}/scoreboard", get(get_scoreboard))
        .route("/ctf/competitions/{cid}/events", get(sse_events))
        .route("/ctf/competitions/{cid}/export", get(export_results))
        .route("/ctf/competitions/{cid}/certificates", post(issue_ctf_cert))
        .route("/ctf/certificates/{uid}/pdf", get(download_cert_pdf))
        .route("/ctf/verify/{uid}", get(verify_ctf_cert))
        .route("/ctf/certificates/{uid}/revoke", post(revoke_ctf_cert))
}
