use anchor_lang::prelude::*;

use crate::{constants::CONFIG_SEED, error::ErrorCode, states::Config};

#[derive(Accounts)]
/// Accounts required to set the protocol reserve fee withdrawer.
pub struct SetFeeWithdrawer<'info> {
    /// Protocol admin authorized by the global config.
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

pub fn set_fee_withdrawer(ctx: Context<SetFeeWithdrawer>, fee_withdrawer: Pubkey) -> Result<()> {
    require_keys_neq!(fee_withdrawer, Pubkey::default(), ErrorCode::ZeroAddress);

    let old_fee_withdrawer = ctx.accounts.config.fee_withdrawer;
    ctx.accounts.config.fee_withdrawer = fee_withdrawer;

    emit!(FeeWithdrawerUpdated {
        old_fee_withdrawer,
        new_fee_withdrawer: fee_withdrawer,
    });

    Ok(())
}

#[event]
/// Emitted when the reserve fee withdrawer changes.
pub struct FeeWithdrawerUpdated {
    /// Previous reserve fee withdrawer.
    pub old_fee_withdrawer: Pubkey,
    /// New reserve fee withdrawer.
    pub new_fee_withdrawer: Pubkey,
}
