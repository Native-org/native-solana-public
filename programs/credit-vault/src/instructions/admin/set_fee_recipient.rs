use anchor_lang::prelude::*;

use crate::{constants::CONFIG_SEED, error::ErrorCode, states::Config};

#[derive(Accounts)]
/// Accounts required to set the protocol fee recipient.
pub struct SetFeeRecipient<'info> {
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

pub fn set_fee_recipient(ctx: Context<SetFeeRecipient>, fee_recipient: Pubkey) -> Result<()> {
    require_keys_neq!(fee_recipient, Pubkey::default(), ErrorCode::ZeroAddress);

    let config = &mut ctx.accounts.config;
    let old_fee_recipient = config.fee_recipient;
    config.fee_recipient = fee_recipient;

    emit!(FeeRecipientUpdated {
        old_fee_recipient,
        new_fee_recipient: fee_recipient,
    });

    Ok(())
}

#[event]
/// Emitted when the instant redeem fee recipient is updated.
pub struct FeeRecipientUpdated {
    /// Previous fee recipient.
    pub old_fee_recipient: Pubkey,
    /// New fee recipient.
    pub new_fee_recipient: Pubkey,
}
