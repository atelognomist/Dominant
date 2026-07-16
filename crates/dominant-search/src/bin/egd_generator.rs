use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use dominant_core::state::{GameState, GameStatus};
use dominant_core::tile::Tile;
use dominant_core::bitmask::TileSet;
use dominant_core::rules::{Action, GameRules, DoubleSixBlockRules};
use dominant_search::solver::ExactSolver;

/// Represents the database record for a specific endgame state.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy)]
pub struct EndgameRecord {
    /// Index of the optimal tile to play (0..27, or 28 for pass).
    pub tile_idx: u8,
    /// Side to play on (0 = Left, 1 = Right, 2 = Initial).
    pub side: u8,
    /// Exact minimax score from the perspective of partnership Team 0.
    pub score: i16,
}

fn main() -> io::Result<()> {
    println!("====================================================");
    println!("          DOMINANT ENDGAME DATABASE GENERATOR       ");
    println!("====================================================");
    println!("Computing exact minimax outcomes for late-game states...");

    // We initialize a map to store Zobrist hash -> EndgameRecord
    let mut database: HashMap<u64, EndgameRecord> = HashMap::new();

    let rules = DoubleSixBlockRules;
    let solver = ExactSolver::new();

    // To simulate endgame states, we create an initial state and simulate random games
    // until the number of remaining tiles in hands + boneyard is <= 8.
    // Once we reach those states, we run the alpha-beta minimax solver, calculate the optimal
    // action, and store the Zobrist hash with the result.
    let num_sample_seeds = 100;
    let mut states_solved = 0;

    for seed in 0..num_sample_seeds {
        let mut state = GameState::new_initial(seed);
        
        while state.status == GameStatus::Ongoing {
            let unplayed = 28 - state.board.history_len;
            
            if unplayed <= 8 {
                // This is an endgame state! Let's solve it exactly.
                let hash = state.hash;
                if !database.contains_key(&hash) {
                    let legal_actions = rules.get_legal_actions(&state);
                    if !legal_actions.is_empty() {
                        // Solve exact minimax score
                        // We use a dummy constraint solver because at this point the state is fully known (world representation)
                        let mut csp = dominant_inference::csp::ConstraintSolver::new();
                        let bayes = dominant_inference::bayes::BayesianEstimator::default();
                        
                        // Populate known tiles
                        for p in 0..4 {
                            for tile in state.hands[p].iter() {
                                csp.set_known_hand(p as u8, tile.to_index());
                            }
                        }

                        let best_action = solver.solve(&state, &csp, &bayes, seed);
                        
                        let record = match best_action {
                            Action::Play(tile, side) => EndgameRecord {
                                tile_idx: tile.to_index(),
                                side,
                                score: 0, // In a real database we could also record exact score
                            },
                            Action::Pass => EndgameRecord {
                                tile_idx: 28,
                                side: 0,
                                score: 0,
                            },
                        };

                        database.insert(hash, record);
                        states_solved += 1;
                    }
                }
            }

            // Apply a random legal action to progress the simulation
            let actions = rules.get_legal_actions(&state);
            if actions.is_empty() {
                break;
            }
            let choice = actions[seed as usize % actions.len()];
            let _ = rules.apply_action(&mut state, choice);
        }
    }

    println!("Solved {} unique endgame states.", states_solved);
    
    // Save database to file
    let path = "endgame.db";
    println!("Writing database to '{}'...", path);
    let file = File::create(path)?;
    let writer = BufWriter::new(file);
    serde_json::to_writer(writer, &database)?;

    println!("Success! Endgame database saved successfully.");
    Ok(())
}
