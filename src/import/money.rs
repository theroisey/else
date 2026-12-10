//! Services, charges, payments, refunds, partner moves and expenses (spec §12.2).

use super::{Ctx, ImportError};

pub(crate) fn import_money(_ctx: &mut Ctx) -> Result<(), ImportError> {
    Ok(())
}

pub(crate) fn import_expenses(_ctx: &mut Ctx) -> Result<(), ImportError> {
    Ok(())
}
