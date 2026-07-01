use crate::error::ErrorCode;

/// Converts an underlying amount into NLP shares using the current accounting exchange rate.
pub fn amount_to_shares(
    amount: u64,
    accounting_assets: u64,
    total_shares: u64,
) -> Result<u64, ErrorCode> {
    if accounting_assets == 0 || total_shares == 0 {
        return Ok(amount);
    }

    let shares = (amount as u128)
        .checked_mul(total_shares as u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(accounting_assets as u128)
        .ok_or(ErrorCode::MathOverflow)?;

    u64::try_from(shares).map_err(|_| ErrorCode::MathOverflow)
}

/// Converts NLP shares into an underlying amount using the current accounting exchange rate.
pub fn shares_to_amount(
    shares: u64,
    accounting_assets: u64,
    total_shares: u64,
) -> Result<u64, ErrorCode> {
    if accounting_assets == 0 || total_shares == 0 {
        return Err(ErrorCode::InsufficientLiquidity);
    }

    let amount = (shares as u128)
        .checked_mul(accounting_assets as u128)
        .ok_or(ErrorCode::MathOverflow)?
        .checked_div(total_shares as u128)
        .ok_or(ErrorCode::MathOverflow)?;

    u64::try_from(amount).map_err(|_| ErrorCode::MathOverflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amount_to_shares_uses_one_to_one_for_empty_market() {
        assert_eq!(amount_to_shares(100, 0, 0).unwrap(), 100);
        assert_eq!(amount_to_shares(100, 0, 50).unwrap(), 100);
        assert_eq!(amount_to_shares(100, 50, 0).unwrap(), 100);
    }

    #[test]
    fn amount_to_shares_uses_current_exchange_rate() {
        assert_eq!(amount_to_shares(12, 120, 100).unwrap(), 10);
    }

    #[test]
    fn shares_to_amount_uses_current_exchange_rate() {
        assert_eq!(shares_to_amount(10, 120, 100).unwrap(), 12);
    }

    #[test]
    fn conversions_round_down() {
        assert_eq!(amount_to_shares(1, 1_000, 1).unwrap(), 0);
        assert_eq!(shares_to_amount(1, 1, 1_000).unwrap(), 0);
    }

    #[test]
    fn shares_to_amount_requires_non_empty_market() {
        assert!(matches!(
            shares_to_amount(1, 0, 1),
            Err(ErrorCode::InsufficientLiquidity)
        ));
        assert!(matches!(
            shares_to_amount(1, 1, 0),
            Err(ErrorCode::InsufficientLiquidity)
        ));
    }

    #[test]
    fn conversions_allow_u128_intermediate_values() {
        assert_eq!(
            amount_to_shares(u64::MAX, u64::MAX, u64::MAX).unwrap(),
            u64::MAX
        );
        assert_eq!(
            shares_to_amount(u64::MAX, u64::MAX, u64::MAX).unwrap(),
            u64::MAX
        );
    }
}
