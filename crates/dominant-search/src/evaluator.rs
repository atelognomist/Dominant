use dominant_core::state::{GameState, GameStatus};
use dominant_core::rules::Action;

/// Trait defining evaluation methods for states and actions.
pub trait StrategicEvaluator {
    /// Evaluates the value of a static game state for a specific player.
    ///
    /// Higher values indicate a stronger position.
    fn evaluate_state(&self, state: &GameState, player: u8) -> f32;

    /// Evaluates the strategic priority of an action.
    ///
    /// Higher values indicate preferred moves during rollouts or selection phases.
    fn evaluate_action(&self, state: &GameState, action: Action) -> f32;
}

/// A high-performance, rule-based heuristic evaluator.
#[derive(Clone, Debug, Default)]
pub struct HeuristicEvaluator;

impl HeuristicEvaluator {
    /// Creates a new `HeuristicEvaluator`.
    pub fn new() -> Self {
        HeuristicEvaluator
    }
}

impl StrategicEvaluator for HeuristicEvaluator {
    fn evaluate_state(&self, state: &GameState, player: u8) -> f32 {
        let p_idx = player as usize;
        match state.status {
            GameStatus::Won(winner) => {
                if winner == player {
                    10000.0
                } else {
                    -10000.0
                }
            }
            GameStatus::Blocked => {
                // Determine remaining points for all players
                let hand_points: [u16; 4] = [
                    state.hands[0].iter().map(|t| t.points() as u16).sum(),
                    state.hands[1].iter().map(|t| t.points() as u16).sum(),
                    state.hands[2].iter().map(|t| t.points() as u16).sum(),
                    state.hands[3].iter().map(|t| t.points() as u16).sum(),
                ];

                let my_points = hand_points[p_idx];
                let min_points = *hand_points.iter().min().unwrap_or(&0);

                if my_points == min_points {
                    // Check if there was a tie
                    let tie_count = hand_points.iter().filter(|&&pts| pts == min_points).count();
                    if tie_count == 1 {
                        5000.0 // Clear winner in block
                    } else {
                        1000.0 // Tied winner in block
                    }
                } else {
                    -5000.0 + (min_points as f32 - my_points as f32)
                }
            }
            GameStatus::Ongoing => {
                let mut score = 0.0;
                let hand = state.hands[p_idx];

                // 1. Point penalty: holding high points is risky.
                let points: f32 = hand.iter().map(|t| t.points() as f32).sum();
                score -= points * 1.5;

                // 2. Double penalty: doubles are harder to play in block dominoes.
                let mut double_count = 0;
                let mut suits = [false; 7];

                for tile in hand.iter() {
                    suits[tile.suit1() as usize] = true;
                    suits[tile.suit2() as usize] = true;
                    if tile.is_double() {
                        double_count += 1;
                    }
                }

                score -= double_count as f32 * 4.0;

                // 3. Suit diversity bonus: holding more distinct suits gives flexibility.
                let distinct_suits = suits.iter().filter(|&&has_suit| has_suit).count();
                score += distinct_suits as f32 * 6.0;

                score
            }
        }
    }

    fn evaluate_action(&self, _state: &GameState, action: Action) -> f32 {
        match action {
            Action::Play(tile, _) => {
                let mut score = tile.points() as f32;
                
                // Prioritize playing doubles to get rid of them early
                if tile.is_double() {
                    score += 20.0;
                }
                
                score
            }
            Action::Pass => -100.0, // Passing is forced and negative
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dominant_core::tile::Tile;
    use dominant_core::bitmask::TileSet;
    use dominant_core::board::Board;

    #[test]
    fn test_eval_won_state() {
        let eval = HeuristicEvaluator::new();
        let mut state = GameState::new_initial(42);
        
        state.status = GameStatus::Won(0);
        assert_eq!(eval.evaluate_state(&state, 0), 10000.0);
        assert_eq!(eval.evaluate_state(&state, 1), -10000.0);
    }

    #[test]
    fn test_eval_hand_diversity() {
        let eval = HeuristicEvaluator::new();
        let mut state = GameState::new_initial(42);

        // Hand 1: high points, low diversity
        let mut hand1 = TileSet::empty();
        hand1.insert(Tile::new(6, 6)); // double, 12 pts
        hand1.insert(Tile::new(5, 5)); // double, 10 pts
        hand1.insert(Tile::new(5, 6)); // 11 pts
        state.hands[0] = hand1; // pts = 33, doubles = 2, suits = 2 (5, 6)

        // Hand 2: low points, high diversity
        let mut hand2 = TileSet::empty();
        hand2.insert(Tile::new(0, 1)); // 1 pt, suits = 0, 1
        hand2.insert(Tile::new(2, 3)); // 5 pts, suits = 2, 3
        hand2.insert(Tile::new(4, 0)); // 4 pts, suits = 4, 0
        state.hands[1] = hand2; // pts = 10, doubles = 0, suits = 5 (0, 1, 2, 3, 4)

        let s1 = eval.evaluate_state(&state, 0);
        let s2 = eval.evaluate_state(&state, 1);

        // Hand 2 must be evaluated as much stronger than Hand 1
        assert!(s2 > s1);
    }

    #[test]
    fn test_eval_action() {
        let eval = HeuristicEvaluator::new();
        let state = GameState::new_initial(42);

        let double_play = Action::Play(Tile::new(6, 6), 0);
        let simple_play = Action::Play(Tile::new(1, 2), 0);

        // Dump double six (value = 12 + 20 = 32) vs play [1,2] (value = 3)
        assert!(eval.evaluate_action(&state, double_play) > eval.evaluate_action(&state, simple_play));
    }
}
