pub mod constants;
pub mod error;
pub mod states;

use anchor_lang::prelude::*;
use anchor_lang::solana_program::{ed25519_program, hash::hashv, sysvar::instructions};
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked},
};
use constants::*;
use credit_vault::constants as vault_constants;
use credit_vault::program::CreditVault;
use credit_vault::states::{CreditPoolConfig, Market};
use error::ErrorCode;
use states::*;

declare_id!("7pbdnWcmBLpykWYacHJZn96sCen7uM8iDRiy1Gu3gSbM");

const QUOTE_MESSAGE_PREFIX: &[u8] = b"NATIVE_RFQ_QUOTE_V1";
const ED25519_OFFSETS_LEN: usize = 14;
const ED25519_SIGNATURE_LEN: usize = 64;
const ED25519_PUBKEY_LEN: usize = 32;
const ED25519_CURRENT_INSTRUCTION: u16 = u16::MAX;

#[program]
pub mod rfq {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>, credit_vault_program: Pubkey) -> Result<()> {
        let config = &mut ctx.accounts.config;
        config.admin = ctx.accounts.admin.key();
        config.pending_admin = Pubkey::default();
        config.signer = Pubkey::default();
        config.credit_vault_program = credit_vault_program;
        config.paused = false;
        config.bump = ctx.bumps.config;
        config.pool_authority_bump = ctx.bumps.pool_authority;

        emit!(Initialized {
            admin: config.admin,
            credit_vault_program,
            pool_authority: ctx.accounts.pool_authority.key(),
        });

