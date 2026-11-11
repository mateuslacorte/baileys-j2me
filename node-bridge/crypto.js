const crypto = require('crypto');

/**
 * Derives a 256-bit AES key from deviceKey and dynamic salt using SHA-256.
 * Matches Rust's derive_key implementation.
 */
function deriveKey(deviceKey, saltBuffer) {
    const hash = crypto.createHash('sha256');
    hash.update(Buffer.from(deviceKey, 'utf8'));
    hash.update(saltBuffer);
    hash.update(Buffer.from('baileys-j2me-chat-store-v1', 'utf8'));
    return hash.digest();
}

/**
 * Encrypts a JavaScript object (or JSON string) using dynamic AES-256-GCM.
 * Generates fresh random 16-byte salt and 12-byte IV for every encryption.
 */
function encryptChatsStore(dataObjOrStr, deviceKey) {
    if (!deviceKey) {
        throw new Error('deviceKey is required for encryption');
    }
    const plainStr = typeof dataObjOrStr === 'string' ? dataObjOrStr : JSON.stringify(dataObjOrStr);
    const salt = crypto.randomBytes(16);
    const iv = crypto.randomBytes(12);
    const key = deriveKey(deviceKey, salt);

    const cipher = crypto.createCipheriv('aes-256-gcm', key, iv);
    const encrypted = Buffer.concat([cipher.update(plainStr, 'utf8'), cipher.final()]);
    const tag = cipher.getAuthTag();

    const envelope = {
        _encrypted: true,
        version: 1,
        algorithm: 'aes-256-gcm',
        salt: salt.toString('hex'),
        iv: iv.toString('hex'),
        tag: tag.toString('hex'),
        data: encrypted.toString('base64')
    };

    return JSON.stringify(envelope, null, 2);
}

/**
 * Decrypts an encrypted envelope using AES-256-GCM and the device key.
 * If the data is not encrypted (legacy format), parses and returns it.
 */
function decryptChatsStore(rawContent, deviceKey) {
    if (!rawContent || !rawContent.trim()) {
        return null;
    }
    const parsed = typeof rawContent === 'string' ? JSON.parse(rawContent) : rawContent;
    if (!parsed || !parsed._encrypted) {
        return parsed; // legacy unencrypted format
    }

    if (!deviceKey) {
        throw new Error('Device key is required to decrypt encrypted chat store');
    }

    const salt = Buffer.from(parsed.salt, 'hex');
    const iv = Buffer.from(parsed.iv, 'hex');
    const tag = Buffer.from(parsed.tag, 'hex');
    const encData = Buffer.from(parsed.data, 'base64');

    const key = deriveKey(deviceKey, salt);
    const decipher = crypto.createDecipheriv('aes-256-gcm', key, iv);
    decipher.setAuthTag(tag);

    const decrypted = Buffer.concat([decipher.update(encData), decipher.final()]);
    return JSON.parse(decrypted.toString('utf8'));
}

module.exports = {
    deriveKey,
    encryptChatsStore,
    decryptChatsStore
};
