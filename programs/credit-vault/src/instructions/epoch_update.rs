use anchor_lang::prelude::*;

use crate::{
    constants::{
        BPS_DENOMINATOR, CONFIG_SEED, EPOCH_UPDATE_INTERVAL_SECONDS, MARKET_SEED,
        MAX_EXCHANGE_RATE_INCREASE_BPS, POSITION_SEED, RESERVE_SEED, TRADER_EPOCH_SEED,
    },
    error::ErrorCode,
    instructions::trader::checked_u64_to_i64,
    states::{Config, Market, ReserveBalance, TraderEpochState, TraderPosition},
};

#[derive(Accounts)]
/// Accounts required to apply one trader/market epoch fee update.
pub struct EpochUpdate<'info> {
    /// Epoch updater authorized to submit fee accounting.
    #[account(mut)]
    pub epoch_updater: Signer<'info>,

    /// Trader whose position pays these fees.
    /// CHECK: This account is only used as a PDA seed and identity.
    pub trader: UncheckedAccount<'info>,

    /// Global config PDA. Must not be paused.
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        constraint = config.epoch_updater == epoch_updater.key() @ ErrorCode::Unauthorized,
        constraint = !config.paused @ ErrorCode::Paused
    )]
    pub config: Account<'info, Config>,

    /// Underlying mint whose NLP holders receive funding yield and whose reserve accrues fees.
    /// CHECK: The market PDA seeds and stored mint validate this account.
    pub underlying_mint: UncheckedAccount<'info>,

    /// Market whose accounting assets increase by funding_fee.
    #[account(
        mut,
        seeds = [MARKET_SEED, underlying_mint.key().as_ref()],
        bump = market.bump,
        constraint = market.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub market: Account<'info, Market>,

    /// Reserve fee balance for this underlying mint.
    #[account(
        init_if_needed,
        payer = epoch_updater,
        space = ReserveBalance::LEN,
        seeds = [RESERVE_SEED, underlying_mint.key().as_ref()],
        bump,
        constraint = reserve_balance.underlying_mint == Pubkey::default()
            || reserve_balance.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub reserve_balance: Account<'info, ReserveBalance>,

    /// Trader position that pays these fees as additional debt.
    #[account(
        init_if_needed,
        payer = epoch_updater,
        space = TraderPosition::LEN,
        seeds = [POSITION_SEED, trader.key().as_ref(), underlying_mint.key().as_ref()],
        bump,
        constraint = trader_position.trader == Pubkey::default() || trader_position.trader == trader.key() @ ErrorCode::InvalidAccount,
        constraint = trader_position.underlying_mint == Pubkey::default() || trader_position.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub trader_position: Account<'info, TraderPosition>,

    /// Trader epoch state enforcing update cooldown.
    #[account(
        init_if_needed,
        payer = epoch_updater,
        space = TraderEpochState::LEN,
        seeds = [TRADER_EPOCH_SEED, trader.key().as_ref(), underlying_mint.key().as_ref()],
        bump,
        constraint = trader_epoch_state.trader == Pubkey::default() || trader_epoch_state.trader == trader.key() @ ErrorCode::InvalidAccount,
        constraint = trader_epoch_state.underlying_mint == Pubkey::default() || trader_epoch_state.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub trader_epoch_state: Account<'info, TraderEpochState>,

    /// System program used when initializing accounts.
    pub system_program: Program<'info, System>,
}

