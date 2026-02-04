use anchor_lang::prelude::*;

#[error_code]
pub enum MultisigError {
    // --- Creation & Configuration Errors ---
    #[msg("Invalid threshold: must be > 0 and <= number of owners.")]
    InvalidThreshold,
    #[msg("The multisig must have at least one owner.")]
    InvalidNoOfOwners,
    #[msg("Owners limit reached: maximum is 10.")]
    TooManyOwners,
    #[msg("Duplicate owner detected: all owners must be unique.")]
    DuplicateOwners,
    #[msg("Invalid owner address: cannot use the default public key.")]
    InvalidOwner,
    #[msg("Admin threshold must be greater than or equal to the standard threshold.")]
    InvalidAdminThreshold,

    // --- State & Access Errors ---
    #[msg("The multisig is currently paused.")]
    MultisigPaused,
    #[msg("The multisig is not currently paused.")]
    NotPaused,
    #[msg("Unauthorized: The signer is not an owner of this multisig.")]
    NotAnOwner,
    #[msg("Unauthorized: Transaction account does not belong to this multisig.")]
    Unauthorized,

    // --- Transaction Lifecycle Errors ---
    #[msg("This transaction has already been executed.")]
    AlreadyExecuted,
    #[msg("This transaction has expired and can no longer be executed.")]
    TransactionExpired,
    #[msg("The required signature threshold has not been met.")]
    NotEnoughSignatures,
    #[msg("Invalid transaction type for this instruction.")]
    InvalidTransactionType,
    #[msg("The transaction data is empty or malformed.")]
    InvalidTransactionData,
    #[msg("Data mismatch: The provided value does not match the proposed value.")]
    DataMismatch,
    #[msg("The specified owner was not found in the multisig set.")]
    OwnerNotFound,
    #[msg("Inavlid Trancation")]
    InvalidTransaction,
    #[msg("This transaction has already been approved by this owner.")]
    AlreadyApproved,
}
