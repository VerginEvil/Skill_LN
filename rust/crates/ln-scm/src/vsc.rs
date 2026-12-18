use std::path::Path;
use serde::{Deserialize, Serialize};

use ln_jca::{
    escape_xml, BdeExecutionMode, BdeFilter, BdeParams, ComparisonOperator, FilterExpression,
    HttpClient, JcaBdeManager, LogicalOperator,
};

use crate::build::resolve_dev_connection_and_context;
use crate::scm_engine::ScmError;
use crate::xml_tree::{extract_xml_fault, parse_xml_to_tree};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VscEnabledStatus {
    pub enabled: bool,
    pub raw_xml: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VscListItem {
    pub warning_id: String,
    pub message_id: String,
    pub component_name: String,
    pub component_type: String,
    pub accepted: String,
    pub blocking: bool,
    pub priority: String,
    pub location: String,
    pub element: String,
    pub reason: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VscMessageHelp {
    pub message_id: String,
    pub help_text: String,
    pub raw_xml: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VscWarningActionResult {
    pub action: String,
    pub warning_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub success: bool,
    pub raw_xml: String,
}

fn ensure_no_vsc_fault(resp_xml: &str, op: &str) -> Result<(), ScmError> {
    if let Some(fault) = extract_xml_fault(resp_xml) {
        return Err(ScmError::ServerExecution {
            component_name: "VSC".to_string(),
            operation: op.to_string(),
            message: fault,
            raw_response: resp_xml.to_string(),
        });
    }
    Ok(())
}

/// Checks whether Verification of Source Code (VSC) is enabled via `VSC.isVSCEnabled` (`SHOW`, `_dev`).
pub async fn vsc_is_enabled(
    client: &HttpClient,
    project_name: &str,
    activity_dir: Option<&Path>,
) -> Result<VscEnabledStatus, ScmError> {
    let (context_xml, eff_cp) = resolve_dev_connection_and_context(activity_dir, project_name);
    let mgr = JcaBdeManager::new(client, &eff_cp);
    let resp_xml = mgr
        .execute(&BdeParams {
            bde_name: "VSC".to_string(),
            method_name: "isVSCEnabled".to_string(),
            mode: Some(BdeExecutionMode::Show),
            request_xml: Some("<VSC/>".to_string()),
            context_xml,
            ..Default::default()
        })
        .await?;

    ensure_no_vsc_fault(&resp_xml, "isVSCEnabled")?;

    let enabled = if let Ok(tree) = parse_xml_to_tree(&resp_xml) {
        let val = tree
            .find_text("isEnabled")
            .or_else(|| tree.find_text("isVSCEnabled"))
            .or_else(|| tree.find_text("enabled"))
            .or_else(|| tree.find_text("result"))
            .or_else(|| tree.find_text("RetVal"))
            .unwrap_or(tree.text.trim());
        matches!(
            val.trim().to_ascii_lowercase().as_str(),
            "true" | "yes" | "1"
        )
    } else {
        matches!(
            resp_xml.trim().to_ascii_lowercase().as_str(),
            "true" | "yes" | "1"
        )
    };

    Ok(VscEnabledStatus {
        enabled,
        raw_xml: resp_xml,
    })
}

/// Lists VSC warnings via `VSC.List` (`LIST`, `_dev`), optionally filtered by
/// `VSC.componentName` and `VSC.componentType`.
pub async fn vsc_list(
    client: &HttpClient,
    comp_type: Option<&str>,
    comp_name: Option<&str>,
    project_name: &str,
    activity_dir: Option<&Path>,
) -> Result<Vec<VscListItem>, ScmError> {
    let (context_xml, eff_cp) = resolve_dev_connection_and_context(activity_dir, project_name);
    let mut exprs = Vec::new();
    if let Some(cname) = comp_name.map(str::trim).filter(|s| !s.is_empty()) {
        exprs.push(FilterExpression::Comparison {
            operator: ComparisonOperator::Eq,
            attribute: "VSC.componentName".to_string(),
            value: cname.to_string(),
        });
    }
    if let Some(ctype) = comp_type.map(str::trim).filter(|s| !s.is_empty()) {
        exprs.push(FilterExpression::Comparison {
            operator: ComparisonOperator::Eq,
            attribute: "VSC.componentType".to_string(),
            value: ctype.to_ascii_lowercase(),
        });
    }
    let filter = match exprs.len() {
        0 => None,
        1 => Some(BdeFilter::with_expression(exprs.remove(0))),
        _ => Some(BdeFilter::with_expression(FilterExpression::Logical {
            operator: LogicalOperator::And,
            expressions: exprs,
        })),
    };

    let mgr = JcaBdeManager::new(client, &eff_cp);
    let resp_xml = mgr
        .execute(&BdeParams {
            bde_name: "VSC".to_string(),
            method_name: "List".to_string(),
            mode: Some(BdeExecutionMode::Show),
            request_xml: Some("<VSC></VSC>".to_string()),
            filter,
            context_xml,
            ..Default::default()
        })
        .await?;

    ensure_no_vsc_fault(&resp_xml, "List")?;

    let mut items = Vec::new();
    if let Ok(tree) = parse_xml_to_tree(&resp_xml) {
        let mut nodes = tree.find_all("VSC");
        if nodes.is_empty() {
            nodes = tree.find_all("warning");
        }
        for n in nodes {
            let field = |key: &str| -> String {
                n.attr(key)
                    .or_else(|| n.child_text(key))
                    .unwrap_or("")
                    .trim()
                    .to_string()
            };
            let warning_id = field("warningID");
            let message_id = field("messageID");
            let component_name = field("componentName");
            let component_type = field("componentType");
            let message = n
                .child_text("message")
                .or_else(|| n.child_text("description"))
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| n.text.trim())
                .to_string();

            if warning_id.is_empty()
                && message_id.is_empty()
                && component_name.is_empty()
                && message.is_empty()
            {
                continue;
            }

            let blocking_str = field("blocking");
            let blocking = matches!(
                blocking_str.to_ascii_lowercase().as_str(),
                "true" | "yes" | "1"
            );

            items.push(VscListItem {
                warning_id,
                message_id,
                component_name,
                component_type,
                accepted: field("accepted"),
                blocking,
                priority: field("priority"),
                location: field("location"),
                element: field("element"),
                reason: field("acceptionReason"),
                message,
            });
        }
    }

    Ok(items)
}

/// Fetches detailed help documentation for a VSC message ID via `VSC.getVSCMessageHelp` (`SHOW`, `_dev`).
pub async fn vsc_get_message_help(
    client: &HttpClient,
    message_id: &str,
    project_name: &str,
    activity_dir: Option<&Path>,
) -> Result<VscMessageHelp, ScmError> {
    let mid = message_id.trim();
    if mid.is_empty() {
        return Err(ScmError::Other(
            "VSC message_id must not be empty for getVSCMessageHelp.".to_string(),
        ));
    }

    let (context_xml, eff_cp) = resolve_dev_connection_and_context(activity_dir, project_name);
    let req_xml = format!("<VSC><messageID>{}</messageID></VSC>", escape_xml(mid));
    let mgr = JcaBdeManager::new(client, &eff_cp);
    let resp_xml = mgr
        .execute(&BdeParams {
            bde_name: "VSC".to_string(),
            method_name: "getVSCMessageHelp".to_string(),
            mode: Some(BdeExecutionMode::Show),
            request_xml: Some(req_xml),
            context_xml,
            ..Default::default()
        })
        .await?;

    ensure_no_vsc_fault(&resp_xml, "getVSCMessageHelp")?;

    let help_text = if let Ok(tree) = parse_xml_to_tree(&resp_xml) {
        tree.find_text("helpText")
            .or_else(|| tree.find_text("messageHelp"))
            .or_else(|| tree.find_text("help"))
            .or_else(|| tree.find_text("description"))
            .or_else(|| tree.find_text("VSC"))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| tree.text.trim().to_string())
    } else {
        resp_xml.trim().to_string()
    };

    Ok(VscMessageHelp {
        message_id: mid.to_string(),
        help_text,
        raw_xml: resp_xml,
    })
}

#[allow(clippy::too_many_arguments)]
async fn execute_vsc_warning_mutation(
    client: &HttpClient,
    action: &str,
    method_name: &str,
    warning_id: &str,
    reason: Option<&str>,
    confirm: bool,
    project_name: &str,
    activity_dir: Option<&Path>,
) -> Result<VscWarningActionResult, ScmError> {
    if !confirm {
        return Err(ScmError::Other(format!(
            "[SAFETY_GATE_TIER3] VSC.{method_name} is a Tier 3 server mutation; pass explicit confirmation (--confirm / confirm=true) to proceed."
        )));
    }
    let wid = warning_id.trim();
    if wid.is_empty() {
        return Err(ScmError::Other(format!(
            "VSC warning_id must not be empty for {method_name}."
        )));
    }
    let reason_trimmed = reason.map(str::trim).filter(|s| !s.is_empty());
    if action == "accept" && reason_trimmed.is_none() {
        return Err(ScmError::Other(
            "VSC AcceptWarning requires a non-empty acceptance reason (--reason / reason).".to_string(),
        ));
    }

    let (context_xml, eff_cp) = resolve_dev_connection_and_context(activity_dir, project_name);
    let reason_xml = reason_trimmed
        .map(|r| format!("<acceptionReason>{}</acceptionReason>", escape_xml(r)))
        .unwrap_or_default();
    let req_xml = format!(
        "<VSC><warningID>{}</warningID>{reason_xml}</VSC>",
        escape_xml(wid)
    );

    let mgr = JcaBdeManager::new(client, &eff_cp);
    let resp_xml = mgr
        .execute(&BdeParams {
            bde_name: "VSC".to_string(),
            method_name: method_name.to_string(),
            mode: Some(BdeExecutionMode::Show),
            request_xml: Some(req_xml),
            context_xml,
            ..Default::default()
        })
        .await?;

    ensure_no_vsc_fault(&resp_xml, method_name)?;

    Ok(VscWarningActionResult {
        action: action.to_string(),
        warning_id: wid.to_string(),
        reason: reason_trimmed.map(ToString::to_string),
        success: true,
        raw_xml: resp_xml,
    })
}

/// Accepts a VSC warning via `VSC.AcceptWarning` (`SHOW`, `_dev`), gated by Tier 3 confirmation.
/// Emits `<VSC><warningID>%id</warningID><acceptionReason>%reason</acceptionReason></VSC>`.
pub async fn vsc_accept_warning(
    client: &HttpClient,
    warning_id: &str,
    reason: &str,
    confirm: bool,
    project_name: &str,
    activity_dir: Option<&Path>,
) -> Result<VscWarningActionResult, ScmError> {
    execute_vsc_warning_mutation(
        client,
        "accept",
        "AcceptWarning",
        warning_id,
        Some(reason),
        confirm,
        project_name,
        activity_dir,
    )
    .await
}

/// Declines a VSC warning via `VSC.DeclineWarning` (`SHOW`, `_dev`), gated by Tier 3 confirmation.
pub async fn vsc_decline_warning(
    client: &HttpClient,
    warning_id: &str,
    reason: Option<&str>,
    confirm: bool,
    project_name: &str,
    activity_dir: Option<&Path>,
) -> Result<VscWarningActionResult, ScmError> {
    execute_vsc_warning_mutation(
        client,
        "decline",
        "DeclineWarning",
        warning_id,
        reason,
        confirm,
        project_name,
        activity_dir,
    )
    .await
}
