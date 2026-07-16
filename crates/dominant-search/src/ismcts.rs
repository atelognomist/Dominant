use dominant_core::tile::Tile;
use dominant_core::state::{GameState, GameStatus};
use dominant_core::rules::{Action, GameRules, DoubleSixBlockRules};
use dominant_core::allocator::MemoryArena;
use dominant_inference::csp::ConstraintSolver;
use dominant_inference::bayes::BayesianEstimator;
use dominant_inference::world_gen::WorldGenerator;
use crate::evaluator::{StrategicEvaluator, HeuristicEvaluator};
use rayon::prelude::*;

/// A compact representation of actions within tree nodes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CompactAction {
    Play { tile_idx: u8, side: u8 },
    Pass,
}

impl CompactAction {
    pub fn from_action(action: Action) -> Self {
        match action {
            Action::Play(tile, side) => CompactAction::Play { tile_idx: tile.to_index(), side },
            Action::Pass => CompactAction::Pass,
        }
    }

    pub fn to_action(&self) -> Action {
        match *self {
            CompactAction::Play { tile_idx, side } => Action::Play(Tile::from_index(tile_idx), side),
            CompactAction::Pass => Action::Pass,
        }
    }
}

/// Represents a node in the Information Set search tree.
#[derive(Copy, Clone, Debug)]
pub struct MctsNode {
    pub parent_idx: u32,
    pub first_child: u32,
    pub num_children: u32,
    pub visit_count: u32,
    pub total_value: f32,
    pub action: CompactAction,
    pub active_player: u8,
}

impl Default for MctsNode {
    #[inline]
    fn default() -> Self {
        MctsNode {
            parent_idx: u32::MAX,
            first_child: 0,
            num_children: 0,
            visit_count: 0,
            total_value: 0.0,
            action: CompactAction::Pass,
            active_player: 0,
        }
    }
}

/// Configuration settings for the search orchestrator.
#[derive(Copy, Clone, Debug)]
pub struct SearchConfig {
    /// Number of parallel threads to use.
    pub threads: usize,
    /// Total number of rollouts/simulations.
    pub rollouts: usize,
    /// Exploration constant (C) for UCB1.
    pub exploration_constant: f32,
}

impl Default for SearchConfig {
    fn default() -> Self {
        SearchConfig {
            threads: 4,
            rollouts: 10000,
            exploration_constant: 1.414,
        }
    }
}

/// ISMCTS Search Orchestrator.
pub struct IsMctsEngine {
    rules: DoubleSixBlockRules,
    evaluator: HeuristicEvaluator,
}

impl Default for IsMctsEngine {
    #[inline]
    fn default() -> Self {
        IsMctsEngine {
            rules: DoubleSixBlockRules,
            evaluator: HeuristicEvaluator,
        }
    }
}

impl IsMctsEngine {
    /// Creates a new `IsMctsEngine`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Executes parallel ISMCTS search, returning the best Action.
    pub fn search(
        &self,
        root_state: &GameState,
        solver: &ConstraintSolver,
        bayes: &BayesianEstimator,
        config: SearchConfig,
        seed: u64,
    ) -> Action {
        let legal = self.rules.get_legal_actions(root_state);
        if legal.len() == 1 {
            return legal[0];
        }

        // Generate worlds upfront so workers share the same distribution pool
        let world_pool_size = 256;
        let worlds = WorldGenerator::generate_weighted_worlds(
            root_state,
            solver,
            bayes,
            world_pool_size,
            seed,
        );

        if worlds.is_empty() {
            return legal[0];
        }

        // Run search trees in parallel using Rayon (Root Parallelism)
        let rollouts_per_thread = config.rollouts / config.threads;

        let thread_results: Vec<Vec<(CompactAction, u32)>> = (0..config.threads)
            .into_par_iter()
            .map(|t_id| {
                let mut arena = MemoryArena::with_capacity(rollouts_per_thread * 8 + 10);
                self.run_local_search(
                    root_state,
                    &worlds,
                    rollouts_per_thread,
                    config.exploration_constant,
                    seed + t_id as u64 * 1000,
                    &mut arena,
                )
            })
            .collect();

        // Aggregate visit counts for each action
        let mut action_visits = vec![0u32; legal.len()];

        for results in thread_results.iter() {
            for &(compact_act, visits) in results.iter() {
                let act = compact_act.to_action();
                if let Some(pos) = legal.iter().position(|&x| x == act) {
                    action_visits[pos] += visits;
                }
            }
        }

        // Pick action with maximum aggregate visit count
        let mut best_idx = 0;
        let mut max_visits = 0;
        for (i, &v) in action_visits.iter().enumerate() {
            if v > max_visits {
                max_visits = v;
                best_idx = i;
            }
        }

        legal[best_idx]
    }

