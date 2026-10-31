export interface MailMessage {
    from?: string;
    to: string | string[];
    subject: string;
    text: string;
}

export interface MailTransport {
    sendMail(message: MailMessage): Promise<any>;
}

export function buildMailTransport(config: {
    RESEND_API_KEY: string;
    RESEND_FROM: string;
    MAIL_DEBUG: boolean;
}): MailTransport {
    return {
        async sendMail(message: MailMessage) {
            const from = config.RESEND_FROM || message.from || "no-reply@localhost";
            const recipients = Array.isArray(message.to) ? message.to : [message.to];

            // Empty API key is treated as debug mode so a fresh deployment can
            // still register accounts by reading the server console.
            if (config.MAIL_DEBUG || !config.RESEND_API_KEY) {
                console.log(
                    `[mail:debug] to=${recipients.join(",")} from=${from} subject=${message.subject}\n${message.text}`
                );
                return { debug: true };
            }

            const response = await fetch("https://api.resend.com/emails", {
                method: "POST",
                headers: {
                    Authorization: `Bearer ${config.RESEND_API_KEY}`,
                    "Content-Type": "application/json",
                },
                body: JSON.stringify({
                    from,
                    to: recipients,
                    subject: message.subject,
                    text: message.text,
                }),
            });

            if (!response.ok) {
                const body = await response.text().catch(() => "");
                throw new Error(`Resend request failed (${response.status}): ${body}`);
            }
            return response.json();
        },
    };
}
