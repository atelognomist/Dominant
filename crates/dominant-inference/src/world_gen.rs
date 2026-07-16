use dominant_core::state::GameState;
use crate::csp::ConstraintSolver;
use crate::bayes::BayesianEstimator;

/// Orchestrates the generation of possible game states matching constraints and probability weights.
pub struct WorldGenerator;

impl WorldGenerator {
    /// Generates a set of `count` game states (worlds) by solving constraints and sampling
    /// according to Bayesian posterior probability weights.
    ///
    /// # Parameters
    /// * `reference_state`: The public game state containing the board, turn, and scores.
    /// * `solver`: The constraint solver containing pass and play constraints.
    /// * `bayes`: The Bayesian likelihood estimator.
    /// * `count`: Number of worlds to return.
    /// * `seed`: Random seed for shuffling.
    pub fn generate_weighted_worlds(
        reference_state: &GameState,
        solver: &ConstraintSolver,
        bayes: &BayesianEstimator,
        count: usize,
        seed: u64,
    ) -> Vec<GameState> {
        if count == 0 {
            return Vec::new();
        }

        // Determine hand sizes and boneyard size
        let mut hand_sizes = [0u8; 4];
        for p in 0..4 {
            hand_sizes[p] = reference_state.hands[p].count() as u8;
        }
        let boneyard_size = reference_state.boneyard.count() as u8;

        // Step 1: Generate a candidate pool.
        // We generate 5 times more candidates than requested to allow robust importance sampling.
        let pool_size = count * 5;
        let mut candidates = Vec::with_capacity(pool_size);
        let mut weights = Vec::with_capacity(pool_size);
        let mut total_weight = 0.0;

        let mut prng_state = seed;
        let mut next_seed = || {
            prng_state = prng_state.wrapping_add(0x9e3779b97f4a7c15);
            prng_state
        };

        for _ in 0..pool_size {
            let s = next_seed();
            if let Some(hands) = solver.solve_one(hand_sizes, boneyard_size, s) {
                // Construct GameState candidate
                let mut state = *reference_state;
                state.hands = hands;
                state.hash = state.recalculate_hash();

                let w = bayes.evaluate_world_weight(&hands);
                if w > 0.0 {
                    candidates.push(state);
                    weights.push(w);
                    total_weight += w;
                }
            }
        }

        // If no valid states were generated with non-zero weights (e.g. constraints contradictory or
        // likelihoods underflowed), fallback to uniform sampling of whatever the CSP solver produces.
        if candidates.is_empty() {
            let mut fallback = Vec::with_capacity(count);
            for i in 0..count {
                if let Some(hands) = solver.solve_one(hand_sizes, boneyard_size, seed + i as u64) {
                    let mut state = *reference_state;
                    state.hands = hands;
                    state.hash = state.recalculate_hash();
                    fallback.push(state);
                } else {
                    // Contradiction, return whatever we have
                    break;
                }
            }
            return fallback;
        }

        // Step 2: Importance Sampling (Roulette Wheel Selection)
        let mut sampled_worlds = Vec::with_capacity(count);
        let mut rng = seed ^ 0x5555555555555555;
        let mut next_float = || {
            rng = rng.wrapping_add(0x9e3779b97f4a7c15);
            let mut z = rng;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            let val = z ^ (z >> 31);
            // Map to [0.0, 1.0)
            (val as f64) / (u64::MAX as f64)
        };

        for _ in 0..count {
            let target = next_float() * total_weight;
            let mut cumulative = 0.0;
            let mut selected_idx = candidates.len() - 1;

            for (idx, &w) in weights.iter().enumerate() {
                cumulative += w;
                if target <= cumulative {
                    selected_idx = idx;
                    break;
                }
            }
            sampled_worlds.push(candidates[selected_idx]);
        }

        sampled_worlds
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dominant_core::tile::Tile;

    #[test]
    fn test_world_generation() {
        let reference_state = GameState::new_initial(42);
        let solver = ConstraintSolver::new();
        let bayes = BayesianEstimator::default();

        let count = 10;
        let worlds = WorldGenerator::generate_weighted_worlds(
            &reference_state,
            &solver,
            &bayes,
            count,
            123,
        );

        assert_eq!(worlds.len(), count);
        for world in worlds.iter() {
            assert_eq!(world.hands[0].count(), 7);
            assert_eq!(world.hands[1].count(), 7);
            assert_eq!(world.hands[2].count(), 7);
            assert_eq!(world.hands[3].count(), 7);
            // Verify structural correctness of the generated states
            assert_eq!(world.hash, world.recalculate_hash());
        }
    }
}
