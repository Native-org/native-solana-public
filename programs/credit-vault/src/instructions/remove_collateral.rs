use anchor_lang::prelude::*;
use anchor_lang::solana_program::{hash::hashv, sysvar::instructions};
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked},
};

use crate::{
    constants::{
        COLLATERAL_SEED, CONFIG_SEED, MARKET_AUTHORITY_SEED, MARKET_SEED, NONCE_SEED,
        TRADER_STATE_SEED,
    },
    error::ErrorCode,
    instructions::{
        signature::verify_ed25519_signature,
        trader::{apply_rebalance_cap_outflow, validate_trader_authority},
    },
    states::{CollateralPosition, Config, Market, TraderState, UsedNonce},
};

const REMOVE_COLLATERAL_MESSAGE_PREFIX: &[u8] = b"NATIVE_CREDIT_VAULT_REMOVE_COLLATERAL_V1";

#[derive(Accounts)]
#[instruction(amount: u64, nonce: u64)]
/// Accounts required for a backend-authorized collateral removal.
pub struct RemoveCollateral<'info> {
    /// Trader or settler authorizing this collateral removal.
    #[account(mut)]
    pub authority: Signer<'info>,

    /// CHECK: Trader whose collateral is removed.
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

    /// Collateral mint being removed.
    #[account(
        constraint = collateral_mint.key() == market.underlying_mint @ ErrorCode::InvalidAccount
    )]
    pub collateral_mint: InterfaceAccount<'info, Mint>,

    /// Market whose custody pays collateral.
    #[account(
        seeds = [MARKET_SEED, collateral_mint.key().as_ref()],
        bump = market.bump
    )]
    pub market: Account<'info, Market>,

    /// CHECK: market authority PDA controls custody transfers.
    #[account(
        seeds = [MARKET_AUTHORITY_SEED, collateral_mint.key().as_ref()],
        bump = market.authority_bump,
        constraint = market_authority_pda.key() == market.market_authority_pda @ ErrorCode::InvalidAccount
    )]
    pub market_authority_pda: UncheckedAccount<'info>,

    /// Trader collateral balance PDA.
    #[account(
        mut,
        seeds = [COLLATERAL_SEED, trader.key().as_ref(), collateral_mint.key().as_ref()],
        bump = collateral_position.bump,
        constraint = collateral_position.trader == trader.key() @ ErrorCode::InvalidAccount,
        constraint = collateral_position.collateral_mint == collateral_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub collateral_position: Account<'info, CollateralPosition>,

    /// Optional rebalance cap PDA for collateral outflows.
    /// CHECK: Validated in handler.
    #[account(mut)]
    pub rebalance_cap: UncheckedAccount<'info>,

    /// CHECK: Recipient configured for trader collateral withdrawals.
    #[account(
        constraint = recipient.key() == trader_state.recipient @ ErrorCode::InvalidAccount
    )]
    pub recipient: UncheckedAccount<'info>,

    /// Market custody ATA paying collateral.
    #[account(
        mut,
        token::mint = collateral_mint,
        token::authority = market_authority_pda,
        token::token_program = collateral_token_program,
        constraint = custody_ata.key() == market.custody_ata @ ErrorCode::InvalidAccount
    )]
    pub custody_ata: InterfaceAccount<'info, TokenAccount>,

    /// Recipient ATA receiving removed collateral.
    #[account(
        init_if_needed,
        payer = authority,
        associated_token::mint = collateral_mint,
        associated_token::authority = recipient,
        associated_token::token_program = collateral_token_program
    )]
    pub recipient_collateral_ata: InterfaceAccount<'info, TokenAccount>,

    /// Token program that owns the collateral mint and accounts.
    #[account(
        constraint = collateral_token_program.key() == market.underlying_token_program @ ErrorCode::InvalidAccount
    )]
    pub collateral_token_program: Interface<'info, TokenInterface>,

    /// Associated token program used to create recipient ATA if needed.
    pub associated_token_program: Program<'info, AssociatedToken>,

    /// System program used when creating accounts.
    pub system_program: Program<'info, System>,

    /// CHECK: instructions sysvar used to verify the Ed25519 request signature.
    #[account(address = instructions::ID @ ErrorCode::InvalidAccount)]
    pub instructions_sysvar: UncheckedAccount<'info>,
}