        Ok(())
    }

    pub fn set_signer(ctx: Context<AdminOnly>, signer: Pubkey) -> Result<()> {
        require!(signer != Pubkey::default(), ErrorCode::ZeroAddress);
        ctx.accounts.config.signer = signer;

        emit!(SignerSet { signer });

        Ok(())
    }

    pub fn set_mm_signer(ctx: Context<SetMmSigner>, enabled: bool) -> Result<()> {
        require!(
            ctx.accounts.mm_signer.key() != Pubkey::default(),
            ErrorCode::ZeroAddress
        );
        let mm_signer_config = &mut ctx.accounts.mm_signer_config;
        if mm_signer_config.signer == Pubkey::default() {
            mm_signer_config.signer = ctx.accounts.mm_signer.key();
            mm_signer_config.bump = ctx.bumps.mm_signer_config;
        }
        mm_signer_config.enabled = enabled;

        emit!(MmSignerSet {
            signer: mm_signer_config.signer,
            enabled,
        });

        Ok(())
    }

    pub fn pause(ctx: Context<AdminOnly>) -> Result<()> {
        ctx.accounts.config.paused = true;
        emit!(Paused {});
        Ok(())
    }

    pub fn unpause(ctx: Context<AdminOnly>) -> Result<()> {
        ctx.accounts.config.paused = false;
        emit!(Unpaused {});
        Ok(())
    }

    pub fn transfer_admin(ctx: Context<AdminOnly>, new_admin: Pubkey) -> Result<()> {
        require!(new_admin != Pubkey::default(), ErrorCode::ZeroAddress);
        ctx.accounts.config.pending_admin = new_admin;
        emit!(AdminTransferStarted {
            current_admin: ctx.accounts.admin.key(),
            pending_admin: new_admin,
        });
        Ok(())
    }

    pub fn accept_admin(ctx: Context<AcceptAdmin>) -> Result<()> {
        require!(
            ctx.accounts.config.pending_admin == ctx.accounts.pending_admin.key(),
            ErrorCode::Unauthorized
        );
        let previous_admin = ctx.accounts.config.admin;
        ctx.accounts.config.admin = ctx.accounts.pending_admin.key();
        ctx.accounts.config.pending_admin = Pubkey::default();
        emit!(AdminTransferred {
            previous_admin,
            new_admin: ctx.accounts.config.admin,
        });
        Ok(())
    }

    pub fn trade_rfq(
        ctx: Context<TradeRfq>,
        nonce: u64,
        deadline: i64,
        seller_amount: u64,
        buyer_amount: u64,
        min_buyer_amount: u64,
        signer_signature_instruction_index: u16,
        mm_signer_signature_instruction_index: u16,
    ) -> Result<()> {
        require!(!ctx.accounts.config.paused, ErrorCode::Paused);
        require!(
            ctx.accounts.config.signer != Pubkey::default(),
            ErrorCode::Unauthorized
        );
        require!(seller_amount > 0 && buyer_amount > 0, ErrorCode::ZeroAmount);
        require!(
            ctx.accounts.recipient.key() != Pubkey::default(),
            ErrorCode::ZeroAddress
        );
        require!(
            buyer_amount >= min_buyer_amount,
            ErrorCode::InsufficientOutput
        );
        require!(
            Clock::get()?.unix_timestamp <= deadline,
            ErrorCode::QuoteExpired
        );
        require!(
            seller_amount <= i64::MAX as u64 && buyer_amount <= i64::MAX as u64,
            ErrorCode::AmountTooLarge
        );
        require!(
            ctx.accounts.config.credit_vault_program == ctx.accounts.credit_vault_program.key(),
            ErrorCode::InvalidAccount
        );

        let quote_message = build_quote_message(QuoteMessageFields {
            program_id: crate::ID,
            config: ctx.accounts.config.key(),
            credit_vault_program: ctx.accounts.credit_vault_program.key(),
            signer: ctx.accounts.mm_signer.key(),
            taker: ctx.accounts.taker.key(),
            recipient: ctx.accounts.recipient.key(),
            seller_mint: ctx.accounts.seller_mint.key(),
            buyer_mint: ctx.accounts.buyer_mint.key(),
            nonce,
            deadline,
            seller_amount,
            buyer_amount,
            min_buyer_amount,
        });
        let quote_message_hash = hashv(&[&quote_message]).to_bytes();
        verify_quote_signature(
            &ctx.accounts.instructions_sysvar.to_account_info(),
            signer_signature_instruction_index,
            &ctx.accounts.config.signer,
            &quote_message_hash,
        )?;
        verify_quote_signature(
            &ctx.accounts.instructions_sysvar.to_account_info(),
            mm_signer_signature_instruction_index,
            &ctx.accounts.mm_signer.key(),
            &quote_message_hash,
        )?;

        let used_nonce = &mut ctx.accounts.used_nonce;
        used_nonce.signer = ctx.accounts.mm_signer.key();
        used_nonce.nonce = nonce;
        used_nonce.bump = ctx.bumps.used_nonce;

        transfer_checked(
            CpiContext::new(
                ctx.accounts.seller_token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.taker_seller_ata.to_account_info(),
                    mint: ctx.accounts.seller_mint.to_account_info(),
                    to: ctx.accounts.seller_custody_ata.to_account_info(),
                    authority: ctx.accounts.taker.to_account_info(),
                },
            ),
            seller_amount,
            ctx.accounts.seller_mint.decimals,
        )?;

        let signer_key = ctx.accounts.mm_signer.key();
        let nonce_bytes = nonce.to_le_bytes();
        let pool_authority_seeds: &[&[u8]] = &[
            POOL_AUTHORITY_SEED,
            &[ctx.accounts.config.pool_authority_bump],
        ];

        credit_vault::cpi::swap_callback(
            CpiContext::new_with_signer(
                ctx.accounts.credit_vault_program.to_account_info(),
                credit_vault::cpi::accounts::SwapCallback {
                    credit_pool: ctx.accounts.pool_authority.to_account_info(),
                    trader: ctx.accounts.mm_signer.to_account_info(),
                    payer: ctx.accounts.taker.to_account_info(),
                    config: ctx.accounts.vault_config.to_account_info(),
                    credit_pool_config: ctx.accounts.credit_pool_config.to_account_info(),
                    token_in_mint: ctx.accounts.seller_mint.to_account_info(),
                    market_in: ctx.accounts.seller_market.to_account_info(),
                    trader_position_in: ctx.accounts.seller_trader_position.to_account_info(),
                    token_out_mint: ctx.accounts.buyer_mint.to_account_info(),
                    market_out: ctx.accounts.buyer_market.to_account_info(),
                    trader_position_out: ctx.accounts.buyer_trader_position.to_account_info(),
                    system_program: ctx.accounts.system_program.to_account_info(),
                },
                &[pool_authority_seeds],
            ),
            seller_amount as i64,
            buyer_amount as i64,
        )?;

        credit_vault::cpi::transfer_from_custody(
            CpiContext::new_with_signer(
                ctx.accounts.credit_vault_program.to_account_info(),
                credit_vault::cpi::accounts::TransferFromCustody {
                    credit_pool: ctx.accounts.pool_authority.to_account_info(),
                    config: ctx.accounts.vault_config.to_account_info(),
                    credit_pool_config: ctx.accounts.credit_pool_config.to_account_info(),
                    underlying_mint: ctx.accounts.buyer_mint.to_account_info(),
                    market: ctx.accounts.buyer_market.to_account_info(),
                    market_authority_pda: ctx.accounts.buyer_market_authority_pda.to_account_info(),
                    custody_ata: ctx.accounts.buyer_custody_ata.to_account_info(),
                    recipient: ctx.accounts.recipient.to_account_info(),
                    recipient_underlying_ata: ctx.accounts.recipient_buyer_ata.to_account_info(),
                    underlying_token_program: ctx.accounts.buyer_token_program.to_account_info(),
                    associated_token_program: ctx
                        .accounts
                        .associated_token_program
                        .to_account_info(),
                    system_program: ctx.accounts.system_program.to_account_info(),
                },
                &[pool_authority_seeds],
            ),
            buyer_amount,
        )?;

        emit!(RfqTraded {
            taker: ctx.accounts.taker.key(),
            signer: signer_key,
            recipient: ctx.accounts.recipient.key(),
            seller_mint: ctx.accounts.seller_mint.key(),
            buyer_mint: ctx.accounts.buyer_mint.key(),
            seller_amount,
            buyer_amount,
            min_buyer_amount,
            nonce: u64::from_le_bytes(nonce_bytes),
        });

        Ok(())
    }
}

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(
        init,
        payer = admin,
        space = Config::LEN,
        seeds = [CONFIG_SEED],
        bump
    )]
    pub config: Box<Account<'info, Config>>,
    /// CHECK: PDA used as credit pool signer when calling CreditVault.
    #[account(seeds = [POOL_AUTHORITY_SEED], bump)]
    pub pool_authority: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct AdminOnly<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(
        mut,
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = admin @ ErrorCode::Unauthorized
    )]
    pub config: Account<'info, Config>,
}

