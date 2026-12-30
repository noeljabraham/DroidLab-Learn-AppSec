"""Deterministic competition scoring and leaderboard ranking engine."""

from dataclasses import dataclass

DIFFICULTY_POINTS = {
    "Beginner": 50,
    "Easy": 100,
    "Medium": 200,
    "Hard": 350,
    "Expert": 500,
}


def dynamic_challenge_value(
    initial_points: int,
    solve_count: int,
    min_points: int = 50,
    decay: int = 10,
) -> int:
    """Compute current dynamic point value given solve count."""
    if solve_count <= 1:
        return initial_points
    effective_decay = max(1, decay)
    scaled = round(initial_points * (effective_decay / (effective_decay + solve_count - 1)))
    return max(min_points, min(initial_points, scaled))


@dataclass
class ScoreRow:
    rank: int
    solver_key: str
    display_name: str
    institution: str
    score: int
    solves: int
    first_bloods: int
    hint_penalties: int
    wrong_penalties: int
    adjustments: int
    last_solve_at: str
    category_counts: dict[str, int]


def compute_scoreboard(
    sql,
    competition_id: str,
    *,
    include_frozen: bool = True,
) -> list[dict]:
    """
    Compute deterministic ranked scoreboard from stored competition records.
    Tie-breakers:
      1. Highest total score
      2. Earliest last_solve_at timestamp (or '~' if 0 solves)
      3. Stable solver_key
    """
    comp = sql(
        """select mode, scoring_mode, decay, min_points, wrong_penalty,
                  first_blood_bonus, category_bonus, freeze_at, frozen
           from competitions where id=?""",
        competition_id,
    ).fetchone()
    if not comp:
        return []
    (
        mode,
        scoring_mode,
        decay,
        min_points,
        wrong_penalty,
        first_blood_bonus,
        category_bonus,
        freeze_at,
        frozen,
    ) = comp

    cutoff = freeze_at if (not include_frozen and frozen and freeze_at) else None

    # Load challenge configs
    ch_rows = sql(
        "select challenge_id, category, points, min_points from competition_challenges where competition_id=?",
        competition_id,
    ).fetchall()
    challenges = {
        r[0]: {"category": r[1], "points": r[2], "min_points": r[3]} for r in ch_rows
    }
    cat_totals: dict[str, int] = {}
    for ch in challenges.values():
        cat_totals[ch["category"]] = cat_totals.get(ch["category"], 0) + 1

    # Load entities (teams or participants)
    entities: dict[str, dict] = {}
    if mode == "team":
        for tid, name, inst, dq in sql(
            "select id, name, institution, disqualified from teams where competition_id=?",
            competition_id,
        ).fetchall():
            if not dq:
                entities[tid] = {"name": name, "institution": inst}
    else:
        for pid, alias, inst, dq in sql(
            "select id, alias, institution, disqualified from participants where competition_id=? and role='student'",
            competition_id,
        ).fetchall():
            if not dq:
                entities[pid] = {"name": alias, "institution": inst}

    # Load solves (optionally filtered by freeze cutoff)
    solve_q = "select challenge_id, solver_key, points, is_first_blood, solved_at from solves where competition_id=?"
    solve_args: list = [competition_id]
    if cutoff:
        solve_q += " and solved_at <= ?"
        solve_args.append(cutoff)
    solves = sql(solve_q, *solve_args).fetchall()

    solve_counts: dict[str, int] = {}
    for ch_id, sk, _, _, _ in solves:
        if sk in entities:
            solve_counts[ch_id] = solve_counts.get(ch_id, 0) + 1

    # Current value per challenge
    current_value: dict[str, int] = {}
    for ch_id, cfg in challenges.items():
        if scoring_mode == "dynamic":
            current_value[ch_id] = dynamic_challenge_value(
                cfg["points"],
                solve_counts.get(ch_id, 0),
                max(min_points, cfg["min_points"]),
                decay,
            )
        else:
            current_value[ch_id] = cfg["points"]

    # Accumulate per solver
    stats: dict[str, dict] = {
        sk: {
            "base": 0,
            "solves": 0,
            "first_bloods": 0,
            "fb_bonus": 0,
            "hints": 0,
            "wrong": 0,
            "adjustments": 0,
            "last_solve_at": "",
            "categories": {},
        }
        for sk in entities
    }

    for ch_id, sk, fixed_pts, is_fb, solved_at in solves:
        if sk not in stats:
            continue
        st = stats[sk]
        pts = current_value.get(ch_id, fixed_pts) if scoring_mode == "dynamic" else fixed_pts
        st["base"] += pts
        st["solves"] += 1
        if is_fb:
            st["first_bloods"] += 1
            st["fb_bonus"] += first_blood_bonus
        if solved_at > st["last_solve_at"]:
            st["last_solve_at"] = solved_at
        cat = challenges.get(ch_id, {}).get("category", "General")
        st["categories"][cat] = st["categories"].get(cat, 0) + 1

    # Hint penalties
    hint_q = "select solver_key, cost from hint_unlocks where competition_id=?"
    hint_args: list = [competition_id]
    if cutoff:
        hint_q += " and unlocked_at <= ?"
        hint_args.append(cutoff)
    for sk, cost in sql(hint_q, *hint_args).fetchall():
        if sk in stats:
            stats[sk]["hints"] += cost

    # Wrong submission penalties
    if wrong_penalty > 0:
        sub_q = "select solver_key from submissions where competition_id=? and accepted=0"
        sub_args: list = [competition_id]
        if cutoff:
            sub_q += " and created_at <= ?"
            sub_args.append(cutoff)
        for (sk,) in sql(sub_q, *sub_args).fetchall():
            if sk in stats:
                stats[sk]["wrong"] += wrong_penalty

    # Instructor adjustments
    adj_q = "select solver_key, delta from score_adjustments where competition_id=?"
    adj_args: list = [competition_id]
    if cutoff:
        adj_q += " and created_at <= ?"
        adj_args.append(cutoff)
    for sk, delta in sql(adj_q, *adj_args).fetchall():
        if sk in stats:
            stats[sk]["adjustments"] += delta

    rows = []
    for sk, st in stats.items():
        cat_bonus_total = 0
        if category_bonus > 0:
            for cat, total_in_cat in cat_totals.items():
                if total_in_cat > 0 and st["categories"].get(cat, 0) >= total_in_cat:
                    cat_bonus_total += category_bonus
        total_score = max(
            0,
            st["base"]
            + st["fb_bonus"]
            + cat_bonus_total
            - st["hints"]
            - st["wrong"]
            + st["adjustments"],
        )
        rows.append(
            {
                "solver_key": sk,
                "display_name": entities[sk]["name"],
                "institution": entities[sk]["institution"],
                "score": total_score,
                "solves": st["solves"],
                "first_bloods": st["first_bloods"],
                "hint_penalties": st["hints"],
                "wrong_penalties": st["wrong"],
                "adjustments": st["adjustments"],
                "category_bonus": cat_bonus_total,
                "last_solve_at": st["last_solve_at"],
                "category_counts": st["categories"],
            }
        )

    rows.sort(
        key=lambda r: (
            -r["score"],
            r["last_solve_at"] if r["last_solve_at"] else "~",
            r["solver_key"],
        )
    )
    for idx, r in enumerate(rows, start=1):
        r["rank"] = idx
    return rows
