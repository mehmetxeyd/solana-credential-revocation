// Decodes revocation records. Shared by index.html (as a browser global) and
// the Node tests in tests/ (as a CommonJS module). No dependencies.
(function (root) {
  "use strict";

  // First 8 bytes of SHA-256("account:RevocationRecord"), Anchor's account discriminator.
  const RECORD_DISCRIMINATOR = Uint8Array.from([161, 192, 67, 248, 255, 51, 10, 115]);
  const RECORD_LEN = 8 + 32 + 32 + 8;

  const sameBytes = (a, b) => a.length === b.length && a.every((x, i) => x === b[i]);

  // Returns { revokedAt: Date } if `info` is a genuine revocation record for this
  // issuer and credential hash, otherwise null.
  //
  // An account existing at the record address does not by itself mean revocation:
  // anyone can send lamports to that address and create an empty, System-owned
  // account there. Only an account owned by our program, with the right layout,
  // counts.
  function readRevocation(info, { programId, issuer, credentialHash }) {
    if (!info || !info.owner || !info.data) return null;
    if (!info.owner.equals(programId)) return null;
    const data = Uint8Array.from(info.data);
    if (data.length < RECORD_LEN) return null;
    if (!sameBytes(data.subarray(0, 8), RECORD_DISCRIMINATOR)) return null;
    if (!sameBytes(data.subarray(8, 40), issuer.toBytes())) return null;
    if (!sameBytes(data.subarray(40, 72), Uint8Array.from(credentialHash))) return null;
    const seconds = new DataView(data.buffer, data.byteOffset + 72, 8).getBigInt64(0, true);
    return { revokedAt: new Date(Number(seconds) * 1000) };
  }

  const api = { RECORD_DISCRIMINATOR, RECORD_LEN, readRevocation };
  if (typeof module === "object" && module.exports) module.exports = api;
  else root.Revocation = api;
})(typeof self !== "undefined" ? self : this);
