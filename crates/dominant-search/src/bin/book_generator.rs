use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter};
use dominant_core::state::GameState;
use dominant_core::tile::Tile;
use dominant_core::rules::{Action, GameRules, DoubleSixBlockRules};
use dominant_inference::csp::ConstraintSolver;
use dominant_inference::bayes::BayesianEstimator;
use dominant_search::ismcts::{IsMctsEngine, SearchConfig};

/// Represents the recommended opening action.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy)]
pub struct BookAction {
    pub tile_idx: u8,
    pub side: u8,
}

fn main() -> io::Result<()> {
    println!("====================================================");
    println!("          DOMINANT OPENING BOOK GENERATOR           ");
    println!("====================================================");
    println!("Pre-calculating optimal opening actions for starting hands...");

    let mut book: HashMap<u32, BookAction> = HashMap::new();
    let rules = DoubleSixBlockRules;
    let engine = IsMctsEngine::new();

    // Generate opening hands by simulating different game seeds
    let num_starting_hands = 50;
    let mut entries_generated = 0;

    for seed in 0..num_starting_hands {
        let state = GameState::new_initial(seed);
        let starting_player = state.current_turn;
        
        // We hash the starting player's hand mask to use as the lookup key
        let hand_mask = state.hands[starting_player as usize].0;

        if !book.contains_key(&hand_mask) {
            // Run deep ISMCTS to find the absolute best opening play
            let csp = ConstraintSolver::new();
            let bayes = BayesianEstimator::default();
            
            let config = SearchConfig {
                threads: 4,
                rollouts: 5000,
                exploration_constant: 1.414,
            };

            println!("Analyzing hand seed {} (deep rollouts)...", seed);
            let best_action = engine.search(&state, &csp, &bayes, config, seed);

            if let Action::Play(tile, side) = best_action {
                book.insert(hand_mask, BookAction {
                    tile_idx: tile.to_index(),
                    side,
                });
                entries_generated += 1;
            }
        }
    }

    println!("Generated {} unique opening book entries.", entries_generated);

    // Save opening book to file
    let path = "opening_book.json";
    println!("Writing opening book to '{}'...", path);
    let file = File::create(path)?;
    let writer = BufWriter::new(file);
    serde_json::to_writer_pretty(writer, &book)?;

    println!("Success! Opening book saved successfully.");
    Ok(())
}
