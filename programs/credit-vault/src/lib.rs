pub mod constants;
pub mod error;
pub mod instructions;
pub mod states;
pub mod utils;

use anchor_lang::prelude::*;
use instructions::*;

declare_id!("CqHcymefE3s4GGa2Sscj3sPyRHmRDhbyLcozmKnZ5APo");

#[doc(hidden)]
pub(crate) use instructions::__client_accounts_set_credit_pool;
#[doc(hidden)]
pub(crate) use instructions::__client_accounts_set_epoch_updater;
#[doc(hidden)]
pub(crate) use instructions::__client_accounts_set_fee_recipient;
#[doc(hidden)]
pub(crate) use instructions::__client_accounts_set_fee_withdrawer;
#[doc(hidden)]
pub(crate) use instructions::__client_accounts_set_instant_redeem_enabled;
#[doc(hidden)]
pub(crate) use instructions::__client_accounts_set_instant_redeem_fee_bips;
#[doc(hidden)]
pub(crate) use instructions::__client_accounts_set_liquidator;
#[doc(hidden)]
pub(crate) use instructions::__client_accounts_set_min_deposit;
#[doc(hidden)]
pub(crate) use instructions::__client_accounts_set_min_redeem_interval;
#[doc(hidden)]
pub(crate) use instructions::__client_accounts_set_rebalance_cap;
#[doc(hidden)]
pub(crate) use instructions::__client_accounts_set_signer;
#[doc(hidden)]
pub(crate) use instructions::__client_accounts_set_trader;
#[doc(hidden)]
pub(crate) use instructions::__client_accounts_update_deposit_pause;
#[doc(hidden)]
pub(crate) use instructions::__client_accounts_update_redeem_pause;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::__cpi_client_accounts_set_credit_pool;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::__cpi_client_accounts_set_epoch_updater;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::__cpi_client_accounts_set_fee_recipient;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::__cpi_client_accounts_set_fee_withdrawer;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::__cpi_client_accounts_set_instant_redeem_enabled;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::__cpi_client_accounts_set_instant_redeem_fee_bips;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::__cpi_client_accounts_set_liquidator;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::__cpi_client_accounts_set_min_deposit;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::__cpi_client_accounts_set_min_redeem_interval;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::__cpi_client_accounts_set_rebalance_cap;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::__cpi_client_accounts_set_signer;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::__cpi_client_accounts_set_trader;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::__cpi_client_accounts_update_deposit_pause;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::__cpi_client_accounts_update_redeem_pause;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::add_collateral::__client_accounts_add_collateral;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::add_collateral::__cpi_client_accounts_add_collateral;
#[doc(hidden)]
pub(crate) use instructions::claim_redeem::__client_accounts_claim_redeem;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::claim_redeem::__cpi_client_accounts_claim_redeem;
#[doc(hidden)]
pub(crate) use instructions::deposit::__client_accounts_deposit;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::deposit::__cpi_client_accounts_deposit;
#[doc(hidden)]
pub(crate) use instructions::epoch_update::__client_accounts_epoch_update;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::epoch_update::__cpi_client_accounts_epoch_update;
#[doc(hidden)]
pub(crate) use instructions::instant_redeem::__client_accounts_instant_redeem;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::instant_redeem::__cpi_client_accounts_instant_redeem;
#[doc(hidden)]
pub(crate) use instructions::liquidate::__client_accounts_liquidate;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::liquidate::__cpi_client_accounts_liquidate;
#[doc(hidden)]
pub(crate) use instructions::market::initialize::__client_accounts_initialize_market;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::market::initialize::__cpi_client_accounts_initialize_market;
#[doc(hidden)]
pub(crate) use instructions::remove_collateral::__client_accounts_remove_collateral;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::remove_collateral::__cpi_client_accounts_remove_collateral;
#[doc(hidden)]
pub(crate) use instructions::request_redeem::__client_accounts_request_redeem;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::request_redeem::__cpi_client_accounts_request_redeem;
#[doc(hidden)]
pub(crate) use instructions::swap_callback::__client_accounts_swap_callback;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::swap_callback::__cpi_client_accounts_swap_callback;
#[doc(hidden)]
pub(crate) use instructions::trader::repay::__client_accounts_repay;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::trader::repay::__cpi_client_accounts_repay;
#[doc(hidden)]
pub(crate) use instructions::trader::settle::__client_accounts_settle;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::trader::settle::__cpi_client_accounts_settle;
#[doc(hidden)]
pub(crate) use instructions::transfer_from_custody::__client_accounts_transfer_from_custody;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::transfer_from_custody::__cpi_client_accounts_transfer_from_custody;
#[doc(hidden)]
pub(crate) use instructions::withdraw_reserve::__client_accounts_withdraw_reserve;
#[doc(hidden)]
#[allow(unused_imports)]
pub(crate) use instructions::withdraw_reserve::__cpi_client_accounts_withdraw_reserve;

