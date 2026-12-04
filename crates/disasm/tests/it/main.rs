//! One integration-test executable avoids linking the same dependencies for every feature.

mod a32_reglist_effects;
mod a64_address_proofs;
mod a64_cmn_condition;
mod a64_control_registers;
mod a64_discarded_results;
mod a64_exclusive_value_flow;
mod arm_pc_literal_refs;
mod dataflow_mode_registers;
mod overran_xrefs;
mod pseudo_call_arg_deps;
mod pseudo_indirect_call_target;
mod pseudo_memory_overlap;
mod pseudo_string_slice_offsets;
mod regression_a32_conditional_calls;
mod sbpf_ja32_and_jumps;
mod thumb_symbol_and_pointer_targets;
mod value_flow_node_budget;
mod versioned_import_arity;
