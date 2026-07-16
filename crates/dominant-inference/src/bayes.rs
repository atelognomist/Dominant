use dominant_core::tile::Tile;
use dominant_core::bitmask::TileSet;

/// Represents an observed play in the game history used for Bayesian weighting.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ObservedPlay {
    /// Index of the player who acted (0..3).
    pub player: u8,
    /// The tile that was played.
    pub tile: Tile,
    /// Left suit of the board before the play (255 if empty).
    pub left_suit: u8,
    /// Right suit of the board before the play (255 if empty).
    pub right_suit: u8,
}

/// Computes Bayesian likelihood weights for generated worlds.
#[derive(Clone, Debug)]
pub struct BayesianEstimator {
    /// History of observed play actions.
    pub plays: Vec<ObservedPlay>,
    /// Rationality parameter (higher beta means players are assumed to act more strategically).
    pub beta: f64,
}

impl Default for BayesianEstimator {
    #[inline]
    fn default() -> Self {
        BayesianEstimator {
            plays: Vec::with_capacity(28),
            beta: 0.5,
        }
    }
}

impl BayesianEstimator {
    /// Creates a new `BayesianEstimator` with the specified rationality parameter.
    pub fn new(beta: f64) -> Self {
        BayesianEstimator {
            plays: Vec::with_capacity(28),
            beta,
        }
    }

    /// Records a play observation.
    pub fn register_play(&mut self, player: u8, tile: Tile, left_suit: u8, right_suit: u8) {
        self.plays.push(ObservedPlay {
            player,
            tile,
            left_suit,
            right_suit,
        });
    }

    /// Computes the strategic evaluation score of a tile.
    ///
    /// Higher values indicate tiles that are strategically preferred to play early (e.g. doubles and high points).
    #[inline]
    pub fn evaluate_tile_heuristics(&self, tile: Tile) -> f64 {
        let pts = tile.points() as f64;
        if tile.is_double() {
            pts * 1.5 + 5.0
        } else {
            pts
        }
    }

    /// Evaluates the posterior probability weight of a concrete hand distribution (world).
    ///
    /// The weight is calculated as the product of the likelihoods of each player's moves
    /// reconstructed backward in time.
    pub fn evaluate_world_weight(&self, hands: &[TileSet; 4]) -> f64 {
        let mut current_hands = *hands;
        let mut total_log_weight = 0.0;

        // Reconstruct hands backward in time to evaluate likelihood at each turn.
        // We traverse the plays in reverse chronological order.
        for play in self.plays.iter().rev() {
            let p = play.player as usize;
            
            // Add the played tile back into the player's hand to get their hand state
            // *before* they made this play.
            current_hands[p].insert(play.tile);

            // Determine all legal actions this player could have taken from this hand
            let mut legal_tiles = Vec::with_capacity(7);
            
            for tile in current_hands[p].iter() {
                if play.left_suit == 255 {
                    // Board is empty, any tile is legal
                    legal_tiles.push(tile);
                } else {
                    let s1 = tile.suit1();
                    let s2 = tile.suit2();
                    if s1 == play.left_suit || s2 == play.left_suit || s1 == play.right_suit || s2 == play.right_suit {
                        legal_tiles.push(tile);
                    }
                }
            }

            // If for some reason the actual played tile is not marked as legal (should not happen
            // unless the world is invalid), assign minimum probability.
            if !legal_tiles.contains(&play.tile) {
                return 0.0;
            }

            if legal_tiles.len() <= 1 {
                // Only one choice was possible, so likelihood is 1.0 (log likelihood = 0)
                continue;
            }

            // Softmax likelihood calculation:
            // P(play) = exp(beta * Eval(play)) / sum( exp(beta * Eval(other)) )
            let play_val = self.evaluate_tile_heuristics(play.tile);
            let play_score = (self.beta * play_val).exp();

            let mut sum_score = 0.0;
            for &tile in legal_tiles.iter() {
                let val = self.evaluate_tile_heuristics(tile);
                sum_score += (self.beta * val).exp();
            }

            let likelihood = play_score / sum_score;
            total_log_weight += likelihood.ln();
        }

        total_log_weight.exp()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dominant_core::tile::Tile;

    #[test]
    fn test_bayes_eval_heuristics() {
        let est = BayesianEstimator::default();
        // [6,6] should have higher score than [1,1]
        assert!(est.evaluate_tile_heuristics(Tile::new(6, 6)) > est.evaluate_tile_heuristics(Tile::new(1, 1)));
        // Doubles should get a premium
        assert!(est.evaluate_tile_heuristics(Tile::new(2, 2)) > est.evaluate_tile_heuristics(Tile::new(1, 3)));
    }

    #[test]
    fn test_world_weighting() {
        let mut est = BayesianEstimator::new(1.0);
        
        let t1 = Tile::new(6, 6);
        let t2 = Tile::new(0, 0);

        // Player 0 plays [6,6] on an empty board (starts empty)
        est.register_play(0, t1, 255, 255);

        let mut hands_w1 = [TileSet::empty(); 4];
        // World 1: Player 0 held [6,6] and [0,0] (total points = 12)
        hands_w1[0].insert(t2); 

        let mut hands_w2 = [TileSet::empty(); 4];
        // World 2: Player 0 held [6,6] and [1,2] (total points = 3)
        hands_w2[0].insert(Tile::new(1, 2));

        // Evaluate world weights.
        let w1 = est.evaluate_world_weight(&hands_w1);
        let w2 = est.evaluate_world_weight(&hands_w2);

        // Both weights should be non-zero and valid
        assert!(w1 > 0.0);
        assert!(w2 > 0.0);
        
        // In World 1, Player 0 chose [6,6] (value = 23.0) over [0,0] (value = 5.0). Highly likely.
        // In World 2, Player 0 chose [6,6] (value = 23.0) over [1,2] (value = 3.0). Also likely.
        // Let's assert that world weights are computed correctly.
        assert_ne!(w1, w2);
    }
}
