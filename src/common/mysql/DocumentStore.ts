import { randomBytes } from "crypto";
import type { Pool } from "mysql2/promise";

/**
 * A small MySQL 8.0 document store with the subset of the Mongoose query API
 * used by the services.  Each collection has its own table with a JSON `data`
 * column plus a few indexed columns used for cheap prefilters.
 */

const DATE_KEYS = new Set([
    "createdAt",
    "updatedAt",
    "acquiredAt",
    "battleBanUntil",
    "expireAt",
    "time",
    "reportedAt",
]);

export function newId(): string {
    return randomBytes(12).toString("hex");
}

export function jsonReplacer(_key: string, value: any) {
    return value instanceof Date ? value.toISOString() : value;
}

export function reviveDates(value: any): any {
    if (Array.isArray(value)) return value.map(reviveDates);
    if (value && typeof value === "object") {
        if (value instanceof Date || value instanceof SaveData) return value;
        const out: any = {};
        for (const [key, val] of Object.entries(value)) {
            if (DATE_KEYS.has(key) && typeof val === "string") out[key] = new Date(val);
            else if (DATE_KEYS.has(key) && typeof val === "number") out[key] = new Date(val);
            else out[key] = reviveDates(val);
        }
        return out;
    }
    return value;
}

export class SaveData {
    constructor(private readonly values: Record<string, any> = {}) {}

    get(key: string): any {
        return this.values[key];
    }

    set(key: string, value: any): void {
        this.values[key] = value;
    }

    toJSON(): Record<string, any> {
        return this.values;
    }

    entries(): [string, any][] {
        return Object.entries(this.values);
    }

    keys(): string[] {
        return Object.keys(this.values);
    }

    valuesList(): any[] {
        return Object.values(this.values);
    }
}

function isPlainObject(value: any): boolean {
    return !!value && typeof value === "object" &&
        !Array.isArray(value) && !(value instanceof Date) && !(value instanceof SaveData);
}

export function deepClone<T>(value: T): T {
    if (value instanceof Date) return new Date(value.getTime()) as any;
    if (value instanceof SaveData) return new SaveData(deepClone(value.toJSON())) as any;
    if (Array.isArray(value)) return value.map(deepClone) as any;
    if (isPlainObject(value)) {
        const out: any = {};
        for (const [key, val] of Object.entries(value as any)) out[key] = deepClone(val);
        return out;
    }
    return value;
}

export function deepMerge<T>(base: any, override: any): T {
    if (override === undefined) return deepClone(base);
    if (Array.isArray(override)) return deepClone(override) as unknown as T;
    if (isPlainObject(base) && isPlainObject(override)) {
        const out: any = deepClone(base);
        for (const [key, value] of Object.entries(override)) {
            out[key] = key in out ? deepMerge(out[key], value) : deepClone(value);
        }
        return out;
    }
    return deepClone(override);
}

function equal(a: any, b: any): boolean {
    if (a instanceof Date || b instanceof Date) {
        const at = a instanceof Date ? a.getTime() : new Date(a).getTime();
        const bt = b instanceof Date ? b.getTime() : new Date(b).getTime();
        return at === bt;
    }
    return a === b;
}

function compareValues(a: any, b: any): number {
    if (a === b) return 0;
    if (a === undefined || a === null) return -1;
    if (b === undefined || b === null) return 1;
    if (a instanceof Date) a = a.getTime();
    if (b instanceof Date) b = b.getTime();
    return a > b ? 1 : a < b ? -1 : 0;
}

export function getPath(obj: any, path: string): any {
    if (!path) return obj;
    let current = obj;
    for (const part of path.split(".")) {
        if (current === undefined || current === null) return undefined;
        current = current[part];
    }
    return current;
}

function getPathValues(obj: any, parts: string[]): any[] {
    if (parts.length === 0) return [obj];
    if (obj === undefined || obj === null) return [];
    if (Array.isArray(obj)) return obj.flatMap(item => getPathValues(item, parts));
    const [head, ...rest] = parts;
    if (!(head in Object(obj))) return [];
    const value = obj[head];
    if (rest.length > 0 && Array.isArray(value)) {
        return value.flatMap(item => getPathValues(item, rest));
    }
    return getPathValues(value, rest);
}

