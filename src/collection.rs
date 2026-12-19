//! Collection seam validation entrypoints (D3/D5/D10).
//!
//! 采集正交化新增的字段（`content_kinds` / `work_spec_schema_versions` /
//! `AgentLocalCollection` 多字段结果）在契约层已有类型方法；这里把它们收口成
//! `ValidationError` 的稳定 code，供网关状态上报入口与其他 seam 消费者共用。

use wist_api::status::AgentStatusReport;
use wist_contracts::capability_report::LogsCapabilities;
use wist_contracts::local_work::{
    AgentLocalCollection, AgentLocalWork, collection_prerequisites, collection_reason_kind,
    collection_result, collection_status, collection_target_status,
};
use wist_contracts::work::{WORK_SPEC_SCHEMA_VERSIONS, content_kind};

use crate::ValidationError;

/// 校验状态上报里的采集能力与 `local_work` 实测结果。
pub fn validate_agent_status_report(report: &AgentStatusReport) -> Result<(), ValidationError> {
    if let Some(capabilities) = report.logs_capabilities.as_ref() {
        validate_logs_capabilities(capabilities)?;
    }
    if let Some(local_work) = report.local_work.as_ref() {
        validate_agent_local_work(local_work)?;
    }
    Ok(())
}

/// 校验 `LogsCapabilities` 的 D3/D5 闭集字段（旧 agentd 空集合合法）。
pub fn validate_logs_capabilities(capabilities: &LogsCapabilities) -> Result<(), ValidationError> {
    for kind in &capabilities.content_kinds {
        if !content_kind::is_valid(kind) {
            return Err(ValidationError::new("invalid_content_kind"));
        }
    }
    for version in &capabilities.work_spec_schema_versions {
        if !WORK_SPEC_SCHEMA_VERSIONS.contains(&version.as_str()) {
            return Err(ValidationError::new("invalid_work_spec_schema_version"));
        }
    }
    Ok(())
}

/// 校验本机工作视图中的全部常驻采集结果。
pub fn validate_agent_local_work(local_work: &AgentLocalWork) -> Result<(), ValidationError> {
    for entry in &local_work.standing {
        if let Some(collection) = entry.collection.as_ref() {
            validate_agent_local_collection(collection)?;
        }
    }
    Ok(())
}

