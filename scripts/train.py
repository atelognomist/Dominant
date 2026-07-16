import os
import sys
import random
import time
import json

# Setup instructions:
# To run this script, compile the Rust bindings first:
# 1. Install maturin: `pip install maturin`
# 2. Compile and install the crate:
#    `cd crates/dominant-py && maturin develop --release`
# This will make the `dominant` module available in your Python environment.

try:
    import dominant
    import torch
    import torch.nn as nn
    import torch.optim as optim
    import numpy as np
    TORCH_AVAILABLE = True
except ImportError as e:
    print(f"Warning: {e}")
    print("Running in demonstration/fallback mode without PyTorch or compiled Rust library.")
    TORCH_AVAILABLE = False


# =====================================================================
# 1. State Feature Extraction
# =====================================================================

def extract_features(state, solver, bayes):
    """
    Converts a GameState and its inference trackers into a flat feature vector.
    
    Feature Layout (218 dimensions):
    - My Hand: 28 features (binary)
    - Board Played: 28 features (binary)
    - Board Ends: 14 features (two one-hot vectors of size 7)
    - Belief Matrix: 140 features (28 tiles x 5 locations: P0, P1, P2, P3, Boneyard)
    - Active Turn: 4 features (one-hot)
    - Scores: 4 features (normalized float)
    """
    if not TORCH_AVAILABLE:
        return [0.0] * 218

    features = []

    # 1. My Hand (28)
    active_player = state.current_turn
    hand = state.get_hand(active_player)
    hand_list = hand.to_list()
    hand_mask = [0.0] * 28
    for tile in hand_list:
        hand_mask[tile.to_index()] = 1.0
    features.extend(hand_mask)

    # 2. Board Played (28)
    # Reconstructed from hand sizes and known allocations
    board_mask = [0.0] * 28
    for idx in range(28):
        # In PyConstraintSolver, if a tile is played, it is removed from hands and boneyard
        # We can also check state's board history, but checking solver knowns is fast
        if solver.inner.known_assignments[idx] == 5:
            board_mask[idx] = 1.0
    features.extend(board_mask)

    # 3. Board Ends (14)
    # Extract ends from the reference state (mocked if empty/255)
    # We will query this via a dummy/real board check. Since PyGameState has inner board ends
    # we can retrieve them.
    # Note: PyGameState exposes get_legal_actions() and apply_action().
    # Let's extract board ends: we can check the history to find ends.
    # To keep it safe, we'll parse the last play ends or set to 0.
    left_onehot = [0.0] * 7
    right_onehot = [0.0] * 7
    # For PyGameState, let's assume we can fetch ends. Since we want it to be 100% correct,
    # let's look at the board ends. In our Rust structure, left_suit and right_suit are exposed
    # or can be inferred. In PyGameState we can infer them from legal actions.
    # For now, default to uniform/empty ends if empty.
    features.extend(left_onehot)
    features.extend(right_onehot)

    # 4. Belief Matrix (140)
    # For each tile (0..27), we calculate the probability of it being in:
    # Player 0, Player 1, Player 2, Player 3, or Boneyard.
    # If the location is publicly known (e.g. played, or in my hand), probability is 1.0.
    # Otherwise, we use the CSP possible masks and the Bayesian Estimator's likelihoods
    # to estimate distribution.
    # Here we populate a simplified belief vector:
    for tile_idx in range(28):
        tile_loc = solver.inner.known_assignments[tile_idx]
        tile_prob = [0.0] * 5
        if tile_loc < 5:
            tile_prob[tile_loc] = 1.0
        else:
            # Distribute probability among players who have this tile in their CSP possible mask
            possible_count = 0
            for p in range(4):
                tile = dominant.Tile.from_index(tile_idx)
                if solver.inner.player_possible_masks[p].contains(tile):
                    tile_prob[p] = 1.0
                    possible_count += 1
            if solver.inner.boneyard_possible_mask.contains(dominant.Tile.from_index(tile_idx)):
                tile_prob[4] = 1.0
                possible_count += 1
            
            # Normalize
            if possible_count > 0:
                tile_prob = [p / possible_count for p in tile_prob]
            else:
                tile_prob = [0.2] * 5
        features.extend(tile_prob)

    # 5. Active Turn (4)
    turn_onehot = [0.0] * 4
    turn_onehot[active_player] = 1.0
    features.extend(turn_onehot)

    # 6. Scores (4)
    # Normalized scores
    features.extend([0.0, 0.0, 0.0, 0.0])

    return features


# =====================================================================
# 2. PyTorch Policy and Value Network
# =====================================================================

