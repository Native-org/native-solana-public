use anchor_lang::prelude::*;

#[account]
/// Per-liquidator permission and payout routing configuration.
pub struct LiquidatorState {
    /// Liquidator whose permissions are configured.
    pub liquidator: Pubkey,
    /// Account receiving liquidation proceeds.
    pub recipient: Pubkey,
    /// Whether this liquidator may liquidate traders.
    pub enabled: bool,
    /// PDA bump for this liquidator state.
    pub bump: u8,
}

impl LiquidatorState {
    pub const LEN: usize = 8 + 32 + 32 + 1 + 1;

    pub fn initialize(&mut self, liquidator: Pubkey, bump: u8) {
        self.liquidator = liquidator;
        self.recipient = Pubkey::default();
        self.enabled = false;
        self.bump = bump;
    }
}
