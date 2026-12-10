// The previous Studio's encrypted sharing (src/bikecraft/studio_assets/studio.js,
// "#share-export" and shareOpenBytes) with WebCrypto, outside the page: it seals a
// project the way that Studio downloaded it, and opens a copy the way it did.
//   node old-studio-share.cjs seal project.json out.bikecraft-share   -> prints the key
//   node old-studio-share.cjs open in.bikecraft-share KEY             -> prints the JSON
const fs = require('node:fs');
const shareHeader = new TextEncoder().encode('BikeCraft share v1\n');
const shareMaxBytes = 512_000;
function shareKeyText(bytes) {
  return btoa(String.fromCharCode(...bytes)).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
}
function shareKeyBytes(text) {
  const value = text.trim();
  if (!/^[A-Za-z0-9_-]{43}$/.test(value)) throw new Error('invalid key');
  const decoded = Uint8Array.from(atob(value.replaceAll('-', '+').replaceAll('_', '/') + '='), c => c.charCodeAt(0));
  if (decoded.length !== 32 || shareKeyText(decoded) !== value) throw new Error('invalid key');
  return decoded;
}
async function seal(source) {
  const plaintext = new TextEncoder().encode(JSON.stringify(source));
  if (plaintext.length > shareMaxBytes) throw new Error('too large');
  const keyBytes = crypto.getRandomValues(new Uint8Array(32));
  const nonce = crypto.getRandomValues(new Uint8Array(12));
  const key = await crypto.subtle.importKey('raw', keyBytes, 'AES-GCM', false, ['encrypt']);
  const ciphertext = new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-GCM', iv: nonce, additionalData: shareHeader, tagLength: 128 }, key, plaintext));
  const result = new Uint8Array(shareHeader.length + nonce.length + ciphertext.length);
  result.set(shareHeader); result.set(nonce, shareHeader.length); result.set(ciphertext, shareHeader.length + nonce.length);
  return { file: result, key: shareKeyText(keyBytes) };
}
async function open(bytes, keyText) {
  if (bytes.length < shareHeader.length + 12 + 16 || bytes.length > shareHeader.length + 12 + 16 + shareMaxBytes) throw new Error('invalid file size');
  if (!shareHeader.every((value, index) => bytes[index] === value)) throw new Error('invalid header');
  const keyBytes = shareKeyBytes(keyText);
  const key = await crypto.subtle.importKey('raw', keyBytes, 'AES-GCM', false, ['decrypt']);
  const plaintext = await crypto.subtle.decrypt({ name: 'AES-GCM', iv: bytes.slice(shareHeader.length, shareHeader.length + 12), additionalData: shareHeader, tagLength: 128 }, key, bytes.slice(shareHeader.length + 12));
  const imported = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(plaintext));
  if (!imported || typeof imported !== 'object' || Array.isArray(imported)) throw new Error('invalid project');
  return imported;
}
module.exports = { seal, open };
if (require.main === module) {
  (async () => {
    const [mode, a, b] = process.argv.slice(2);
    if (mode === 'seal') {
      const { file, key } = await seal(JSON.parse(fs.readFileSync(a, 'utf8')));
      fs.writeFileSync(b, file);
      process.stdout.write(key + '\n');
    } else if (mode === 'open') {
      process.stdout.write(JSON.stringify(await open(new Uint8Array(fs.readFileSync(a)), b)) + '\n');
    } else throw new Error('usage: seal|open');
  })().catch(e => { console.error(e.message); process.exitCode = 1; });
}