function valueMatches(value: any, expected: any): boolean {
    if (Array.isArray(value)) return value.some(item => equal(item, expected));
    return equal(value, expected);
}

function matchCondition(values: any[], condition: any): boolean {
    if (isPlainObject(condition)) {
        if ("$exists" in condition) {
            const exists = values.some(value => value !== undefined);
            return condition.$exists ? exists : !exists;
        }
        if ("$in" in condition) {
            const list = Array.isArray(condition.$in) ? condition.$in : [];
            return values.some(value => list.some((item: any) => valueMatches(value, item)));
        }
        if ("$nin" in condition) {
            const list = Array.isArray(condition.$nin) ? condition.$nin : [];
            return values.every(value => !list.some((item: any) => valueMatches(value, item)));
        }
        if ("$ne" in condition) {
            return values.every(value => !valueMatches(value, condition.$ne));
        }
        if ("$gt" in condition) return values.some(value => compareValues(value, condition.$gt) > 0);
        if ("$gte" in condition) return values.some(value => compareValues(value, condition.$gte) >= 0);
        if ("$lt" in condition) return values.some(value => compareValues(value, condition.$lt) < 0);
        if ("$lte" in condition) return values.some(value => compareValues(value, condition.$lte) <= 0);
        return false;
    }
    if (condition === null) {
        return values.some(value => value === null || value === undefined);
    }
    return values.some(value => valueMatches(value, condition));
}

export function matches(doc: any, filter: any): boolean {
    if (!filter || Object.keys(filter).length === 0) return true;
    for (const [key, condition] of Object.entries(filter)) {
        if (key === "$and") {
            if (!Array.isArray(condition) || !condition.every(item => matches(doc, item))) return false;
            continue;
        }
        if (key === "$or") {
            if (!Array.isArray(condition) || !condition.some(item => matches(doc, item))) return false;
            continue;
        }
        if (key === "$nor") {
            if (Array.isArray(condition) && condition.some(item => matches(doc, item))) return false;
            continue;
        }
        if (!matchCondition(getPathValues(doc, key.split(".")), condition)) return false;
    }
    return true;
}

function sortDocs(docs: any[], sort: any): any[] {
    if (!sort) return docs;
    const keys = Object.keys(sort);
    if (keys.length === 0) return docs;
    return docs.sort((a, b) => {
        for (const key of keys) {
            const result = compareValues(getPath(a, key), getPath(b, key));
            if (result !== 0) return result * (sort[key] < 0 ? -1 : 1);
        }
        return 0;
    });
}

function projectDoc(doc: any, projection: any): any {
    if (!projection) return doc;
    if (typeof projection === "string") {
        const fields = projection.split(/\s+/).filter(Boolean);
        if (fields.length === 0) return doc;
        const excludeId = fields.includes("-_id");
        const out: any = {};
        if (!excludeId) out._id = doc._id;
        for (const field of fields) {
            if (field.startsWith("-")) continue;
            out[field] = getPath(doc, field);
        }
        return out;
    }
    const out: any = {};
    const keys = Object.keys(projection);
    const includes = keys.some(key => projection[key]);
    if (!includes) {
        for (const [key, value] of Object.entries(doc)) out[key] = value;
        for (const key of keys) if (!projection[key]) delete out[key];
        return out;
    }
    if (projection._id !== 0) out._id = doc._id;
    for (const [key, value] of Object.entries(projection)) {
        if (key === "_id" || !value) continue;
        out[key] = getPath(doc, key);
    }
    return out;
}

function evalExpr(doc: any, expr: any): any {
    if (typeof expr === "string") {
        if (expr === "$$ROOT") return doc;
        if (expr.startsWith("$")) return getPath(doc, expr.slice(1));
        return expr;
    }
    if (isPlainObject(expr)) {
        if (Array.isArray(expr.$add)) return expr.$add.reduce((sum: number, item: any) => sum + Number(evalExpr(doc, item) || 0), 0);
        if (Array.isArray(expr.$multiply)) return expr.$multiply.reduce((product: number, item: any) => product * Number(evalExpr(doc, item) || 0), 1);
        if (expr.$subtract) {
            const [a, b] = expr.$subtract;
            return Number(evalExpr(doc, a) || 0) - Number(evalExpr(doc, b) || 0);
        }
    }
    return expr;
}

