import { FastifyPluginAsync } from "fastify";
import { ROOT_PAGE_HTML } from "../views/rootPage";

/**
 * Serves a human-friendly HTML page on `GET /`.
 *
 * Register it on every instance that is reachable from a browser (game API and
 * battle server) so the root path no longer answers with the default
 * `{"message":"Route GET:/ not found",...}` JSON. HEAD is handled by Fastify's
 * automatic head routes.
 */
const rootPagePlugin: FastifyPluginAsync = async (app) => {
    app.get("/", async (request, reply) => {
        return reply
            .code(200)
            .type("text/html; charset=utf-8")
            .send(ROOT_PAGE_HTML);
    });
};

export default rootPagePlugin;
