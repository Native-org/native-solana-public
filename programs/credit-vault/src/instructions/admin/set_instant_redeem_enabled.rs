use anchor_lang::prelude::*;

use crate::{
    constants::{CONFIG_SEED, MARKET_SEED},
    error::ErrorCode,
    states::{Config, Market},
};

#[derive(Accounts)]
/// Accounts required to set a market's instant redeem enabled flag.
pub struct SetInstantRedeemEnabled<'info> {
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

    /// Market PDA whose instant redeem enabled flag will be updated.
    #[account(
        mut,
        seeds = [MARKET_SEED, underlying_mint.key().as_ref()],
        bump = market.bump,
        constraint = market.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub market: Account<'info, Market>,
}

pub fn set_instant_redeem_enabled(
    ctx: Context<SetInstantRedeemEnabled>,
    enabled: bool,
) -> Result<()> {
    let market = &mut ctx.accounts.market;
    market.instant_redeem_enabled = enabled;

    emit!(InstantRedeemEnabledUpdated {
        market: market.key(),
        underlying_mint: market.underlying_mint,
        enabled,
    });

    Ok(())
}

#[event]
/// Emitted when a market's instant redeem enabled flag is updated.
pub struct InstantRedeemEnabledUpdated {
    /// Updated market PDA.
    pub market: Pubkey,
    /// Underlying mint accepted by the market.
    pub underlying_mint: Pubkey,
    /// Whether instant redeem is enabled.
    pub enabled: bool,
}
