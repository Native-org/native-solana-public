use anchor_lang::prelude::*;

use crate::{constants::CONFIG_SEED, error::ErrorCode, states::Config};

#[derive(Accounts)]
/// Accounts required to set the epoch updater.
pub struct SetEpochUpdater<'info> {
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

pub fn set_epoch_updater(ctx: Context<SetEpochUpdater>, epoch_updater: Pubkey) -> Result<()> {
    require_keys_neq!(epoch_updater, Pubkey::default(), ErrorCode::ZeroAddress);

    ctx.accounts.config.epoch_updater = epoch_updater;
    emit!(EpochUpdaterUpdated { epoch_updater });

    Ok(())
}

#[event]
/// Emitted when the epoch updater is updated.
pub struct EpochUpdaterUpdated {
    /// New epoch updater.
    pub epoch_updater: Pubkey,
}
