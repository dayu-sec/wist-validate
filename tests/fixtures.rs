use std::fs;
use std::path::PathBuf;

use wist_api::action_plan::{AckStatus, ActionPlanAck, DispatchActionPlan};
use wist_api::action_result::{ReportActionResult, ResultAttestation};
use wist_contracts::action_plan::ActionPlan;
use wist_contracts::action_result::{
    ActionOutputs, ActionResult, FinalStatus, StepRecord, StepStatus,
};
use wist_contracts::agent_state::AgentRuntimeState;
use wist_contracts::capability_report::LogsCapabilities;
use wist_contracts::local_work::AgentLocalCollection;
use wist_validate::action_plan::validate_action_plan;
use wist_validate::action_result::validate_action_result;
use wist_validate::collection::{validate_agent_local_collection, validate_logs_capabilities};
use wist_validate::gateway::{
    validate_action_plan_ack, validate_dispatch_action_plan, validate_report_action_result,
};
use wist_validate::state::validate_execution_state;

fn fixture_text(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(relative);
    fs::read_to_string(path).expect("read fixture")
}

#[test]
fn action_plan_valid_fixture_passes() {
    let fixture: ActionPlan =
        serde_json::from_str(&fixture_text("contracts/action-plan/valid/basic.json"))
            .expect("deserialize action plan fixture");

    validate_action_plan(&fixture).expect("valid action plan");
}

#[test]
fn action_plan_invalid_kind_fixture_fails() {
    let fixture: ActionPlan =
        serde_json::from_str(&fixture_text("contracts/action-plan/invalid/bad-kind.json"))
            .expect("deserialize action plan fixture");

    let err = validate_action_plan(&fixture).expect_err("invalid action plan");
    assert_eq!(err.code, "invalid_kind");
}

#[test]
fn action_plan_invalid_window_fixture_fails() {
    let fixture: ActionPlan = serde_json::from_str(&fixture_text(
        "contracts/action-plan/invalid/expired-window.json",
    ))
    .expect("deserialize action plan fixture");

    let err = validate_action_plan(&fixture).expect_err("invalid action plan");
    assert_eq!(err.code, "expired_or_non_increasing_window");
}

#[test]
fn action_plan_invalid_step_kind_fixture_fails() {
    let fixture: ActionPlan = serde_json::from_str(&fixture_text(
        "contracts/action-plan/invalid/bad-step-kind.json",
    ))
    .expect("deserialize action plan fixture");

    let err = validate_action_plan(&fixture).expect_err("invalid action plan");
    assert_eq!(err.code, "invalid_step_kind");
}

#[test]
fn action_result_valid_fixture_passes() {
    let fixture: ActionResult =
        serde_json::from_str(&fixture_text("contracts/action-result/valid/basic.json"))
            .expect("deserialize action result fixture");

    validate_action_result(&fixture).expect("valid action result");
}

#[test]
fn action_result_invalid_fixture_fails() {
    let fixture: ActionResult = serde_json::from_str(&fixture_text(
        "contracts/action-result/invalid/missing-step-records.json",
    ))
    .expect("deserialize action result fixture");

    let err = validate_action_result(&fixture).expect_err("invalid action result");
    assert_eq!(err.code, "missing_step_records");
}

#[test]
fn collection_valid_fixtures_pass() {
    let capabilities: LogsCapabilities = serde_json::from_str(&fixture_text(
        "contracts/collection/valid/logs-capabilities.json",
    ))
    .expect("deserialize capabilities fixture");
    validate_logs_capabilities(&capabilities).expect("valid logs capabilities");

    let collection: AgentLocalCollection = serde_json::from_str(&fixture_text(
        "contracts/collection/valid/local-collection.json",
    ))
    .expect("deserialize collection fixture");
    validate_agent_local_collection(&collection).expect("valid local collection");
}

