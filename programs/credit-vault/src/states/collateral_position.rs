use anchor_lang::prelude::*;

#[account]
/// Per-trader, per-mint collateral balance.
pub struct CollateralPosition {
    /// Trader whose collateral is tracked.
    pub trader: Pubkey,
    /// Collateral mint held in the market custody account.
    pub collateral_mint: Pubkey,
    /// Collateral amount deposited for the trader.
    pub amount: u64,
    /// PDA bump for this collateral account.
    pub bump: u8,
}

impl CollateralPosition {
    pub const LEN: usize = 8 + 32 + 32 + 8 + 1;

    pub fn initialize(&mut self, trader: Pubkey, collateral_mint: Pubkey, bump: u8) {
        self.trader = trader;
        self.collateral_mint = collateral_mint;
        self.amount = 0;
        self.bump = bump;
    }
}