#[program]
pub mod credit_vault {
    use super::*;

    pub fn initialize(
        ctx: Context<Initialize>,
        signer: Pubkey,
        epoch_updater: Pubkey,
    ) -> Result<()> {
        instructions::initialize(ctx, signer, epoch_updater)
    }

    pub fn set_signer(ctx: Context<SetSigner>, signer: Pubkey) -> Result<()> {
        instructions::set_signer(ctx, signer)
    }

    pub fn set_epoch_updater(ctx: Context<SetEpochUpdater>, epoch_updater: Pubkey) -> Result<()> {
        instructions::set_epoch_updater(ctx, epoch_updater)
    }

    pub fn pause(ctx: Context<AdminOnly>) -> Result<()> {
        instructions::pause(ctx)
    }

    pub fn unpause(ctx: Context<AdminOnly>) -> Result<()> {
        instructions::unpause(ctx)
    }

    pub fn transfer_admin(ctx: Context<AdminOnly>, new_admin: Pubkey) -> Result<()> {
        instructions::transfer_admin(ctx, new_admin)
    }

    pub fn accept_admin(ctx: Context<AcceptAdmin>) -> Result<()> {
        instructions::accept_admin(ctx)
    }

    pub fn initialize_market(ctx: Context<InitializeMarket>) -> Result<()> {
        instructions::market::initialize::initialize(ctx)
    }

    pub fn pause_deposit(ctx: Context<UpdateDepositPause>) -> Result<()> {
        instructions::pause_deposit(ctx)
    }

    pub fn unpause_deposit(ctx: Context<UpdateDepositPause>) -> Result<()> {
        instructions::unpause_deposit(ctx)
    }

    pub fn pause_redeem(ctx: Context<UpdateRedeemPause>) -> Result<()> {
        instructions::pause_redeem(ctx)
    }

    pub fn unpause_redeem(ctx: Context<UpdateRedeemPause>) -> Result<()> {
        instructions::unpause_redeem(ctx)
    }

    pub fn set_min_redeem_interval(
        ctx: Context<SetMinRedeemInterval>,
        interval_seconds: i64,
    ) -> Result<()> {
        instructions::set_min_redeem_interval(ctx, interval_seconds)
    }

    pub fn set_min_deposit(ctx: Context<SetMinDeposit>, min_deposit: u64) -> Result<()> {
        instructions::set_min_deposit(ctx, min_deposit)
    }

    pub fn set_fee_recipient(ctx: Context<SetFeeRecipient>, fee_recipient: Pubkey) -> Result<()> {
        instructions::set_fee_recipient(ctx, fee_recipient)
    }

    pub fn set_fee_withdrawer(
        ctx: Context<SetFeeWithdrawer>,
        fee_withdrawer: Pubkey,
    ) -> Result<()> {
        instructions::set_fee_withdrawer(ctx, fee_withdrawer)
    }

    pub fn set_liquidator(
        ctx: Context<SetLiquidator>,
        recipient: Pubkey,
        enabled: bool,
    ) -> Result<()> {
        instructions::set_liquidator(ctx, recipient, enabled)
    }

    pub fn set_instant_redeem_fee_bips(
        ctx: Context<SetInstantRedeemFeeBips>,
        fee_bips: u16,
    ) -> Result<()> {
        instructions::set_instant_redeem_fee_bips(ctx, fee_bips)
    }