#[test]
fn collection_invalid_fixtures_have_stable_codes() {
    let capabilities: LogsCapabilities = serde_json::from_str(&fixture_text(
        "contracts/collection/invalid/logs-capabilities-unknown-content-kind.json",
    ))
    .expect("deserialize capabilities fixture");
    let err = validate_logs_capabilities(&capabilities).expect_err("invalid content kind");
    assert_eq!(err.code, "invalid_content_kind");

    let collection: AgentLocalCollection = serde_json::from_str(&fixture_text(
        "contracts/collection/invalid/local-collection-unknown-result.json",
    ))
    .expect("deserialize collection fixture");
    let err = validate_agent_local_collection(&collection).expect_err("invalid collection result");
    assert_eq!(err.code, "invalid_collection_result");
}

#[test]
fn runtime_state_valid_fixture_passes() {
    let fixture: AgentRuntimeState =
        serde_json::from_str(&fixture_text("contracts/state/runtime-valid.json"))
            .expect("deserialize runtime state fixture");

    validate_execution_state(&fixture).expect("valid runtime state");
}

fn sample_action_result(final_status: FinalStatus) -> ActionResult {
    ActionResult {
        api_version: "v1".to_string(),
        kind: "action_result".to_string(),
        action_id: "act_001".to_string(),
        execution_id: "exec_001".to_string(),
        request_id: Some("req_001".to_string()),
        final_status,
        exit_reason: None,
        step_records: vec![StepRecord {
            step_id: "step_collect".to_string(),
            attempt: 1,
            op: Some("process.list".to_string()),
            status: StepStatus::Succeeded,
            started_at: "2026-04-12T10:00:00Z".to_string(),
            finished_at: Some("2026-04-12T10:00:01Z".to_string()),
            duration_ms: Some(1),
            error_code: None,
            stdout_summary: None,
            stderr_summary: None,
            resource_usage: None,
        }],
        outputs: ActionOutputs::default(),
        resource_usage: None,
        started_at: Some("2026-04-12T10:00:00Z".to_string()),
        finished_at: Some("2026-04-12T10:00:01Z".to_string()),
    }
}

fn sample_action_plan() -> ActionPlan {
    serde_json::from_str(&fixture_text("contracts/action-plan/valid/basic.json"))
        .expect("deserialize action plan fixture")
}

fn sample_report_action_result() -> ReportActionResult {
    let result = sample_action_result(FinalStatus::Succeeded);
    ReportActionResult::new(
        "rep_001".to_string(),
        result.action_id.clone(),
        1,
        result.final_status,
        result.execution_id.clone(),
        "sha256:abc123".to_string(),
        "agent-001".to_string(),
        "instance-001".to_string(),
        ResultAttestation {
            result_digest: "sha256:def456".to_string(),
            signature: "sig_dev_placeholder".to_string(),
            issued_by: "dev-placeholder:agent-001".to_string(),
            attested_at: "2026-04-12T10:00:02Z".to_string(),
        },
        "2026-04-12T10:00:03Z".to_string(),
        result,
    )
}

#[test]
fn dispatch_action_plan_valid_fixture_passes() {
    let fixture = DispatchActionPlan::new("dsp_001".to_string(), sample_action_plan());

    validate_dispatch_action_plan(&fixture).expect("valid dispatch envelope");
}

#[test]
fn report_action_result_valid_fixture_passes() {
    let fixture = sample_report_action_result();

    validate_report_action_result(&fixture).expect("valid report envelope");
}

#[test]
fn report_action_result_with_mismatched_final_status_fails() {
    let mut fixture = sample_report_action_result();
    fixture.final_status = FinalStatus::Failed;

    let err = validate_report_action_result(&fixture).expect_err("invalid report envelope");
    assert_eq!(err.code, "mismatched_final_status");
}

#[test]
fn report_action_result_with_mismatched_execution_id_fails() {
    let mut fixture = sample_report_action_result();
    fixture.execution_id = "exec_other".to_string();

    let err = validate_report_action_result(&fixture).expect_err("invalid report envelope");
    assert_eq!(err.code, "mismatched_execution_id");
}

