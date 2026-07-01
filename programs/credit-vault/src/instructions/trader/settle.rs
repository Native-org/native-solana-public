use anchor_lang::prelude::*;
use anchor_lang::solana_program::{hash::hashv, sysvar::instructions};
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked},
};

use crate::{
    constants::{
        CONFIG_SEED, MARKET_AUTHORITY_SEED, MARKET_SEED, NONCE_SEED, POSITION_SEED,
        TRADER_STATE_SEED,
    },
    error::ErrorCode,
    instructions::signature::verify_ed25519_signature,
    states::{Config, Market, TraderPosition, TraderState, UsedNonce},
};

use super::{
    apply_rebalance_cap_outflow, apply_reduce_only_position_update, validate_trader_authority,
};

const SETTLE_MESSAGE_PREFIX: &[u8] = b"NATIVE_CREDIT_VAULT_SETTLE_V1";

#[derive(Accounts)]
#[instruction(amount: i64, nonce: u64)]
/// Accounts required for a backend-authorized trader settlement.
pub struct Settle<'info> {
    /// Trader or settler authorizing this settlement.
    #[account(mut)]
    pub authority: Signer<'info>,

    /// CHECK: Trader whose position is being settled.
    pub trader: UncheckedAccount<'info>,

    /// Global config PDA. Must not be paused.
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        constraint = !config.paused @ ErrorCode::Paused
    )]
    pub config: Account<'info, Config>,

    /// Consumed backend-signed request nonce.
    #[account(
        init,
        payer = authority,
        space = UsedNonce::LEN,
        seeds = [NONCE_SEED, &nonce.to_le_bytes()],
        bump
    )]
    pub used_nonce: Account<'info, UsedNonce>,

    /// Trader permission and routing config.
    #[account(
        seeds = [TRADER_STATE_SEED, trader.key().as_ref()],
        bump = trader_state.bump,
        constraint = trader_state.trader == trader.key() @ ErrorCode::InvalidAccount,
        constraint = trader_state.enabled @ ErrorCode::NotTrader,
        constraint = authority.key() == trader.key() || authority.key() == trader_state.settler @ ErrorCode::NotTrader
    )]
    pub trader_state: Account<'info, TraderState>,

    /// Underlying mint being settled.
    #[account(
        constraint = underlying_mint.key() == market.underlying_mint @ ErrorCode::InvalidAccount
    )]
    pub underlying_mint: InterfaceAccount<'info, Mint>,

    /// Market whose custody is used for settlement cash flow.
    #[account(
        mut,
        seeds = [MARKET_SEED, underlying_mint.key().as_ref()],
        bump = market.bump
    )]
    pub market: Account<'info, Market>,

    /// CHECK: market authority PDA controls custody transfers.
    #[account(
        seeds = [MARKET_AUTHORITY_SEED, underlying_mint.key().as_ref()],
        bump = market.authority_bump,
        constraint = market_authority_pda.key() == market.market_authority_pda @ ErrorCode::InvalidAccount
    )]
    pub market_authority_pda: UncheckedAccount<'info>,

    /// Trader position being reduced.
    #[account(
        mut,
        seeds = [POSITION_SEED, trader.key().as_ref(), underlying_mint.key().as_ref()],
        bump = trader_position.bump,
        constraint = trader_position.trader == trader.key() @ ErrorCode::InvalidAccount,
        constraint = trader_position.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub trader_position: Account<'info, TraderPosition>,

    /// Optional rebalance cap PDA for custody outflows. Pass the derived PDA; uninitialized account skips cap enforcement.
    /// CHECK: Validated in handler when `amount < 0`.
    #[account(mut)]
    pub rebalance_cap: UncheckedAccount<'info>,

    /// CHECK: Recipient configured for settlement outflows.
    #[account(
        constraint = recipient.key() == trader_state.recipient @ ErrorCode::InvalidAccount
    )]
    pub recipient: UncheckedAccount<'info>,

    /// Authority ATA paying underlying assets into custody when `amount > 0`.
    /// CHECK: This account is only used in the positive settlement branch, where
    /// the token program validates the account data during `transfer_checked`.
    #[account(mut)]
    pub authority_underlying_ata: UncheckedAccount<'info>,

    /// Recipient ATA receiving underlying assets from custody.
    #[account(
        init_if_needed,
        payer = authority,
        associated_token::mint = underlying_mint,
        associated_token::authority = recipient,
        associated_token::token_program = underlying_token_program
    )]
    pub recipient_underlying_ata: InterfaceAccount<'info, TokenAccount>,

    /// Market custody ATA paying or receiving underlying assets.
    #[account(
        mut,
        token::mint = underlying_mint,
        token::authority = market_authority_pda,
        token::token_program = underlying_token_program,
        constraint = custody_ata.key() == market.custody_ata @ ErrorCode::InvalidAccount
    )]
    pub custody_ata: InterfaceAccount<'info, TokenAccount>,

    /// Token program that owns the underlying mint and token accounts.
    #[account(
        constraint = underlying_token_program.key() == market.underlying_token_program @ ErrorCode::InvalidAccount
    )]
    pub underlying_token_program: Interface<'info, TokenInterface>,

    /// Associated token program used to create the recipient ATA if needed.
    pub associated_token_program: Program<'info, AssociatedToken>,

    /// System program used to create accounts.
    pub system_program: Program<'info, System>,

    /// CHECK: instructions sysvar used to verify the Ed25519 request signature.
    #[account(address = instructions::ID @ ErrorCode::InvalidAccount)]
    pub instructions_sysvar: UncheckedAccount<'info>,
}