pub fn epoch_update(ctx: Context<EpochUpdate>, funding_fee: u64, reserve_fee: u64) -> Result<()> {
    require!(funding_fee > 0 || reserve_fee > 0, ErrorCode::ZeroAmount);
    require!(
        ctx.accounts.trader.key() != Pubkey::default(),
        ErrorCode::ZeroAddress
    );

    if funding_fee > 0 {
        require!(
            ctx.accounts.market.total_shares > 0,
            ErrorCode::PoolNotInitialized
        );
        require!(
            ctx.accounts.market.accounting_assets > 0,
            ErrorCode::PoolNotInitialized
        );

        let rate_increase_numerator = (funding_fee as u128)
            .checked_mul(BPS_DENOMINATOR)
            .ok_or(ErrorCode::MathOverflow)?;
        let rate_increase_limit = (ctx.accounts.market.accounting_assets as u128)
            .checked_mul(MAX_EXCHANGE_RATE_INCREASE_BPS)
            .ok_or(ErrorCode::MathOverflow)?;
        require!(
            rate_increase_numerator <= rate_increase_limit,
            ErrorCode::ExchangeRateIncreaseTooMuch
        );
    }

    if ctx.accounts.trader_position.trader == Pubkey::default() {
        ctx.accounts.trader_position.initialize(
            ctx.accounts.trader.key(),
            ctx.accounts.underlying_mint.key(),
            ctx.bumps.trader_position,
        );
    }
    if ctx.accounts.trader_epoch_state.trader == Pubkey::default() {
        ctx.accounts.trader_epoch_state.initialize(
            ctx.accounts.trader.key(),
            ctx.accounts.underlying_mint.key(),
            ctx.bumps.trader_epoch_state,
        );
    }
    if ctx.accounts.reserve_balance.underlying_mint == Pubkey::default() {
        ctx.accounts.reserve_balance.initialize(
            ctx.accounts.underlying_mint.key(),
            ctx.bumps.reserve_balance,
        );
    }

    let now = Clock::get()?.unix_timestamp;
    let trader_epoch_state = &mut ctx.accounts.trader_epoch_state;
    if trader_epoch_state.last_epoch_update_timestamp != 0 {
        let elapsed = now
            .checked_sub(trader_epoch_state.last_epoch_update_timestamp)
            .ok_or(ErrorCode::MathOverflow)?;
        require!(
            elapsed >= EPOCH_UPDATE_INTERVAL_SECONDS,
            ErrorCode::EpochUpdateInCooldown
        );
    }

    let total_fee = funding_fee
        .checked_add(reserve_fee)
        .ok_or(ErrorCode::MathOverflow)?;
    let signed_total_fee = checked_u64_to_i64(total_fee)?;
    let trader_position = &mut ctx.accounts.trader_position;
    trader_position.amount = trader_position
        .amount
        .checked_sub(signed_total_fee)
        .ok_or(ErrorCode::MathOverflow)?;

    let market = &mut ctx.accounts.market;
    if funding_fee > 0 {
        market.accounting_assets = market
            .accounting_assets
            .checked_add(funding_fee)
            .ok_or(ErrorCode::MathOverflow)?;
    }

    let reserve_balance = &mut ctx.accounts.reserve_balance;
    if reserve_fee > 0 {
        reserve_balance.amount = reserve_balance
            .amount
            .checked_add(reserve_fee)
            .ok_or(ErrorCode::MathOverflow)?;
    }
    trader_epoch_state.last_epoch_update_timestamp = now;

    emit!(EpochUpdated {
        market: market.key(),
        trader: ctx.accounts.trader.key(),
        underlying_mint: market.underlying_mint,
        funding_fee,
        reserve_fee,
        accounting_assets: market.accounting_assets,
        reserve_balance: reserve_balance.amount,
        trader_position: trader_position.amount,
        last_epoch_update_timestamp: trader_epoch_state.last_epoch_update_timestamp,
    });

    Ok(())
}

#[event]
/// Emitted when funding yield and/or reserve fees are accounted.
pub struct EpochUpdated {
    /// Market receiving funding yield.
    pub market: Pubkey,
    /// Trader whose position absorbs fees as debt.
    pub trader: Pubkey,
    /// Underlying mint for these fees.
    pub underlying_mint: Pubkey,
    /// Funding fee distributed to NLP accounting assets.
    pub funding_fee: u64,
    /// Reserve fee accrued to protocol reserves.
    pub reserve_fee: u64,
    /// Market accounting assets after distribution.
    pub accounting_assets: u64,
    /// Reserve fee balance after distribution.
    pub reserve_balance: u64,
    /// Trader position after distribution.
    pub trader_position: i64,
    /// Trader epoch timestamp after distribution.
    pub last_epoch_update_timestamp: i64,
}
