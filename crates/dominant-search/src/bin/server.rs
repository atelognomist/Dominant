use tiny_http::{Server, Response, Header, Method};
use serde::{Deserialize, Serialize};
use dominant_core::rules::{Action, GameRules, DoubleSixBlockRules};
use dominant_core::state::{GameState, GameStatus};
use dominant_core::tile::Tile;
use dominant_core::bitmask::TileSet;
use dominant_inference::ConstraintSolver;
use dominant_search::ismcts::{IsMctsEngine, SearchConfig};

#[derive(Deserialize, Debug)]
struct PlayReq {
    tile_idx: u8,
    player: u8,
    side: u8,
}

#[derive(Deserialize, Debug)]
struct PassReq {
    player: u8,
    left_suit: u8,
    right_suit: u8,
}

#[derive(Deserialize, Debug)]
struct RequestBody {
    board: Vec<PlayReq>,
    hand: Vec<u8>,
    current_turn: u8,
    passes: Vec<PassReq>,
}

#[derive(Serialize, Debug)]
struct ActionResponse {
    action_type: String, // "play" or "pass"
    tile_idx: u8,
    side: u8,
}

fn handle_recommend(body_str: &str) -> Result<ActionResponse, Box<dyn std::error::Error>> {
    let req: RequestBody = serde_json::from_str(body_str)?;

    let mut state = GameState::new_initial(42);
    let mut board = dominant_core::board::Board::default();
    let mut plays_count = [0; 4];

    // Reconstruct the board directly to avoid rules engine side-effects/panics
    for play in &req.board {
        let tile = Tile::from_index(play.tile_idx);
        let s1 = tile.suit1();
        let s2 = tile.suit2();

        if board.history_len == 0 {
            board.left_suit = s1;
            board.right_suit = s2;
        } else if play.side == 0 {
            board.left_suit = if s1 == board.left_suit { s2 } else { s1 };
        } else {
            board.right_suit = if s1 == board.right_suit { s2 } else { s1 };
        }

        board.played_mask.insert(tile);
        board.history[board.history_len as usize] = dominant_core::board::CompactPlay {
            tile_idx: play.tile_idx,
            player: play.player,
            side: play.side,
        };
        board.history_len += 1;
        plays_count[play.player as usize] += 1;
    }

    state.board = board;
    state.pass_count = 0;
    state.status = GameStatus::Ongoing;
    state.current_turn = req.current_turn;

    let mut solver = ConstraintSolver::new();

    // Determine the pool of remaining unplayed tiles
    let mut unplayed_pool = Vec::new();
    for idx in 0..28 {
        let tile = Tile::from_index(idx);
        if !state.board.played_mask.contains(tile) {
            unplayed_pool.push(idx);
        }
    }

    // Set the current player's known hand
    state.hands[req.current_turn as usize] = TileSet::empty();
    for &idx in &req.hand {
        let tile = Tile::from_index(idx);
        state.hands[req.current_turn as usize].insert(tile);
        solver.set_known_hand(req.current_turn, idx);

        if let Some(pos) = unplayed_pool.iter().position(|&x| x == idx) {
            unplayed_pool.remove(pos);
        }
    }

    // Distribute remaining unplayed tiles to other players to satisfy hand size invariants
    for p in 0..4 {
        if p == req.current_turn {
            continue;
        }
        state.hands[p as usize] = TileSet::empty();
        let target_size = 7 - plays_count[p as usize];
        for _ in 0..target_size {
            if let Some(idx) = unplayed_pool.pop() {
                let tile = Tile::from_index(idx);
                state.hands[p as usize].insert(tile);
            }
        }
    }

    // Register plays in the solver
    for play in &req.board {
        solver.register_play(play.player, play.tile_idx);
    }

    // Register all observed passes in the solver
    for pass in &req.passes {
        solver.register_pass(pass.player, pass.left_suit, pass.right_suit);
    }

    // Run the Information Set MCTS Search Engine (1000 rollouts)
    let engine = IsMctsEngine::new();
    let bayes = dominant_inference::BayesianEstimator::default();
    let config = SearchConfig {
        threads: 4,
        rollouts: 1000,
        exploration_constant: 1.414,
    };

    let action = engine.search(&state, &solver, &bayes, config, 42);

    match action {
        Action::Play(tile, side) => Ok(ActionResponse {
            action_type: "play".to_string(),
            tile_idx: tile.to_index(),
            side,
        }),
        Action::Pass => Ok(ActionResponse {
            action_type: "pass".to_string(),
            tile_idx: 0,
            side: 0,
        }),
    }
}

