use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub fn difficulty_points(difficulty: &str) -> i64 {
    match difficulty {
        "Beginner" => 50,
        "Easy" => 100,
        "Medium" => 200,
        "Hard" => 350,
        "Expert" => 500,
        _ => 100,
    }
}

pub fn dynamic_challenge_value(
    initial_points: i64,
    solve_count: i64,
    min_points: i64,
    decay: i64,
) -> i64 {
    if solve_count <= 1 {
        return initial_points;
    }
    let effective_decay = decay.max(1) as f64;
    let denom = effective_decay + (solve_count - 1) as f64;
    let scaled = ((initial_points as f64) * (effective_decay / denom)).round() as i64;
    scaled.clamp(min_points, initial_points)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreRow {
    pub rank: usize,
    pub solver_key: String,
    pub display_name: String,
    pub institution: String,
    pub score: i64,
    pub solves: i64,
    pub first_bloods: i64,
    pub hint_penalties: i64,
    pub wrong_penalties: i64,
    pub adjustments: i64,
    pub category_bonus: i64,
    pub last_solve_at: String,
    pub category_counts: HashMap<String, i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_decay_respects_bounds() {
        assert_eq!(dynamic_challenge_value(200, 1, 50, 10), 200);
        assert!(dynamic_challenge_value(200, 5, 50, 10) < 200);
        assert_eq!(dynamic_challenge_value(200, 500, 50, 10), 50);
    }
}
