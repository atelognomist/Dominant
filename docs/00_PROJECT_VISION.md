Status: DRAFT
Version: 1.0.0
Last Updated: 2026-07-15
Authority: Chief Software Architect
Depends On: README.md
Required Reading: None

# 00 Project Vision: Dominant Engine

---

## 1. Mission Statement

The mission of the **Dominant Project** is to build the world’s most advanced, high-performance computational engine for imperfect-information dominoes. Dominant does not seek to mimic human intuition, card-counting strategies, or heuristic shortcuts. Instead, it is designed to exploit massive parallel computation, rigorous constraint satisfaction, Bayesian inference, and information-set search to calculate optimal strategies across thousands of simulated realities.

The core thesis of Dominant is that **uncertainty is a computational resource, not a barrier**. By combining exact mathematical reasoning with high-performance systems engineering, the Dominant engine will achieve super-human strategic play, serving as the definitive benchmark for imperfect-information reasoning engines.

---

## 2. Why Imperfect-Information Domino Deserves a New Engine

For decades, game AI research has been dominated by perfect-information games such as Chess, Shogi, and Go. Engines like Stockfish and AlphaGo have achieved super-human capabilities by exploiting deterministic search trees. However, these architectures fail in imperfect-information environments where the state of the world is partially hidden.

Dominoes (specifically variations like Block, Draw, and partners games like Texas Forty-Two or classic Double-Six) is a game of deep hidden information:
*   **Information Asymmetry:** A player knows only their own tiles and the public history of plays and passes. The remaining tiles are distributed among the other players' hands and the hidden deck (the boneyard).
*   **Logical Constraints (The "Pass" Action):** In dominoes, failing to play on a turn (passing) is not merely a passive action; it is a hard logical constraint. It reveals that the passing player holds zero tiles containing the suits currently exposed on the open ends of the board.
*   **Strategy Fusion:** Standard search algorithms that assume perfect information (such as minimax or alpha-beta search) fail when applied to average states (a technique known as "perfect information Monte Carlo" or PIMC). PIMC assumes the player can tailer their strategy to each specific layout of the hidden cards, which is impossible in practice. This leads to "strategy fusion" and "information leakage," making the AI make decisions based on information it shouldn't have.

Existing domino implementations rely on simple heuristics or basic Monte Carlo playouts that ignore these constraints. There is no modern, production-grade, zero-allocation, multi-threaded engine designed from the ground up to solve the specific constraints and probability distributions of dominoes. Dominant exists to fill this void.

---

## 3. Computational Philosophy

The design of the Dominant engine is guided by a clear computational philosophy:

### Search Realities, Not Guesses
The engine must not guess what tiles the opponent has. Instead, it must represent all mathematically possible worlds (distributions of hidden tiles) that satisfy the physical constraints of the game. It then evaluates actions across these valid worlds. 

### Constraint Satisfaction as the First Filter
Rather than generating random hand distributions and throwing away the invalid ones, the engine uses a Constraint Satisfaction Problem (CSP) solver. This solver treats the game history as a set of logical equations. Every play, draw, and pass narrows down the domain of possible tile assignments. By applying arc consistency and backtracking over these domains, the engine generates *only* valid worlds.

### Bayesian Inference for Weighting
Not all valid tile distributions are equally likely. A player’s choice to play a specific tile rather than another, or their timing in making a play, leaks information about their hand composition. Dominant uses Bayesian probability updates to assign weights to each generated world. The search engine prioritizes worlds that have a higher posterior probability of being the actual game state.

### Persistent Search Trees across Decisions
Information is revealed sequentially. Rather than throwing away the search tree after every turn, Dominant retains the search tree. It prunes branches that are rendered impossible by new information and refines the weights of the remaining branches, saving millions of CPU cycles.

---

## 4. Core Design Principles

To achieve both mathematical correctness and extreme computational performance, the Dominant engine must adhere to five design principles:

```
+-----------------------------------------------------------------------------+
|                             DESIGN PRINCIPLES                               |
+---------------------+-------------------------------------------------------+
| Zero Allocation     | No heap allocations in the search hot path.           |
+---------------------+-------------------------------------------------------+
| Cache Locality      | Layout data contiguously in memory to maximize cache  |
|                     | hits (L1/L2/L3).                                      |
+---------------------+-------------------------------------------------------+
| Mathematical Rigor  | Never bypass probability tracking with arbitrary      |
|                     | heuristics.                                           |
+---------------------+-------------------------------------------------------+
| Modular Isolation   | Strict boundaries between the rules engine, CSP       |
|                     | solver, and the search orchestrator.                  |
+---------------------+-------------------------------------------------------+
| Thread-Safe         | Lock-free read-only sharing of search trees and CSP   |
| Concurrency         | state across worker threads.                          |
+---------------------+-------------------------------------------------------+
```

---

## 5. Long-Term Vision

Dominant is planned to evolve through three distinct phases:

### Phase I: The Algorithmic Foundation (Current Scope)
Establish the core engine in Rust. This includes the deterministic rules engine, the CSP solver for hand inference, the Bayesian world generator, and the parallel ISMCTS search algorithm. We expose these features through high-performance Python bindings.

### Phase II: Super-Human Scale
Incorporate Deep Reinforcement Learning. Using the fast C/Rust engine as a simulator, train neural networks to estimate value functions (board evaluation) and policy distributions (move selection). Replace heuristic strategic evaluation with neural network inference, maintaining the MCTS search structure (similar to AlphaZero but adapted for ISMCTS).

### Phase III: The Global Standard
Deploy Dominant as a distributed cloud analysis tool and high-performance API. Developers, researchers, and game platforms will use Dominant to analyze domino matches, detect collusion, and train players.

---

## 6. What Success Looks Like

The success of the Dominant engine will be measured by concrete engineering and performance benchmarks:

1.  **Search Throughput:** The engine must execute at least $1,000,000$ single-threaded game state transitions per second on commodity hardware (e.g., an AMD Ryzen 9 5900X).
2.  **CSP Speed:** The constraint satisfaction engine must filter and generate $10,000$ valid, consistent hand distributions (worlds) in less than $5$ milliseconds, even in deep-game states with multiple passes.
3.  **Strategic Dominance:** The AI must win at least $65\%$ of matches against standard Heuristic/Minimax domino bots in double-blind testing.
4.  **Zero Leakage:** The engine must pass automated test suites designed to detect "information leakage" (i.e., verifying the AI never uses hidden information it cannot mathematically infer from the public history).
5.  **Memory Footprint:** The search engine must run with a fixed-size memory pool (Arena Allocation). Memory consumption must be predictable and bounded, avoiding any garbage collection or memory fragmentation issues.
