use std::path::{Path, PathBuf};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use ln_jca::client::{ConnectOptions, HttpClient};
use ln_model::path_resolver::split_component_name;
use ln_scm::activity::{
    bootstrap_local_activity, clean_activity_components, clean_remote_activity,
    create_remote_activity, find_component_file, list_remote_activities,
    move_activity_components, open_remote_activity, ComponentRef, CreateActivityOptions,
};
use ln_scm::build::{compile_component, deploy_test, prepare_end_activity};
use ln_scm::save::{save_component, SaveComponentOptions};
use ln_scm::code_intel::{
    compile_source_adhoc, get_call_hierarchy, get_related_script_components, open_declaration,
    search_server_pattern,
};
use ln_scm::context::{ActivityDotProject, WorkspaceContext};
use ln_scm::explorer::{
    browse_components, clone_component, get_component, inspect_component_with_options,
    sync_reference, sync_reference_with_options, InspectOptions,
};
use ln_scm::project::{get_software_project_details, list_software_projects};
use ln_scm::revision_diff::{
    diff_component, generate_report_on_server, get_component_revision, list_component_revisions,
};
use ln_scm::scm_engine::{
    checkin_activity_with_options, checkin_component_with_options, checkout_activity, checkout_component,
    CheckinOptions,
    is_extension_component, put_component, uncheckout_component,
};
use ln_scm::vsc::{
    vsc_accept_warning, vsc_decline_warning, vsc_get_message_help, vsc_is_enabled, vsc_list,
};

use crate::commands::{
    collect_batch_put_targets, create_single_xml_component, execute_batch_put,
    resolve_activity_path, validate_and_push_components, write_generated_tde_file,
};
use crate::mcp::envelope::{format_mcp_response, make_envelope};
use crate::mcp::schemas::*;
use crate::mcp::server::JcaSessionPool;

fn tool_entry<T: schemars::JsonSchema>(name: &str, description: &str) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": schema_for_tool::<T>(),
    })
}

pub fn list_registered_tools() -> Vec<Value> {
    vec![
        tool_entry::<ListEnvironmentsArgs>(
            "ln_list_environments",
            "Lists configured Infor LN customer workspaces, cloud environments, and connection status.",
        ),
        tool_entry::<LoginArgs>(
            "ln_login",
            "Authenticates with Infor CloudSuite SSO, registers Windows oob protocol, captures authorization code via multi-channel auto-detect, and saves active tokens.",
        ),
        tool_entry::<ConnectArgs>(
            "ln_connect",
            "Imports .ionapi credentials and synchronizes Eclipse global and workspace connectivity preferences.",
        ),
        tool_entry::<ExploreProjectsArgs>(
            "ln_explore_projects",
            "Explores remote Infor LN Applications and Software Projects via Headless JCA.",
        ),
        tool_entry::<ExploreActivitiesArgs>(
            "ln_explore_activities",
            "Explores remote Activities under a specific Infor LN Software Project.",
        ),
        tool_entry::<ExploreComponentsArgs>(
            "ln_explore_components",
            "Browses components on server across all 12 types (table, session, domain, library, etc.).",
        ),
        tool_entry::<CreateActivityArgs>(
            "ln_create_activity",
            "Creates a remote Activity under a Software Project and bootstraps local activity folder structure.",
        ),
        tool_entry::<CleanActivityArgs>(
            "ln_clean_activity",
            "Recovers stuck locks or workareas on LN server for a specific Activity.",
        ),
        tool_entry::<GetComponentArgs>(
            "ln_get_component",
            "Fetches a component from server (inspects in-memory, downloads Read-Only into local activity, or syncs to .reference/<type>/ and updates .ln_dd_cache.json).",
        ),
        tool_entry::<SyncReferenceArgs>(
            "ln_sync_reference",
            "Downloads standard/custom tables, domains, sessions, or read-only extensions into .reference/<type>/ and indexes .tbl/.dmn schemas into .ln_dd_cache.json.",
        ),
        tool_entry::<CheckoutComponentArgs>(
            "ln_checkout_component",
            "Locks component on server into activity and downloads editable XML. Hard-blocks Extension Modeler tx* objects.",
        ),
        tool_entry::<UncheckoutComponentArgs>(
            "ln_uncheckout_component",
            "Reverts component lock on server and restores local read-only copy.",
        ),
        tool_entry::<PutComponentArgs>(
            "ln_put_component",
            "Uploads modified component XML to server Activity workarea via DR_*.Put while preserving CheckedOut state.",
        ),
        tool_entry::<CompileComponentArgs>(
            "ln_compile_component",
            "Compiles a single component on the LN server without checking it in.",
        ),
        tool_entry::<SaveComponentArgs>(
            "ln_save_component",
            "Eclipse Ctrl+S save-build parity: Injects optional 4GL, fast pre-validates, runs DR_*.Put to Activity VRC preserving CheckedOut, compiles compilable types, syncs metadata/lock-safe .markers, and optionally runs VSC.",
        ),
        tool_entry::<CheckinComponentArgs>(
            "ln_checkin_component",
            "Puts component and checks in with comment to update server and enable LN UI Cloud testing.",
        ),
        tool_entry::<CheckoutActivityArgs>(
            "ln_checkout_activity",
            "Batch Check-Out for all components in an activity ordered by architectural dependency. Halts immediately on first failure without blind rollback.",
        ),
        tool_entry::<CheckinActivityArgs>(
            "ln_checkin_activity",
            "Batch Check-In for all modified components in an activity with a single comment. Automatically segregates Extension Modeler components (ADR 0006). Halts immediately on first failure without blind rollback.",
        ),
        tool_entry::<CreateComponentArgs>(
            "ln_create_component",
            "Creates one of the 12 Infor LN Studio components and registers it in .admin SCM.",
        ),
        tool_entry::<CloneComponentArgs>(
            "ln_clone_component",
            "Clones a standard or custom component into a renamed custom component in target activity.",
        ),
        tool_entry::<ValidateActivityArgs>(
            "ln_validate_activity",
            "Performs 4-layer validation across activity components (.admin, XML structure, cross-references, 4GL scripts).",
        ),
        tool_entry::<DeployTestArgs>(
            "ln_deploy_test",
            "Runs split test deployment pipeline on server: compile-only (default safe mode: Put -> Compile -> VSC -> CheckIn) or schema-crdd (adds CRDD & CreateTables with lock warning).",
        ),
        tool_entry::<PrepareEndActivityArgs>(
            "ln_prepare_end_activity",
            "Pre-commit readiness verifier. Validates all activity components, clean working tree, and generates handoff report.",
        ),
        tool_entry::<SyncActivityArgs>(
            "ln_sync_activity",
            "Post-End-Activity VRC sync. Refreshes server-committed components (Read-Only + compact XML + admin.after_get) while preserving locally CheckedOut/Dirty files.",
        ),
        tool_entry::<EndActivityArgs>(
            "ln_end_activity",
            "Hard-blocked pre-commit boundary gate. Infor LN Studio human review is required before activity finalization.",
        ),
        tool_entry::<VscArgs>(
            "ln_vsc",
            "Verification of Source Code (VSC) lifecycle suite: Tier 1 check/list/help and Tier 3 confirmation-gated accept/decline.",
        ),
        tool_entry::<ProjectActivityArgs>(
            "ln_project_activity",
            "Consolidated tool for Software Projects and Activities (project_info, list_activities, new_activity, open_activity, clean_activity, move_components, clean_components).",
        ),
        tool_entry::<CodeIntelligenceArgs>(
            "ln_code_intelligence",
            "Consolidated tool for FglStudio code intelligence, remote compilation, related-component discovery, and server report generation (search_server, call_hierarchy, open_declaration, compile_source, related_components, generate_report_server).",
        ),
        tool_entry::<VersionDiffArgs>(
            "ln_version_diff",
            "Consolidated tool for server revision history and structural diff (list_revisions, get_revision, diff_component).",
        ),
        tool_entry::<AdhocCompileArgs>(
            "ln_adhoc_compile",
            "Ad-Hoc Server Compile via FglStudio.compileSource in BDE mode (compiles 4GL code snippet directly on server bic6.2 without modifying workspace files or SCM state).",
        ),
        tool_entry::<FnSearchArgs>(
            "ln_fn_search",
            "Instant offline search across 2,266 Infor LN bshell API signatures, includes, and Cloud Multi-Tenant Trust flags.",
        ),
        tool_entry::<DocSearchArgs>(
            "ln_doc_search",
            "Searches Infor LN Programmer's Guide, Extensions, OData, BII/BOD, Public Interfaces, AFS, Dev Tools, and LN Studio manuals (from ./knowledge or ln-kb.db).",
        ),
        tool_entry::<DocReadArgs>(
            "ln_doc_read",
            "Reads a full documentation page or line range from ./knowledge or ln-kb.db.",
        ),
        tool_entry::<Audit4glArgs>(
            "ln_audit_4gl",
            "Runs the 38-rule offline 4GL, DAL 2, Extension Modeler, and Cloud governance static auditor on a file or directory.",
        ),
    ]
}

fn parse_args<T: DeserializeOwned>(name: &str, arguments: &Value) -> Result<T, Value> {
    let normalized = if arguments.is_null() {
        json!({})
    } else {
        arguments.clone()
    };
    serde_json::from_value::<T>(normalized)
        .map_err(|e| mcp_err(name, &format!("Invalid arguments for '{name}': {e}")))
}

