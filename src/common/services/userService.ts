import { FastifyInstance } from "fastify";
import bcrypt from "bcryptjs";
import type { UserDoc } from "../models/User";

export function buildUserService(app: FastifyInstance) {
    const { User, Verify } = app.models;

    return {
        async hashPassword(password: string): Promise<string> {
            return await bcrypt.hash(password, 10);
        },

        /**
         * 全服下一个序号，按注册顺序递增。`username_code` 是 AUTO_INCREMENT
         * 列，所以删号也不会回退，序号不会复用。
         */
        async nextUsernameCode(): Promise<number> {
            const [rows] = await app.mysql.query(
                "SELECT AUTO_INCREMENT AS next_code FROM information_schema.TABLES " +
                "WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'users'",
            );
            const value = Number((rows as any[])[0]?.next_code);
            if (Number.isFinite(value) && value > 0) {
                return value;
            }

            const [fallback] = await app.mysql.query(
                "SELECT COALESCE(MAX(username_code), 0) + 1 AS next_code FROM users",
            );
            return Number((fallback as any[])[0]?.next_code) || 1;
        },

        async createUser(email: string, password: string): Promise<UserDoc> {
            const passwordHash = await this.hashPassword(password);

            // Two registrations can read the same AUTO_INCREMENT value; the
            // UNIQUE key on username_code rejects the loser, which then retries
            // with the next number.
            for (let attempt = 0; attempt < 5; attempt++) {
                const selectedCode = await this.nextUsernameCode();
                try {
                    return await User.create({
                        username: "",
                        usernameCode: selectedCode,
                        hasSetUsername: false,
                        email,
                        passwordHash,

                        eco: {
                            ac: app.config.CONFIG_DEFAULT_AC,
                            dp: app.config.CONFIG_DEFAULT_DP,
                            navi: app.config.CONFIG_DEFAULT_NAVI,
                        },
                    });
                } catch (error: any) {
                    const duplicateCode = error?.code === "ER_DUP_ENTRY" &&
                        String(error?.sqlMessage ?? "").includes("uq_users_username_code");
                    if (!duplicateCode || attempt === 4) {
                        throw error;
                    }
                }
            }

            throw new Error("Failed to allocate a username code");
        },

        async setInitialUsername(user: UserDoc, username: string) {
            // The UID is fixed at registration; choosing a name only fills in
            // the display name.
            const result = await User.findByIdAndUpdate(
                user._id,
                {
                    $set: {
                        username,
                        hasSetUsername: true,
                    },
                },
                { new: true },
            );
            if (result) {
                user.username = result.username;
                user.hasSetUsername = result.hasSetUsername;
            }
        },

        async findByEmail(email: string): Promise<UserDoc | null> {
            return User.findOne({ email });
        },

        async findByNameAndCode(
            username: string,
            usernameCode: number,
        ): Promise<UserDoc | null> {
            return User.findOne({ username, usernameCode });
        },

        async findById(id: string): Promise<UserDoc | null> {
            return User.findById(id);
        },

        async deleteUser(id: string) {
            const user = await User.findById(id);
            if (!user) {
                return null;
            }

            await Verify.deleteMany({ userId: id });
            await User.deleteOne({ _id: id });
        },

        async addEconomy(
            user: UserDoc,
            ecoType: "ac" | "dp" | "navi",
            amount: number,
        ) {
            const result = await User.findByIdAndUpdate(
                user._id,
                { $inc: { [`eco.${ecoType}`]: amount } },
                { new: true },
            );
            if (result) {
                user.eco[ecoType] = result.eco[ecoType];
            }
        },

        async addOwnedItem(
            user: UserDoc,
            itemType: "titles" | "backgrounds" | "purchases",
            itemId: string,
            isNew = true,
        ) {
            if (user.owned[itemType].some((item) => item.id === itemId)) {
                return;
            }

            const result = await User.findByIdAndUpdate(
                user._id,
                {
                    $push: {
                        [`owned.${itemType}`]: {
                            id: itemId,
                            acquiredAt: new Date(),
                            new: isNew,
                        },
                    },
                },
                { new: true },
            );

            if (result) {
                user.owned[itemType] = result.owned[itemType];
            }
        },

        async setHasReadOwnedItem(
            user: UserDoc,
            itemType: "titles" | "backgrounds" | "purchases",
            itemId: string,
        ) {
            const result = await User.updateOne(
                { _id: user._id, [`owned.${itemType}.id`]: itemId },
                {
                    $set: {
                        [`owned.${itemType}.$[item].new`]: false,
                    },
                },
                { arrayFilters: [{ "item.id": itemId }] },
            );

            if (result.modifiedCount > 0) {
                for (const item of user.owned[itemType]) {
                    if (item.id === itemId) {
                        item.new = false;
                    }
                }
            }
        },

        async changeStyle(
            user: UserDoc,
            type: "background" | "title",
            id: string,
        ) {
            const result = await User.findByIdAndUpdate(
                user._id,
                {
                    $set: {
                        [`style.${type}`]: id,
                    },
                },
                { new: true },
            );

            if (result) {
                user.style[type] = result.style[type];
            }
        },

        async changeUsername(
            user: UserDoc,
            username: string,
            usernameCode: number,
        ) {
            const result = await User.findByIdAndUpdate(
                user._id,
                {
                    $set: {
                        username,
                        usernameCode,
                    },
                },
                { new: true },
            );
            if (result) {
                user.username = result.username;
                user.usernameCode = result.usernameCode;
            }
        },

        async setMailFavorite(user: UserDoc, mailId: string, favorite: boolean) {
            // A mail the player chose to keep is by definition a seen mail,
            // otherwise it would keep counting as unread forever.
            const update = favorite
                ? { $addToSet: { mailsFavorite: mailId, mailsRead: mailId } }
                : { $pull: { mailsFavorite: mailId } };
            const result = await User.findByIdAndUpdate(user._id, update, { new: true });
            if (result) {
                user.mailsFavorite = result.mailsFavorite;
                user.mailsRead = result.mailsRead;
            }
        },

        async deleteMail(user: UserDoc, mailId: string) {
            const result = await User.findByIdAndUpdate(
                user._id,
                { $addToSet: { mailsDeleted: mailId } },
                { new: true },
            );
            if (result) {
                user.mailsDeleted = result.mailsDeleted;
            }
        },

        async deleteAllMails(user: UserDoc, mailIds: string[]) {
            if (mailIds.length === 0) {
                return;
            }

            const result = await User.findByIdAndUpdate(
                user._id,
                { $addToSet: { mailsDeleted: { $each: mailIds } } },
                { new: true },
            );
            if (result) {
                user.mailsDeleted = result.mailsDeleted;
            }
        },

        async readAnnouncement(user: UserDoc, announcementId: string) {
            const result = await User.findByIdAndUpdate(
                user._id,
                { $addToSet: { announcementsRead: announcementId } },
                { new: true },
            );
            if (result) {
                user.announcementsRead = result.announcementsRead;
            }
        },

        async changePassword(user: UserDoc, password: string) {
            const hashedPassword = await this.hashPassword(password);
            const result = await User.findByIdAndUpdate(
                user._id,
                {
                    $set: {
                        passwordHash: hashedPassword,
                    },
                },
                { new: true },
            );
            if (result) {
                user.passwordHash = result.passwordHash;
            }
        },

        async setRankSession(user: UserDoc, sessionId: string) {
            const result = await User.findByIdAndUpdate(
                user._id,
                {
                    $set: {
                        currentRankSession: sessionId,
                    },
                },
                { new: true },
            );
            if (result) {
                user.currentRankSession = result.currentRankSession;
            }
        },

        findRankResultById(user: UserDoc, rankId: string) {
            return user.ranksResult.find((result) => result.id == rankId);
        },

        async setRankResult(
            user: UserDoc,
            rankId: string,
            totalScore: number,
            clearState: number,
            fcAdState: number,
            passedStars: number,
            maxViewChartCount: number,
            claimedRewards: string[],
        ) {
            const result = await User.updateOne(
                { _id: user._id, "ranksResult.id": rankId },
                {
                    $set: {
                        "ranksResult.$.totalScore": totalScore,
                        "ranksResult.$.clearState": clearState,
                        "ranksResult.$.fcAdState": fcAdState,
                        "ranksResult.$.passedStars": passedStars,
                        "ranksResult.$.maxViewChartCount": maxViewChartCount,
                        "ranksResult.$.claimedRewards": claimedRewards,
                    },
                },
            );

            if (result.modifiedCount == 0) {
                const result = await User.findByIdAndUpdate(user._id, {
                    $push: {
                        ranksResult: {
                            id: rankId,
                            totalScore,
                            clearState,
                            fcAdState,
                            passedStars,
                            maxViewChartCount,
                            claimedRewards,
                        },
                    },
                });
                if (result) {
                    user.ranksResult.push({
                        id: rankId,
                        totalScore,
                        clearState,
                        fcAdState,
                        passedStars,
                        maxViewChartCount,
                        claimedRewards,
                    });
                }
            } else {
                const updatedResult = user.ranksResult.find(
                    (result) => result.id == rankId,
                );
                if (updatedResult) {
                    updatedResult.totalScore = totalScore;
                    updatedResult.clearState = clearState;
                    updatedResult.fcAdState = fcAdState;
                    updatedResult.passedStars = passedStars;
                    updatedResult.maxViewChartCount = maxViewChartCount;
                    updatedResult.claimedRewards = claimedRewards;
                }
            }
        },

        async updateMaxClearedCommonChallenge(user: UserDoc, maxCleared: number) {
            const result = await User.findByIdAndUpdate(
                user._id,
                {
                    $set: {
                        maxClearedCommonChallenge: maxCleared,
                    },
                },
                { new: true },
            );
            if (result) {
                user.maxClearedCommonChallenge = result.maxClearedCommonChallenge;
            }
        }
    };
}
