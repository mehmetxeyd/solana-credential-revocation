# Credential revocation on Solana

Checking whether a certificate or credential has been revoked usually means asking a server: a CRL download or an OCSP responder. That server has to stay online, stay trusted, and stay up to date. When it is down, verifiers either fail or quietly skip the check.

This prototype moves revocation status onto Solana. An issuer revokes a credential by writing a small record on-chain, and anyone can check it publicly, with no server to run and no wallet needed to verify.

**Live demo:** https://mehmetxeyd.github.io/solana-credential-revocation/ (Solana devnet, needs the Phantom wallet in devnet mode for issuing and revoking; verifying needs no wallet)

**Program (devnet):** `HNGzq89ne642qkLDCszQ56Y6PKGgBSRTpmPHG3JRYcdX`

## How it works

1. **Issue.** The issuer's Solana wallet signs a credential (a small JSON document) with its Ed25519 key. The wallet's public key is the trust anchor. Nothing is stored on-chain at this point.
2. **Revoke.** The issuer sends one transaction to the Anchor program. It creates a record at an address derived from `issuer + SHA-256(credential)`. Only the issuer's signature can create it.
3. **Verify.** Anyone checks the issuer's signature, then looks up the derived address. If the record exists, the credential is revoked. The record also stores the time of revocation.

Because the record's address is fully determined by the issuer and the credential hash, verifiers never need to trust or query a particular server. They only read public chain state.

## Why Solana

- Revocation status becomes a public, always-available registry that nobody has to host.
- Writes are cheap and fast, so revoking costs a fraction of a cent.
- Solana's native signature scheme is Ed25519, so the issuer's wallet key signs credentials directly, with no extra key infrastructure.

## What is in this repo

| Path | What it is |
|---|---|
| `index.html` | The whole web app (issue, verify, revoke). Plain HTML and JavaScript, using `@solana/web3.js` and `tweetnacl`. |
| `revocation.js` | Decodes and validates revocation records. Used by the page and by the tests. |
| `programs/credential_revocation/` | The Anchor program with one instruction, `revoke`, which creates the revocation record. |
| `tests/program/` | Integration tests for the program. A separate Cargo workspace (see below). |
| `tests/*.test.js` | Node tests for the record check in `revocation.js`. |
| `Anchor.toml`, `Cargo.toml` | Anchor workspace configuration. |

## Development

Run the tests. You need Rust and Node 22; the Solana and Anchor CLIs aren't required, because the program tests run it natively in `solana-program-test`:

```bash
cargo test --manifest-path tests/program/Cargo.toml
```

```bash
node --test tests/*.test.js
```

To build the deployable program and its IDL, install the Solana CLI (2.1.x) and Anchor CLI (0.31.1), then run:

```bash
anchor build
```

CI (`.github/workflows/ci.yml`) runs formatting, clippy and both test suites, then `anchor build`.

The program tests live in their own workspace with their own `Cargo.lock`. Their dependencies need a newer Rust than the 1.79 that Solana 2.1's SBF build tools ship, and keeping them out of the program's lockfile is what lets `anchor build` work. For the same reason the program declares `rust-version = "1.79"`. When you update its dependencies, resolve with `CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback cargo update` and check that `cargo +1.79.0 build --locked -p credential_revocation` still works.

### What counts as revoked

A verifier must not treat "an account exists at the record address" as revoked. Anyone can send SOL to that address and create an empty account owned by the System Program. A credential is revoked only when the account is owned by this program, has the `RevocationRecord` discriminator, and stores the same issuer and credential hash. `revocation.js` implements this check.

## Try it

1. Install the Phantom wallet, turn on Testnet Mode, select Solana Devnet, and get devnet SOL from https://faucet.solana.com.
2. Open the live demo and connect Phantom.
3. **Issue** a credential and approve the signature.
4. **Verify** it. It should show Valid.
5. **Revoke** it and approve the transaction.
6. **Verify** again. It should now show Revoked.

## Limitations and next steps

This is a one-day prototype, so it deliberately stays small.

- Verifiers currently trust the issuer address inside the credential. A next step is an on-chain issuer registry, so a verifier can check that the issuer is a known organisation, such as a university.
- No expiry dates, batch revocation, or privacy features yet.
- Devnet only. No audit.
- Integration with existing X.509 and CRL tooling is a natural extension, for example anchoring a private CA's revocations on-chain.
- Agent access: verification could be exposed as a tool so AI agents can check credentials themselves.

## Built with

Anchor (Rust) on Solana devnet, `@solana/web3.js`, `tweetnacl`, and the Phantom wallet.
