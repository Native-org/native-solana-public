use anchor_lang::prelude::*;

use crate::{constants::CONFIG_SEED, error::ErrorCode, states::Config};

#[derive(Accounts)]
/// Shared admin-only account context.
pub struct AdminOnly<'info> {
    /// Current protocol admin.
    pub admin: Signer<'info>,

    /// Global config PDA controlled by `admin`.
    #[account(
        mut,
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = admin @ ErrorCode::Unauthorized
    )]
    pub config: Account<'info, Config>,
}

pub fn pause(ctx: Context<AdminOnly>) -> Result<()> {
    let config = &mut ctx.accounts.config;
    config.paused = true;
    emit!(Paused {});
    Ok(())
}

pub fn unpause(ctx: Context<AdminOnly>) -> Result<()> {
    let config = &mut ctx.accounts.config;
    config.paused = false;
    emit!(Unpaused {});
    Ok(())
}

#[event]
/// Emitted when the protocol is globally paused.
pub struct Paused {}

#[event]
/// Emitted when the protocol is globally unpaused.
pub struct Unpaused {}
