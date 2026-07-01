use anchor_lang::prelude::*;

#[account]
/// Global protocol configuration and authority root.
pub struct Config {
    /// Current protocol admin.
    pub admin: Pubkey,
    /// Pending admin for two-step ownership transfer.
    pub pending_admin: Pubkey,
    /// Signer authorized to approve permissioned risk operation requests.
    pub signer: Pubkey,
    /// Account allowed to submit epoch-level accounting updates.
    pub epoch_updater: Pubkey,
    /// Account receiving instant redeem fees.
    pub fee_recipient: Pubkey,
    /// Account allowed to withdraw accumulated protocol reserve fees.
    pub fee_withdrawer: Pubkey,
    /// Global pause flag checked by mutating protocol flows.
    pub paused: bool,
    /// PDA bump for the config account.
    pub bump: u8,
}

impl Config {
    pub const LEN: usize = 8 + 32 + 32 + 32 + 32 + 32 + 32 + 1 + 1;
}