#[test]
fn action_plan_ack_queued_without_queue_position_fails() {
    let fixture = ActionPlanAck {
        api_version: "v1".to_string(),
        kind: "action_plan_ack".to_string(),
        dispatch_id: "dsp_001".to_string(),
        action_id: "act_001".to_string(),
        plan_digest: "sha256:abc123".to_string(),
        agent_id: "agent-001".to_string(),
        instance_id: "instance-001".to_string(),
        execution_id: Some("exec_001".to_string()),
        ack_status: AckStatus::Queued,
        reason_code: None,
        reason_message: None,
        queue_position: None,
        received_at: "2026-04-12T10:00:00Z".to_string(),
        acknowledged_at: "2026-04-12T10:00:01Z".to_string(),
    };

    let err = validate_action_plan_ack(&fixture).expect_err("invalid ack envelope");
    assert_eq!(err.code, "missing_queue_position");
}

#[test]
fn action_plan_ack_accepted_with_queue_position_fails() {
    let fixture = ActionPlanAck {
        api_version: "v1".to_string(),
        kind: "action_plan_ack".to_string(),
        dispatch_id: "dsp_001".to_string(),
        action_id: "act_001".to_string(),
        plan_digest: "sha256:abc123".to_string(),
        agent_id: "agent-001".to_string(),
        instance_id: "instance-001".to_string(),
        execution_id: Some("exec_001".to_string()),
        ack_status: AckStatus::Accepted,
        reason_code: None,
        reason_message: None,
        queue_position: Some(1),
        received_at: "2026-04-12T10:00:00Z".to_string(),
        acknowledged_at: "2026-04-12T10:00:01Z".to_string(),
    };

    let err = validate_action_plan_ack(&fixture).expect_err("invalid ack envelope");
    assert_eq!(err.code, "queue_position_not_allowed_for_accepted");
}

#[test]
fn action_result_succeeded_with_failed_step_fails() {
    let mut fixture = sample_action_result(FinalStatus::Succeeded);
    fixture.step_records[0].status = StepStatus::Failed;
    fixture.exit_reason = Some("exec_exit_1".to_string());

    let err = validate_action_result(&fixture).expect_err("invalid action result");
    assert_eq!(err.code, "succeeded_result_has_exit_reason");
}

#[test]
fn action_result_rejected_with_success_step_fails() {
    let fixture = sample_action_result(FinalStatus::Rejected);

    let err = validate_action_result(&fixture).expect_err("invalid action result");
    assert_eq!(err.code, "rejected_result_has_success_step");
}

#[test]
fn action_result_timed_out_without_timed_out_step_fails() {
    let fixture = sample_action_result(FinalStatus::TimedOut);

    let err = validate_action_result(&fixture).expect_err("invalid action result");
    assert_eq!(err.code, "timed_out_result_has_no_timed_out_step");
}

#[test]
fn action_result_cancelled_without_cancelled_step_fails() {
    let fixture = sample_action_result(FinalStatus::Cancelled);

    let err = validate_action_result(&fixture).expect_err("invalid action result");
    assert_eq!(err.code, "cancelled_result_has_no_cancelled_step");
}

#[test]
fn action_result_failed_without_failed_step_fails_when_only_cancelled() {
    let mut fixture = sample_action_result(FinalStatus::Failed);
    fixture.step_records[0].status = StepStatus::Cancelled;
    fixture.exit_reason = Some("cancelled_by_agent".to_string());

    let err = validate_action_result(&fixture).expect_err("invalid action result");
    assert_eq!(err.code, "failed_result_has_no_failed_step");
}

#[test]
fn action_result_failed_without_failed_step_fails_when_only_timed_out() {
    let mut fixture = sample_action_result(FinalStatus::Failed);
    fixture.step_records[0].status = StepStatus::TimedOut;
    fixture.exit_reason = Some("agentd_total_timeout".to_string());

    let err = validate_action_result(&fixture).expect_err("invalid action result");
    assert_eq!(err.code, "failed_result_has_no_failed_step");
}
