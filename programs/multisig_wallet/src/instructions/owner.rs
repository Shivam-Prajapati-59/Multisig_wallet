use crate::{
    error::MultisigError, state::{MAX_OWNERS, Multisig, Transaction, TransactionType}
};
use anchor_lang::prelude::*;

#[event]
pub struct OwnerAdded {
    pub multisig: Pubkey,
    pub new_owner: Pubkey,
    pub executed_by: Pubkey,
    pub timestamp: i64,
    pub total_owners: u8,
}

#[event]
pub struct OwnerRemoved {
    pub multisig: Pubkey,
    pub removed_owner: Pubkey,
    pub executed_by: Pubkey,
    pub timestamp: i64,
    pub total_owners: u8,
}

pub fn add_owner(
    ctx: Context<AddOwner>, 
    _transaction_id: u64,
    new_owner: Pubkey
) -> Result<()> {
    let multisig = &mut ctx.accounts.multisig;
    let transaction = &mut ctx.accounts.transaction;
    let signer = &ctx.accounts.signer;

    // 1. PAUSE GUARD
    require!(!multisig.paused, MultisigError::MultisigPaused);

    // 2. ACCESS GUARD
    require!(
        multisig.owners.contains(signer.key),
        MultisigError::NotAnOwner
    );

    // 3. TYPE GUARD
    require!(
        transaction.transaction_type == TransactionType::AddOwner,
        MultisigError::InvalidTransactionType
    );

    // 4. DATA INTEGRITY: Verify new_owner matches the proposed value
    require!(
        !transaction.data.is_empty(),
        MultisigError::InvalidTransactionData
    );
    require!(
        transaction.data.len() >= 32,
        MultisigError::InvalidTransactionData
    );
    let proposed_owner = Pubkey::try_from_slice(&transaction.data[0..32])
        .map_err(|_| MultisigError::InvalidTransactionData)?;
    require!(new_owner == proposed_owner, MultisigError::DataMismatch);

    // 5. OWNER VALIDATION
    require!(new_owner != Pubkey::default(), MultisigError::InvalidOwner);
    require!(
        !multisig.owners.contains(&new_owner),
        MultisigError::DuplicateOwners
    );

    // 6. CAPACITY CHECK
    require!(
        multisig.owners.len() < MAX_OWNERS,
        MultisigError::TooManyOwners
    );

    // 7. GOVERNANCE GUARD
    require!(
        transaction.is_ready(multisig.admin_threshold),
        MultisigError::NotEnoughSignatures
    );

    // 8. REPLAY & EXPIRY PROTECTION
    require!(!transaction.did_execute, MultisigError::AlreadyExecuted);
    let clock = Clock::get()?;
    require!(
        clock.unix_timestamp <= transaction.expires_at,
        MultisigError::TransactionExpired
    );

    // 9. EXECUTION
    multisig.owners.push(new_owner);
    transaction.did_execute = true;

    emit!(OwnerAdded {
        multisig: multisig.key(),
        new_owner,
        executed_by: signer.key(),
        timestamp: clock.unix_timestamp,
        total_owners: multisig.owners.len() as u8,
    });

    Ok(())
}

pub fn remove_owner(
    ctx: Context<RemoveOwner>, 
    _transaction_id: u64,
    owner_to_remove: Pubkey
) -> Result<()> {
    let multisig = &mut ctx.accounts.multisig;
    let transaction = &mut ctx.accounts.transaction;
    let signer = &ctx.accounts.signer;

    // 1. PAUSE GUARD
    require!(!multisig.paused, MultisigError::MultisigPaused);

    // 2. ACCESS GUARD

    require!(
        multisig.owners.contains(signer.key), 
        MultisigError::NotAnOwner
    );

    // 3. TARGET VALIDATION

    require!(
        multisig.owners.contains(&owner_to_remove),
        MultisigError::OwnerNotFound
    );

    // 4. TYPE GUARD
    require!(
        transaction.transaction_type == TransactionType::RemoveOwner,
        MultisigError::InvalidTransactionType
    );

    // 5. DATA INTEGRITY
    require!(!transaction.data.is_empty(), MultisigError::InvalidTransactionData);
    require!(transaction.data.len() >= 32, MultisigError::InvalidTransactionData);
    let proposed_owner = Pubkey::try_from_slice(&transaction.data[0..32])
        .map_err(|_| MultisigError::InvalidTransactionData)?;
    require!(owner_to_remove == proposed_owner, MultisigError::DataMismatch);

    // 6. MINIMUM OWNER CHECK
    require!(multisig.owners.len() > 1, MultisigError::InvalidNoOfOwners);

    // 7. THRESHOLD SAFETY CHECK

    let new_owner_count = multisig.owners.len() - 1;
    require!(
        multisig.threshold as usize <= new_owner_count,
        MultisigError::InvalidThreshold
    );
    require!(
        multisig.admin_threshold as usize <= new_owner_count,
        MultisigError::InvalidAdminThreshold
    );

    // 8. GOVERNANCE GUARD
    require!(
        transaction.is_ready(multisig.admin_threshold),
        MultisigError::NotEnoughSignatures
    );

    // 9. REPLAY & EXPIRY
    require!(!transaction.did_execute, MultisigError::AlreadyExecuted);
    let clock = Clock::get()?;
    require!(
        clock.unix_timestamp <= transaction.expires_at,
        MultisigError::TransactionExpired
    );

    // 10. EXECUTION
    let owner_index = multisig
        .owners
        .iter()
        .position(|&owner| owner == owner_to_remove)
        .ok_or(MultisigError::OwnerNotFound)?;

    multisig.owners.remove(owner_index);
    transaction.did_execute = true;

    emit!(OwnerRemoved {
        multisig: multisig.key(),
        removed_owner: owner_to_remove,
        executed_by: signer.key(),
        timestamp: clock.unix_timestamp,
        total_owners: multisig.owners.len() as u8,
    });

    Ok(())
}

#[derive(Accounts)]
#[instruction(transaction_id: u64, new_owner: Pubkey)]
pub struct AddOwner<'info> {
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
#[instruction(transaction_id: u64, owner_to_remove: Pubkey)]
pub struct RemoveOwner<'info> {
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
