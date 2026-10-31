import { FastifyPluginAsync, FastifyReply, FastifyRequest } from "fastify";
import { Readable } from "stream";

interface PlatformParams {
    platform?: string;
}

interface AssetParams extends PlatformParams {
    "*": string;
}

function publicBase(app: any, request: FastifyRequest): string {
    const configured = String(app.config.PUBLIC_API_BASE || "").replace(/\/+$/, "");
    return configured || `${request.protocol}://${request.host}`;
}

function originBase(app: any): string {
    return String(app.config.HOTASSETS_ORIGIN || "").replace(/\/+$/, "");
}

function resourceUrl(
    app: any,
    request: FastifyRequest,
    platform: string,
    kind: "catalog" | "catalog_checksum" | "asset",
    assetPath?: string
): string {
    const origin = originBase(app);
    if (origin) {
        if (kind === "asset") return `${origin}/assets/${platform}/${assetPath ?? ""}`;
        return `${origin}/catalog/${platform}/${kind}.json`;
    }

    const base = publicBase(app, request);
    if (kind === "asset") return `${base}/server/hotassets/download_asset/${platform}/${assetPath ?? ""}`;
    if (kind === "catalog_checksum") return `${base}/server/hotassets/download_catalog_checksum/${platform}`;
    return `${base}/server/hotassets/download_catalog/${platform}`;
}

function normalizeAssetPath(input: string): string {
    return input
        .replace(/^\{[^}]+\}\//, "")
        .replace(/^\/+/, "");
}

async function proxy(
    request: FastifyRequest,
    reply: FastifyReply,
    url: string
) {
    const headers: Record<string, string> = {
        // Keep byte ranges/content-length consistent between origin and client.
        "Accept-Encoding": "identity",
    };
    if (request.headers.range) headers.Range = String(request.headers.range);

    let upstream: Response;
    try {
        upstream = await fetch(url, { headers, redirect: "follow" });
    } catch (error: any) {
        reply.code(502);
        return { status: "failed", code: "HOTASSETS_ORIGIN_UNAVAILABLE", message: error?.message ?? "fetch failed" };
    }

    const encoding = upstream.headers.get("content-encoding");
    reply.code(upstream.status);
    for (const name of ["content-type", "content-length", "accept-ranges", "content-range", "etag", "last-modified"]) {
        if (name === "content-length" && encoding) continue;
        const value = upstream.headers.get(name);
        if (value) reply.header(name, value);
    }

    if (!upstream.body) return reply.send();
    return reply.send(Readable.fromWeb(upstream.body as any));
}

const serverRoutes: FastifyPluginAsync = async (app) => {
    // NOTE: These three don't exist in the actual server lol
    app.get(
        "/download_catalog/:platform",
        async (request, reply) => {
            const platform = (request.params as PlatformParams).platform?.toLowerCase();
            if (platform !== "ios" && platform !== "android") {
                reply.status(400);
                return { status: "failed", code: "INVALID_PLATFORM" };
            }

            const origin = originBase(app);
            if (origin) {
                return proxy(request, reply, `${origin}/catalog/${platform}/catalog.json`);
            }

            return app.gameDataService.getCatalog(platform).data;
        }
    );

    app.get(
        "/download_catalog_checksum/:platform",
        async (request, reply) => {
            const platform = (request.params as PlatformParams).platform?.toLowerCase();
            if (platform !== "ios" && platform !== "android") {
                reply.status(400);
                return { status: "failed", code: "INVALID_PLATFORM" };
            }

            const origin = originBase(app);
            if (origin) {
                return proxy(request, reply, `${origin}/catalog/${platform}/catalog_checksum.json`);
            }

            return app.gameDataService.getCatalog(platform).checksum;
        }
    );

    app.get(
        "/download_asset/:platform/*",
        async (request, reply) => {
            const params = request.params as AssetParams;
            const platform = params.platform?.toLowerCase();
            if (platform !== "ios" && platform !== "android") {
                reply.status(400);
                return { status: "failed", code: "INVALID_PLATFORM" };
            }

            const assetPath = normalizeAssetPath(params["*"] ?? "");
            if (!assetPath) {
                reply.status(404);
                return "";
            }

            const origin = originBase(app);
            if (origin) {
                return proxy(
                    request,
                    reply,
                    `${origin}/assets/${platform}/${assetPath}`
                );
            }

            if (!app.gameDataService.assetExists(platform, assetPath)) {
                reply.status(404);
                return "";
            }

            return reply.send(app.gameDataService.createAssetBinaryStreaming(request, reply, platform, assetPath));
        }
    );

    app.get(
        "/catalog",
        { preHandler: app.authService.verifyAuthToken, config: { encrypted: true } },
        async (request, reply) => {
            if (!request.user) {
                return { status: "failed", code: "USER_NOT_FOUND" };
            }

            const platform = (request.headers["x-platform"] as string)?.toLowerCase();
            if (platform !== "ios" && platform !== "android") {
                reply.status(400);
                return { status: "failed", code: "INVALID_PLATFORM" };
            }

            return {
                status: "OK",
                url: {
                    catalog: resourceUrl(app, request, platform, "catalog"),
                    checksum: resourceUrl(app, request, platform, "catalog_checksum"),
                },
                version: app.gameDataService.getCatalogMetadata().version,
            };
        }
    );

    app.post(
        "/sign",
        { preHandler: app.authService.verifyAuthToken, config: { encrypted: true } },
        async (request, reply) => {
            if (!request.user) {
                return { status: "failed", code: "USER_NOT_FOUND" };
            }

            const platform = (request.headers["x-platform"] as string)?.toLowerCase();
            if (platform !== "ios" && platform !== "android") {
                reply.status(400);
                return { status: "failed", code: "INVALID_PLATFORM" };
            }

            const { url_list } = request.body as { url_list: string[] };

            const data: { [key: string]: string } = {};
            for (const url of url_list) {
                const assetPath = normalizeAssetPath(url);
                data[url] = resourceUrl(app, request, platform, "asset", assetPath);
            }
            return { status: "OK", data };
        }
    );

    app.get(
        "/translation",
        { preHandler: app.authService.verifyAuthToken, config: { encrypted: true } },
        async (request, reply) => {
            return { "status": "OK", "data": app.gameDataService.getTranslations() };
        }
    );

    app.get(
        "/songmeta",
        { preHandler: app.authService.verifyAuthToken, config: { encrypted: true } },
        async (request, reply) => {
            return { "status": "OK", "data": app.gameDataService.getSongMeta() };
        }
    );
};

export default serverRoutes;
