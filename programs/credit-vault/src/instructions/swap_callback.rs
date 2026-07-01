use anchor_lang::prelude::*;

use crate::{
    constants::{CONFIG_SEED, CREDIT_POOL_SEED, MARKET_SEED, POSITION_SEED},
    error::ErrorCode,
    states::{Config, CreditPoolConfig, Market, TraderPosition},
};

#[derive(Accounts)]
/// Accounts required for a credit pool to update trader positions after a swap.
pub struct SwapCallback<'info> {
    /// Whitelisted credit pool invoking this callback.
    #[account(mut)]
    pub credit_pool: Signer<'info>,

    /// Trader whose positions are updated.
    /// CHECK: This account is only used as a PDA seed and identity.
    pub trader: UncheckedAccount<'info>,

    /// Rent payer for trader position initialization.
    #[account(mut)]
    pub payer: Signer<'info>,

    /// Global config PDA. Must not be paused.
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        constraint = !config.paused @ ErrorCode::Paused
    )]
    pub config: Account<'info, Config>,

    /// Credit pool whitelist config for the caller.
    #[account(
        seeds = [CREDIT_POOL_SEED, credit_pool.key().as_ref()],
        bump = credit_pool_config.bump,
        constraint = credit_pool_config.pool == credit_pool.key() @ ErrorCode::InvalidAccount,
        constraint = credit_pool_config.enabled @ ErrorCode::OnlyCreditPool
    )]
    pub credit_pool_config: Account<'info, CreditPoolConfig>,

    /// Underlying mint sold by the trader in this swap.
    /// CHECK: The market PDA seeds and stored mint validate this account.
    pub token_in_mint: UncheckedAccount<'info>,

    /// Market backing the token sold in this swap.
    #[account(
        seeds = [MARKET_SEED, token_in_mint.key().as_ref()],
        bump = market_in.bump,
        constraint = market_in.underlying_mint == token_in_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub market_in: Account<'info, Market>,

    /// Trader position for the token sold in this swap.
    #[account(
        init_if_needed,
        payer = payer,
        space = TraderPosition::LEN,
        seeds = [POSITION_SEED, trader.key().as_ref(), token_in_mint.key().as_ref()],
        bump,
        constraint = trader_position_in.trader == Pubkey::default() || trader_position_in.trader == trader.key() @ ErrorCode::InvalidAccount,
        constraint = trader_position_in.underlying_mint == Pubkey::default() || trader_position_in.underlying_mint == token_in_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub trader_position_in: Account<'info, TraderPosition>,

    /// Underlying mint bought by the trader in this swap.
    /// CHECK: The market PDA seeds and stored mint validate this account.
    pub token_out_mint: UncheckedAccount<'info>,

    /// Market backing the token bought in this swap.
    #[account(
        seeds = [MARKET_SEED, token_out_mint.key().as_ref()],
        bump = market_out.bump,
        constraint = market_out.underlying_mint == token_out_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub market_out: Account<'info, Market>,

    /// Trader position for the token bought in this swap.
    #[account(
        init_if_needed,
        payer = payer,
        space = TraderPosition::LEN,
        seeds = [POSITION_SEED, trader.key().as_ref(), token_out_mint.key().as_ref()],
        bump,
        constraint = trader_position_out.trader == Pubkey::default() || trader_position_out.trader == trader.key() @ ErrorCode::InvalidAccount,
        constraint = trader_position_out.underlying_mint == Pubkey::default() || trader_position_out.underlying_mint == token_out_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub trader_position_out: Account<'info, TraderPosition>,

    /// System program used when initializing trader positions.
    pub system_program: Program<'info, System>,
}

pub fn swap_callback(ctx: Context<SwapCallback>, amount_in: i64, amount_out: i64) -> Result<()> {
    require!(amount_in != 0 || amount_out != 0, ErrorCode::ZeroAmount);
    require!(
        ctx.accounts.trader.key() != Pubkey::default(),
        ErrorCode::ZeroAddress
    );

    if ctx.accounts.trader_position_in.trader == Pubkey::default() {
        ctx.accounts.trader_position_in.initialize(
            ctx.accounts.trader.key(),
            ctx.accounts.token_in_mint.key(),
            ctx.bumps.trader_position_in,
        );
    }
    if ctx.accounts.trader_position_out.trader == Pubkey::default() {
        ctx.accounts.trader_position_out.initialize(
            ctx.accounts.trader.key(),
            ctx.accounts.token_out_mint.key(),
            ctx.bumps.trader_position_out,
        );
    }

    let trader_position_in = &mut ctx.accounts.trader_position_in;
    trader_position_in.amount = trader_position_in
        .amount
        .checked_add(amount_in)
        .ok_or(ErrorCode::MathOverflow)?;

    let trader_position_out = &mut ctx.accounts.trader_position_out;
    trader_position_out.amount = trader_position_out
        .amount
        .checked_sub(amount_out)
        .ok_or(ErrorCode::MathOverflow)?;

    emit!(SwapCallbackApplied {
        credit_pool: ctx.accounts.credit_pool.key(),
        trader: ctx.accounts.trader.key(),
        token_in_mint: ctx.accounts.token_in_mint.key(),
        amount_in,
        token_out_mint: ctx.accounts.token_out_mint.key(),
        amount_out,
        trader_position_in: trader_position_in.amount,
        trader_position_out: trader_position_out.amount,
    });

    Ok(())
}

#[event]
/// Emitted when a credit pool updates trader positions after a swap.
pub struct SwapCallbackApplied {
    /// Credit pool that invoked the callback.
    pub credit_pool: Pubkey,
    /// Trader whose positions were updated.
    pub trader: Pubkey,
    /// Underlying mint sold in the swap.
    pub token_in_mint: Pubkey,
    /// Signed amount added to the token-in position.
    pub amount_in: i64,
    /// Underlying mint bought in the swap.
    pub token_out_mint: Pubkey,
    /// Signed amount subtracted from the token-out position.
    pub amount_out: i64,
    /// Trader position after the token-in update.
    pub trader_position_in: i64,
    /// Trader position after the token-out update.
    pub trader_position_out: i64,
}
