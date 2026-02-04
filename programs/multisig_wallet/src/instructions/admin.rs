use anchor_lang::prelude::*;
use crate::state::{Multisig, Transaction, TransactionType};
use crate::error::MultisigError;

#[event]
pub struct ThresholdChanged {
    pub multisig: Pubkey,
    pub old_threshold: u8,
    pub new_threshold: u8,
    pub executed_by: Pubkey,
    pub timestamp: i64,
}

#[event]
pub struct MultisigUnpaused {
    pub multisig: Pubkey,
    pub executed_by: Pubkey,
    pub timestamp: i64,
    pub was_paused_by: Pubkey,
    pub was_paused_at: i64,
}

#[event]
pub struct MultisigPaused {
    pub multisig: Pubkey,
    pub paused_by: Pubkey,
    pub executed_by: Pubkey,
    pub timestamp: i64,
}

pub fn change_threshold(
    ctx: Context<ChangeThreshold>, 
    _transaction_id: u64,
    new_threshold: u8
) -> Result<()> {
    let multisig = &mut ctx.accounts.multisig;
    let transaction = &mut ctx.accounts.transaction;
    let signer = &ctx.accounts.signer;

    // 1. PAUSE GUARD: Prevent execution if the wallet is frozen
    require!(!multisig.paused, MultisigError::MultisigPaused);

    // 2. ACCESS GUARD: Only a current owner can trigger the execution
    require!(
        multisig.owners.contains(signer.key),
        MultisigError::NotAnOwner
    );

    // 3. TYPE GUARD: Prevent "Type Confusion" attacks
    require!(
        transaction.transaction_type == TransactionType::ChangeThreshold,
        MultisigError::InvalidTransactionType
    );

    // 4. DATA INTEGRITY: Ensure 'new_threshold' is exactly what owners voted for
    require!(!transaction.data.is_empty(), MultisigError::InvalidTransactionData);
    let proposed_threshold = transaction.data[0]; 
    require!(
        new_threshold == proposed_threshold, 
        MultisigError::DataMismatch
    );

    // 5. BOUNDS CHECK: Ensure the new setting is mathematically valid
    require!(
        new_threshold > 0 && new_threshold <= multisig.owners.len() as u8,
        MultisigError::InvalidThreshold
    );

    // 6. GOVERNANCE GUARD: Has the admin_threshold (High consensus) been met?
    require!(
        transaction.is_ready(multisig.admin_threshold),
        MultisigError::NotEnoughSignatures
    );

    // 7. REPLAY & EXPIRY PROTECTION
    require!(!transaction.did_execute, MultisigError::AlreadyExecuted);
    let clock = Clock::get()?;
    require!(
        clock.unix_timestamp <= transaction.expires_at,
        MultisigError::TransactionExpired
    );

    // 8. STATE UPDATE: Capture old value before overwriting for the event
    let old_threshold = multisig.threshold;
    multisig.threshold = new_threshold;
    transaction.did_execute = true;

    // 9. EMIT AUDIT EVENT
    emit!(ThresholdChanged {
        multisig: multisig.key(),
        old_threshold,
        new_threshold,
        executed_by: signer.key(),
        timestamp: clock.unix_timestamp,
    });

    Ok(())
}

pub fn un_pause(
    ctx: Context<UnPause>, 
    _transaction_id: u64
) -> Result<()> {
    let multisig = &mut ctx.accounts.multisig;
    let transaction = &mut ctx.accounts.transaction;
    let signer = &ctx.accounts.signer;

    // 1. STATE GUARD: Ensure multisig is actually paused
    require!(multisig.paused, MultisigError::NotPaused);

    // 2. ACCESS GUARD: Only a current owner can trigger the execution
    require!(
        multisig.owners.contains(signer.key),
        MultisigError::NotAnOwner
    );

    // 3. TYPE GUARD: Prevent "Type Confusion" attacks
    require!(
        transaction.transaction_type == TransactionType::Unpause,
        MultisigError::InvalidTransactionType
    );


    // 5. GOVERNANCE GUARD: Requires admin threshold
    require!(
        transaction.is_ready(multisig.admin_threshold),
        MultisigError::NotEnoughSignatures
    );

    // 6. REPLAY & EXPIRY PROTECTION
    require!(!transaction.did_execute, MultisigError::AlreadyExecuted);
    let clock = Clock::get()?;
    require!(
        clock.unix_timestamp <= transaction.expires_at,
        MultisigError::TransactionExpired
    );

    // 7. STATE UPDATE: Capture old values for event
    let was_paused_by = multisig.paused_by;
    let was_paused_at = multisig.paused_at;

    multisig.paused = false;
    multisig.paused_by = Pubkey::default();
    multisig.paused_at = 0;  // Clear the timestamp
    transaction.did_execute = true; 

    // 8. EMIT AUDIT EVENT
    emit!(MultisigUnpaused {
        multisig: multisig.key(),
        executed_by: signer.key(),
        timestamp: clock.unix_timestamp,
        was_paused_by,
        was_paused_at,
    });

    Ok(())
}

pub fn pause(
    ctx: Context<Pause>, 
    _transaction_id: u64
) -> Result<()> {
    let multisig = &mut ctx.accounts.multisig;
    let transaction = &mut ctx.accounts.transaction;
    let signer = &ctx.accounts.signer;

    // 1. STATE GUARD: Ensure multisig is not already paused
    require!(!multisig.paused, MultisigError::MultisigPaused);
    // Or use a new error: AlreadyPaused

    // 2. ACCESS GUARD: Only a current owner can trigger the execution
    require!(
        multisig.owners.contains(signer.key),
        MultisigError::NotAnOwner
    );

    // 3. TYPE GUARD: Prevent "Type Confusion" attacks
    require!(
        transaction.transaction_type == TransactionType::Pause,
        MultisigError::InvalidTransactionType
    );

    // 4. GOVERNANCE GUARD: Requires admin threshold
    require!(
        transaction.is_ready(multisig.admin_threshold),
        MultisigError::NotEnoughSignatures
    );

    // 5. REPLAY & EXPIRY PROTECTION
    require!(!transaction.did_execute, MultisigError::AlreadyExecuted);
    let clock = Clock::get()?;  // ← Only call once
    require!(
        clock.unix_timestamp <= transaction.expires_at,
        MultisigError::TransactionExpired
    );

    // 6. STATE UPDATE
    multisig.paused = true;
    multisig.paused_by = signer.key(); 
    multisig.paused_at = clock.unix_timestamp;
    transaction.did_execute = true;

    // 7. EMIT AUDIT EVENT
    emit!(MultisigPaused {
        multisig: multisig.key(),
        paused_by: signer.key(),
        executed_by: signer.key(),
        timestamp: clock.unix_timestamp,
    });

    Ok(())
}

#[derive(Accounts)]
#[instruction(transaction_id: u64, new_threshold: u8)]
pub struct ChangeThreshold<'info> {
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

    #[account(mut)]
    pub signer: Signer<'info>,
}

#[derive(Accounts)]
#[instruction(transaction_id: u64)] 
pub struct UnPause<'info> {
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

    #[account(mut)]
    pub signer: Signer<'info>,
}

#[derive(Accounts)]
#[instruction(transaction_id: u64)] 
pub struct Pause<'info> {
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

    #[account(mut)]
    pub signer: Signer<'info>,
}