    pub fn set_instant_redeem_enabled(
        ctx: Context<SetInstantRedeemEnabled>,
        enabled: bool,
    ) -> Result<()> {
        instructions::set_instant_redeem_enabled(ctx, enabled)
    }

    pub fn set_credit_pool(ctx: Context<SetCreditPool>, enabled: bool) -> Result<()> {
        instructions::set_credit_pool(ctx, enabled)
    }

    pub fn set_trader(
        ctx: Context<SetTrader>,
        settler: Pubkey,
        recipient: Pubkey,
        enabled: bool,
        whitelist: bool,
    ) -> Result<()> {
        instructions::set_trader(ctx, settler, recipient, enabled, whitelist)
    }

    pub fn set_rebalance_cap(ctx: Context<SetRebalanceCap>, limit: u64) -> Result<()> {
        instructions::set_rebalance_cap(ctx, limit)
    }

    pub fn deposit(ctx: Context<Deposit>, to: Pubkey, amount: u64) -> Result<()> {
        instructions::deposit::deposit(ctx, to, amount)
    }

    pub fn instant_redeem(ctx: Context<InstantRedeem>, to: Pubkey, shares: u64) -> Result<()> {
        instructions::instant_redeem::instant_redeem(ctx, to, shares)
    }

    pub fn request_redeem(ctx: Context<RequestRedeem>, to: Pubkey, shares: u64) -> Result<()> {
        instructions::request_redeem::request_redeem(ctx, to, shares)
    }

    pub fn claim_redeem(ctx: Context<ClaimRedeem>) -> Result<()> {
        instructions::claim_redeem::claim_redeem(ctx)
    }

    pub fn epoch_update(
        ctx: Context<EpochUpdate>,
        funding_fee: u64,
        reserve_fee: u64,
    ) -> Result<()> {
        instructions::epoch_update::epoch_update(ctx, funding_fee, reserve_fee)
    }

    pub fn withdraw_reserve(ctx: Context<WithdrawReserve>, amount: u64) -> Result<()> {
        instructions::withdraw_reserve::withdraw_reserve(ctx, amount)
    }

    pub fn add_collateral(ctx: Context<AddCollateral>, amount: u64) -> Result<()> {
        instructions::add_collateral::add_collateral(ctx, amount)
    }

    pub fn remove_collateral(
        ctx: Context<RemoveCollateral>,
        amount: u64,
        nonce: u64,
        deadline: i64,
        signature_instruction_index: u16,
    ) -> Result<()> {
        instructions::remove_collateral::remove_collateral(
            ctx,
            amount,
            nonce,
            deadline,
            signature_instruction_index,
        )
    }

    pub fn liquidate(
        ctx: Context<Liquidate>,
        position_amount: i64,
        claim_collateral_amount: u64,
        nonce: u64,
        deadline: i64,
        signature_instruction_index: u16,
    ) -> Result<()> {
        instructions::liquidate::liquidate(
            ctx,
            position_amount,
            claim_collateral_amount,
            nonce,
            deadline,
            signature_instruction_index,
        )
    }

    pub fn swap_callback(
        ctx: Context<SwapCallback>,
        amount_in: i64,
        amount_out: i64,
    ) -> Result<()> {
        instructions::swap_callback::swap_callback(ctx, amount_in, amount_out)
    }

    pub fn transfer_from_custody(ctx: Context<TransferFromCustody>, amount: u64) -> Result<()> {
        instructions::transfer_from_custody::transfer_from_custody(ctx, amount)
    }

    pub fn settle(
        ctx: Context<Settle>,
        amount: i64,
        nonce: u64,
        deadline: i64,
        signature_instruction_index: u16,
    ) -> Result<()> {
        instructions::trader::settle::settle(
            ctx,
            amount,
            nonce,
            deadline,
            signature_instruction_index,
        )
    }

    pub fn repay(ctx: Context<Repay>, amount: u64) -> Result<()> {
        instructions::trader::repay::repay(ctx, amount)
    }
}
