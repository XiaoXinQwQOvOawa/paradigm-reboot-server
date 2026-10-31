#!/usr/bin/env node
/*
 * End-to-end smoke test for a patched Paradigm: Reboot client.
 *
 * It performs the same calls as the client: plain JSON registration/login,
 * AES-128-CBC encrypted /server calls, the hot-asset catalog handshake and a
 * battle WebSocket heartbeat.  Run while the server is up:
 *
 *   node scripts/test_client_protocol.js
 *
 * The registration step requires GAME_REGISTRATION_ENABLED=true on the server;
 * with the default (false) only login can be exercised.
 */

const crypto = require("crypto");

const API = process.env.TEST_API || "http://127.0.0.1:3000";
const BATTLE = process.env.TEST_BATTLE || "http://127.0.0.1:3002";
const API_KEY = Buffer.from(process.env.TEST_API_KEY || "paradigmapikey00");
const BATTLE_KEY = Buffer.from(process.env.TEST_BATTLE_KEY || "paradigmbattle00");

function assert(condition, message) {
    if (!condition) throw new Error(message);
}

function encryptJson(value, key) {
    const iv = crypto.randomBytes(16);
    const cipher = crypto.createCipheriv("aes-128-cbc", key, iv);
    return Buffer.concat([
        iv,
        cipher.update(Buffer.from(JSON.stringify(value))),
        cipher.final(),
    ]);
}

function decryptJson(buffer, key) {
    const iv = buffer.subarray(0, 16);
    const decipher = crypto.createDecipheriv("aes-128-cbc", key, iv);
    return JSON.parse(
        Buffer.concat([decipher.update(buffer.subarray(16)), decipher.final()]).toString("utf8")
    );
}

