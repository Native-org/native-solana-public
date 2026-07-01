use anchor_lang::prelude::*;
use anchor_spl::token_interface::{burn, Burn, Mint, TokenAccount, TokenInterface};

use crate::{
    constants::{CONFIG_SEED, MARKET_SEED, REDEEM_REQUEST_SEED},
    error::ErrorCode,
    states::{Config, Market, RedeemRequest},
    utils::shares::shares_to_amount,
};

#[derive(Accounts)]
/// Accounts required to request a delayed redeem.
pub struct RequestRedeem<'info> {
    /// Owner requesting a delayed redeem.
    #[account(mut)]
    pub owner: Signer<'info>,

    /// CHECK: account receiving underlying assets when this request is claimed.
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

    /// Market PDA whose shares are being redeemed.
    #[account(
        mut,
        seeds = [MARKET_SEED, underlying_mint.key().as_ref()],
        bump = market.bump,
        constraint = !market.redeem_paused @ ErrorCode::RedeemPaused
    )]
    pub market: Account<'info, Market>,

    /// Pending redeem request PDA. One owner can have one pending request per market.
    #[account(
        init,
        payer = owner,
        space = RedeemRequest::LEN,
        seeds = [REDEEM_REQUEST_SEED, owner.key().as_ref(), market.key().as_ref()],
        bump
    )]
    pub redeem_request: Account<'info, RedeemRequest>,

    /// NLP mint whose shares are burned.
    #[account(
        mut,
        constraint = nlp_mint.key() == market.nlp_mint @ ErrorCode::InvalidAccount
    )]
    pub nlp_mint: InterfaceAccount<'info, Mint>,

    /// Owner NLP ATA paying shares to burn.
    #[account(
        mut,
        token::mint = nlp_mint,
        token::authority = owner,
        token::token_program = nlp_token_program
    )]
    pub owner_nlp_ata: InterfaceAccount<'info, TokenAccount>,

    /// Token program that owns the NLP mint.
    #[account(
        constraint = nlp_token_program.key() == market.nlp_token_program @ ErrorCode::InvalidAccount
    )]
    pub nlp_token_program: Interface<'info, TokenInterface>,

    /// System program used to create the redeem request.
    pub system_program: Program<'info, System>,
}

pub fn request_redeem(ctx: Context<RequestRedeem>, to: Pubkey, shares: u64) -> Result<()> {
    require!(to != Pubkey::default(), ErrorCode::ZeroAddress);
    require!(
        ctx.accounts.recipient.key() == to,
        ErrorCode::InvalidAccount
    );
    require!(shares > 0, ErrorCode::ZeroAmount);

    let amount = shares_to_amount(
        shares,
        ctx.accounts.market.accounting_assets,
        ctx.accounts.market.total_shares,
    )?;
    require!(amount > 0, ErrorCode::ZeroRedeemAmount);
    require!(
        ctx.accounts.market.accounting_assets >= amount
            && ctx.accounts.market.total_shares >= shares,
        ErrorCode::InsufficientLiquidity
    );

    burn(
        CpiContext::new(
            ctx.accounts.nlp_token_program.to_account_info(),
            Burn {
                mint: ctx.accounts.nlp_mint.to_account_info(),
                from: ctx.accounts.owner_nlp_ata.to_account_info(),
                authority: ctx.accounts.owner.to_account_info(),
            },
        ),
        shares,
    )?;

    let market = &mut ctx.accounts.market;
    market.accounting_assets = market
        .accounting_assets
        .checked_sub(amount)
        .ok_or(ErrorCode::MathOverflow)?;
    market.total_shares = market
        .total_shares
        .checked_sub(shares)
        .ok_or(ErrorCode::MathOverflow)?;

    let now = Clock::get()?.unix_timestamp;
    let unlock_timestamp = now
        .checked_add(market.redeem_delay_seconds)
        .ok_or(ErrorCode::MathOverflow)?;

    let redeem_request = &mut ctx.accounts.redeem_request;
    redeem_request.owner = ctx.accounts.owner.key();
    redeem_request.recipient = to;
    redeem_request.market = market.key();
    redeem_request.underlying_mint = market.underlying_mint;
    redeem_request.nlp_mint = market.nlp_mint;
    redeem_request.shares = shares;
    redeem_request.underlying_amount = amount;
    redeem_request.unlock_timestamp = unlock_timestamp;
    redeem_request.bump = ctx.bumps.redeem_request;

    emit!(RedeemRequested {
        owner: ctx.accounts.owner.key(),
        recipient: to,
        market: market.key(),
        underlying_mint: market.underlying_mint,
        nlp_mint: market.nlp_mint,
        shares,
        underlying_amount: amount,
        unlock_timestamp,
        accounting_assets: market.accounting_assets,
        total_shares: market.total_shares,
    });

    Ok(())
}

#[event]
/// Emitted when a user burns shares and creates a delayed redeem request.
pub struct RedeemRequested {
    /// Owner who created the request.
    pub owner: Pubkey,
    /// Account receiving underlying assets when the request is claimed.
    pub recipient: Pubkey,
    /// Market whose custody will fund execution.
    pub market: Pubkey,
    /// Underlying mint paid out by the request.
    pub underlying_mint: Pubkey,
    /// NLP mint burned by the request.
    pub nlp_mint: Pubkey,
    /// Shares burned.
    pub shares: u64,
    /// Underlying amount locked at request-time exchange rate.
    pub underlying_amount: u64,
    /// Unix timestamp after which execution is allowed.
    pub unlock_timestamp: i64,
    /// Market accounting assets after request.
    pub accounting_assets: u64,
    /// Market total shares after request.
    pub total_shares: u64,
}
