use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse},
    Json,
};
use droidlab_core::flags::{ct_eq, digest_token};
use droidlab_core::labs::Lab;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::AnyPool;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;

use crate::db::{adapt_sql, get_i64, get_str, now_iso};

#[derive(Clone)]
pub struct AppState {
    pub pool: AnyPool,
    pub is_pg: bool,
    pub root: PathBuf,
    pub labs: Arc<HashMap<String, Lab>>,
    pub challenges: Arc<HashMap<String, droidlab_core::challenges::Challenge>>,
}

impl AppState {
    pub fn q(&self, sql: &str) -> String {
        adapt_sql(sql, self.is_pg)
    }
}

#[derive(Clone, Debug)]
pub struct AuthUser {
    pub role: String,
    pub room_or_comp: String,
    pub alias: String,
    pub id: String,
    pub disqualified: bool,
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    let v = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    v.strip_prefix("Bearer ").map(|s| s.to_string())
}

pub async fn authenticate(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<AuthUser, (StatusCode, Json<Value>)> {
    let key = bearer(headers)
        .ok_or_else(|| (StatusCode::UNAUTHORIZED, Json(json!({"detail": "Missing token"}))))?;
    let secret = std::env::var("ADMIN_TOKEN").unwrap_or_default();
    if secret.len() >= 32 && ct_eq(&digest_token(&key), &digest_token(&secret)) {
        return Ok(AuthUser {
            role: "administrator".into(),
            room_or_comp: String::new(),
            alias: "admin".into(),
            id: "admin".into(),
            disqualified: false,
        });
    }
    let h = digest_token(&key);
    if let Ok(Some(row)) = sqlx::query(&state.q("select role, room, alias from members where token=?"))
        .bind(&h)
        .fetch_optional(&state.pool)
        .await
    {
        return Ok(AuthUser {
            role: get_str(&row, 0),
            room_or_comp: get_str(&row, 1),
            alias: get_str(&row, 2),
            id: get_str(&row, 2),
            disqualified: false,
        });
    }
    if let Ok(Some(row)) = sqlx::query(
        &state.q("select id, competition_id, alias, disqualified from participants where token_hash=?"),
    )
    .bind(&h)
    .fetch_optional(&state.pool)
    .await
    {
        return Ok(AuthUser {
            role: "participant".into(),
            id: get_str(&row, 0),
            room_or_comp: get_str(&row, 1),
            alias: get_str(&row, 2),
            disqualified: get_i64(&row, 3) != 0,
        });
    }
    Err((StatusCode::UNAUTHORIZED, Json(json!({"detail": "Invalid token"}))))
}

pub fn random_token() -> String {
    let mut b = [0u8; 24];
    rand::rng().fill_bytes(&mut b);
    hex::encode(b)
}

pub async fn index(State(state): State<AppState>) -> impl IntoResponse {
    let html = std::fs::read_to_string(state.root.join("apps/server/index.html"))
        .unwrap_or_else(|_| "<h1>DroidLab Server</h1>".to_string());
    Html(html)
}

pub async fn overview(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await?;
    if user.role == "student" {
        let assignments = sqlx::query(&state.q("select lab,due,notes from assignments where room=?"))
            .bind(&user.room_or_comp)
            .fetch_all(&state.pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|r| json!([get_str(&r, 0), get_str(&r, 1), get_str(&r, 2)]))
            .collect::<Vec<_>>();
        let reviews = sqlx::query(
            &state.q("select lab,score,notes from reviews where room=? and alias=?"),
        )
        .bind(&user.room_or_comp)
        .bind(&user.alias)
        .fetch_all(&state.pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| json!([get_str(&r, 0), get_i64(&r, 1), get_str(&r, 2)]))
        .collect::<Vec<_>>();
        let certs = sqlx::query(
            &state.q("select uid,scope,stamp from certificates where room=? and alias=? and valid=1"),
        )
        .bind(&user.room_or_comp)
        .bind(&user.alias)
        .fetch_all(&state.pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| json!([get_str(&r, 0), get_str(&r, 1), get_str(&r, 2)]))
        .collect::<Vec<_>>();
        return Ok(Json(json!({
            "assignments": assignments,
            "reviews": reviews,
            "certificates": certs
        })));
    }
    let rooms = if user.role == "administrator" {
        sqlx::query("select distinct room from members order by room")
            .fetch_all(&state.pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|r| get_str(&r, 0))
            .collect::<Vec<_>>()
    } else {
        vec![user.room_or_comp]
    };
    let courses: HashMap<String, String> = state
        .labs
        .iter()
        .map(|(k, v)| (k.clone(), format!("{} / {}", v.module, v.title)))
        .collect();
    let version = state
        .labs
        .get("LAB-001")
        .map(|l| l.version.clone())
        .unwrap_or_else(|| "1.0".into());
    Ok(Json(json!({
        "role": user.role,
        "rooms": rooms,
        "institution": std::env::var("INSTITUTION").unwrap_or_else(|_| "DroidLab".into()),
        "courses": courses,
        "version": version,
        "health": "Database online (Rust)"
    })))
}

#[derive(Deserialize, Serialize)]
pub struct ManageCmd {
    pub action: String,
    pub room: String,
    #[serde(default)]
    pub alias: String,
    #[serde(default)]
    pub lab: String,
    #[serde(default)]
    pub due: Option<String>,
    #[serde(default)]
    pub score: i64,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub certificate: String,
}

fn scope_check(user: &AuthUser, room: &str) -> Result<(), (StatusCode, Json<Value>)> {
    if user.role != "administrator" && (user.role != "instructor" || user.room_or_comp != room) {
        return Err((StatusCode::FORBIDDEN, Json(json!({"detail": "Forbidden"}))));
    }
    Ok(())
}

pub async fn manage(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(c): Json<ManageCmd>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await?;
    scope_check(&user, &c.room)?;

    let members: HashMap<String, String> = sqlx::query(&state.q("select alias,role from members where room=?"))
        .bind(&c.room)
        .fetch_all(&state.pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| (get_str(&r, 0), get_str(&r, 1)))
        .collect();

    if c.action == "create" {
        if user.role != "administrator" {
            return Err((StatusCode::FORBIDDEN, Json(json!({"detail": "Admin only"}))));
        }
        if !members.is_empty() {
            return Err((StatusCode::UNPROCESSABLE_ENTITY, Json(json!({"detail": "Room exists"}))));
        }
    } else if members.is_empty() {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, Json(json!({"detail": "Unknown room"}))));
    }

    let mut resp = json!({});
    match c.action.as_str() {
        "create" | "enroll" => {
            if c.alias.is_empty() || members.contains_key(&c.alias) {
                return Err((StatusCode::UNPROCESSABLE_ENTITY, Json(json!({"detail": "Invalid alias"}))));
            }
            let tok = random_token();
            let role = if c.action == "create" { "instructor" } else { "student" };
            sqlx::query(&state.q("insert into members values(?,?,?,?)"))
                .bind(digest_token(&tok))
                .bind(role)
                .bind(&c.room)
                .bind(&c.alias)
                .execute(&state.pool)
                .await
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"detail": e.to_string()}))))?;
            resp["credential"] = Value::String(tok);
        }
        "revoke" => {
            sqlx::query(&state.q("update members set token=? where room=? and alias=?"))
                .bind(digest_token(&random_token()))
                .bind(&c.room)
                .bind(&c.alias)
                .execute(&state.pool)
                .await
                .ok();
        }
        "assign" | "module" | "withdraw" => {
            let lab = state
                .labs
                .get(&c.lab)
                .ok_or_else(|| (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({"detail": "Unknown lab"}))))?;
            let targets: Vec<String> = if c.action == "module" {
                state
                    .labs
                    .iter()
                    .filter(|(_, v)| v.module == lab.module)
                    .map(|(k, _)| k.clone())
                    .collect()
            } else {
                vec![c.lab.clone()]
            };
            for t in targets {
                sqlx::query(&state.q("delete from assignments where room=? and lab=?"))
                    .bind(&c.room)
                    .bind(&t)
                    .execute(&state.pool)
                    .await
                    .ok();
                if c.action != "withdraw" {
                    let due = c.due.clone().unwrap_or_default();
                    sqlx::query(&state.q("insert into assignments values(?,?,?,?)"))
                        .bind(&c.room)
                        .bind(&t)
                        .bind(due)
                        .bind(&c.notes)
                        .execute(&state.pool)
                        .await
                        .ok();
                }
            }
        }
        "grade" => {
            sqlx::query(&state.q(
                "insert into reviews values(?,?,?,?,?) on conflict(room,alias,lab) do update set score=excluded.score,notes=excluded.notes",
            ))
            .bind(&c.room)
            .bind(&c.alias)
            .bind(&c.lab)
            .bind(c.score)
            .bind(&c.notes)
            .execute(&state.pool)
            .await
            .ok();
        }
        "issue" => {
            let lab = state
                .labs
                .get(&c.lab)
                .ok_or_else(|| (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({"detail": "Unknown lab"}))))?;
            let needed: HashSet<String> = state
                .labs
                .iter()
                .filter(|(_, v)| v.module == lab.module)
                .map(|(k, _)| k.clone())
                .collect();
            let approved: HashSet<String> = sqlx::query(&state.q(
                "select lab from reviews where room=? and alias=? and score=100",
            ))
            .bind(&c.room)
            .bind(&c.alias)
            .fetch_all(&state.pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|r| get_str(&r, 0))
            .collect();
            if !needed.is_subset(&approved) {
                return Err((StatusCode::UNPROCESSABLE_ENTITY, Json(json!({"detail": "Module incomplete"}))));
            }
            let uid = Uuid::new_v4().to_string();
            sqlx::query(&state.q("insert into certificates values(?,?,?,?,?,1)"))
                .bind(&uid)
                .bind(&c.room)
                .bind(&c.alias)
                .bind(&lab.module)
                .bind(now_iso())
                .execute(&state.pool)
                .await
                .ok();
            resp["id"] = Value::String(uid);
        }
        "invalidate" => {
            sqlx::query(&state.q("update certificates set valid=0 where room=? and uid=?"))
                .bind(&c.room)
                .bind(&c.certificate)
                .execute(&state.pool)
                .await
                .ok();
        }
        _ => {
            return Err((StatusCode::UNPROCESSABLE_ENTITY, Json(json!({"detail": "Unknown action"}))));
        }
    }

    sqlx::query(&state.q("insert into audit values(?,?,?,?,?)"))
        .bind(&c.room)
        .bind(&user.alias)
        .bind(&c.action)
        .bind(serde_json::to_string(&c).unwrap_or_default())
        .bind(now_iso())
        .execute(&state.pool)
        .await
        .ok();

    Ok(Json(resp))
}