async function requestJson(method, path, body, headers = {}) {
    const response = await fetch(`${API}${path}`, {
        method,
        headers: { "Content-Type": "application/json", ...headers },
        body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = await response.text();
    let data;
    try { data = JSON.parse(text); } catch { data = text; }
    if (!response.ok) throw new Error(`${method} ${path}: HTTP ${response.status}: ${text.slice(0, 300)}`);
    return data;
}

async function encryptedGet(path, session, headers = {}) {
    const response = await fetch(`${API}${path}`, {
        headers: { "X-Session": session, ...headers },
    });
    const buffer = Buffer.from(await response.arrayBuffer());
    if (!response.ok) throw new Error(`GET ${path}: HTTP ${response.status}`);
    return decryptJson(buffer, API_KEY);
}

async function encryptedPost(path, session, body, headers = {}) {
    const response = await fetch(`${API}${path}`, {
        method: "POST",
        headers: {
            "Content-Type": "application/octet-stream",
            "X-Session": session,
            ...headers,
        },
        body: encryptJson(body, API_KEY),
    });
    const buffer = Buffer.from(await response.arrayBuffer());
    if (!response.ok) throw new Error(`POST ${path}: HTTP ${response.status}`);
    return decryptJson(buffer, API_KEY);
}

function battleWebSocket(token) {
    const WebSocket = require("ws");
    return new Promise((resolve, reject) => {
        const socket = new WebSocket(`${BATTLE.replace(/^http/, "ws")}/battle_ws`, {
            headers: { Authorization: `Bearer ${token}` },
        });
        const timer = setTimeout(() => {
            socket.terminate();
            reject(new Error("battle websocket timed out"));
        }, 8000);
        let settled = false;
        const settle = (fn, value) => {
            if (settled) return;
            settled = true;
            clearTimeout(timer);
            fn(value);
        };
        socket.on("open", () => {
            setTimeout(() => {
                if (socket.readyState !== socket.OPEN) return;
                socket.send(encryptJson({
                    action: "heartbeat",
                    nonce: crypto.randomUUID(),
                    timestamp: Math.floor(Date.now() / 1000),
                    data: {},
                }, BATTLE_KEY).toString("base64"));
            }, 300);
        });
        socket.on("message", data => {
            try {
                const decoded = decryptJson(Buffer.from(data.toString(), "base64"), BATTLE_KEY);
                socket.close();
                settle(resolve, decoded);
            } catch (error) {
                socket.close();
                settle(reject, error);
            }
        });
        socket.on("error", error => {
            settle(reject, error);
        });
        socket.on("close", (code, reason) => {
            console.log(`WS closed code=${code} reason=${reason.toString()}`);
            settle(reject, new Error(`battle websocket closed (${code} ${reason.toString()})`));
        });
        socket.on("unexpected-response", async (req, res) => {
            const body = await new Promise(done => {
                let text = "";
                res.on("data", chunk => { text += chunk; });
                res.on("end", () => done(text));
            });
            settle(reject, new Error(`battle websocket upgrade failed: ${res.statusCode} ${body}`));
        });
    });
}

(async () => {
    console.log(`API    ${API}`);
    console.log(`BATTLE ${BATTLE}`);

    const globalConfig = await requestJson("GET", "/global.json");
    assert(globalConfig.mainServer && globalConfig.mainServer.isInMaintenance === false, "global.json invalid");
    console.log("PASS global.json");

    const email = `zcode_test_${Date.now()}@example.com`;
    const password = "ZcodeTest123!";
    const sent = await requestJson("POST", "/user/register/send_code", { email });
    assert(sent.status === "success" && sent.debugCode, "no debug registration code");
    const verified = await requestJson("POST", "/user/register/verify", {
        email,
        actionCode: sent.debugCode,
    });
    assert(verified.verifyCode, "no verify code");
    const confirmed = await requestJson("POST", "/user/register/confirm", {
        email,
        verifyCode: verified.verifyCode,
        password,
    });
    assert(confirmed.status === "success", "registration failed");
    console.log("PASS registration");

    const status = await requestJson("POST", "/user/login/status", { email });
    assert(status.canBeLoginByPassword === true, "login/status cannot use password");
    const login = await requestJson("POST", "/user/login/password", { email, password });
    assert(login.authToken, "no authToken");
    console.log("PASS password login");

    const serverLogin = await encryptedGet("/server/user/login", login.authToken);
    assert(serverLogin.status === "OK", "server login status");
    assert(serverLogin.latest_ver === 99, `latest_ver is ${serverLogin.latest_ver}`);
    assert(serverLogin.battle_token, "no battle token");
    console.log("PASS encrypted /server/user/login");

    const init = await encryptedGet("/server/user/init_client", login.authToken);
    assert(init.status === "OK" && init.user_info, "init_client failed");
    console.log("PASS encrypted /server/user/init_client");

    const catalog = await encryptedGet("/server/hotassets/catalog", login.authToken, {
        "X-Platform": "Android",
    });
    assert(catalog.status === "OK", "catalog status");
    assert(catalog.version === 173, `catalog version is ${catalog.version}`);
    assert(catalog.url && catalog.url.catalog && catalog.url.checksum, "catalog urls missing");
    const catalogText = await (await fetch(catalog.url.catalog)).text();
    assert(catalogText.includes("AddressablesMainContentCatalog"), "downloaded catalog invalid");
    const checksum = await (await fetch(catalog.url.checksum)).json();
    assert(checksum && typeof checksum === "object", "checksum invalid");
    console.log("PASS hotassets catalog");

    const battleInfo = await (await fetch(`${BATTLE}/init_client`, {
        headers: { Authorization: `Bearer ${serverLogin.battle_token}` },
    })).json();
    assert(battleInfo.status === "ok", "battle init_client failed");
    console.log("PASS battle /init_client");

    const heartbeat = await battleWebSocket(serverLogin.battle_token);
    assert(heartbeat.status === "ok" && heartbeat.code === "OK", "battle heartbeat failed");
    console.log("PASS battle websocket heartbeat");

    console.log("ALL PASS");
})().catch(error => {
    console.error("FAIL", error);
    process.exitCode = 1;
});