pub fn remove_collateral(
    ctx: Context<RemoveCollateral>,
    amount: u64,
    nonce: u64,
    deadline: i64,
    signature_instruction_index: u16,
) -> Result<()> {
    require!(amount > 0, ErrorCode::ZeroAmount);
    require!(
        Clock::get()?.unix_timestamp <= deadline,
        ErrorCode::RequestExpired
    );

    validate_trader_authority(
        &ctx.accounts.trader_state,
        &ctx.accounts.trader.key(),
        &ctx.accounts.authority.key(),
    )?;

    require!(
        ctx.accounts.collateral_position.amount >= amount,
        ErrorCode::InsufficientLiquidity
    );
    require!(
        ctx.accounts.custody_ata.amount >= amount,
        ErrorCode::InsufficientLiquidity
    );

    let message = build_remove_collateral_message(RemoveCollateralMessageFields {
        program_id: crate::ID,
        config: ctx.accounts.config.key(),
        signer: ctx.accounts.config.signer,
        nonce,
        deadline,
        trader: ctx.accounts.trader.key(),
        collateral_mint: ctx.accounts.collateral_mint.key(),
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

    apply_rebalance_cap_outflow(
        &ctx.accounts.rebalance_cap.to_account_info(),
        ctx.program_id,
        &ctx.accounts.trader.key(),
        &ctx.accounts.collateral_mint.key(),
        amount,
    )?;

    ctx.accounts.collateral_position.amount = ctx
        .accounts
        .collateral_position
        .amount
        .checked_sub(amount)
        .ok_or(ErrorCode::MathOverflow)?;

    let collateral_mint_key = ctx.accounts.collateral_mint.key();
    let authority_seeds: &[&[u8]] = &[
        MARKET_AUTHORITY_SEED,
        collateral_mint_key.as_ref(),
        &[ctx.accounts.market.authority_bump],
    ];

    transfer_checked(
        CpiContext::new_with_signer(
            ctx.accounts.collateral_token_program.to_account_info(),
            TransferChecked {
                from: ctx.accounts.custody_ata.to_account_info(),
                mint: ctx.accounts.collateral_mint.to_account_info(),
                to: ctx.accounts.recipient_collateral_ata.to_account_info(),
                authority: ctx.accounts.market_authority_pda.to_account_info(),
            },
            &[authority_seeds],
        ),
        amount,
        ctx.accounts.collateral_mint.decimals,
    )?;

    emit!(CollateralRemoved {
        trader: ctx.accounts.trader.key(),
        authority: ctx.accounts.authority.key(),
        recipient: ctx.accounts.recipient.key(),
        collateral_mint: ctx.accounts.collateral_mint.key(),
        amount,
        collateral_balance: ctx.accounts.collateral_position.amount,
    });

    Ok(())
}

struct RemoveCollateralMessageFields {
    program_id: Pubkey,
    config: Pubkey,
    signer: Pubkey,
    nonce: u64,
    deadline: i64,
    trader: Pubkey,
    collateral_mint: Pubkey,
    amount: u64,
    recipient: Pubkey,
}

fn build_remove_collateral_message(fields: RemoveCollateralMessageFields) -> Vec<u8> {
    let mut message = Vec::with_capacity(REMOVE_COLLATERAL_MESSAGE_PREFIX.len() + 32 * 6 + 8 * 3);
    message.extend_from_slice(REMOVE_COLLATERAL_MESSAGE_PREFIX);
    message.extend_from_slice(fields.program_id.as_ref());
    message.extend_from_slice(fields.config.as_ref());
    message.extend_from_slice(fields.signer.as_ref());
    message.extend_from_slice(&fields.nonce.to_le_bytes());
    message.extend_from_slice(&fields.deadline.to_le_bytes());
    message.extend_from_slice(fields.trader.as_ref());
    message.extend_from_slice(fields.collateral_mint.as_ref());
    message.extend_from_slice(&fields.amount.to_le_bytes());
    message.extend_from_slice(fields.recipient.as_ref());
    message
}

#[event]
/// Emitted when collateral is removed for a trader.
pub struct CollateralRemoved {
    /// Trader whose collateral was removed.
    pub trader: Pubkey,
    /// Trader or settler that authorized the removal.
    pub authority: Pubkey,
    /// Recipient receiving collateral.
    pub recipient: Pubkey,
    /// Collateral mint removed.
    pub collateral_mint: Pubkey,
    /// Amount removed.
    pub amount: u64,
    /// Trader collateral balance after removal.
    pub collateral_balance: u64,
}
