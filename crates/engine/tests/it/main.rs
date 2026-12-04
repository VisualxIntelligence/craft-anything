//! One integration-test executable avoids linking the same dependencies for every feature.

mod android_manifest_coverage;
mod asar_extraction_limits;
mod bundle_record_identity;
mod byte_search_order;
mod call_path_identity;
mod car_tree_completeness;
mod cli_signature_warnings;
mod deep_stop;
mod deep_stop_for;
mod firmware_filesystem_outputs;
mod firmware_member_completeness;
mod firmware_nested_zip;
mod firmware_zip_output_budget;
mod ghidra_memory;
mod input_boundaries;
mod input_bundle_boundaries;
mod keyed_archive_pagination;
mod native_function_body_blocks;
mod project_incremental_refresh;
mod text_read_coverage;
