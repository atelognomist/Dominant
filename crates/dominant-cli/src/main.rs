use std::io::{self, Write};
use dominant_core::tile::Tile;
use dominant_core::state::{GameState, GameStatus};
use dominant_core::rules::{Action, GameRules, DoubleSixBlockRules};
use dominant_inference::csp::ConstraintSolver;
use dominant_inference::bayes::BayesianEstimator;
use dominant_search::ismcts::{IsMctsEngine, SearchConfig};
use dominant_search::solver::ExactSolver;

fn main() {
    env_logger::init();
    println!("====================================================");
    println!("     DOMINANT: IMPERFECT INFORMATION DOMINOES      ");
    println!("====================================================");
    println!("1. Interactive Human vs 3 AI Partners Game");
    println!("2. Run Search Benchmark");
    print!("Choose option (1 or 2): ");
    io::stdout().flush().unwrap();

    let mut choice = String::new();
    io::stdin().read_line(&mut choice).unwrap();
    let choice = choice.trim();

    if choice == "2" {
        run_benchmark();
    } else {
        run_game();
    }
}

fn run_benchmark() {
    println!("\nInitializing Search Benchmark...");
    let state = GameState::new_initial(42);
    let solver = ConstraintSolver::new();
    let bayes = BayesianEstimator::default();
    let engine = IsMctsEngine::new();

    let config = SearchConfig {
        threads: 4,
        rollouts: 10000,
        exploration_constant: 1.414,
    };

    println!("Running 10,000 parallel rollouts (4 threads)...");
    let start = std::time::Instant::now();
    let action = engine.search(&state, &solver, &bayes, config, 12345);
    let duration = start.elapsed();

    println!("Benchmark Complete!");
    println!("Selected Action: {:?}", action);
    println!("Time Taken: {:?}", duration);
    let rps = (config.rollouts as f64) / duration.as_secs_f64();
    println!("Throughput: {:.2} rollouts/second", rps);
}

fn run_game() {
    println!("\nInitializing Game: Human (Player 0) vs 3 AI (Players 1, 2, 3)");
    println!("Partners: Human & Player 2 vs Player 1 & Player 3");
    
    let mut state = GameState::new_initial(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs());

    // Create private inference trackers for each AI player
    let mut ai_solvers = vec![ConstraintSolver::new(); 4];
    let mut ai_bayes = vec![BayesianEstimator::new(0.5); 4];

    // Initialize each AI player's solver with knowledge of their own starting hands
    for p in 1..4 {
        let hand = state.hands[p];
        for tile in hand.iter() {
            ai_solvers[p].set_known_hand(p as u8, tile.to_index());
        }
    }

    let rules = DoubleSixBlockRules;

    while state.status == GameStatus::Ongoing {
        println!("\n----------------------------------------------------");
        print_board(&state);
        
        let turn = state.current_turn as usize;
        if turn == 0 {
            // Human Turn
            let hand = state.hands[0];
            println!("Your Hand: {}", format_hand(hand));
            let actions = rules.get_legal_actions(&state);

            println!("Legal moves:");
            for (idx, act) in actions.iter().enumerate() {
                match act {
                    Action::Play(tile, side) => {
                        let side_str = if *side == 0 { "Left" } else if *side == 1 { "Right" } else { "Initial" };
                        println!("  {}. Play [{},{}] on {}", idx + 1, tile.suit1(), tile.suit2(), side_str);
                    }
                    Action::Pass => {
                        println!("  {}. Pass", idx + 1);
                    }
                }
            }

            print!("Enter choice (1-{}): ", actions.len());
            io::stdout().flush().unwrap();

            let mut input = String::new();
            io::stdin().read_line(&mut input).unwrap();
            let selected_idx = match input.trim().parse::<usize>() {
                Ok(num) if num > 0 && num <= actions.len() => num - 1,
                _ => {
                    println!("Invalid selection, choosing first legal move by default.");
                    0
                }
            };

            let chosen_action = actions[selected_idx];
            apply_action_and_notify_inference(
                &mut state,
                chosen_action,
                &mut ai_solvers,
                &mut ai_bayes,
            );
        } else {
            // AI Turn
            println!("Player {} (AI) is thinking...", turn);
            let unplayed_tiles = 28 - state.board.history_len - state.hands[turn].count() as u8;
            
            // Choose between exact endgame solver or ISMCTS
            let start = std::time::Instant::now();
            let chosen_action = if unplayed_tiles <= 10 {
                let solver = ExactSolver::new();
                solver.solve(&state, &ai_solvers[turn], &ai_bayes[turn], 42)
            } else {
                let engine = IsMctsEngine::new();
                let config = SearchConfig {
                    threads: 4,
                    rollouts: 2000,
                    exploration_constant: 1.414,
                };
                engine.search(&state, &ai_solvers[turn], &ai_bayes[turn], config, 42)
            };
            let duration = start.elapsed();

            println!("Player {} (AI) plays: {:?} (calculated in {:?})", turn, chosen_action, duration);
            apply_action_and_notify_inference(
                &mut state,
                chosen_action,
                &mut ai_solvers,
                &mut ai_bayes,
            );
        }
    }

    println!("\n====================================================");
    println!("GAME OVER!");
    match state.status {
        GameStatus::Won(winner) => {
            println!("Winner: Player {} by domino!", winner);
        }
        GameStatus::Blocked => {
            println!("Game Blocked! Checking point totals...");
            for p in 0..4 {
                let pts: u32 = state.hands[p].iter().map(|t| t.points() as u32).sum();
                println!("  Player {}: {} points left in hand", p, pts);
            }
        }
        _ => {}
    }
    println!("Final Scores:");
    println!("  Team A (Player 0 & 2): {}", state.player_scores[0] + state.player_scores[2]);
    println!("  Team B (Player 1 & 3): {}", state.player_scores[1] + state.player_scores[3]);
    println!("====================================================");
}

fn apply_action_and_notify_inference(
    state: &mut GameState,
    action: Action,
    solvers: &mut [ConstraintSolver],
    bayes: &mut [BayesianEstimator],
) {
    let p = state.current_turn;
    let left = state.board.left_suit;
    let right = state.board.right_suit;

    // Apply the action on the game state
    let rules = DoubleSixBlockRules;
    rules.apply_action(state, action).unwrap();

    // Notify each AI's inference tracker
    for ai in 1..4 {
        match action {
            Action::Play(tile, _) => {
                solvers[ai].register_play(p, tile.to_index());
                bayes[ai].register_play(p, tile, left, right);
            }
            Action::Pass => {
                solvers[ai].register_pass(p, left, right);
            }
        }
    }
}

fn print_board(state: &GameState) {
    if state.board.is_empty() {
        println!("Board: [Empty]");
    } else {
        print!("Board: ");
        let mut out = String::new();
        // Construct a visual layout of the plays
        for i in 0..state.board.history_len as usize {
            let play = state.board.history[i];
            let tile = Tile::from_index(play.tile_idx);
            let s_str = format!("[{}-{}]", tile.suit1(), tile.suit2());
            if play.side == 0 {
                out = format!("{}{}", s_str, out);
            } else {
                out = format!("{}{}", out, s_str);
            }
        }
        println!("{}", out);
        println!("Ends: Left = {}, Right = {}", state.board.left_suit, state.board.right_suit);
    }
}

fn format_hand(hand: dominant_core::bitmask::TileSet) -> String {
    let tiles: Vec<String> = hand.iter().map(|t| format!("[{}-{}]", t.suit1(), t.suit2())).collect();
    tiles.join(" ")
}
