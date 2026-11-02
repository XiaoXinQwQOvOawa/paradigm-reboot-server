import { FastifyInstance } from "fastify";
import { WebSocket } from "@fastify/websocket";
import { randomUUID } from "crypto";
import { ClientBanChartMessage, ClientDonePlayingMessage, ClientUpdateScoreMessage, ServerMessage } from "./types";
import type { PlayResultLean } from "../../common/models/PlayResult";

export interface RoomScoreSnapshot {
    score: number;
    totalNote: number;
    near: number;
    received: number;
    lost: number;
    hasMiss: boolean;
}

// Chart ids are compared case-insensitively: the client composes them from its
// own difficulty-name table and has been observed to disagree in casing with
// the roster the server generated.
function normalizeChartId(chartId: string): string {
    return chartId.trim().toLowerCase();
}

export class Player {
    public readonly id: string;
    public readonly username: string;
    public readonly usernameMask: string;
    public level: number;
    public rating: number;
    public battleRating: number;
    public isPrdOnline = false;
    public isHiddenInfo = false;
    public isHiddenRating = false;
    public lastSeen = Date.now();
    public readonly style: { skin: string; bg: string; title: string; };
    private socket: WebSocket;
    private app: FastifyInstance;

    constructor(
        socket: WebSocket,
        userId: string,
        username: string,
        usernameMask: string,
        playerLevel: number,
        rating: number,
        battleRating: number,
        skin: string,
        background: string,
        title: string,
        app: FastifyInstance
    ) {
        this.socket = socket;
        this.id = userId;
        this.username = username;
        this.usernameMask = usernameMask;
        this.level = playerLevel;
        this.rating = rating;
        this.battleRating = battleRating;
        this.style = { skin, bg: background, title };
        this.app = app;
    }

    sendMessage(message: ServerMessage) {
        if (this.socket.readyState == 1) {
            message.nonce ??= randomUUID();
            this.socket.send(this.app.encryptPara(JSON.stringify(message)).toString("base64"));
        }
    }

    disconnect() {
        if (this.socket.readyState == 1) {
            this.socket.close();
        }
    }
}

export class Room {
    public readonly id: string;
    players: [Player, Player];

    // The 4.12 client sends donePlaying with the resultId of its
    // /play/upload_result submission and locks its result screen on
    // "uploading" until the room answers gameOver.  It only retries three
    // times (800 ms apart), so a strict server-side validation that silently
    // rejects the message wedges the room for both players.  Everything below
    // is written to always let the room finish.
    private static readonly CLOCK_TOLERANCE_MS = 60_000;
    // The client keeps a WS heartbeat running through the whole sale, so a
    // player that stops sending frames for this long is really gone.
    private static readonly PLAYER_SILENCE_TIMEOUT_MS = 90_000;
    // Once one side finished, the other side should follow within a chart.
    private static readonly OPPONENT_FINISH_GRACE_MS = 5 * 60_000;
    // Hard cap for a round; no Paradigm chart is anywhere near this long.
    private static readonly ROUND_TIMEOUT_MS = 10 * 60_000;

    private app: FastifyInstance;
    private state: "waiting" | "banning" | "ingame" | "finished" = "waiting";
    private roster: {
        trackList: string[];
        diffList: number[];
    } = {
        trackList: [],
        diffList: []
    };
    private playersBanned: [boolean, boolean] = [false, false];
    private playersReady: [boolean, boolean] = [false, false];
    private playersDisconnected: [boolean, boolean] = [false, false];
    private playersFinished: [boolean, boolean] = [false, false];
    private playersResultIds: [string?, string?] = [undefined, undefined];
    private playersJudgeDetails: [[number, number, number, number], [number, number, number, number]] = [[0, 0, 0, 0], [0, 0, 0, 0]];
    private bannedTrackIndexes: [number, number] = [-1, -1];
    private cleanupTimeout?: NodeJS.Timeout;
    private destroyed = false;
    private selectedChartId?: string;
    private startedAt = 0;
    private playersResults: [PlayResultLean?, PlayResultLean?] = [undefined, undefined];
    private playersLastScores: [RoomScoreSnapshot?, RoomScoreSnapshot?] = [undefined, undefined];
    private playersFinishedAt: [number, number] = [0, 0];

    constructor(app: FastifyInstance, players: [Player, Player], private onDestroy: () => void) {
        this.id = randomUUID();
        this.app = app;
        this.players = players;

        this.makeRoster();

        console.log(`Room ${this.id} created for ${players[0].username} and ${players[1].username}`);
    }

