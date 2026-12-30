use sqlx::any::{AnyPoolOptions, AnyRow};
use sqlx::{AnyPool, Row};

pub static SCHEMA: &[&str] = &[
    "create table if not exists members (token text primary key, role text, room text, alias text, unique(room,alias))",
    "create table if not exists events (uid text primary key,room text,alias text,lab text,score integer,source text,report text,stamp text)",
    "create table if not exists assignments(room text,lab text,due text,notes text,primary key(room,lab))",
    "create table if not exists reviews(room text,alias text,lab text,score integer,notes text, primary key(room,alias,lab))",
    "create table if not exists certificates(uid text primary key,room text,alias text,scope text,stamp text,valid integer)",
    "create table if not exists audit(room text,actor text,action text,target text,stamp text)",
    "create table if not exists competitions (
        id text primary key,
        name text not null,
        description text not null default '',
        institution text not null default 'DroidLab',
        rules text not null default '',
        mode text not null default 'individual',
        status text not null default 'draft',
        start_at text,
        end_at text,
        timezone text not null default 'UTC',
        scoring_mode text not null default 'fixed',
        decay integer not null default 10,
        min_points integer not null default 50,
        wrong_penalty integer not null default 0,
        first_blood_bonus integer not null default 25,
        category_bonus integer not null default 50,
        freeze_at text,
        frozen integer not null default 0,
        public_scoreboard integer not null default 1,
        spectator_mode integer not null default 1,
        rehearsal integer not null default 0,
        invite_code text not null default '',
        min_team_size integer not null default 1,
        max_team_size integer not null default 4,
        team_lock integer not null default 0,
        allow_multi_team integer not null default 0,
        allowed_classifications text not null default '[\"server_verified\",\"local_machine_verified\",\"instructor_reviewed\",\"supervised_practical\",\"browser_simulation\"]',
        template_id text not null default '',
        created_by text not null default 'admin',
        created_at text not null
    )",
    "create table if not exists competition_challenges (
        competition_id text not null,
        challenge_id text not null,
        category text not null,
        points integer not null,
        min_points integer not null default 50,
        unlock_after text not null default '',
        hidden integer not null default 0,
        release_at text,
        max_attempts integer not null default 0,
        cooldown_sec integer not null default 0,
        order_idx integer not null default 0,
        primary key (competition_id, challenge_id)
    )",
    "create table if not exists participants (
        id text primary key,
        competition_id text not null,
        alias text not null,
        institution text not null default '',
        role text not null default 'student',
        token_hash text not null,
        disqualified integer not null default 0,
        created_at text not null,
        unique (competition_id, alias)
    )",
    "create table if not exists teams (
        id text primary key,
        competition_id text not null,
        name text not null,
        institution text not null default '',
        captain_id text not null,
        invite_code text not null,
        approved integer not null default 1,
        locked integer not null default 0,
        disqualified integer not null default 0,
        created_at text not null,
        unique (competition_id, name)
    )",
    "create table if not exists team_members (
        competition_id text not null,
        team_id text not null,
        participant_id text not null,
        role text not null default 'member',
        joined_at text not null,
        primary key (competition_id, team_id, participant_id)
    )",
    "create table if not exists submissions (
        id text primary key,
        competition_id text not null,
        challenge_id text not null,
        challenge_version text not null default '1.0',
        participant_id text not null,
        team_id text not null default '',
        solver_key text not null,
        flag_hash text not null,
        accepted integer not null,
        is_first_blood integer not null default 0,
        points_awarded integer not null default 0,
        classification text not null default 'server_verified',
        evidence_json text not null default '{}',
        feedback text not null default '',
        created_at text not null
    )",
    "create table if not exists solves (
        competition_id text not null,
        challenge_id text not null,
        solver_key text not null,
        participant_id text not null,
        team_id text not null default '',
        points integer not null,
        is_first_blood integer not null default 0,
        solved_at text not null,
        primary key (competition_id, challenge_id, solver_key)
    )",
    "create table if not exists hint_unlocks (
        competition_id text not null,
        challenge_id text not null,
        solver_key text not null,
        hint_index integer not null,
        cost integer not null,
        unlocked_at text not null,
        primary key (competition_id, challenge_id, solver_key, hint_index)
    )",
    "create table if not exists score_adjustments (
        id text primary key,
        competition_id text not null,
        solver_key text not null,
        delta integer not null,
        reason text not null,
        actor text not null,
        created_at text not null
    )",
    "create table if not exists announcements (
        id text primary key,
        competition_id text not null,
        title text not null,
        body text not null,
        priority text not null default 'info',
        created_at text not null
    )",
    "create table if not exists ctf_certificates (
        uid text primary key,
        competition_id text not null,
        solver_key text not null,
        cert_type text not null,
        recipient text not null,
        institution text not null default '',
        achievement text not null,
        verification_tier text not null default 'server_verified',
        stamp text not null,
        valid integer not null default 1
    )",
    "create table if not exists ctf_audit (
        id text primary key,
        competition_id text not null,
        actor text not null,
        action text not null,
        target text not null,
        details text not null default '',
        stamp text not null
    )",
];

pub async fn connect_pool(database_url: &str) -> Result<AnyPool, sqlx::Error> {
    sqlx::any::install_default_drivers();
    let normalized = if let Some(rest) = database_url.strip_prefix("sqlite:") {
        if rest.starts_with("//") || rest == ":memory:" {
            database_url.to_string()
        } else {
            format!("sqlite://{rest}?mode=rwc")
        }
    } else {
        database_url.to_string()
    };
    let pool = AnyPoolOptions::new()
        .max_connections(10)
        .connect(&normalized)
        .await?;
    for stmt in SCHEMA {
        sqlx::query(stmt).execute(&pool).await?;
    }
    Ok(pool)
}

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339()
}

pub fn get_str(row: &AnyRow, idx: usize) -> String {
    row.try_get::<String, _>(idx).unwrap_or_default()
}

pub fn get_i64(row: &AnyRow, idx: usize) -> i64 {
    row.try_get::<i64, _>(idx)
        .or_else(|_| row.try_get::<i32, _>(idx).map(|v| v as i64))
        .unwrap_or(0)
}

pub fn adapt_sql(query: &str, is_pg: bool) -> String {
    if !is_pg {
        return query.to_string();
    }
    let mut out = String::with_capacity(query.len() + 16);
    let mut n = 1usize;
    for ch in query.chars() {
        if ch == '?' {
            out.push('$');
            out.push_str(&n.to_string());
            n += 1;
        } else {
            out.push(ch);
        }
    }
    out
}
