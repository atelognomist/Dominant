// ================================================================
// DOMINANT ENGINE — Browser-Side Game Engine
// Full domino game logic, belief tracking, and AI opponent
// ================================================================

(function () {
    'use strict';

    // ---- TILE UTILITIES ----
    const TILE_TO_SUITS = [];
    for (let s1 = 0; s1 <= 6; s1++) {
        for (let s2 = s1; s2 <= 6; s2++) {
            TILE_TO_SUITS.push([s1, s2]);
        }
    }

    // Precomputed suit masks: SUIT_MASKS[s] = set of tile indices containing suit s
    const SUIT_MASKS = new Array(7).fill(null).map(() => new Set());
    for (let idx = 0; idx < 28; idx++) {
        const [s1, s2] = TILE_TO_SUITS[idx];
        SUIT_MASKS[s1].add(idx);
        SUIT_MASKS[s2].add(idx);
    }

    function tileIndex(s1, s2) {
        const lo = Math.min(s1, s2), hi = Math.max(s1, s2);
        const start = (lo * (15 - lo)) >> 1;
        return start + (hi - lo);
    }

    function tilePoints(idx) {
        const [s1, s2] = TILE_TO_SUITS[idx];
        return s1 + s2;
    }

    function isDouble(idx) {
        const [s1, s2] = TILE_TO_SUITS[idx];
        return s1 === s2;
    }

    // ---- GAME STATE ----
    class GameState {
        constructor() {
            this.hands = [new Set(), new Set(), new Set(), new Set()];
            this.board = [];          // Array of { tileIdx, player, side }
            this.leftSuit = -1;
            this.rightSuit = -1;
            this.currentTurn = 0;
            this.passCount = 0;
            this.status = 'ongoing';  // 'ongoing' | 'blocked' | 'won_X'
            this.scores = [0, 0, 0, 0];
            this.moveCount = 0;
        }

        clone() {
            const s = new GameState();
            for (let p = 0; p < 4; p++) s.hands[p] = new Set(this.hands[p]);
            s.board = [...this.board];
            s.leftSuit = this.leftSuit;
            s.rightSuit = this.rightSuit;
            s.currentTurn = this.currentTurn;
            s.passCount = this.passCount;
            s.status = this.status;
            s.scores = [...this.scores];
            s.moveCount = this.moveCount;
            return s;
        }

        deal(seed) {
            // Fisher-Yates shuffle with simple PRNG
            let indices = Array.from({ length: 28 }, (_, i) => i);
            let prng = seed;
            const nextRand = () => {
                prng = (prng * 1103515245 + 12345) & 0x7fffffff;
                return prng;
            };
            for (let i = 27; i > 0; i--) {
                const j = nextRand() % (i + 1);
                [indices[i], indices[j]] = [indices[j], indices[i]];
            }
            for (let p = 0; p < 4; p++) {
                this.hands[p] = new Set();
                for (let t = 0; t < 7; t++) {
                    this.hands[p].add(indices[p * 7 + t]);
                }
            }

            // Find player with double-six
            const d6 = tileIndex(6, 6);
            for (let p = 0; p < 4; p++) {
                if (this.hands[p].has(d6)) { this.currentTurn = p; break; }
            }
        }

        getLegalActions() {
            if (this.status !== 'ongoing') return [];
            const hand = this.hands[this.currentTurn];
            const actions = [];

            for (const idx of hand) {
                const [s1, s2] = TILE_TO_SUITS[idx];
                if (this.board.length === 0) {
                    actions.push({ type: 'play', tileIdx: idx, side: 2 });
                } else {
                    if (s1 === this.leftSuit || s2 === this.leftSuit) {
                        actions.push({ type: 'play', tileIdx: idx, side: 0 });
                    }
                    if (s1 === this.rightSuit || s2 === this.rightSuit) {
                        actions.push({ type: 'play', tileIdx: idx, side: 1 });
                    }
                }
            }

            if (actions.length === 0) {
                actions.push({ type: 'pass' });
            }
            return actions;
        }

        applyAction(action) {
            if (action.type === 'play') {
                const idx = action.tileIdx;
                const [s1, s2] = TILE_TO_SUITS[idx];
                const p = this.currentTurn;

                this.hands[p].delete(idx);
                this.board.push({ tileIdx: idx, player: p, side: action.side });

                if (this.board.length === 1) {
                    this.leftSuit = s1;
                    this.rightSuit = s2;
                } else if (action.side === 0) {
                    this.leftSuit = (s1 === this.leftSuit) ? s2 : s1;
                } else {
                    this.rightSuit = (s1 === this.rightSuit) ? s2 : s1;
                }

                this.passCount = 0;

                if (this.hands[p].size === 0) {
                    this.status = 'won_' + p;
                    let pts = 0;
                    for (let opp = 0; opp < 4; opp++) {
                        if (opp !== p) {
                            for (const t of this.hands[opp]) pts += tilePoints(t);
                        }
                    }
                    this.scores[p] += pts;
                    return;
                }
            } else {
                this.passCount++;
                if (this.passCount >= 4) {
                    this.status = 'blocked';
                    const hp = [0, 1, 2, 3].map(p =>
                        [...this.hands[p]].reduce((s, t) => s + tilePoints(t), 0)
                    );
                    
                    let minVal = Math.min(...hp);
                    let winners = [];
                    for (let p = 0; p < 4; p++) {
                        if (hp[p] === minVal) winners.push(p);
                    }
                    
                    const hasTeamA = winners.some(w => w === 0 || w === 2);
                    const hasTeamB = winners.some(w => w === 1 || w === 3);
                    
                    if (hasTeamA && !hasTeamB) {
                        let winner = winners.includes(0) ? 0 : 2;
                        let pts = hp[1] + hp[3];
                        this.scores[winner] += pts;
                    } else if (hasTeamB && !hasTeamA) {
                        let winner = winners.includes(1) ? 1 : 3;
                        let pts = hp[0] + hp[2];
                        this.scores[winner] += pts;
                    }
                    return;
                }
            }

            this.currentTurn = (this.currentTurn + 1) % 4;
            this.moveCount++;
        }
    }

    // ---- BELIEF TRACKER ----
    class BeliefTracker {
        constructor() {
            // possible[p] = set of tile indices that player p could hold
            this.possible = [new Set(), new Set(), new Set(), new Set()];
            for (let p = 0; p < 4; p++) {
                for (let i = 0; i < 28; i++) this.possible[p].add(i);
            }
            this.known = new Array(28).fill(-1); // -1 = unknown, 0-3 = player, 5 = board
        }

        setKnown(player, tileIdx) {
            this.known[tileIdx] = player;
            for (let p = 0; p < 4; p++) {
                if (p !== player) this.possible[p].delete(tileIdx);
            }
        }

        registerPlay(player, tileIdx) {
            this.known[tileIdx] = 5;
            for (let p = 0; p < 4; p++) this.possible[p].delete(tileIdx);
        }

        registerPass(player, leftSuit, rightSuit) {
            if (leftSuit < 0 || leftSuit > 6) return;
            for (const idx of SUIT_MASKS[leftSuit]) this.possible[player].delete(idx);
            if (rightSuit >= 0 && rightSuit <= 6 && rightSuit !== leftSuit) {
                for (const idx of SUIT_MASKS[rightSuit]) this.possible[player].delete(idx);
            }
        }

        getProbabilityMatrix() {
            // Returns a 28 x 4 matrix of probabilities
            const matrix = [];
            for (let idx = 0; idx < 28; idx++) {
                const row = [0, 0, 0, 0];
                if (this.known[idx] >= 0 && this.known[idx] < 4) {
                    row[this.known[idx]] = 1.0;
                } else if (this.known[idx] === 5) {
                    // On board, all zero
                } else {
                    let count = 0;
                    for (let p = 0; p < 4; p++) {
                        if (this.possible[p].has(idx)) count++;
                    }
                    if (count > 0) {
                        for (let p = 0; p < 4; p++) {
                            if (this.possible[p].has(idx)) row[p] = 1.0 / count;
                        }
                    }
                }
                matrix.push(row);
            }
            return matrix;
        }
    }

    // ---- SIMPLE AI (Heuristic + 1-ply lookahead) ----
    function aiSelectAction(state, belief) {
        const actions = state.getLegalActions();
        if (actions.length <= 1) return actions[0];

        let bestAction = actions[0];
        let bestScore = -Infinity;

        for (const action of actions) {
            let score = 0;
            if (action.type === 'pass') {
                score = -50;
            } else {
                const pts = tilePoints(action.tileIdx);
                score += pts * 2; // Prefer dumping high points
                if (isDouble(action.tileIdx)) score += 15; // Dump doubles early
                
                const [s1, s2] = TILE_TO_SUITS[action.tileIdx];
                let suitsInHand = 0;
                for (const t of state.hands[state.currentTurn]) {
                    if (t === action.tileIdx) continue;
                    const [ts1, ts2] = TILE_TO_SUITS[t];
                    if (ts1 === s1 || ts2 === s1 || ts1 === s2 || ts2 === s2) suitsInHand++;
                }
                score += suitsInHand * 3;

                // Bayesian Belief weighting on suit openings
                let outerSuit = -1;
                if (state.board.length > 0) {
                    if (action.side === 0) {
                        outerSuit = (s1 === state.leftSuit) ? s2 : s1;
                    } else if (action.side === 1) {
                        outerSuit = (s1 === state.rightSuit) ? s2 : s1;
                    }
                }
                
                if (outerSuit >= 0) {
                    const nextPlayer = (state.currentTurn + 1) % 4;
                    const partnerPlayer = (state.currentTurn + 2) % 4;
                    const matrix = belief.getProbabilityMatrix();
                    
                    let oppProb = 0;
                    let partnerProb = 0;
                    
                    for (const idx of SUIT_MASKS[outerSuit]) {
                        const isPlayed = state.board.some(p => p.tileIdx === idx);
                        if (!isPlayed) {
                            oppProb += matrix[idx][nextPlayer];
                            partnerProb += matrix[idx][partnerPlayer];
                        }
                    }
                    
                    score -= oppProb * 8;
                    score += partnerProb * 6;
                }
            }
            if (score > bestScore) {
                bestScore = score;
                bestAction = action;
            }
        }
        return bestAction;
    }

    // ---- UI CONTROLLER ----
    let state = new GameState();
    let belief = new BeliefTracker();
    let selectedTile = null;
    let history = [];
    let isManualMode = false;
    let selectedSetupHand = new Set();
    let passes = [];

    const $ = (sel) => document.querySelector(sel);
    const $$ = (sel) => document.querySelectorAll(sel);

    function getPlayerSettings() {
        const settings = { 0: 'manual' }; // P0 is always manual
        $$('.player-type-select').forEach(el => {
            const player = parseInt(el.dataset.player);
            settings[player] = el.value;
        });
        return settings;
    }

    function initGame() {
        const seed = Math.floor(Math.random() * 1000000);
        state = new GameState();
        belief = new BeliefTracker();
        selectedTile = null;
        history = [];
        passes = [];
        state.deal(seed);

        // Human is player 0 — mark our tiles as known and others as NOT in our hand
        for (let idx = 0; idx < 28; idx++) {
            if (state.hands[0].has(idx)) {
                belief.setKnown(0, idx);
            } else {
                belief.possible[0].delete(idx);
            }
        }

        renderAll();

        // If it's an AI turn, schedule it
        const settings = getPlayerSettings();
        if (settings[state.currentTurn] === 'ai') {
            setTimeout(runAiTurns, 300);
        }
    }

    function renderAll() {
        renderPlayers();
        renderBoard();
        renderHand();
        renderActions();
        renderGameInfo();
        renderHistory();
        renderBeliefMatrix();
    }

    function renderPlayers() {
        for (let p = 0; p < 4; p++) {
            const card = $(`#player-${p}`);
            card.classList.toggle('active-turn', state.currentTurn === p && state.status === 'ongoing');
            $(`#p${p}-count`).textContent = `${state.hands[p].size} tiles`;
            $(`#p${p}-score`).textContent = state.scores[p];
        }
    }

    function createDominoElement(tileIdx, extraClasses = '') {
        const [s1, s2] = TILE_TO_SUITS[tileIdx];
        const el = document.createElement('div');
        el.className = `domino ${isDouble(tileIdx) ? 'is-double' : ''} ${extraClasses}`;
        el.dataset.tileIdx = tileIdx;
        el.innerHTML = `
            <div class="domino__half">${s2}</div>
            <div class="domino__divider"></div>
            <div class="domino__half">${s1}</div>
        `;
        return el;
    }

    function createBoardDominoElement(tileIdx, suitOnBoard, isLeftPlay) {
        const [s1, s2] = TILE_TO_SUITS[tileIdx];
        const isDb = s1 === s2;
        const el = document.createElement('div');
        el.dataset.tileIdx = tileIdx;
        
        if (isDb) {
            el.className = `domino is-double on-board`;
            el.innerHTML = `
                <div class="domino__half">${s2}</div>
                <div class="domino__divider"></div>
                <div class="domino__half">${s1}</div>
            `;
        } else {
            el.className = `domino horizontal on-board`;
            
            // The matching one is the inner suit (connects to the board).
            // The other one is the outer suit (new end).
            let inner = (s1 === suitOnBoard) ? s1 : s2;
            let outer = (s1 === suitOnBoard) ? s2 : s1;
            
            // For a left play, outer is on the left, inner is on the right.
            // For a right play, inner is on the left, outer is on the right.
            let leftHalf = isLeftPlay ? outer : inner;
            let rightHalf = isLeftPlay ? inner : outer;
            
            el.innerHTML = `
                <div class="domino__half">${leftHalf}</div>
                <div class="domino__divider"></div>
                <div class="domino__half">${rightHalf}</div>
            `;
        }
        return el;
    }

    function renderBoard() {
        const boardEl = $('#board');
        boardEl.innerHTML = '';
        if (state.board.length === 0) {
            boardEl.innerHTML = '<span class="muted" style="padding:20px; color:rgba(255,255,255,0.4)">No tiles played yet</span>';
            return;
        }

        const elements = [];
        let leftEnd = -1;
        let rightEnd = -1;

        for (let i = 0; i < state.board.length; i++) {
            const play = state.board[i];
            const tileIdx = play.tileIdx;
            const [s1, s2] = TILE_TO_SUITS[tileIdx];

            if (play.side === 2) {
                leftEnd = s1;
                rightEnd = s2;
                elements.push(createBoardDominoElement(tileIdx, s1, true));
            } else if (play.side === 0) {
                elements.unshift(createBoardDominoElement(tileIdx, leftEnd, true));
                leftEnd = (s1 === leftEnd) ? s2 : s1;
            } else {
                elements.push(createBoardDominoElement(tileIdx, rightEnd, false));
                rightEnd = (s1 === rightEnd) ? s2 : s1;
            }
        }

        for (const el of elements) {
            boardEl.appendChild(el);
        }
    }

    function renderHand() {
        const handEl = $('#hand');
        handEl.innerHTML = '';

        const settings = getPlayerSettings();
        const activePlayer = state.currentTurn;
        const isCurrentPlayerManual = settings[activePlayer] === 'manual';
        const handToRender = (isCurrentPlayerManual && state.status === 'ongoing') ? activePlayer : 0;

        const handTitle = $('#hand-title');
        if (handTitle) {
            const label = handToRender === 0 ? 'Your Hand (P0)' : handToRender === 2 ? "Partner's Hand (P2)" : `Player ${handToRender}'s Hand`;
            handTitle.textContent = label;
        }

        if (state.hands[handToRender].size === 0) {
            handEl.innerHTML = '<span class="muted">Hand is empty</span>';
            return;
        }

        const isMyTurn = (state.currentTurn === handToRender && state.status === 'ongoing');
        
        const playableTileIndices = new Set();
        if (isMyTurn) {
            const actions = state.getLegalActions();
            for (const act of actions) {
                if (act.type === 'play') playableTileIndices.add(act.tileIdx);
            }
        }

        const sorted = [...state.hands[handToRender]].sort((a, b) => a - b);
        for (const idx of sorted) {
            let extraClass = '';
            if (isMyTurn) {
                const isPlayable = playableTileIndices.has(idx);
                extraClass = isPlayable ? 'is-playable' : 'is-unplayable';
            }
            if (selectedTile === idx) extraClass += ' selected';

            const el = createDominoElement(idx, extraClass);
            
            if (isMyTurn) {
                const isPlayable = playableTileIndices.has(idx);
                el.addEventListener('click', () => {
                    if (isPlayable) {
                        selectedTile = (selectedTile === idx) ? null : idx;
                    } else {
                        selectedTile = null;
                    }
                    renderHand();
                    renderActions();
                });
            }
            handEl.appendChild(el);
        }
    }

    function renderActions() {
        const bar = $('#action-bar');
        bar.innerHTML = '';

        const settings = getPlayerSettings();
        const activePlayer = state.currentTurn;
        const isCurrentPlayerManual = settings[activePlayer] === 'manual';

        if (state.status !== 'ongoing' || !isCurrentPlayerManual) return;

        const actions = state.getLegalActions();

        if (actions.length === 1 && actions[0].type === 'pass') {
            const btn = document.createElement('button');
            btn.className = 'action-btn action-btn--pass';
            btn.textContent = 'Pass (no legal plays)';
            btn.addEventListener('click', () => {
                executeAction(actions[0]);
                const s = getPlayerSettings();
                if (!isManualMode && state.status === 'ongoing' && s[state.currentTurn] === 'ai') {
                    setTimeout(runAiTurns, 300);
                }
            });
            bar.appendChild(btn);
            return;
        }

        if (selectedTile === null) {
            bar.innerHTML = '<span class="muted">Select a tile from hand to play</span>';
            return;
        }

        const tileActions = actions.filter(a => a.type === 'play' && a.tileIdx === selectedTile);

        if (tileActions.length === 0) {
            bar.innerHTML = '<span class="muted" style="color:var(--red)">Selected tile cannot be played</span>';
            return;
        }

        for (const action of tileActions) {
            const [s1, s2] = TILE_TO_SUITS[action.tileIdx];
            const sideLabel = action.side === 0 ? 'Left' : action.side === 1 ? 'Right' : 'Place';
            const btn = document.createElement('button');
            btn.className = 'action-btn';
            btn.textContent = `Play [${s1}-${s2}] on ${sideLabel}`;
            btn.addEventListener('click', () => {
                executeAction(action);
                const s = getPlayerSettings();
                if (!isManualMode && state.status === 'ongoing' && s[state.currentTurn] === 'ai') {
                    setTimeout(runAiTurns, 300);
                }
            });
            bar.appendChild(btn);
        }
    }

    function executeAction(action) {
        const turn = state.currentTurn;
        const left = state.leftSuit;
        const right = state.rightSuit;

        // Update belief tracker
        if (action.type === 'play') {
            belief.registerPlay(turn, action.tileIdx);
        } else {
            belief.registerPass(turn, left, right);
            passes.push({ player: turn, left_suit: left, right_suit: right });
        }

        // Log history
        const playerLabel = turn === 0 ? 'You (P0)' : turn === 2 ? 'Partner (P2)' : `Player ${turn}`;
        if (action.type === 'play') {
            const [s1, s2] = TILE_TO_SUITS[action.tileIdx];
            let sideStr = '';
            if (action.side === 0) sideStr = 'on Left';
            else if (action.side === 1) sideStr = 'on Right';
            else sideStr = 'as Initial';
            history.push(`${playerLabel} played [${s1}-${s2}] ${sideStr}`);
        } else {
            history.push(`${playerLabel} passed`);
        }

        state.applyAction(action);
        selectedTile = null;

        renderAll();

        // If game is over, update status badge
        if (state.status !== 'ongoing') {
            updateStatusBadge();
            if (isManualMode) updateTrackerUI();
            return;
        }

        if (isManualMode) {
            updateTrackerUI();
        }
        // Note: AI chaining is handled by runAiTurns, not here
    }

    let mctsServerOnline = false;

    function fetchRecommendationForTurn(player, callback) {
        // If server is known offline, skip fetch entirely for speed
        if (!mctsServerOnline) {
            const action = aiSelectAction(state, belief);
            callback(action);
            return;
        }

        const boardReq = state.board.map(p => ({
            tile_idx: p.tileIdx,
            player: p.player,
            side: p.side
        }));

        const reqBody = {
            board: boardReq,
            hand: Array.from(state.hands[player]),
            current_turn: player,
            passes: passes
        };

        const controller = new AbortController();
        const timeoutId = setTimeout(() => controller.abort(), 8000);

        fetch('/recommend', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify(reqBody),
            signal: controller.signal
        })
        .then(res => {
            clearTimeout(timeoutId);
            if (!res.ok) throw new Error();
            return res.json();
        })
        .then(data => {
            let action;
            if (data.action_type === 'pass') {
                action = { type: 'pass' };
            } else {
                action = { type: 'play', tileIdx: data.tile_idx, side: data.side };
            }
            callback(action);
        })
        .catch(() => {
            clearTimeout(timeoutId);
            const action = aiSelectAction(state, belief);
            callback(action);
        });
    }

    function runAiTurns() {
        const settings = getPlayerSettings();
        if (state.status !== 'ongoing' || settings[state.currentTurn] !== 'ai') {
            renderAll();
            return;
        }

        fetchRecommendationForTurn(state.currentTurn, (action) => {
            executeAction(action);
            // Chain to next AI turn if needed
            const s = getPlayerSettings();
            if (state.status === 'ongoing' && s[state.currentTurn] === 'ai') {
                setTimeout(runAiTurns, 100);
            }
        });
    }

    function updateStatusBadge() {
        const badge = $('#game-status');
        if (state.status.startsWith('won')) {
            const winner = parseInt(state.status.split('_')[1]);
            badge.textContent = `Player ${winner} Won!`;
            badge.className = 'badge badge--green';
        } else if (state.status === 'blocked') {
            const hp = [0, 1, 2, 3].map(p =>
                [...state.hands[p]].reduce((s, t) => s + tilePoints(t), 0)
            );
            let minVal = Math.min(...hp);
            let winners = [];
            for (let p = 0; p < 4; p++) {
                if (hp[p] === minVal) winners.push(p);
            }
            const hasTeamA = winners.some(w => w === 0 || w === 2);
            const hasTeamB = winners.some(w => w === 1 || w === 3);
            
            if (hasTeamA && !hasTeamB) {
                badge.textContent = 'Blocked: Team A Wins!';
                badge.className = 'badge badge--green';
            } else if (hasTeamB && !hasTeamA) {
                badge.textContent = 'Blocked: Team B Wins!';
                badge.className = 'badge badge--green';
            } else {
                badge.textContent = 'Blocked: Tie!';
                badge.className = 'badge badge--orange';
            }
        }
    }

    function renderGameInfo() {
        const statusBadge = $('#game-status');
        if (state.status === 'ongoing') {
            statusBadge.textContent = 'Ongoing';
            statusBadge.className = 'badge badge--green';
        }
        $('#game-turn').textContent = state.status === 'ongoing' ? `Player ${state.currentTurn}` : '—';
        $('#game-moves').textContent = state.board.length;
        $('#game-ends').textContent = state.board.length > 0
            ? `${state.leftSuit} | ${state.rightSuit}`
            : '—';
    }

    function renderHistory() {
        const list = $('#history-list');
        list.innerHTML = '';
        const recent = history.slice(-20).reverse();
        for (const entry of recent) {
            const el = document.createElement('div');
            el.className = 'history-item';
            el.textContent = entry;
            list.appendChild(el);
        }
    }

    function renderBeliefMatrix() {
        const container = $('#belief-matrix');
        const matrix = belief.getProbabilityMatrix();

        let html = '<table class="belief-table"><thead><tr><th>Tile</th><th>P0 (You)</th><th>P1</th><th>P2</th><th>P3</th><th>Status</th></tr></thead><tbody>';

        for (let idx = 0; idx < 28; idx++) {
            const [s1, s2] = TILE_TO_SUITS[idx];
            const row = matrix[idx];
            const onBoard = belief.known[idx] === 5;
            const statusStr = onBoard ? '📋 Board' : (belief.known[idx] >= 0 ? `✋ P${belief.known[idx]}` : '❓ Unknown');

            html += `<tr><td style="font-weight:700;color:var(--text-primary)">[${s1}-${s2}]</td>`;
            for (let p = 0; p < 4; p++) {
                const val = row[p];
                let cls = 'belief-low';
                if (val >= 0.99) cls = 'belief-certain';
                else if (val >= 0.4) cls = 'belief-high';
                else if (val >= 0.15) cls = 'belief-mid';

                html += `<td><span class="belief-cell ${cls}">${val > 0 ? (val * 100).toFixed(0) + '%' : '—'}</span></td>`;
            }
            html += `<td style="font-size:0.75rem">${statusStr}</td></tr>`;
        }

        html += '</tbody></table>';
        container.innerHTML = html;
    }

    function renderAnalysis() {
        const grid = $('#analysis-grid');
        const actions = state.getLegalActions();

        if (state.status !== 'ongoing') {
            const teamA = state.scores[0] + state.scores[2];
            const teamB = state.scores[1] + state.scores[3];
            let outcomeStr = '';
            if (state.status.startsWith('won')) {
                const winner = parseInt(state.status.split('_')[1]);
                outcomeStr = `Player ${winner} Dominoed!`;
            } else if (state.status === 'blocked') {
                const hp = [0, 1, 2, 3].map(p =>
                    [...state.hands[p]].reduce((s, t) => s + tilePoints(t), 0)
                );
                let minVal = Math.min(...hp);
                let winners = [];
                for (let p = 0; p < 4; p++) {
                    if (hp[p] === minVal) winners.push(p);
                }
                const hasTeamA = winners.some(w => w === 0 || w === 2);
                const hasTeamB = winners.some(w => w === 1 || w === 3);
                if (hasTeamA && !hasTeamB) {
                    outcomeStr = `Blocked (Team A Wins round with lowest pips!)`;
                } else if (hasTeamB && !hasTeamA) {
                    outcomeStr = `Blocked (Team B Wins round with lowest pips!)`;
                } else {
                    outcomeStr = `Blocked (True Tie!)`;
                }
            }
            
            grid.innerHTML = `
                <div class="analysis-card">
                    <div class="analysis-card__title">Team A (P0 + P2)</div>
                    <div class="analysis-card__value">${teamA}</div>
                    <div class="analysis-card__label">Total Score</div>
                </div>
                <div class="analysis-card">
                    <div class="analysis-card__title">Team B (P1 + P3)</div>
                    <div class="analysis-card__value">${teamB}</div>
                    <div class="analysis-card__label">Total Score</div>
                </div>
                <div class="analysis-card">
                    <div class="analysis-card__title">Result</div>
                    <div class="analysis-card__value">${teamA > teamB ? 'Team A Wins' : teamA < teamB ? 'Team B Wins' : 'Draw'}</div>
                    <div class="analysis-card__label">${outcomeStr}</div>
                </div>
            `;
            return;
        }

        let html = '';
        html += `<div class="analysis-card"><div class="analysis-card__title">Legal Moves</div><div class="analysis-card__value">${actions.length}</div><div class="analysis-card__label">Available actions</div></div>`;
        html += `<div class="analysis-card"><div class="analysis-card__title">Hand Points</div><div class="analysis-card__value">${[...state.hands[0]].reduce((s, t) => s + tilePoints(t), 0)}</div><div class="analysis-card__label">Your remaining pip total</div></div>`;

        const unknownTiles = belief.known.filter(k => k === -1).length;
        html += `<div class="analysis-card"><div class="analysis-card__title">Hidden Tiles</div><div class="analysis-card__value">${unknownTiles}</div><div class="analysis-card__label">Tiles with unknown locations</div></div>`;
        html += `<div class="analysis-card"><div class="analysis-card__title">Moves Played</div><div class="analysis-card__value">${state.board.length}</div><div class="analysis-card__label">Total tiles on board</div></div>`;

        grid.innerHTML = html;
    }

    // ---- NAV PANEL SWITCHING ----
    $$('.nav-btn').forEach(btn => {
        btn.addEventListener('click', () => {
            $$('.nav-btn').forEach(b => b.classList.remove('active'));
            btn.classList.add('active');
            $$('.content-panel').forEach(p => p.classList.remove('active'));
            $(`#panel-${btn.dataset.panel}`).classList.add('active');
            if (btn.dataset.panel === 'analysis') renderAnalysis();
            if (btn.dataset.panel === 'belief') renderBeliefMatrix();
            if (btn.dataset.panel === 'setup') {
                if (selectedSetupHand.size === 0) {
                    initSetupTilePicker();
                }
            }
        });
    });

    // ---- MANUAL SETUP COMPANION ENGINE ----
    function initSetupTilePicker() {
        const grid = $('#tile-picker-grid');
        grid.innerHTML = '';
        selectedSetupHand.clear();

        for (let idx = 0; idx < 28; idx++) {
            const [s1, s2] = TILE_TO_SUITS[idx];
            const el = document.createElement('div');
            el.className = `domino ${s1 === s2 ? 'is-double' : ''}`;
            el.dataset.idx = idx;
            el.innerHTML = `
                <div class="domino__half">${s2}</div>
                <div class="domino__divider"></div>
                <div class="domino__half">${s1}</div>
            `;
            el.addEventListener('click', () => {
                if (selectedSetupHand.has(idx)) {
                    selectedSetupHand.delete(idx);
                } else {
                    if (selectedSetupHand.size >= 7) {
                        alert("You can select exactly 7 tiles for your hand.");
                        return;
                    }
                    selectedSetupHand.add(idx);
                }
                renderSetupTilePicker();
            });
            grid.appendChild(el);
        }
        renderSetupTilePicker();
    }

    function renderSetupTilePicker() {
        const countEl = $('#setup-selected-count');
        countEl.textContent = `${selectedSetupHand.size} / 7 selected`;

        $$('#tile-picker-grid .domino').forEach(el => {
            const idx = parseInt(el.dataset.idx);
            el.classList.toggle('picker-selected', selectedSetupHand.has(idx));
        });
    }

    function startManualGame() {
        if (selectedSetupHand.size !== 7) {
            alert("Please select exactly 7 tiles to start.");
            return;
        }

        // Initialize state manually
        state = new GameState();
        isManualMode = true;
        history = [];
        passes = [];
        selectedTile = null;

        // Player 0 hand
        state.hands[0] = new Set(selectedSetupHand);

        // Distribute remaining 21 tiles to players 1, 2, 3 (7 each) to satisfy GameState rules
        const remaining = [];
        for (let i = 0; i < 28; i++) {
            if (!selectedSetupHand.has(i)) remaining.push(i);
        }
        for (let p = 1; p < 4; p++) {
            state.hands[p] = new Set(remaining.slice((p - 1) * 7, p * 7));
        }

        // Set turn
        state.currentTurn = parseInt($('#setup-start-player').value);
        state.status = 'ongoing';
        state.board = [];
        state.leftSuit = -1;
        state.rightSuit = -1;
        state.passCount = 0;
        state.scores = [0, 0, 0, 0];

        // Initialize belief tracker
        belief = new BeliefTracker();
        for (let idx = 0; idx < 28; idx++) {
            if (state.hands[0].has(idx)) {
                belief.setKnown(0, idx);
            } else {
                belief.possible[0].delete(idx);
            }
        }

        // Hide auto AI Move button from header to avoid confusion in manual mode
        $('#btn-ai-move').classList.add('hidden');

        // Reveal helper panel
        $('#companion-helper-panel').classList.remove('hidden');

        renderAll();
        updateTrackerUI();

        // Switch panel to play panel to show the board
        $$('.nav-btn').forEach(b => b.classList.remove('active'));
        $('#nav-play').classList.add('active');
        $$('.content-panel').forEach(p => p.classList.remove('active'));
        $('#panel-play').classList.add('active');
    }

    function updateTrackerUI() {
        if (state.status !== 'ongoing') {
            $('#tracker-current-turn').textContent = 'Game Ended';
            $('#recommendation-value').innerHTML = '<span style="color:var(--orange)">Game finished! Reset or click "New Game" to start over.</span>';
            return;
        }

        const turn = state.currentTurn;
        $('#tracker-current-turn').textContent = `Player ${turn}` + (turn === 0 ? ' (You)' : turn === 2 ? ' (Partner)' : '');

        // Fetch MCTS Recommendation from Rust Server with local heuristic fallback
        const boardReq = state.board.map(p => ({
            tile_idx: p.tileIdx,
            player: p.player,
            side: p.side
        }));

        const reqBody = {
            board: boardReq,
            hand: Array.from(state.hands[state.currentTurn]),
            current_turn: state.currentTurn,
            passes: passes
        };

        $('#recommendation-value').innerHTML = '<span class="muted">Calculating recommendation via MCTS Expert...</span>';

        fetch('/recommend', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json'
            },
            body: JSON.stringify(reqBody)
        })
        .then(res => {
            if (!res.ok) throw new Error('HTTP error ' + res.status);
            return res.json();
        })
        .then(data => {
            let recStr = '';
            if (data.action_type === 'pass') {
                recStr = `<span class="badge badge--green" style="margin-right: 8px;">MCTS Expert</span> <span style="color:var(--red); font-weight:700;">Pass Turn</span>`;
            } else {
                const [s1, s2] = TILE_TO_SUITS[data.tile_idx];
                const sideStr = data.side === 0 ? 'Left' : data.side === 1 ? 'Right' : 'Initial';
                recStr = `<span class="badge badge--green" style="margin-right: 8px;">MCTS Expert</span> Play <strong style="color:var(--accent-light)">[${s1}-${s2}]</strong> on <strong style="color:var(--green)">${sideStr}</strong>`;
            }
            $('#recommendation-value').innerHTML = recStr;
        })
        .catch(err => {
            // Local fallback
            const action = aiSelectAction(state, belief);
            let recStr = '';
            if (action.type === 'pass') {
                recStr = `<span class="badge badge--orange" style="margin-right: 8px;">Local Heuristic</span> <span style="color:var(--red); font-weight:700;">Pass Turn</span>`;
            } else {
                const [s1, s2] = TILE_TO_SUITS[action.tileIdx];
                const side = action.side === 0 ? 'Left' : action.side === 1 ? 'Right' : 'Initial';
                recStr = `<span class="badge badge--orange" style="margin-right: 8px;">Local Heuristic</span> Play <strong style="color:var(--accent-light)">[${s1}-${s2}]</strong> on <strong style="color:var(--green)">${side}</strong>`;
            }
            $('#recommendation-value').innerHTML = recStr;
        });

        // Populate Tile options (remaining unplayed tiles that legally connect)
        const tileSelect = $('#tracker-tile-select');
        tileSelect.innerHTML = '';
        
        const played = new Set(state.board.map(p => p.tileIdx));
        const unplayed = [];

        if (turn === 0) {
            // My turn: I can only play tiles currently in my hand
            for (const idx of state.hands[0]) {
                if (!played.has(idx)) {
                    unplayed.push(idx);
                }
            }
        } else {
            // Other turns: They can play any unplayed tile EXCEPT those held in my hand
            for (let idx = 0; idx < 28; idx++) {
                if (!played.has(idx) && !state.hands[0].has(idx)) {
                    unplayed.push(idx);
                }
            }
        }

        // Filter unplayed pool to only include tiles that legally connect to the board
        const legalUnplayed = [];
        for (const idx of unplayed) {
            const [s1, s2] = TILE_TO_SUITS[idx];
            if (state.board.length === 0) {
                legalUnplayed.push(idx);
            } else {
                if (s1 === state.leftSuit || s2 === state.leftSuit || s1 === state.rightSuit || s2 === state.rightSuit) {
                    legalUnplayed.push(idx);
                }
            }
        }

        legalUnplayed.sort((a, b) => a - b);

        for (const idx of legalUnplayed) {
            const [s1, s2] = TILE_TO_SUITS[idx];
            const opt = document.createElement('option');
            opt.value = idx;
            opt.textContent = `[${s1}-${s2}]`;
            tileSelect.appendChild(opt);
        }

        updateTrackerSideOptions();
    }

    function updateTrackerSideOptions() {
        const tileSelect = $('#tracker-tile-select');
        const sideSelect = $('#tracker-side-select');
        if (!tileSelect || !sideSelect) return;

        const val = tileSelect.value;
        if (!val) {
            sideSelect.innerHTML = '';
            return;
        }

        const idx = parseInt(val);
        const [s1, s2] = TILE_TO_SUITS[idx];

        if (state.board.length === 0) {
            sideSelect.innerHTML = '<option value="2">Initial</option>';
        } else {
            let html = '';
            if (s1 === state.leftSuit || s2 === state.leftSuit) {
                html += '<option value="0">Left</option>';
            }
            if (s1 === state.rightSuit || s2 === state.rightSuit) {
                html += '<option value="1">Right</option>';
            }
            sideSelect.innerHTML = html;
        }
    }

    function submitTrackerAction() {
        if (state.status !== 'ongoing') return;

        const actionType = $('#tracker-action-type').value;
        const turn = state.currentTurn;
        let action;

        if (actionType === 'play') {
            const tileIdx = parseInt($('#tracker-tile-select').value);
            if (isNaN(tileIdx)) {
                alert("No legal tile selected.");
                return;
            }
            const side = parseInt($('#tracker-side-select').value);

            // Double check legality
            const [s1, s2] = TILE_TO_SUITS[tileIdx];
            if (state.board.length === 0) {
                if (side !== 2) {
                    alert("Illegal play: First move must be Initial.");
                    return;
                }
            } else {
                if (side === 0) {
                    if (s1 !== state.leftSuit && s2 !== state.leftSuit) {
                        alert("Illegal play: Tile does not connect to the Left end.");
                        return;
                    }
                } else if (side === 1) {
                    if (s1 !== state.rightSuit && s2 !== state.rightSuit) {
                        alert("Illegal play: Tile does not connect to the Right end.");
                        return;
                    }
                } else {
                    alert("Illegal play: Can only play Left or Right.");
                    return;
                }
            }

            action = { type: 'play', tileIdx, side };

            // Swap tile into player's hand representation to satisfy state rule validation
            if (!state.hands[turn].has(tileIdx)) {
                for (let p = 0; p < 4; p++) {
                    if (state.hands[p].has(tileIdx)) {
                        state.hands[p].delete(tileIdx);
                        break;
                    }
                }
                state.hands[turn].add(tileIdx);
            }
        } else {
            // Validate pass: if it's Player 0 (You), check if they have legal plays
            if (turn === 0) {
                const actions = state.getLegalActions();
                const hasPlay = actions.some(a => a.type === 'play');
                if (hasPlay) {
                    alert("Illegal pass: You have playable tiles in your hand.");
                    return;
                }
            }
            action = { type: 'pass' };
        }

        executeAction(action);
    }

    // ---- BUTTON HANDLERS ----
    $('#btn-new-game').addEventListener('click', () => {
        isManualMode = false;
        $('#btn-ai-move').classList.remove('hidden');
        $('#companion-helper-panel').classList.add('hidden');
        selectedSetupHand.clear();
        initGame();
    });

    $('#btn-ai-move').addEventListener('click', () => {
        if (state.status !== 'ongoing') return;
        
        const btn = $('#btn-ai-move');
        btn.disabled = true;
        btn.textContent = 'Thinking...';

        fetchRecommendationForTurn(state.currentTurn, (action) => {
            executeAction(action);
            btn.disabled = false;
            btn.textContent = 'AI Move';
            
            const settings = getPlayerSettings();
            if (state.status === 'ongoing' && settings[state.currentTurn] === 'ai') {
                setTimeout(runAiTurns, 300);
            }
        });
    });

    $$('.player-type-select').forEach(el => {
        el.addEventListener('change', () => {
            renderAll();
            if (state.status === 'ongoing') {
                const settings = getPlayerSettings();
                if (settings[state.currentTurn] === 'ai') {
                    runAiTurns();
                }
            }
        });
    });

    $('#btn-start-manual').addEventListener('click', startManualGame);
    $('#btn-tracker-submit').addEventListener('click', submitTrackerAction);
    $('#tracker-tile-select').addEventListener('change', updateTrackerSideOptions);

    $('#tracker-action-type').addEventListener('change', (e) => {
        if (e.target.value === 'pass') {
            $('#tracker-play-fields').classList.add('hidden');
        } else {
            $('#tracker-play-fields').classList.remove('hidden');
        }
    });

    function checkServerStatus() {
        const controller = new AbortController();
        const timeoutId = setTimeout(() => controller.abort(), 3000);

        fetch('/status', { signal: controller.signal })
        .then(res => {
            clearTimeout(timeoutId);
            return res.json();
        })
        .then(data => {
            if (data.status === 'ok') {
                mctsServerOnline = true;
                updateServerStatusUI(true);
            } else {
                mctsServerOnline = false;
                updateServerStatusUI(false);
            }
        })
        .catch(() => {
            clearTimeout(timeoutId);
            mctsServerOnline = false;
            updateServerStatusUI(false);
        });
    }

    function updateServerStatusUI(online) {
        const dot = $('#server-status-dot');
        const text = $('#server-status-text');
        const banner = $('#server-offline-banner');

        if (online) {
            if (dot) dot.style.background = '#22c55e'; // green
            if (text) {
                text.textContent = 'MCTS Online';
                text.classList.remove('muted');
            }
            if (banner) banner.classList.add('hidden');
        } else {
            if (dot) dot.style.background = '#ef4444'; // red
            if (text) {
                text.textContent = 'MCTS Offline';
                text.classList.add('muted');
            }
            if (banner && isManualMode) {
                banner.classList.remove('hidden');
            } else if (banner) {
                banner.classList.add('hidden');
            }
        }
    }

    $('#btn-copy-command').addEventListener('click', () => {
        navigator.clipboard.writeText('cargo run --bin server');
        const btn = $('#btn-copy-command');
        btn.textContent = 'Copied!';
        setTimeout(() => {
            btn.textContent = 'Copy';
        }, 1500);
    });

    // ---- BOOT ----
    initGame();
    checkServerStatus();
    setInterval(checkServerStatus, 5000);
})();
