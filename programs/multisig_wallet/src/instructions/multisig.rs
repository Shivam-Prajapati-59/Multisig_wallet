use anchor_lang::prelude::*;

use crate::{error::MultisigError, state::Multisig};

pub fn create_multisig(
    ctx: Context<CreateMultisig>,
    owners: Vec<Pubkey>,
    threshold: u8,
    admin_threshold: Option<u8>,
    nonce: u64,
) -> Result<()> {
    let multisig = &mut ctx.accounts.multisig;

    // --- Security Checks ---
    require!(!owners.is_empty(), MultisigError::InvalidNoOfOwners);
    require!(owners.len() <= 10, MultisigError::TooManyOwners);
    require!(
        threshold > 0 && threshold <= owners.len() as u8,
        MultisigError::InvalidThreshold
    );

    //  (Default Keys & Duplicates)
    for i in 0..owners.len() {
        require!(owners[i] != Pubkey::default(), MultisigError::InvalidOwner);
        for j in i + 1..owners.len() {
            require!(owners[i] != owners[j], MultisigError::DuplicateOwners);
        }
    }

    // --- State Write ---
    multisig.creator = ctx.accounts.creator.key(); // ← ADD THIS LINE
    multisig.owners = owners;
    multisig.threshold = threshold;
    multisig.admin_threshold = admin_threshold.unwrap_or(threshold);
    multisig.bump = ctx.bumps.multisig;
    multisig.nonce = nonce;
    multisig.transaction_count = 0;
    multisig.paused = false;
    multisig.created_at = Clock::get()?.unix_timestamp;

    // Explicitly nullify emergency fields
    multisig.paused_at = 0;
    multisig.paused_by = Pubkey::default();

    Ok(())
}

#[derive(Accounts)]
#[instruction(owners: Vec<Pubkey>, threshold: u8, nonce: u64)]
pub struct CreateMultisig<'info> {
    #[account(
        init,
        payer = creator,
        space = 8 + Multisig::INIT_SPACE,
        seeds = [
            b"multisig", 
            creator.key().as_ref(),
            nonce.to_le_bytes().as_ref()
        ],
        bump
    )]
    pub multisig: Account<'info, Multisig>,

    #[account(mut)]
    pub creator: Signer<'info>,

    pub system_program: Program<'info, System>,
}
