use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{
        mint_to, transfer_checked, Mint, MintTo, TokenAccount, TokenInterface, TransferChecked,
    },
};

use crate::{
    constants::{CONFIG_SEED, MARKET_AUTHORITY_SEED, MARKET_SEED, MINIMUM_SHARE},
    error::ErrorCode,
    states::{Config, Market},
    utils::shares::amount_to_shares,
};

#[derive(Accounts)]
/// Accounts required to deposit underlying assets and mint NLP shares.
pub struct Deposit<'info> {
    /// User depositing underlying assets.
    #[account(mut)]
    pub depositor: Signer<'info>,

    /// CHECK: account receiving minted NLP shares.
    pub recipient: UncheckedAccount<'info>,

    /// Global config PDA. Must not be paused.
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        constraint = !config.paused @ ErrorCode::Paused
    )]
    pub config: Account<'info, Config>,

    /// Underlying mint accepted by this market.
    #[account(
        constraint = underlying_mint.key() == market.underlying_mint @ ErrorCode::InvalidAccount
    )]
    pub underlying_mint: InterfaceAccount<'info, Mint>,

    /// Market PDA receiving this deposit.
    #[account(
        mut,
        seeds = [MARKET_SEED, underlying_mint.key().as_ref()],
        bump = market.bump,
        constraint = !market.deposit_paused @ ErrorCode::DepositPaused
    )]
    pub market: Account<'info, Market>,

    /// CHECK: market authority PDA controls custody and NLP minting.
    #[account(
        seeds = [MARKET_AUTHORITY_SEED, underlying_mint.key().as_ref()],
        bump = market.authority_bump,
        constraint = market_authority_pda.key() == market.market_authority_pda @ ErrorCode::InvalidAccount
    )]
    pub market_authority_pda: UncheckedAccount<'info>,

    /// User token account paying underlying assets.
    #[account(
        mut,
        token::mint = underlying_mint,
        token::authority = depositor,
        token::token_program = underlying_token_program
    )]
    pub depositor_underlying_ata: InterfaceAccount<'info, TokenAccount>,

    /// Market custody ATA receiving underlying assets.
    #[account(
        mut,
        token::mint = underlying_mint,
        token::authority = market_authority_pda,
        token::token_program = underlying_token_program,
        constraint = custody_ata.key() == market.custody_ata @ ErrorCode::InvalidAccount
    )]
    pub custody_ata: InterfaceAccount<'info, TokenAccount>,

    /// NLP mint issuing shares for this market.
    #[account(
        mut,
        constraint = nlp_mint.key() == market.nlp_mint @ ErrorCode::InvalidAccount
    )]
    pub nlp_mint: InterfaceAccount<'info, Mint>,

    /// Recipient NLP ATA receiving minted shares.
    #[account(
        init_if_needed,
        payer = depositor,
        associated_token::mint = nlp_mint,
        associated_token::authority = recipient,
        associated_token::token_program = nlp_token_program
    )]
    pub recipient_nlp_ata: InterfaceAccount<'info, TokenAccount>,

    /// Program-controlled ATA receiving permanently locked first-deposit shares.
    #[account(
        mut,
        token::mint = nlp_mint,
        token::authority = market_authority_pda,
        token::token_program = nlp_token_program,
        constraint = locked_nlp_ata.key() == market.locked_nlp_ata @ ErrorCode::InvalidAccount
    )]
    pub locked_nlp_ata: InterfaceAccount<'info, TokenAccount>,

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

    /// Associated token program used to create the user's NLP ATA if needed.
    pub associated_token_program: Program<'info, AssociatedToken>,

    /// System program used when creating the user's NLP ATA.
    pub system_program: Program<'info, System>,
}

pub fn deposit(ctx: Context<Deposit>, to: Pubkey, amount: u64) -> Result<()> {
    require!(to != Pubkey::default(), ErrorCode::ZeroAddress);
    require!(
        ctx.accounts.recipient.key() == to,
        ErrorCode::InvalidAccount
    );

    process_deposit(
        ProcessDepositAccounts {
            depositor: ctx.accounts.depositor.to_account_info(),
            recipient: to,
            market: &mut ctx.accounts.market,
            market_authority_pda: ctx.accounts.market_authority_pda.to_account_info(),
            depositor_underlying_ata: ctx.accounts.depositor_underlying_ata.to_account_info(),
            custody_ata: ctx.accounts.custody_ata.to_account_info(),
            nlp_mint: ctx.accounts.nlp_mint.to_account_info(),
            recipient_nlp_ata: ctx.accounts.recipient_nlp_ata.to_account_info(),
            locked_nlp_ata: ctx.accounts.locked_nlp_ata.to_account_info(),
            underlying_mint: ctx.accounts.underlying_mint.to_account_info(),
            underlying_decimals: ctx.accounts.underlying_mint.decimals,
            underlying_token_program: ctx.accounts.underlying_token_program.to_account_info(),
            nlp_token_program: ctx.accounts.nlp_token_program.to_account_info(),
        },
        amount,
    )
}

