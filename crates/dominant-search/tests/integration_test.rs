use dominant_core::{
    GameState, GameStatus, Tile, TileSet, Action,
    DoubleSixBlockRules, GameRules,
};
use dominant_inference::{ConstraintSolver, BayesianEstimator, WorldGenerator};
use dominant_search::ismcts::{IsMctsEngine, SearchConfig};
use dominant_search::solver::ExactSolver;

/// Plays a complete game from start to finish using the AI engine for all 4 players.
/// Asserts the game terminates, tile conservation holds after every move, and scores are valid.
#[test]
fn full_game_simulation() {
    let rules = DoubleSixBlockRules;
    let engine = IsMctsEngine::new();
    let config = SearchConfig {
        threads: 2,
        rollouts: 200,
        exploration_constant: 1.414,
    };

    for seed in 0..5 {
        let mut state = GameState::new_initial(seed);
        let mut solvers = vec![ConstraintSolver::new(); 4];
        let mut bayes_arr = vec![BayesianEstimator::default(); 4];

        // Initialize each player's solver with knowledge of their own hand
        for p in 0..4 {
            for tile in state.hands[p].iter() {
                solvers[p].set_known_hand(p as u8, tile.to_index());
            }
        }

        let mut move_count = 0;

        while state.status == GameStatus::Ongoing {
            // Tile conservation invariant
            let total: u32 = state.hands.iter().map(|h| h.count()).sum::<u32>()
                + state.board.played_mask.count()
                + state.boneyard.count();
            assert_eq!(total, 28, "Tile conservation violated at move {}", move_count);

            let turn = state.current_turn as usize;
            let left = state.board.left_suit;
            let right = state.board.right_suit;

            let action = engine.search(&state, &solvers[turn], &bayes_arr[turn], config, seed + move_count as u64);

            // Notify all solvers
            for p in 0..4 {
                match action {
                    Action::Play(tile, _) => {
                        solvers[p].register_play(turn as u8, tile.to_index());
                        bayes_arr[p].register_play(turn as u8, tile, left, right);
                    }
                    Action::Pass => {
                        if left != 255 {
                            solvers[p].register_pass(turn as u8, left, right);
                        }
                    }
                }
            }

            rules.apply_action(&mut state, action).expect("Legal action should apply");
            move_count += 1;

            // Safety valve
            assert!(move_count < 100, "Game did not terminate within 100 moves");
        }

        assert!(
            state.status == GameStatus::Blocked || matches!(state.status, GameStatus::Won(_)),
            "Game ended in unexpected status: {:?}", state.status
        );

        // Final conservation check
        let total: u32 = state.hands.iter().map(|h| h.count()).sum::<u32>()
            + state.board.played_mask.count()
            + state.boneyard.count();
        assert_eq!(total, 28);
    }
}

/// Creates a game state, registers passes, generates worlds, and verifies
/// every generated world respects all pass constraints.
#[test]
fn csp_world_consistency() {
    let mut state = GameState::new_initial(123);
    let rules = DoubleSixBlockRules;

    // Play the first tile
    let actions = rules.get_legal_actions(&state);
    rules.apply_action(&mut state, actions[0]).unwrap();

    let left = state.board.left_suit;
    let right = state.board.right_suit;

    // Simulate 3 passes
    let mut solver = ConstraintSolver::new();
    // Player 0's hand is known to us (the "AI perspective")
    for tile in state.hands[0].iter() {
        solver.set_known_hand(0, tile.to_index());
    }
    // Register the played tile
    if let Action::Play(tile, _) = actions[0] {
        solver.register_play(state.board.history[0].player, tile.to_index());
    }

    // Register passes for players 1, 2, 3
    solver.register_pass(1, left, right);
    solver.register_pass(2, left, right);
    solver.register_pass(3, left, right);

    let bayes = BayesianEstimator::default();
    let hand_sizes = [
        state.hands[0].count() as u8,
        state.hands[1].count() as u8,
        state.hands[2].count() as u8,
        state.hands[3].count() as u8,
    ];

    // Generate 50 worlds
    for seed in 0..50 {
        if let Some(hands) = solver.solve_one(hand_sizes, 0, seed) {
            // Verify pass constraints: players 1, 2, 3 must not hold tiles with suit left or right
            for p in 1..4 {
                for tile in hands[p].iter() {
                    assert!(
                        tile.suit1() != left && tile.suit2() != left
                            && tile.suit1() != right && tile.suit2() != right,
                        "Player {} holds tile [{},{}] violating pass on suits {}/{}",
                        p, tile.suit1(), tile.suit2(), left, right
                    );
                }
            }

            // Verify hand sizes match
            for p in 0..4 {
                assert_eq!(hands[p].count(), hand_sizes[p] as u32);
            }
        }
    }
}

