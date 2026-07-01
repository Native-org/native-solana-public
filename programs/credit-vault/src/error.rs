use anchor_lang::prelude::*;

#[error_code]
/// Protocol error codes.
pub enum ErrorCode {
    #[msg("Unauthorized")]
    Unauthorized,
    #[msg("Zero address not allowed")]
    ZeroAddress,
    #[msg("Invalid admin transfer")]
    InvalidAdminTransfer,
    #[msg("Protocol is paused")]
    Paused,
    #[msg("Invalid account")]
    InvalidAccount,
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
    #[msg("Math overflow")]
    MathOverflow,
    #[msg("Market deposits are paused")]
    DepositPaused,
    #[msg("Deposit amount is below minimum")]
    BelowMinimumDeposit,
    #[msg("Market redemptions are paused")]
    RedeemPaused,
    #[msg("Insufficient liquidity")]
    InsufficientLiquidity,
    #[msg("Deposit amount mints zero shares")]
    ZeroShares,
    #[msg("Redeem shares return zero underlying")]
    ZeroRedeemAmount,
    #[msg("Yield can only be distributed after shares exist")]
    PoolNotInitialized,
    #[msg("Amount is too large for signed position accounting")]
    AmountTooLarge,
    #[msg("Position update must reduce an existing position without flipping its sign")]
    InvalidPositionUpdate,
    #[msg("Epoch update is still in cooldown")]
    EpochUpdateInCooldown,
    #[msg("Exchange rate increase is too large")]
    ExchangeRateIncreaseTooMuch,
    #[msg("Only whitelisted credit pools may call swap callback")]
    OnlyCreditPool,
    #[msg("Recipient cannot be the trader or settler")]
    TraderRecipientConflict,
    #[msg("Recipient cannot be the liquidator")]
    LiquidatorRecipientConflict,
    #[msg("Only enabled traders or their settler may authorize this flow")]
    NotTrader,
    #[msg("Only enabled liquidators may authorize this flow")]
    NotLiquidator,
    #[msg("Daily rebalance limit exceeded")]
    RebalanceLimitExceeded,
    #[msg("Redeem request is not ready")]
    RedeemRequestNotReady,
    #[msg("Invalid fee bips")]
    InvalidFeeBips,
    #[msg("Instant redeem is disabled")]
    InstantRedeemDisabled,
    #[msg("Insufficient reserve fees")]
    InsufficientReserveFees,
    #[msg("Request expired")]
    RequestExpired,
    #[msg("Invalid signature instruction")]
    InvalidSignatureInstruction,
    #[msg("Invalid signature")]
    InvalidSignature,
}
