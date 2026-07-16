Status: DRAFT
Version: 1.0.0
Last Updated: 2026-07-15
Authority: Chief Software Architect
Depends On: docs/01_ENGINE_SPEC.md, docs/02_AI_ARCHITECTURE.md
Required Reading: None

# 03 Implementation Plan: Compile-Safe Roadmap

---

## 1. Overview of Compilation Order

To ensure the repository compiles continuously at every step, development must proceed strictly from the lowest-level utilities up to the high-level application entry points. The implementation order is structured as follows:

```
[Level 1: Core Utilities]
  - tile.rs, bitmask.rs, allocator.rs, hash.rs
      v
[Level 2: Board & State Logic]
  - board.rs, state.rs, rules.rs, lib.rs (dominant-core)
      v
[Level 3: Constraint & Probability Engine]
  - csp.rs, bayes.rs, world_gen.rs, lib.rs (dominant-inference)
      v
[Level 4: AI & Search Engine]
  - evaluator.rs, transposition.rs, solver.rs, ismcts.rs, lib.rs (dominant-search)
      v
[Level 5: Interfaces]
  - dominant-py (Bindings), dominant-cli (CLI)
```

---

## 2. Level 1: Core Utilities (`dominant-core`)

### 2.1. File: `tile.rs`
*   **Purpose:** Bit-packed representation of a single domino tile.
*   **Dependencies:** None.
*   **Public Interface:**
    ```rust
    #[derive(Copy, Clone, Debug, Hash, PartialEq, Eq)]
    pub struct Tile(u8);
    impl Tile {
        pub fn new(suit1: u8, suit2: u8) -> Self;
        pub fn suit1(&self) -> u8;
        pub fn suit2(&self) -> u8;
        pub fn is_double(&self) -> bool;
        pub fn points(&self) -> u8;
        pub fn to_index(&self) -> u8;
        pub fn from_index(idx: u8) -> Self;
    }
    ```
*   **Private Responsibilities:** Bitwise packing and unpacking. Ensure `suit1` is always less than or equal to `suit2` (canonical form).
*   **Tests:**
    *   Test canonical sorting (`Tile::new(5, 3)` matches `Tile::new(3, 5)`).
    *   Test index roundtrips ($0 \to \text{[0,0]} \to 0$ and $27 \to \text{[6,6]} \to 27$).
*   **Completion Criteria:** $100\%$ test coverage of constructors and properties; compile succeeds.

### 2.2. File: `bitmask.rs`
*   **Purpose:** Bitmask representing collections of tiles (e.g., player hands, boneyard) for fast set operations.
*   **Dependencies:** `tile.rs`
*   **Public Interface:**
    ```rust
    #[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
    pub struct TileSet(pub u32);
    impl TileSet {
        pub fn empty() -> Self;
        pub fn full() -> Self;
        pub fn insert(&mut self, tile: Tile);
        pub fn remove(&mut self, tile: Tile);
        pub fn contains(&self, tile: Tile) -> bool;
        pub fn intersect(&self, other: TileSet) -> TileSet;
        pub fn union(&self, other: TileSet) -> TileSet;
        pub fn count(&self) -> u32;
        pub fn is_empty(&self) -> bool;
    }
    ```
*   **Private Responsibilities:** Use bitwise operations on `u32` value (where bit $N$ corresponds to `Tile::from_index(N)`).
*   **Tests:**
    *   Add and remove all 28 tiles.
    *   Set intersection, union, and difference.
*   **Completion Criteria:** Zero-allocation set operations compile and pass tests.

### 2.3. File: `allocator.rs`
*   **Purpose:** Custom pre-allocated arena allocator to eliminate heap allocations during search tree expansions.
*   **Dependencies:** None.
*   **Public Interface:**
    ```rust
    pub struct MemoryArena<T> { ... }
    impl<T: Default + Clone> MemoryArena<T> {
        pub fn with_capacity(capacity: usize) -> Self;
        pub fn alloc(&self, value: T) -> Option<u32>;
        pub fn get(&self, id: u32) -> &T;
        pub fn get_mut(&mut self, id: u32) -> &mut T;
        pub fn clear(&mut self);
    }
    ```
*   **Private Responsibilities:** Manage backing array, atomic index bump allocation for thread safety.
*   **Tests:**
    *   Verify allocation up to capacity.
    *   Verify allocation failure beyond capacity.
    *   Verify `clear` resets the allocator.
*   **Completion Criteria:** Zero heap allocations post-initialization.