function groupDocs(docs: any[], group: any): any[] {
    const groups = new Map<string, any>();
    for (const doc of docs) {
        const key = evalExpr(doc, group._id);
        const keyText = JSON.stringify(key);
        let result = groups.get(keyText);
        if (!result) {
            result = { _id: key };
            groups.set(keyText, result);
        }
        for (const [field, rawAccumulator] of Object.entries(group) as [string, any][]) {
            const accumulator: any = rawAccumulator;
            if (field === "_id" || !isPlainObject(accumulator)) continue;
            if ("$sum" in accumulator) {
                result[field] = (result[field] ?? 0) + Number(evalExpr(doc, accumulator.$sum) || 0);
            } else if ("$max" in accumulator) {
                const value = Number(evalExpr(doc, accumulator.$max) || 0);
                result[field] = result[field] === undefined ? value : Math.max(result[field], value);
            } else if ("$min" in accumulator) {
                const value = Number(evalExpr(doc, accumulator.$min) || 0);
                result[field] = result[field] === undefined ? value : Math.min(result[field], value);
            } else if ("$first" in accumulator) {
                if (!(field in result)) result[field] = evalExpr(doc, accumulator.$first);
            } else if ("$last" in accumulator) {
                result[field] = evalExpr(doc, accumulator.$last);
            }
        }
    }
    return [...groups.values()];
}

export interface ModelSpec {
    table: string;
    columns: string[];
    columnValues: (doc: any) => any[];
    fromRow: (row: any) => any;
    defaults: () => any;
    upsertDefaults?: (filter: any) => any;
    sqlColumns: Record<string, string>;
    literalDataPrefix?: string;
    normalize?: (doc: any) => void;
}

function buildCoarseWhere(columns: Record<string, string>, filter: any): { sql: string; params: any[] } {
    const conditions: string[] = [];
    const params: any[] = [];
    const walk = (node: any) => {
        if (!node || typeof node !== "object") return;
        for (const [key, rawValue] of Object.entries(node) as [string, any][]) {
            const value: any = rawValue;
            if (key === "$and" && Array.isArray(value)) {
                value.forEach(walk);
                continue;
            }
            if (key === "$or" || key === "$nor") continue;
            const column = columns[key];
            if (!column) continue;
            if (value === null) {
                conditions.push(`\`${column}\` IS NULL`);
                continue;
            }
            if (isPlainObject(value)) {
                if ("$in" in value && Array.isArray(value.$in)) {
                    if (value.$in.length === 0) {
                        conditions.push("1 = 0");
                    } else {
                        conditions.push(`\`${column}\` IN (${value.$in.map(() => "?").join(",")})`);
                        params.push(...value.$in);
                    }
                    continue;
                }
                for (const [operator, sqlOperator] of [["$gt", ">"], ["$gte", ">="], ["$lt", "<"], ["$lte", "<="]] as const) {
                    if (operator in value) {
                        conditions.push(`\`${column}\` ${sqlOperator} ?`);
                        params.push((value as any)[operator]);
                        break;
                    }
                }
                continue;
            }
            conditions.push(`\`${column}\` = ?`);
            params.push(value);
        }
    };
    walk(filter);
    return conditions.length > 0
        ? { sql: "WHERE " + conditions.join(" AND "), params }
        : { sql: "", params: [] };
}

function deepEqual(a: any, b: any): boolean {
    return JSON.stringify(a, jsonReplacer) === JSON.stringify(b, jsonReplacer);
}

function setSimplePath(target: any, path: string, value: any): void {
    const parts = path.split(".").filter(part => part.length > 0);
    if (parts.length === 0) return;
    let current = target;
    for (let i = 0; i < parts.length - 1; i++) {
        const part = parts[i];
        if (current[part] === undefined || current[part] === null || typeof current[part] !== "object") {
            current[part] = {};
        }
        current = current[part];
    }
    current[parts[parts.length - 1]] = value;
}