/// Generic accounts used by deposit-style instructions.
pub(crate) struct ProcessDepositAccounts<'a, 'info> {
    /// Signer whose underlying token account pays the deposit.
    pub depositor: AccountInfo<'info>,
    /// Account receiving newly minted NLP shares.
    pub recipient: Pubkey,
    /// Market receiving the deposit.
    pub market: &'a mut Account<'info, Market>,
    /// Market authority PDA used as NLP mint authority.
    pub market_authority_pda: AccountInfo<'info>,
    /// Token account paying underlying assets.
    pub depositor_underlying_ata: AccountInfo<'info>,
    /// Market custody ATA receiving underlying assets.
    pub custody_ata: AccountInfo<'info>,
    /// NLP mint issuing shares.
    pub nlp_mint: AccountInfo<'info>,
    /// Token account receiving minted NLP shares.
    pub recipient_nlp_ata: AccountInfo<'info>,
    /// Program-controlled ATA receiving permanently locked initial NLP shares.
    pub locked_nlp_ata: AccountInfo<'info>,
    /// Underlying mint account.
    pub underlying_mint: AccountInfo<'info>,
    /// Underlying mint decimals.
    pub underlying_decimals: u8,
    /// Token program for underlying transfers.
    pub underlying_token_program: AccountInfo<'info>,
    /// Token program for NLP minting.
    pub nlp_token_program: AccountInfo<'info>,
}

pub(crate) fn process_deposit(accounts: ProcessDepositAccounts<'_, '_>, amount: u64) -> Result<()> {
    require!(amount > 0, ErrorCode::ZeroAmount);
    require!(
        accounts.market.min_deposit == 0 || amount >= accounts.market.min_deposit,
        ErrorCode::BelowMinimumDeposit
    );

    let is_initial_deposit = accounts.market.total_shares == 0;
    let shares = if is_initial_deposit {
        amount
            .checked_sub(MINIMUM_SHARE)
            .ok_or(ErrorCode::ZeroShares)?
    } else {
        amount_to_shares(
            amount,
            accounts.market.accounting_assets,
            accounts.market.total_shares,
        )?
    };
    require!(shares > 0, ErrorCode::ZeroShares);

    transfer_checked(
        CpiContext::new(
            accounts.underlying_token_program.clone(),
            TransferChecked {
                from: accounts.depositor_underlying_ata.clone(),
                mint: accounts.underlying_mint.clone(),
                to: accounts.custody_ata.clone(),
                authority: accounts.depositor.clone(),
            },
        ),
        amount,
        accounts.underlying_decimals,
    )?;

    let underlying_mint_key = accounts.market.underlying_mint;
    let authority_seeds: &[&[u8]] = &[
        MARKET_AUTHORITY_SEED,
        underlying_mint_key.as_ref(),
        &[accounts.market.authority_bump],
    ];

    mint_to(
        CpiContext::new_with_signer(
            accounts.nlp_token_program.clone(),
            MintTo {
                mint: accounts.nlp_mint.clone(),
                to: accounts.recipient_nlp_ata.clone(),
                authority: accounts.market_authority_pda.clone(),
            },
            &[authority_seeds],
        ),
        shares,
    )?;

    if is_initial_deposit {
        mint_to(
            CpiContext::new_with_signer(
                accounts.nlp_token_program.clone(),
                MintTo {
                    mint: accounts.nlp_mint.clone(),
                    to: accounts.locked_nlp_ata.clone(),
                    authority: accounts.market_authority_pda.clone(),
                },
                &[authority_seeds],
            ),
            MINIMUM_SHARE,
        )?;
    }

    accounts.market.accounting_assets = accounts
        .market
        .accounting_assets
        .checked_add(amount)
        .ok_or(ErrorCode::MathOverflow)?;
    accounts.market.total_shares = accounts
        .market
        .total_shares
        .checked_add(if is_initial_deposit { amount } else { shares })
        .ok_or(ErrorCode::MathOverflow)?;

    emit!(Deposited {
        market: accounts.market.key(),
        depositor: accounts.depositor.key(),
        recipient: accounts.recipient,
        underlying_mint: accounts.market.underlying_mint,
        nlp_mint: accounts.market.nlp_mint,
        amount,
        shares,
        accounting_assets: accounts.market.accounting_assets,
        total_shares: accounts.market.total_shares,
    });

    Ok(())
}

#[event]
/// Emitted when a user deposits underlying assets and receives NLP shares.
pub struct Deposited {
    /// Market PDA receiving the deposit.
    pub market: Pubkey,

    /// User who deposited underlying assets.
    pub depositor: Pubkey,

    /// Account receiving newly minted NLP shares.
    pub recipient: Pubkey,

    /// Underlying mint deposited into the market.
    pub underlying_mint: Pubkey,

    /// NLP mint used to issue shares.
    pub nlp_mint: Pubkey,

    /// Amount of underlying assets deposited.
    pub amount: u64,

    /// Amount of NLP shares minted.
    pub shares: u64,

    /// Market accounting assets after the deposit.
    pub accounting_assets: u64,

    /// Market total shares after the deposit.
    pub total_shares: u64,
}
