use anchor_lang::prelude::*;
use anchor_lang::solana_program::{hash::hashv, sysvar::instructions};
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked},
};

use crate::{
    constants::{
        COLLATERAL_SEED, CONFIG_SEED, LIQUIDATOR_STATE_SEED, MARKET_AUTHORITY_SEED, MARKET_SEED,
        NONCE_SEED, POSITION_SEED,
    },
    error::ErrorCode,
    instructions::{
        signature::verify_ed25519_signature,
        trader::{apply_rebalance_cap_outflow, apply_reduce_only_position_update},
    },
    states::{CollateralPosition, Config, LiquidatorState, Market, TraderPosition, UsedNonce},
};

const LIQUIDATE_MESSAGE_PREFIX: &[u8] = b"NATIVE_CREDIT_VAULT_LIQUIDATE_V1";

#[derive(Accounts)]
#[instruction(position_amount: i64, claim_collateral_amount: u64, nonce: u64)]
/// Accounts required for a backend-authorized single-market liquidation.
pub struct Liquidate<'info> {
    /// Enabled liquidator executing the liquidation.
    #[account(mut)]
    pub liquidator: Signer<'info>,

    /// CHECK: Trader being liquidated.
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
        payer = liquidator,
        space = UsedNonce::LEN,
        seeds = [NONCE_SEED, &nonce.to_le_bytes()],
        bump
    )]
    pub used_nonce: Account<'info, UsedNonce>,

    /// Liquidator permission and payout routing config.
    #[account(
        seeds = [LIQUIDATOR_STATE_SEED, liquidator.key().as_ref()],
        bump = liquidator_state.bump,
        constraint = liquidator_state.liquidator == liquidator.key() @ ErrorCode::InvalidAccount,
        constraint = liquidator_state.enabled @ ErrorCode::NotLiquidator
    )]
    pub liquidator_state: Account<'info, LiquidatorState>,

    /// Underlying/collateral mint for this single-market liquidation.
    #[account(
        constraint = underlying_mint.key() == market.underlying_mint @ ErrorCode::InvalidAccount
    )]
    pub underlying_mint: InterfaceAccount<'info, Mint>,

    /// Market whose custody pays or receives liquidation cash flow.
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

    /// Trader position being reduced.
    #[account(
        mut,
        seeds = [POSITION_SEED, trader.key().as_ref(), underlying_mint.key().as_ref()],
        bump = trader_position.bump,
        constraint = trader_position.trader == trader.key() @ ErrorCode::InvalidAccount,
        constraint = trader_position.underlying_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub trader_position: Account<'info, TraderPosition>,

    /// Trader collateral balance being claimed.
    #[account(
        mut,
        seeds = [COLLATERAL_SEED, trader.key().as_ref(), underlying_mint.key().as_ref()],
        bump = collateral_position.bump,
        constraint = collateral_position.trader == trader.key() @ ErrorCode::InvalidAccount,
        constraint = collateral_position.collateral_mint == underlying_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub collateral_position: Account<'info, CollateralPosition>,

    /// Optional rebalance cap PDA for liquidator custody outflows.
    /// CHECK: Validated in handler.
    #[account(mut)]
    pub rebalance_cap: UncheckedAccount<'info>,

    /// CHECK: Recipient configured for liquidation proceeds.
    #[account(
        constraint = recipient.key() == liquidator_state.recipient @ ErrorCode::InvalidAccount
    )]
    pub recipient: UncheckedAccount<'info>,

    /// Liquidator ATA paying custody when `position_amount > 0`.
    /// CHECK: Only used in the positive branch; token program validates account data.
    #[account(mut)]
    pub liquidator_underlying_ata: UncheckedAccount<'info>,

    /// Recipient ATA receiving custody outflows and claimed collateral.
    #[account(
        init_if_needed,
        payer = liquidator,
        associated_token::mint = underlying_mint,
        associated_token::authority = recipient,
        associated_token::token_program = underlying_token_program
    )]
    pub recipient_underlying_ata: InterfaceAccount<'info, TokenAccount>,

    /// Market custody ATA paying or receiving liquidation cash flow.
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

    /// Associated token program used to create recipient ATA if needed.
    pub associated_token_program: Program<'info, AssociatedToken>,

    /// System program used when creating accounts.
    pub system_program: Program<'info, System>,

    /// CHECK: instructions sysvar used to verify the Ed25519 request signature.
    #[account(address = instructions::ID @ ErrorCode::InvalidAccount)]
    pub instructions_sysvar: UncheckedAccount<'info>,
}

