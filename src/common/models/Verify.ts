import type { Pool } from "mysql2/promise";
import {
    DocumentStore,
    deepMerge,
    jsonReplacer,
    reviveDates,
} from "../mysql/DocumentStore";

export interface VerifyDoc {
    _id: string;
    id?: string;
    code: string;
    email: string;
    createdAt: Date;
    updatedAt: Date;
}

function defaults(): VerifyDoc {
    return {
        _id: "",
        code: "",
        email: "",
        createdAt: new Date(0),
        updatedAt: new Date(0),
    };
}

function dateFrom(value: any): Date {
    if (value instanceof Date) return value;
    if (typeof value === "string" || typeof value === "number") return new Date(value);
    return new Date(0);
}

export function createVerifyModel(pool: Pool) {
    return new DocumentStore(pool, {
        table: "verifies",
        columns: ["id", "email", "code", "data", "created_at", "updated_at"],
        sqlColumns: {
            _id: "id",
            email: "email",
            code: "code",
        },
        defaults,
        columnValues(doc: VerifyDoc) {
            return [
                doc._id,
                doc.email,
                doc.code,
                JSON.stringify(doc, jsonReplacer),
                doc.createdAt ?? new Date(),
                doc.updatedAt ?? new Date(),
            ];
        },
        fromRow(row: any): VerifyDoc {
            const parsed = reviveDates(JSON.parse(row.data || "{}"));
            const doc = deepMerge<VerifyDoc>(defaults(), parsed);
            doc._id = row.id;
            doc.id = row.id;
            doc.email = row.email ?? doc.email;
            doc.code = row.code ?? doc.code;
            doc.createdAt = dateFrom(row.created_at ?? doc.createdAt);
            doc.updatedAt = dateFrom(row.updated_at ?? doc.updatedAt);
            return doc;
        },
    });
}