fn trim_opt(opt: &Option<String>) -> Option<&str> {
    opt.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

fn mcp_ok(name: &str, data: Value, msg: &str) -> Value {
    format_mcp_response(make_envelope(name, data, msg, "success"), false)
}

fn mcp_err(name: &str, msg: &str) -> Value {
    format_mcp_response(make_envelope(name, Value::Null, msg, "error"), true)
}

fn arg_str<'a>(arguments: &'a Value, key: &str) -> Option<&'a str> {
    arguments
        .get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn parse_mcp_component_refs(val: Option<&Value>) -> Vec<ComponentRef> {
    let Some(v) = val else {
        return Vec::new();
    };
    if let Some(arr) = v.as_array() {
        return arr
            .iter()
            .filter_map(|item| {
                let ctype = item.get("type").and_then(|x| x.as_str())?;
                let cname = item.get("name").and_then(|x| x.as_str())?;
                Some(ComponentRef {
                    comp_type: ctype.trim().to_lowercase(),
                    name: cname.trim().to_string(),
                })
            })
            .collect();
    }
    if let Some(raw) = v.as_str() {
        return raw
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|item| {
                if let Some((ct, nm)) = item.split_once(':') {
                    ComponentRef {
                        comp_type: ct.trim().to_lowercase(),
                        name: nm.trim().to_string(),
                    }
                } else {
                    ComponentRef {
                        comp_type: "table".to_string(),
                        name: item.to_string(),
                    }
                }
            })
            .collect();
    }
    Vec::new()
}

async fn maybe_disconnect(client: &HttpClient, is_pooled: bool) {
    if !is_pooled {
        let _ = client.disconnect_all().await;
    }
}

async fn mcp_resolve_ctx_and_client(
    arguments: &Value,
    pool: Option<&JcaSessionPool>,
) -> Result<(WorkspaceContext, HttpClient, bool), String> {
    let ws_str = arg_str(arguments, "workspace").or_else(|| arg_str(arguments, "workspace_dir"));
    let act_str = arg_str(arguments, "activity").or_else(|| arg_str(arguments, "source_activity"));
    let ep_str = arg_str(arguments, "endpoint");
    let tok_str = arg_str(arguments, "access_token");

    let ws_opt = ws_str.map(Path::new);
    let act_opt = act_str.map(Path::new);

    let mut ctx = match WorkspaceContext::discover(ws_opt, act_opt) {
        Ok(c) => c,
        Err(e) => {
            if let Some(ep) = ep_str {
                let ws_dir = ws_opt
                    .map(Path::to_path_buf)
                    .or_else(|| act_opt.and_then(|p| p.parent().map(Path::to_path_buf)))
                    .unwrap_or_else(|| PathBuf::from("."));
                WorkspaceContext {
                    workspace_dir: ws_dir,
                    env_name: ws_str.unwrap_or("MCP").to_string(),
                    endpoint_url: ep.to_string(),
                    company: "0".to_string(),
                    default_activity_dir: act_opt.map(Path::to_path_buf),
                }
            } else {
                return Err(e.to_string());
            }
        }
    };

    if let Some(ep) = ep_str {
        ctx.endpoint_url = ep.to_string();
    }

    if let Some(p) = pool {
        if let Some(existing) = p.get_existing(&ctx.workspace_dir, &ctx.endpoint_url).await {
            if let Some(tok) = tok_str {
                if !tok.is_empty() && existing.get_access_token() != tok {
                    existing.set_access_token(tok);
                }
            } else if let Ok(fresh) = ctx.build_authenticated_client().await {
                let fresh_tok = fresh.get_access_token();
                if !fresh_tok.is_empty() && existing.get_access_token() != fresh_tok {
                    existing.set_access_token(&fresh_tok);
                }
            }
            ctx.attach_reactive_401_if_configured(&existing, None);
            existing.set_default_company(&ctx.company);
            return Ok((ctx, existing, true));
        }

        let fresh = if let Some(tok) = tok_str {
            let c = HttpClient::new(&ctx.endpoint_url, tok);
            c.set_default_company(&ctx.company);
            ctx.attach_reactive_401_if_configured(&c, None);
            c
        } else {
            ctx.build_authenticated_client()
                .await
                .map_err(|e| e.to_string())?
        };
        let pooled = p
            .get_or_insert_with_client(&ctx.workspace_dir, &fresh, &ctx.company)
            .await;
        return Ok((ctx, pooled, true));
    }

    let client = if let Some(tok) = tok_str {
        let c = HttpClient::new(&ctx.endpoint_url, tok);
        c.set_default_company(&ctx.company);
        ctx.attach_reactive_401_if_configured(&c, None);
        c
    } else {
        ctx.build_authenticated_client()
            .await
            .map_err(|e| e.to_string())?
    };

    Ok((ctx, client, false))
}

pub async fn execute_tool(name: &str, arguments: &Value) -> Value {
    Box::pin(execute_tool_with_pool(name, arguments, None)).await
}