### 2.4. File: `hash.rs`
*   **Purpose:** Zobrist hashing keys and incremental state hash calculations.
*   **Dependencies:** `tile.rs`
*   **Public Interface:**
    ```rust
    pub struct ZobristTable { ... }
    impl ZobristTable {
        pub fn hash_tile_placed(tile_idx: u8, side: u8) -> u64;
        pub fn hash_player_hand(player: u8, tile_idx: u8) -> u64;
        pub fn hash_active_player(player: u8) -> u64;
    }
    ```
*   **Private Responsibilities:** Thread-safe, lazily initialized table of 64-bit random integers.
*   **Tests:**
    *   Verify that hashing is deterministic.
    *   Verify that different state features yield distinct hash values (no collisions).
*   **Completion Criteria:** Hashing compiles with compile-time generated keys.

---

## 3. Level 2: Board & State Logic (`dominant-core`)

### 3.1. File: `board.rs`
*   **Purpose:** Represents the active domino board layout.
*   **Dependencies:** `tile.rs`, `bitmask.rs`
*   **Public Interface:**
    ```rust
    pub struct Board { ... }
    impl Board {
        pub fn new() -> Self;
        pub fn can_play(&self, tile: Tile) -> (bool, bool); // (Left side, Right side)
        pub fn play(&mut self, tile: Tile, side: u8);
        pub fn ends(&self) -> Option<(u8, u8)>;
    }
    ```
*   **Private Responsibilities:** Keep track of open suits. Maintain sequential history log of played tiles.
*   **Tests:**
    *   Play tiles on empty board.
    *   Verify illegal plays are blocked.
    *   Verify open suits update correctly on left and right ends.
*   **Completion Criteria:** Invariant of matching ends is verified at each play step.

### 3.2. File: `state.rs`
*   **Purpose:** Represents complete game state (public board, scores, private hands, boneyard).
*   **Dependencies:** `board.rs`, `bitmask.rs`
*   **Public Interface:**
    ```rust
    pub struct GameState { ... }
    pub enum GameStatus { Ongoing, Blocked, Won(u8) }
    ```
*   **Private Responsibilities:** State cloning, checking win/loss conditions, evaluating hand scores when game is blocked.
*   **Tests:**
    *   Apply legal moves and track turns.
    *   Detect blockage (all players pass consecutively) and verify correct winner calculation (player with fewest points).
*   **Completion Criteria:** Bounded struct size ($\le 128$ bytes), no heap references.

### 3.3. File: `rules.rs`
*   **Purpose:** Encapsulates rules for different game variants (Block vs. Draw).
*   **Dependencies:** `state.rs`
*   **Public Interface:**
    ```rust
    pub trait GameRules {
        fn get_legal_actions(&self, state: &GameState) -> SmallVec<[Action; 8]>;
        fn apply_action(&self, state: &mut GameState, action: Action) -> Result<(), RuleError>;
    }
    pub struct DoubleSixBlockRules;
    impl GameRules for DoubleSixBlockRules { ... }
    ```
*   **Private Responsibilities:** Rule checks (e.g., verifying players can only pass if they have no playable tiles in hand).
*   **Tests:**
    *   Correct listing of actions for block variation.
    *   Block improper passes (e.g. attempting to pass with playable tiles).
*   **Completion Criteria:** Core rules compile and pass validation tests.

---

## 4. Level 3: Constraint & Probability Engine (`dominant-inference`)

### 4.1. File: `csp.rs`
*   **Purpose:** Constraint Satisfaction Engine for deducing unknown tile locations.
*   **Dependencies:** `dominant-core`
*   **Public Interface:**
    ```rust
    pub struct ConstraintSolver { ... }
    impl ConstraintSolver {
        pub fn new() -> Self;
        pub fn register_pass(&mut self, player: u8, left: u8, right: u8);
        pub fn register_play(&mut self, player: u8, tile_idx: u8);
        pub fn solve_one(&self, seed: u64) -> Option<[TileSet; 4]>;
    }
    ```
*   **Private Responsibilities:** Arc consistency propagation, recursive backtracking search, domain reduction.
*   **Tests:**
    *   Verify player domains shrink when they pass.
    *   Verify solver produces hand allocations that match hand size requirements.
*   **Completion Criteria:** Backtracking solver executes in $< 1$ millisecond for standard mid-game scenarios.

### 4.2. File: `bayes.rs`
*   **Purpose:** Bayesian inference for weighting possible hand configurations.
*   **Dependencies:** `dominant-core`
*   **Public Interface:**
    ```rust
    pub struct BayesianEstimator { ... }
    impl BayesianEstimator {
        pub fn update_from_play(&mut self, player: u8, tile: Tile, legal_moves: &[Action]);
        pub fn get_likelihood(&self, hand: TileSet, player: u8) -> f64;
    }
    ```
*   **Private Responsibilities:** Tracking player action frequencies to weight play choices.
*   **Tests:**
    *   Verify player who plays double early receives higher weight for holding associated suit.