pub fn settle(
    ctx: Context<Settle>,
    amount: i64,
    nonce: u64,
    deadline: i64,
    signature_instruction_index: u16,
) -> Result<()> {
    require!(amount != 0, ErrorCode::ZeroAmount);
    require!(
        Clock::get()?.unix_timestamp <= deadline,
        ErrorCode::RequestExpired
    );

    validate_trader_authority(
        &ctx.accounts.trader_state,
        &ctx.accounts.trader.key(),
        &ctx.accounts.authority.key(),
    )?;

    let new_position =
        apply_reduce_only_position_update(ctx.accounts.trader_position.amount, amount)?;

    let message = build_settle_message(SettleMessageFields {
        program_id: crate::ID,
        config: ctx.accounts.config.key(),
        signer: ctx.accounts.config.signer,
        nonce,
        deadline,
        trader: ctx.accounts.trader.key(),
        underlying_mint: ctx.accounts.underlying_mint.key(),
        amount,
        recipient: ctx.accounts.recipient.key(),
    });
    let message_hash = hashv(&[&message]).to_bytes();
    verify_ed25519_signature(
        &ctx.accounts.instructions_sysvar.to_account_info(),
        signature_instruction_index,
        &ctx.accounts.config.signer,
        &message_hash,
    )?;

    ctx.accounts.used_nonce.nonce = nonce;
    ctx.accounts.used_nonce.bump = ctx.bumps.used_nonce;

    if amount > 0 {
        let amount = amount as u64;
        transfer_checked(
            CpiContext::new(
                ctx.accounts.underlying_token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.authority_underlying_ata.to_account_info(),
                    mint: ctx.accounts.underlying_mint.to_account_info(),
                    to: ctx.accounts.custody_ata.to_account_info(),
                    authority: ctx.accounts.authority.to_account_info(),
                },
            ),
            amount,
            ctx.accounts.underlying_mint.decimals,
        )?;
    } else {
        let amount = amount.checked_abs().ok_or(ErrorCode::MathOverflow)? as u64;
        require!(
            ctx.accounts.custody_ata.amount >= amount,
            ErrorCode::InsufficientLiquidity
        );

        apply_rebalance_cap_outflow(
            &ctx.accounts.rebalance_cap.to_account_info(),
            ctx.program_id,
            &ctx.accounts.trader.key(),
            &ctx.accounts.underlying_mint.key(),
            amount,
        )?;

        let underlying_mint_key = ctx.accounts.underlying_mint.key();
        let authority_seeds: &[&[u8]] = &[
            MARKET_AUTHORITY_SEED,
            underlying_mint_key.as_ref(),
            &[ctx.accounts.market.authority_bump],
        ];

        transfer_checked(
            CpiContext::new_with_signer(
                ctx.accounts.underlying_token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.custody_ata.to_account_info(),
                    mint: ctx.accounts.underlying_mint.to_account_info(),
                    to: ctx.accounts.recipient_underlying_ata.to_account_info(),
                    authority: ctx.accounts.market_authority_pda.to_account_info(),
                },
                &[authority_seeds],
            ),
            amount,
            ctx.accounts.underlying_mint.decimals,
        )?;
    }

    ctx.accounts.trader_position.amount = new_position;

    emit!(Settled {
        market: ctx.accounts.market.key(),
        trader: ctx.accounts.trader.key(),
        authority: ctx.accounts.authority.key(),
        recipient: ctx.accounts.recipient.key(),
        underlying_mint: ctx.accounts.market.underlying_mint,
        amount,
        trader_position: new_position,
    });

    Ok(())
}

struct SettleMessageFields {
    program_id: Pubkey,
    config: Pubkey,
    signer: Pubkey,
    nonce: u64,
    deadline: i64,
    trader: Pubkey,
    underlying_mint: Pubkey,
    amount: i64,
    recipient: Pubkey,
}

fn build_settle_message(fields: SettleMessageFields) -> Vec<u8> {
    let mut message = Vec::with_capacity(SETTLE_MESSAGE_PREFIX.len() + 32 * 6 + 8 * 3);
    message.extend_from_slice(SETTLE_MESSAGE_PREFIX);
    message.extend_from_slice(fields.program_id.as_ref());
    message.extend_from_slice(fields.config.as_ref());
    message.extend_from_slice(fields.signer.as_ref());
    message.extend_from_slice(&fields.nonce.to_le_bytes());
    message.extend_from_slice(&fields.deadline.to_le_bytes());
    message.extend_from_slice(fields.trader.as_ref());
    message.extend_from_slice(fields.underlying_mint.as_ref());
    message.extend_from_slice(&fields.amount.to_le_bytes());
    message.extend_from_slice(fields.recipient.as_ref());
    message
}

#[event]
/// Emitted when a trader settlement reduces an existing position.
pub struct Settled {
    /// Market whose custody was used.
    pub market: Pubkey,
    /// Trader whose position was settled.
    pub trader: Pubkey,
    /// Trader or settler that authorized the settlement.
    pub authority: Pubkey,
    /// Recipient that received any custody outflow.
    pub recipient: Pubkey,
    /// Underlying mint settled.
    pub underlying_mint: Pubkey,
    /// Signed settlement amount.
    pub amount: i64,
    /// Trader position after settlement.
    pub trader_position: i64,
}