    public start() {
        this.begin().catch(error => {
            this.app.log.error(error, "Failed to start battle room");
            this.destroy();
        });
    }

    public getPlayerIndex(player: Player) {
        return this.players.indexOf(player);
    }

    public onPlayerSetBan(player: Player, message: ClientBanChartMessage) {
        const playerIndex = this.getPlayerIndex(player);
        if (this.destroyed || playerIndex == -1 || this.state !== "banning") return false;
        if (!Number.isInteger(message.data.chartIndex) || message.data.chartIndex < -1 || message.data.chartIndex >= this.roster.trackList.length) return false;
        if (this.playersBanned[playerIndex]) return this.bannedTrackIndexes[playerIndex] === message.data.chartIndex;

        this.playersBanned[playerIndex] = true;
        this.bannedTrackIndexes[playerIndex] = message.data.chartIndex;
        return true;
    }

    public onPlayerReady(player: Player) {
        const playerIndex = this.getPlayerIndex(player);
        if (this.destroyed || playerIndex == -1 || this.state !== "banning" || !this.selectedChartId) return false;

        this.playersReady[playerIndex] = true;
        return true;
    }

    public onPlayerUpdateScore(player: Player, message: ClientUpdateScoreMessage) {
        const playerIndex = this.getPlayerIndex(player);
        if (this.destroyed || playerIndex === -1 || this.state !== "ingame" || this.playersFinished[playerIndex]) return false;

        this.playersLastScores[playerIndex] = message.data;
        const oppositeIndex = 1 - playerIndex;
        this.players[oppositeIndex].sendMessage({
            status: "ok",
            action: "opponentScoreUpdate",
            data: message.data
        });
        return true;
    }

    public async onPlayerDonePlaying(player: Player, message: ClientDonePlayingMessage): Promise<boolean> {
        const playerIndex = this.getPlayerIndex(player);
        if (this.destroyed || playerIndex == -1 || this.playersDisconnected[playerIndex] || !["ingame", "finished"].includes(this.state)) return false;
        if (this.playersFinished[playerIndex]) {
            return this.playersResultIds[playerIndex] === message.data.resultId;
        }

        let result: PlayResultLean | null = null;
        try {
            result = await this.app.playService.getChartPlayByOnlyId(message.data.resultId);
        } catch (error) {
            this.app.log.error(error, `Room ${this.id}: failed to load play result ${message.data.resultId}`);
        }

        const ownedByPlayer = !!result && result.userId.toString() === player.id;
        const fresh = ownedByPlayer && result!.createdAt.getTime() >= this.startedAt - Room.CLOCK_TOLERANCE_MS;
        const chartMatches = ownedByPlayer && normalizeChartId(result!.chartId) === normalizeChartId(this.selectedChartId ?? "");

        if (fresh) {
            // Prefer the uploaded result even if its chart id does not match the
            // roster (client-side difficulty naming differences); the freshness
            // and ownership checks already prove it belongs to this round.
            this.playersResults[playerIndex] = result!;
            if (!chartMatches) {
                this.app.log.warn({
                    roomId: this.id,
                    player: player.username,
                    resultChartId: result!.chartId,
                    selectedChartId: this.selectedChartId ?? null,
                }, `Room ${this.id}: chart id mismatch for ${player.username}, using the uploaded result anyway`);
            }
        } else {
            // The result id was wrong or the upload is missing; the client may
            // still have stored a fresh play result of its own, so look it up.
            let latest: PlayResultLean | null = null;
            try {
                latest = await this.app.playService.getLatestPlaySince(player.id, new Date(this.startedAt - Room.CLOCK_TOLERANCE_MS));
            } catch (error) {
                this.app.log.error(error, `Room ${this.id}: failed to load latest play result for ${player.username}`);
            }
            if (latest) {
                this.playersResults[playerIndex] = latest;
            }
            this.app.log.warn({
                roomId: this.id,
                player: player.username,
                resultId: message.data.resultId,
                resultFound: !!result,
                resultUserId: result?.userId ?? null,
                resultChartId: result?.chartId ?? null,
                selectedChartId: this.selectedChartId ?? null,
                resultCreatedAt: result?.createdAt instanceof Date ? result.createdAt.toISOString() : null,
                startedAt: new Date(this.startedAt).toISOString(),
                fallbackResultId: latest?._id ?? null,
            }, `Room ${this.id}: battle result not accepted for ${player.username}, falling back to recent play result`);
        }
        this.playersResultIds[playerIndex] = message.data.resultId;
        this.playersJudgeDetails[playerIndex] = message.data.judgeDetails;
        this.playersFinished[playerIndex] = true;
        this.playersFinishedAt[playerIndex] = Date.now();
        return true;
    }

