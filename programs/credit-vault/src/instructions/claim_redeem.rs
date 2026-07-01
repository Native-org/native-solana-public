use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked},
};

use crate::{
    constants::{CONFIG_SEED, MARKET_AUTHORITY_SEED, MARKET_SEED, REDEEM_REQUEST_SEED},
    error::ErrorCode,
    states::{Config, Market, RedeemRequest},
};

#[derive(Accounts)]
/// Accounts required to claim an unlocked delayed redeem request.
pub struct ClaimRedeem<'info> {
    /// Owner claiming their delayed redeem request.
    #[account(mut)]
    pub owner: Signer<'info>,

    /// CHECK: recipient recorded in the redeem request.
    #[account(
        constraint = recipient.key() == redeem_request.recipient @ ErrorCode::InvalidAccount
    )]
    pub recipient: UncheckedAccount<'info>,

    /// Global config PDA. Must not be paused.
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        constraint = !config.paused @ ErrorCode::Paused
    )]
    pub config: Account<'info, Config>,

    /// Underlying mint returned by this market.
    #[account(
        constraint = underlying_mint.key() == market.underlying_mint @ ErrorCode::InvalidAccount
    )]
    pub underlying_mint: InterfaceAccount<'info, Mint>,

    /// Market PDA funding this redemption.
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

    /// Delayed redeem request being claimed and closed.
    #[account(
        mut,
        close = owner,
        seeds = [REDEEM_REQUEST_SEED, owner.key().as_ref(), market.key().as_ref()],
        bump = redeem_request.bump,
        constraint = redeem_request.owner == owner.key() @ ErrorCode::InvalidAccount,
        constraint = redeem_request.market == market.key() @ ErrorCode::InvalidAccount,
        constraint = redeem_request.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount,
        constraint = redeem_request.nlp_mint == market.nlp_mint @ ErrorCode::InvalidAccount
    )]
    pub redeem_request: Account<'info, RedeemRequest>,

    /// Market custody ATA paying underlying assets.
    #[account(
        mut,
        token::mint = underlying_mint,
        token::authority = market_authority_pda,
        token::token_program = underlying_token_program,
        constraint = custody_ata.key() == market.custody_ata @ ErrorCode::InvalidAccount
    )]
    pub custody_ata: InterfaceAccount<'info, TokenAccount>,

    /// Recipient token account receiving underlying assets.
    #[account(
        init_if_needed,
        payer = owner,
        associated_token::mint = underlying_mint,
        associated_token::authority = recipient,
        associated_token::token_program = underlying_token_program
    )]
    pub recipient_underlying_ata: InterfaceAccount<'info, TokenAccount>,

    /// Token program that owns the underlying mint and custody account.
    #[account(
        constraint = underlying_token_program.key() == market.underlying_token_program @ ErrorCode::InvalidAccount
    )]
    pub underlying_token_program: Interface<'info, TokenInterface>,

    /// Associated token program used to create the owner's underlying ATA if needed.
    pub associated_token_program: Program<'info, AssociatedToken>,

    /// System program used when creating the owner's underlying ATA.
    pub system_program: Program<'info, System>,
}

pub fn claim_redeem(ctx: Context<ClaimRedeem>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    require!(
        now >= ctx.accounts.redeem_request.unlock_timestamp,
        ErrorCode::RedeemRequestNotReady
    );

    let amount = ctx.accounts.redeem_request.underlying_amount;
    require!(amount > 0, ErrorCode::ZeroAmount);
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

    emit!(RedeemClaimed {
        owner: ctx.accounts.owner.key(),
        recipient: ctx.accounts.recipient.key(),
        market: ctx.accounts.market.key(),
        underlying_mint: ctx.accounts.market.underlying_mint,
        nlp_mint: ctx.accounts.market.nlp_mint,
        shares: ctx.accounts.redeem_request.shares,
        underlying_amount: amount,
    });

    Ok(())
}

#[event]
/// Emitted when an unlocked delayed redeem request is claimed.
pub struct RedeemClaimed {
    /// Owner who created and claimed the request.
    pub owner: Pubkey,
    /// Account receiving underlying assets.
    pub recipient: Pubkey,
    /// Market whose custody funded the claim.
    pub market: Pubkey,
    /// Underlying mint paid out.
    pub underlying_mint: Pubkey,
    /// NLP mint burned by the request.
    pub nlp_mint: Pubkey,
    /// Shares burned when the request was created.
    pub shares: u64,
    /// Underlying amount paid to the owner.
    pub underlying_amount: u64,
}
