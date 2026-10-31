import fp from "fastify-plugin";
import { FastifyInstance } from "fastify";

import { createUserModel } from "../models/User";
import { createUserSaveModel } from "../models/UserSave";
import { createPlayResultModel } from "../models/PlayResult";
import { createMailModel } from "../models/Mail";
import { createVerifyModel } from "../models/Verify";
import { createRankPlayModel } from "../models/RankPlay";
import { createBattleParticipationModel } from "../models/BattleParticipation";

declare module "fastify" {
    interface FastifyInstance {
        models: {
            User: ReturnType<typeof createUserModel>;
            UserSave: ReturnType<typeof createUserSaveModel>;
            Mail: ReturnType<typeof createMailModel>;
            PlayResult: ReturnType<typeof createPlayResultModel>;
            Verify: ReturnType<typeof createVerifyModel>;
            RankPlay: ReturnType<typeof createRankPlayModel>;
            BattleParticipation: ReturnType<typeof createBattleParticipationModel>;
        };
    }
}

export default fp(async (fastify: FastifyInstance) => {
    fastify.decorate("models", {
        User: createUserModel(fastify.mysql),
        UserSave: createUserSaveModel(fastify.mysql),
        Mail: createMailModel(fastify.mysql),
        PlayResult: createPlayResultModel(fastify.mysql),
        Verify: createVerifyModel(fastify.mysql),
        RankPlay: createRankPlayModel(fastify.mysql),
        BattleParticipation: createBattleParticipationModel(fastify.mysql),
    });
});