pub async fn execute_tool_with_pool(
    name: &str,
    arguments: &Value,
    pool: Option<&JcaSessionPool>,
) -> Value {
    match name {
        "ln_list_environments" => {
            let _args = match parse_args::<ListEnvironmentsArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let mut envs = Vec::new();
            if let Some(docs) = dirs::document_dir() {
                let ws_base = docs.join("workspace_lnstudio");
                if let Ok(entries) = std::fs::read_dir(ws_base) {
                    for e in entries.flatten() {
                        let p = e.path();
                        if p.is_dir() && p.join(".metadata").exists() {
                            if let Some(nm) = p.file_name().and_then(|s| s.to_str()) {
                                if !envs.contains(&nm.to_string()) {
                                    envs.push(nm.to_string());
                                }
                            }
                        }
                    }
                }
            }
            if let Some(home) = dirs::home_dir() {
                let ln_dir = home.join(".ln_studio").join("tokens");
                if let Ok(entries) = std::fs::read_dir(ln_dir) {
                    for e in entries.flatten() {
                        let p = e.path();
                        if p.extension().is_some_and(|ext| ext == "json") {
                            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                                if !envs.contains(&stem.to_string()) {
                                    envs.push(stem.to_string());
                                }
                            }
                        }
                    }
                }
            }
            mcp_ok(
                name,
                json!({ "workspaces": envs }),
                &format!("Found {} workspaces", envs.len()),
            )
        }

        "ln_login" => {
            let args = match parse_args::<LoginArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            if args.register_protocol_only {
                let ok = crate::commands::register_oob_protocol_handler();
                return if ok {
                    mcp_ok(name, json!({ "protocol_registered": true }), "Protocol registered")
                } else {
                    mcp_err(name, "Registration failed")
                };
            }

            let ws_arg = trim_opt(&args.workspace);
            let ionapi_arg = trim_opt(&args.ionapi_file);
            let (ws_owned, discovered_ctx) = match crate::commands::resolve_login_context_with_home(
                None,
                ws_arg,
                ionapi_arg,
                None,
            ) {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e.to_string()),
            };
            let ws = ws_owned.as_str();
            let tok_dir = ln_auth::ln_studio_data_dir().join("tokens");
            let tok_mgr = ln_auth::OAuth2TokenManager::new(Some(tok_dir.clone()));
            let cfg_opt = crate::commands::resolve_ionapi_for_login(ws, ionapi_arg, discovered_ctx.as_ref(), None);
            let daemon_ws_dir: Option<PathBuf> = discovered_ctx
                .as_ref()
                .map(|c| c.workspace_dir.clone())
                .or_else(|| crate::commands::resolve_ws_override_path(ws_arg).filter(|p| p.is_dir()));
            if let Some(ip) = ionapi_arg {
                if let Some(ref c) = cfg_opt {
                    crate::commands::persist_ionapi_to_home_cloudenv(ws, c, None);
                    let _ = crate::commands::persist_ionapi_copy(ws, Path::new(ip), None);
                }
            }

            if args.check_only {
                let mut st = tok_mgr.check_token_status(ws);
                if matches!(
                    st,
                    ln_auth::TokenStatus::NeedsRefresh { .. }
                        | ln_auth::TokenStatus::Expired { .. }
                        | ln_auth::TokenStatus::Missing
                ) {
                    if let Ok(Some(_tok)) = tok_mgr.get_valid_token(ws, cfg_opt.as_ref()).await {
                        if let Some(ref c) = cfg_opt {
                            crate::commands::sync_prefs_after_token(discovered_ctx.as_ref(), ws, c);
                        }
                        st = tok_mgr.check_token_status(ws);
                    }
                }
                let is_valid = matches!(st, ln_auth::TokenStatus::Valid { .. });
                let exp = match st {
                    ln_auth::TokenStatus::Valid { expires_in, .. }
                    | ln_auth::TokenStatus::NeedsRefresh { expires_in, .. }
                    | ln_auth::TokenStatus::Expired { expires_in } => expires_in,
                    ln_auth::TokenStatus::Missing => 0.0,
                };
                let st_name = match st {
                    ln_auth::TokenStatus::Valid { .. } => "valid",
                    ln_auth::TokenStatus::NeedsRefresh { .. } => "needs_refresh",
                    ln_auth::TokenStatus::Expired { .. } => "expired",
                    ln_auth::TokenStatus::Missing => "missing",
                };
                let ionapi_resolved = cfg_opt.is_some();
                let mut payload = json!({
                    "workspace": ws,
                    "status": st_name,
                    "valid": is_valid,
                    "expires_in": exp,
                    "ionapi_resolved": ionapi_resolved
                });
                if !is_valid && !ionapi_resolved {
                    if let Some(obj) = payload.as_object_mut() {
                        obj.insert(
                            "hint".to_string(),
                            json!(ln_auth::format_missing_ionapi_error(ws, st_name)),
                        );
                    }
                }
                return mcp_ok(name, payload, "Workspace auth status");
            }

            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "workspace": ws, "authenticated": true, "token_type": "Bearer" }),
                    "Authentication complete",
                );
            }

            if let Some(raw_tok) = trim_opt(&args.access_token) {
                let tok = match tok_mgr.ingest_direct_token(
                    ws,
                    raw_tok,
                    trim_opt(&args.refresh_token),
                    args.expires_in,
                    cfg_opt.as_ref(),
                ) {
                    Ok(t) => t,
                    Err(e) => return mcp_err(name, &e.to_string()),
                };
                if let Some(ref c) = cfg_opt {
                    crate::commands::sync_prefs_after_token(discovered_ctx.as_ref(), ws, c);
                }
                if let Some(ref dws) = daemon_ws_dir {
                    if let Some(p) = pool {
                        p.update_token_for_workspace(dws, &tok.access_token).await;
                    }
                    let _ = ln_daemon::DaemonClient::new(Some(dws))
                        .update_token(&tok.access_token)
                        .await;
                }
                return mcp_ok(
                    name,
                    json!({
                        "workspace": ws,
                        "authenticated": true,
                        "status": "authenticated",
                        "source": "direct_token",
                        "expires_in": tok.expires_in,
                        "expires_at": tok.expires_at,
                    }),
                    "Cached direct access token and hot-swapped active sessions",
                );
            }

            let code_arg = trim_opt(&args.code);
            let redirect_arg = trim_opt(&args.redirect_url);
            if code_arg.is_some() || redirect_arg.is_some() || args.exchange_pending {
                let auth_code = if let Some(raw) = redirect_arg.or(code_arg) {
                    match ln_auth::extract_auth_code_from_input(raw) {
                        Ok(c) => c,
                        Err(e) => return mcp_err(name, &e.to_string()),
                    }
                } else if let Some(c) = tok_mgr.read_pending_code_for_env(ws, None, 600.0) {
                    c
                } else {
                    return mcp_err(name, &format!("No pending OOB code captured for '{}'", ws));
                };
                let cfg = match cfg_opt {
                    Some(c) => c,
                    None => return mcp_err(name, &ln_auth::format_missing_ionapi_error(ws, "code_exchange")),
                };
                match tok_mgr.exchange_authorization_code(&cfg, &auth_code, None).await {
                    Ok(tok) => {
                        let _ = tok_mgr.save_token(ws, tok.clone());
                        tok_mgr.clear_pending_auth_files(ws);
                        if let Some(ip) = ionapi_arg {
                            crate::commands::persist_ionapi_to_home_cloudenv(ws, &cfg, None);
                            let _ = crate::commands::persist_ionapi_copy(ws, Path::new(ip), None);
                        }
                        crate::commands::sync_prefs_after_token(discovered_ctx.as_ref(), ws, &cfg);
                        if let Some(ref dws) = daemon_ws_dir {
                            if let Some(p) = pool {
                                p.update_token_for_workspace(dws, &tok.access_token).await;
                            }
                            let _ = ln_daemon::DaemonClient::new(Some(dws))
                                .update_token(&tok.access_token)
                                .await;
                        }
                        return mcp_ok(
                            name,
                            json!({ "workspace": ws, "authenticated": true, "status": "authenticated", "expires_in": tok.expires_in }),
                            "Exchanged authorization code",
                        );
                    }
                    Err(e) => return mcp_err(name, &format!("Authorization code exchange failed: {e}")),
                }
            }

            match tok_mgr.get_valid_token(ws, cfg_opt.as_ref()).await {
                Ok(Some(tok)) => {
                    if let Some(ref c) = cfg_opt {
                        crate::commands::sync_prefs_after_token(discovered_ctx.as_ref(), ws, c);
                    }
                    if let Some(ref dws) = daemon_ws_dir {
                        if let Some(p) = pool {
                            p.update_token_for_workspace(dws, &tok.access_token).await;
                        }
                        let _ = ln_daemon::DaemonClient::new(Some(dws))
                            .update_token(&tok.access_token)
                            .await;
                    }
                    return mcp_ok(
                        name,
                        json!({ "workspace": ws, "authenticated": true, "status": "valid", "expires_in": tok.expires_in }),
                        "Authentication valid",
                    );
                }
                Ok(None) => {}
                Err(e) => return mcp_err(name, &format!("OAuth2 authentication failed: {e}")),
            }

            if let Some(cfg) = cfg_opt {
                let state = ln_auth::generate_oauth_state();
                let auth_url = tok_mgr.build_authorization_url(&cfg, None, Some(&state));
                let _ = tok_mgr.save_pending_auth_session(ws, &state, ionapi_arg);
                return mcp_err(
                    name,
                    &format!(
                        "{}\nTwo-step MCP completion: call ln_login with redirect_url/code or exchange_pending=true.",
                        ln_auth::format_auth_alert_banner(ws, Some(&auth_url))
                    ),
                );
            }

            let rep = ln_auth::check_auth_status(ws, Some(tok_dir), None);
            mcp_err(name, &ln_auth::format_missing_ionapi_error(ws, &rep.status))
        }

        "ln_connect" => {
            let args = match parse_args::<ConnectArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let ws_arg = trim_opt(&args.workspace);
            let discovered_ctx = ws_arg
                .and_then(|w| crate::commands::resolve_ws_override_path(Some(w)))
                .and_then(|p| WorkspaceContext::discover(Some(&p), None).ok())
                .or_else(|| WorkspaceContext::discover(None, None).ok());
            let ws_owned = if let Some(ref ctx) = discovered_ctx {
                ctx.env_name.clone()
            } else if let Some(w) = ws_arg {
                w.to_string()
            } else {
                return mcp_err(name, "Workspace could not be discovered");
            };
            let ws = ws_owned.as_str();
            let ionapi = trim_opt(&args.ionapi_file).unwrap_or("");
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "workspace": ws, "ionapi_file": ionapi, "connected": true }),
                    "Preferences synchronized",
                );
            }

            if !ionapi.is_empty() {
                let path = Path::new(ionapi);
                if !path.exists() {
                    return mcp_err(name, &format!(".ionapi file not found: {ionapi}"));
                }
                let cfg = match ln_auth::IonapiConfig::load_from_path(path) {
                    Ok(c) => c,
                    Err(e) => return mcp_err(name, &format!("Invalid .ionapi: {e}")),
                };
                crate::commands::persist_ionapi_to_home_cloudenv(ws, &cfg, None);
                if let Err(e) = crate::commands::persist_ionapi_copy(ws, path, None) {
                    return mcp_err(name, &format!("Failed to persist .ionapi copy: {e}"));
                }
                if let Some(ref ctx) = discovered_ctx {
                    let conn_prefs = ctx.workspace_dir.join(".metadata/.plugins/org.eclipse.core.runtime/.settings/com.infor.erpln.jca.connectivity.prefs");
                    if conn_prefs.exists() {
                        if let Err(e) = ln_auth::sync_connectivity_prefs(&conn_prefs, ws, &cfg, None) {
                            return mcp_err(name, &format!("Failed to sync connectivity.prefs: {e}"));
                        }
                    }
                }
            }

            match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok((ctx, client, is_pooled)) => {
                    let conn_res = client
                        .connect(&ConnectOptions {
                            company: Some(ctx.company.clone()),
                            ..Default::default()
                        })
                        .await;
                    maybe_disconnect(&client, is_pooled).await;
                    match conn_res {
                        Ok(r) => mcp_ok(
                            name,
                            json!({
                                "workspace": ws,
                                "endpoint": ctx.endpoint_url,
                                "ionapi_file": ionapi,
                                "conid": r.conid,
                                "connected": true
                            }),
                            "Connected to JCA endpoint",
                        ),
                        Err(e) => mcp_err(name, &format!("JCA connect failed: {e}")),
                    }
                }
                Err(e) => {
                    if !ionapi.is_empty() {
                        mcp_ok(
                            name,
                            json!({ "workspace": ws, "ionapi_file": ionapi, "connected": true }),
                            "Preferences synchronized",
                        )
                    } else {
                        mcp_err(name, &format!("Workspace discovery failed: {e}"))
                    }
                }
            }
        }

        "ln_explore_projects" => {
            let args = match parse_args::<ExploreProjectsArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            if args.mock {
                let projects = vec![
                    json!({ "name": "EXTce01107", "description": "Custom Extensions Project" }),
                    json!({ "name": "tcibd010", "description": "Standard Components Project" }),
                ];
                return mcp_ok(name, json!({ "projects": projects }), "Found 2 projects");
            }
            let (_ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let res = list_software_projects(&client).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(projs) => {
                    let app_filter = trim_opt(&args.application);
                    let filtered: Vec<_> = projs
                        .into_iter()
                        .filter(|p| app_filter.is_none_or(|a| p.name.to_lowercase().contains(&a.to_lowercase())))
                        .collect();
                    let count = filtered.len();
                    mcp_ok(
                        name,
                        json!({ "projects": filtered }),
                        &format!("Found {} projects", count),
                    )
                }
                Err(e) => mcp_err(name, &format!("SoftwareProject.List failed: {e}")),
            }
        }

        "ln_explore_activities" => {
            let args = match parse_args::<ExploreActivitiesArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let proj = args.project.trim();
            if args.mock {
                let acts = vec![json!({ "activity_id": "task_mcp_01", "project": proj, "status": "open" })];
                return mcp_ok(name, json!({ "activities": acts }), "Found 1 activity");
            }
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (_, proj_name, _) = resolve_activity_path(&ctx, None, Some(proj).filter(|s| !s.is_empty()));
            let res = list_remote_activities(&client, &proj_name).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(acts) => {
                    let count = acts.len();
                    mcp_ok(
                        name,
                        json!({ "project": proj_name, "activities": acts }),
                        &format!("Found {} activities", count),
                    )
                }
                Err(e) => mcp_err(name, &format!("Activity.List failed: {e}")),
            }
        }

        "ln_explore_components" => {
            let args = match parse_args::<ExploreComponentsArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let ctype = args.comp_type.trim();
            if args.mock {
                let comps = vec![json!({ "name": "txcmg010", "type": ctype, "package": "tx" })];
                return mcp_ok(name, json!({ "components": comps }), "Found 1 component");
            }
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(
                &ctx,
                trim_opt(&args.activity),
                trim_opt(&args.project),
            );
            let ctx_xml = act_opt
                .as_deref()
                .and_then(|d| ln_scm::activity::resolve_activity_context(d).0);
            let filt = trim_opt(&args.filter).unwrap_or("");
            let pkg: String = filt.chars().take(2).take_while(|c| c.is_ascii_alphabetic()).collect();
            let res = browse_components(&client, &pkg, ctype, filt, &dev_cp, ctx_xml.as_deref()).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(comps) => {
                    let count = comps.len();
                    mcp_ok(
                        name,
                        json!({ "project": proj_name, "components": comps }),
                        &format!("Found {} components", count),
                    )
                }
                Err(e) => mcp_err(name, &format!("Component browse failed: {e}")),
            }
        }

        "ln_create_activity" => {
            let args = match parse_args::<CreateActivityArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let proj = args.project.trim();
            let act_id = args.activity_id.trim();
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "project": proj, "activity_id": act_id, "created": true }),
                    "Activity created",
                );
            }
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let bootstrap = args.bootstrap_local.unwrap_or(true);
            let opts = CreateActivityOptions {
                description: trim_opt(&args.description).unwrap_or(act_id),
                assigned_to: trim_opt(&args.assigned_to).unwrap_or(""),
                auto_open: bootstrap,
                workspace_path: if bootstrap { Some(&ctx.workspace_dir) } else { None },
                ..Default::default()
            };
            let res = create_remote_activity(&client, proj, act_id, opts).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(created) => mcp_ok(name, json!(created), "Activity created"),
                Err(e) => mcp_err(name, &format!("Activity.Create failed: {e}")),
            }
        }

        "ln_clean_activity" => {
            let args = match parse_args::<CleanActivityArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let proj = args.project.trim();
            let act_id = args.activity_id.trim();
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "project": proj, "activity_id": act_id, "cleaned": true }),
                    "Activity cleaned",
                );
            }
            let (_ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let res = clean_remote_activity(&client, proj, act_id, None, false).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(ok) => mcp_ok(
                    name,
                    json!({ "project": proj, "activity_id": act_id, "cleaned": ok }),
                    "Activity cleaned",
                ),
                Err(e) => mcp_err(name, &format!("clean_remote_activity failed: {e}")),
            }
        }

        "ln_get_component" => {
            let args = match parse_args::<GetComponentArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let ctype = args.comp_type.trim();
            let cname = args.name.trim();
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "type": ctype, "name": cname, "fetched": true }),
                    "Component fetched",
                );
            }
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(
                &ctx,
                trim_opt(&args.activity),
                trim_opt(&args.project),
            );
            let dd_cache = ctx.workspace_dir.join(".ln_dd_cache.json");

            let res = if args.inspect_only {
                let (act_ctx, _) = act_opt
                    .as_deref()
                    .map(ln_scm::activity::resolve_activity_context)
                    .unwrap_or((None, dev_cp.clone()));
                let mut base_vrc = act_opt
                    .as_deref()
                    .and_then(|d| ActivityDotProject::from_activity_dir(d).ok())
                    .map(|m| m.application_release)
                    .filter(|s| !s.is_empty());
                if base_vrc.is_none() && !proj_name.is_empty() {
                    if let Ok(proj_details) = get_software_project_details(&client, &proj_name, None).await {
                        let rel = if !proj_details.application_release.trim().is_empty() {
                            proj_details.application_release
                        } else {
                            proj_details.base_vrc
                        };
                        if !rel.trim().is_empty() {
                            base_vrc = Some(rel);
                        }
                    }
                }
                inspect_component_with_options(
                    &client,
                    ctype,
                    cname,
                    &dev_cp,
                    None,
                    act_ctx.as_deref(),
                    base_vrc.as_deref(),
                    InspectOptions {
                        with_cdf: args.with_cdf,
                        with_ext: args.with_ext,
                    },
                )
                .await
                .map(|info| json!({ "mode": "inspect", "project": proj_name, "component": info }))
            } else if args.reference_only {
                sync_reference(&client, ctype, cname, &ctx.workspace_dir, Some(&dd_cache), &dev_cp)
                    .await
                    .map(|sr| json!({ "mode": "reference", "sync": sr }))
            } else {
                let dir = act_opt.unwrap_or_else(|| ctx.workspace_dir.clone());
                let meta = ActivityDotProject::from_activity_dir(&dir).ok();
                let label_uuid = meta.as_ref().map(|m| m.label.as_str()).filter(|s| !s.is_empty());
                let base_vrc = meta.as_ref().map(|m| m.application_release.as_str()).filter(|s| !s.is_empty());
                get_component(&client, ctype, cname, &dir, true, &dev_cp, Some(&dd_cache), label_uuid, base_vrc, None)
                    .await
                    .map(|saved| json!({ "mode": "get", "type": ctype, "name": cname, "saved_path": saved }))
            };
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(data) => mcp_ok(name, data, "Component fetched"),
                Err(e) => mcp_err(name, &format!("ln_get_component failed: {e}")),
            }
        }

        "ln_sync_reference" => {
            let args = match parse_args::<SyncReferenceArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let ctype = args.comp_type.as_str();
            let cname = args.name.trim();
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "type": ctype, "name": cname, "synced": true }),
                    "Reference component synchronized",
                );
            }
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (_, _, dev_cp) = resolve_activity_path(&ctx, None, trim_opt(&args.project));
            let ws_root = trim_opt(&args.workspace_dir)
                .map(PathBuf::from)
                .unwrap_or_else(|| ctx.workspace_dir.clone());
            let dd_cache = trim_opt(&args.dd_cache_path).map(PathBuf::from);
            let res = sync_reference_with_options(&client, ctype, cname, &ws_root, dd_cache.as_deref(), &dev_cp, args.with_domains).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(sr) => mcp_ok(name, json!(sr), "Reference component synchronized"),
                Err(e) => mcp_err(name, &format!("ln_sync_reference failed: {e}")),
            }
        }

        "ln_checkout_component" => {
            let args = match parse_args::<CheckoutComponentArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let ctype = args.comp_type.trim();
            let cname = args.name.trim();
            if ctype.eq_ignore_ascii_case("extension") || is_extension_component(cname) {
                return mcp_err(
                    name,
                    "ReadOnlyComponentError: Extension Modeler component is Read-Only Get per ADR 0006. SCM Check-Out is blocked.",
                );
            }
            if args.mock {
                return mcp_ok(
                    name,
                    json!({
                        "checked_out": true,
                        "receipt": format!("CheckOut receipt for {}:{}", ctype, cname)
                    }),
                    "Component checked out successfully",
                );
            }
            let act_str = args.activity.trim();
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, Some(act_str), trim_opt(&args.project));
            let dir = act_opt.unwrap_or_else(|| PathBuf::from(act_str));
            let res = checkout_component(&client, ctype, cname, &dir, &proj_name, None, Some(&dev_cp)).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(co) => mcp_ok(
                    name,
                    json!({ "checked_out": true, "path": co.path, "receipt": co.receipt }),
                    "Component checked out successfully",
                ),
                Err(e) => mcp_err(name, &format!("checkout_component failed: {e}")),
            }
        }

        "ln_uncheckout_component" => {
            let args = match parse_args::<UncheckoutComponentArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let ctype = args.comp_type.trim();
            let cname = args.name.trim();
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "uncheckout": true, "type": ctype, "name": cname }),
                    "Component check-out reverted",
                );
            }
            let act_str = args.activity.trim();
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, Some(act_str), trim_opt(&args.project));
            let dir = act_opt.unwrap_or_else(|| PathBuf::from(act_str));
            let res = uncheckout_component(&client, ctype, cname, &dir, &proj_name, None, Some(&dev_cp)).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(receipt) => mcp_ok(name, json!({ "uncheckout": true, "receipt": receipt }), "Component check-out reverted"),
                Err(e) => mcp_err(name, &format!("uncheckout_component failed: {e}")),
            }
        }

        "ln_put_component" => {
            let args = match parse_args::<PutComponentArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let act_str = args.activity.trim();
            if args.all_created || args.all_dirty {
                if args.mock {
                    return mcp_ok(
                        name,
                        json!({
                            "put": true,
                            "all_created": args.all_created,
                            "all_dirty": args.all_dirty,
                            "put_count": 0,
                            "receipts": [],
                            "skipped_extensions": []
                        }),
                        "Batch components uploaded (mock)",
                    );
                }
                let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                    Ok(v) => v,
                    Err(e) => return mcp_err(name, &e),
                };
                let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, Some(act_str), trim_opt(&args.project));
                let dir = act_opt.unwrap_or_else(|| PathBuf::from(act_str));
                let targets = match collect_batch_put_targets(&dir, args.all_created, args.all_dirty) {
                    Ok(t) => t,
                    Err(e) => {
                        maybe_disconnect(&client, is_pooled).await;
                        return mcp_err(name, &format!("ln_put_component target discovery failed: {e}"));
                    }
                };
                let res = execute_batch_put(&client, &dir, &proj_name, &dev_cp, &targets).await;
                maybe_disconnect(&client, is_pooled).await;
                return match res {
                    Ok((receipts, skipped_extensions)) => mcp_ok(
                        name,
                        json!({
                            "put": true,
                            "put_count": receipts.len(),
                            "receipts": receipts,
                            "skipped_extensions": skipped_extensions
                        }),
                        &format!("Put {} component(s) in dependency order (CheckedOut preserved)", receipts.len()),
                    ),
                    Err(e) => mcp_err(name, &format!("ln_put_component batch failed: {e}")),
                };
            }

            let ctype = match trim_opt(&args.comp_type) {
                Some(s) => s,
                None => return mcp_err(name, "Missing 'type' (or pass all_created / all_dirty)"),
            };
            let cname = match trim_opt(&args.name) {
                Some(s) => s,
                None => return mcp_err(name, "Missing 'name' (or pass all_created / all_dirty)"),
            };
            if ctype.eq_ignore_ascii_case("extension") || is_extension_component(cname) {
                return mcp_err(
                    name,
                    "ReadOnlyComponentError: Extension Modeler component is Read-Only Get per ADR 0006. SCM Put is blocked.",
                );
            }
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "put": true, "type": ctype, "name": cname, "status": "CheckedOut" }),
                    "Component uploaded (CheckedOut preserved)",
                );
            }
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, Some(act_str), trim_opt(&args.project));
            let dir = act_opt.unwrap_or_else(|| PathBuf::from(act_str));
            let res = put_component(&client, ctype, cname, &dir, &proj_name, None, Some(&dev_cp)).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(receipt) => mcp_ok(name, json!({ "put": true, "receipt": receipt }), "Component uploaded (CheckedOut preserved)"),
                Err(e) => mcp_err(name, &format!("put_component failed: {e}")),
            }
        }

        "ln_compile_component" => {
            let args = match parse_args::<CompileComponentArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let ctype = args.comp_type.trim();
            let cname = args.name.trim();
            let is_co = args.is_checked_out.unwrap_or(true);
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "success": true, "type": ctype, "name": cname, "errors": [], "warnings": [] }),
                    "Compile completed",
                );
            }
            let act_str = args.activity.trim();
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, Some(act_str), trim_opt(&args.project));
            let dir = act_opt.unwrap_or_else(|| PathBuf::from(act_str));
            let res = compile_component(&client, ctype, cname, &proj_name, Some(&dir), is_co).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(cr) => {
                    if cr.success {
                        mcp_ok(name, json!(cr), "Compile completed")
                    } else {
                        mcp_err(name, &serde_json::to_string(&cr).unwrap_or_else(|_| "Compile failed".to_string()))
                    }
                }
                Err(e) => mcp_err(name, &format!("compile_component failed: {e}")),
            }
        }

        "ln_save_component" => {
            let args = match parse_args::<SaveComponentArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let ctype = args.comp_type.trim();
            let cname = args.name.trim();
            if ctype.eq_ignore_ascii_case("extension")
                || matches!(ctype.to_ascii_lowercase().as_str(), "ess" | "est" | "esb" | "esm" | "esr")
                || is_extension_component(cname)
            {
                return mcp_err(
                    name,
                    &format!(
                        "[GET_ONLY_EXTENSION] Extension Modeler Rule (ADR 0006): '{cname}' cannot be saved or checked out via LN Studio SCM. Use LN UI session ttext1500m000 (Agent Guide-and-Paste Protocol)."
                    ),
                );
            }
            if args.mock {
                return mcp_ok(
                    name,
                    json!({
                        "success": true,
                        "type": ctype,
                        "name": cname,
                        "checked_out": true,
                        "errors_count": 0,
                        "warnings_count": 0
                    }),
                    "Component saved and compiled (mock)",
                );
            }
            let source_code = if let Some(sf) = trim_opt(&args.source_file) {
                match std::fs::read_to_string(sf) {
                    Ok(s) => Some(s),
                    Err(e) => return mcp_err(name, &format!("Failed reading source_file '{sf}': {e}")),
                }
            } else {
                args.source_code.clone()
            };
            let act_str = args.activity.trim();
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, Some(act_str), trim_opt(&args.project));
            let dir = act_opt.unwrap_or_else(|| PathBuf::from(act_str));
            let opts = SaveComponentOptions {
                comp_type: ctype.to_string(),
                comp_name: cname.to_string(),
                source_code,
                auto_checkout: args.auto_checkout,
                strict: args.strict,
                vsc: args.vsc,
                audit: args.audit,
                online_precheck: args.online_precheck,
                no_cache: args.no_cache,
                check_tiv: args.check_tiv,
                check_permissions: args.check_permissions,
                no_dependents: args.no_dependents,
                force: args.force,
            };
            let res = save_component(&client, &dir, &proj_name, &opts).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(sr) => {
                    let msg = sr.message.clone();
                    if sr.success {
                        mcp_ok(name, json!(sr), &msg)
                    } else {
                        format_mcp_response(make_envelope(name, json!(sr), &msg, "error"), true)
                    }
                }
                Err(e) => mcp_err(name, &format!("save_component failed: {e}")),
            }
        }

        "ln_checkin_component" => {
            let args = match parse_args::<CheckinComponentArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let ctype = args.comp_type.trim();
            let cname = args.name.trim();
            let comment = trim_opt(&args.comment).unwrap_or("Checked in by skill-ln");
            if ctype.eq_ignore_ascii_case("extension") || is_extension_component(cname) {
                return mcp_err(
                    name,
                    "ReadOnlyComponentError: Extension Modeler component is Read-Only Get per ADR 0006. SCM Check-In is blocked.",
                );
            }
            if args.mock {
                return mcp_ok(
                    name,
                    json!({
                        "checkin": true,
                        "receipt": format!("CheckIn receipt for {}:{} comment: {}", ctype, cname, comment)
                    }),
                    "Component checked in successfully",
                );
            }
            let act_str = args.activity.trim();
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, Some(act_str), trim_opt(&args.project));
            let dir = act_opt.unwrap_or_else(|| PathBuf::from(act_str));
            let res = checkin_component_with_options(
                &client,
                ctype,
                cname,
                &dir,
                &proj_name,
                comment,
                None,
                Some(&dev_cp),
                CheckinOptions {
                    check_vsc: args.check_vsc.unwrap_or(false),
                },
            )
            .await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(receipt) => mcp_ok(name, json!({ "checkin": true, "receipt": receipt }), "Component checked in successfully"),
                Err(e) => mcp_err(name, &format!("checkin_component failed: {e}")),
            }
        }

        "ln_checkout_activity" => {
            let args = match parse_args::<CheckoutActivityArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            if args.mock {
                return mcp_ok(name, json!({ "checked_out_count": 1 }), "Activity components checked out");
            }
            let act_str = args.activity.trim();
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, Some(act_str), trim_opt(&args.project));
            let dir = act_opt.unwrap_or_else(|| PathBuf::from(act_str));
            let res = checkout_activity(&client, &dir, &proj_name, None, Some(&dev_cp), None).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(batch) => mcp_ok(name, json!(batch), "Activity components checked out"),
                Err(e) => mcp_err(name, &format!("checkout_activity failed: {e}")),
            }
        }

        "ln_checkin_activity" => {
            let args = match parse_args::<CheckinActivityArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            if args.mock {
                return mcp_ok(name, json!({ "checkin_count": 1 }), "Activity components checked in");
            }
            let act_str = args.activity.trim();
            let comment = if args.comment.trim().is_empty() {
                "Batch check-in via skill-ln"
            } else {
                args.comment.trim()
            };
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, Some(act_str), trim_opt(&args.project));
            let dir = act_opt.unwrap_or_else(|| PathBuf::from(act_str));
            let res = checkin_activity_with_options(
                &client,
                &dir,
                &proj_name,
                comment,
                None,
                Some(&dev_cp),
                None,
                CheckinOptions {
                    check_vsc: args.check_vsc.unwrap_or(false),
                },
            )
            .await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(batch) => mcp_ok(name, json!(batch), "Activity components checked in"),
                Err(e) => mcp_err(name, &format!("checkin_activity failed: {e}")),
            }
        }

        "ln_create_component" => {
            let args = match parse_args::<CreateComponentArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let ctype = args.comp_type.trim();
            let code = args.code.trim();
            let desc = trim_opt(&args.description).unwrap_or(code);
            let act_str = args.activity.trim();
            let act_path = PathBuf::from(act_str);
            let spec_val = args.spec.map(Value::Object);

            if args.push && !args.dry_run && (ctype.eq_ignore_ascii_case("extension") || is_extension_component(code)) {
                return mcp_err(
                    name,
                    "ReadOnlyComponentError: Extension Modeler component is Read-Only Get per ADR 0006. SCM Put is blocked.",
                );
            }

            let (full, rel, xml) = match create_single_xml_component(&act_path, ctype, code, desc, spec_val.as_ref(), args.dry_run) {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &format!("ln_create_component failed: {e}")),
            };

            if args.push && !args.dry_run {
                let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                    Ok(v) => v,
                    Err(e) => return mcp_err(name, &e),
                };
                let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, Some(act_str), trim_opt(&args.project));
                let dir = act_opt.unwrap_or_else(|| act_path.clone());
                let norm_type = match ctype.to_lowercase().as_str() {
                    "bod" | "bus" => "businessobject".to_string(),
                    other => other.to_string(),
                };
                let push_res = validate_and_push_components(
                    None,
                    false,
                    Some((&client, &proj_name, &dev_cp)),
                    &dir,
                    vec![(norm_type, code.to_string(), full.clone())],
                    false,
                )
                .await;
                maybe_disconnect(&client, is_pooled).await;
                return match push_res {
                    Ok((receipts, skipped)) => mcp_ok(
                        name,
                        json!({
                            "type": ctype,
                            "code": code,
                            "relative_path": rel,
                            "file": full.to_string_lossy(),
                            "dry_run": args.dry_run,
                            "pushed": true,
                            "receipts": receipts,
                            "skipped_extensions": skipped,
                            "bytes": xml.len()
                        }),
                        &format!("Component {}:{} created and pushed ({})", ctype, code, rel),
                    ),
                    Err(e) => mcp_err(name, &format!("ln_create_component push failed: {e}")),
                };
            }

            mcp_ok(
                name,
                json!({
                    "type": ctype,
                    "code": code,
                    "relative_path": rel,
                    "file": full.to_string_lossy(),
                    "dry_run": args.dry_run,
                    "pushed": false,
                    "bytes": xml.len()
                }),
                &format!("Component {}:{} created ({})", ctype, code, rel),
            )
        }

        "ln_clone_component" => {
            let args = match parse_args::<CloneComponentArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let st = args.source_type.trim();
            let sn = args.source_name.trim();
            let tn = args.target_name.trim();
            if st.eq_ignore_ascii_case("extension") || is_extension_component(sn) {
                return mcp_err(name, "Extension Modeler components cannot be cloned (ADR 0006).");
            }
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "source_type": st, "source_name": sn, "target_name": tn, "cloned": true }),
                    "Component cloned successfully",
                );
            }
            let act_str = args.activity.trim();
            let act_path = PathBuf::from(act_str);
            if let Ok((ctx, client, is_pooled)) = mcp_resolve_ctx_and_client(arguments, pool).await {
                let (act_opt, _, dev_cp) = resolve_activity_path(&ctx, Some(act_str), trim_opt(&args.project));
                let dir = act_opt.unwrap_or(act_path);
                let label_uuid = ActivityDotProject::from_activity_dir(&dir)
                    .ok()
                    .map(|m| m.label)
                    .filter(|s| !s.is_empty());
                let res = clone_component(&client, st, sn, tn, &dir, true, &dev_cp, label_uuid.as_deref()).await;
                maybe_disconnect(&client, is_pooled).await;
                match res {
                    Ok(saved) => mcp_ok(
                        name,
                        json!({ "source_type": st, "source_name": sn, "target_name": tn, "saved_path": saved, "cloned": true }),
                        "Component cloned successfully",
                    ),
                    Err(e) => mcp_err(name, &format!("clone_component failed: {e}")),
                }
            } else {
                let Some(src_file) = find_component_file(&act_path, sn, st) else {
                    return mcp_err(name, &format!("Local source component {}:{} not found and no JCA endpoint available", st, sn));
                };
                let raw_xml = match std::fs::read_to_string(&src_file) {
                    Ok(s) => s,
                    Err(e) => return mcp_err(name, &format!("Failed reading source: {e}")),
                };
                let (src_pkg, src_mod, _) = split_component_name(sn);
                let (dst_pkg, dst_mod, _) = split_component_name(tn);
                let cloned = ln_model::clone_component_xml(
                    &raw_xml,
                    sn,
                    tn,
                    &src_pkg,
                    &dst_pkg,
                    if src_mod.is_empty() { None } else { Some(src_mod.as_str()) },
                    if dst_mod.is_empty() { None } else { Some(dst_mod.as_str()) },
                );
                let ext = src_file.extension().and_then(|s| s.to_str()).map(|s| format!(".{s}")).unwrap_or_else(|| ".tbl".into());
                match write_generated_tde_file(&act_path, st, tn, &ext, &cloned) {
                    Ok(saved) => mcp_ok(
                        name,
                        json!({ "source_type": st, "source_name": sn, "target_name": tn, "saved_path": saved, "cloned": true }),
                        "Component cloned locally",
                    ),
                    Err(e) => mcp_err(name, &format!("Failed saving cloned component: {e}")),
                }
            }
        }

        "ln_validate_activity" => {
            let args = match parse_args::<ValidateActivityArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let act = args.activity.trim();
            let fix = args.fix || args.auto_fix;
            let files: Vec<PathBuf> = args.files.into_iter().map(PathBuf::from).collect();
            let act_path = Path::new(act);
            if !act_path.exists() {
                return mcp_err(name, &format!("Activity path does not exist: {act}"));
            }
            let mut validator = ln_model::validator::ActivityValidator::new(act_path.to_path_buf(), args.strict, fix);
            if !args.filter.is_empty() || !files.is_empty() {
                validator.set_scope(args.filter.clone(), files.clone());
            }
            if args.online {
                if let Ok((ctx, client, is_pooled)) = mcp_resolve_ctx_and_client(arguments, pool).await {
                    crate::commands::probe_online_catalog_with_options(
                        &client,
                        act_path,
                        &mut validator,
                        ln_scm::introspection::OnlineValidationOptions {
                            cache_dir: Some(ctx.workspace_dir.clone()),
                            no_cache: args.no_cache,
                            check_tiv: args.check_tiv,
                            check_permissions: args.check_permissions,
                            filter_patterns: args.filter,
                            target_files: files,
                        },
                    )
                    .await;
                    maybe_disconnect(&client, is_pooled).await;
                }
            }
            validator.run();
            let report = validator.report;
            let err_count = report
                .diagnostics
                .iter()
                .filter(|d| d.severity == ln_model::validator::ValidationSeverity::Error)
                .count();
            let warn_count = report
                .diagnostics
                .iter()
                .filter(|d| d.severity == ln_model::validator::ValidationSeverity::Warning)
                .count();
            mcp_ok(
                name,
                json!({
                    "activity": act,
                    "valid": err_count == 0,
                    "errors": err_count,
                    "warnings": warn_count,
                    "files_scanned": report.files_scanned,
                    "diagnostics": report.diagnostics,
                    "repaired_items": report.repaired_items,
                }),
                if err_count == 0 { "Activity validation passed" } else { "Activity validation failed" },
            )
        }

        "ln_deploy_test" => {
            let args = match parse_args::<DeployTestArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let ctype = args.comp_type.trim();
            let cname = args.name.trim();
            let mode = args.mode.map(|m| m.as_str()).unwrap_or("compile-only");
            if args.mock {
                return mcp_ok(
                    name,
                    json!({
                        "deployed": true,
                        "type": ctype,
                        "name": cname,
                        "mode": mode,
                        "dry_run": args.dry_run,
                        "no_checkin": args.no_checkin
                    }),
                    "Deployment pipeline completed",
                );
            }
            let act_str = args.activity.trim();
            let comment = trim_opt(&args.comment).unwrap_or("Deploy test via skill-ln MCP");
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, Some(act_str), trim_opt(&args.project));
            let dir = act_opt.unwrap_or_else(|| PathBuf::from(act_str));
            let res = deploy_test(&client, ctype, cname, &dir, &proj_name, comment, mode, args.dry_run, args.no_checkin).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(dep) => {
                    if dep.success {
                        mcp_ok(name, json!(dep), "Deployment pipeline completed")
                    } else {
                        let msg = dep.message.clone();
                        format_mcp_response(make_envelope(name, json!(dep), &msg, "error"), true)
                    }
                }
                Err(e) => mcp_err(name, &format!("deploy_test failed: {e}")),
            }
        }

        "ln_prepare_end_activity" => {
            let args = match parse_args::<PrepareEndActivityArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "ready": true, "pending_changes": 0 }),
                    "Activity ready for end-activity handoff",
                );
            }
            let act_str = args.activity.trim();
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, Some(act_str), trim_opt(&args.project));
            let dir = act_opt.unwrap_or_else(|| PathBuf::from(act_str));
            let res = prepare_end_activity(&client, &dir, &proj_name, args.skip_vsc).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(prep) => mcp_ok(name, json!(prep), "Activity ready for end-activity handoff"),
                Err(e) => mcp_err(name, &format!("prepare_end_activity failed: {e}")),
            }
        }

        "ln_sync_activity" => {
            let args = match parse_args::<SyncActivityArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "refreshed_count": 0, "skipped_count": 0, "refreshed": [], "skipped_local": [], "skipped_server": [], "errors": [] }),
                    "Synced activity in mock mode",
                );
            }
            let act_str = args.activity.trim();
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, _) = resolve_activity_path(&ctx, Some(act_str), trim_opt(&args.project));
            let dir = act_opt.unwrap_or_else(|| PathBuf::from(act_str));
            let res = ln_scm::build::sync_activity(&client, &dir, &proj_name).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(sync_res) => mcp_ok(
                    name,
                    serde_json::to_value(&sync_res).unwrap_or_default(),
                    &format!("Synced activity '{}' (refreshed={}, skipped={})", sync_res.activity, sync_res.refreshed_count, sync_res.skipped_count),
                ),
                Err(e) => mcp_err(name, &format!("sync_activity failed: {e}")),
            }
        }

        "ln_vsc" => {
            let args = match parse_args::<VscArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let action = args.action.as_str();
            if matches!(args.action, VscAction::Accept | VscAction::Decline) && !args.confirm {
                return mcp_err(
                    name,
                    &format!(
                        "[SAFETY_GATE_TIER3] ln_vsc action '{}' is a Tier 3 server mutation; pass confirm=true to proceed.",
                        action
                    ),
                );
            }
            if args.mock {
                let data = match args.action {
                    VscAction::Check => json!({ "action": action, "enabled": true }),
                    VscAction::List => json!({ "action": action, "count": 0, "warnings": [] }),
                    VscAction::Help => json!({ "action": action, "message_id": trim_opt(&args.message_id).unwrap_or("VSC0001"), "help_text": "Mock VSC message help" }),
                    VscAction::Accept => json!({ "action": action, "warning_id": trim_opt(&args.warning_id).unwrap_or("W1"), "reason": trim_opt(&args.reason).unwrap_or(""), "success": true }),
                    VscAction::Decline => json!({ "action": action, "warning_id": trim_opt(&args.warning_id).unwrap_or("W1"), "success": true }),
                };
                return mcp_ok(name, data, &format!("VSC action '{}' completed (mock)", action));
            }

            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, _) = resolve_activity_path(
                &ctx,
                trim_opt(&args.activity),
                trim_opt(&args.project),
            );
            let act_ref = act_opt.as_deref();

            let res: Result<(Value, String), String> = match args.action {
                VscAction::Check => vsc_is_enabled(&client, &proj_name, act_ref)
                    .await
                    .map(|s| (json!({ "action": action, "enabled": s.enabled, "raw_xml": s.raw_xml }), format!("VSC enabled={}", s.enabled)))
                    .map_err(|e| e.to_string()),
                VscAction::List => vsc_list(
                    &client,
                    trim_opt(&args.comp_type),
                    trim_opt(&args.name),
                    &proj_name,
                    act_ref,
                )
                .await
                .map(|items| {
                    let count = items.len();
                    (json!({ "action": action, "count": count, "warnings": items }), format!("Listed {count} VSC warning(s)"))
                })
                .map_err(|e| e.to_string()),
                VscAction::Help => {
                    let mid = trim_opt(&args.message_id).unwrap_or("");
                    vsc_get_message_help(&client, mid, &proj_name, act_ref)
                        .await
                        .map(|h| (json!({ "action": action, "message_id": h.message_id, "help_text": h.help_text, "raw_xml": h.raw_xml }), format!("Retrieved help for {}", h.message_id)))
                        .map_err(|e| e.to_string())
                }
                VscAction::Accept => {
                    let wid = trim_opt(&args.warning_id).unwrap_or("");
                    let rsn = trim_opt(&args.reason).unwrap_or("");
                    vsc_accept_warning(&client, wid, rsn, args.confirm, &proj_name, act_ref)
                        .await
                        .map(|r| (json!(r), format!("Accepted VSC warning {}", r.warning_id)))
                        .map_err(|e| e.to_string())
                }
                VscAction::Decline => {
                    let wid = trim_opt(&args.warning_id).unwrap_or("");
                    vsc_decline_warning(&client, wid, trim_opt(&args.reason), args.confirm, &proj_name, act_ref)
                        .await
                        .map(|r| (json!(r), format!("Declined VSC warning {}", r.warning_id)))
                        .map_err(|e| e.to_string())
                }
            };
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok((data, msg)) => mcp_ok(name, data, &msg),
                Err(e) => mcp_err(name, &format!("ln_vsc {} failed: {e}", action)),
            }
        }

        "ln_end_activity" => {
            let _args = match parse_args::<EndActivityArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            // ADR 0007 / ADR 0020: Physically hard-blocked pre-commit boundary gate
            mcp_err(
                name,
                "PreCommitBoundaryError: Direct end-activity is physically hard-blocked per ADR 0007. Delivery must be finalized in Infor LN Studio UI.",
            )
        }

        "ln_project_activity" => {
            let args = match parse_args::<ProjectActivityArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let action = args.action.as_str();
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "action": action, "success": true }),
                    &format!("Project activity action '{}' completed", action),
                );
            }
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let act_arg = trim_opt(&args.activity).or_else(|| trim_opt(&args.source_activity));
            let (act_opt, proj_name, dev_cp) = resolve_activity_path(&ctx, act_arg, trim_opt(&args.project));
            let task = trim_opt(&args.task).unwrap_or("");

            let res: Result<Value, String> = match args.action {
                ProjectActivityAction::ProjectInfo => get_software_project_details(&client, &proj_name, None)
                    .await
                    .map(|p| json!({ "action": action, "project": p }))
                    .map_err(|e| e.to_string()),
                ProjectActivityAction::ListActivities => list_remote_activities(&client, &proj_name)
                    .await
                    .map(|a| json!({ "action": action, "project": proj_name, "activities": a }))
                    .map_err(|e| e.to_string()),
                ProjectActivityAction::NewActivity => {
                    let opts = CreateActivityOptions {
                        description: trim_opt(&args.description).unwrap_or(task),
                        assigned_to: trim_opt(&args.assigned_to).unwrap_or(""),
                        auto_open: !args.no_open,
                        workspace_path: if args.no_open { None } else { Some(&ctx.workspace_dir) },
                        ..Default::default()
                    };
                    create_remote_activity(&client, &proj_name, task, opts)
                        .await
                        .map(|c| json!({ "action": action, "activity": c }))
                        .map_err(|e| e.to_string())
                }
                ProjectActivityAction::OpenActivity => {
                    let ws_root = ctx.workspace_dir.clone();
                    let sync_mod = args.sync_modified.unwrap_or(true);
                    match open_remote_activity(&client, &proj_name, task, Some(&ws_root), sync_mod).await {
                        Ok(res) => Ok(json!({ "action": action, "result": res })),
                        Err(err) => match bootstrap_local_activity(&ws_root, task, &proj_name, "", &dev_cp) {
                            Ok(p) => Ok(json!({ "action": action, "workspace_path": p, "note": err.to_string() })),
                            Err(io_err) => Err(io_err.to_string()),
                        },
                    }
                }
                ProjectActivityAction::CleanActivity => clean_remote_activity(&client, &proj_name, task, None, false)
                    .await
                    .map(|ok| json!({ "action": action, "cleaned": ok }))
                    .map_err(|e| e.to_string()),
                ProjectActivityAction::MoveComponents => {
                    let refs = parse_mcp_component_refs(args.components.as_ref());
                    let src_dir = act_opt.unwrap_or_else(|| ctx.workspace_dir.clone());
                    let target_task = trim_opt(&args.target_activity).unwrap_or(task);
                    let meta = ActivityDotProject::from_activity_dir(&src_dir).ok();
                    let base_vrc = meta.as_ref().map(|m| m.application_release.clone()).unwrap_or_else(|| "B61O_a_ext".to_string());
                    match ln_scm::activity::get_remote_activity_details(&client, &proj_name, target_task).await {
                        Ok(Some(td)) => move_activity_components(&client, &refs, &src_dir, target_task, &td.label_uuid, &base_vrc, &dev_cp, None)
                            .await
                            .map(|mv| json!({ "action": action, "result": mv }))
                            .map_err(|e| e.to_string()),
                        Ok(None) => Err(format!("Target activity '{}' not found", target_task)),
                        Err(e) => Err(e.to_string()),
                    }
                }
                ProjectActivityAction::CleanComponents => {
                    let refs = parse_mcp_component_refs(args.components.as_ref());
                    let dir = act_opt.unwrap_or_else(|| ctx.workspace_dir.clone());
                    clean_activity_components(&client, &refs, &dir)
                        .await
                        .map(|r| json!({ "action": action, "result": r }))
                        .map_err(|e| e.to_string())
                }
            };

            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(data) => mcp_ok(name, data, &format!("Project activity action '{}' completed", action)),
                Err(e) => mcp_err(name, &e),
            }
        }

        "ln_code_intelligence" => {
            let args = match parse_args::<CodeIntelligenceArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let action = args.action.as_str();
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "action": action, "results": [] }),
                    &format!("Code intelligence action '{}' completed", action),
                );
            }
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, _) = resolve_activity_path(
                &ctx,
                trim_opt(&args.activity),
                trim_opt(&args.project),
            );
            let res: Result<Value, String> = match args.action {
                CodeIntelligenceAction::CompileSource => {
                    let pkg = trim_opt(&args.package_code).unwrap_or("tx");
                    let src = trim_opt(&args.source_code).unwrap_or("");
                    let flags = trim_opt(&args.flags).unwrap_or("");
                    compile_source_adhoc(&client, pkg, src, flags, &proj_name, act_opt.as_deref())
                        .await
                        .map(|r| json!({ "action": action, "result": r }))
                        .map_err(|e| e.to_string())
                }
                CodeIntelligenceAction::SearchServer => {
                    let pat = trim_opt(&args.pattern).unwrap_or("");
                    let pkg = trim_opt(&args.package_code).unwrap_or("");
                    search_server_pattern(&client, pat, pkg, &proj_name, act_opt.as_deref())
                        .await
                        .map(|r| json!({ "action": action, "result": r }))
                        .map_err(|e| e.to_string())
                }
                CodeIntelligenceAction::RelatedComponents => {
                    let pkg = trim_opt(&args.package_code).unwrap_or("tx");
                    let src = trim_opt(&args.source_code).unwrap_or("");
                    get_related_script_components(&client, pkg, src, &proj_name, act_opt.as_deref())
                        .await
                        .map(|r| json!({ "action": action, "result": r }))
                        .map_err(|e| e.to_string())
                }
                CodeIntelligenceAction::CallHierarchy => {
                    let sf = trim_opt(&args.source_file).unwrap_or("");
                    let fn_name = trim_opt(&args.function_name).unwrap_or("");
                    let cm = args.call_mode.map(|m| m.as_str()).unwrap_or("callers");
                    get_call_hierarchy(&client, sf, fn_name, cm, &proj_name, act_opt.as_deref())
                        .await
                        .map(|r| json!({ "action": action, "result": r }))
                        .map_err(|e| e.to_string())
                }
                CodeIntelligenceAction::OpenDeclaration => {
                    let cc = trim_opt(&args.comp_code).unwrap_or("");
                    let ct = trim_opt(&args.comp_type).unwrap_or("library");
                    let fn_name = trim_opt(&args.function_name).unwrap_or("");
                    let ctxt = trim_opt(&args.context).unwrap_or("script");
                    open_declaration(&client, cc, ct, fn_name, ctxt, &proj_name, act_opt.as_deref())
                        .await
                        .map(|r| json!({ "action": action, "result": r }))
                        .map_err(|e| e.to_string())
                }
                CodeIntelligenceAction::GenerateReportServer => {
                    let rn = trim_opt(&args.report_name).unwrap_or("");
                    let tn = trim_opt(&args.table_name).unwrap_or("");
                    let vid = trim_opt(&args.version_id).unwrap_or("1");
                    let rs = args.report_size.map(|s| s.as_str()).unwrap_or("132");
                    let rt = args.report_type.map(|t| t.as_str()).unwrap_or("1");
                    let ui = trim_opt(&args.used_index).unwrap_or("1");
                    generate_report_on_server(
                        &client,
                        rn,
                        tn,
                        vid,
                        rn,
                        rs,
                        rt,
                        ui,
                        args.input_fields.as_deref(),
                        false,
                        &proj_name,
                        act_opt.as_deref(),
                    )
                    .await
                    .map(|r| json!({ "action": action, "result": r }))
                    .map_err(|e| e.to_string())
                }
            };
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(data) => mcp_ok(name, data, &format!("Code intelligence action '{}' completed", action)),
                Err(e) => mcp_err(name, &e),
            }
        }

        "ln_version_diff" => {
            let args = match parse_args::<VersionDiffArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let action = args.action.as_str();
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "action": action, "diff": "" }),
                    &format!("Version diff action '{}' completed", action),
                );
            }
            let ct = args.comp_type.trim();
            let cn = args.comp_name.trim();
            let vid = trim_opt(&args.version_id).unwrap_or("B61O_a_ext");
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, _) = resolve_activity_path(
                &ctx,
                trim_opt(&args.activity),
                trim_opt(&args.project),
            );
            let res: Result<Value, String> = match args.action {
                VersionDiffAction::ListRevisions => list_component_revisions(&client, ct, cn, vid, &proj_name, act_opt.as_deref())
                    .await
                    .map(|r| json!({ "action": action, "result": r }))
                    .map_err(|e| e.to_string()),
                VersionDiffAction::GetRevision => {
                    let rev = args.rev_number.unwrap_or(1) as usize;
                    get_component_revision(&client, ct, cn, vid, rev, &proj_name, act_opt.as_deref())
                        .await
                        .map(|xml| json!({ "action": action, "revision": rev, "xml": xml }))
                        .map_err(|e| e.to_string())
                }
                VersionDiffAction::DiffComponent => {
                    let dir = act_opt.unwrap_or_else(|| ctx.workspace_dir.clone());
                    let rev = args.rev_number.map(|n| n as usize);
                    diff_component(&client, ct, cn, &dir, Some(vid), rev, &proj_name)
                        .await
                        .map(|d| json!({ "action": action, "diff": d }))
                        .map_err(|e| e.to_string())
                }
            };
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(data) => mcp_ok(name, data, &format!("Version diff action '{}' completed", action)),
                Err(e) => mcp_err(name, &e),
            }
        }

        "ln_adhoc_compile" => {
            let args = match parse_args::<AdhocCompileArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let pkg = if args.package_code.trim().is_empty() {
                "tx"
            } else {
                args.package_code.trim()
            };
            if args.mock {
                return mcp_ok(
                    name,
                    json!({ "package": pkg, "compiled": true, "errors": 0 }),
                    "Ad-hoc compilation succeeded with 0 errors",
                );
            }
            let src = args.source_code.trim();
            let flags = trim_opt(&args.flags).unwrap_or("");
            let (ctx, client, is_pooled) = match mcp_resolve_ctx_and_client(arguments, pool).await {
                Ok(v) => v,
                Err(e) => return mcp_err(name, &e),
            };
            let (act_opt, proj_name, _) = resolve_activity_path(
                &ctx,
                trim_opt(&args.activity),
                trim_opt(&args.project),
            );
            let res = compile_source_adhoc(&client, pkg, src, flags, &proj_name, act_opt.as_deref()).await;
            maybe_disconnect(&client, is_pooled).await;
            match res {
                Ok(c) => {
                    if c.success {
                        mcp_ok(name, json!(c), "Ad-hoc compilation completed")
                    } else {
                        let msg = format!(
                            "Ad-hoc compilation failed for package '{}' with {} error(s).",
                            c.package_code,
                            c.errors.len()
                        );
                        format_mcp_response(make_envelope(name, json!(c), &msg, "error"), true)
                    }
                }
                Err(e) => mcp_err(name, &format!("compile_source_adhoc failed: {e}")),
            }
        }

        "ln_fn_search" => {
            let args = match parse_args::<FnSearchArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let mut results = ln_kb::search_functions(&args.query);
            if args.cloud_only {
                results.retain(|r| r.is_cloud_trusted);
            }
            let total = results.len();
            let limited: Vec<_> = results.into_iter().take(args.limit).collect();
            mcp_ok(
                name,
                json!({
                    "query": args.query,
                    "total_matches": total,
                    "returned": limited.len(),
                    "functions": limited,
                }),
                &format!("Found {} bshell function(s) matching '{}'", total, args.query),
            )
        }

        "ln_doc_search" => {
            let args = match parse_args::<DocSearchArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let scope = match trim_opt(&args.skill) {
                Some(s) => match ln_kb::DocSkillScope::from_str(s) {
                    Ok(sc) => sc,
                    Err(e) => return mcp_err(name, &e),
                },
                None if trim_opt(&args.dir) == Some("studio_guide") => ln_kb::DocSkillScope::Studio,
                None => ln_kb::DocSkillScope::Progguide,
            };
            let (results, body_or_warn) = ln_kb::search_docs_scoped(
                &args.query,
                scope,
                trim_opt(&args.dir),
                trim_opt(&args.group),
                args.limit,
            );
            if results.is_empty() && body_or_warn.starts_with("[WARN]") {
                return mcp_err(name, &body_or_warn);
            }
            let count = results.len();
            mcp_ok(
                name,
                json!({
                    "query": args.query,
                    "count": count,
                    "summary": body_or_warn,
                    "results": results,
                }),
                &format!("Found {} matching document(s) for '{}'", count, args.query),
            )
        }

        "ln_doc_read" => {
            let args = match parse_args::<DocReadArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            match ln_kb::read_doc_with_kb(None, &args.path, args.start_line, args.end_line) {
                Ok(page) => mcp_ok(
                    name,
                    json!(page),
                    &format!("Read {} ({}-{} of {} lines)", page.rel_path, page.start_line, page.end_line, page.total_lines),
                ),
                Err(e) => mcp_err(name, &e),
            }
        }

        "ln_audit_4gl" => {
            let args = match parse_args::<Audit4glArgs>(name, arguments) {
                Ok(a) => a,
                Err(e) => return e,
            };
            let p = PathBuf::from(args.path.trim());
            let effective_mode = trim_opt(&args.mode).or_else(|| {
                trim_opt(&args.rule).filter(|r| {
                    matches!(r.to_ascii_lowercase().as_str(), "auto" | "general" | "dal2" | "uedll")
                })
            });
            let mut auditor = ln_linter::Auditor4GL::new().with_cloud_mode(args.cloud);
            if let Some(cache_p) = trim_opt(&args.dd_cache) {
                auditor = auditor.with_dd_cache(ln_linter::DataDictionaryCache::from_path(cache_p));
            }
            if let Some(dir_p) = trim_opt(&args.dd_dir) {
                auditor = auditor.with_dd_dir(dir_p);
            }
            let mut diags = match auditor.audit_path(&p, effective_mode) {
                Ok(d) => d,
                Err(e) => return mcp_err(name, &format!("audit_path failed: {e}")),
            };
            if let Some(r) = trim_opt(&args.rule) {
                if !matches!(r.to_ascii_lowercase().as_str(), "auto" | "general" | "dal2" | "uedll") {
                    let r_up = r.to_ascii_uppercase();
                    diags.retain(|d| d.code == r_up);
                }
            }
            let error_count = diags
                .iter()
                .filter(|d| matches!(d.severity, ln_linter::Severity::Error))
                .count();
            let warning_count = diags
                .iter()
                .filter(|d| matches!(d.severity, ln_linter::Severity::Warning))
                .count();
            let blocking = error_count > 0 || (args.strict && warning_count > 0);
            mcp_ok(
                name,
                json!({
                    "path": args.path,
                    "passed": !blocking,
                    "error_count": error_count,
                    "warning_count": warning_count,
                    "total_diagnostics": diags.len(),
                    "diagnostics": diags,
                }),
                &format!(
                    "4GL audit completed: {} error(s), {} warning(s) (passed={})",
                    error_count, warning_count, !blocking
                ),
            )
        }

        _ => mcp_err(name, &format!("Tool not found: '{}'", name)),
    }
}
