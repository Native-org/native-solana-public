use anchor_lang::prelude::*;

use crate::{constants::CONFIG_SEED, error::ErrorCode, states::Config};

#[derive(Accounts)]
/// Accounts required to set the request signer.
pub struct SetSigner<'info> {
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

pub fn set_signer(ctx: Context<SetSigner>, signer: Pubkey) -> Result<()> {
    require_keys_neq!(signer, Pubkey::default(), ErrorCode::ZeroAddress);

    ctx.accounts.config.signer = signer;
    emit!(SignerUpdated { signer });

    Ok(())
}

#[event]
/// Emitted when the request signer is updated.
pub struct SignerUpdated {
    /// New request signer.
    pub signer: Pubkey,
}
