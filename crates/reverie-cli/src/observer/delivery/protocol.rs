use reverie_core::delivery::{Completion, Denial, Offer, Writer};
use reverie_core::projection::{Envelope, revision};
use serde::{Deserialize, Serialize};

/// Private to the winning IPC peer. Never passed in argv, emitted by status,
/// or included in either the spark envelope or the export journal.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Proof {
    pub generation: u64,
    pub writer: Writer,
    pub owner: String,
    pub lease_id: String,
}

impl Proof {
    pub fn hash(&self) -> String {
        revision(&serde_json::to_string(self).expect("fixed private context"))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "op", deny_unknown_fields)]
pub(crate) enum Request {
    Offer,
    Acquire {
        writer: Writer,
        scope: Option<String>,
    },
    Claim {
        writer: Writer,
        scope: Option<String>,
        offer_id: u64,
    },
    Renew {
        context: Proof,
    },
    Release {
        context: Proof,
    },
    Feedback {
        context: Proof,
        spark: u64,
        outcome: Completion,
    },
    Failed {
        context: Proof,
        spark: u64,
    },
    Disconnect {
        context: Proof,
    },
    Reconcile {
        generation: u64,
        stopped: bool,
        completion: Completion,
    },
    Pause {
        seconds: Option<u64>,
    },
    Resume,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "status")]
pub(crate) enum Reply {
    Available {
        offer: Option<Offer>,
    },
    Granted {
        context: Proof,
        lease_s: u64,
        envelope: Option<Box<Envelope>>,
    },
    Renewed {
        deadline: u64,
    },
    Completed {
        generation: u64,
        completion: Completion,
        completed_at: u64,
    },
    Updated,
    Denied {
        reason: Denial,
    },
}

impl From<Denial> for Reply {
    fn from(reason: Denial) -> Self {
        Self::Denied { reason }
    }
}
