//! The light where the first video stands alone, as on a phone.
//!
//! The design guide is drawing these states anew, so there are none yet. The page at rest is finished, and so is everything
//! that a phone shares with the other sizes: `light` already works out what every row needs.

use crate::stand::Stand;

/// Every state of the light, for each video with its words below and above.
pub(crate) fn lights() -> Vec<[Stand; 2]> {
    Vec::new()
}
