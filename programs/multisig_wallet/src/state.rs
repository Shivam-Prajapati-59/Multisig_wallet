use anchor_lang::prelude::*;

// Constants for space calculation
pub const MAX_OWNERS: usize = 10;
pub const MAX_ACCOUNTS: usize = 12;
pub const MAX_DATA_SIZE: usize = 512;

#[account]
#[derive(InitSpace)]
pub struct Multisig {
    pub creator: Pubkey,
    // --- 32-byte fields ---
    #[max_len(MAX_OWNERS)]
    pub owners: Vec<Pubkey>,
    pub paused_by: Pubkey,
    pub created_at: i64,
    pub paused_at: i64,
    pub transaction_count: u64,
    pub nonce: u64,
    pub threshold: u8,
    pub admin_threshold: u8,
    pub bump: u8,
    pub paused: bool,
}
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, InitSpace)]
pub struct TransactionAccount {
    pub pubkey: Pubkey,
    pub is_signer: bool,
    pub is_writable: bool,
}

#[account]
#[derive(InitSpace)]
pub struct Transaction {
    pub multisig: Pubkey,
    pub program_id: Pubkey,
    #[max_len(MAX_ACCOUNTS)]
    pub accounts: Vec<TransactionAccount>,
    #[max_len(MAX_DATA_SIZE)]
    pub data: Vec<u8>,
    #[max_len(MAX_OWNERS)]
    pub signers: Vec<bool>,
    pub transaction_type: TransactionType,
    pub created_at: i64,
    pub expires_at: i64,
    pub did_execute: bool,
    pub bump: u8,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, InitSpace)]
pub enum TransactionType {
    Transfer,
    TokenTransfer,
    AdminAction,
    ChangeThreshold,
    AddOwner,
    RemoveOwner,
    Pause,   // ← Add these
    Unpause, // ← for clarity
    Custom,
}

impl Transaction {
    pub fn count_set_signatures(&self) -> u8 {
        self.signers.iter().filter(|&&signed| signed).count() as u8
    }

    pub fn is_ready(&self, threshold: u8) -> bool {
        self.count_set_signatures() >= threshold && !self.did_execute
    }
}