function setValue(target: any, path: string, value: any, spec: ModelSpec, options: any, filter: any): void {
    if (spec.literalDataPrefix && path.startsWith(spec.literalDataPrefix)) {
        const key = path.slice(spec.literalDataPrefix.length);
        if (!(target.data instanceof SaveData)) target.data = new SaveData(target.data || {});
        target.data.set(key, value);
        return;
    }

    const arrayFilter = path.match(/^(.*?)\.\$\[([^\]]+)\](?:\.(.*))?$/);
    if (arrayFilter) {
        const [, arrayPath, filterName, rest] = arrayFilter;
        const array = getPath(target, arrayPath);
        if (!Array.isArray(array)) return;
        const arrayFilters = options?.arrayFilters ?? [];
        let conditionField: string | undefined;
        let expected: any;
        for (const item of arrayFilters) {
            const key = Object.keys(item).find(candidate => candidate.startsWith(`${filterName}.`));
            if (key) {
                conditionField = key.slice(filterName.length + 1);
                expected = item[key];
                break;
            }
        }
        for (const element of array) {
            if (conditionField === undefined || equal(getPath(element, conditionField), expected)) {
                if (rest) setSimplePath(element, rest, value);
            }
        }
        return;
    }

    const positional = path.match(/^(.*?)\.\$(?:\.(.*))?$/);
    if (positional) {
        const [, arrayPath, rest] = positional;
        const array = getPath(target, arrayPath);
        if (!Array.isArray(array)) return;
        let conditionField: string | undefined;
        let expected: any;
        const findCondition = (node: any) => {
            if (!node || typeof node !== "object") return;
            for (const [key, val] of Object.entries(node)) {
                if (key === "$and" && Array.isArray(val)) {
                    val.forEach(findCondition);
                    continue;
                }
                if (key.startsWith(`${arrayPath}.`)) {
                    conditionField = key.slice(arrayPath.length + 1);
                    expected = val;
                }
            }
        };
        findCondition(filter);
        const element = conditionField === undefined
            ? array[0]
            : array.find(item => equal(getPath(item, conditionField!), expected));
        if (element && rest) setSimplePath(element, rest, value);
        return;
    }

    setSimplePath(target, path, value);
}

function ensureArray(target: any, path: string, spec: ModelSpec, options: any, filter: any): any[] | null {
    let array = getPath(target, path);
    if (!Array.isArray(array)) {
        setValue(target, path, [], spec, options, filter);
        array = getPath(target, path);
    }
    return Array.isArray(array) ? array : null;
}

function applyUpdate(doc: any, update: any, spec: ModelSpec, options: any, filter: any, insert = false): void {
    if (!update || Object.keys(update).length === 0) return;
    const keys = Object.keys(update);
    const hasOperators = keys.some(key => key.startsWith("$"));
    const operations: Record<string, any> = hasOperators ? update : { $set: update };

    for (const [operator, payload] of Object.entries(operations)) {
        if (!isPlainObject(payload)) continue;
        for (const [path, rawValue] of Object.entries(payload) as [string, any][]) {
            const value: any = rawValue;
            if (operator === "$set") {
                setValue(doc, path, deepClone(value), spec, options, filter);
            } else if (operator === "$setOnInsert") {
                if (insert) setValue(doc, path, deepClone(value), spec, options, filter);
            } else if (operator === "$inc") {
                const current = getPath(doc, path);
                setValue(doc, path, (Number(current) || 0) + Number(value), spec, options, filter);
            } else if (operator === "$push") {
                const array = ensureArray(doc, path, spec, options, filter);
                if (!array) continue;
                const values = isPlainObject(value) && Array.isArray(value.$each) ? value.$each : [value];
                for (const item of values) array.push(deepClone(item));
            } else if (operator === "$addToSet") {
                const array = ensureArray(doc, path, spec, options, filter);
                if (!array) continue;
                const values = isPlainObject(value) && Array.isArray(value.$each) ? value.$each : [value];
                for (const item of values) {
                    if (!array.some(existing => deepEqual(existing, item))) array.push(deepClone(item));
                }
            } else if (operator === "$pull") {
                const array = getPath(doc, path);
                if (!Array.isArray(array)) continue;
                const remaining = array.filter(item => !deepEqual(item, value));
                array.splice(0, array.length, ...remaining);
            }
        }
    }
}

