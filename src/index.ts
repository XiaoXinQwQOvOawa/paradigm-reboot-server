import fastify from "fastify";
import fastifyEnv from "@fastify/env";

import encryptionPlugin from "./common/plugins/encryption";
import authPlugin from "./common/plugins/auth";
import rootPagePlugin from "./common/plugins/rootPage";
import mysqlPlugin from "./common/plugins/mysql";
import modelsPlugin from "./common/plugins/models";
import servicesPlugin from "./common/plugins/services";
import { buildMailTransport, MailTransport } from "./common/services/emailService";

import apiApp from "./plugins/api";
import gameApiApp from "./plugins/gameapi";
import battleApp from "./plugins/battle";

declare module 'fastify' {
  interface FastifyInstance {
    config: {
      HOST: string,
      PORT: number,
      API_PORT: number,
      BATTLE_PORT: number,
      AES_KEY: string,
      BATTLE_AES_KEY: string,
      TRUST_PROXY: boolean,
      API_KEY: string,
      JWT_SECRET: string,

      MYSQL_HOST: string,
      MYSQL_PORT: number,
      MYSQL_USER: string,
      MYSQL_PASSWORD: string,
      MYSQL_DATABASE: string,
      MYSQL_CONNECTION_LIMIT: number,

      RESEND_API_KEY: string,
      RESEND_FROM: string,
      MAIL_DEBUG: boolean,

      PUBLIC_API_BASE: string,
      HOTASSETS_ORIGIN: string,

      CROSS_DECODE_USE_LINKER: boolean,
      CROSS_DECODE_LINKER_URL: string,
      CROSS_DECODE_LINKER_TOKEN: string,

      CONFIG_DEFAULT_AC: number,
      CONFIG_DEFAULT_DP: number,
      CONFIG_DEFAULT_NAVI: number,

      PARADIGM_ONLINE_ENABLED: boolean,
      PARADIGM_ONLINE_FORCE_ACTIVE: boolean,

      GAME_REGISTRATION_ENABLED: boolean,
    };
    mail: MailTransport;
  }
}
const ENV_SCHEMA = {
  type: 'object',
  required: [ "PORT", "BATTLE_PORT", "AES_KEY", "BATTLE_AES_KEY", "JWT_SECRET", "MYSQL_HOST", "MYSQL_USER", "MYSQL_DATABASE" ],
  properties: {
    HOST: {
      type: "string",
      default: "127.0.0.1"
    },
    PORT: {
      type: 'number',
      default: 3000
    },
    API_PORT: {
      type: 'number',
      default: 3001
    },
    BATTLE_PORT: {
      type: 'number',
      default: 3002
    },
    API_KEY: {
      type: "string",
      default: ""
    },
    TRUST_PROXY: {
      type: "boolean",
      default: true
    },
    AES_KEY: {
      type: "string",
    },
    BATTLE_AES_KEY: {
      type: "string",
    },
    JWT_SECRET: {
      type: "string"
    },

    MYSQL_HOST: {
      type: "string",
      default: "127.0.0.1"
    },
    MYSQL_PORT: {
      type: "number",
      default: 3306
    },
    MYSQL_USER: {
      type: "string",
      default: "root"
    },
    MYSQL_PASSWORD: {
      type: "string",
      default: ""
    },
    MYSQL_DATABASE: {
      type: "string",
      default: "paradih"
    },
    MYSQL_CONNECTION_LIMIT: {
      type: "number",
      default: 10
    },

    RESEND_API_KEY: {
      type: "string",
      default: ""
    },
    RESEND_FROM: {
      type: "string",
      default: ""
    },
    MAIL_DEBUG: {
      type: "boolean",
      default: false
    },

    PUBLIC_API_BASE: {
      type: "string",
      default: ""
    },
    HOTASSETS_ORIGIN: {
      type: "string",
      default: ""
    },

    CROSS_DECODE_USE_LINKER: {
      type: "boolean",
      default: false
    },
    CROSS_DECODE_LINKER_URL: {
      type: "string"
    },
    CROSS_DECODE_LINKER_TOKEN: {
      type: "string"
    },
    
    CONFIG_DEFAULT_AC: {
      type: "number",
      default: 0
    },
    CONFIG_DEFAULT_DP: {
      type: "number",
      default: 0
    },
    CONFIG_DEFAULT_NAVI: {
      type: "number",
      default: 0
    },

    PARADIGM_ONLINE_ENABLED: {
      type: "boolean",
      default: true
    },
    PARADIGM_ONLINE_FORCE_ACTIVE: {
      type: "boolean",
      default: false
    },

    GAME_REGISTRATION_ENABLED: {
      type: "boolean",
      default: false
    },
  }
};

