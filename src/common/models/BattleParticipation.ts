import type { Pool } from "mysql2/promise";
import {
    DocumentStore,
    deepMerge,
    jsonReplacer,
    reviveDates,
} from "../mysql/DocumentStore";

export interface BattleParticipationDoc {
    _id: string;
    id?: string;
    userId: string;
    roomId: string;
    opponentId: string;
    reportedAt: Date | null;
    createdAt: Date;
    updatedAt: Date;
}

function defaults(): BattleParticipationDoc {
    return {
        _id: "",
        userId: "",
        roomId: "",
        opponentId: "",
        reportedAt: null,
        createdAt: new Date(0),
        updatedAt: new Date(0),
    };
}

function dateFrom(value: any): Date {
    if (value instanceof Date) return value;
    if (typeof value === "string" || typeof value === "number") return new Date(value);
    return new Date(0);
}

export function createBattleParticipationModel(pool: Pool) {
    return new DocumentStore(pool, {
        table: "battle_participations",
        columns: [
            "id",
            "user_id",
            "room_id",
            "opponent_id",
            "reported_at",
            "data",
            "created_at",
            "updated_at",
        ],
        sqlColumns: {
            _id: "id",
            userId: "user_id",
            roomId: "room_id",
            opponentId: "opponent_id",
            reportedAt: "reported_at",
        },
        defaults,
        upsertDefaults(filter: any): Partial<BattleParticipationDoc> {
            return {
                userId: filter?.userId ?? "",
                roomId: filter?.roomId ?? "",
                opponentId: "",
                reportedAt: null,
            };
        },
        columnValues(doc: BattleParticipationDoc) {
            return [
                doc._id,
                doc.userId,
                doc.roomId,
                doc.opponentId,
                doc.reportedAt ? new Date(doc.reportedAt) : null,
                JSON.stringify(doc, jsonReplacer),
                doc.createdAt ?? new Date(),
                doc.updatedAt ?? new Date(),
            ];
        },
        fromRow(row: any): BattleParticipationDoc {
            const parsed = reviveDates(JSON.parse(row.data || "{}"));
            const doc = deepMerge<BattleParticipationDoc>(defaults(), parsed);
            doc._id = row.id;
            doc.id = row.id;
            doc.userId = row.user_id ?? doc.userId;
            doc.roomId = row.room_id ?? doc.roomId;
            doc.opponentId = row.opponent_id ?? doc.opponentId;
            doc.reportedAt = row.reported_at
                ? dateFrom(row.reported_at)
                : (doc.reportedAt ? dateFrom(doc.reportedAt) : null);
            doc.createdAt = dateFrom(row.created_at ?? doc.createdAt);
            doc.updatedAt = dateFrom(row.updated_at ?? doc.updatedAt);
            return doc;
        },
    });
}
