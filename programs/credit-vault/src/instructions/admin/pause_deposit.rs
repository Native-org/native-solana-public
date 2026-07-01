use anchor_lang::prelude::*;

use crate::{
    constants::{CONFIG_SEED, MARKET_SEED},
    error::ErrorCode,
    states::{Config, Market},
};

#[derive(Accounts)]
/// Accounts required to update the market-level deposit pause flag.
pub struct UpdateDepositPause<'info> {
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

    /// Market PDA whose deposit pause flag will be updated.
    #[account(
        mut,
        seeds = [MARKET_SEED, underlying_mint.key().as_ref()],
        bump = market.bump,
        constraint = market.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub market: Account<'info, Market>,
}

pub fn pause_deposit(ctx: Context<UpdateDepositPause>) -> Result<()> {
    let market = &mut ctx.accounts.market;
    market.deposit_paused = true;

    emit!(MarketDepositPaused {
        market: market.key(),
        underlying_mint: market.underlying_mint,
    });

    Ok(())
}

pub fn unpause_deposit(ctx: Context<UpdateDepositPause>) -> Result<()> {
    let market = &mut ctx.accounts.market;
    market.deposit_paused = false;

    emit!(MarketDepositUnpaused {
        market: market.key(),
        underlying_mint: market.underlying_mint,
    });

    Ok(())
}

#[event]
/// Emitted when market deposits are paused.
pub struct MarketDepositPaused {
    /// Updated market PDA.
    pub market: Pubkey,

    /// Underlying mint accepted by the market.
    pub underlying_mint: Pubkey,
}

#[event]
/// Emitted when market deposits are unpaused.
pub struct MarketDepositUnpaused {
    /// Updated market PDA.
    pub market: Pubkey,

    /// Underlying mint accepted by the market.
    pub underlying_mint: Pubkey,
}