#[derive(Accounts)]
pub struct AcceptAdmin<'info> {
    #[account(mut)]
    pub pending_admin: Signer<'info>,
    #[account(
        mut,
        seeds = [CONFIG_SEED],
        bump = config.bump
    )]
    pub config: Account<'info, Config>,
}

#[derive(Accounts)]
pub struct SetMmSigner<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = admin @ ErrorCode::Unauthorized
    )]
    pub config: Account<'info, Config>,
    /// CHECK: MM signer identity.
    pub mm_signer: UncheckedAccount<'info>,
    #[account(
        init_if_needed,
        payer = admin,
        space = MmSignerConfig::LEN,
        seeds = [SIGNER_SEED, mm_signer.key().as_ref()],
        bump,
        constraint = mm_signer_config.signer == Pubkey::default() || mm_signer_config.signer == mm_signer.key() @ ErrorCode::InvalidAccount
    )]
    pub mm_signer_config: Box<Account<'info, MmSignerConfig>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(nonce: u64)]
pub struct TradeRfq<'info> {
    #[account(mut)]
    pub taker: Signer<'info>,
    /// CHECK: MM signer identity verified by the Ed25519 instruction.
    pub mm_signer: UncheckedAccount<'info>,
    /// CHECK: account receiving buyer tokens.
    pub recipient: UncheckedAccount<'info>,

    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump
    )]
    pub config: Account<'info, Config>,
    #[account(
        seeds = [SIGNER_SEED, mm_signer.key().as_ref()],
        bump = mm_signer_config.bump,
        constraint = mm_signer_config.signer == mm_signer.key() @ ErrorCode::InvalidAccount,
        constraint = mm_signer_config.enabled @ ErrorCode::Unauthorized
    )]
    pub mm_signer_config: Account<'info, MmSignerConfig>,
    #[account(
        init,
        payer = taker,
        space = UsedNonce::LEN,
        seeds = [NONCE_SEED, mm_signer.key().as_ref(), &nonce.to_le_bytes()],
        bump
    )]
    pub used_nonce: Box<Account<'info, UsedNonce>>,
    /// CHECK: PDA signer configured as a CreditVault credit pool.
    #[account(mut, seeds = [POOL_AUTHORITY_SEED], bump = config.pool_authority_bump)]
    pub pool_authority: UncheckedAccount<'info>,

    pub seller_mint: Box<InterfaceAccount<'info, Mint>>,
    pub buyer_mint: Box<InterfaceAccount<'info, Mint>>,

    #[account(
        constraint = seller_market.underlying_mint == seller_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub seller_market: Box<Account<'info, Market>>,
    #[account(
        constraint = buyer_market.underlying_mint == buyer_mint.key() @ ErrorCode::InvalidAccount
    )]
    pub buyer_market: Box<Account<'info, Market>>,
    /// CHECK: CreditVault validates the market authority PDA.
    pub buyer_market_authority_pda: UncheckedAccount<'info>,

    #[account(
        mut,
        token::mint = seller_mint,
        token::authority = taker,
        token::token_program = seller_token_program
    )]
    pub taker_seller_ata: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        token::mint = seller_mint,
        token::token_program = seller_token_program,
        constraint = seller_custody_ata.key() == seller_market.custody_ata @ ErrorCode::InvalidAccount
    )]
    pub seller_custody_ata: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        token::mint = buyer_mint,
        token::token_program = buyer_token_program,
        constraint = buyer_custody_ata.key() == buyer_market.custody_ata @ ErrorCode::InvalidAccount
    )]
    pub buyer_custody_ata: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        init_if_needed,
        payer = taker,
        associated_token::mint = buyer_mint,
        associated_token::authority = recipient,
        associated_token::token_program = buyer_token_program
    )]
    pub recipient_buyer_ata: Box<InterfaceAccount<'info, TokenAccount>>,

    /// CHECK: CreditVault initializes and validates this PDA.
    #[account(mut)]
    pub seller_trader_position: UncheckedAccount<'info>,
    /// CHECK: CreditVault initializes and validates this PDA.
    #[account(mut)]
    pub buyer_trader_position: UncheckedAccount<'info>,

    /// CHECK: CreditVault config PDA.
    pub vault_config: UncheckedAccount<'info>,
    #[account(
        seeds = [vault_constants::CREDIT_POOL_SEED, pool_authority.key().as_ref()],
        bump = credit_pool_config.bump,
        seeds::program = credit_vault_program.key(),
        constraint = credit_pool_config.pool == pool_authority.key() @ ErrorCode::InvalidAccount,
        constraint = credit_pool_config.enabled @ ErrorCode::Unauthorized
    )]
    pub credit_pool_config: Box<Account<'info, CreditPoolConfig>>,
    pub credit_vault_program: Program<'info, CreditVault>,

    pub seller_token_program: Interface<'info, TokenInterface>,
    pub buyer_token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
    /// CHECK: instructions sysvar used to verify the Ed25519 quote signature.
    #[account(address = instructions::ID @ ErrorCode::InvalidAccount)]
    pub instructions_sysvar: UncheckedAccount<'info>,
}

