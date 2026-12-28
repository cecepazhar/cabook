// A licence server for tests only, speaking the CABook part of GCC License v2.
// Its signing key is public on purpose: a release build refuses the matching public key.
import { createHash, createPrivateKey, createPublicKey, sign } from 'node:crypto';
import { createServer } from 'node:http';

const seed = createHash('sha256').update('cabook test licence key, never for release').digest();
// PKCS#8 wrapper around a raw Ed25519 seed.
const privateKey = createPrivateKey({
  key: Buffer.concat([Buffer.from('302e020100300506032b657004220420', 'hex'), seed]),
  format: 'der',
  type: 'pkcs8'
});
export const testPublicKey = Buffer.from(
  createPublicKey(privateKey).export({ format: 'jwk' }).x,
  'base64url'
).toString('hex');

const products = {
  RMD: ['CABOOKRMD'],
  FIN: ['CABOOKFIN'],
  AGD: ['CABOOKAGD'],
  ANK: ['CABOOKANK'],
  BDL: ['CABOOKRMD', 'CABOOKFIN', 'CABOOKAGD', 'CABOOKANK']
};

/** A key such as `TEST-BDL-0001` activates the named products. */
export function start(port, now = () => Math.floor(Date.now() / 1000)) {
  const server = createServer((request, response) => {
    let text = '';
    request.on('data', (chunk) => (text += chunk));
    request.on('end', () => {
      const reply = (status, body) => {
        response.writeHead(status, { 'content-type': 'application/json' });
        response.end(JSON.stringify(body));
      };
      const body = JSON.parse(text || '{}');
      const key = String(body.license_key ?? '');
      const wanted = products[key.split('-')[1]];
      if (!wanted) return reply(404, { success: false, error: { message: 'license tidak ditemukan' } });
      // The refusals, in GCC's shape. `…-FULL` is bound elsewhere, `…-USED` has moved this year.
      const refuse = (status, code, extra = {}) =>
        reply(status, { success: false, error: { code, message: code, ...extra } });
      const date = { transfer_available_at: '2027-12-28T00:00:00Z' };
      if (key.endsWith('-FULL') && !body.transfer) return refuse(409, 'device_limit', date);
      if (key.endsWith('-USED')) return refuse(409, 'transfer_limit', date);
      if (key.endsWith('-GONE')) return reply(400, { success: false, error: { message: 'license berstatus: revoked' } });
      const payload = JSON.stringify({
        v: 2,
        lic_id: key,
        sku: wanted[0],
        products: wanted,
        hwid: body.device_id,
        iat: now(),
        exp: now() + 365 * 24 * 3600,
        lic_exp: 0
      });
      reply(200, {
        success: true,
        data: {
          signed_token: {
            payload,
            signature: sign(null, Buffer.from(payload), privateKey).toString('base64'),
            key_version: 1
          }
        }
      });
    });
  });
  return new Promise((resolve) => server.listen(port, '127.0.0.1', () => resolve(server)));
}

// `node tests-ui/mock-gcc.mjs` prints the public key to build a test app with.
if (process.argv[1]?.endsWith('mock-gcc.mjs')) console.log(testPublicKey);
