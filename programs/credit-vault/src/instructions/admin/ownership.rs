use anchor_lang::prelude::*;

use crate::{constants::CONFIG_SEED, error::ErrorCode, instructions::AdminOnly, states::Config};

#[derive(Accounts)]
/// Accounts required for the pending admin to accept ownership.
pub struct AcceptAdmin<'info> {
    /// Pending admin accepting ownership.
    pub pending_admin: Signer<'info>,

    /// Global config PDA with `pending_admin` set.
    #[account(
        mut,
        seeds = [CONFIG_SEED],
        bump = config.bump,
        constraint = config.pending_admin == pending_admin.key() @ ErrorCode::Unauthorized
    )]
    pub config: Account<'info, Config>,
}

pub fn transfer_admin(ctx: Context<AdminOnly>, new_admin: Pubkey) -> Result<()> {
    require_keys_neq!(new_admin, Pubkey::default(), ErrorCode::ZeroAddress);
    require_keys_neq!(
        new_admin,
        ctx.accounts.config.admin,
        ErrorCode::InvalidAdminTransfer
    );

    let config = &mut ctx.accounts.config;
    config.pending_admin = new_admin;

    emit!(AdminTransferStarted {
        current_admin: config.admin,
        pending_admin: new_admin,
    });

    Ok(())
}

pub fn accept_admin(ctx: Context<AcceptAdmin>) -> Result<()> {
    let config = &mut ctx.accounts.config;
    let previous_admin = config.admin;
    let new_admin = ctx.accounts.pending_admin.key();

    config.admin = new_admin;
    config.pending_admin = Pubkey::default();

    emit!(AdminTransferAccepted {
        previous_admin,
        new_admin,
    });

    Ok(())
}

#[event]
/// Emitted when an admin transfer is started.
pub struct AdminTransferStarted {
    /// Current protocol admin.
    pub current_admin: Pubkey,
    /// Pending admin that can accept ownership.
    pub pending_admin: Pubkey,
}

#[event]
/// Emitted when an admin transfer is accepted.
pub struct AdminTransferAccepted {
    /// Previous protocol admin.
    pub previous_admin: Pubkey,
    /// New protocol admin.
    pub new_admin: Pubkey,
}