#[event]
pub struct Initialized {
    pub admin: Pubkey,
    pub credit_vault_program: Pubkey,
    pub pool_authority: Pubkey,
}

#[event]
pub struct SignerSet {
    pub signer: Pubkey,
}

#[event]
pub struct MmSignerSet {
    pub signer: Pubkey,
    pub enabled: bool,
}

#[event]
pub struct Paused {}

#[event]
pub struct Unpaused {}

#[event]
pub struct AdminTransferStarted {
    pub current_admin: Pubkey,
    pub pending_admin: Pubkey,
}

#[event]
pub struct AdminTransferred {
    pub previous_admin: Pubkey,
    pub new_admin: Pubkey,
}

#[event]
pub struct RfqTraded {
    pub taker: Pubkey,
    pub signer: Pubkey,
    pub recipient: Pubkey,
    pub seller_mint: Pubkey,
    pub buyer_mint: Pubkey,
    pub seller_amount: u64,
    pub buyer_amount: u64,
    pub min_buyer_amount: u64,
    pub nonce: u64,
}

struct QuoteMessageFields {
    program_id: Pubkey,
    config: Pubkey,
    credit_vault_program: Pubkey,
    signer: Pubkey,
    taker: Pubkey,
    recipient: Pubkey,
    seller_mint: Pubkey,
    buyer_mint: Pubkey,
    nonce: u64,
    deadline: i64,
    seller_amount: u64,
    buyer_amount: u64,
    min_buyer_amount: u64,
}