async function main() {
    let gameApiInstance = fastify({ logger: true });
    await gameApiInstance.register(fastifyEnv, { dotenv: true, schema: ENV_SCHEMA });

    // This is very stupid
    if (gameApiInstance.config.TRUST_PROXY) {
        gameApiInstance = fastify({ logger: true, trustProxy: true });
        await gameApiInstance.register(fastifyEnv, { dotenv: true, schema: ENV_SCHEMA });
    }
    gameApiInstance.addHook('preHandler', (request, reply, done) => {
      request.log.info({ url: request.raw.url, method: request.raw.method }, `received ${typeof request.body == "object" ? JSON.stringify(request.body) : request.body}`)
      done()
    })
    gameApiInstance.addHook('onSend', (request, reply, payload, done) => {
      request.log.info({ url: request.raw.url, method: request.raw.method }, `sending ${payload}`)
      done()
    })

    await gameApiInstance.decorate("mail", buildMailTransport(gameApiInstance.config));
    await gameApiInstance.register(mysqlPlugin);
    await gameApiInstance.register(modelsPlugin);
    await gameApiInstance.register(servicesPlugin);
    await gameApiInstance.register(encryptionPlugin, {
        aesKey: Buffer.from(gameApiInstance.config.AES_KEY),
    });
    await gameApiInstance.register(authPlugin);
    // Humans opening the root URL get a page instead of the default 404 JSON.
    await gameApiInstance.register(rootPagePlugin);
    gameApiInstance.register(gameApiApp);
    gameApiInstance.listen({
        port: gameApiInstance.config.PORT,
        host: gameApiInstance.config.HOST,
    });

    const apiInstance = fastify({ logger: true });
    await apiInstance.register(fastifyEnv, { dotenv: true, schema: ENV_SCHEMA });
    await apiInstance.decorate("mail", buildMailTransport(apiInstance.config));
    await apiInstance.register(mysqlPlugin);
    await apiInstance.register(modelsPlugin);
    await apiInstance.register(servicesPlugin);
    await apiInstance.register(authPlugin);
    apiInstance.register(apiApp);
    apiInstance.listen({
        port: apiInstance.config.API_PORT,
        host: apiInstance.config.HOST,
    });

    const battleInstance = fastify({ logger: true });
    await battleInstance.register(fastifyEnv, { dotenv: true, schema: ENV_SCHEMA });
    if (battleInstance.config.CROSS_DECODE_USE_LINKER) {
        if (!battleInstance.config.CROSS_DECODE_LINKER_URL || !battleInstance.config.CROSS_DECODE_LINKER_TOKEN) {
            throw new Error("CROSS_DECODE_LINKER_URL and CROSS_DECODE_LINKER_TOKEN must be set when CROSS_DECODE_USE_LINKER is true");
        }
    }

    await battleInstance.register(mysqlPlugin);
    await battleInstance.register(modelsPlugin);
    await battleInstance.register(servicesPlugin);
    await battleInstance.register(encryptionPlugin, {
        aesKey: Buffer.from(battleInstance.config.BATTLE_AES_KEY),
    });
    await battleInstance.register(authPlugin);
    // Same friendly root page as the game API instance.
    await battleInstance.register(rootPagePlugin);
    battleInstance.register(battleApp);
    battleInstance.listen({
        port: battleInstance.config.BATTLE_PORT,
        host: battleInstance.config.HOST,
    });

    gameApiInstance.playService.recalculateAllRatings().catch(console.error);
}

main().catch(console.error);