/// Sets up a trivial endgame and asserts the exact solver picks the only winning move.
#[test]
fn endgame_solver_optimality() {
    let mut state = GameState::new_initial(42);
    let rules = DoubleSixBlockRules;

    // Clear all hands
    for p in 0..4 {
        state.hands[p] = TileSet::empty();
    }
    state.board = dominant_core::Board::new();
    state.status = GameStatus::Ongoing;
    state.current_turn = 0;
    state.pass_count = 0;

    // Give player 0 a single tile [6,6]
    state.hands[0].insert(Tile::new(6, 6));
    // Give player 1 a single tile [0,0]
    state.hands[1].insert(Tile::new(0, 0));
    // Players 2 and 3 have empty hands (they already went domino... or we're testing a simplified scenario)
    // Actually for the game to be Ongoing, let's give them tiles too
    state.hands[2].insert(Tile::new(1, 1));
    state.hands[3].insert(Tile::new(2, 2));

    let solver_exact = ExactSolver::new();
    let csp = ConstraintSolver::new();
    let bayes = BayesianEstimator::default();

    let action = solver_exact.solve(&state, &csp, &bayes, 42);

    // Player 0 must play their only tile [6,6] on the empty board
    assert_eq!(action, Action::Play(Tile::new(6, 6), 2));
}

/// Runs games of ISMCTS AI vs random play and asserts AI wins majority.
#[test]
fn search_vs_random() {
    let rules = DoubleSixBlockRules;
    let engine = IsMctsEngine::new();
    let config = SearchConfig {
        threads: 2,
        rollouts: 300,
        exploration_constant: 1.414,
    };

    let total_games = 20;
    let mut ai_team_wins = 0;

    for seed in 0..total_games {
        let mut state = GameState::new_initial(seed * 7 + 13);
        let mut solver = ConstraintSolver::new();
        let bayes = BayesianEstimator::default();

        // AI controls players 0 and 2 (Team A), random controls 1 and 3 (Team B)
        for tile in state.hands[0].iter() {
            solver.set_known_hand(0, tile.to_index());
        }

        let mut move_count = 0;
        while state.status == GameStatus::Ongoing && move_count < 60 {
            let turn = state.current_turn as usize;
            let actions = rules.get_legal_actions(&state);

            let action = if turn == 0 || turn == 2 {
                // AI player
                engine.search(&state, &solver, &bayes, config, seed + move_count as u64)
            } else {
                // Random player — pick first legal action deterministically
                actions[(seed as usize + move_count) % actions.len()]
            };

            match action {
                Action::Play(tile, _) => {
                    solver.register_play(turn as u8, tile.to_index());
                }
                Action::Pass => {
                    let l = state.board.left_suit;
                    let r = state.board.right_suit;
                    if l != 255 {
                        solver.register_pass(turn as u8, l, r);
                    }
                }
            }

            let _ = rules.apply_action(&mut state, action);
            move_count += 1;
        }

        // Check winner
        match state.status {
            GameStatus::Won(w) if w % 2 == 0 => ai_team_wins += 1,
            GameStatus::Blocked => {
                let team_a: u16 = state.hands[0].iter().map(|t| t.points() as u16).sum::<u16>()
                    + state.hands[2].iter().map(|t| t.points() as u16).sum::<u16>();
                let team_b: u16 = state.hands[1].iter().map(|t| t.points() as u16).sum::<u16>()
                    + state.hands[3].iter().map(|t| t.points() as u16).sum::<u16>();
                if team_a < team_b {
                    ai_team_wins += 1;
                }
            }
            _ => {}
        }
    }

    let win_rate = ai_team_wins as f64 / total_games as f64;
    assert!(
        win_rate >= 0.50,
        "AI team win rate {:.0}% is below 50% threshold ({}/{})",
        win_rate * 100.0, ai_team_wins, total_games
    );
}
