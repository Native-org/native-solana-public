use anchor_lang::prelude::*;

#[account]
/// Pending delayed redeem request for one owner and market.
pub struct RedeemRequest {
    /// Owner who burned NLP shares and can execute the request.
    pub owner: Pubkey,
    /// Account receiving the underlying payout when the request is claimed.
    pub recipient: Pubkey,
    /// Market whose custody will fund the payout.
    pub market: Pubkey,
    /// Underlying mint paid out by this request.
    pub underlying_mint: Pubkey,
    /// NLP mint whose shares were burned.
    pub nlp_mint: Pubkey,
    /// Shares burned when the request was created.
    pub shares: u64,
    /// Underlying amount locked at request-time exchange rate.
    pub underlying_amount: u64,
    /// Unix timestamp after which the request can be executed.
    pub unlock_timestamp: i64,
    /// PDA bump for this redeem request.
    pub bump: u8,
}

impl RedeemRequest {
    pub const LEN: usize = 8 + 32 + 32 + 32 + 32 + 32 + 8 + 8 + 8 + 1;
}
