use anchor_lang::prelude::*;

use crate::{constants::CONFIG_SEED, error::ErrorCode, states::Config};

#[derive(Accounts)]
/// Accounts required to initialize the global config.
pub struct Initialize<'info> {
    /// Initial protocol admin and payer for the config account.
    #[account(mut)]
    pub admin: Signer<'info>,

    /// Global config PDA.
    #[account(
        init,
        payer = admin,
        space = Config::LEN,
        seeds = [CONFIG_SEED],
        bump
    )]
    pub config: Account<'info, Config>,

    /// System program used to create the config account.
    pub system_program: Program<'info, System>,
}

pub fn initialize(ctx: Context<Initialize>, signer: Pubkey, epoch_updater: Pubkey) -> Result<()> {
    require_keys_neq!(signer, Pubkey::default(), ErrorCode::ZeroAddress);
    require_keys_neq!(epoch_updater, Pubkey::default(), ErrorCode::ZeroAddress);
    let config = &mut ctx.accounts.config;
    config.admin = ctx.accounts.admin.key();
    config.pending_admin = Pubkey::default();
    config.signer = signer;
    config.epoch_updater = epoch_updater;
    config.fee_recipient = ctx.accounts.admin.key();
    config.fee_withdrawer = ctx.accounts.admin.key();
    config.paused = false;
    config.bump = ctx.bumps.config;

    emit!(Initialized {
        admin: config.admin,
        signer,
        epoch_updater,
    });

    Ok(())
}

#[event]
/// Emitted when the global config is initialized.
pub struct Initialized {
    /// Initial protocol admin.
    pub admin: Pubkey,
    /// Initial request signer.
    pub signer: Pubkey,
    /// Initial epoch updater.
    pub epoch_updater: Pubkey,
}
