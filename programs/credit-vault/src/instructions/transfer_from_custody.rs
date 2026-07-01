use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked},
};

use crate::{
    constants::{CONFIG_SEED, CREDIT_POOL_SEED, MARKET_AUTHORITY_SEED, MARKET_SEED},
    error::ErrorCode,
    states::{Config, CreditPoolConfig, Market},
};

#[derive(Accounts)]
/// Accounts required for a whitelisted credit pool to transfer underlying from custody.
pub struct TransferFromCustody<'info> {
    /// Whitelisted credit pool invoking this transfer.
    #[account(mut)]
    pub credit_pool: Signer<'info>,

    /// Global config PDA. Must not be paused.
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        constraint = !config.paused @ ErrorCode::Paused
    )]
    pub config: Account<'info, Config>,

    /// Credit pool whitelist config for the caller.
    #[account(
        seeds = [CREDIT_POOL_SEED, credit_pool.key().as_ref()],
        bump = credit_pool_config.bump,
        constraint = credit_pool_config.pool == credit_pool.key() @ ErrorCode::InvalidAccount,
        constraint = credit_pool_config.enabled @ ErrorCode::OnlyCreditPool
    )]
    pub credit_pool_config: Account<'info, CreditPoolConfig>,

    /// Underlying mint being transferred from custody.
    #[account(
        constraint = underlying_mint.key() == market.underlying_mint @ ErrorCode::InvalidAccount
    )]
    pub underlying_mint: InterfaceAccount<'info, Mint>,

    /// Market whose custody backs this transfer.
    #[account(
        seeds = [MARKET_SEED, underlying_mint.key().as_ref()],
        bump = market.bump
    )]
    pub market: Account<'info, Market>,

    /// CHECK: market authority PDA signs custody transfers.
    #[account(
        seeds = [MARKET_AUTHORITY_SEED, underlying_mint.key().as_ref()],
        bump = market.authority_bump,
        constraint = market_authority_pda.key() == market.market_authority_pda @ ErrorCode::InvalidAccount
    )]
    pub market_authority_pda: UncheckedAccount<'info>,

    /// Market custody ATA paying underlying assets.
    #[account(
        mut,
        token::mint = underlying_mint,
        token::authority = market_authority_pda,
        token::token_program = underlying_token_program,
        constraint = custody_ata.key() == market.custody_ata @ ErrorCode::InvalidAccount
    )]
    pub custody_ata: InterfaceAccount<'info, TokenAccount>,

    /// CHECK: Recipient receiving transferred underlying assets.
    pub recipient: UncheckedAccount<'info>,

    /// Recipient ATA receiving transferred underlying assets.
    #[account(
        init_if_needed,
        payer = credit_pool,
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

    /// Associated token program used to create the recipient ATA if needed.
    pub associated_token_program: Program<'info, AssociatedToken>,

    /// System program used when creating the recipient ATA.
    pub system_program: Program<'info, System>,
}

pub fn transfer_from_custody(ctx: Context<TransferFromCustody>, amount: u64) -> Result<()> {
    require!(amount > 0, ErrorCode::ZeroAmount);
    require!(
        ctx.accounts.recipient.key() != Pubkey::default(),
        ErrorCode::ZeroAddress
    );
    require!(
        ctx.accounts.custody_ata.amount >= amount,
        ErrorCode::InsufficientLiquidity
    );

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

    emit!(TransferredFromCustody {
        credit_pool: ctx.accounts.credit_pool.key(),
        market: ctx.accounts.market.key(),
        underlying_mint: ctx.accounts.market.underlying_mint,
        recipient: ctx.accounts.recipient.key(),
        amount,
    });

    Ok(())
}

#[event]
/// Emitted when a whitelisted credit pool transfers underlying from market custody.
pub struct TransferredFromCustody {
    /// Credit pool that invoked the transfer.
    pub credit_pool: Pubkey,
    /// Market whose custody funded the transfer.
    pub market: Pubkey,
    /// Underlying mint transferred from custody.
    pub underlying_mint: Pubkey,
    /// Recipient receiving the underlying assets.
    pub recipient: Pubkey,
    /// Amount transferred from custody.
    pub amount: u64,
}
