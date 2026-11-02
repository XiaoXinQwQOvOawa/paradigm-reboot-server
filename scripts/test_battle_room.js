/*
 * Offline sanity test for the battle Room logic (no MySQL needed).
 * Simulates two fake players and the exact 4.12 client message flow,
 * including the failure modes that used to wedge the room:
 *   1. chart_id casing mismatch between upload and selectedChartId
 *   2. play result missing entirely (client upload failure / wrong id)
 *   3. a player going silent mid-round (watchdog)
 * Run: node scripts/test_battle_room.js
 */
const assert = require("assert");
const { EventEmitter } = require("events");
const { Room } = require("../dist/plugins/battle/manager.js");

const sleep = ms => new Promise(r => setTimeout(r, ms));

async function waitFor(predicate, timeout = 4000, interval = 20) {
    const start = Date.now();
    while (Date.now() - start < timeout) {
        if (predicate()) return true;
        await sleep(interval);
    }
    return false;
}

function makePlayer(id, name) {
    return {
        id, username: name, usernameMask: "1",
        level: 1, rating: 1000, battleRating: 1000,
        isPrdOnline: false, isHiddenInfo: false, isHiddenRating: false,
        style: { skin: "para/default", bg: "BGDefault", title: "NWelcomeBack" },
        sent: [],
        sendMessage(msg) { this.sent.push(msg); },
        disconnect() {},
    };
}

function makeApp(log) {
    const results = [];
    return {
        results,
        log: {
            info: m => log.push(["info", m]),
            warn: (m, msg) => log.push(["warn", msg || m]),
            error: (e, m) => log.push(["error", String(m || e)]),
        },
        gameDataService: {
            getSongs: () => [
                { songId: "s/testa", charts: { detected: 1, invaded: 5, massive: 8 } },
                { songId: "s/testb", charts: { detected: 2, invaded: 6, massive: 9 } },
                { songId: "s/testc", charts: { detected: 3, invaded: 7, massive: 10 } },
                { songId: "s/testd", charts: { detected: 4, invaded: 8, massive: 11 } },
                { songId: "s/teste", charts: { detected: 5, invaded: 9, massive: 12 } },
                { songId: "s/testf", charts: { detected: 6, invaded: 10, massive: 12.5 } },
            ],
        },
        playService: {
            async getChartPlayByOnlyId(id) {
                return results.find(r => r._id === id) ?? null;
            },
            async getLatestPlaySince(userId, since) {
                return results
                    .filter(r => r.userId === userId && r.createdAt.getTime() >= since.getTime())
                    .sort((a, b) => b.createdAt - a.createdAt)[0] ?? null;
            },
        },
        models: {
            BattleParticipation: {
                async updateOne() { return { modifiedCount: 1 }; },
            },
        },
    };
}

async function setupRoom(app) {
    const p1 = makePlayer("user1", "alice");
    const p2 = makePlayer("user2", "bob");
    const room = new Room(app, [p1, p2], () => {});
    room.start();
    assert(await waitFor(() => p1.sent.some(m => m.action === "matchSuccess")), "matchSuccess p1");
    assert(await waitFor(() => p2.sent.some(m => m.action === "matchSuccess")), "matchSuccess p2");
    assert(room.onPlayerSetBan(p1, { data: { chartIndex: 0 } }), "ban p1");
    assert(room.onPlayerSetBan(p2, { data: { chartIndex: 1 } }), "ban p2");
    assert(await waitFor(() => !!room.selectedChartId), "annoFinnalChart / selectedChartId");
    assert(room.onPlayerReady(p1), "ready p1");
    assert(room.onPlayerReady(p2), "ready p2");
    assert(await waitFor(() => p1.sent.some(m => m.action === "allPlayerReady")), "allPlayerReady");
    return { room, p1, p2 };
}

