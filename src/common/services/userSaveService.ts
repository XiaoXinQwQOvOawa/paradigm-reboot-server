import { FastifyInstance } from "fastify";
import type { UserSaveDoc } from "../models/UserSave";
import { UserDoc } from "../models/User";

export function buildUserSaveService(app: FastifyInstance) {
    const { UserSave } = app.models;

    async function handleSpecialSaveKey(user: UserDoc, key: string, value: any) {
        // The fake "weathercontroller" page in the client stores this flag and
        // expects the background mail to be waiting in the mailbox right away.
        if (key == "/sp/storm_rage_mail" && Number(value) == 1) {
            try {
                await app.mailService.gameplaySendStormyRageMail(user);
            } catch (error) {
                // Do not fail the save write because the optional story mail
                // could not be created; ensureStormyRageMail retries later.
                app.log.error({ err: error }, "failed to send Stormy Rage mail");
            }
        }
    }

    return {
        async getSave(user: UserDoc): Promise<UserSaveDoc> {
            // This specifically create a new save entry if not exist
            // Why? Because I don't want to write handling for non-existence save. Yeah. I'm that lazy.
            return UserSave.findOneAndUpdate({ userId: user._id }, {}, { upsert: true, new: true, setDefaultsOnInsert: true });
        },

        async peekSave(user: UserDoc): Promise<UserSaveDoc | null> {
            // Read-only variant. Checking gameplay flags must not bump the save
            // timestamp, otherwise the client keeps seeing a "newer" save.
            return UserSave.findOne({ userId: user._id });
        },

        async setSave(user: UserDoc, key: string, value: any) {
            await UserSave.findOneAndUpdate(
                { userId: user._id },
                { $set: { [`data.${key}`]: value } },
                { upsert: true, new: true, setDefaultsOnInsert: true }
            );

            await handleSpecialSaveKey(user, key, value);
        },

        async setSaves(user: UserDoc, map: {[key: string]: any}) {
            const update: {[key: string]: any} = {};
            for (const [key, value] of Object.entries(map)) {
                update[`data.${key}`] = value;
            }
            
            await UserSave.findOneAndUpdate(
                { userId: user._id },
                { $set: update },
                { upsert: true, new: true, setDefaultsOnInsert: true }
            );

            // The client sends save updates through /user/update_save, not
            // setSave, so special side effects must be handled here as well.
            for (const [key, value] of Object.entries(map)) {
                await handleSpecialSaveKey(user, key, value);
            }
        }
    };
}
