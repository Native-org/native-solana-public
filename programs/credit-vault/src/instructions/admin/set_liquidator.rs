use anchor_lang::prelude::*;

use crate::{
    constants::{CONFIG_SEED, LIQUIDATOR_STATE_SEED},
    error::ErrorCode,
    states::{Config, LiquidatorState},
};

#[derive(Accounts)]
/// Accounts required to configure a liquidator and its payout recipient.
pub struct SetLiquidator<'info> {
    /// Protocol admin authorized by the global config.
    #[account(mut)]
    pub admin: Signer<'info>,

    /// Global config PDA controlled by `admin`.
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = admin @ ErrorCode::Unauthorized
    )]
    pub config: Account<'info, Config>,

    /// CHECK: Liquidator whose permissions are configured.
    pub liquidator: UncheckedAccount<'info>,

    /// Liquidator permission and payout routing config.
    #[account(
        init_if_needed,
        payer = admin,
        space = LiquidatorState::LEN,
        seeds = [LIQUIDATOR_STATE_SEED, liquidator.key().as_ref()],
        bump,
        constraint = liquidator_state.liquidator == Pubkey::default()
            || liquidator_state.liquidator == liquidator.key() @ ErrorCode::InvalidAccount
    )]
    pub liquidator_state: Account<'info, LiquidatorState>,

    /// System program used when initializing the liquidator state account.
    pub system_program: Program<'info, System>,
}

pub fn set_liquidator(ctx: Context<SetLiquidator>, recipient: Pubkey, enabled: bool) -> Result<()> {
    let liquidator = ctx.accounts.liquidator.key();
    require!(liquidator != Pubkey::default(), ErrorCode::ZeroAddress);
    require!(recipient != Pubkey::default(), ErrorCode::ZeroAddress);
    require!(
        recipient != liquidator,
        ErrorCode::LiquidatorRecipientConflict
    );

    let liquidator_state = &mut ctx.accounts.liquidator_state;
    if liquidator_state.liquidator == Pubkey::default() {
        liquidator_state.initialize(liquidator, ctx.bumps.liquidator_state);
    }
    liquidator_state.recipient = recipient;
    liquidator_state.enabled = enabled;

    emit!(LiquidatorSet {
        liquidator,
        recipient,
        enabled,
    });

    Ok(())
}

#[event]
/// Emitted when liquidator permissions or routing are updated.
pub struct LiquidatorSet {
    /// Liquidator whose config changed.
    pub liquidator: Pubkey,
    /// Recipient that receives liquidation proceeds.
    pub recipient: Pubkey,
    /// Whether liquidation is enabled.
    pub enabled: bool,
}
