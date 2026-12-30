mod classroom;
mod ctf;
mod db;

use axum::{
    http::{header, Method},
    routing::{get, post},
    Router,
};
use droidlab_core::{challenges::load_all_challenges, labs::load_labs_map};
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::cors::{AllowOrigin, CorsLayer};

use crate::classroom::{export_csv, index, manage, overview, report, sync_events, verify_cert, AppState};
use crate::ctf::ctf_router;
use crate::db::connect_pool;

pub fn build_app(state: AppState) -> Router {
    let origins_raw =
        std::env::var("LEARNER_ORIGINS").unwrap_or_else(|_| "http://127.0.0.1:8765".to_string());
    let origins: Vec<_> = origins_raw
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE]);

    Router::new()
        .route("/", get(index))
        .route("/overview", get(overview))
        .route("/manage", post(manage))
        .route("/sync", post(sync_events))
        .route("/report", get(report))
        .route("/csv", get(export_csv))
        .route("/verify/{uid}", get(verify_cert))
        .merge(ctf_router())
        .layer(cors)
        .with_state(state)
}

#[tokio::main]
async fn main() {
    let root = std::env::var("DROIDLAB_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::current_dir().expect("cwd"));
    let db_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite:.state/server.sqlite".to_string());
    let is_pg = db_url.starts_with("postgres");
    let pool = connect_pool(&db_url).await.expect("database connection");
    let labs = Arc::new(load_labs_map(&root).expect("load labs"));
    let challenges = Arc::new(load_all_challenges(&root).expect("load challenges"));

    let state = AppState {
        pool,
        is_pg,
        root,
        labs,
        challenges,
    };

    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".to_string());
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("bind server port");
    println!("DroidLab Rust server listening on http://{addr}");
    axum::serve(listener, build_app(state)).await.unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use droidlab_core::flags::generate_competition_flag;
    use http_body_util::BodyExt;
    use serde_json::{json, Value};
    use tower::ServiceExt;

    async fn test_app(tmp: &tempfile::TempDir) -> Router {
        unsafe {
            std::env::set_var("ADMIN_TOKEN", "a".repeat(32));
            std::env::set_var("CTF_FLAG_SECRET", "b".repeat(32));
        }
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let db_path = tmp.path().join("test.sqlite");
        let pool = connect_pool(&format!("sqlite:{}", db_path.display()))
            .await
            .unwrap();
        let labs = Arc::new(load_labs_map(&root).unwrap());
        let challenges = Arc::new(load_all_challenges(&root).unwrap());
        build_app(AppState {
            pool,
            is_pg: false,
            root,
            labs,
            challenges,
        })
    }

    async fn json_req(
        app: &Router,
        method: &str,
        uri: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(t) = token {
            builder = builder.header("Authorization", format!("Bearer {t}"));
        }
        let req = if let Some(b) = body {
            builder
                .header("Content-Type", "application/json")
                .body(Body::from(b.to_string()))
                .unwrap()
        } else {
            builder.body(Body::empty()).unwrap()
        };
        let res = app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let val = serde_json::from_slice(&bytes).unwrap_or(json!({}));
        (status, val)
    }

    #[tokio::test]
    async fn full_ctf_competition_flow_in_rust() {
        let tmp = tempfile::tempdir().unwrap();
        let app = test_app(&tmp).await;
        let admin = "a".repeat(32);

        // Create competition
        let (st, comp) = json_req(
            &app,
            "POST",
            "/ctf/competitions",
            Some(&admin),
            Some(json!({
                "name": "Rust Migration Cup",
                "template_id": "beginner-ctf"
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let cid = comp["id"].as_str().unwrap().to_string();

        // Register participant
        let (st, reg) = json_req(
            &app,
            "POST",
            &format!("/ctf/competitions/{cid}/register"),
            None,
            Some(json!({ "alias": "Rustacean", "institution": "DroidLab" })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let pid = reg["participant_id"].as_str().unwrap();
        let ptok = reg["credential"].as_str().unwrap();

        // Start competition
        let (st, _) = json_req(
            &app,
            "POST",
            &format!("/ctf/competitions/{cid}/lifecycle"),
            Some(&admin),
            Some(json!({ "action": "start" })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        // Submit valid flag
        let flag = generate_competition_flag(&cid, "CTF-002", pid);
        let (st, sub) = json_req(
            &app,
            "POST",
            &format!("/ctf/competitions/{cid}/submit"),
            Some(ptok),
            Some(json!({ "challenge_id": "CTF-002", "flag": flag })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(sub["accepted"], true);
        assert_eq!(sub["is_first_blood"], true);

        // Check scoreboard
        let (st, sb) = json_req(
            &app,
            "GET",
            &format!("/ctf/competitions/{cid}/scoreboard"),
            None,
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(sb["scoreboard"][0]["display_name"], "Rustacean");
        assert_eq!(sb["scoreboard"][0]["score"], 165);
    }
}
