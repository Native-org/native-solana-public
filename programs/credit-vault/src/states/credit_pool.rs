use anchor_lang::prelude::*;

#[account]
/// Whitelist entry for a credit pool allowed to call `swap_callback`.
pub struct CreditPoolConfig {
    /// Credit pool program or account authorized for callbacks.
    pub pool: Pubkey,
    /// Whether this pool may invoke `swap_callback`.
    pub enabled: bool,
    /// PDA bump for this config account.
    pub bump: u8,
}

impl CreditPoolConfig {
    pub const LEN: usize = 8 + 32 + 1 + 1;

    pub fn initialize(&mut self, pool: Pubkey, bump: u8) {
        self.pool = pool;
        self.enabled = false;
        self.bump = bump;
    }
}
