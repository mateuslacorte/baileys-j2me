const { default: makeWASocket, useMultiFileAuthState, Browsers } = require('@whiskeysockets/baileys');
const pino = require('pino');
const fs = require('fs');
const path = require('path');
const FileChatStore = require('./store');
const { safeSend } = require('./utils');
const { registerEvents } = require('./events');
const { registerCommands } = require('./commands');

process.stdout.on('error', (err) => {
    if (err.code === 'EPIPE') process.exit(0);
});

const deviceId = process.argv[2] || 'default_device';
const deviceKey = process.argv[3] || process.env.DEVICE_KEY || '';
const sessionDir = path.join(__dirname, '..', 'sessions', deviceId);

if (!fs.existsSync(sessionDir)) {
    fs.mkdirSync(sessionDir, { recursive: true });
}

const store = new FileChatStore(sessionDir, deviceKey);

let currentSock = null;
let reconnectCount = 0;

function retire(sock) {
    if (!sock) return;
    try { sock.ev.removeAllListeners(); } catch (_) {}
    try { sock.end(undefined); } catch (_) {}
}

function scheduleReconnect(sock, clearAuth) {
    if (currentSock !== sock) return;
    if (clearAuth) reconnectCount = 0;
    reconnectCount++;
    const delay = Math.min(3000 * Math.pow(2, reconnectCount - 1), 60000);
    console.error('[bridge] ' + deviceId + ' reconnect #' + reconnectCount + ' in ' + delay + 'ms');
    setTimeout(() => {
        if (currentSock !== sock) return;
        startBridge().catch(err => safeSend({ type: 'error', error: err.message }));
    }, delay);
}

async function startBridge() {
    const { state, saveCreds } = await useMultiFileAuthState(sessionDir);

    const sock = makeWASocket({
        auth: state,
        printQRInTerminal: false,
        logger: pino({ level: 'silent' }),
        syncFullHistory: false,
        browser: Browsers.ubuntu('Chrome')
    });

    const previous = currentSock;
    currentSock = sock;
    retire(previous);

    registerEvents(sock, {
        deviceId,
        sessionDir,
        store,
        saveCreds,
        onReconnect: (clearAuth) => scheduleReconnect(sock, clearAuth)
    });
}

registerCommands(() => currentSock, { deviceId, store });

startBridge().catch(err => {
    safeSend({ type: 'error', error: err.message });
    process.exit(1);
});
