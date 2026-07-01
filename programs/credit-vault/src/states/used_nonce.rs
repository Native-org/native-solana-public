use anchor_lang::prelude::*;

#[account]
/// Global request nonce consumed by backend-signed risk operations.
pub struct UsedNonce {
    /// Backend-signed request nonce.
    pub nonce: u64,
    /// PDA bump.
    pub bump: u8,
}

impl UsedNonce {
    pub const LEN: usize = 8 + 8 + 1;
}
