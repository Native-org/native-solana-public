use anchor_lang::prelude::*;

#[account]
/// Per-trader epoch accounting state.
pub struct TraderEpochState {
    /// Trader whose epoch update cooldown is tracked.
    pub trader: Pubkey,
    /// Underlying mint whose epoch update cooldown is tracked.
    pub underlying_mint: Pubkey,
    /// Last epoch update timestamp, in Unix seconds.
    pub last_epoch_update_timestamp: i64,
    /// PDA bump for this epoch state account.
    pub bump: u8,
}

impl TraderEpochState {
    pub const LEN: usize = 8 + 32 + 32 + 8 + 1;

    pub fn initialize(&mut self, trader: Pubkey, underlying_mint: Pubkey, bump: u8) {
        self.trader = trader;
        self.underlying_mint = underlying_mint;
        self.last_epoch_update_timestamp = 0;
        self.bump = bump;
    }
}