(async () => {
    let failures = 0;
    async function scenario(name, fn) {
        try { await fn(); console.log(`PASS ${name}`); }
        catch (e) { failures++; console.log(`FAIL ${name}: ${e.message}`); }
    }

    // ---- Scenario 1: matching result + fallback for the other side ------
    await scenario("matching result + missing result fallback", async () => {
        const log = [];
        const app = makeApp(log);
        const { room, p1, p2 } = await setupRoom(app);
        const selected = room.selectedChartId;

        assert(room.onPlayerUpdateScore(p1, { data: { score: 500000, totalNote: 100, near: 1, received: 2, lost: 3, hasMiss: false } }), "updateScore");
        assert(p2.sent.some(m => m.action === "opponentScoreUpdate"), "opponentScoreUpdate");

        app.results.push({
            _id: "res1", userId: "user1", chartId: selected.toUpperCase(), // client casing differs
            score: 987654, createdAt: new Date(Date.now() - 5000),
            stats: { decrypted_plus: 10, decrypted: 20, received: 3, lost: 1 },
        });
        assert(await room.onPlayerDonePlaying(p1, { data: { resultId: "res1", judgeDetails: [1, 2, 3, 4] } }), "donePlaying p1");
        // second player's result is missing entirely -> must still be accepted
        assert(await room.onPlayerDonePlaying(p2, { data: { resultId: "res-missing", judgeDetails: [0, 0, 0, 0] } }), "donePlaying p2 fallback");

        assert(await waitFor(() => p1.sent.some(m => m.action === "gameOver")), "gameOver p1");
        const over1 = p1.sent.find(m => m.action === "gameOver");
        const over2 = p2.sent.find(m => m.action === "gameOver");
        assert(over2, "gameOver p2");
        assert(over1.data.isWin === true, "p1 wins by result");
        assert(over1.data.opponentScore.score === 0, "p2 fallback score 0");
        assert(over1.data.opponentScore.grade === "D", "p2 fallback grade D");
        assert.deepStrictEqual(over1.data.opponentJudgeDetails, [0, 0, 0, 0]);
        assert(over2.data.opponentScore.score === 987654, "p2 sees p1's uploaded result score");
        assert(log.some(l => l[0] === "warn" && String(l[1]).includes("not accepted")), "missing result warned");
    });

    // ---- Scenario 1b: fresh result for a different chart is still used --
    await scenario("fresh result with different chart id still used", async () => {
        const log = [];
        const app = makeApp(log);
        const { room, p1, p2 } = await setupRoom(app);
        app.results.push({
            _id: "res1", userId: "user1", chartId: "s/someotherchart/massive",
            score: 950000, createdAt: new Date(),
            stats: { decrypted_plus: 1, decrypted: 2, received: 3, lost: 4 },
        });
        assert(await room.onPlayerDonePlaying(p1, { data: { resultId: "res1", judgeDetails: [1, 1, 1, 1] } }), "donePlaying p1");
        assert(await room.onPlayerDonePlaying(p2, { data: { resultId: "missing", judgeDetails: [0, 0, 0, 0] } }), "donePlaying p2");
        assert(await waitFor(() => p1.sent.some(m => m.action === "gameOver")), "gameOver");
        const over1 = p1.sent.find(m => m.action === "gameOver");
        assert(over1.data.opponentScore.score === 0);
        const over2 = p2.sent.find(m => m.action === "gameOver");
        assert(over2.data.opponentScore.score === 950000, "result score used despite chart mismatch");
        assert(over2.data.opponentScore.grade === "AA", "grade from result score");
        assert(log.some(l => l[0] === "warn" && String(l[1]).includes("chart id mismatch")), "mismatch warned");
    });

    // ---- Scenario 1c: stale (pre-room) result must not be trusted -------
    await scenario("stale result falls back to recent play lookup", async () => {
        const log = [];
        const app = makeApp(log);
        const { room, p1, p2 } = await setupRoom(app);
        const selected = room.selectedChartId;
        room.onPlayerUpdateScore(p1, { data: { score: 777000, totalNote: 10, near: 0, received: 0, lost: 0, hasMiss: false } });
        app.results.push({
            _id: "res-old", userId: "user1", chartId: selected,
            score: 1009000, createdAt: new Date(Date.now() - 10 * 60_000),
            stats: { decrypted_plus: 0, decrypted: 0, received: 0, lost: 0 },
        });
        assert(await room.onPlayerDonePlaying(p1, { data: { resultId: "res-old", judgeDetails: [0, 0, 0, 0] } }), "donePlaying p1");
        assert(await room.onPlayerDonePlaying(p2, { data: { resultId: "missing", judgeDetails: [0, 0, 0, 0] } }), "donePlaying p2");
        assert(await waitFor(() => p2.sent.some(m => m.action === "gameOver")), "gameOver");
        const over2 = p2.sent.find(m => m.action === "gameOver");
        // no recent result exists, so the score falls back to the updateScore snapshot
        assert(over2.data.opponentScore.score === 777000, "live score snapshot used when no recent result exists");
        assert(log.some(l => l[0] === "warn" && String(l[1]).includes("not accepted")), "stale result warned");
    });

    // ---- Scenario 1d: wrong resultId but a recent result exists ---------
    await scenario("wrong resultId recovers the latest play result", async () => {
        const log = [];
        const app = makeApp(log);
        const { room, p1, p2 } = await setupRoom(app);
        app.results.push({
            _id: "res-latest", userId: "user1", chartId: "s/song/massive",
            score: 1002000, createdAt: new Date(),
            stats: { decrypted_plus: 4, decrypted: 5, received: 6, lost: 7 },
        });
        assert(await room.onPlayerDonePlaying(p1, { data: { resultId: "wrong-id", judgeDetails: [0, 0, 0, 0] } }), "donePlaying p1");
        assert(await room.onPlayerDonePlaying(p2, { data: { resultId: "missing", judgeDetails: [0, 0, 0, 0] } }), "donePlaying p2");
        assert(await waitFor(() => p2.sent.some(m => m.action === "gameOver")), "gameOver");
        const over2 = p2.sent.find(m => m.action === "gameOver");
        assert(over2.data.opponentScore.score === 1002000, "recent play result recovered");
        assert(over2.data.opponentScore.received === 6, "recent play stats recovered");
    });

    // ---- Scenario 2: both players silent -> watchdog ends round ---------
    await scenario("watchdog on silent players", async () => {
        const log = [];
        const app = makeApp(log);
        const { room, p1, p2 } = await setupRoom(app);
        room.players[0].lastSeen = Date.now() - 6 * 60_000;
        room.players[1].lastSeen = Date.now() - 6 * 60_000;
        assert(await waitFor(() => p1.sent.some(m => m.action === "gameOver")), "gameOver after watchdog");
        const over1 = p1.sent.find(m => m.action === "gameOver");
        assert(over1.data.isWin === null, "draw when both silent");
        assert(log.some(l => l[0] === "warn" && String(l[1]).includes("did not finish")), "silence warned");
    });

    // ---- Scenario 3: one side silent, other finishes --------------------
    await scenario("silent opponent forfeits, active player wins", async () => {
        const log = [];
        const app = makeApp(log);
        const { room, p1, p2 } = await setupRoom(app);
        const selected = room.selectedChartId;
        app.results.push({
            _id: "res1", userId: "user1", chartId: selected,
            score: 900000, createdAt: new Date(),
            stats: { decrypted_plus: 0, decrypted: 0, received: 0, lost: 0 },
        });
        assert(await room.onPlayerDonePlaying(p1, { data: { resultId: "res1", judgeDetails: [0, 0, 0, 0] } }), "donePlaying p1");
        room.players[1].lastSeen = Date.now() - 6 * 60_000;
        assert(await waitFor(() => p1.sent.some(m => m.action === "gameOver")), "gameOver for active player");
        const over1 = p1.sent.find(m => m.action === "gameOver");
        assert(over1.data.isWin === true, "active player wins against silent opponent");
    });

    // ---- Scenario 4: donePlaying retry idempotency ----------------------
    await scenario("donePlaying retry idempotent", async () => {
        const log = [];
        const app = makeApp(log);
        const { room, p1 } = await setupRoom(app);
        const selected = room.selectedChartId;
        app.results.push({ _id: "res1", userId: "user1", chartId: selected, score: 1, createdAt: new Date(), stats: { decrypted_plus: 0, decrypted: 0, received: 0, lost: 0 } });
        assert(await room.onPlayerDonePlaying(p1, { data: { resultId: "res1", judgeDetails: [0, 0, 0, 0] } }), "first donePlaying");
        assert(await room.onPlayerDonePlaying(p1, { data: { resultId: "res1", judgeDetails: [0, 0, 0, 0] } }), "retry same id accepted");
        assert(!await room.onPlayerDonePlaying(p1, { data: { resultId: "other", judgeDetails: [0, 0, 0, 0] } }), "different id rejected");
    });

    // ---- Scenario 5: opponent goes silent while we are still playing ---
    await scenario("still-playing player is told opponent went offline", async () => {
        const log = [];
        const app = makeApp(log);
        const { room, p1, p2 } = await setupRoom(app);
        room.players[1].lastSeen = Date.now() - 6 * 60_000;
        assert(await waitFor(() => p1.sent.some(m => m.action === "opponentOffline")), "opponentOffline to p1");
        const selected = room.selectedChartId;
        app.results.push({ _id: "res1", userId: "user1", chartId: selected, score: 900000, createdAt: new Date(), stats: { decrypted_plus: 0, decrypted: 0, received: 0, lost: 0 } });
        assert(await room.onPlayerDonePlaying(p1, { data: { resultId: "res1", judgeDetails: [0, 0, 0, 0] } }), "donePlaying p1 after opponent offline");
        assert(await waitFor(() => p1.sent.some(m => m.action === "gameOver")), "gameOver after p1 finishes");
        const over1 = p1.sent.find(m => m.action === "gameOver");
        assert(over1.data.isWin === true, "p1 wins by forfeit");
    });

    console.log(failures ? `${failures} scenario(s) failed` : "ALL PASS");
    process.exit(failures ? 1 : 0);
})();
