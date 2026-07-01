use anchor_lang::prelude::*;

use crate::{
    constants::{CONFIG_SEED, TRADER_STATE_SEED},
    error::ErrorCode,
    states::{Config, TraderState},
};

#[derive(Accounts)]
/// Accounts required to configure a trader's permissioned routing state.
pub struct SetTrader<'info> {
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

    /// CHECK: trader identity used as the trader state PDA seed.
    pub trader: UncheckedAccount<'info>,

    /// Trader permission and routing config PDA.
    #[account(
        init_if_needed,
        payer = admin,
        space = TraderState::LEN,
        seeds = [TRADER_STATE_SEED, trader.key().as_ref()],
        bump,
        constraint = trader_state.trader == Pubkey::default() || trader_state.trader == trader.key() @ ErrorCode::InvalidAccount
    )]
    pub trader_state: Account<'info, TraderState>,

    /// System program used when initializing the trader state account.
    pub system_program: Program<'info, System>,
}

pub fn set_trader(
    ctx: Context<SetTrader>,
    settler: Pubkey,
    recipient: Pubkey,
    enabled: bool,
    whitelist: bool,
) -> Result<()> {
    require!(
        ctx.accounts.trader.key() != Pubkey::default(),
        ErrorCode::ZeroAddress
    );
    require!(settler != Pubkey::default(), ErrorCode::ZeroAddress);
    require!(recipient != Pubkey::default(), ErrorCode::ZeroAddress);
    require!(
        recipient != ctx.accounts.trader.key(),
        ErrorCode::TraderRecipientConflict
    );
    require!(recipient != settler, ErrorCode::TraderRecipientConflict);

    let trader_state = &mut ctx.accounts.trader_state;
    if trader_state.trader == Pubkey::default() {
        trader_state.initialize(ctx.accounts.trader.key(), ctx.bumps.trader_state);
    }

    trader_state.settler = settler;
    trader_state.recipient = recipient;
    trader_state.enabled = enabled;
    trader_state.whitelist = whitelist;

    emit!(TraderSet {
        trader: ctx.accounts.trader.key(),
        enabled,
        whitelist,
        settler,
        recipient,
    });

    Ok(())
}

#[event]
/// Emitted when a trader's permissioned routing configuration changes.
pub struct TraderSet {
    /// Trader whose configuration changed.
    pub trader: Pubkey,
    /// Whether the trader is enabled for permissioned flows.
    pub enabled: bool,
    /// Whether the trader bypasses credit checks.
    pub whitelist: bool,
    /// Address authorized to act on the trader's behalf.
    pub settler: Pubkey,
    /// Address authorized to receive settlement outflows.
    pub recipient: Pubkey,
}
