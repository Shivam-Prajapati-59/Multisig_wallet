use crate::{
    error::MultisigError,
    state::{Multisig, Transaction, TransactionAccount, TransactionType},
};
use anchor_lang::prelude::*;

#[event]
pub struct TransactionProposed {
    pub multisig: Pubkey,
    pub transaction_id: u64,
    pub proposer: Pubkey,
    pub program_id: Pubkey,
    pub transaction_type: TransactionType,
    pub expires_at: i64,
    pub timestamp: i64,
    pub auto_approved: bool,
}

#[event]
pub struct TransactionApproved {
    pub multisig: Pubkey,
    pub transaction_id: u64,
    pub approver: Pubkey,
    pub timestamp: i64,
    pub total_approvals: u8,
    pub threshold_met: bool,
}

#[event]
pub struct TransactionExecuted {
    pub multisig: Pubkey,
    pub transaction_id: u64,
    pub executor: Pubkey,
    pub program_id: Pubkey,
    pub transaction_type: TransactionType,
    pub timestamp: i64,
}

pub fn propose_transaction(
    ctx: Context<ProposeTransaction>,
    program_id: Pubkey,
    accounts: Vec<TransactionAccount>,
    data: Vec<u8>,
    transaction_type: TransactionType,
    expires_in_hours: Option<u8>,
) -> Result<()> {
    let multisig = &mut ctx.accounts.multisig;
    let transaction = &mut ctx.accounts.transaction;
    let proposer = &ctx.accounts.proposer;

    let clock = Clock::get()?;

    // 1. PAUSE GUARD
    require!(!multisig.paused, MultisigError::MultisigPaused);

    // 2. ACCESS GUARD: Only owners can propose
    require!(
        multisig.owners.contains(proposer.key),
        MultisigError::NotAnOwner
    );

    // 3. PROGRAM ID VALIDATION
    require!(
        program_id != Pubkey::default(),
        MultisigError::InvalidTransactionData
    );

    // 4. ACCOUNTS VALIDATION
    require!(
        accounts.len() <= crate::state::MAX_ACCOUNTS,
        MultisigError::InvalidTransactionData
    );

    // 5. DATA SIZE VALIDATION
    require!(
        data.len() <= crate::state::MAX_DATA_SIZE,
        MultisigError::InvalidTransactionData
    );

    // 6. EXPIRATION VALIDATION & CALCULATION
    let hours = expires_in_hours.unwrap_or(24);
    require!(
        hours > 0 && hours <= 168, // 1 hour to 7 days
        MultisigError::InvalidTransactionData
    );
    let expires_at = clock
        .unix_timestamp
        .checked_add(hours as i64 * 3600)
        .ok_or(MultisigError::InvalidTransactionData)?;

    // 7. GET TRANSACTION ID & INCREMENT
    let transaction_id = multisig.transaction_count;
    multisig.transaction_count = multisig
        .transaction_count
        .checked_add(1)
        .ok_or(MultisigError::InvalidTransactionData)?;

    // 8. INITIALIZE SIGNERS (with auto-approval)
    let mut signers = vec![false; multisig.owners.len()];
    let mut auto_approved = false;

    if let Some(proposer_index) = multisig
        .owners
        .iter()
        .position(|owner| owner == proposer.key)
    {
        signers[proposer_index] = true;
        auto_approved = true;
    }

    // 9. INITIALIZE TRANSACTION
    transaction.multisig = multisig.key();
    transaction.program_id = program_id;
    transaction.accounts = accounts;
    transaction.data = data;
    transaction.signers = signers;
    transaction.transaction_type = transaction_type.clone();
    transaction.created_at = clock.unix_timestamp;
    transaction.expires_at = expires_at;
    transaction.did_execute = false;
    transaction.bump = ctx.bumps.transaction;

    // 10. EMIT EVENT
    emit!(TransactionProposed {
        multisig: multisig.key(),
        transaction_id,
        proposer: proposer.key(),
        program_id,
        transaction_type,
        expires_at,
        timestamp: clock.unix_timestamp,
        auto_approved,
    });

    Ok(())
}

pub fn approve_transaction(ctx: Context<ApproveTransaction>, transaction_id: u64) -> Result<()> {
    let multisig = &ctx.accounts.multisig;
    let transaction = &mut ctx.accounts.transaction;
    let approver = &ctx.accounts.approver;

    let clock = Clock::get()?;

    // 1. PAUSE GUARD
    require!(!multisig.paused, MultisigError::MultisigPaused);

    // 2. ACCESS GUARD: Only owners can approve
    require!(
        multisig.owners.contains(approver.key),
        MultisigError::NotAnOwner
    );

    // 3. TRANSACTION OWNERSHIP: Verify transaction belongs to this multisig
    require!(
        transaction.multisig == multisig.key(),
        MultisigError::Unauthorized
    );

    // 4. EXECUTION CHECK: Cannot approve already executed transactions
    require!(!transaction.did_execute, MultisigError::AlreadyExecuted);

    // 5. EXPIRATION CHECK: Cannot approve expired transactions
    require!(
        clock.unix_timestamp <= transaction.expires_at,
        MultisigError::TransactionExpired
    );

    // 6. FIND APPROVER INDEX
    let approver_index = multisig
        .owners
        .iter()
        .position(|owner| owner == approver.key)
        .ok_or(MultisigError::OwnerNotFound)?;

    // 7. ARRAY SIZE VALIDATION (defensive check)
    require!(
        approver_index < transaction.signers.len(),
        MultisigError::InvalidTransactionData
    );

    // 8. DUPLICATE APPROVAL CHECK
    require!(
        !transaction.signers[approver_index],
        MultisigError::AlreadyExecuted
    );

    // 9. RECORD APPROVAL
    transaction.signers[approver_index] = true;

    // 10. COUNT APPROVALS
    let approval_count = transaction.count_set_signatures();
    let threshold_met = transaction.is_ready(multisig.threshold);

    // 11. EMIT EVENT
    emit!(TransactionApproved {
        multisig: multisig.key(),
        transaction_id,
        approver: approver.key(),
        timestamp: clock.unix_timestamp,
        total_approvals: approval_count,
        threshold_met,
    });

    Ok(())
}

