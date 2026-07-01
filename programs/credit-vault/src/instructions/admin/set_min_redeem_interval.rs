use anchor_lang::prelude::*;

use crate::{
    constants::{CONFIG_SEED, MARKET_SEED},
    error::ErrorCode,
    states::{Config, Market},
};

#[derive(Accounts)]
/// Accounts required to set a market's delayed redeem interval.
pub struct SetMinRedeemInterval<'info> {
    /// Protocol admin authorized by the global config.
    pub admin: Signer<'info>,

    /// Global config PDA. Must not be paused.
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = admin @ ErrorCode::Unauthorized,
        constraint = !config.paused @ ErrorCode::Paused
    )]
    pub config: Account<'info, Config>,

    /// CHECK: underlying mint used only to derive and verify the market PDA.
    pub underlying_mint: UncheckedAccount<'info>,

    /// Market PDA whose redeem delay will be updated.
    #[account(
        mut,
        seeds = [MARKET_SEED, underlying_mint.key().as_ref()],
        bump = market.bump,
        constraint = market.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub market: Account<'info, Market>,
}

pub fn set_min_redeem_interval(
    ctx: Context<SetMinRedeemInterval>,
    interval_seconds: i64,
) -> Result<()> {
    require!(interval_seconds >= 0, ErrorCode::InvalidAccount);

    let market = &mut ctx.accounts.market;
    market.redeem_delay_seconds = interval_seconds;

    emit!(MinRedeemIntervalSet {
        market: market.key(),
        underlying_mint: market.underlying_mint,
        interval_seconds,
    });

    Ok(())
}

#[event]
/// Emitted when a market's delayed redeem interval is set.
pub struct MinRedeemIntervalSet {
    /// Updated market PDA.
    pub market: Pubkey,

    /// Underlying mint accepted by the market.
    pub underlying_mint: Pubkey,

    /// New redeem interval in seconds.
    pub interval_seconds: i64,
}
