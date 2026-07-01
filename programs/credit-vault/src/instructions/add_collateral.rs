use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked},
};

use crate::{
    constants::{
        COLLATERAL_SEED, CONFIG_SEED, MARKET_AUTHORITY_SEED, MARKET_SEED, TRADER_STATE_SEED,
    },
    error::ErrorCode,
    states::{CollateralPosition, Config, Market, TraderState},
};

#[derive(Accounts)]
/// Accounts required to add collateral for an enabled trader.
pub struct AddCollateral<'info> {
    /// Account paying collateral into custody.
    #[account(mut)]
    pub payer: Signer<'info>,

    /// CHECK: Trader receiving the collateral credit.
    pub trader: UncheckedAccount<'info>,

    /// Global config PDA. Must not be paused.
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        constraint = !config.paused @ ErrorCode::Paused
    )]
    pub config: Account<'info, Config>,

    /// Trader permission config. Trader must be enabled.
    #[account(
        seeds = [TRADER_STATE_SEED, trader.key().as_ref()],
        bump = trader_state.bump,
        constraint = trader_state.trader == trader.key() @ ErrorCode::InvalidAccount,
        constraint = trader_state.enabled @ ErrorCode::NotTrader
    )]
    pub trader_state: Account<'info, TraderState>,

    /// Collateral mint. For v1 this must be a listed market underlying mint.
    #[account(
        constraint = collateral_mint.key() == market.underlying_mint @ ErrorCode::InvalidAccount
    )]
    pub collateral_mint: InterfaceAccount<'info, Mint>,

    /// Market whose custody receives this collateral.
    #[account(
        seeds = [MARKET_SEED, collateral_mint.key().as_ref()],
        bump = market.bump
    )]
    pub market: Account<'info, Market>,

    /// CHECK: market authority PDA controls custody.
    #[account(
        seeds = [MARKET_AUTHORITY_SEED, collateral_mint.key().as_ref()],
        bump = market.authority_bump,
        constraint = market_authority_pda.key() == market.market_authority_pda @ ErrorCode::InvalidAccount
    )]
    pub market_authority_pda: UncheckedAccount<'info>,

    /// Trader collateral balance PDA.
    #[account(
        init_if_needed,
        payer = payer,
        space = CollateralPosition::LEN,
        seeds = [COLLATERAL_SEED, trader.key().as_ref(), collateral_mint.key().as_ref()],
        bump,
        constraint = collateral_position.trader == Pubkey::default()
            || collateral_position.trader == trader.key() @ ErrorCode::InvalidAccount,
        constraint = collateral_position.collateral_mint == Pubkey::default()
            || collateral_position.collateral_mint == collateral_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub collateral_position: Account<'info, CollateralPosition>,

    /// Payer token account funding collateral.
    #[account(
        mut,
        token::mint = collateral_mint,
        token::authority = payer,
        token::token_program = collateral_token_program
    )]
    pub payer_collateral_ata: InterfaceAccount<'info, TokenAccount>,

    /// Market custody ATA receiving collateral.
    #[account(
        mut,
        token::mint = collateral_mint,
        token::authority = market_authority_pda,
        token::token_program = collateral_token_program,
        constraint = custody_ata.key() == market.custody_ata @ ErrorCode::InvalidAccount
    )]
    pub custody_ata: InterfaceAccount<'info, TokenAccount>,

    /// Token program that owns the collateral mint and accounts.
    #[account(
        constraint = collateral_token_program.key() == market.underlying_token_program @ ErrorCode::InvalidAccount
    )]
    pub collateral_token_program: Interface<'info, TokenInterface>,

    /// Associated token program kept for account consistency with custody flows.
    pub associated_token_program: Program<'info, AssociatedToken>,

    /// System program used when creating the collateral PDA.
    pub system_program: Program<'info, System>,
}

pub fn add_collateral(ctx: Context<AddCollateral>, amount: u64) -> Result<()> {
    require!(amount > 0, ErrorCode::ZeroAmount);

    let collateral_position = &mut ctx.accounts.collateral_position;
    if collateral_position.trader == Pubkey::default() {
        collateral_position.initialize(
            ctx.accounts.trader.key(),
            ctx.accounts.collateral_mint.key(),
            ctx.bumps.collateral_position,
        );
    }
    collateral_position.amount = collateral_position
        .amount
        .checked_add(amount)
        .ok_or(ErrorCode::MathOverflow)?;

    transfer_checked(
        CpiContext::new(
            ctx.accounts.collateral_token_program.to_account_info(),
            TransferChecked {
                from: ctx.accounts.payer_collateral_ata.to_account_info(),
                mint: ctx.accounts.collateral_mint.to_account_info(),
                to: ctx.accounts.custody_ata.to_account_info(),
                authority: ctx.accounts.payer.to_account_info(),
            },
        ),
        amount,
        ctx.accounts.collateral_mint.decimals,
    )?;

    emit!(CollateralAdded {
        trader: ctx.accounts.trader.key(),
        payer: ctx.accounts.payer.key(),
        collateral_mint: ctx.accounts.collateral_mint.key(),
        amount,
        collateral_balance: collateral_position.amount,
    });

    Ok(())
}

#[event]
/// Emitted when collateral is added for a trader.
pub struct CollateralAdded {
    /// Trader receiving collateral credit.
    pub trader: Pubkey,
    /// Account that funded the collateral.
    pub payer: Pubkey,
    /// Collateral mint deposited.
    pub collateral_mint: Pubkey,
    /// Amount added.
    pub amount: u64,
    /// Trader collateral balance after the deposit.
    pub collateral_balance: u64,
}
