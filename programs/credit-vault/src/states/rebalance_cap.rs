use anchor_lang::prelude::*;

use crate::{constants::SECONDS_PER_DAY, error::ErrorCode};

#[account]
/// Daily custody-outflow cap for a trader on one underlying market.
pub struct RebalanceCap {
    /// Trader whose outflows are capped.
    pub trader: Pubkey,
    /// Underlying mint the cap applies to.
    pub underlying_mint: Pubkey,
    /// Maximum outflow allowed per UTC day. Zero means unlimited.
    pub limit: u64,
    /// Outflow already consumed for `last_day`.
    pub used: u64,
    /// UTC day index (`unix_timestamp / SECONDS_PER_DAY`) for `used`.
    pub last_day: u64,
    /// PDA bump for this rebalance cap account.
    pub bump: u8,
}

impl RebalanceCap {
    pub const LEN: usize = 8 + 32 + 32 + 8 + 8 + 8 + 1;

    pub fn initialize(&mut self, trader: Pubkey, underlying_mint: Pubkey, bump: u8) {
        self.trader = trader;
        self.underlying_mint = underlying_mint;
        self.limit = 0;
        self.used = 0;
        self.last_day = 0;
        self.bump = bump;
    }

    pub fn set_limit(&mut self, limit: u64, now: i64) {
        self.limit = limit;
        self.used = 0;
        self.last_day = (now as u64) / SECONDS_PER_DAY;
    }

    pub fn apply_usage(&mut self, amount: u64, now: i64) -> Result<()> {
        let current_day = (now as u64) / SECONDS_PER_DAY;
        let new_used = if current_day > self.last_day {
            amount
        } else {
            self.used
                .checked_add(amount)
                .ok_or(ErrorCode::MathOverflow)?
        };

        if self.limit != 0 {
            require!(new_used <= self.limit, ErrorCode::RebalanceLimitExceeded);
        }

        self.used = new_used;
        self.last_day = current_day;
        Ok(())
    }
}