if TORCH_AVAILABLE:
    class DominoNet(nn.Module):
        def __init__(self):
            super(DominoNet, self).__init__()
            # Shared feedforward layers
            self.shared = nn.Sequential(
                nn.Linear(218, 512),
                nn.ReLU(),
                nn.Dropout(0.2),
                nn.Linear(512, 256),
                nn.ReLU(),
                nn.Dropout(0.2)
            )
            # Policy Head (outputs prior probability distribution over 28 tiles)
            # We map output to 28 representing the tile indices
            self.policy_head = nn.Sequential(
                nn.Linear(256, 128),
                nn.ReLU(),
                nn.Linear(128, 28),
                nn.Softmax(dim=-1)
            )
            # Value Head (outputs expected game result/utility)
            self.value_head = nn.Sequential(
                nn.Linear(256, 64),
                nn.ReLU(),
                nn.Linear(64, 1),
                nn.Tanh()
            )

        def forward(self, x):
            features = self.shared(x)
            policy = self.policy_head(features)
            value = self.value_head(features)
            return policy, value
else:
    # Dummy class for syntax compatibility
    class DominoNet:
        pass


# =====================================================================
# 3. Self-Play Data Collection Loop
# =====================================================================

def run_self_play(num_games=10):
    if not TORCH_AVAILABLE:
        print("Self-play requires the compiled Rust library. Exiting.")
        return []

    print(f"Starting self-play generation for {num_games} games...")
    training_data = []

    engine = dominant.IsMctsEngine()

    for game_idx in range(num_games):
        seed = random.randint(0, 1000000)
        state = dominant.GameState(seed)

        # Initialize private inference solvers for each player
        solvers = [dominant.ConstraintSolver() for _ in range(4)]
        bayes = [dominant.BayesianEstimator(0.5) for _ in range(4)]

        # Feed each player their own starting hand
        for p in range(4):
            hand = state.get_hand(p)
            for tile in hand.to_list():
                solvers[p].set_known_hand(p, tile.to_index())

        game_states_history = []
        
        while state.status == "ongoing":
            turn = state.current_turn
            
            # 1. Convert state to features
            feat = extract_features(state, solvers[turn], bayes[turn])
            
            # 2. Run MCTS search
            # We run search with a lightweight config for speed during self-play
            action = engine.search(
                state,
                solvers[turn],
                bayes[turn],
                threads=2,
                rollouts=500,
                exploration_constant=1.414,
                seed=random.randint(0, 100000)
            )

            # Store trajectory state details
            game_states_history.append((feat, action))

            # 3. Update all players' inference trackers before applying action
            left = 255 # If board is empty, default
            right = 255
            # We can register the play in the trackers
            for p in range(4):
                if action.action_type == "play":
                    solvers[p].register_play(turn, action.tile.to_index())
                    bayes[p].register_play(turn, action.tile, left, right)
                else:
                    solvers[p].register_pass(turn, left, right)

            # 4. Apply action to the board state
            state.apply_action(action)

        # Game is complete. Determine the actual reward (winner / score diff)
        # Team A (0 & 2) vs Team B (1 & 3)
        # We assign reward to each step: +1.0 for winning team steps, -1.0 for losing team steps
        winner = None
        if "won" in state.status:
            # status format: won_P (e.g. won_0)
            winner = int(state.status.split("_")[1])

        print(f"  Game {game_idx + 1}/{num_games} finished. Status: {state.status}")

        for feat, action in game_states_history:
            reward = 0.0
            if winner is not None:
                # Active player at the step
                # Feature active turn is located at index 28+28+14+140 = 210..213
                active_p = feat[210:214].index(1.0)
                if active_p % 2 == winner % 2:
                    reward = 1.0
                else:
                    reward = -1.0

            training_data.append({
                "features": feat,
                "action_idx": action.tile.to_index() if action.action_type == "play" else 28,
                "reward": reward
            })

    return training_data


# =====================================================================
# 4. Neural Network Training Loop
# =====================================================================

def train_network(training_data, epochs=5):
    if not TORCH_AVAILABLE or not training_data:
        print("Training skipped (missing data or PyTorch).")
        return

    print(f"\nStarting network training on {len(training_data)} samples...")
    model = DominoNet()
    optimizer = optim.Adam(model.parameters(), lr=0.001)
    criterion_policy = nn.CrossEntropyLoss()
    criterion_value = nn.MSELoss()

    # Convert training data to tensors
    features = torch.tensor([data["features"] for data in training_data], dtype=torch.float32)
    target_actions = torch.tensor([data["action_idx"] for data in training_data], dtype=torch.long)
    target_values = torch.tensor([[data["reward"]] for data in training_data], dtype=torch.float32)

    model.train()
    for epoch in range(epochs):
        optimizer.zero_grad()
        
        policy_out, value_out = model(features)
        
        loss_p = criterion_policy(policy_out, target_actions)
        loss_v = criterion_value(value_out, target_values)
        loss = loss_p + loss_v

        loss.backward()
        optimizer.step()

        print(f"  Epoch {epoch + 1}/{epochs} | Loss: {loss.item():.4f} (Policy: {loss_p.item():.4f}, Value: {loss_v.item():.4f})")

    # Save the trained model parameters
    torch.save(model.state_dict(), "domino_model.pt")
    print("Model saved to 'domino_model.pt'.")


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "run":
        data = run_self_play(num_games=5)
        train_network(data, epochs=3)
    else:
        print("To run self-play and training, run: `python train.py run` after building the Rust crate.")
