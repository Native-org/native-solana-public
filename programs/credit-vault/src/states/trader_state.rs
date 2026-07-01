use anchor_lang::prelude::*;

#[account]
/// Per-trader permission and settlement routing configuration.
pub struct TraderState {
    /// Trader whose permissions are configured.
    pub trader: Pubkey,
    /// Address authorized to settle or repay on the trader's behalf.
    pub settler: Pubkey,
    /// Address authorized to receive tokens from settlement outflows.
    pub recipient: Pubkey,
    /// Whether the trader may participate in permissioned flows.
    pub enabled: bool,
    /// Whether the trader is on the credit-check bypass whitelist.
    pub whitelist: bool,
    /// PDA bump for this trader state account.
    pub bump: u8,
}

impl TraderState {
    pub const LEN: usize = 8 + 32 + 32 + 32 + 1 + 1 + 1;

    pub fn initialize(&mut self, trader: Pubkey, bump: u8) {
        self.trader = trader;
        self.settler = Pubkey::default();
        self.recipient = Pubkey::default();
        self.enabled = false;
        self.whitelist = false;
        self.bump = bump;
    }
}