export class Query {
    private projection: any;
    private sortSpec: any;
    private readonly single: boolean;
    private readonly store: DocumentStore;
    private readonly filter: any;

    constructor(store: DocumentStore, filter: any, single: boolean) {
        this.store = store;
        this.filter = filter ?? {};
        this.single = single;
    }

    select(projection: any): this {
        this.projection = projection;
        return this;
    }

    sort(spec: any): this {
        this.sortSpec = spec;
        return this;
    }

    lean(): this {
        return this;
    }

    cursor(): AsyncGenerator<any> {
        return this.store.cursor(this.filter, this.sortSpec);
    }

    async exec(): Promise<any> {
        return this.store.execute(this.filter, this.projection, this.sortSpec, this.single);
    }

    then(resolve: (value: any) => any, reject?: (error: any) => any): Promise<any> {
        return this.exec().then(resolve, reject);
    }

    catch(reject: (error: any) => any): Promise<any> {
        return this.exec().catch(reject);
    }
}

export class DocumentStore {
    constructor(private readonly pool: Pool, private readonly spec: ModelSpec) {}

    find(filter: any = {}): Query {
        return new Query(this, filter, false);
    }

    findOne(filter: any = {}): Query {
        return new Query(this, filter, true);
    }

    findById(id: string): Promise<any> {
        return this.findOne({ _id: id }).exec();
    }

    async countDocuments(filter: any = {}): Promise<number> {
        const docs = await this.find(filter).exec();
        return Array.isArray(docs) ? docs.length : 0;
    }

    async insertOne(doc: any): Promise<any> {
        const full = this.prepare(doc, true);
        await this.insertRow(full);
        return full;
    }

    create(doc: any): Promise<any> {
        return this.insertOne(doc);
    }

    async findByIdAndUpdate(id: string, update: any, options: any = {}): Promise<any> {
        const doc = await this.findById(id);
        if (!doc) return null;
        const before = JSON.stringify(doc, jsonReplacer);
        applyUpdate(doc, update, this.spec, options, { _id: id });
        doc.updatedAt = new Date();
        if (before !== JSON.stringify(doc, jsonReplacer)) await this.updateRow(doc);
        return doc;
    }

    async findOneAndUpdate(filter: any, update: any, options: any = {}): Promise<any> {
        const doc = await this.findOne(filter).exec();
        if (doc) {
            const before = JSON.stringify(doc, jsonReplacer);
            applyUpdate(doc, update, this.spec, options, filter);
            doc.updatedAt = new Date();
            if (before !== JSON.stringify(doc, jsonReplacer)) await this.updateRow(doc);
            return doc;
        }
        if (!options?.upsert) return null;
        const base = this.spec.upsertDefaults ? this.spec.upsertDefaults(filter) : {};
        const created = this.prepare(base, true);
        applyUpdate(created, update, this.spec, { ...options, insert: true }, filter, true);
        await this.insertRow(created);
        return created;
    }

    async updateOne(filter: any, update: any, options: any = {}): Promise<{ modifiedCount: number; upsertedId?: string }> {
        const doc = await this.findOne(filter).exec();
        if (!doc) {
            if (options?.upsert) {
                const created = await this.findOneAndUpdate(filter, update, { ...options, upsert: true });
                return { modifiedCount: 0, upsertedId: created?._id };
            }
            return { modifiedCount: 0 };
        }
        const before = JSON.stringify(doc, jsonReplacer);
        applyUpdate(doc, update, this.spec, options, filter);
        if (before === JSON.stringify(doc, jsonReplacer)) return { modifiedCount: 0 };
        doc.updatedAt = new Date();
        await this.updateRow(doc);
        return { modifiedCount: 1 };
    }

    async findOneAndDelete(filter: any): Promise<any> {
        const doc = await this.findOne(filter).exec();
        if (!doc) return null;
        await this.deleteByIds([doc._id]);
        return doc;
    }

    async deleteOne(filter: any): Promise<{ deletedCount: number }> {
        const doc = await this.findOne(filter).exec();
        if (!doc) return { deletedCount: 0 };
        await this.deleteByIds([doc._id]);
        return { deletedCount: 1 };
    }

