//! Process-lifetime app cache evidence for the existing startup UI worker.
//! These are observed outcome events, not unique assets, previous-run hits,
//! driver-internal cache telemetry, or an indication that loading is complete.
//! There are no denominators, percentages, estimates or inputs here.
use super::{blobs, manifest};
use std::sync::atomic::Ordering;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum WarmManifest {
    #[default]
    Unobserved,
    Matched,
    Absent,
    Rejected,
    Unreadable,
    Disabled,
    NoPersistentScope,
    IdentityUnavailable,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct StartupCacheActivity {
    /// Successful decoded translation cache returns. May include this run.
    pub(crate) shader_cache_returns: Option<u64>,
    /// There is no authoritative successful fresh-shader counter in this build.
    pub(crate) shader_fresh_successes: Option<u64>,
    /// Successful native create with app blob from any origin (file, pending,
    /// retained). This includes pipeline_file_accepts, never sum the two.
    pub(crate) pipeline_any_blob_accepts: Option<u64>,
    /// Existing file bytes supplied to native create which returned a PSO.
    pub(crate) pipeline_file_accepts: Option<u64>,
    /// Successful native create(None), not proof of a fresh driver compile.
    pub(crate) pipeline_without_blob: Option<u64>,
    /// Released without creating a PSO when an app blob was already noticed.
    /// Existing policy also recognizes queued writer bytes and manifest skips.
    pub(crate) pipeline_blob_skips: Option<u64>,
    /// Recipe metadata skips; a subset of pipeline_blob_skips, no native object implied.
    pub(crate) manifest_skips: Option<u64>,
    /// First metadata observation only, never proof of a loaded asset.
    pub(crate) manifest: WarmManifest,
}

fn some_nonzero(n: u64) -> Option<u64> {
    (n != 0).then_some(n)
}

fn from_observed(
    shader_cache_returns: u64, pipeline_any_blob_accepts: u64, pipeline_file_accepts: u64,
    pipeline_without_blob: u64, pipeline_blob_skips: u64, manifest_skips: u64, manifest: &str,
) -> StartupCacheActivity {
    let manifest = match manifest {
        "matching_manifest_metadata" => WarmManifest::Matched,
        "manifest_file_absent" => WarmManifest::Absent,
        "rejected_header_or_scope" => WarmManifest::Rejected,
        "manifest_read_failed" => WarmManifest::Unreadable,
        "mode_off" => WarmManifest::Disabled,
        "no_persistent_blob_scope" => WarmManifest::NoPersistentScope,
        "manifest_identity_unavailable" => WarmManifest::IdentityUnavailable,
        _ => WarmManifest::Unobserved,
    };
    StartupCacheActivity {
        shader_cache_returns: some_nonzero(shader_cache_returns),
        shader_fresh_successes: None,
        pipeline_any_blob_accepts: some_nonzero(pipeline_any_blob_accepts),
        pipeline_file_accepts: some_nonzero(pipeline_file_accepts),
        pipeline_without_blob: some_nonzero(pipeline_without_blob),
        pipeline_blob_skips: some_nonzero(pipeline_blob_skips),
        manifest_skips: some_nonzero(manifest_skips),
        manifest,
    }
}

/// Independently sampled existing counters, read only. Poll from the
/// existing publisher; do not use as a renderer lifecycle/phase signal.
/// Zero/non-observation remains unavailable on the display.
pub(crate) fn snapshot() -> StartupCacheActivity {
    let (shader_cache_returns, _) = crate::shader_cache::counts();
    from_observed(
        shader_cache_returns,
        blobs::LOADED.load(Ordering::Relaxed),
        blobs::startup_file_accepts(),
        blobs::MADE.load(Ordering::Relaxed),
        blobs::PASSED_OVER.load(Ordering::Relaxed),
        manifest::SKIPPED.load(Ordering::Relaxed),
        manifest::first_load_observation(),
    )
}

#[cfg(test)]
#[path = "startup_cache_activity_tests.rs"]
mod tests;
