//! Integration tests for the `revoke` instruction.
//!
//! These run the program natively inside `solana-program-test`, so a plain
//! `cargo test` works without the Solana CLI or an SBF toolchain.

// The system_instruction and system_program re-exports used here are
// deprecated upstream but are what Anchor 0.31 exposes.
#![allow(deprecated)]

use anchor_lang::{
    solana_program::{
        account_info::AccountInfo, entrypoint::ProgramResult, instruction::Instruction,
        pubkey::Pubkey, system_instruction, system_program,
    },
    AccountDeserialize, Discriminator, InstructionData, ToAccountMetas,
};
use credential_revocation::RevocationRecord;
use solana_program_test::{processor, BanksClient, ProgramTest};
use solana_sdk::{
    hash::Hash,
    signature::{Keypair, Signer},
    transaction::Transaction,
};

const RECORD_LEN: usize = 8 + 32 + 32 + 8;

// Anchor's generated `entry` ties the account slice and the account infos to
// one lifetime, which is stricter than what `processor!` accepts. The data is
// only borrowed for the duration of the call, so narrowing it is sound here.
fn process_instruction<'a, 'b, 'c, 'd>(
    program_id: &'a Pubkey,
    accounts: &'b [AccountInfo<'c>],
    data: &'d [u8],
) -> ProgramResult {
    let accounts: &'c [AccountInfo<'c>] = unsafe { std::mem::transmute(accounts) };
    credential_revocation::entry(program_id, accounts, data)
}

async fn start() -> (BanksClient, Keypair, Hash) {
    let mut pt = ProgramTest::new(
        "credential_revocation",
        credential_revocation::ID,
        processor!(process_instruction),
    );
    pt.prefer_bpf(false);
    pt.start().await
}

fn record_pda(issuer: &Pubkey, hash: &[u8; 32]) -> Pubkey {
    Pubkey::find_program_address(
        &[b"revoked", issuer.as_ref(), hash.as_ref()],
        &credential_revocation::ID,
    )
    .0
}

fn revoke_ix(record: Pubkey, issuer: Pubkey, credential_hash: [u8; 32]) -> Instruction {
    Instruction {
        program_id: credential_revocation::ID,
        accounts: credential_revocation::accounts::Revoke {
            record,
            issuer,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
        data: credential_revocation::instruction::Revoke { credential_hash }.data(),
    }
}

async fn send(
    banks: &mut BanksClient,
    ixs: &[Instruction],
    payer: &Keypair,
    signers: &[&Keypair],
) -> Result<(), solana_program_test::BanksClientError> {
    let blockhash = banks.get_latest_blockhash().await.unwrap();
    let tx = Transaction::new_signed_with_payer(ixs, Some(&payer.pubkey()), signers, blockhash);
    banks.process_transaction(tx).await
}

#[tokio::test]
async fn revoke_creates_record() {
    let (mut banks, issuer, _) = start().await;
    let hash = [7u8; 32];
    let pda = record_pda(&issuer.pubkey(), &hash);

    send(
        &mut banks,
        &[revoke_ix(pda, issuer.pubkey(), hash)],
        &issuer,
        &[&issuer],
    )
    .await
    .unwrap();

    let account = banks
        .get_account(pda)
        .await
        .unwrap()
        .expect("record exists");
    assert_eq!(account.owner, credential_revocation::ID);
    assert_eq!(account.data.len(), RECORD_LEN);
    assert_eq!(&account.data[..8], RevocationRecord::DISCRIMINATOR);

    let record = RevocationRecord::try_deserialize(&mut account.data.as_slice()).unwrap();
    assert_eq!(record.issuer, issuer.pubkey());
    assert_eq!(record.credential_hash, hash);
    assert!(record.revoked_at > 0);
}

#[tokio::test]
async fn revoking_twice_fails() {
    let (mut banks, issuer, _) = start().await;
    let hash = [1u8; 32];
    let pda = record_pda(&issuer.pubkey(), &hash);

    send(
        &mut banks,
        &[revoke_ix(pda, issuer.pubkey(), hash)],
        &issuer,
        &[&issuer],
    )
    .await
    .unwrap();

    // A different instruction set (extra no-op transfer) avoids the bank
    // rejecting the retry as a duplicate transaction signature.
    let noop = system_instruction::transfer(&issuer.pubkey(), &issuer.pubkey(), 0);
    let again = send(
        &mut banks,
        &[noop, revoke_ix(pda, issuer.pubkey(), hash)],
        &issuer,
        &[&issuer],
    )
    .await;
    assert!(
        again.is_err(),
        "second revoke of the same credential must fail"
    );
}

#[tokio::test]
async fn only_the_issuer_can_create_its_record() {
    let (mut banks, payer, _) = start().await;
    let issuer = Keypair::new();
    let attacker = &payer;
    let hash = [2u8; 32];
    let issuer_pda = record_pda(&issuer.pubkey(), &hash);

    // The attacker signs as "issuer" but targets the real issuer's record.
    let result = send(
        &mut banks,
        &[revoke_ix(issuer_pda, attacker.pubkey(), hash)],
        attacker,
        &[attacker],
    )
    .await;
    assert!(result.is_err(), "seeds must bind the record to the signer");
    assert!(banks.get_account(issuer_pda).await.unwrap().is_none());
}

#[tokio::test]
async fn prefunded_record_address_is_not_a_revocation_and_does_not_block_one() {
    let (mut banks, issuer, _) = start().await;
    let griefer = Keypair::new();
    let hash = [3u8; 32];
    let pda = record_pda(&issuer.pubkey(), &hash);

    // Fund the griefer, then have them send lamports to the record address.
    send(
        &mut banks,
        &[system_instruction::transfer(
            &issuer.pubkey(),
            &griefer.pubkey(),
            10_000_000,
        )],
        &issuer,
        &[&issuer],
    )
    .await
    .unwrap();
    send(
        &mut banks,
        &[system_instruction::transfer(
            &griefer.pubkey(),
            &pda,
            1_000_000,
        )],
        &griefer,
        &[&griefer],
    )
    .await
    .unwrap();

    // An account now exists at the address, but it is not a revocation record.
    // Verifiers must check owner, length and discriminator, not mere existence.
    let squatted = banks
        .get_account(pda)
        .await
        .unwrap()
        .expect("account exists");
    assert_eq!(squatted.owner, system_program::ID);
    assert!(squatted.data.is_empty());

    // The issuer can still revoke.
    send(
        &mut banks,
        &[revoke_ix(pda, issuer.pubkey(), hash)],
        &issuer,
        &[&issuer],
    )
    .await
    .unwrap();
    let account = banks.get_account(pda).await.unwrap().unwrap();
    assert_eq!(account.owner, credential_revocation::ID);
    assert_eq!(&account.data[..8], RevocationRecord::DISCRIMINATOR);
}
