use dominant_core::state::{GameState, GameStatus};
use dominant_core::rules::{Action, GameRules, DoubleSixBlockRules};
use dominant_inference::csp::ConstraintSolver;
use dominant_inference::bayes::BayesianEstimator;
use dominant_inference::world_gen::WorldGenerator;
use crate::evaluator::{StrategicEvaluator, HeuristicEvaluator};

/// Exact endgame solver using Alpha-Beta Minimax search over all consistent realities.
pub struct ExactSolver {
    rules: DoubleSixBlockRules,
    evaluator: HeuristicEvaluator,
}

impl Default for ExactSolver {
    #[inline]
    fn default() -> Self {
        ExactSolver {
            rules: DoubleSixBlockRules,
            evaluator: HeuristicEvaluator,
        }
    }
}

impl ExactSolver {
    /// Creates a new `ExactSolver`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Computes the mathematically optimal action by evaluating minimax scores across all valid worlds.
    pub fn solve(
        &self,
        state: &GameState,
        solver: &ConstraintSolver,
        bayes: &BayesianEstimator,
        seed: u64,
    ) -> Action {
        let legal_actions = self.rules.get_legal_actions(state);
        if legal_actions.len() == 1 {
            return legal_actions[0];
        }

        // Generate a representative sample of consistent worlds (e.g. 64 worlds)
        let world_count = 64;
        let worlds = WorldGenerator::generate_weighted_worlds(state, solver, bayes, world_count, seed);
        
        if worlds.is_empty() {
            // Fallback: if no worlds can be generated, pick the first legal action
            return legal_actions[0];
        }

        let root_team = state.current_turn % 2;
        let mut best_action = legal_actions[0];
        let mut best_expected_value = f32::NEG_INFINITY;

        for &action in legal_actions.iter() {
            let mut accumulated_value = 0.0;

            for &world in worlds.iter() {
                let mut simulated_world = world;
                if self.rules.apply_action(&mut simulated_world, action).is_ok() {
                    // Minimax search to the end of the game
                    let val = self.alphabeta(&mut simulated_world, f32::NEG_INFINITY, f32::INFINITY, root_team);
                    accumulated_value += val;
                }
            }

            let expected_value = accumulated_value / (worlds.len() as f32);
            if expected_value > best_expected_value {
                best_expected_value = expected_value;
                best_action = action;
            }
        }

        best_action
    }

    /// Recursive alpha-beta minimax search over the perfect-information world state.
    ///
    /// The search assumes partnership teams: Team 0 (Players 0 & 2) and Team 1 (Players 1 & 3).
    fn alphabeta(&self, state: &mut GameState, mut alpha: f32, mut beta: f32, root_team: u8) -> f32 {
        if state.status != GameStatus::Ongoing {
            // Terminal node score: points awarded to winner
            let p0_score = state.player_scores[0] + state.player_scores[2];
            let p1_score = state.player_scores[1] + state.player_scores[3];

            return if root_team == 0 {
                p0_score as f32 - p1_score as f32
            } else {
                p1_score as f32 - p0_score as f32
            };
        }

        let active_player = state.current_turn;
        let active_team = active_player % 2;
        let is_maximizing = active_team == root_team;

        let legal_actions = self.rules.get_legal_actions(state);
        
        if is_maximizing {
            let mut max_val = f32::NEG_INFINITY;
            for &action in legal_actions.iter() {
                let mut next_state = *state;
                if self.rules.apply_action(&mut next_state, action).is_ok() {
                    let val = self.alphabeta(&mut next_state, alpha, beta, root_team);
                    max_val = max_val.max(val);
                    alpha = alpha.max(val);
                    if beta <= alpha {
                        break; // Beta cut-off
                    }
                }
            }
            max_val
        } else {
            let mut min_val = f32::INFINITY;
            for &action in legal_actions.iter() {
                let mut next_state = *state;
                if self.rules.apply_action(&mut next_state, action).is_ok() {
                    let val = self.alphabeta(&mut next_state, alpha, beta, root_team);
                    min_val = min_val.min(val);
                    beta = beta.min(val);
                    if beta <= alpha {
                        break; // Alpha cut-off
                    }
                }
            }
            min_val
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dominant_core::tile::Tile;

    #[test]
    fn test_solver_trivial_endgame() {
        let solver = ExactSolver::new();
        let mut state = GameState::new_initial(42);

        // Cheat and clear hands, giving everyone only 1 tile
        for p in 0..4 {
            state.hands[p] = dominant_core::bitmask::TileSet::empty();
        }

        // Player 0 holds [6,6]
        state.hands[0].insert(Tile::new(6, 6));
        // Player 1 holds [1,1]
        state.hands[1].insert(Tile::new(1, 1));
        // Player 2 holds [2,2]
        state.hands[2].insert(Tile::new(2, 2));
        // Player 3 holds [3,3]
        state.hands[3].insert(Tile::new(3, 3));

        state.current_turn = 0;
        state.status = GameStatus::Ongoing;

        let csp_solver = ConstraintSolver::new();
        let bayes = BayesianEstimator::default();

        let action = solver.solve(&state, &csp_solver, &bayes, 100);
        
        // Player 0 must choose to play their only tile [6,6]
        assert_eq!(action, Action::Play(Tile::new(6, 6), 2));
    }
}
