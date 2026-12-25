//! Native hosts have no sign-in redirect or browser tab to reload. The settings
//! session owns live edits. No draft crosses documents on these hosts.

use rssr_application::SettingsPatch;
use std::convert::Infallible;

pub(crate) fn peek() -> Option<SettingsPatch> {
    None
}

pub(crate) fn forget() {}

pub(crate) fn follow(_draft: Option<&SettingsPatch>) -> Result<(), Infallible> {
    Ok(())
}

pub(crate) fn leave_keeping(_draft: Option<&SettingsPatch>, leave: impl FnOnce()) -> bool {
    leave();
    true
}
