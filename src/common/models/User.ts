import type { Pool } from "mysql2/promise";
import {
    DocumentStore,
    deepMerge,
    jsonReplacer,
    reviveDates,
} from "../mysql/DocumentStore";

export interface OwnedItem {
    id: string;
    acquiredAt: Date;
    new: boolean;
}

export interface RankResult {
    id: string;
    clearState: number;
    fcAdState: number;
    totalScore: number;
    passedStars: number;
    maxViewChartCount: number;
    claimedRewards: string[];
}

export interface UserDoc {
    _id: string;
    id?: string;
    username: string;
    usernameCode: number;
    hasSetUsername: boolean;
    email: string;
    passwordHash: string;

    rating: number;
    battleRating: number;
    eco: { ac: number; dp: number; navi: number };
    style: { title: string; background: string };
    owned: {
        titles: OwnedItem[];
        backgrounds: OwnedItem[];
        purchases: OwnedItem[];
    };
    mailsRead: string[];
    mailsClaimed: string[];
    mailsFavorite: string[];
    mailsDeleted: string[];
    announcementsRead: string[];

    battleBanned: boolean;
    battleBanUntil: Date;
    currentRankSession: string;
    ranksResult: RankResult[];
    maxClearedCommonChallenge: number;

    prdOnline: boolean;
    prdOnlineTime: number;

    createdAt: Date;
    updatedAt: Date;
}

export function userDefaults(): UserDoc {
    return {
        _id: "",
        username: "",
        usernameCode: 0,
        hasSetUsername: true,
        email: "",
        passwordHash: "",
        rating: 0,
        battleRating: 0,
        eco: { ac: 0, dp: 0, navi: 0 },
        style: { title: "NWelcomeBack", background: "BGDefault" },
        owned: {
            titles: [],
            backgrounds: [{ id: "BGDefault", acquiredAt: new Date(), new: false }],
            purchases: [],
        },
        mailsRead: [],
        mailsClaimed: [],
        mailsFavorite: [],
        mailsDeleted: [],
        announcementsRead: [],
        battleBanned: false,
        battleBanUntil: new Date(0),
        currentRankSession: "",
        ranksResult: [],
        maxClearedCommonChallenge: 0,
        prdOnline: false,
        prdOnlineTime: -1,
        createdAt: new Date(0),
        updatedAt: new Date(0),
    };
}

function dateFrom(value: any): Date {
    if (value instanceof Date) return value;
    if (typeof value === "number") return new Date(value);
    if (typeof value === "string") return new Date(value);
    return new Date(0);
}

export function createUserModel(pool: Pool) {
    return new DocumentStore(pool, {
        table: "users",
        columns: [
            "id",
            "email",
            "username",
            "username_code",
            "rating",
            "battle_rating",
            "data",
            "created_at",
            "updated_at",
        ],
        sqlColumns: {
            _id: "id",
            email: "email",
            username: "username",
            usernameCode: "username_code",
            rating: "rating",
            battleRating: "battle_rating",
        },
        defaults: userDefaults,
        columnValues(doc: UserDoc) {
            return [
                doc._id,
                doc.email,
                doc.username ?? "",
                doc.usernameCode,
                doc.rating ?? 0,
                doc.battleRating ?? 0,
                JSON.stringify(doc, jsonReplacer),
                doc.createdAt ?? new Date(),
                doc.updatedAt ?? new Date(),
            ];
        },
        fromRow(row: any): UserDoc {
            const parsed = reviveDates(JSON.parse(row.data || "{}"));
            const doc = deepMerge<UserDoc>(userDefaults(), parsed);
            doc._id = row.id;
            doc.id = row.id;
            doc.email = row.email ?? doc.email;
            doc.username = row.username ?? doc.username;
            doc.usernameCode = row.username_code ?? doc.usernameCode;
            doc.rating = row.rating ?? doc.rating;
            doc.battleRating = row.battle_rating ?? doc.battleRating;
            doc.createdAt = dateFrom(row.created_at ?? doc.createdAt);
            doc.updatedAt = dateFrom(row.updated_at ?? doc.updatedAt);
            doc.battleBanUntil = dateFrom(doc.battleBanUntil);
            for (const key of ["titles", "backgrounds", "purchases"] as const) {
                doc.owned[key] = doc.owned[key].map(item => ({
                    ...item,
                    acquiredAt: dateFrom(item.acquiredAt),
                }));
            }
            return doc;
        },
    });
}
