use anchor_lang::prelude::*;

pub mod error;
pub mod instructions;
pub mod state;

use instructions::*;
use state::{TransactionAccount, TransactionType};

declare_id!("8SW6tNGegiYBh8i5pGopqJKhquJsas5JqHUJ7JgfR5Gr");

#[program]
pub mod multisig_wallet {
    use super::*;

    // ========================================
    // MULTISIG INITIALIZATION
    // ========================================

    /// Create a new multisig wallet
    pub fn create_multisig(
        ctx: Context<CreateMultisig>,
        owners: Vec<Pubkey>,
        threshold: u8,
        admin_threshold: Option<u8>,
        nonce: u64,
    ) -> Result<()> {
        instructions::create_multisig(ctx, owners, threshold, admin_threshold, nonce)
    }

    // ========================================
    // TRANSACTION LIFECYCLE
    // ========================================

    /// Propose a new transaction
    pub fn propose_transaction(
        ctx: Context<ProposeTransaction>,
        program_id: Pubkey,
        accounts: Vec<TransactionAccount>,
        data: Vec<u8>,
        transaction_type: TransactionType,
        expires_in_hours: Option<u8>,
    ) -> Result<()> {
        instructions::propose_transaction(
            ctx,
            program_id,
            accounts,
            data,
            transaction_type,
            expires_in_hours,
        )
    }

    /// Approve a pending transaction
    pub fn approve_transaction(
        ctx: Context<ApproveTransaction>,
        transaction_id: u64,
    ) -> Result<()> {
        instructions::approve_transaction(ctx, transaction_id)
    }

    /// Execute an approved transaction
    pub fn execute_transaction(
        ctx: Context<ExecuteTransaction>,
        transaction_id: u64,
    ) -> Result<()> {
        instructions::execute_transaction(ctx, transaction_id)
    }

    // ========================================
    // OWNER MANAGEMENT (Admin Actions)
    // ========================================

    /// Add a new owner to the multisig
    pub fn add_owner(ctx: Context<AddOwner>, transaction_id: u64, new_owner: Pubkey) -> Result<()> {
        instructions::add_owner(ctx, transaction_id, new_owner)
    }

    /// Remove an existing owner from the multisig
    pub fn remove_owner(
        ctx: Context<RemoveOwner>,
        transaction_id: u64,
        owner_to_remove: Pubkey,
    ) -> Result<()> {
        instructions::remove_owner(ctx, transaction_id, owner_to_remove)
    }

    // ========================================
    // THRESHOLD MANAGEMENT (Admin Actions)
    // ========================================

    /// Change the signature threshold
    pub fn change_threshold(
        ctx: Context<ChangeThreshold>,
        transaction_id: u64,
        new_threshold: u8,
    ) -> Result<()> {
        instructions::change_threshold(ctx, transaction_id, new_threshold)
    }

    // ========================================
    // EMERGENCY CONTROLS (Admin Actions)
    // ========================================

    /// Pause the multisig (emergency stop)
    pub fn pause(ctx: Context<Pause>, transaction_id: u64) -> Result<()> {
        instructions::pause(ctx, transaction_id)
    }

    /// Unpause the multisig (resume operations)
    pub fn un_pause(ctx: Context<UnPause>, transaction_id: u64) -> Result<()> {
        instructions::un_pause(ctx, transaction_id)
    }
}
