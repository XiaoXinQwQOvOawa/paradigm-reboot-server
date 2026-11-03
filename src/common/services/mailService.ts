import { FastifyInstance } from "fastify";
import type { MailDoc } from "../models/Mail";
import type { UserSaveDoc } from "../models/UserSave";
import { UserDoc } from "../models/User";

// The mailbox UI renders attachments by indexing a fixed sprite list with the
// item type. Unknown types make the client throw while building the mail card
// and leave the whole mailbox non-interactable, so only currency entries may
// be exposed in mail responses. Other rewards stay in the mail record and are
// granted server-side when the mail is opened.
const CLIENT_VISIBLE_ITEM_TYPES = new Set(["ac", "dp", "navi"]);

const STORMY_RAGE_REWARDS = [
    { type: "background", count: 1, id: "BGEverlastingRain" },
    { type: "title", count: 1, id: "SDaizuMaruBothClear" },
];

export function buildMailService(app: FastifyInstance) {
    const { User, Mail } = app.models;

    return {
        async getMails(user: UserDoc): Promise<MailDoc[]> {
            const mails: MailDoc[] = await Mail.find({
                $and: [
                    {
                        $or: [
                            { expireAt: { $exists: false } },
                            { expireAt: { $gt: new Date() } },
                        ],
                    },
                    {
                        $or: [
                            { broadcast: true },
                            { receipents: user._id },
                        ],
                    },
                ],
            });

            const seenStoryMails = new Set<string>();
            return mails.filter((mail: MailDoc) => {
                if (user.mailsDeleted.includes(mail.id)) {
                    return false;
                }

                // Concurrent save syncs could have created more than one copy
                // of the Stormy Rage story mail in the past. Keep only the
                // first one visible so a duplicated list cannot break the
                // client mailbox.
                if (mail.sender === "The Storm" && mail.title === "The Key") {
                    const key = `${mail.sender}\u0000${mail.title}`;
                    if (seenStoryMails.has(key)) {
                        return false;
                    }
                    seenStoryMails.add(key);
                }

                return true;
            });
        },

        async getUnreadMails(user: UserDoc): Promise<MailDoc[]> {
            const mails: MailDoc[] = await this.getMails(user);
            // Favorited mails are kept forever, so they must never drive the
            // "you have unread mail" state.
            return mails.filter((mail: MailDoc) =>
                !user.mailsRead.includes(mail.id) && !user.mailsFavorite.includes(mail.id));
        },

        async getMailItems(user: UserDoc, mailId: string): Promise<{ type: string, count: number, id: string }[] | null> {
            const mail = (await this.getMails(user)).find((item) => item.id === mailId);
            if (!mail) {
                return null;
            }
            return mail.items;
        },

        getVisibleMailItems(mail: MailDoc): { type: string, count: number, id: string }[] {
            return (mail.items ?? []).filter((item: any) =>
                item && CLIENT_VISIBLE_ITEM_TYPES.has(item.type));
        },

        async grantMailItems(user: UserDoc, items: { type: string, count: number, id: string }[]): Promise<void> {
            for (const item of items) {
                if (item.type == "background" || item.type == "title") {
                    const actualType = item.type == "background" ? "backgrounds" : "titles";
                    if (!user.owned[actualType].find((i) => i.id == item.id)) {
                        await app.userService.addOwnedItem(user, actualType, item.id);
                    }
                } else {
                    await app.userService.addEconomy(
                        user,
                        // Is this right?
                        item.type as "ac" | "dp" | "navi",
                        item.count
                    );
                }
            }
        },

        async sendMail(sender: string, title: string, content: string, broadcast: boolean, receipents: string[], expireAt: Date, items: { type: string, count: number, id: string }[], links: { addr: string, text: string }[]): Promise<MailDoc> {
            const result = await Mail.insertOne({
                sender,

                receipents: receipents,
                broadcast,

                title,
                content,

                time: new Date(),
                expireAt,
                items: items,
                link: links,
            });
            return result;
        },

        async hasReadMail(user: UserDoc, mailId: string) {
            return user.mailsRead.includes(mailId);
        },

        async hasClaimedMail(user: UserDoc, mailId: string) {
            return user.mailsClaimed.includes(mailId);
        },

        async readMail(user: UserDoc, mailId: string): Promise<MailDoc[]> {
            if (!user.mailsRead.includes(mailId)) {
                const result = await User.findByIdAndUpdate(
                    user._id,
                    { $addToSet: { mailsRead: mailId } },
                    { new: true }
                );
                
                if (result) {
                    user.mailsRead = result.mailsRead;
                }
            }

            // Attachments the client cannot draw (titles/backgrounds) are never
            // exposed in the mail list, so deliver everything when the mail is
            // opened. Favorited/claimed mails are skipped by claimMail.
            await this.claimMail(user, mailId);

            const mails: MailDoc[] = await this.getMails(user);
            return mails.filter((mail: MailDoc) => !this.hasReadMail(user, mail.id));
        },

        async claimMail(user: UserDoc, mailId: string): Promise<void> {
            const mail = (await this.getMails(user)).find((item) => item.id === mailId);
            if (!mail) {
                return;
            }

            if (!user.mailsClaimed.includes(mailId)) {
                const result = await User.findByIdAndUpdate(
                    user._id,
                    { $addToSet: { mailsClaimed: mailId } },
                    { new: true }
                );
                if (result) {
                    user.mailsClaimed = result.mailsClaimed;
                    await this.grantMailItems(user, await this.getMailItems(user, mailId) ?? []);
                }
            }
        },

        // Gameplay-related mails
        async ensureStormyRageMail(user: UserDoc, existingSave?: UserSaveDoc | null): Promise<void> {
            try {
                const save = existingSave !== undefined
                    ? existingSave
                    : await app.userSaveService.peekSave(user);
                if (save && Number(save.data.get("/sp/storm_rage_mail")) == 1) {
                    await this.gameplaySendStormyRageMail(user);
                }
            } catch (error) {
                // A missing story mail must never make the mailbox unusable.
                app.log.error({ err: error }, "failed to ensure Stormy Rage mail");
            }
        },

        async gameplaySendStormyRageMail(user: UserDoc): Promise<void> {
            // Grant both styles directly: the title normally comes from a
            // client-side achievement and the mailbox cannot render style
            // attachments, so relying on the mail UI would leave the reward
            // locked for some players.
            await this.grantMailItems(user, STORMY_RAGE_REWARDS);

            const existingMail = await Mail.findOne({
                sender: "The Storm",
                title: "The Key",
                receipents: user._id
            });

            if (existingMail) {
                // Repair legacy rows (the first version attached the background
                // as an item, which froze the mailbox).
                if (!Array.isArray(existingMail.items) || existingMail.items.length === 0) {
                    await Mail.findOneAndUpdate(
                        { _id: existingMail._id },
                        { $set: { items: STORMY_RAGE_REWARDS } }
                    );
                }
                // The rewards are already on the account, so keep the client's
                // claimed badge in sync.
                await this.claimMail(user, existingMail.id);
                return;
            }

            const mail = await app.mailService.sendMail(
                "The Storm",
                "The Key",
                "Please save it properly.",
                false,
                [(user._id as any).toString()],
                new Date(Date.now() + 999999999),
                STORMY_RAGE_REWARDS,
                []
            );
            await this.claimMail(user, mail.id);
        }
    };
}
