use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{Mint, TokenAccount, TokenInterface},
};

use crate::{
    constants::{CONFIG_SEED, DEFAULT_REDEEM_DELAY_SECONDS, MARKET_AUTHORITY_SEED, MARKET_SEED},
    error::ErrorCode,
    states::{Config, Market},
};

#[derive(Accounts)]
/// Accounts required to initialize a market for one underlying mint.
pub struct InitializeMarket<'info> {
    /// Protocol admin and payer for new market accounts.
    #[account(mut)]
    pub admin: Signer<'info>,

    /// Global config PDA. Must not be paused.
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = admin @ ErrorCode::Unauthorized,
        constraint = !config.paused @ ErrorCode::Paused
    )]
    pub config: Account<'info, Config>,

    /// Underlying mint accepted by this market.
    pub underlying_mint: InterfaceAccount<'info, Mint>,

    /// Market PDA derived from the underlying mint.
    #[account(
        init,
        payer = admin,
        space = Market::LEN,
        seeds = [MARKET_SEED, underlying_mint.key().as_ref()],
        bump
    )]
    pub market: Account<'info, Market>,

    /// CHECK: PDA authority for this market. It only signs through program seeds.
    #[account(
        seeds = [MARKET_AUTHORITY_SEED, underlying_mint.key().as_ref()],
        bump
    )]
    pub market_authority_pda: UncheckedAccount<'info>,

    /// NLP share mint created for this market.
    #[account(
        init,
        payer = admin,
        mint::decimals = underlying_mint.decimals,
        mint::authority = market_authority_pda,
        mint::freeze_authority = market_authority_pda,
        mint::token_program = token_program
    )]
    pub nlp_mint: InterfaceAccount<'info, Mint>,

    /// Custody ATA for deposited underlying assets.
    #[account(
        init,
        payer = admin,
        associated_token::mint = underlying_mint,
        associated_token::authority = market_authority_pda,
        associated_token::token_program = underlying_token_program
    )]
    pub custody_ata: InterfaceAccount<'info, TokenAccount>,

    /// Program-controlled ATA that permanently holds locked initial NLP shares.
    #[account(
        init,
        payer = admin,
        associated_token::mint = nlp_mint,
        associated_token::authority = market_authority_pda,
        associated_token::token_program = token_program
    )]
    pub locked_nlp_ata: InterfaceAccount<'info, TokenAccount>,

    /// Token program used for the NLP mint.
    pub token_program: Interface<'info, TokenInterface>,

    /// Token program that owns the underlying mint and custody account.
    pub underlying_token_program: Interface<'info, TokenInterface>,

    /// Associated token program used to create custody.
    pub associated_token_program: Program<'info, AssociatedToken>,

    /// System program used to create accounts.
    pub system_program: Program<'info, System>,
}

pub fn initialize(ctx: Context<InitializeMarket>) -> Result<()> {
    let market = &mut ctx.accounts.market;

    market.underlying_mint = ctx.accounts.underlying_mint.key();
    market.underlying_token_program = ctx.accounts.underlying_token_program.key();
    market.market_authority_pda = ctx.accounts.market_authority_pda.key();
    market.nlp_mint = ctx.accounts.nlp_mint.key();
    market.nlp_token_program = ctx.accounts.token_program.key();
    market.custody_ata = ctx.accounts.custody_ata.key();
    market.locked_nlp_ata = ctx.accounts.locked_nlp_ata.key();
    market.accounting_assets = 0;
    market.total_shares = 0;
    market.min_deposit = 0;
    market.deposit_paused = false;
    market.redeem_paused = false;
    market.redeem_delay_seconds = DEFAULT_REDEEM_DELAY_SECONDS;
    market.instant_redeem_enabled = true;
    market.instant_redeem_fee_bips = 0;
    market.bump = ctx.bumps.market;
    market.authority_bump = ctx.bumps.market_authority_pda;

    emit!(MarketInitialized {
        market: market.key(),
        underlying_mint: market.underlying_mint,
        market_authority_pda: market.market_authority_pda,
        nlp_mint: market.nlp_mint,
        custody_ata: market.custody_ata,
        locked_nlp_ata: market.locked_nlp_ata,
    });

    Ok(())
}

#[event]
/// Emitted when a market and its NLP mint are initialized.
pub struct MarketInitialized {
    /// New market PDA.
    pub market: Pubkey,

    /// Underlying mint accepted by the market.
    pub underlying_mint: Pubkey,

    /// PDA authority controlling the market's token accounts.
    pub market_authority_pda: Pubkey,

    /// NLP share mint for the market.
    pub nlp_mint: Pubkey,

    /// Custody ATA holding underlying assets.
    pub custody_ata: Pubkey,

    /// Program-controlled ATA holding locked initial NLP shares.
    pub locked_nlp_ata: Pubkey,
}
