use anchor_lang::prelude::*;

#[account]
/// Protocol reserve fee balance for one underlying mint.
pub struct ReserveBalance {
    /// Underlying mint whose reserve fees are tracked.
    pub underlying_mint: Pubkey,
    /// Accumulated reserve fee amount.
    pub amount: u64,
    /// PDA bump for this reserve account.
    pub bump: u8,
}

impl ReserveBalance {
    pub const LEN: usize = 8 + 32 + 8 + 1;

    pub fn initialize(&mut self, underlying_mint: Pubkey, bump: u8) {
        self.underlying_mint = underlying_mint;
        self.amount = 0;
        self.bump = bump;
    }
}
