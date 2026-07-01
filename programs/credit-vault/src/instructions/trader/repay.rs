use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked},
};

use crate::{
    constants::{
        CONFIG_SEED, MARKET_AUTHORITY_SEED, MARKET_SEED, POSITION_SEED, TRADER_STATE_SEED,
    },
    error::ErrorCode,
    states::{Config, Market, TraderPosition, TraderState},
};

use super::{apply_reduce_only_position_update, checked_u64_to_i64, validate_trader_authority};

#[derive(Accounts)]
/// Accounts required for a trader repayment.
pub struct Repay<'info> {
    /// Trader or settler authorizing this repayment.
    #[account(mut)]
    pub authority: Signer<'info>,

    /// CHECK: Trader whose position is being repaid.
    pub trader: UncheckedAccount<'info>,

    /// Global config PDA. Must not be paused.
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        constraint = !config.paused @ ErrorCode::Paused
    )]
    pub config: Account<'info, Config>,

    /// Trader permission and routing config.
    #[account(
        seeds = [TRADER_STATE_SEED, trader.key().as_ref()],
        bump = trader_state.bump,
        constraint = trader_state.trader == trader.key() @ ErrorCode::InvalidAccount,
        constraint = trader_state.enabled @ ErrorCode::NotTrader,
        constraint = authority.key() == trader.key() || authority.key() == trader_state.settler @ ErrorCode::NotTrader
    )]
    pub trader_state: Account<'info, TraderState>,

    /// Underlying mint being repaid.
    #[account(
        constraint = underlying_mint.key() == market.underlying_mint @ ErrorCode::InvalidAccount
    )]
    pub underlying_mint: InterfaceAccount<'info, Mint>,

    /// Market whose custody receives the repayment.
    #[account(
        mut,
        seeds = [MARKET_SEED, underlying_mint.key().as_ref()],
        bump = market.bump
    )]
    pub market: Account<'info, Market>,

    /// CHECK: market authority PDA controls custody.
    #[account(
        seeds = [MARKET_AUTHORITY_SEED, underlying_mint.key().as_ref()],
        bump = market.authority_bump,
        constraint = market_authority_pda.key() == market.market_authority_pda @ ErrorCode::InvalidAccount
    )]
    pub market_authority_pda: UncheckedAccount<'info>,

    /// Trader position being reduced.
    #[account(
        mut,
        seeds = [POSITION_SEED, trader.key().as_ref(), underlying_mint.key().as_ref()],
        bump = trader_position.bump,
        constraint = trader_position.trader == trader.key() @ ErrorCode::InvalidAccount,
        constraint = trader_position.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub trader_position: Account<'info, TraderPosition>,

    /// Authority ATA paying the repayment.
    #[account(
        mut,
        token::mint = underlying_mint,
        token::authority = authority,
        token::token_program = underlying_token_program
    )]
    pub authority_underlying_ata: InterfaceAccount<'info, TokenAccount>,

    /// Market custody ATA receiving repayment.
    #[account(
        mut,
        token::mint = underlying_mint,
        token::authority = market_authority_pda,
        token::token_program = underlying_token_program,
        constraint = custody_ata.key() == market.custody_ata @ ErrorCode::InvalidAccount
    )]
    pub custody_ata: InterfaceAccount<'info, TokenAccount>,

    /// Token program that owns the underlying mint and token accounts.
    #[account(
        constraint = underlying_token_program.key() == market.underlying_token_program @ ErrorCode::InvalidAccount
    )]
    pub underlying_token_program: Interface<'info, TokenInterface>,

    /// Associated token program kept for account consistency with settlement flows.
    pub associated_token_program: Program<'info, AssociatedToken>,

    /// System program kept for account consistency with settlement flows.
    pub system_program: Program<'info, System>,
}

pub fn repay(ctx: Context<Repay>, amount: u64) -> Result<()> {
    require!(amount > 0, ErrorCode::ZeroAmount);

    validate_trader_authority(
        &ctx.accounts.trader_state,
        &ctx.accounts.trader.key(),
        &ctx.accounts.authority.key(),
    )?;

    let delta = checked_u64_to_i64(amount)?;
    let new_position =
        apply_reduce_only_position_update(ctx.accounts.trader_position.amount, delta)?;

    transfer_checked(
        CpiContext::new(
            ctx.accounts.underlying_token_program.to_account_info(),
            TransferChecked {
                from: ctx.accounts.authority_underlying_ata.to_account_info(),
                mint: ctx.accounts.underlying_mint.to_account_info(),
                to: ctx.accounts.custody_ata.to_account_info(),
                authority: ctx.accounts.authority.to_account_info(),
            },
        ),
        amount,
        ctx.accounts.underlying_mint.decimals,
    )?;

    ctx.accounts.trader_position.amount = new_position;

    emit!(Repaid {
        market: ctx.accounts.market.key(),
        trader: ctx.accounts.trader.key(),
        authority: ctx.accounts.authority.key(),
        underlying_mint: ctx.accounts.market.underlying_mint,
        amount,
        trader_position: new_position,
    });

    Ok(())
}

#[event]
/// Emitted when a trader repays an existing short position.
pub struct Repaid {
    /// Market receiving repayment.
    pub market: Pubkey,
    /// Trader whose position was repaid.
    pub trader: Pubkey,
    /// Trader or settler that authorized the repayment.
    pub authority: Pubkey,
    /// Underlying mint repaid.
    pub underlying_mint: Pubkey,
    /// Repayment amount.
    pub amount: u64,
    /// Trader position after repayment.
    pub trader_position: i64,
}
