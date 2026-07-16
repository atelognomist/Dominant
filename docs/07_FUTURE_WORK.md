Status: DRAFT
Version: 1.0.0
Last Updated: 2026-07-15
Authority: Chief Software Architect
Depends On: docs/03_IMPLEMENTATION_PLAN.md
Required Reading: None

# 07 Future Work: Long-Term Development Roadmap

---

## 1. Overview of Future Extensions

While Phase I establishes a high-performance algorithmic baseline, the long-term roadmap for the Dominant engine involves integrating neural networks, pre-computed databases, and distributed search systems.

```
           +---------------------------------------------+
           |           DOMINANT ENGINE PHASE I           |
           +----------------------+----------------------+
                                  |
         +------------------------+------------------------+
         |                                                 |
         v                                                 v
+--------+--------+                               +--------+--------+
| Neural Networks |                               | Pre-Computed    |
| (AlphaZero style|                               | Databases       |
|  ISMCTS Policy) |                               | (Endgames/Books)|
+--------+--------+                               +--------+--------+
         |                                                 |
         +------------------------+------------------------+
                                  |
                                  v
           +----------------------+----------------------+
           |          DISTRIBUTED CLOUD SEARCH           |
           +----------------------+----------------------+
                                  |
                                  v
           +----------------------+----------------------+
           | GUI, Analysis Tools, & Cheat Detection API  |
           +---------------------------------------------+
```

---

## 2. Neural Network Integration & Self-Play RL

To surpass human capabilities, we plan to replace the hand-crafted heuristic evaluator with a deep neural network trained via reinforcement learning.

### 2.1. Dual-Network Architecture (Policy and Value)
We will implement a neural network (similar to AlphaZero but adapted for information sets):
*   **Policy Head ($\mathbf{p}$):** Output a probability distribution over the 8 possible actions to prioritize high-value moves during the MCTS selection phase.
*   **Value Head ($v$):** Output a scalar value representing the expected game score from the current state, replacing the need for random rollouts.

### 2.2. Training Pipeline via PyO3
1.  **Self-Play Generator (Rust):** The Rust engine runs fast self-play matches using the neural network to guide the search.
2.  **Data Export:** Game states, MCTS visit distributions, and final scores are written to a binary file format.
3.  **Model Training (Python/PyTorch):** Python scripts load the game data and update the network parameters using gradient descent. The updated model is then re-loaded into the Rust engine for the next generation of self-play.

---

## 3. Opening Books & Endgame Databases

Pre-computing optimal play databases saves CPU cycles during games and improves search accuracy.

### 3.1. Opening Books
*   **Structure:** A lookup table indexing the first 3 moves of the game.
*   **Method:** Run deep, high-rollout ISMCTS runs on all initial starting hands ($3,182,448$ combinations for Double-Six partners) and save the optimal opening moves.

### 3.2. Endgame Databases (EGD)
*   **Structure:** An exact value database for scenarios where $\le 12$ tiles remain in play.
*   **Method:** Perform retrograde analysis to calculate the exact minimax value for every hand distribution and board layout.
*   **Benefit:** The search engine immediately stops searching and queries the database when entering the endgame phase, achieving instant, perfect play.

---

## 4. Distributed Search and Cloud Scale

To scale search capabilities across multiple machines:

*   **Work Partitioning:** A master node samples worlds and distributes them to worker nodes.
*   **Worker Execution:** Worker nodes run local ISMCTS iterations on the assigned worlds.
*   **Aggregation:** Workers return visit counts and win scores to the master node, which aggregates the results to select the best move.

---

## 5. Cheat and Collusion Detection

In online partner dominoes, collusion (sharing hidden hand information via backchannels) is a common issue.
*   **Method:** Dominant can analyze game history to calculate the probability that a player's move sequence assumed knowledge of their partner's hand.
*   **Collusion Metric:** If a player's actions consistently align with a specific set of partner-held tiles that they had no logical way of knowing, the engine flags the match for suspicious behavior.

---

## 6. Graphical User Interface (GUI) and Analysis Tools

We plan to build a desktop GUI using Tauri (Rust back-end, React front-end) to make the engine accessible to users:
*   **Play Mode:** Play against different versions of the AI.
*   **Analysis Mode:** Load game logs (in PGN/JSON format) and view step-by-step win probabilities, optimal moves, and belief states.
*   **Interactive Belief Viewer:** A visual display showing what the AI thinks you have in your hand, highlighting predicted tile distributions in real time.
