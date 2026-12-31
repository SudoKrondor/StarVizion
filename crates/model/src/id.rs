//! The ids of the things a user builds. Each is generated once, when the thing is made, and never
//! changes: every reference resolves through it, never through a name
//! (`docs/holoframes-and-persistence.md`, Vizlet Persistence).

use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

// WHY: several ids with the same shape but different meanings; a macro keeps them identical without
// letting one be passed where another is expected.
macro_rules! item_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub(crate) Uuid);

        impl $name {
            /// A new, random (v4) id.
            pub fn generate() -> $name {
                $name(Uuid::new_v4())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

item_id!(
    /// A Synapse's id.
    SynapseId
);
item_id!(
    /// An Engram's id.
    EngramId
);
item_id!(
    /// A Kinesis's id.
    KinesisId
);
item_id!(
    /// A Glia's id.
    GliaId
);
item_id!(
    /// A Vizlet's id.
    VizletId
);
item_id!(
    /// A HoloFrame's id.
    HoloFrameId
);
item_id!(
    /// The id of an item in the database: a Vizlet, a HoloFrame, or something in the User Library.
    /// A Vizlet's is its [`VizletId`], and a HoloFrame's its [`HoloFrameId`].
    ItemId
);

impl From<VizletId> for ItemId {
    fn from(id: VizletId) -> ItemId {
        ItemId(id.0)
    }
}

impl From<HoloFrameId> for ItemId {
    fn from(id: HoloFrameId) -> ItemId {
        ItemId(id.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_ids_differ() {
        assert_ne!(SynapseId::generate(), SynapseId::generate());
    }
}