fn main() {
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".to_string());
    let server_addr = format!("0.0.0.0:{}", port);
    let server = match Server::http(&server_addr) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to bind server to {}: {}", server_addr, e);
            std::process::exit(1);
        }
    };
    println!("Dominant MCTS Solver Server listening on http://{}", server_addr);

    for mut request in server.incoming_requests() {
        let cors_origin = Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap();
        let cors_methods = Header::from_bytes(&b"Access-Control-Allow-Methods"[..], &b"POST, GET, OPTIONS"[..]).unwrap();
        let cors_headers = Header::from_bytes(&b"Access-Control-Allow-Headers"[..], &b"Content-Type"[..]).unwrap();

        if request.method() == &Method::Options {
            let response = Response::empty(200)
                .with_header(cors_origin)
                .with_header(cors_methods)
                .with_header(cors_headers);
            let _ = request.respond(response);
            continue;
        }

        if request.method() == &Method::Get {
            let url = request.url();
            if url == "/" || url == "/index.html" {
                if let Ok(html) = std::fs::read_to_string("gui/index.html") {
                    let response = Response::from_string(html)
                        .with_status_code(200)
                        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap())
                        .with_header(cors_origin);
                    let _ = request.respond(response);
                    continue;
                }
            } else if url == "/style.css" {
                if let Ok(css) = std::fs::read_to_string("gui/style.css") {
                    let response = Response::from_string(css)
                        .with_status_code(200)
                        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"text/css"[..]).unwrap())
                        .with_header(cors_origin);
                    let _ = request.respond(response);
                    continue;
                }
            } else if url == "/engine.js" {
                if let Ok(js) = std::fs::read_to_string("gui/engine.js") {
                    let response = Response::from_string(js)
                        .with_status_code(200)
                        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/javascript"[..]).unwrap())
                        .with_header(cors_origin);
                    let _ = request.respond(response);
                    continue;
                }
            } else if url == "/status" {
                let json_str = r#"{"status":"ok"}"#;
                let response = Response::from_string(json_str)
                    .with_status_code(200)
                    .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap())
                    .with_header(cors_origin)
                    .with_header(cors_methods)
                    .with_header(cors_headers);
                let _ = request.respond(response);
                continue;
            }
        }

        if request.method() == &Method::Post && request.url() == "/recommend" {
            let mut content = String::new();
            if let Err(e) = request.as_reader().read_to_string(&mut content) {
                let response = Response::from_string(format!("Read error: {}", e))
                    .with_status_code(400)
                    .with_header(cors_origin);
                let _ = request.respond(response);
                continue;
            }

            match handle_recommend(&content) {
                Ok(resp) => {
                    let json_str = serde_json::to_string(&resp).unwrap();
                    let response = Response::from_string(json_str)
                        .with_status_code(200)
                        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap())
                        .with_header(cors_origin)
                        .with_header(cors_methods)
                        .with_header(cors_headers);
                    let _ = request.respond(response);
                }
                Err(err) => {
                    let response = Response::from_string(format!("Error parsing or processing request: {}", err))
                        .with_status_code(400)
                        .with_header(cors_origin);
                    let _ = request.respond(response);
                }
            }
        } else {
            let response = Response::from_string("Not Found")
                .with_status_code(404)
                .with_header(cors_origin);
            let _ = request.respond(response);
        }
    }
}