    public onPlayerDisconnect(player: Player) {
        console.log(`Room ${this.id}: Player ${player.username} disconnected`);
        const playerIndex = this.getPlayerIndex(player);
        if (this.destroyed || playerIndex == -1 || this.playersDisconnected[playerIndex]) return;

        this.playersDisconnected[playerIndex] = true;

        const oppositeIndex = 1 - playerIndex;
        if (this.state != "finished") {
            if (!this.playersDisconnected[oppositeIndex] && (this.state === "waiting" || this.state === "banning")) {
                this.players[oppositeIndex].sendMessage({
                    status: "ok",
                    action: "cancelMatch",
                    data: { reason: "OPPONENT_CANCEL" }
                });
            } else if (!this.playersDisconnected[oppositeIndex] && this.state === "ingame") {
                this.players[oppositeIndex].sendMessage({
                    status: "ok",
                    action: "opponentOffline",
                    data: { reason: "OPPONENT_CANCEL" }
                });
            }

            if (this.state !== "ingame") this.destroy();
        }
        if (this.playersDisconnected.every(Boolean)) this.destroy();
    }

    public destroy() {
        if (this.destroyed) return;
        this.destroyed = true;
        this.state = "finished";
        if (this.cleanupTimeout) clearTimeout(this.cleanupTimeout);
        this.onDestroy();
        this.players.forEach(p => p.disconnect());
    }

    private broadcast(message: ServerMessage) {
        this.players.forEach(p => p.sendMessage(message));
    }

    private makeRoster() {
        const availableTracks = this.app.gameDataService.getSongs().filter(s => s.charts.invaded > 0 || s.charts.massive > 0);
        const selectedTracks = availableTracks.sort(() => 0.5 - Math.random()).slice(0, 5);
        const trackList = selectedTracks.map(s => s.songId);
        const diffList = selectedTracks.map(s => {
            const difficulties = [];
            if (s.charts.invaded > 0) difficulties.push(1);
            if (s.charts.massive > 0) difficulties.push(2);
            return difficulties[Math.floor(Math.random() * difficulties.length)];
        });

        this.roster = { trackList, diffList };
    }

    private buildPlayerScore(playerIndex: number) {
        const result = this.playersResults[playerIndex];
        const last = this.playersLastScores[playerIndex];
        const score = result?.score ?? last?.score ?? 0;
        return {
            score,
            decryptedPlus: result?.stats.decrypted_plus ?? 0,
            decrypted: result?.stats.decrypted ?? 0,
            received: result?.stats.received ?? last?.received ?? 0,
            lost: result?.stats.lost ?? last?.lost ?? 0,
            grade: this.getGradeFromScore(score),
        };
    }

    private getGradeFromScore(score: number): "INF+" | "INF" | "AAA+" | "AAA" | "AA+" | "AA" | "A+" | "A" | "B" | "C" | "D" {
        if (score >= 1009000) return "INF+";
        if (score >= 1000000) return "INF";
        if (score >= 990000) return "AAA+";
        if (score >= 980000) return "AAA";
        if (score >= 970000) return "AA+";
        if (score >= 950000) return "AA";
        if (score >= 930000) return "A+";
        if (score >= 900000) return "A";
        if (score >= 850000) return "B";
        if (score >= 800000) return "C";
        return "D";
    }