pub fn execute_transaction(ctx: Context<ExecuteTransaction>, transaction_id: u64) -> Result<()> {
    let multisig = &mut ctx.accounts.multisig;
    let transaction = &mut ctx.accounts.transaction;
    let executor = &ctx.accounts.executor;

    let clock = Clock::get()?;

    // 1. PAUSE GUARD
    require!(!multisig.paused, MultisigError::MultisigPaused);

    // 2. ACCESS GUARD: Only owners can execute
    require!(
        multisig.owners.contains(executor.key),
        MultisigError::NotAnOwner
    );

    // 3. TRANSACTION OWNERSHIP
    require!(
        transaction.multisig == multisig.key(),
        MultisigError::Unauthorized
    );

    // 4. EXECUTION CHECK: Cannot execute already executed transactions
    require!(!transaction.did_execute, MultisigError::AlreadyExecuted);

    // 5. EXPIRATION CHECK
    require!(
        clock.unix_timestamp <= transaction.expires_at,
        MultisigError::TransactionExpired
    );

    // 6. DETERMINE REQUIRED THRESHOLD
    let required_threshold = match transaction.transaction_type {
        TransactionType::ChangeThreshold
        | TransactionType::AddOwner
        | TransactionType::RemoveOwner
        | TransactionType::Pause
        | TransactionType::Unpause => multisig.admin_threshold,
        _ => multisig.threshold,
    };

    // 7. THRESHOLD CHECK: Ensure enough approvals
    require!(
        transaction.is_ready(required_threshold),
        MultisigError::NotEnoughSignatures
    );

    // 8. MARK AS EXECUTED (prevent replay)
    transaction.did_execute = true;

    // 9. EMIT EVENT
    emit!(TransactionExecuted {
        multisig: multisig.key(),
        transaction_id,
        executor: executor.key(),
        program_id: transaction.program_id,
        transaction_type: transaction.transaction_type.clone(),
        timestamp: clock.unix_timestamp,
    });

    Ok(())
}

#[derive(Accounts)]
#[instruction(
    program_id: Pubkey,
    accounts: Vec<TransactionAccount>,
    data: Vec<u8>,
    transaction_type: TransactionType,
    expires_in_hours: Option<u8>
)]
pub struct ProposeTransaction<'info> {
    #[account(
        mut,
        seeds = [
            b"multisig",
            creator.key().as_ref(),
            multisig.nonce.to_le_bytes().as_ref()
        ],
        bump = multisig.bump,
        has_one = creator @ MultisigError::Unauthorized
    )]
    pub multisig: Account<'info, Multisig>,

    #[account(
        init,
        payer = proposer,
        space = 8 + Transaction::INIT_SPACE,
        seeds = [
            b"transaction",
            multisig.key().as_ref(),
            &multisig.transaction_count.to_le_bytes()
        ],
        bump
    )]
    pub transaction: Account<'info, Transaction>,

    /// CHECK: Validated via multisig.has_one and PDA seeds
    pub creator: UncheckedAccount<'info>,

    #[account(mut)]
    pub proposer: Signer<'info>,

    pub system_program: Program<'info, System>,
}
#[derive(Accounts)]
#[instruction(transaction_id: u64)]
pub struct ApproveTransaction<'info> {
    #[account(
        seeds = [
            b"multisig",
            creator.key().as_ref(),
            multisig.nonce.to_le_bytes().as_ref()
        ],
        bump = multisig.bump,
        has_one = creator @ MultisigError::Unauthorized
    )]
    pub multisig: Account<'info, Multisig>,

    #[account(
        mut,
        seeds = [
            b"transaction",
            multisig.key().as_ref(),
            &transaction_id.to_le_bytes()
        ],
        bump = transaction.bump,
        constraint = transaction.multisig == multisig.key() @ MultisigError::Unauthorized
    )]
    pub transaction: Account<'info, Transaction>,

    /// CHECK: Validated via multisig.has_one and PDA seeds
    pub creator: UncheckedAccount<'info>,

    pub approver: Signer<'info>,
}

#[derive(Accounts)]
#[instruction(transaction_id: u64)]

pub struct ExecuteTransaction<'info> {
    #[account(
        mut,  // ← Need mut for potential state changes
        seeds = [
            b"multisig",
            creator.key().as_ref(),
            multisig.nonce.to_le_bytes().as_ref(),
        ],
        bump = multisig.bump,
        has_one = creator @ MultisigError::Unauthorized
    )]
    pub multisig: Account<'info, Multisig>,

    #[account(
        mut,
        seeds = [
            b"transaction",
            multisig.key().as_ref(),
            &transaction_id.to_le_bytes()
        ],
        bump = transaction.bump,
        constraint = transaction.multisig == multisig.key() @ MultisigError::Unauthorized
    )]
    pub transaction: Account<'info, Transaction>,

    /// CHECK: Validated via multisig.has_one and PDA seeds
    pub creator: UncheckedAccount<'info>,

    pub executor: Signer<'info>,
}
