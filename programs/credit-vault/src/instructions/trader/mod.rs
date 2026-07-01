use anchor_lang::prelude::{require, AccountInfo, Clock, Pubkey};
use anchor_lang::solana_program::sysvar::Sysvar;
use anchor_lang::{AccountDeserialize, AccountSerialize, Key};

use crate::{
    constants::REBALANCE_CAP_SEED,
    error::ErrorCode,
    states::{RebalanceCap, TraderState},
};

pub mod repay;
pub mod settle;

pub use repay::*;
pub use settle::*;

pub fn checked_u64_to_i64(amount: u64) -> std::result::Result<i64, ErrorCode> {
    i64::try_from(amount).map_err(|_| ErrorCode::AmountTooLarge)
}

pub fn apply_reduce_only_position_update(
    current_position: i64,
    delta: i64,
) -> std::result::Result<i64, ErrorCode> {
    let new_position = current_position
        .checked_add(delta)
        .ok_or(ErrorCode::MathOverflow)?;

    let current = current_position as i128;
    let update = delta as i128;
    let new_value = new_position as i128;

    if current * update >= 0 || current * new_value < 0 {
        return Err(ErrorCode::InvalidPositionUpdate);
    }

    Ok(new_position)
}

pub fn validate_trader_authority(
    trader_state: &TraderState,
    trader: &Pubkey,
    authority: &Pubkey,
) -> anchor_lang::Result<()> {
    require!(trader_state.trader == *trader, ErrorCode::InvalidAccount);
    require!(trader_state.enabled, ErrorCode::NotTrader);
    require!(
        *authority == *trader || *authority == trader_state.settler,
        ErrorCode::NotTrader
    );
    Ok(())
}

pub fn apply_rebalance_cap_outflow(
    rebalance_cap: &AccountInfo,
    program_id: &Pubkey,
    trader: &Pubkey,
    underlying_mint: &Pubkey,
    amount: u64,
) -> anchor_lang::Result<()> {
    if amount == 0 {
        return Ok(());
    }

    let (expected_pda, _) = Pubkey::find_program_address(
        &[
            REBALANCE_CAP_SEED,
            trader.as_ref(),
            underlying_mint.as_ref(),
        ],
        program_id,
    );
    require!(
        rebalance_cap.key() == expected_pda,
        ErrorCode::InvalidAccount
    );

    if rebalance_cap.data_is_empty() {
        return Ok(());
    }

    require!(rebalance_cap.owner == program_id, ErrorCode::InvalidAccount);

    let mut data = rebalance_cap.try_borrow_mut_data()?;
    let mut cap = RebalanceCap::try_deserialize(&mut &data[..])?;
    cap.apply_usage(amount, Clock::get()?.unix_timestamp)?;
    cap.try_serialize(&mut &mut data[..])?;
    Ok(())
}
