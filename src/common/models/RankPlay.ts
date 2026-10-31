import type { Pool } from "mysql2/promise";
import {
    DocumentStore,
    deepMerge,
    jsonReplacer,
    reviveDates,
} from "../mysql/DocumentStore";

export interface RankPlayDoc {
    _id: string;
    id?: string;
    userId: string;
    rankId: string;
    score: number;
    resultIds: string[];
    createdAt: Date;
    updatedAt: Date;
}

function defaults(): RankPlayDoc {
    return {
        _id: "",
        userId: "",
        rankId: "",
        score: 0,
        resultIds: [],
        createdAt: new Date(0),
        updatedAt: new Date(0),
    };
}

function dateFrom(value: any): Date {
    if (value instanceof Date) return value;
    if (typeof value === "string" || typeof value === "number") return new Date(value);
    return new Date(0);
}

export function createRankPlayModel(pool: Pool) {
    return new DocumentStore(pool, {
        table: "rank_plays",
        columns: [
            "id",
            "user_id",
            "rank_id",
            "score",
            "data",
            "created_at",
            "updated_at",
        ],
        sqlColumns: {
            _id: "id",
            userId: "user_id",
            rankId: "rank_id",
            score: "score",
        },
        defaults,
        columnValues(doc: RankPlayDoc) {
            return [
                doc._id,
                doc.userId,
                doc.rankId,
                doc.score ?? 0,
                JSON.stringify(doc, jsonReplacer),
                doc.createdAt ?? new Date(),
                doc.updatedAt ?? new Date(),
            ];
        },
        fromRow(row: any): RankPlayDoc {
            const parsed = reviveDates(JSON.parse(row.data || "{}"));
            const doc = deepMerge<RankPlayDoc>(defaults(), parsed);
            doc._id = row.id;
            doc.id = row.id;
            doc.userId = row.user_id ?? doc.userId;
            doc.rankId = row.rank_id ?? doc.rankId;
            doc.score = row.score ?? doc.score;
            doc.createdAt = dateFrom(row.created_at ?? doc.createdAt);
            doc.updatedAt = dateFrom(row.updated_at ?? doc.updatedAt);
            doc.resultIds = Array.isArray(doc.resultIds) ? doc.resultIds : [];
            return doc;
        },
    });
}
