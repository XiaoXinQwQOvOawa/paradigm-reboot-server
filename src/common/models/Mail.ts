import type { Pool } from "mysql2/promise";
import {
    DocumentStore,
    deepMerge,
    jsonReplacer,
    reviveDates,
} from "../mysql/DocumentStore";

export interface MailLink {
    addr: string;
    text: string;
}

export interface MailDoc {
    _id: string;
    id: string;
    sender: string;
    receipents: string[];
    broadcast: boolean;
    title: string;
    content: string;
    time: Date;
    expireAt: Date;
    items: any[];
    link: MailLink[];
    createdAt: Date;
    updatedAt: Date;
}

function defaults(): MailDoc {
    return {
        _id: "",
        id: "",
        sender: "",
        receipents: [],
        broadcast: false,
        title: "",
        content: "",
        time: new Date(0),
        expireAt: new Date(0),
        items: [],
        link: [],
        createdAt: new Date(0),
        updatedAt: new Date(0),
    };
}

function dateFrom(value: any): Date {
    if (value instanceof Date) return value;
    if (typeof value === "string" || typeof value === "number") return new Date(value);
    return new Date(0);
}

export function createMailModel(pool: Pool) {
    return new DocumentStore(pool, {
        table: "mails",
        columns: [
            "id",
            "sender",
            "broadcast",
            "expire_at",
            "data",
            "created_at",
            "updated_at",
        ],
        sqlColumns: {
            _id: "id",
            sender: "sender",
            broadcast: "broadcast",
            expireAt: "expire_at",
        },
        defaults,
        columnValues(doc: MailDoc) {
            return [
                doc._id,
                doc.sender,
                doc.broadcast ? 1 : 0,
                doc.expireAt ? new Date(doc.expireAt) : null,
                JSON.stringify(doc, jsonReplacer),
                doc.createdAt ?? new Date(),
                doc.updatedAt ?? new Date(),
            ];
        },
        fromRow(row: any): MailDoc {
            const parsed = reviveDates(JSON.parse(row.data || "{}"));
            const doc = deepMerge<MailDoc>(defaults(), parsed);
            doc._id = row.id;
            doc.id = row.id;
            doc.sender = row.sender ?? doc.sender;
            doc.broadcast = Boolean(row.broadcast);
            doc.expireAt = dateFrom(row.expire_at ?? doc.expireAt);
            doc.time = dateFrom(doc.time);
            doc.createdAt = dateFrom(row.created_at ?? doc.createdAt);
            doc.updatedAt = dateFrom(row.updated_at ?? doc.updatedAt);
            doc.receipents = Array.isArray(doc.receipents) ? doc.receipents : [];
            doc.items = Array.isArray(doc.items) ? doc.items : [];
            doc.link = Array.isArray(doc.link) ? doc.link : [];
            return doc;
        },
    });
}
