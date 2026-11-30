const { default: makeWASocket, useMultiFileAuthState } = require('@whiskeysockets/baileys');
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

// The live socket. Reconnects replace it; the previous one is torn down so it can be collected.
let currentSock = null;

function retire(sock) {
    if (!sock) return;
    try { sock.ev.removeAllListeners(); } catch (_) {}
    try { sock.end(undefined); } catch (_) {}
}

async function startBridge() {
    const { state, saveCreds } = await useMultiFileAuthState(sessionDir);

    const sock = makeWASocket({
        auth: state,
        printQRInTerminal: false,
        logger: pino({ level: 'silent' }),
        syncFullHistory: false
    });

    const previous = currentSock;
    currentSock = sock;
    retire(previous);

    registerEvents(sock, {
        deviceId,
        sessionDir,
        store,
        saveCreds,
        // Only the live socket may trigger a reconnect (stale timers from old sockets are ignored).
        onReconnect: () => {
            if (currentSock !== sock) return;
            startBridge().catch(err => safeSend({ type: 'error', error: err.message }));
        }
    });
}

registerCommands(() => currentSock, { deviceId, store });

startBridge().catch(err => {
    safeSend({ type: 'error', error: err.message });
    process.exit(1);
});