    /// Runs local ISMCTS on a thread-local arena.
    fn run_local_search(
        &self,
        root_state: &GameState,
        worlds: &[GameState],
        iterations: usize,
        exploration_constant: f32,
        seed: u64,
        arena: &mut MemoryArena<MctsNode>,
    ) -> Vec<(CompactAction, u32)> {
        // Initialize root node
        let root_idx = arena.alloc(MctsNode {
            parent_idx: u32::MAX,
            first_child: 0,
            num_children: 0,
            visit_count: 0,
            total_value: 0.0,
            action: CompactAction::Pass,
            active_player: root_state.current_turn,
        }).unwrap();

        let mut rng = seed;
        let mut next_idx = || {
            rng = rng.wrapping_add(0x9e3779b97f4a7c15);
            rng
        };

        for _ in 0..iterations {
            // 1. Sample a world from the pool
            let world_idx = (next_idx() as usize) % worlds.len();
            let mut world = worlds[world_idx];

            // 2. Selection phase
            let mut current_idx = root_idx;
            let mut path = Vec::with_capacity(16);
            path.push(current_idx);

            while arena.get(current_idx).num_children > 0 {
                let node = arena.get(current_idx);
                let mut best_child_idx = u32::MAX;
                let mut best_ucb = f32::NEG_INFINITY;

                for i in 0..node.num_children {
                    let child_idx = node.first_child + i;
                    let child = arena.get(child_idx);

                    // Check if this child's action is legal in our sampled world
                    if !self.is_action_legal_in_world(&child.action, &world) {
                        continue;
                    }

                    let ucb = if child.visit_count == 0 {
                        f32::INFINITY
                    } else {
                        let q = child.total_value;
                        let n_child = child.visit_count as f32;
                        let n_parent = node.visit_count as f32;
                        (q / n_child) + exploration_constant * (n_parent.ln() / n_child).sqrt()
                    };

                    if ucb > best_ucb {
                        best_ucb = ucb;
                        best_child_idx = child_idx;
                    }
                }

                if best_child_idx == u32::MAX {
                    // No legal actions in this world from this node
                    break;
                }

                current_idx = best_child_idx;
                path.push(current_idx);
                let child_action = arena.get(current_idx).action.to_action();
                let _ = self.rules.apply_action(&mut world, child_action);
            }

            // 3. Expansion phase
            let current_node = arena.get(current_idx);
            let mut expanded_idx = current_idx;

            if world.status == GameStatus::Ongoing && current_node.visit_count > 0 {
                // Expand node: generate all legal actions in this state
                let legal_actions = self.rules.get_legal_actions(&world);
                let k = legal_actions.len();

                if k > 0 {
                    // Allocate contiguous block in arena
                    let mut first_child = 0;
                    for i in 0..k {
                        let child_idx = arena.alloc(MctsNode {
                            parent_idx: current_idx,
                            first_child: 0,
                            num_children: 0,
                            visit_count: 0,
                            total_value: 0.0,
                            action: CompactAction::from_action(legal_actions[i]),
                            active_player: world.current_turn,
                        }).unwrap();
                        if i == 0 {
                            first_child = child_idx;
                        }
                    }

                    // SAFETY: Exclusive write to current node in thread-local arena.
                    unsafe {
                        let node_mut = arena.get_mut_unsafe(current_idx);
                        node_mut.first_child = first_child;
                        node_mut.num_children = k as u32;
                    }

                    // Pick one child that is legal in the current world
                    for i in 0..k {
                        let child_idx = first_child + i as u32;
                        if self.is_action_legal_in_world(&arena.get(child_idx).action, &world) {
                            expanded_idx = child_idx;
                            path.push(expanded_idx);
                            let child_action = arena.get(expanded_idx).action.to_action();
                            let _ = self.rules.apply_action(&mut world, child_action);
                            break;
                        }
                    }
                }
            }

            // 4. Playout phase (Heuristic Simulation)
            let result_val = self.playout(&mut world, root_state.current_turn % 2);

            // 5. Backpropagation phase
            for &node_idx in path.iter() {
                // SAFETY: Thread-local arena, exclusive update
                unsafe {
                    let node_mut = arena.get_mut_unsafe(node_idx);
                    node_mut.visit_count += 1;
                    
                    // Root team perspective
                    let active_team = node_mut.active_player % 2;
                    if active_team == (root_state.current_turn % 2) {
                        node_mut.total_value += result_val;
                    } else {
                        node_mut.total_value -= result_val;
                    }
                }
            }
        }

        // Return child actions and their visit counts
        let root = arena.get(root_idx);
        let mut results = Vec::with_capacity(root.num_children as usize);
        for i in 0..root.num_children {
            let child = arena.get(root.first_child + i);
            results.push((child.action, child.visit_count));
        }
        results
    }