fn build_quote_message(fields: QuoteMessageFields) -> Vec<u8> {
    let mut message = Vec::with_capacity(QUOTE_MESSAGE_PREFIX.len() + 32 * 8 + 8 * 5);
    message.extend_from_slice(QUOTE_MESSAGE_PREFIX);
    message.extend_from_slice(fields.program_id.as_ref());
    message.extend_from_slice(fields.config.as_ref());
    message.extend_from_slice(fields.credit_vault_program.as_ref());
    message.extend_from_slice(fields.signer.as_ref());
    message.extend_from_slice(fields.taker.as_ref());
    message.extend_from_slice(fields.recipient.as_ref());
    message.extend_from_slice(fields.seller_mint.as_ref());
    message.extend_from_slice(fields.buyer_mint.as_ref());
    message.extend_from_slice(&fields.nonce.to_le_bytes());
    message.extend_from_slice(&fields.deadline.to_le_bytes());
    message.extend_from_slice(&fields.seller_amount.to_le_bytes());
    message.extend_from_slice(&fields.buyer_amount.to_le_bytes());
    message.extend_from_slice(&fields.min_buyer_amount.to_le_bytes());
    message
}

fn verify_quote_signature(
    instructions_sysvar: &AccountInfo,
    signature_instruction_index: u16,
    expected_signer: &Pubkey,
    expected_message: &[u8],
) -> Result<()> {
    let current_instruction_index = instructions::load_current_index_checked(instructions_sysvar)?;
    require!(
        signature_instruction_index < current_instruction_index,
        ErrorCode::InvalidSignatureInstruction
    );

    let ix = instructions::load_instruction_at_checked(
        signature_instruction_index as usize,
        instructions_sysvar,
    )?;
    require!(
        ix.program_id == ed25519_program::id(),
        ErrorCode::InvalidSignatureInstruction
    );
    let signature_count = ix
        .data
        .first()
        .copied()
        .ok_or(ErrorCode::InvalidSignatureInstruction)? as usize;
    require!(signature_count > 0, ErrorCode::InvalidSignatureInstruction);
    require!(
        ix.data.len() >= 2 + ED25519_OFFSETS_LEN * signature_count,
        ErrorCode::InvalidSignatureInstruction
    );

    for signature_index in 0..signature_count {
        let offsets_start = 2 + ED25519_OFFSETS_LEN * signature_index;
        let signature_offset = read_u16(&ix.data, offsets_start)? as usize;
        let signature_instruction_index = read_u16(&ix.data, offsets_start + 2)?;
        let public_key_offset = read_u16(&ix.data, offsets_start + 4)? as usize;
        let public_key_instruction_index = read_u16(&ix.data, offsets_start + 6)?;
        let message_offset = read_u16(&ix.data, offsets_start + 8)? as usize;
        let message_size = read_u16(&ix.data, offsets_start + 10)? as usize;
        let message_instruction_index = read_u16(&ix.data, offsets_start + 12)?;

        require!(
            signature_instruction_index == ED25519_CURRENT_INSTRUCTION
                && public_key_instruction_index == ED25519_CURRENT_INSTRUCTION
                && message_instruction_index == ED25519_CURRENT_INSTRUCTION,
            ErrorCode::InvalidSignatureInstruction
        );
        require!(
            checked_slice(&ix.data, signature_offset, ED25519_SIGNATURE_LEN).is_some(),
            ErrorCode::InvalidSignatureInstruction
        );

        let public_key = checked_slice(&ix.data, public_key_offset, ED25519_PUBKEY_LEN)
            .ok_or(ErrorCode::InvalidSignatureInstruction)?;
        let message = checked_slice(&ix.data, message_offset, message_size)
            .ok_or(ErrorCode::InvalidSignatureInstruction)?;

        if public_key == expected_signer.as_ref() && message == expected_message {
            return Ok(());
        }
    }

    err!(ErrorCode::InvalidSignature)
}

fn read_u16(data: &[u8], offset: usize) -> Result<u16> {
    let bytes = checked_slice(data, offset, 2).ok_or(ErrorCode::InvalidSignatureInstruction)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn checked_slice(data: &[u8], offset: usize, len: usize) -> Option<&[u8]> {
    let end = offset.checked_add(len)?;
    data.get(offset..end)
}
