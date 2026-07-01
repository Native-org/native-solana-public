use anchor_lang::prelude::*;

use crate::{
    constants::{CONFIG_SEED, MARKET_SEED},
    error::ErrorCode,
    states::{Config, Market},
};

#[derive(Accounts)]
/// Accounts required to set a market's minimum deposit amount.
pub struct SetMinDeposit<'info> {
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

    /// Market PDA whose minimum deposit amount will be updated.
    #[account(
        mut,
        seeds = [MARKET_SEED, underlying_mint.key().as_ref()],
        bump = market.bump,
        constraint = market.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub market: Account<'info, Market>,
}

pub fn set_min_deposit(ctx: Context<SetMinDeposit>, min_deposit: u64) -> Result<()> {
    let market = &mut ctx.accounts.market;
    let old_min_deposit = market.min_deposit;
    market.min_deposit = min_deposit;

    emit!(MinDepositSet {
        market: market.key(),
        underlying_mint: market.underlying_mint,
        old_min_deposit,
        min_deposit,
    });

    Ok(())
}

#[event]
/// Emitted when a market's minimum deposit amount is set.
pub struct MinDepositSet {
    /// Updated market PDA.
    pub market: Pubkey,

    /// Underlying mint accepted by the market.
    pub underlying_mint: Pubkey,

    /// Previous minimum deposit amount.
    pub old_min_deposit: u64,

    /// New minimum deposit amount.
    pub min_deposit: u64,
}