#[derive(Deserialize)]
pub struct SyncEvent {
    pub uid: String,
    pub lab: String,
    pub score: i64,
    pub mode: String,
    #[serde(default)]
    pub report: String,
}

pub async fn sync_events(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(events): Json<Vec<SyncEvent>>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await?;
    if user.role != "student" {
        return Err((StatusCode::FORBIDDEN, Json(json!({"detail": "Student only"}))));
    }
    if events.len() > 200 {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, Json(json!({"detail": "Max 200 events"}))));
    }
    for e in &events {
        if !state.labs.contains_key(&e.lab) {
            return Err((StatusCode::UNPROCESSABLE_ENTITY, Json(json!({"detail": "Invalid lab"}))));
        }
        sqlx::query(&state.q(
            "insert into events values(?,?,?,?,?,?,?,?) on conflict(uid) do nothing",
        ))
        .bind(&e.uid)
        .bind(&user.room_or_comp)
        .bind(&user.alias)
        .bind(&e.lab)
        .bind(e.score)
        .bind(&e.mode)
        .bind(&e.report)
        .bind(now_iso())
        .execute(&state.pool)
        .await
        .ok();
    }
    Ok(Json(json!({"accepted": events.len()})))
}

#[derive(Deserialize)]
pub struct RoomQuery {
    pub room: String,
}