*   **Completion Criteria:** Probability updates are numerically stable and do not underflow.

### 4.3. File: `world_gen.rs`
*   **Purpose:** Combines CSP and Bayes to generate weighted world samples.
*   **Dependencies:** `csp.rs`, `bayes.rs`
*   **Public Interface:**
    ```rust
    pub struct WorldGenerator;
    impl WorldGenerator {
        pub fn generate_weighted_worlds(
            solver: &ConstraintSolver,
            bayes: &BayesianEstimator,
            count: usize,
            seed: u64,
        ) -> Vec<GameState>;
    }
    ```
*   **Private Responsibilities:** Sampling worlds using CSP, weighting, and normalizing weights.
*   **Tests:**
    *   Verify generated worlds conform to all known rules and passes.
*   **Completion Criteria:** Output list contains only valid, consistent game states.

---

## 5. Level 4: AI & Search Engine (`dominant-search`)

### 5.1. File: `evaluator.rs`
*   **Purpose:** Heuristic evaluator for fast rollout decisions and prior move probabilities.
*   **Dependencies:** `dominant-core`
*   **Public Interface:**
    ```rust
    pub trait StrategicEvaluator {
        fn evaluate_state(&self, state: &GameState, player: u8) -> f32;
        fn evaluate_action(&self, state: &GameState, action: Action) -> f32;
    }
    pub struct HeuristicEvaluator;
    ```
*   **Private Responsibilities:** Score-based evaluations, tile value counters.
*   **Tests:**
    *   Verify double-dumping action receives higher strategic value.
*   **Completion Criteria:** Pure functions with zero heap allocations, executing in $< 100$ nanoseconds.

### 5.2. File: `transposition.rs`
*   **Purpose:** Concurrent, lock-free Transposition Table.
*   **Dependencies:** `dominant-core`
*   **Public Interface:**
    ```rust
    pub struct TranspositionTable { ... }
    impl TranspositionTable {
        pub fn lookup(&self, hash: u64) -> Option<TranspositionEntry>;
        pub fn insert(&self, hash: u64, entry: TranspositionEntry);
    }
    ```
*   **Private Responsibilities:** Array of atomic records, lock-free read-write.
*   **Tests:**
    *   Verify parallel lookups and inserts are thread-safe and free from race conditions.
*   **Completion Criteria:** Zero locks used; operations scale linearly with CPU core counts.

### 5.3. File: `solver.rs`
*   **Purpose:** Exact solver for endgame scenarios.
*   **Dependencies:** `dominant-core`, `dominant-inference`
*   **Public Interface:**
    ```rust
    pub struct ExactSolver;
    impl ExactSolver {
        pub fn solve(&self, state: &GameState, solver: &ConstraintSolver) -> Action;
    }
    ```
*   **Private Responsibilities:** Perfect-information alpha-beta minimax search over all valid assignments.
*   **Tests:**
    *   Verify solver guarantees a win in simple 2-tile endgame setups.
*   **Completion Criteria:** Computes exact solution when unplayed tiles $\le 10$ in $< 100$ milliseconds.

### 5.4. File: `ismcts.rs`
*   **Purpose:** Information Set Monte Carlo Tree Search.
*   **Dependencies:** `dominant-core`, `dominant-inference`, `transposition.rs`, `evaluator.rs`
*   **Public Interface:**
    ```rust
    pub struct IsMctsEngine { ... }
    impl IsMctsEngine {
        pub fn search(&mut self, state: &GameState, solver: &ConstraintSolver, bayes: &BayesianEstimator) -> Action;
    }
    ```
*   **Private Responsibilities:** IS-UCB1 selection, expansion, simulation, backpropagation.
*   **Tests:**
    *   Verify AI avoids illegal plays in simulated paths.
*   **Completion Criteria:** Executes at least $10,000$ search iterations per second.

---

## 6. Level 5: Interfaces

### 6.1. File: `dominant-py/src/lib.rs`
*   **Purpose:** Python bindings for model training.
*   **Dependencies:** `dominant-core`, `dominant-inference`, `dominant-search`
*   **Public Interface:** Exposes `GameState`, `ConstraintSolver`, and `IsMctsEngine` objects to Python.
*   **Tests:**
    *   Verify Python script can initialize state and execute search without memory leaks.
*   **Completion Criteria:** Successful build of `.so` / `.pyd` dynamic library using PyO3.

### 6.2. File: `dominant-cli/src/main.rs`
*   **Purpose:** CLI interface for human-vs-AI play and benchmarking.
*   **Dependencies:** `dominant-core`, `dominant-inference`, `dominant-search`
*   **Tests:**
    *   CLI commands parse correctly.
*   **Completion Criteria:** CLI successfully runs matches and outputs performance reports.