    private async begin() {
        if (this.destroyed || this.state != "waiting") return;
        if (this.roster.trackList.length < 5) {
            this.broadcast({ status: "ok", action: "cancelMatch", data: { reason: "SONG_NOT_ENOUGH" } });
            this.destroy();
            return;
        }

        const [player1, player2] = this.players;
        await Promise.all(this.players.map((player, index) => this.app.models.BattleParticipation.updateOne(
            { userId: player.id, roomId: this.id },
            { $setOnInsert: { opponentId: this.players[1 - index].id } },
            { upsert: true }
        )));
        if (this.destroyed) return;
        this.broadcast({ status: "ok", action: "matchConfirm", data: {} });
        player1.sendMessage({
            status: "ok",
            action: "matchSuccess",
            data: {
                roomId: this.id,
                chartInfo: { ...this.roster, chartSpeacialEffectList: Array(this.roster.trackList.length).fill(null) },
                opponentId: player2.id,
                opponentRating: player2.isHiddenRating ? -1 : player2.rating,
                opponentBattleRating: player2.battleRating,
                opponentStyle: player2.style,
                opponentUsername: player2.isHiddenInfo ? "[Player]" : player2.username,
                opponentUsernameMask: player2.isHiddenInfo ? "[Player]" : player2.usernameMask,
                opponentLevel: player2.level,
                opponentIsPrdOnline: player2.isPrdOnline
            }
        });
        player2.sendMessage({
            status: "ok",
            action: "matchSuccess",
            data: {
                roomId: this.id,
                chartInfo: { ...this.roster, chartSpeacialEffectList: Array(this.roster.trackList.length).fill(null) },
                opponentId: player1.id,
                opponentRating: player1.isHiddenRating ? -1 : player1.rating,
                opponentBattleRating: player1.battleRating,
                opponentStyle: player1.style,
                opponentUsername: player1.isHiddenInfo ? "[Player]" : player1.username,
                opponentUsernameMask: player1.isHiddenInfo ? "[Player]" : player1.usernameMask,
                opponentLevel: player1.level,
                opponentIsPrdOnline: player1.isPrdOnline,
            }
        });

        await this.banPhase();
    }

    private async banPhase() {
        if (this.destroyed || this.state != "waiting") return;
        this.state = "banning";

        while (!this.playersBanned[0] || !this.playersBanned[1]) {
            if (this.destroyed || this.playersDisconnected[0] || this.playersDisconnected[1]) return;
            await new Promise(resolve => setTimeout(resolve, 100));
        }

        // Just in case........ can be removed though?
        await new Promise(resolve => setTimeout(resolve, 300));
        if (this.destroyed || this.playersDisconnected[0] || this.playersDisconnected[1]) return;

        const canChooseTrackIndexes = this.roster.trackList.map((_, index) => index).filter((i) => !this.bannedTrackIndexes.includes(i));
        const chosenTrackIndex = canChooseTrackIndexes[Math.floor(Math.random() * canChooseTrackIndexes.length)];
        const difficulty = ["detected", "invaded", "massive", "reboot"][this.roster.diffList[chosenTrackIndex]];
        this.selectedChartId = `${this.roster.trackList[chosenTrackIndex]}/${difficulty}`;
        this.broadcast({
            status: "ok",
            action: "annoFinnalChart",
            data: {
                banChartIndex: this.bannedTrackIndexes,
                trackId: this.roster.trackList[chosenTrackIndex],
                chartDiff: this.roster.diffList[chosenTrackIndex],
                chartSpeacialEffect: null
            }
        });

        while (!this.playersReady[0] || !this.playersReady[1]) {
            if (this.destroyed || this.playersDisconnected[0] || this.playersDisconnected[1]) return;
            await new Promise(resolve => setTimeout(resolve, 100));
        }
        await this.ingamePhase();
    }

