use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{
        burn, transfer_checked, Burn, Mint, TokenAccount, TokenInterface, TransferChecked,
    },
};

use crate::{
    constants::{BPS_DENOMINATOR, CONFIG_SEED, MARKET_AUTHORITY_SEED, MARKET_SEED},
    error::ErrorCode,
    states::{Config, Market},
    utils::shares::shares_to_amount,
};

#[derive(Accounts)]
/// Accounts required to burn NLP shares and instantly redeem underlying assets.
pub struct InstantRedeem<'info> {
    /// User redeeming NLP shares.
    #[account(mut)]
    pub redeemer: Signer<'info>,

    /// CHECK: account receiving redeemed underlying assets.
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
        mut,
        seeds = [MARKET_SEED, underlying_mint.key().as_ref()],
        bump = market.bump,
        constraint = !market.redeem_paused @ ErrorCode::RedeemPaused,
        constraint = market.instant_redeem_enabled @ ErrorCode::InstantRedeemDisabled
    )]
    pub market: Account<'info, Market>,

    /// CHECK: market authority PDA controls custody transfers.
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

    /// Recipient token account receiving underlying assets.
    #[account(
        init_if_needed,
        payer = redeemer,
        associated_token::mint = underlying_mint,
        associated_token::authority = recipient,
        associated_token::token_program = underlying_token_program
    )]
    pub recipient_underlying_ata: InterfaceAccount<'info, TokenAccount>,

    /// CHECK: Instant redeem fee recipient configured on global config.
    #[account(
        constraint = fee_recipient.key() == config.fee_recipient @ ErrorCode::InvalidAccount
    )]
    pub fee_recipient: UncheckedAccount<'info>,

    /// Fee recipient ATA receiving instant redeem fees.
    #[account(
        init_if_needed,
        payer = redeemer,
        associated_token::mint = underlying_mint,
        associated_token::authority = fee_recipient,
        associated_token::token_program = underlying_token_program
    )]
    pub fee_recipient_underlying_ata: InterfaceAccount<'info, TokenAccount>,

    /// NLP mint whose shares are burned.
    #[account(
        mut,
        constraint = nlp_mint.key() == market.nlp_mint @ ErrorCode::InvalidAccount
    )]
    pub nlp_mint: InterfaceAccount<'info, Mint>,

    /// User NLP ATA paying shares to burn.
    #[account(
        mut,
        token::mint = nlp_mint,
        token::authority = redeemer,
        token::token_program = nlp_token_program
    )]
    pub redeemer_nlp_ata: InterfaceAccount<'info, TokenAccount>,

    /// Token program that owns the underlying mint and custody account.
    #[account(
        constraint = underlying_token_program.key() == market.underlying_token_program @ ErrorCode::InvalidAccount
    )]
    pub underlying_token_program: Interface<'info, TokenInterface>,

    /// Token program that owns the NLP mint.
    #[account(
        constraint = nlp_token_program.key() == market.nlp_token_program @ ErrorCode::InvalidAccount
    )]
    pub nlp_token_program: Interface<'info, TokenInterface>,

    /// Associated token program used to create the user's underlying ATA if needed.
    pub associated_token_program: Program<'info, AssociatedToken>,

    /// System program used when creating the user's underlying ATA.
    pub system_program: Program<'info, System>,
}

