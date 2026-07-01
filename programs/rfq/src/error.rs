use anchor_lang::prelude::*;

#[error_code]
pub enum ErrorCode {
    #[msg("Unauthorized")]
    Unauthorized,
    #[msg("Protocol is paused")]
    Paused,
    #[msg("Quote expired")]
    QuoteExpired,
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
    #[msg("Buyer amount is below minimum output")]
    InsufficientOutput,
    #[msg("Amount is too large for signed position accounting")]
    AmountTooLarge,
    #[msg("Math overflow")]
    MathOverflow,
    #[msg("Invalid account")]
    InvalidAccount,
    #[msg("Invalid signature instruction")]
    InvalidSignatureInstruction,
    #[msg("Invalid quote signature")]
    InvalidSignature,
    #[msg("Zero address not allowed")]
    ZeroAddress,
}
