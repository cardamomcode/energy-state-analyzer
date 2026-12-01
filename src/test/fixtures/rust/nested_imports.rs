// One nested tree naming eleven items from four modules; no module supplies ten of them.
use crate::harness::{
    external::{Launch, PreparationControl, Settle, Settlement},
    process::LaunchSpec,
    sbx::{
        client::{CreateOutcome, LocalClient, RecordedIntent},
        MountAccess, SandboxAgent, SandboxName,
    },
};

fn launch() -> u32 {
    1
}
