//! A port of legacy `allocation::position` (tag legacy-final), reduced to the value
//! the reconciliation needs: `remaining_to_roise`. Same validation, same half-up
//! rounding on wide intermediates, same contractual rules.

use super::ImportError;

#[derive(Clone, Copy)]
pub(crate) struct Funds {
    pub total: i64,
    pub roise_share: i64,
    pub collected: i64,
    pub roise_collected: i64,
    pub collector_is_roise: bool,
    pub contractual: bool,
    pub transferred_to_roise: i128,
}

/// Legacy `remaining_to_roise`: positive means the partner owes Roisey.
pub(crate) fn position(f: &Funds) -> Result<i128, ImportError> {
    if f.total <= 0
        || f.roise_share < 0
        || f.roise_share > f.total
        || f.collected < 0
        || f.collected > f.total
        || f.roise_collected < 0
        || f.roise_collected > f.collected
    {
        return Err(ImportError::Invariant("invalid_allocation".into()));
    }
    let overflow = || ImportError::Invariant("allocation overflow".into());
    let recognized: i128 = if f.contractual {
        i128::from(f.roise_share)
    } else {
        i128::from(f.collected)
            .checked_mul(i128::from(f.roise_share))
            .and_then(|v| v.checked_add(i128::from(f.total) / 2))
            .ok_or_else(overflow)?
            / i128::from(f.total)
    };
    let unfunded_roise = if f.contractual && f.collector_is_roise {
        f.total - f.collected
    } else {
        0
    };
    let due = recognized - i128::from(f.roise_collected) - i128::from(unfunded_roise);
    due.checked_sub(f.transferred_to_roise).ok_or_else(overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn consulting(collected: i64, roise_collected: i64, transferred: i128) -> i128 {
        position(&Funds {
            total: 70000,
            roise_share: 20000,
            collected,
            roise_collected,
            collector_is_roise: false,
            contractual: false,
            transferred_to_roise: transferred,
        })
        .unwrap()
    }

    #[test]
    fn full_and_partial_collections_and_settlements_preserve_one_customer_charge() {
        assert_eq!(consulting(70000, 0, 0), 20000);
        assert_eq!(consulting(70000, 0, 20000), 0);
        assert_eq!(consulting(70000, 70000, 0), -50000);
        assert_eq!(consulting(70000, 70000, -50000), 0);
        assert_eq!(consulting(35000, 0, 0), 10000);
        assert_eq!(consulting(35000, 35000, 0), -25000);
        assert_eq!(consulting(70000, 20000, 0), 0);
    }

    #[test]
    fn refunds_preserve_prior_transfers_and_can_reverse_internal_direction() {
        assert_eq!(consulting(35000, 0, 20000), -10000);
        assert_eq!(consulting(35000, 35000, -50000), 25000);
        assert_eq!(consulting(0, 0, 20000), -20000);
    }

    #[test]
    fn software_usd_balance_is_independent_of_consulting_eur() {
        let software = Funds {
            total: 100000,
            roise_share: 100000,
            collected: 60000,
            roise_collected: 60000,
            collector_is_roise: true,
            contractual: false,
            transferred_to_roise: 0,
        };
        assert_eq!(position(&software).unwrap(), 0);
    }

    #[test]
    fn contractual_policy_is_explicit_and_includes_unfunded_collector_responsibility() {
        for (collector_is_roise, expected) in [(false, 20000), (true, -50000)] {
            let f = Funds {
                total: 70000,
                roise_share: 20000,
                collected: 0,
                roise_collected: 0,
                collector_is_roise,
                contractual: true,
                transferred_to_roise: 0,
            };
            assert_eq!(position(&f).unwrap(), expected);
        }
    }

    #[test]
    fn aggregate_half_up_rounding_and_wide_intermediates_never_overallocate() {
        // Recognized share 0 for 1 collected, 1 for 2 collected (half-up).
        assert_eq!(consulting(1, 0, 0), 0);
        assert_eq!(consulting(2, 0, 0), 1);
        let max = Funds {
            total: i64::MAX,
            roise_share: i64::MAX,
            collected: i64::MAX,
            roise_collected: i64::MAX,
            collector_is_roise: true,
            contractual: false,
            transferred_to_roise: 0,
        };
        assert_eq!(position(&max).unwrap(), 0);
        let over = Funds {
            total: 70000,
            roise_share: 20000,
            collected: 70001,
            roise_collected: 0,
            collector_is_roise: false,
            contractual: false,
            transferred_to_roise: 0,
        };
        assert!(position(&over).is_err());
    }
}
