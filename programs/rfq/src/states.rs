use anchor_lang::prelude::*;

#[account]
pub struct Config {
    pub admin: Pubkey,
    pub pending_admin: Pubkey,
    pub signer: Pubkey,
    pub credit_vault_program: Pubkey,
    pub paused: bool,
    pub bump: u8,
    pub pool_authority_bump: u8,
}

impl Config {
    pub const LEN: usize = 8 + 32 + 32 + 32 + 32 + 1 + 1 + 1;
}

#[account]
pub struct MmSignerConfig {
    pub signer: Pubkey,
    pub enabled: bool,
    pub bump: u8,
}

impl MmSignerConfig {
    pub const LEN: usize = 8 + 32 + 1 + 1;
}

#[account]
pub struct UsedNonce {
    pub signer: Pubkey,
    pub nonce: u64,
    pub bump: u8,
}

impl UsedNonce {
    pub const LEN: usize = 8 + 32 + 8 + 1;
}
