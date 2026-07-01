use anchor_lang::prelude::*;

use crate::{
    constants::{CONFIG_SEED, MARKET_SEED, MAX_INSTANT_REDEEM_FEE_BIPS},
    error::ErrorCode,
    states::{Config, Market},
};

#[derive(Accounts)]
/// Accounts required to set a market's instant redeem fee.
pub struct SetInstantRedeemFeeBips<'info> {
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

    /// Market PDA whose instant redeem fee will be updated.
    #[account(
        mut,
        seeds = [MARKET_SEED, underlying_mint.key().as_ref()],
        bump = market.bump,
        constraint = market.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub market: Account<'info, Market>,
}

pub fn set_instant_redeem_fee_bips(
    ctx: Context<SetInstantRedeemFeeBips>,
    fee_bips: u16,
) -> Result<()> {
    require!(
        fee_bips <= MAX_INSTANT_REDEEM_FEE_BIPS,
        ErrorCode::InvalidFeeBips
    );

    let market = &mut ctx.accounts.market;
    let old_fee_bips = market.instant_redeem_fee_bips;
    market.instant_redeem_fee_bips = fee_bips;

    emit!(InstantRedeemFeeBipsUpdated {
        market: market.key(),
        underlying_mint: market.underlying_mint,
        old_fee_bips,
        new_fee_bips: fee_bips,
    });

    Ok(())
}

#[event]
/// Emitted when a market's instant redeem fee is updated.
pub struct InstantRedeemFeeBipsUpdated {
    /// Updated market PDA.
    pub market: Pubkey,
    /// Underlying mint accepted by the market.
    pub underlying_mint: Pubkey,
    /// Previous fee in basis points.
    pub old_fee_bips: u16,
    /// New fee in basis points.
    pub new_fee_bips: u16,
}
