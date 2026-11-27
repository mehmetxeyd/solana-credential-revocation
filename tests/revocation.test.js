// Run with: node --test tests/*.test.js
const test = require("node:test");
const assert = require("node:assert");
const crypto = require("node:crypto");
const { RECORD_DISCRIMINATOR, RECORD_LEN, readRevocation } = require("../revocation.js");

// Minimal stand-in for @solana/web3.js PublicKey.
const key = (byte) => {
  const bytes = new Uint8Array(32).fill(byte);
  return { toBytes: () => bytes, equals: (o) => Buffer.from(o.toBytes()).equals(Buffer.from(bytes)) };
};
const programId = key(1);
const systemProgram = key(0);
const issuer = key(2);
const credentialHash = new Uint8Array(32).fill(3);
const ctx = { programId, issuer, credentialHash };
const REVOKED_AT = 1_764_000_000;

function recordData({ disc = RECORD_DISCRIMINATOR, iss = issuer, hash = credentialHash } = {}) {
  const buf = Buffer.alloc(RECORD_LEN);
  buf.set(disc, 0);
  buf.set(iss.toBytes(), 8);
  buf.set(hash, 40);
  buf.writeBigInt64LE(BigInt(REVOKED_AT), 72);
  return buf;
}

test("discriminator matches Anchor's account:RevocationRecord", () => {
  const expected = crypto.createHash("sha256").update("account:RevocationRecord").digest().subarray(0, 8);
  assert.deepStrictEqual(Buffer.from(RECORD_DISCRIMINATOR), expected);
});

test("a genuine record is a revocation", () => {
  const r = readRevocation({ owner: programId, data: recordData() }, ctx);
  assert.strictEqual(r.revokedAt.getTime(), REVOKED_AT * 1000);
});

test("no account means not revoked", () => {
  assert.strictEqual(readRevocation(null, ctx), null);
});

test("a System-owned account from someone sending SOL is not a revocation", () => {
  assert.strictEqual(readRevocation({ owner: systemProgram, data: Buffer.alloc(0) }, ctx), null);
});

test("correct layout but wrong owner is not a revocation", () => {
  assert.strictEqual(readRevocation({ owner: key(9), data: recordData() }, ctx), null);
});

test("short data, wrong discriminator, issuer or hash are rejected", () => {
  assert.strictEqual(readRevocation({ owner: programId, data: recordData().subarray(0, 40) }, ctx), null);
  assert.strictEqual(readRevocation({ owner: programId, data: recordData({ disc: new Uint8Array(8) }) }, ctx), null);
  assert.strictEqual(readRevocation({ owner: programId, data: recordData({ iss: key(7) }) }, ctx), null);
  assert.strictEqual(readRevocation({ owner: programId, data: recordData({ hash: new Uint8Array(32) }) }, ctx), null);
});