    private async ingamePhase() {
        if (this.destroyed || this.state != "banning") return;

        this.state = "ingame";
        this.startedAt = Date.now();
        this.playersFinishedAt = [0, 0];
        this.players.forEach(p => p.lastSeen = Date.now());
        this.broadcast({
            status: "ok",
            action: "allPlayerReady",
            data: {}
        });

        while (!this.playersFinished.every((finished, index) => finished || this.playersDisconnected[index])) {
            if (this.destroyed) return;
            // A player whose client stopped responding (crash, dead socket that
            // never closed, failed upload) must not freeze the room and keep
            // the opponent on the "uploading" screen forever.
            const now = Date.now();
            for (let index = 0; index < 2; index++) {
                if (this.playersFinished[index] || this.playersDisconnected[index]) continue;
                const opponentIndex = 1 - index;
                const silent = now - this.players[index].lastSeen > Room.PLAYER_SILENCE_TIMEOUT_MS;
                const opponentFinishedLongAgo = this.playersFinished[opponentIndex] &&
                    now - this.playersFinishedAt[opponentIndex] > Room.OPPONENT_FINISH_GRACE_MS;
                const roundOverdue = now - this.startedAt > Room.ROUND_TIMEOUT_MS;
                if (!silent && !opponentFinishedLongAgo && !roundOverdue) continue;

                this.app.log.warn(
                    `Room ${this.id}: player ${this.players[index].username} did not finish ` +
                    `(silent=${silent}, opponentFinishedLongAgo=${opponentFinishedLongAgo}, roundOverdue=${roundOverdue})`
                );
                this.playersDisconnected[index] = true;
                if (!this.playersDisconnected[opponentIndex] && !this.playersFinished[opponentIndex]) {
                    this.players[opponentIndex].sendMessage({
                        status: "ok",
                        action: "opponentOffline",
                        data: { reason: "OPPONENT_CANCEL" }
                    });
                }
            }
            await new Promise(resolve => setTimeout(resolve, 100));
        }
        if (this.destroyed) return;

        this.state = "finished";

        const [player1Result, player2Result] = this.playersResults;
        const player1Score = this.buildPlayerScore(0);
        const player2Score = this.buildPlayerScore(1);
        const [player1, player2] = this.players;

        let player1Win: boolean | null = false;
        if (this.playersDisconnected[0] !== this.playersDisconnected[1]) {
            player1Win = !this.playersDisconnected[0];
        } else if (player1Result && player2Result) {
            player1Win = player1Result.score === player2Result.score ? null : player1Result.score > player2Result.score;
        } else {
            // At least one side could not be verified through a play result and
            // fell back to a recovered result or its last score snapshot.
            player1Win = player1Score.score === player2Score.score ? null : player1Score.score > player2Score.score;
        }


        // TODO: Battle rating

        player1.sendMessage({
            status: "ok",
            action: "gameOver",
            data: {
                isWin: player1Win,
                beforeRating: player1.battleRating,
                ratingChanges: 0,
                afterRating: player1.battleRating,
                opponentRating: player2.battleRating,
                opponentScore: player2Score,
                opponentJudgeDetails: this.playersJudgeDetails[1],
            }
        });
        player2.sendMessage({
            status: "ok",
            action: "gameOver",
            nonce: randomUUID(),
            data: {
                isWin: player1Win === null ? null : !player1Win,
                beforeRating: player2.battleRating,
                ratingChanges: 0,
                afterRating: player2.battleRating,
                opponentRating: player1.battleRating,
                opponentScore: player1Score,
                opponentJudgeDetails: this.playersJudgeDetails[0],
            }
        });
        this.cleanupTimeout = setTimeout(() => this.destroy(), 30000);
        this.cleanupTimeout.unref();
    }
}

export class RoomsManager {
    private app: FastifyInstance;
    private waitingQueue: Player[] = [];
    private rooms = new Map<string, Room>();
    private playerToRoomMap = new Map<string, string>();

    public constructor(app: FastifyInstance) {
        this.app = app;
    }

    public addPlayer(player: Player) {
        if (this.hasPlayer(player.id)) {
            return false;
        }

        console.log(`${player.username} added to queue`);
        this.waitingQueue.push(player);
        this.createRoom();
        return true;
    }

    public hasPlayer(playerId: string) {
        return this.playerToRoomMap.has(playerId) || this.waitingQueue.some(player => player.id === playerId);
    }

    private createRoom() {
        if (this.waitingQueue.length >= 2) {
            const [player1, player2] = this.waitingQueue.splice(0, 2);
            const room = new Room(this.app, [player1, player2], () => {
                room.players.forEach(p => {
                    if (this.playerToRoomMap.get(p.id) === room.id) this.playerToRoomMap.delete(p.id);
                });
                this.rooms.delete(room.id);
            });

            this.rooms.set(room.id, room);
            this.playerToRoomMap.set(player1.id, room.id);
            this.playerToRoomMap.set(player2.id, room.id);
            room.start();

            this.removeFromQueue(player1);
            this.removeFromQueue(player2);
        }
    }

    public getRoomByPlayerId(playerId: string): Room | undefined {
        const roomId = this.playerToRoomMap.get(playerId);
        return roomId ? this.rooms.get(roomId) : undefined;
    }

    public removeFromQueue(player: Player) {
        const queueIndex = this.waitingQueue.indexOf(player);
        if (queueIndex != -1) {
            this.waitingQueue.splice(queueIndex, 1);
            console.log(`${player.username} removed from queue`);
            return;
        }
    }

    public removePlayer(player: Player | undefined) {
        if (!player) return;
        this.removeFromQueue(player);

        const room = this.getRoomByPlayerId(player.id);
        if (room && room.players.includes(player)) {
            room.onPlayerDisconnect(player);
            if (this.playerToRoomMap.get(player.id) === room.id) this.playerToRoomMap.delete(player.id);
        }
    }

    public close() {
        for (const room of this.rooms.values()) room.destroy();
        for (const player of this.waitingQueue) player.disconnect();
        this.waitingQueue = [];
        this.rooms.clear();
        this.playerToRoomMap.clear();
    }
}
