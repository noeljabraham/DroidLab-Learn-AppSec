mod device;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Request, State,
    },
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use droidlab_core::flags::ct_eq;
use droidlab_core::labs::{load_labs_map, Lab};
use rand::RngCore;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::sqlite::SqlitePoolOptions;
use sqlx::{Row, SqlitePool};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;
use tower_http::services::ServeDir;
use uuid::Uuid;

use crate::device::DeviceEnv;

const ORIGIN: &str = "http://127.0.0.1:8765";
const HOST: &str = "127.0.0.1:8765";

#[derive(Clone)]
struct CompanionState {
    pool: SqlitePool,
    token: String,
    labs: Arc<HashMap<String, Lab>>,
    device: Arc<Mutex<DeviceEnv>>,
}

async fn boundary(
    State(state): State<CompanionState>,
    req: Request,
    next: Next,
) -> Response {
    let host_ok = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        == Some(HOST);
    let origin = req
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .unwrap_or(ORIGIN);
    if !host_ok || origin != ORIGIN {
        return StatusCode::FORBIDDEN.into_response();
    }
    if req.uri().path().starts_with("/api/") {
        let auth = req
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let expected = format!("Bearer {}", state.token);
        if req.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok()) != Some(ORIGIN)
            || !ct_eq(auth, &expected)
        {
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert("X-Frame-Options", HeaderValue::from_static("DENY"));
    h.insert("Referrer-Policy", HeaderValue::from_static("no-referrer"));
    h.insert("Cache-Control", HeaderValue::from_static("no-store"));
    res
}

async fn status_ws(
    State(state): State<CompanionState>,
    ws: WebSocketUpgrade,
    req_headers: axum::http::HeaderMap,
) -> Response {
    let proto = req_headers
        .get("sec-websocket-protocol")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !ct_eq(proto, &state.token) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let tok = state.token.clone();
    ws.protocols([tok])
        .on_upgrade(move |socket| handle_ws(socket, state))
}

async fn handle_ws(mut socket: WebSocket, state: CompanionState) {
    loop {
        let ready = {
            let dev = state.device.lock().await;
            dev.ready()
        };
        if socket
            .send(Message::Text(json!(ready).to_string().into()))
            .await
            .is_err()
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    }
}

#[derive(Deserialize)]
struct ActionBody {
    #[serde(default = "default_profile")]
    profile: String,
    #[serde(default = "default_lab")]
    lab: String,
    #[serde(default)]
    data: Option<Value>,
    #[serde(default)]
    x: f64,
    #[serde(default)]
    y: f64,
    #[serde(default = "default_key")]
    key: String,
}

fn default_profile() -> String { "Guest".into() }
fn default_lab() -> String { "LAB-001".into() }
fn default_key() -> String { "home".into() }

async fn history(pool: &SqlitePool, profile: &str) -> Vec<Value> {
    sqlx::query("select id,lab,stamp,score,evidence from attempts where profile=? order by stamp")
        .bind(profile)
        .fetch_all(pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            let lid: String = r.get(1);
            let ev_raw: String = r.get(4);
            let checks: Value = serde_json::from_str(&ev_raw).unwrap_or(json!([]));
            json!({
                "uid": r.get::<String, _>(0),
                "lab": lid,
                "date": r.get::<String, _>(2),
                "score": r.get::<i64, _>(3),
                "checks": checks,
                "mode": if lid == "LAB-001" { "Android" } else { "Android simulation" }
            })
        })
        .collect()
}

