import type { Pool } from "mysql2/promise";
import {
    DocumentStore,
    deepMerge,
    jsonReplacer,
    reviveDates,
} from "../mysql/DocumentStore";

export interface PlayStats {
    decrypted: number;
    decrypted_plus: number;
    received: number;
    lost: number;
}

export interface PlayResultDoc {
    _id: string;
    id?: string;
    userId: string;
    chartId: string;

    score: number;
    grade: number;
    combo: number;
    maxCombo: number;
    rating: number;
    stats: PlayStats;

    createdAt: Date;
    updatedAt: Date;
}

export type PlayResultLean = PlayResultDoc;

function defaults(): PlayResultDoc {
    return {
        _id: "",
        userId: "",
        chartId: "",
        score: 0,
        grade: 0,
        combo: 0,
        maxCombo: 0,
        rating: 0,
        stats: {
            decrypted: 0,
            decrypted_plus: 0,
            received: 0,
            lost: 0,
        },
        createdAt: new Date(0),
        updatedAt: new Date(0),
    };
}

function dateFrom(value: any): Date {
    if (value instanceof Date) return value;
    if (typeof value === "string" || typeof value === "number") return new Date(value);
    return new Date(0);
}

export function createPlayResultModel(pool: Pool) {
    return new DocumentStore(pool, {
        table: "play_results",
        columns: [
            "id",
            "user_id",
            "chart_id",
            "score",
            "rating",
            "data",
            "created_at",
            "updated_at",
        ],
        sqlColumns: {
            _id: "id",
            userId: "user_id",
            chartId: "chart_id",
            score: "score",
            rating: "rating",
        },
        defaults,
        columnValues(doc: PlayResultDoc) {
            return [
                doc._id,
                doc.userId,
                doc.chartId,
                doc.score ?? 0,
                doc.rating ?? 0,
                JSON.stringify(doc, jsonReplacer),
                doc.createdAt ?? new Date(),
                doc.updatedAt ?? new Date(),
            ];
        },
        fromRow(row: any): PlayResultDoc {
            const parsed = reviveDates(JSON.parse(row.data || "{}"));
            const doc = deepMerge<PlayResultDoc>(defaults(), parsed);
            doc._id = row.id;
            doc.id = row.id;
            doc.userId = row.user_id ?? doc.userId;
            doc.chartId = row.chart_id ?? doc.chartId;
            doc.score = row.score ?? doc.score;
            doc.rating = row.rating ?? doc.rating;
            doc.createdAt = dateFrom(row.created_at ?? doc.createdAt);
            doc.updatedAt = dateFrom(row.updated_at ?? doc.updatedAt);
            doc.stats = {
                decrypted: doc.stats?.decrypted ?? 0,
                decrypted_plus: doc.stats?.decrypted_plus ?? 0,
                received: doc.stats?.received ?? 0,
                lost: doc.stats?.lost ?? 0,
            };
            return doc;
        },
    });
}
