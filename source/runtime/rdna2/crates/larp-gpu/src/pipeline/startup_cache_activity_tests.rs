use super::*;

fn sample(shader_cache_returns: u64, pipeline_file_accepts: u64,
          pipeline_without_blob: u64, manifest_skips: u64, manifest: &str) -> StartupCacheActivity {
    from_observed(shader_cache_returns, pipeline_file_accepts, pipeline_file_accepts,
                  pipeline_without_blob, manifest_skips, manifest_skips, manifest)
}

#[test]
fn unobserved_does_not_manufacture_zeroes_or_a_total() {
    assert_eq!(sample(0,0,0,0,"not_observed"), StartupCacheActivity::default());
}

#[test]
fn existing_warm_metadata_is_not_a_shader_or_pso_completion() {
    let v=sample(0,0,0,110,"matching_manifest_metadata");
    assert_eq!(v.manifest, WarmManifest::Matched);
    assert_eq!(v.manifest_skips,Some(110));
    assert_eq!(v.shader_cache_returns,None);
    assert_eq!(v.pipeline_file_accepts,None);
    assert_eq!(v.pipeline_without_blob,None);
}

#[test]
fn translated_cache_returns_and_native_pipeline_wins_stay_distinct() {
    let v=sample(22,7,3,4,"matching_manifest_metadata");
    assert_eq!(v.shader_cache_returns,Some(22));
    assert_eq!(v.shader_fresh_successes,None);
    assert_eq!(v.pipeline_file_accepts,Some(7));
    assert_eq!(v.pipeline_without_blob,Some(3));
    assert_eq!(v.manifest_skips,Some(4));
}

#[test]
fn unbacked_native_return_is_not_cache_reuse_or_shader_creation() {
    let v=sample(0,0,2,0,"no_persistent_blob_scope");
    assert_eq!(v.manifest,WarmManifest::NoPersistentScope);
    assert_eq!(v.pipeline_file_accepts,None);
    assert_eq!(v.pipeline_without_blob,Some(2));
    assert_eq!(v.shader_fresh_successes,None);
}

#[test]
fn all_guarded_manifest_first_observations_are_explicit() {
    for (raw, expected) in [
        ("not_observed",WarmManifest::Unobserved),
        ("matching_manifest_metadata",WarmManifest::Matched),
        ("manifest_file_absent",WarmManifest::Absent),
        ("rejected_header_or_scope",WarmManifest::Rejected),
        ("manifest_read_failed",WarmManifest::Unreadable),
        ("mode_off",WarmManifest::Disabled),
        ("no_persistent_blob_scope",WarmManifest::NoPersistentScope),
        ("manifest_identity_unavailable",WarmManifest::IdentityUnavailable),
        ("unexpected_from_future_build",WarmManifest::Unobserved)
    ] {
        assert_eq!(sample(0,0,0,0,raw).manifest,expected);
    }
}

#[test]
fn a_metadata_problem_does_not_discard_a_separate_positive_file_return() {
    let v=sample(0,9,0,0,"rejected_header_or_scope");
    assert_eq!(v.manifest,WarmManifest::Rejected);
    assert_eq!(v.pipeline_file_accepts,Some(9));
}

#[test]
fn large_counts_are_not_truncated_or_added_across_sources() {
    let v=sample(u64::MAX,2,3,4,"mode_off");
    assert_eq!(v.shader_cache_returns,Some(u64::MAX));
    assert_eq!(v.pipeline_file_accepts,Some(2));
    assert_eq!(v.pipeline_without_blob,Some(3));
    assert_eq!(v.manifest_skips,Some(4));
}

#[test]
fn field_shape_warm_work_is_visible_despite_rejected_metadata() {
    // Observed historical 94,832 overall retirements are intentionally
    // outside this socket, as is the whole 94,032 + 800 queue admission.
    let v=from_observed(19_579,10_494,0,87,84_245,0,"rejected_header_or_scope");
    assert_eq!(v.manifest,WarmManifest::Rejected);
    assert_eq!(v.shader_cache_returns,Some(19_579));
    assert_eq!(v.shader_fresh_successes,None);
    assert_eq!(v.pipeline_any_blob_accepts,Some(10_494));
    assert_eq!(v.pipeline_file_accepts,None); // not established by this broad field log
    assert_eq!(v.pipeline_without_blob,Some(87));
    assert_eq!(v.pipeline_blob_skips,Some(84_245));
    assert_eq!(v.manifest_skips,None);
}