/// 校验一条采集面结果的多字段模型（D10）。
pub fn validate_agent_local_collection(
    collection: &AgentLocalCollection,
) -> Result<(), ValidationError> {
    if !collection.status.trim().is_empty() && !collection_status::is_valid(&collection.status) {
        return Err(ValidationError::new("invalid_collection_status"));
    }
    if !collection.prerequisites.trim().is_empty()
        && !collection_prerequisites::is_valid(&collection.prerequisites)
    {
        return Err(ValidationError::new("invalid_collection_prerequisites"));
    }
    if !collection.result.trim().is_empty() && !collection_result::is_valid(&collection.result) {
        return Err(ValidationError::new("invalid_collection_result"));
    }
    for reason in &collection.reasons {
        if !collection_reason_kind::is_valid(&reason.kind) {
            return Err(ValidationError::new("invalid_collection_reason_kind"));
        }
    }
    for target in &collection.targets {
        if target.target_ref.trim().is_empty() {
            return Err(ValidationError::new("missing_collection_target_ref"));
        }
        if !collection_target_status::is_valid(&target.status) {
            return Err(ValidationError::new("invalid_collection_target_status"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use wist_contracts::local_work::{
        AgentLocalCollectionTarget, AgentLocalStandingWork, CollectionReason,
    };

    fn valid_collection() -> AgentLocalCollection {
        AgentLocalCollection {
            prerequisites: collection_prerequisites::READY.to_string(),
            result: collection_result::PARTIAL.to_string(),
            reasons: vec![CollectionReason {
                kind: collection_reason_kind::TRUNCATED.to_string(),
                subject: "input".to_string(),
                detail: String::new(),
            }],
            observed_at: "2026-12-19T00:00:00Z".to_string(),
            status: collection_status::DEGRADED.to_string(),
            detail: String::new(),
            targets: vec![AgentLocalCollectionTarget {
                target_ref: "pg:127.0.0.1:5432".to_string(),
                resource_ref: "pg".to_string(),
                status: collection_target_status::SUCCEEDED.to_string(),
                last_error: None,
            }],
        }
    }

    fn valid_report() -> AgentStatusReport {
        AgentStatusReport {
            agent_id: "agent-1".to_string(),
            instance_id: "inst-1".to_string(),
            version: "0.71.0".to_string(),
            memory_bytes: None,
            cpu_percent: None,
            cpu_cores: None,
            admin_latency_ms: None,
            work_state_changes: None,
            discovery_policy_version: None,
            local_work: Some(AgentLocalWork {
                recorded_at: "2026-12-19T00:00:00Z".to_string(),
                gateway_sequence: 1,
                standing: vec![AgentLocalStandingWork {
                    work_id: "work-1".to_string(),
                    family: "DatabaseMetrics".to_string(),
                    status: "active".to_string(),
                    plan_version: 1,
                    acknowledged_version: Some(1),
                    effective_from: "2026-12-19T00:00:00Z".to_string(),
                    tasks: Vec::new(),
                    collection: Some(valid_collection()),
                }],
                one_shot: Vec::new(),
                local_inputs: Vec::new(),
                metrics_interval_seconds: None,
            }),
            uplink_state: None,
            certificate_status: None,
            machine_profile: None,
            logs_capabilities: Some(LogsCapabilities {
                content_kinds: vec![
                    content_kind::LOGS.to_string(),
                    content_kind::METRICS.to_string(),
                ],
                work_spec_schema_versions: vec!["v1".to_string(), "v2".to_string()],
                ..LogsCapabilities::default()
            }),
            investigation_capabilities: None,
            self_check_capabilities: None,
            watch_flow_capabilities: None,
            fact_extraction_capabilities: None,
            exec_capabilities: None,
            command_acks: Vec::new(),
        }
    }

    #[test]
    fn valid_status_report_and_collection_pass() {
        validate_agent_status_report(&valid_report()).expect("valid report");
    }

    #[test]
    fn logs_capabilities_closed_sets_have_stable_codes() {
        let mut capabilities = valid_report().logs_capabilities.expect("capabilities");
        capabilities.content_kinds.push("logs".to_string());
        assert_eq!(
            validate_logs_capabilities(&capabilities)
                .expect_err("unknown content kind")
                .code,
            "invalid_content_kind"
        );

        let mut capabilities = LogsCapabilities {
            work_spec_schema_versions: vec!["v3".to_string()],
            ..LogsCapabilities::default()
        };
        assert_eq!(
            validate_logs_capabilities(&capabilities)
                .expect_err("unknown schema")
                .code,
            "invalid_work_spec_schema_version"
        );
        capabilities.work_spec_schema_versions.clear();
        validate_logs_capabilities(&capabilities).expect("empty legacy capabilities");
    }

    type CollectionCase = (&'static str, fn(&mut AgentLocalCollection));

    #[test]
    fn local_collection_closed_sets_and_targets_have_stable_codes() {
        let cases: Vec<CollectionCase> = vec![
            ("invalid_collection_status", |c| {
                c.status = "bogus".to_string()
            }),
            ("invalid_collection_prerequisites", |c| {
                c.prerequisites = "bogus".to_string()
            }),
            ("invalid_collection_result", |c| {
                c.result = "bogus".to_string()
            }),
            ("invalid_collection_reason_kind", |c| {
                c.reasons[0].kind = "bogus".to_string()
            }),
            ("missing_collection_target_ref", |c| {
                c.targets[0].target_ref.clear()
            }),
            ("invalid_collection_target_status", |c| {
                c.targets[0].status = "bogus".to_string()
            }),
        ];
        for (expected, mutate) in cases {
            let mut collection = valid_collection();
            mutate(&mut collection);
            let err =
                validate_agent_local_collection(&collection).expect_err("invalid local collection");
            assert_eq!(err.code, expected);
        }
    }

    #[test]
    fn status_report_delegates_to_nested_validators() {
        let mut report = valid_report();
        report
            .logs_capabilities
            .as_mut()
            .expect("capabilities")
            .content_kinds
            .push("bogus".to_string());
        assert_eq!(
            validate_agent_status_report(&report)
                .expect_err("invalid capabilities")
                .code,
            "invalid_content_kind"
        );

        let mut report = valid_report();
        report.local_work.as_mut().expect("local work").standing[0]
            .collection
            .as_mut()
            .expect("collection")
            .result = "bogus".to_string();
        assert_eq!(
            validate_agent_status_report(&report)
                .expect_err("invalid local work")
                .code,
            "invalid_collection_result"
        );
    }
}
