use anchor_lang::prelude::*;

#[account]
/// Per-trader, per-underlying position state.
pub struct TraderPosition {
    /// Trader whose position is tracked.
    pub trader: Pubkey,
    /// Underlying mint for this position.
    pub underlying_mint: Pubkey,
    /// Signed position amount using EVM CreditVault semantics.
    ///
    /// Positive means the trader has a claim on vault assets.
    /// Negative means the trader owes assets to the vault.
    pub amount: i64,
    /// PDA bump for this position account.
    pub bump: u8,
}

impl TraderPosition {
    pub const LEN: usize = 8 + 32 + 32 + 8 + 1;

    pub fn initialize(&mut self, trader: Pubkey, underlying_mint: Pubkey, bump: u8) {
        self.trader = trader;
        self.underlying_mint = underlying_mint;
        self.amount = 0;
        self.bump = bump;
    }
}