    async deleteMany(filter: any): Promise<{ deletedCount: number }> {
        const docs = await this.find(filter).exec();
        const ids = (Array.isArray(docs) ? docs : []).map((doc: any) => doc._id);
        if (ids.length === 0) return { deletedCount: 0 };
        await this.deleteByIds(ids);
        return { deletedCount: ids.length };
    }

    async aggregate<T = any>(pipeline: any[]): Promise<T[]> {
        let docs: any[];
        let stages = pipeline;
        if (pipeline[0]?.$match) {
            docs = await this.fetch(pipeline[0].$match);
            docs = docs.filter(doc => matches(doc, pipeline[0].$match));
            stages = pipeline.slice(1);
        } else {
            docs = await this.fetch({});
        }

        for (const stage of stages) {
            if (stage.$match) {
                docs = docs.filter(doc => matches(doc, stage.$match));
            } else if (stage.$sort) {
                docs = sortDocs(docs, stage.$sort);
            } else if (stage.$group) {
                docs = groupDocs(docs, stage.$group);
            } else if (stage.$replaceRoot) {
                docs = docs.map(doc => evalExpr(doc, stage.$replaceRoot.newRoot)).filter(Boolean);
            } else if (stage.$project) {
                docs = docs.map(doc => projectDoc(doc, stage.$project));
            } else if (stage.$limit) {
                docs = docs.slice(0, stage.$limit);
            } else if (stage.$skip) {
                docs = docs.slice(stage.$skip);
            }
        }
        return docs as T[];
    }

    async execute(filter: any, projection: any, sortSpec: any, single: boolean): Promise<any> {
        let docs = await this.fetch(filter);
        docs = docs.filter(doc => matches(doc, filter));
        if (sortSpec) docs = sortDocs(docs, sortSpec);
        if (projection) docs = docs.map(doc => projectDoc(doc, projection));
        return single ? (docs[0] ?? null) : docs;
    }

    async *cursor(filter: any = {}, sortSpec?: any): AsyncGenerator<any> {
        const docs = await this.execute(filter, undefined, sortSpec, false);
        for (const doc of docs) yield doc;
    }

    private prepare(doc: any, insert: boolean): any {
        const providedCreatedAt = insert && doc?.createdAt instanceof Date ? doc.createdAt : undefined;
        const full = insert ? deepMerge(this.spec.defaults(), doc) : doc;
        if (this.spec.normalize) this.spec.normalize(full);
        if (!full._id) full._id = newId();
        full.id = full._id;
        const now = new Date();
        full.createdAt = providedCreatedAt ?? now;
        full.updatedAt = now;
        return full;
    }

    private async fetch(filter: any): Promise<any[]> {
        const { sql, params } = buildCoarseWhere(this.spec.sqlColumns, filter);
        const query = `SELECT * FROM \`${this.spec.table}\` ${sql}`;
        const [rows] = await this.pool.query(query, params);
        return (rows as any[]).map(row => this.spec.fromRow(row));
    }

    private async insertRow(doc: any): Promise<void> {
        const values = this.spec.columnValues(doc);
        const placeholders = this.spec.columns.map(() => "?").join(", ");
        const sql = `INSERT INTO \`${this.spec.table}\` (${this.spec.columns.map(column => `\`${column}\``).join(", ")}) VALUES (${placeholders})`;
        await this.pool.execute(sql, values);
    }

    private async updateRow(doc: any): Promise<void> {
        const values = this.spec.columnValues(doc);
        const id = values[0];
        const assignments = this.spec.columns.slice(1).map(column => `\`${column}\` = ?`).join(", ");
        const sql = `UPDATE \`${this.spec.table}\` SET ${assignments} WHERE \`id\` = ?`;
        await this.pool.execute(sql, [...values.slice(1), id]);
    }

    private async deleteByIds(ids: string[]): Promise<void> {
        const placeholders = ids.map(() => "?").join(", ");
        await this.pool.execute(`DELETE FROM \`${this.spec.table}\` WHERE \`id\` IN (${placeholders})`, ids);
    }
}