pub fn liquidate(
    ctx: Context<Liquidate>,
    position_amount: i64,
    claim_collateral_amount: u64,
    nonce: u64,
    deadline: i64,
    signature_instruction_index: u16,
) -> Result<()> {
    require!(
        position_amount != 0 || claim_collateral_amount > 0,
        ErrorCode::ZeroAmount
    );
    require!(
        Clock::get()?.unix_timestamp <= deadline,
        ErrorCode::RequestExpired
    );

    let new_position = if position_amount == 0 {
        ctx.accounts.trader_position.amount
    } else {
        apply_reduce_only_position_update(ctx.accounts.trader_position.amount, position_amount)?
    };

    require!(
        ctx.accounts.collateral_position.amount >= claim_collateral_amount,
        ErrorCode::InsufficientLiquidity
    );

    let message = build_liquidate_message(LiquidateMessageFields {
        program_id: crate::ID,
        config: ctx.accounts.config.key(),
        signer: ctx.accounts.config.signer,
        nonce,
        deadline,
        trader: ctx.accounts.trader.key(),
        liquidator: ctx.accounts.liquidator.key(),
        underlying_mint: ctx.accounts.underlying_mint.key(),
        position_amount,
        claim_collateral_amount,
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

    let position_inflow = if position_amount > 0 {
        position_amount as u64
    } else {
        0
    };

    if position_inflow > 0 {
        transfer_checked(
            CpiContext::new(
                ctx.accounts.underlying_token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.liquidator_underlying_ata.to_account_info(),
                    mint: ctx.accounts.underlying_mint.to_account_info(),
                    to: ctx.accounts.custody_ata.to_account_info(),
                    authority: ctx.accounts.liquidator.to_account_info(),
                },
            ),
            position_inflow,
            ctx.accounts.underlying_mint.decimals,
        )?;
    }

    let position_outflow = if position_amount < 0 {
        position_amount
            .checked_abs()
            .ok_or(ErrorCode::MathOverflow)? as u64
    } else {
        0
    };
    let total_outflow = position_outflow
        .checked_add(claim_collateral_amount)
        .ok_or(ErrorCode::MathOverflow)?;

    if total_outflow > 0 {
        let available_custody = ctx
            .accounts
            .custody_ata
            .amount
            .checked_add(position_inflow)
            .ok_or(ErrorCode::MathOverflow)?;
        require!(
            available_custody >= total_outflow,
            ErrorCode::InsufficientLiquidity
        );

        apply_rebalance_cap_outflow(
            &ctx.accounts.rebalance_cap.to_account_info(),
            ctx.program_id,
            &ctx.accounts.liquidator.key(),
            &ctx.accounts.underlying_mint.key(),
            total_outflow,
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
            total_outflow,
            ctx.accounts.underlying_mint.decimals,
        )?;
    }

    ctx.accounts.trader_position.amount = new_position;
    ctx.accounts.collateral_position.amount = ctx
        .accounts
        .collateral_position
        .amount
        .checked_sub(claim_collateral_amount)
        .ok_or(ErrorCode::MathOverflow)?;

    emit!(Liquidated {
        trader: ctx.accounts.trader.key(),
        liquidator: ctx.accounts.liquidator.key(),
        recipient: ctx.accounts.recipient.key(),
        underlying_mint: ctx.accounts.underlying_mint.key(),
        position_amount,
        claim_collateral_amount,
        trader_position: new_position,
        collateral_balance: ctx.accounts.collateral_position.amount,
    });

    Ok(())
}

struct LiquidateMessageFields {
    program_id: Pubkey,
    config: Pubkey,
    signer: Pubkey,
    nonce: u64,
    deadline: i64,
    trader: Pubkey,
    liquidator: Pubkey,
    underlying_mint: Pubkey,
    position_amount: i64,
    claim_collateral_amount: u64,
    recipient: Pubkey,
}

fn build_liquidate_message(fields: LiquidateMessageFields) -> Vec<u8> {
    let mut message = Vec::with_capacity(LIQUIDATE_MESSAGE_PREFIX.len() + 32 * 7 + 8 * 4);
    message.extend_from_slice(LIQUIDATE_MESSAGE_PREFIX);
    message.extend_from_slice(fields.program_id.as_ref());
    message.extend_from_slice(fields.config.as_ref());
    message.extend_from_slice(fields.signer.as_ref());
    message.extend_from_slice(&fields.nonce.to_le_bytes());
    message.extend_from_slice(&fields.deadline.to_le_bytes());
    message.extend_from_slice(fields.trader.as_ref());
    message.extend_from_slice(fields.liquidator.as_ref());
    message.extend_from_slice(fields.underlying_mint.as_ref());
    message.extend_from_slice(&fields.position_amount.to_le_bytes());
    message.extend_from_slice(&fields.claim_collateral_amount.to_le_bytes());
    message.extend_from_slice(fields.recipient.as_ref());
    message
}

#[event]
/// Emitted when a trader is liquidated.
pub struct Liquidated {
    /// Trader whose position/collateral was liquidated.
    pub trader: Pubkey,
    /// Liquidator executing the liquidation.
    pub liquidator: Pubkey,
    /// Recipient receiving liquidation proceeds.
    pub recipient: Pubkey,
    /// Mint liquidated.
    pub underlying_mint: Pubkey,
    /// Signed position update applied during liquidation.
    pub position_amount: i64,
    /// Collateral amount claimed.
    pub claim_collateral_amount: u64,
    /// Trader position after liquidation.
    pub trader_position: i64,
    /// Trader collateral balance after liquidation.
    pub collateral_balance: u64,
}
