use dominant_core::{GameState, GameStatus, Action, DoubleSixBlockRules, GameRules};
use dominant_inference::{ConstraintSolver, BayesianEstimator};
use dominant_search::ismcts::{IsMctsEngine, SearchConfig};

fn greedy_heuristic_select(state: &GameState, actions: &[Action]) -> Action {
    if actions.len() == 1 {
        return actions[0];
    }

    let mut best_action = actions[0];
    let mut best_score = -1000.0;

    let player = state.current_turn as usize;
    let hand = &state.hands[player];

    for &action in actions {
        match action {
            Action::Play(tile, _) => {
                let mut score = 0.0;
                // 1. Play heavier tiles first (greedy pip reduction)
                score += tile.points() as f32 * 1.5;

                // 2. Preserve hand diversity: count how many tiles of matching suits remain in hand
                let s1 = tile.suit1();
                let s2 = tile.suit2();
                let mut remaining_matches = 0;
                for t in hand.iter() {
                    if t != tile {
                        if t.suit1() == s1 || t.suit2() == s1 || t.suit1() == s2 || t.suit2() == s2 {
                            remaining_matches += 1;
                        }
                    }
                }
                score += remaining_matches as f32 * 2.0;

                if score > best_score {
                    best_score = score;
                    best_action = action;
                }
            }
            Action::Pass => {}
        }
    }
    best_action
}

fn main() {
    println!("==================================================");
    println!("          DOMINANT AI VS HEURISTIC EXPERT         ");
    println!(" Testing MCTS AI (P0+P2, 1000 rollouts) vs Greedy ");
    println!("        Heuristic Opponent Team (P1+P3)           ");
    println!("==================================================");

    let rules = DoubleSixBlockRules;
    let engine = IsMctsEngine::new();
    let config = SearchConfig {
        threads: 4,
        rollouts: 1000,
        exploration_constant: 1.414,
    };

    let total_games = 30;
    let mut ai_team_wins = 0;
    let mut blocked_count = 0;
    let mut dominoed_count = 0;

    for seed in 0..total_games {
        let mut state = GameState::new_initial(seed * 13 + 37);
        // The main solver tracks only public game observations (plays and passes)
        let mut public_solver = ConstraintSolver::new();
        let bayes = BayesianEstimator::default();

        let mut move_count = 0;
        while state.status == GameStatus::Ongoing && move_count < 60 {
            let turn = state.current_turn as usize;
            let actions = rules.get_legal_actions(&state);

            let action = if turn == 0 || turn == 2 {
                // Create a private solver for the active player by cloning public observations
                // and adding their own private hand tiles
                let mut private_solver = public_solver.clone();
                for tile in state.hands[turn].iter() {
                    private_solver.set_known_hand(turn as u8, tile.to_index());
                }
                engine.search(&state, &private_solver, &bayes, config, seed + move_count as u64)
            } else {
                // Heuristic Expert player
                greedy_heuristic_select(&state, &actions)
            };

            match action {
                Action::Play(tile, _) => {
                    public_solver.register_play(turn as u8, tile.to_index());
                }
                Action::Pass => {
                    let l = state.board.left_suit;
                    let r = state.board.right_suit;
                    if l != 255 {
                        public_solver.register_pass(turn as u8, l, r);
                    }
                }
            }

            let _ = rules.apply_action(&mut state, action);
            move_count += 1;
        }

        let mut won_by_ai = false;
        match state.status {
            GameStatus::Won(w) => {
                dominoed_count += 1;
                if w % 2 == 0 {
                    won_by_ai = true;
                    ai_team_wins += 1;
                }
            }
            GameStatus::Blocked => {
                blocked_count += 1;
                let team_a: u16 = state.hands[0].iter().map(|t| t.points() as u16).sum::<u16>()
                    + state.hands[2].iter().map(|t| t.points() as u16).sum::<u16>();
                let team_b: u16 = state.hands[1].iter().map(|t| t.points() as u16).sum::<u16>()
                    + state.hands[3].iter().map(|t| t.points() as u16).sum::<u16>();
                if team_a < team_b {
                    won_by_ai = true;
                    ai_team_wins += 1;
                }
            }
            _ => {}
        }

        println!(
            "Game #{:02}: {:<12} | AI Team Win: {:<5} (Moves: {})",
            seed + 1,
            match state.status {
                GameStatus::Won(w) => format!("P{} Dominoed", w),
                GameStatus::Blocked => "Blocked".to_string(),
                _ => "Ongoing".to_string(),
            },
            won_by_ai,
            move_count
        );
    }

    let win_rate = ai_team_wins as f64 / total_games as f64 * 100.0;
    println!("--------------------------------------------------");
    println!("Final Statistics:");
    println!("Total Games Played : {}", total_games);
    println!("AI Team Wins       : {} / {}", ai_team_wins, total_games);
    println!("AI Team Win Rate   : {:.1}%", win_rate);
    println!("Dominoed Rounds    : {} ({:.1}%)", dominoed_count, dominoed_count as f64 / total_games as f64 * 100.0);
    println!("Blocked Rounds     : {} ({:.1}%)", blocked_count, blocked_count as f64 / total_games as f64 * 100.0);
    println!("==================================================");
}
