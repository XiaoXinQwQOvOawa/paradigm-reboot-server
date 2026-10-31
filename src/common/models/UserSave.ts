import type { Pool } from "mysql2/promise";
import {
    DocumentStore,
    SaveData,
    newId,
} from "../mysql/DocumentStore";

export interface UserSaveDoc {
    _id: string;
    id?: string;
    userId: string;
    data: SaveData;
    createdAt: Date;
    updatedAt: Date;
}

function dateFrom(value: any): Date {
    if (value instanceof Date) return value;
    if (typeof value === "string" || typeof value === "number") return new Date(value);
    return new Date(0);
}

export function createUserSaveModel(pool: Pool) {
    return new DocumentStore(pool, {
        table: "user_saves",
        columns: ["id", "user_id", "data", "created_at", "updated_at"],
        sqlColumns: {
            _id: "id",
            userId: "user_id",
        },
        literalDataPrefix: "data.",
        defaults(): UserSaveDoc {
            return {
                _id: "",
                userId: "",
                data: new SaveData({}),
                createdAt: new Date(0),
                updatedAt: new Date(0),
            };
        },
        upsertDefaults(filter: any): Partial<UserSaveDoc> {
            return {
                userId: filter?.userId ?? "",
                data: new SaveData({}),
            };
        },
        normalize(doc: UserSaveDoc) {
            if (!(doc.data instanceof SaveData)) {
                doc.data = new SaveData((doc.data as any) ?? {});
            }
            if (!doc._id) doc._id = newId();
        },
        columnValues(doc: UserSaveDoc) {
            const data = doc.data instanceof SaveData ? doc.data.toJSON() : (doc.data ?? {});
            return [
                doc._id,
                doc.userId,
                JSON.stringify(data),
                doc.createdAt ?? new Date(),
                doc.updatedAt ?? new Date(),
            ];
        },
        fromRow(row: any): UserSaveDoc {
            return {
                _id: row.id,
                id: row.id,
                userId: row.user_id,
                data: new SaveData(JSON.parse(row.data || "{}")),
                createdAt: dateFrom(row.created_at),
                updatedAt: dateFrom(row.updated_at),
            };
        },
    });
}