    /// Evaluates if a compact action is legal in a world state.
    fn is_action_legal_in_world(&self, action: &CompactAction, world: &GameState) -> bool {
        let p = world.current_turn as usize;
        match *action {
            CompactAction::Play { tile_idx, side } => {
                let tile = Tile::from_index(tile_idx);
                if !world.hands[p].contains(tile) {
                    return false;
                }
                let (l, r) = world.board.can_play(tile);
                if world.board.is_empty() {
                    side == 2
                } else {
                    if side == 0 { l } else if side == 1 { r } else { false }
                }
            }
            CompactAction::Pass => {
                // Pass is only legal if the player has no playable tiles
                for tile in world.hands[p].iter() {
                    let (l, r) = world.board.can_play(tile);
                    if world.board.is_empty() || l || r {
                        return false;
                    }
                }
                true
            }
        }
    }

    /// Heuristic-guided playout to game completion.
    fn playout(&self, world: &mut GameState, root_team: u8) -> f32 {
        while world.status == GameStatus::Ongoing {
            let actions = self.rules.get_legal_actions(world);
            
            // Choose the action that maximizes the Heuristic Evaluator
            let mut best_action = actions[0];
            let mut best_val = f32::NEG_INFINITY;
            
            for &act in actions.iter() {
                let val = self.evaluator.evaluate_action(world, act);
                if val > best_val {
                    best_val = val;
                    best_action = act;
                }
            }

            let _ = self.rules.apply_action(world, best_action);
        }

        // Compute terminal partnership score difference
        let p0_score = world.player_scores[0] + world.player_scores[2];
        let p1_score = world.player_scores[1] + world.player_scores[3];

        if root_team == 0 {
            p0_score as f32 - p1_score as f32
        } else {
            p1_score as f32 - p0_score as f32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_completes() {
        let engine = IsMctsEngine::new();
        let state = GameState::new_initial(12345);
        let solver = ConstraintSolver::new();
        let bayes = BayesianEstimator::default();

        let config = SearchConfig {
            threads: 2,
            rollouts: 100,
            exploration_constant: 1.414,
        };

        let action = engine.search(&state, &solver, &bayes, config, 999);
        // Assert that the engine returned a valid legal play action (Initial play on empty board)
        match action {
            Action::Play(_, side) => assert_eq!(side, 2),
            Action::Pass => panic!("Root player should not pass on game start"),
        }
    }
}