async fn handle_api(
    State(state): State<CompanionState>,
    Path(action): Path<String>,
    Json(b): Json<ActionBody>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    let lab = state
        .labs
        .get(&b.lab)
        .ok_or_else(|| (StatusCode::NOT_FOUND, Json(json!({"detail": "Unknown lab"}))))?
        .clone();

    match action.as_str() {
        "load" => {
            let row = sqlx::query("select data from profiles where id=?")
                .bind(&b.profile)
                .fetch_optional(&state.pool)
                .await
                .unwrap_or(None);
            let data: Value = row
                .and_then(|r| serde_json::from_str(&r.get::<String, _>(0)).ok())
                .unwrap_or(Value::Null);
            let att = history(&state.pool, &b.profile).await;
            return Ok(Json(json!({ "data": data, "attempts": att })).into_response());
        }
        "save" => {
            let raw = serde_json::to_string(&b.data).unwrap_or_else(|_| "null".into());
            sqlx::query("insert or replace into profiles values (?,?)")
                .bind(&b.profile)
                .bind(raw)
                .execute(&state.pool)
                .await
                .ok();
            return Ok(Json(json!({})).into_response());
        }
        "delete" => {
            sqlx::query("delete from profiles where id=?")
                .bind(&b.profile)
                .execute(&state.pool)
                .await
                .ok();
            sqlx::query("delete from attempts where profile=?")
                .bind(&b.profile)
                .execute(&state.pool)
                .await
                .ok();
            sqlx::query("delete from device_session where owner=?")
                .bind(&b.profile)
                .execute(&state.pool)
                .await
                .ok();
            return Ok(Json(json!({})).into_response());
        }
        _ => {}
    }

    let dev = state.device.lock().await;
    match action.as_str() {
        "health" => return Ok(Json(dev.health()).into_response()),
        "start" | "enhanced" => {
            dev.boot(action == "enhanced")
                .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({"detail": e}))))?;
            return Ok(Json(json!({})).into_response());
        }
        "stop" => {
            dev.adb(&["emu", "kill"])
                .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({"detail": e}))))?;
            return Ok(Json(json!({})).into_response());
        }
        "prepare" => {
            dev.prepare(&lab)
                .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({"detail": e}))))?;
            sqlx::query("insert or replace into device_session values(1,?,?)")
                .bind(&b.profile)
                .bind(&b.lab)
                .execute(&state.pool)
                .await
                .ok();
            return Ok(Json(json!({})).into_response());
        }
        _ => {}
    }

    // Remaining actions require active session ownership
    let owner = sqlx::query("select owner,lab from device_session where slot=1")
        .fetch_optional(&state.pool)
        .await
        .unwrap_or(None);
    let owned = owner
        .map(|r| r.get::<String, _>(0) == b.profile && r.get::<String, _>(1) == b.lab)
        .unwrap_or(false);
    if !owned {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({"detail": "Prepare this lab for the current profile first."})),
        ));
    }

    match action.as_str() {
        "check" | "submit" => {
            let checks = dev
                .evidence(&lab)
                .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({"detail": e}))))?;
            if action == "submit" {
                let score: i64 = checks
                    .iter()
                    .zip(lab.weights.iter())
                    .filter(|(ok, _)| **ok)
                    .map(|(_, w)| *w)
                    .sum();
                sqlx::query("insert into attempts values (?,?,?,?,?,?)")
                    .bind(Uuid::new_v4().to_string())
                    .bind(&b.profile)
                    .bind(&lab.id)
                    .bind(chrono::Utc::now().to_rfc3339())
                    .bind(score)
                    .bind(serde_json::to_string(&checks).unwrap())
                    .execute(&state.pool)
                    .await
                    .ok();
            }
            let att = history(&state.pool, &b.profile).await;
            Ok(Json(json!({ "checks": checks, "attempts": att })).into_response())
        }
        "launch" => {
            dev.launch(&lab)
                .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({"detail": e}))))?;
            Ok(Json(json!({})).into_response())
        }
        "settings" => {
            let pkg = dev
                .package(&lab)
                .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({"detail": e}))))?;
            let uri = format!("package:{pkg}");
            dev.shell(&["am", "start", "-a", "android.settings.APPLICATION_DETAILS_SETTINGS", "-d", &uri])
                .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({"detail": e}))))?;
            Ok(Json(json!({})).into_response())
        }
        "tap" => {
            let w_out = dev.shell(&["wm", "size"]).unwrap_or_else(|_| "1080x2400".into());
            let dims = w_out.split_whitespace().last().unwrap_or("1080x2400");
            let mut parts = dims.split('x');
            let w: f64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1080.0);
            let h: f64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(2400.0);
            let px = ((b.x * w) as i64).to_string();
            let py = ((b.y * h) as i64).to_string();
            dev.shell(&["input", "tap", &px, &py])
                .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({"detail": e}))))?;
            Ok(Json(json!({})).into_response())
        }
        "key" => {
            let code = match b.key.as_str() {
                "recent" => "KEYCODE_APP_SWITCH".to_string(),
                "+" => "KEYCODE_PLUS".to_string(),
                "=" => "KEYCODE_EQUALS".to_string(),
                other => format!("KEYCODE_{}", other.to_uppercase()),
            };
            dev.shell(&["input", "keyevent", &code])
                .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({"detail": e}))))?;
            Ok(Json(json!({})).into_response())
        }
        _ => Err((StatusCode::NOT_FOUND, Json(json!({"detail": "Unknown action"})))),
    }
}

#[tokio::main]
async fn main() {
    let root = std::env::var("DROIDLAB_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::current_dir().expect("cwd"));
    let state_dir = root.join(".state");
    let _ = std::fs::create_dir_all(&state_dir);
    let db_path = state_dir.join("academy.sqlite");
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect(&format!("sqlite://{}?mode=rwc", db_path.display()))
        .await
        .expect("companion sqlite");

    for q in [
        "CREATE TABLE IF NOT EXISTS profiles(id TEXT PRIMARY KEY,data TEXT NOT NULL)",
        "CREATE TABLE IF NOT EXISTS attempts(id TEXT PRIMARY KEY,profile TEXT,lab TEXT,stamp TEXT,score INTEGER,evidence TEXT)",
        "CREATE TABLE IF NOT EXISTS device_session(slot INTEGER PRIMARY KEY,owner TEXT,lab TEXT)",
    ] {
        sqlx::query(q).execute(&pool).await.unwrap();
    }

    let mut tok_bytes = [0u8; 24];
    rand::rng().fill_bytes(&mut tok_bytes);
    let token = hex::encode(tok_bytes);
    let labs = Arc::new(load_labs_map(&root).expect("load labs"));
    let device = Arc::new(Mutex::new(DeviceEnv::new(root.clone())));

    let state = CompanionState {
        pool,
        token: token.clone(),
        labs,
        device,
    };

    let static_dir = root.join("apps/web/out");
    let app = Router::new()
        .route("/status", get(status_ws))
        .route("/api/{action}", post(handle_api))
        .fallback_service(ServeDir::new(static_dir))
        .layer(middleware::from_fn_with_state(state.clone(), boundary))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(HOST).await.expect("bind 8765");
    println!("DroidLab Rust companion ready: http://{HOST}/#session={token}");
    axum::serve(listener, app).await.unwrap();
}