pub async fn report(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<RoomQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await?;
    scope_check(&user, &q.room)?;
    let events = sqlx::query(&state.q(
        "select alias,lab,score,source,report,stamp from events where room=?",
    ))
    .bind(&q.room)
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|r| json!([get_str(&r, 0), get_str(&r, 1), get_i64(&r, 2), get_str(&r, 3), get_str(&r, 4), get_str(&r, 5)]))
    .collect::<Vec<_>>();
    Ok(Json(json!({ "events": events })))
}

pub async fn export_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<RoomQuery>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let user = authenticate(&state, &headers).await?;
    scope_check(&user, &q.room)?;
    let rows = sqlx::query(&state.q(
        "select alias,lab,score,source,stamp from events where room=?",
    ))
    .bind(&q.room)
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();

    let mut wtr = csv::Writer::from_writer(vec![]);
    let _ = wtr.write_record(["Student", "Lab", "Score", "Local source", "Received"]);
    for r in rows {
        let _ = wtr.write_record([
            get_str(&r, 0),
            get_str(&r, 1),
            get_i64(&r, 2).to_string(),
            get_str(&r, 3),
            get_str(&r, 4),
        ]);
    }
    let body = String::from_utf8(wtr.into_inner().unwrap_or_default()).unwrap_or_default();
    Ok(([(header::CONTENT_TYPE, "text/csv")], body))
}

pub async fn verify_cert(
    State(state): State<AppState>,
    Path(uid): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let row = sqlx::query(&state.q(
        "select scope,stamp from certificates where uid=? and valid=1",
    ))
    .bind(&uid)
    .fetch_optional(&state.pool)
    .await
    .unwrap_or(None)
    .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Not found"}))))?;

    Ok(Json(json!({
        "module": get_str(&row, 0),
        "issued": get_str(&row, 1),
        "type": "Instructor-reviewed course completion"
    })))
}
