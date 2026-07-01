use anchor_lang::prelude::*;

#[account]
/// Per-underlying liquidity market backing one NLP mint.
pub struct Market {
    /// Underlying SPL mint deposited into this market.
    pub underlying_mint: Pubkey,
    /// Token program that owns the underlying mint.
    pub underlying_token_program: Pubkey,

    /// Market authority PDA controlling the NLP mint and custody ATA.
    pub market_authority_pda: Pubkey,
    /// SPL mint for NLP shares issued by this market.
    pub nlp_mint: Pubkey,
    /// Token program that owns the NLP mint.
    pub nlp_token_program: Pubkey,
    /// Associated token account holding this market's underlying assets.
    pub custody_ata: Pubkey,
    /// Program-controlled ATA holding permanently locked initial NLP shares.
    pub locked_nlp_ata: Pubkey,

    /// NLP pricing assets, equivalent to EVM NativeLPToken.totalUnderlying.
    ///
    /// Deposit/redeem update this with matching underlying transfers.
    /// epoch_update updates this virtually for funding fees without an underlying transfer.
    /// Trader settle/repay flows must not update this by default.
    pub accounting_assets: u64,
    /// Protocol accounting total for NLP shares.
    pub total_shares: u64,
    /// Minimum underlying amount required for deposits. Zero means no minimum.
    pub min_deposit: u64,

    /// Market-level deposit pause flag.
    pub deposit_paused: bool,
    /// Market-level redeem pause flag.
    pub redeem_paused: bool,
    /// Delay between redeem request and execution, in seconds.
    pub redeem_delay_seconds: i64,
    /// Whether instant redeem is enabled for this market.
    pub instant_redeem_enabled: bool,
    /// Instant redeem fee in basis points.
    pub instant_redeem_fee_bips: u16,

    /// PDA bump for the market account.
    pub bump: u8,
    /// PDA bump for the market authority.
    pub authority_bump: u8,
}

impl Market {
    pub const LEN: usize =
        8 + 32 + 32 + 32 + 32 + 32 + 32 + 32 + 8 + 8 + 8 + 1 + 1 + 8 + 1 + 2 + 1 + 1;
}
