use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked},
};

use crate::{
    constants::{CONFIG_SEED, MARKET_AUTHORITY_SEED, MARKET_SEED, RESERVE_SEED},
    error::ErrorCode,
    states::{Config, Market, ReserveBalance},
};

#[derive(Accounts)]
/// Accounts required to withdraw accrued protocol reserve fees.
pub struct WithdrawReserve<'info> {
    /// Authorized reserve fee withdrawer.
    #[account(mut)]
    pub fee_withdrawer: Signer<'info>,

    /// CHECK: Account receiving reserve fees.
    pub recipient: UncheckedAccount<'info>,

    /// Global config PDA. Must not be paused.
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        constraint = config.fee_withdrawer == fee_withdrawer.key() @ ErrorCode::Unauthorized,
        constraint = !config.paused @ ErrorCode::Paused
    )]
    pub config: Account<'info, Config>,

    /// Underlying mint whose reserves are withdrawn.
    #[account(
        constraint = underlying_mint.key() == market.underlying_mint @ ErrorCode::InvalidAccount
    )]
    pub underlying_mint: InterfaceAccount<'info, Mint>,

    /// Market whose custody pays reserve fees.
    #[account(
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

    /// Reserve fee balance for this underlying mint.
    #[account(
        mut,
        seeds = [RESERVE_SEED, underlying_mint.key().as_ref()],
        bump = reserve_balance.bump,
        constraint = reserve_balance.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub reserve_balance: Account<'info, ReserveBalance>,

    /// Market custody ATA paying reserve fees.
    #[account(
        mut,
        token::mint = underlying_mint,
        token::authority = market_authority_pda,
        token::token_program = underlying_token_program,
        constraint = custody_ata.key() == market.custody_ata @ ErrorCode::InvalidAccount
    )]
    pub custody_ata: InterfaceAccount<'info, TokenAccount>,

    /// Recipient ATA receiving reserve fees.
    #[account(
        init_if_needed,
        payer = fee_withdrawer,
        associated_token::mint = underlying_mint,
        associated_token::authority = recipient,
        associated_token::token_program = underlying_token_program
    )]
    pub recipient_underlying_ata: InterfaceAccount<'info, TokenAccount>,

    /// Token program that owns the underlying mint and token accounts.
    #[account(
        constraint = underlying_token_program.key() == market.underlying_token_program @ ErrorCode::InvalidAccount
    )]
    pub underlying_token_program: Interface<'info, TokenInterface>,

    /// Associated token program used to create recipient ATA if needed.
    pub associated_token_program: Program<'info, AssociatedToken>,

    /// System program used when creating accounts.
    pub system_program: Program<'info, System>,
}

pub fn withdraw_reserve(ctx: Context<WithdrawReserve>, amount: u64) -> Result<()> {
    require!(amount > 0, ErrorCode::ZeroAmount);
    require!(
        ctx.accounts.recipient.key() != Pubkey::default(),
        ErrorCode::ZeroAddress
    );
    require!(
        ctx.accounts.reserve_balance.amount >= amount,
        ErrorCode::InsufficientReserveFees
    );
    require!(
        ctx.accounts.custody_ata.amount >= amount,
        ErrorCode::InsufficientLiquidity
    );

    ctx.accounts.reserve_balance.amount = ctx
        .accounts
        .reserve_balance
        .amount
        .checked_sub(amount)
        .ok_or(ErrorCode::MathOverflow)?;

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

    emit!(ReserveWithdrawn {
        underlying_mint: ctx.accounts.underlying_mint.key(),
        fee_withdrawer: ctx.accounts.fee_withdrawer.key(),
        recipient: ctx.accounts.recipient.key(),
        amount,
        reserve_balance: ctx.accounts.reserve_balance.amount,
    });

    Ok(())
}

#[event]
/// Emitted when reserve fees are withdrawn.
pub struct ReserveWithdrawn {
    /// Underlying mint withdrawn.
    pub underlying_mint: Pubkey,
    /// Fee withdrawer that authorized the withdrawal.
    pub fee_withdrawer: Pubkey,
    /// Recipient receiving reserve fees.
    pub recipient: Pubkey,
    /// Amount withdrawn.
    pub amount: u64,
    /// Reserve fee balance after withdrawal.
    pub reserve_balance: u64,
}
