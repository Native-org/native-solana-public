use anchor_lang::prelude::*;
use anchor_spl::token_interface::Mint;

use crate::{
    constants::{
        CONFIG_SEED, LIQUIDATOR_STATE_SEED, MARKET_SEED, REBALANCE_CAP_SEED, TRADER_STATE_SEED,
    },
    error::ErrorCode,
    states::{Config, LiquidatorState, Market, RebalanceCap, TraderState},
};

#[derive(Accounts)]
/// Accounts required to configure a trader's daily custody-outflow cap.
pub struct SetRebalanceCap<'info> {
    /// Protocol admin authorized by the global config.
    #[account(mut)]
    pub admin: Signer<'info>,

    /// Global config PDA. Must not be paused.
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = admin @ ErrorCode::Unauthorized,
        constraint = !config.paused @ ErrorCode::Paused
    )]
    pub config: Account<'info, Config>,

    /// CHECK: Trader or liquidator whose rebalance cap is being configured.
    pub operator: UncheckedAccount<'info>,

    /// Optional trader permission config.
    /// CHECK: Validated in handler if present.
    #[account(
        seeds = [TRADER_STATE_SEED, operator.key().as_ref()],
        bump
    )]
    pub trader_state: UncheckedAccount<'info>,

    /// Optional liquidator permission config.
    /// CHECK: Validated in handler if present.
    #[account(
        seeds = [LIQUIDATOR_STATE_SEED, operator.key().as_ref()],
        bump
    )]
    pub liquidator_state: UncheckedAccount<'info>,

    /// Underlying mint the cap applies to.
    pub underlying_mint: InterfaceAccount<'info, Mint>,

    /// Market for the underlying mint.
    #[account(
        seeds = [MARKET_SEED, underlying_mint.key().as_ref()],
        bump = market.bump,
        constraint = market.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub market: Account<'info, Market>,

    /// Daily outflow cap PDA for this trader and underlying mint.
    #[account(
        init_if_needed,
        payer = admin,
        space = RebalanceCap::LEN,
        seeds = [
            REBALANCE_CAP_SEED,
            operator.key().as_ref(),
            underlying_mint.key().as_ref(),
        ],
        bump,
        constraint = rebalance_cap.trader == Pubkey::default()
            || rebalance_cap.trader == operator.key() @ ErrorCode::InvalidAccount,
        constraint = rebalance_cap.underlying_mint == Pubkey::default()
            || rebalance_cap.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub rebalance_cap: Account<'info, RebalanceCap>,

    /// System program used when initializing the rebalance cap account.
    pub system_program: Program<'info, System>,
}

pub fn set_rebalance_cap(ctx: Context<SetRebalanceCap>, limit: u64) -> Result<()> {
    require!(
        ctx.accounts.operator.key() != Pubkey::default(),
        ErrorCode::ZeroAddress
    );

    let is_trader = if ctx.accounts.trader_state.data_is_empty() {
        false
    } else {
        require!(
            ctx.accounts.trader_state.owner == ctx.program_id,
            ErrorCode::InvalidAccount
        );
        let trader_state =
            TraderState::try_deserialize(&mut &ctx.accounts.trader_state.try_borrow_data()?[..])?;
        require!(
            trader_state.trader == ctx.accounts.operator.key(),
            ErrorCode::InvalidAccount
        );
        trader_state.enabled
    };

    let is_liquidator = if ctx.accounts.liquidator_state.data_is_empty() {
        false
    } else {
        require!(
            ctx.accounts.liquidator_state.owner == ctx.program_id,
            ErrorCode::InvalidAccount
        );
        let liquidator_state = LiquidatorState::try_deserialize(
            &mut &ctx.accounts.liquidator_state.try_borrow_data()?[..],
        )?;
        require!(
            liquidator_state.liquidator == ctx.accounts.operator.key(),
            ErrorCode::InvalidAccount
        );
        liquidator_state.enabled
    };

    require!(is_trader || is_liquidator, ErrorCode::NotTrader);

    let rebalance_cap = &mut ctx.accounts.rebalance_cap;
    if rebalance_cap.trader == Pubkey::default() {
        rebalance_cap.initialize(
            ctx.accounts.operator.key(),
            ctx.accounts.underlying_mint.key(),
            ctx.bumps.rebalance_cap,
        );
    }

    let now = Clock::get()?.unix_timestamp;
    rebalance_cap.set_limit(limit, now);

    emit!(RebalanceCapUpdated {
        operator: ctx.accounts.operator.key(),
        underlying_mint: ctx.accounts.underlying_mint.key(),
        limit,
        last_day: rebalance_cap.last_day,
    });

    Ok(())
}

#[event]
/// Emitted when a trader's daily rebalance cap changes.
pub struct RebalanceCapUpdated {
    /// Trader or liquidator whose cap changed.
    pub operator: Pubkey,
    /// Underlying mint the cap applies to.
    pub underlying_mint: Pubkey,
    /// New daily outflow limit. Zero means unlimited.
    pub limit: u64,
    /// UTC day index used when resetting `used`.
    pub last_day: u64,
}
