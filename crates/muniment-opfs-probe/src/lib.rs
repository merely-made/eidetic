pub mod churn;
pub mod fault;
pub mod idb_keys;
#[cfg(target_arch = "wasm32")]
pub mod indexeddb_range;
#[cfg(target_arch = "wasm32")]
pub mod opfs_backend;
pub mod redb_backend;
#[cfg(target_arch = "wasm32")]
mod worker;
pub mod workload;

use serde::{Deserialize, Serialize};

pub use churn::{ChurnShape, GenerationCheck};
pub use fault::{FaultCounters, FaultPlan};
pub use workload::{BenchBackend, Phase, Workload, WorkloadOutcome};

pub const SCHEMA: &str = "muniment.opfs-probe/v1";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProbeCommand {
    InMemorySmoke,
    OpfsRoundTrip {
        path: String,
        reset: bool,
        commits: u32,
        #[serde(default)]
        shape: ChurnShape,
        #[serde(default)]
        two_phase_commit: bool,
    },
    Churn {
        path: String,
        reset: bool,
        commits: u32,
        #[serde(default)]
        shape: ChurnShape,
        #[serde(default)]
        two_phase_commit: bool,
        #[serde(default)]
        yield_between_commits: bool,
    },
    Progress { path: String },
    Reopen {
        path: String,
        #[serde(default)]
        shape: ChurnShape,
    },
    Fault {
        path: String,
        plan: FaultPlan,
        commits: u32,
        #[serde(default)]
        shape: ChurnShape,
        #[serde(default)]
        two_phase_commit: bool,
    },
    Hold {
        path: String,
        reset: bool,
        hold_ms: u32,
        #[serde(default)]
        shape: ChurnShape,
    },
    TryOpen { path: String },
    Import { path: String, url: String },
    Export { path: String },
    Digest { path: String },
    Bench {
        backend: BenchBackend,
        workload: Workload,
        name: String,
        reset: bool,
    },
    Remove { path: String },
    StagedCreate {
        path: String,
        #[serde(default)]
        plan: FaultPlan,
        commits: u32,
        #[serde(default)]
        shape: ChurnShape,
        #[serde(default)]
        two_phase_commit: bool,
        #[serde(default)]
        cut_before_promote: bool,
        #[serde(default)]
        announce_promote: bool,
    },
    Exists { path: String },
    AsciiContract { name: String },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IoStats {
    pub reads: u64,
    pub writes: u64,
    pub set_lens: u64,
    pub syncs: u64,
    pub bytes_read: u64,
    pub bytes_written: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OpenReport {
    pub opened: bool,
    pub error: Option<String>,
    pub error_kind: Option<String>,
    pub open_ms: f64,
    pub repair_invoked: bool,
    pub repair_callbacks: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmokeReport {
    pub ok: bool,
    pub blobs: u32,
    pub ms: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoundTripReport {
    pub open: OpenReport,
    pub generations_committed: u64,
    pub file_len: u64,
    pub io: IoStats,
    pub ms: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChurnReport {
    pub open: OpenReport,
    pub start_generation: u64,
    pub commits_completed: u32,
    pub last_generation: u64,
    pub file_len: u64,
    pub io: IoStats,
    pub ms: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProgressReport {
    pub path: String,
    pub committed: Option<u64>,
    pub committing: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReopenReport {
    pub open: OpenReport,
    pub integrity_ok: Option<bool>,
    pub integrity_error: Option<String>,
    pub check: Option<GenerationCheck>,
    pub file_len: u64,
    pub io: IoStats,
    pub ms: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaultReport {
    pub plan: FaultPlan,
    pub open: OpenReport,
    pub commits_completed: u32,
    pub failed_generation: Option<u64>,
    pub error: Option<String>,
    pub further_commit_refused: Option<bool>,
    pub counters: FaultCounters,
    pub reopen: ReopenReport,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HoldReport {
    pub open: OpenReport,
    pub generation: u64,
    pub held_ms: f64,
    pub closed_cleanly: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TryOpenReport {
    pub open: OpenReport,
    pub dom_exception: Option<String>,
    pub generation: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportReport {
    pub path: String,
    pub url: String,
    pub bytes: u64,
    pub blake3: String,
    pub ms: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExportReport {
    pub path: String,
    pub bytes: u64,
    pub blake3: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StagedCreateReport {
    pub path: String,
    pub staging_path: String,
    pub plan: FaultPlan,
    pub atomic_move: Option<bool>,
    pub staged_ok: bool,
    pub commits_completed: u32,
    pub counters: FaultCounters,
    pub error: Option<String>,
    pub promoted: bool,
    pub final_exists: bool,
    pub final_len: u64,
    pub reopen: Option<ReopenReport>,
    pub staging_left: bool,
    pub staging_len: u64,
    pub ok: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AsciiContractReport {
    pub refused: Vec<(String, bool)>,
    pub ascii_still_works: bool,
    pub apply_left_nothing: bool,
    pub final_keys: Vec<String>,
    pub ok: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExistsReport {
    pub path: String,
    pub exists: bool,
    pub len: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DigestReport {
    pub open: OpenReport,
    pub integrity_ok: Option<bool>,
    pub generation: u64,
    pub digest: String,
    pub keys: u64,
    pub file_len: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BenchReport {
    pub backend: BenchBackend,
    pub workload: Workload,
    pub outcome: WorkloadOutcome,
    pub phases: Vec<Phase>,
    pub total_ms: f64,
    pub io: Option<IoStats>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "report", rename_all = "snake_case")]
pub enum ProbeReport {
    InMemorySmoke(SmokeReport),
    OpfsRoundTrip(RoundTripReport),
    Churn(ChurnReport),
    Progress(ProgressReport),
    Reopen(ReopenReport),
    Fault(FaultReport),
    Hold(HoldReport),
    TryOpen(TryOpenReport),
    Import(ImportReport),
    Export(ExportReport),
    Digest(DigestReport),
    Bench(BenchReport),
    StagedCreate(StagedCreateReport),
    Exists(ExistsReport),
    AsciiContract(AsciiContractReport),
    Removed { path: String, existed: bool },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_round_trip_through_json() {
        let commands = vec![
            ProbeCommand::InMemorySmoke,
            ProbeCommand::Reopen {
                path: "muniment-probe/a.redb".into(),
                shape: ChurnShape::default(),
            },
            ProbeCommand::Fault {
                path: "p".into(),
                plan: FaultPlan {
                    short_write_at: Some(3),
                    ..FaultPlan::default()
                },
                commits: 4,
                shape: ChurnShape::default(),
                two_phase_commit: true,
            },
            ProbeCommand::Bench {
                backend: BenchBackend::IndexedDb,
                workload: Workload::LargeBlobs,
                name: "bench".into(),
                reset: true,
            },
        ];
        for command in commands {
            let json = serde_json::to_string(&command).unwrap();
            assert_eq!(
                serde_json::from_str::<ProbeCommand>(&json).unwrap(),
                command
            );
        }
    }

    #[test]
    fn commands_reject_unknown_controls() {
        let json = r#"{"command":"reopen","path":"p","product_default":true}"#;
        assert!(serde_json::from_str::<ProbeCommand>(json).is_err());
    }

    #[test]
    fn reopen_defaults_its_shape() {
        let json = r#"{"command":"reopen","path":"p"}"#;
        let command: ProbeCommand = serde_json::from_str(json).unwrap();
        assert_eq!(
            command,
            ProbeCommand::Reopen {
                path: "p".into(),
                shape: ChurnShape::default()
            }
        );
    }
}