pub fn instant_redeem(ctx: Context<InstantRedeem>, to: Pubkey, shares: u64) -> Result<()> {
    require!(to != Pubkey::default(), ErrorCode::ZeroAddress);
    require!(
        ctx.accounts.recipient.key() == to,
        ErrorCode::InvalidAccount
    );
    require!(shares > 0, ErrorCode::ZeroAmount);

    let gross_amount = shares_to_amount(
        shares,
        ctx.accounts.market.accounting_assets,
        ctx.accounts.market.total_shares,
    )?;
    require!(gross_amount > 0, ErrorCode::ZeroRedeemAmount);

    let fee_bips = ctx.accounts.market.instant_redeem_fee_bips;
    let fee_amount = ((gross_amount as u128)
        .checked_mul(fee_bips as u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(BPS_DENOMINATOR)
        .ok_or(ErrorCode::MathOverflow)?) as u64;
    let net_amount = gross_amount
        .checked_sub(fee_amount)
        .ok_or(ErrorCode::MathOverflow)?;

    require!(
        ctx.accounts.market.accounting_assets >= gross_amount
            && ctx.accounts.market.total_shares >= shares
            && ctx.accounts.custody_ata.amount >= gross_amount,
        ErrorCode::InsufficientLiquidity
    );

    burn(
        CpiContext::new(
            ctx.accounts.nlp_token_program.to_account_info(),
            Burn {
                mint: ctx.accounts.nlp_mint.to_account_info(),
                from: ctx.accounts.redeemer_nlp_ata.to_account_info(),
                authority: ctx.accounts.redeemer.to_account_info(),
            },
        ),
        shares,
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
        net_amount,
        ctx.accounts.underlying_mint.decimals,
    )?;

    if fee_amount > 0 {
        transfer_checked(
            CpiContext::new_with_signer(
                ctx.accounts.underlying_token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.custody_ata.to_account_info(),
                    mint: ctx.accounts.underlying_mint.to_account_info(),
                    to: ctx.accounts.fee_recipient_underlying_ata.to_account_info(),
                    authority: ctx.accounts.market_authority_pda.to_account_info(),
                },
                &[authority_seeds],
            ),
            fee_amount,
            ctx.accounts.underlying_mint.decimals,
        )?;

        emit!(InstantRedeemFeeCollected {
            redeemer: ctx.accounts.redeemer.key(),
            fee_recipient: ctx.accounts.fee_recipient.key(),
            underlying_mint: ctx.accounts.market.underlying_mint,
            fee_amount,
        });
    }

    let market = &mut ctx.accounts.market;
    market.accounting_assets = market
        .accounting_assets
        .checked_sub(gross_amount)
        .ok_or(ErrorCode::MathOverflow)?;
    market.total_shares = market
        .total_shares
        .checked_sub(shares)
        .ok_or(ErrorCode::MathOverflow)?;

    emit!(InstantRedeemed {
        market: market.key(),
        redeemer: ctx.accounts.redeemer.key(),
        recipient: ctx.accounts.recipient.key(),
        fee_recipient: ctx.accounts.fee_recipient.key(),
        underlying_mint: market.underlying_mint,
        nlp_mint: market.nlp_mint,
        gross_amount,
        net_amount,
        fee_amount,
        shares,
        accounting_assets: market.accounting_assets,
        total_shares: market.total_shares,
    });

    Ok(())
}

#[event]
/// Emitted when a user burns NLP shares and instantly redeems underlying assets.
pub struct InstantRedeemed {
    /// Market PDA funding the redemption.
    pub market: Pubkey,

    /// User who redeemed NLP shares.
    pub redeemer: Pubkey,

    /// Account receiving redeemed underlying assets.
    pub recipient: Pubkey,

    /// Recipient receiving any instant redeem fee.
    pub fee_recipient: Pubkey,

    /// Underlying mint returned by the market.
    pub underlying_mint: Pubkey,

    /// NLP mint whose shares were burned.
    pub nlp_mint: Pubkey,

    /// Gross amount of underlying assets redeemed before fee.
    pub gross_amount: u64,

    /// Net amount of underlying assets sent to the redeemer.
    pub net_amount: u64,

    /// Fee amount sent to the fee recipient.
    pub fee_amount: u64,

    /// Amount of NLP shares burned.
    pub shares: u64,

    /// Market accounting assets after the redemption.
    pub accounting_assets: u64,

    /// Market total shares after the redemption.
    pub total_shares: u64,
}

#[event]
/// Emitted when an instant redeem fee is collected.
pub struct InstantRedeemFeeCollected {
    /// User who paid the fee.
    pub redeemer: Pubkey,
    /// Account receiving the fee.
    pub fee_recipient: Pubkey,
    /// Underlying mint paid as fee.
    pub underlying_mint: Pubkey,
    /// Fee amount transferred.
    pub fee_amount: u64,
}
