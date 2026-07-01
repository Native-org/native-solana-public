use anchor_lang::prelude::*;

use crate::{
    constants::{CONFIG_SEED, CREDIT_POOL_SEED},
    error::ErrorCode,
    states::{Config, CreditPoolConfig},
};

#[derive(Accounts)]
/// Accounts required to whitelist or disable a credit pool.
pub struct SetCreditPool<'info> {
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

    /// CHECK: credit pool identity used as the config PDA seed.
    pub credit_pool: UncheckedAccount<'info>,

    /// Credit pool whitelist config PDA.
    #[account(
        init_if_needed,
        payer = admin,
        space = CreditPoolConfig::LEN,
        seeds = [CREDIT_POOL_SEED, credit_pool.key().as_ref()],
        bump,
        constraint = credit_pool_config.pool == Pubkey::default() || credit_pool_config.pool == credit_pool.key() @ ErrorCode::InvalidAccount
    )]
    pub credit_pool_config: Account<'info, CreditPoolConfig>,

    /// System program used when initializing the credit pool config.
    pub system_program: Program<'info, System>,
}

pub fn set_credit_pool(ctx: Context<SetCreditPool>, enabled: bool) -> Result<()> {
    require!(
        ctx.accounts.credit_pool.key() != Pubkey::default(),
        ErrorCode::ZeroAddress
    );

    let credit_pool_config = &mut ctx.accounts.credit_pool_config;
    if credit_pool_config.pool == Pubkey::default() {
        credit_pool_config.initialize(ctx.accounts.credit_pool.key(), ctx.bumps.credit_pool_config);
    }

    credit_pool_config.enabled = enabled;

    emit!(CreditPoolSet {
        credit_pool: ctx.accounts.credit_pool.key(),
        enabled,
    });

    Ok(())
}

#[event]
/// Emitted when a credit pool whitelist entry is updated.
pub struct CreditPoolSet {
    /// Credit pool whose whitelist status changed.
    pub credit_pool: Pubkey,
    /// New whitelist status.
    pub enabled: bool,
}
