use schemars::gen::SchemaSettings;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Map, Value};

/// Generates an inline draft-07 JSON Schema object for an MCP tool request struct.
pub fn schema_for_tool<T: JsonSchema>() -> Value {
    let settings = SchemaSettings::draft07().with(|s| {
        s.inline_subschemas = true;
        s.meta_schema = None;
        s.option_nullable = false;
        s.option_add_null_type = false;
    });
    let root = settings.into_generator().into_root_schema_for::<T>();
    let mut val = serde_json::to_value(&root).unwrap_or_else(|_| json!({"type": "object"}));
    if let Some(obj) = val.as_object_mut() {
        obj.remove("$schema");
        obj.remove("title");
        obj.remove("definitions");
        obj.entry("type".to_string())
            .or_insert_with(|| Value::String("object".to_string()));
        obj.entry("properties".to_string())
            .or_insert_with(|| Value::Object(Map::new()));
    }
    val
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListEnvironmentsArgs {
    /// Optional custom workspace root directory
    pub workspace_root: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LoginArgs {
    /// Target customer workspace or CloudEnvironment name (e.g. PRD_ENV)
    pub workspace: Option<String>,
    /// Optional path to .ionapi credential file
    pub ionapi_file: Option<String>,
    /// Only register Windows oob:// protocol handler without logging in
    #[serde(default)]
    pub register_protocol_only: bool,
    /// Check current token validity and status without initiating browser login
    #[serde(default)]
    pub check_only: bool,
    /// Skip opening default browser; return real auth_url for two-step login
    #[serde(default)]
    pub no_browser: bool,
    /// Optional seconds to wait for callback / oob:// capture
    pub wait_seconds: Option<f64>,
    /// Authorization code to exchange directly
    pub code: Option<String>,
    /// Full oob://?code=... callback URI to exchange directly
    pub redirect_url: Option<String>,
    /// Exchange pending captured oob:// code without reopening browser
    #[serde(default)]
    pub exchange_pending: bool,
    /// Direct OAuth2 access token (JWT) handoff from user
    pub access_token: Option<String>,
    /// Optional OAuth2 refresh token to store alongside access_token
    pub refresh_token: Option<String>,
    /// Optional token lifetime in seconds (decoded from JWT exp claim when omitted)
    pub expires_in: Option<f64>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ConnectArgs {
    /// Path to .ionapi credential file
    pub ionapi_file: Option<String>,
    /// Optional workspace name to sync
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ExploreProjectsArgs {
    /// Optional application code (e.g. tc)
    pub application: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ExploreActivitiesArgs {
    /// Software Project name (e.g. EXTce01107)
    pub project: String,
    /// Workspace name
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ExploreComponentsArgs {
    /// Component type (table, session, domain, library, menu, etc.)
    #[serde(rename = "type")]
    pub comp_type: String,
    /// Optional component name filter wildcard (e.g. tx*)
    pub filter: Option<String>,
    /// Software Project name
    pub project: Option<String>,
    /// Optional activity folder for context resolution
    pub activity: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateActivityArgs {
    /// Software Project name (e.g. EXTce01107)
    pub project: String,
    /// Activity task identifier (e.g. task_001)
    pub activity_id: String,
    /// Activity description
    pub description: Option<String>,
    /// Assignee username
    pub assigned_to: Option<String>,
    /// Target workspace folder
    pub workspace: Option<String>,
    /// Whether to scaffold local .project, .admin, etc.
    pub bootstrap_local: Option<bool>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CleanActivityArgs {
    /// Software Project name
    pub project: String,
    /// Activity task identifier
    pub activity_id: String,
    /// Workspace name
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetComponentArgs {
    /// Component type (table, session, domain, extension, etc.)
    #[serde(rename = "type")]
    pub comp_type: String,
    /// Component name or pattern (e.g. tcibd001, txsli001)
    pub name: String,
    /// Target local activity folder or path
    pub activity: Option<String>,
    /// If true, inspect in memory without writing
    #[serde(default)]
    pub inspect_only: bool,
    /// When inspect_only=true on a table, include Customer Defined Fields via FglStudio.GetCDFFields
    #[serde(default)]
    pub with_cdf: bool,
    /// When inspect_only=true on a session, include Extension Modeler form fields & custom commands
    #[serde(default)]
    pub with_ext: bool,
    /// If true, save Read-Only into .reference/<type>/ and update .ln_dd_cache.json
    #[serde(default)]
    pub reference_only: bool,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SyncReferenceType {
    Table,
    Domain,
    Session,
    Extension,
    Library,
    Report,
    Menu,
}

impl SyncReferenceType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::Domain => "domain",
            Self::Session => "session",
            Self::Extension => "extension",
            Self::Library => "library",
            Self::Report => "report",
            Self::Menu => "menu",
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SyncReferenceArgs {
    /// Reference component type (extensions are strictly Read-Only Get per ADR 0006)
    #[serde(rename = "type")]
    pub comp_type: SyncReferenceType,
    /// Component name or wildcard pattern (e.g. tcibd001, tcibd*, txsli001)
    pub name: String,
    /// Local workspace/project root directory
    pub workspace_dir: Option<String>,
    /// Optional path to .ln_dd_cache.json
    pub dd_cache_path: Option<String>,
    /// Software Project name
    pub project: Option<String>,
    /// LN Studio workspace name
    pub workspace: Option<String>,
    /// When syncing a table, automatically sync all column domains into .reference/domain/
    #[serde(default)]
    pub with_domains: bool,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CheckoutComponentArgs {
    /// Component type
    #[serde(rename = "type")]
    pub comp_type: String,
    /// Component name
    pub name: String,
    /// Target activity directory
    pub activity: String,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Check-out comment
    pub comment: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UncheckoutComponentArgs {
    /// Component type
    #[serde(rename = "type")]
    pub comp_type: String,
    /// Component name
    pub name: String,
    /// Target activity directory
    pub activity: String,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PutComponentArgs {
    /// Component type (required unless all_created or all_dirty is true)
    #[serde(rename = "type", default)]
    pub comp_type: Option<String>,
    /// Component name (required unless all_created or all_dirty is true)
    #[serde(default)]
    pub name: Option<String>,
    /// Target activity directory
    pub activity: String,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Batch-put all newly created (.admin is_created) components in dependency order
    #[serde(default)]
    pub all_created: bool,
    /// Batch-put all locally dirty components in dependency order
    #[serde(default)]
    pub all_dirty: bool,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CompileComponentArgs {
    /// Component type
    #[serde(rename = "type")]
    pub comp_type: String,
    /// Component name
    pub name: String,
    /// Target activity directory
    pub activity: String,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Whether component is CheckedOut in activity (default true)
    pub is_checked_out: Option<bool>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SaveComponentArgs {
    /// Standard TDE component type (extension types are strictly hard-blocked per ADR 0006)
    #[serde(rename = "type")]
    pub comp_type: String,
    /// Component name
    pub name: String,
    /// Target activity directory or name
    pub activity: String,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Optional path to external 4GL source file to inject before Put
    pub source_file: Option<String>,
    /// Optional inline 4GL source code buffer to inject before Put
    pub source_code: Option<String>,
    /// Explicitly run DR_*.CheckOut first if component is read-only / uncommitted
    #[serde(default)]
    pub auto_checkout: bool,
    /// Treat compiler/audit warnings as blocking failures
    #[serde(default)]
    pub strict: bool,
    /// Run VSC.executeVSC after a zero-error compile and update m_isVSCHappy
    #[serde(default)]
    pub vsc: bool,
    /// Run offline audit-4gl check prior to Put
    #[serde(default)]
    pub audit: bool,
    /// Run online TDE cross-reference check prior to Put
    #[serde(default)]
    pub online_precheck: bool,
    /// Bypass 5-minute TTL online lookup cache during online_precheck
    #[serde(default)]
    pub no_cache: bool,
    /// Verify package/type maximum TIV level during online_precheck
    #[serde(default)]
    pub check_tiv: bool,
    /// Verify edit permissions via FglStudio.hasPermissionForComponent during online_precheck
    #[serde(default)]
    pub check_permissions: bool,
    /// Skip automatic recompilation of dependent components when saving a .fnc include function
    #[serde(default)]
    pub no_dependents: bool,
    /// Override multi-activity checkout/timestamp drift guard
    #[serde(default)]
    pub force: bool,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CheckinComponentArgs {
    /// Component type
    #[serde(rename = "type")]
    pub comp_type: String,
    /// Component name
    pub name: String,
    /// Target activity directory
    pub activity: String,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Check-in comment
    pub comment: Option<String>,
    /// Run VSC verification before check-in and abort on failures or unaccepted warnings
    #[serde(default)]
    pub check_vsc: Option<bool>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CheckoutActivityArgs {
    /// Target activity directory or name
    pub activity: String,
    /// Software Project name (e.g. EXTce01107)
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CheckinActivityArgs {
    /// Target activity directory or name
    pub activity: String,
    /// Software Project name (e.g. EXTce01107)
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Check-in comment
    pub comment: String,
    /// Run VSC verification before checking in each component and abort on failures or unaccepted warnings
    #[serde(default)]
    pub check_vsc: Option<bool>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateComponentArgs {
    /// Component type (table, session, domain, library, menu, message, question, function, additional, report, label, businessobject)
    #[serde(rename = "type")]
    pub comp_type: String,
    /// Component code (e.g. txcmg0001)
    pub code: String,
    /// Component description
    pub description: Option<String>,
    /// Target activity folder or path
    pub activity: String,
    /// Software Project name
    pub project: Option<String>,
    /// Optional type-specific schema attributes
    pub spec: Option<Map<String, Value>>,
    /// Preview without writing to disk
    #[serde(default)]
    pub dry_run: bool,
    /// Validate and push generated component to server (DR_Create -> CheckOut -> Put)
    #[serde(default)]
    pub push: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CloneComponentArgs {
    /// Source component type
    pub source_type: String,
    /// Source component name
    pub source_name: String,
    /// Target cloned component name (must start with custom package)
    pub target_name: String,
    /// Target activity directory
    pub activity: String,
    /// Target description
    pub target_desc: Option<String>,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ValidateActivityArgs {
    /// Activity directory or name
    pub activity: String,
    /// Workspace name
    pub workspace: Option<String>,
    /// Treat warnings as errors
    #[serde(default)]
    pub strict: bool,
    /// Perform safe non-destructive repairs (compact XML, missing labels, admin sync)
    #[serde(default)]
    pub fix: bool,
    /// Alias for fix
    #[serde(default)]
    pub auto_fix: bool,
    /// Probe server references via batched FglStudio.GetComponentDetails with 5-min TTL cache
    #[serde(default)]
    pub online: bool,
    /// Bypass 5-minute TTL online lookup cache when online=true
    #[serde(default)]
    pub no_cache: bool,
    /// Check package/type maximum TIV level when online=true
    #[serde(default)]
    pub check_tiv: bool,
    /// Check edit permissions via FglStudio.hasPermissionForComponent when online=true
    #[serde(default)]
    pub check_permissions: bool,
    /// Optional filename/path glob filters (e.g. txinr*)
    #[serde(default)]
    pub filter: Vec<String>,
    /// Optional explicit component file paths to report
    #[serde(default)]
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
pub enum DeployTestMode {
    #[serde(rename = "compile-only")]
    CompileOnly,
    #[serde(rename = "schema-crdd")]
    SchemaCrdd,
}

impl DeployTestMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CompileOnly => "compile-only",
            Self::SchemaCrdd => "schema-crdd",
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeployTestArgs {
    /// Component type
    #[serde(rename = "type")]
    pub comp_type: String,
    /// Component name
    pub name: String,
    /// Target activity directory
    pub activity: String,
    /// Deployment mode: compile-only (default safe mode) or schema-crdd
    pub mode: Option<DeployTestMode>,
    /// Pre-check planned steps and table lock risks without executing
    #[serde(default)]
    pub dry_run: bool,
    /// Skip final CheckIn step so component remains CheckedOut after compile/VSC
    #[serde(default)]
    pub no_checkin: bool,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Check-in comment
    pub comment: Option<String>,
    /// Run VSC verification before check-in and abort on failures or unaccepted warnings
    #[serde(default)]
    pub check_vsc: Option<bool>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PrepareEndActivityArgs {
    /// Target activity directory
    pub activity: String,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Skip per-component VSC.executeVSC verification
    #[serde(default)]
    pub skip_vsc: bool,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SyncActivityArgs {
    /// Target activity directory
    pub activity: String,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EndActivityArgs {
    /// Activity directory
    pub activity: Option<String>,
    /// Software Project name
    pub project: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProjectActivityAction {
    ProjectInfo,
    ListActivities,
    NewActivity,
    OpenActivity,
    CleanActivity,
    MoveComponents,
    CleanComponents,
}

impl ProjectActivityAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProjectInfo => "project_info",
            Self::ListActivities => "list_activities",
            Self::NewActivity => "new_activity",
            Self::OpenActivity => "open_activity",
            Self::CleanActivity => "clean_activity",
            Self::MoveComponents => "move_components",
            Self::CleanComponents => "clean_components",
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProjectActivityArgs {
    /// Sub-action to perform
    pub action: ProjectActivityAction,
    /// Software Project name (e.g. EXTce01107)
    pub project: Option<String>,
    /// Activity task ID (e.g. task_01)
    pub task: Option<String>,
    /// Activity description
    pub description: Option<String>,
    /// Assignee username
    pub assigned_to: Option<String>,
    /// Skip local bootstrap after creating activity
    #[serde(default)]
    pub no_open: bool,
    /// Query and download modified components when opening activity (default true)
    pub sync_modified: Option<bool>,
    /// Component list for move/clean: [{'type':'table','name':'txibd001'}]
    pub components: Option<Value>,
    /// Source activity directory for move_components
    pub source_activity: Option<String>,
    /// Target activity directory for move_components
    pub target_activity: Option<String>,
    /// Target activity folder or name
    pub activity: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CodeIntelligenceAction {
    SearchServer,
    CallHierarchy,
    OpenDeclaration,
    CompileSource,
    RelatedComponents,
    GenerateReportServer,
}

impl CodeIntelligenceAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SearchServer => "search_server",
            Self::CallHierarchy => "call_hierarchy",
            Self::OpenDeclaration => "open_declaration",
            Self::CompileSource => "compile_source",
            Self::RelatedComponents => "related_components",
            Self::GenerateReportServer => "generate_report_server",
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum CallHierarchyMode {
    Callers,
    Callees,
}

impl CallHierarchyMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Callers => "callers",
            Self::Callees => "callees",
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
pub enum ReportSize {
    #[serde(rename = "80")]
    W80,
    #[serde(rename = "132")]
    W132,
}

impl ReportSize {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::W80 => "80",
            Self::W132 => "132",
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
pub enum ReportType {
    #[serde(rename = "1")]
    T1,
    #[serde(rename = "2")]
    T2,
    #[serde(rename = "3")]
    T3,
}

impl ReportType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::T1 => "1",
            Self::T2 => "2",
            Self::T3 => "3",
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CodeIntelligenceArgs {
    /// Sub-action to perform
    pub action: CodeIntelligenceAction,
    /// Search pattern or regex
    pub pattern: Option<String>,
    /// Package code (e.g. tx, td)
    pub package_code: Option<String>,
    /// Optional 4GL script source code for compile_source
    pub source_code: Option<String>,
    /// Optional compiler flags for compile_source
    pub flags: Option<String>,
    /// Source file name
    pub source_file: Option<String>,
    /// Function name
    pub function_name: Option<String>,
    /// Call hierarchy mode: callers (where-used) or callees
    pub call_mode: Option<CallHierarchyMode>,
    /// Component code
    pub comp_code: Option<String>,
    /// Component type
    pub comp_type: Option<String>,
    /// Optional context for declaration lookup
    pub context: Option<String>,
    /// Report component code
    pub report_name: Option<String>,
    /// Primary table code for report
    pub table_name: Option<String>,
    /// Version ID (default 1)
    pub version_id: Option<String>,
    /// Paper width (80 or 132)
    pub report_size: Option<ReportSize>,
    /// Report type (1, 2, or 3)
    pub report_type: Option<ReportType>,
    /// Used table index
    pub used_index: Option<String>,
    /// List of report input field names
    pub input_fields: Option<Vec<String>>,
    /// Target activity folder
    pub activity: Option<String>,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VersionDiffAction {
    ListRevisions,
    GetRevision,
    DiffComponent,
}

impl VersionDiffAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ListRevisions => "list_revisions",
            Self::GetRevision => "get_revision",
            Self::DiffComponent => "diff_component",
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct VersionDiffArgs {
    /// Sub-action to perform
    pub action: VersionDiffAction,
    /// Component type (table, session, library, report, etc.)
    pub comp_type: String,
    /// Component name (e.g. txibd001)
    pub comp_name: String,
    /// Version ID (default 1)
    pub version_id: Option<String>,
    /// Revision number for get_revision or diff_component
    pub rev_number: Option<u64>,
    /// Activity directory for diff_component
    pub activity: Option<String>,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AdhocCompileArgs {
    /// Package code (e.g. tx, tc, td)
    pub package_code: String,
    /// 4GL source code snippet to compile
    pub source_code: String,
    /// Optional bic6.2 compiler flags
    pub flags: Option<String>,
    /// Target activity folder
    pub activity: Option<String>,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}

fn default_fn_limit() -> usize {
    20
}

fn default_doc_limit() -> usize {
    10
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FnSearchArgs {
    /// Function name, syntax fragment, regex, or keyword query across 2,266 bshell APIs
    pub query: String,
    /// Return only Infor Cloud Multi-Tenant trusted functions
    #[serde(default)]
    pub cloud_only: bool,
    /// Maximum number of results to return (default 20)
    #[serde(default = "default_fn_limit")]
    pub limit: usize,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DocSearchArgs {
    /// Search terms or regex query
    pub query: String,
    /// Target skill corpus: progguide, studio, or all (default progguide)
    pub skill: Option<String>,
    /// Optional subdirectory scope (e.g. guide, sql, extensions, odata, integration, public_interfaces, afs, dev_tools, studio_guide, studio_admin, report_designer)
    pub dir: Option<String>,
    /// Optional group path substring filter
    pub group: Option<String>,
    /// Maximum number of files to return (default 10)
    #[serde(default = "default_doc_limit")]
    pub limit: usize,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DocReadArgs {
    /// Relative KB document path (e.g. references/guide/progguide/functions_seq/seqopen.md)
    pub path: String,
    /// Optional 1-based start line (default 1)
    pub start_line: Option<usize>,
    /// Optional 1-based end line (defaults to start_line + 199)
    pub end_line: Option<usize>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Audit4glArgs {
    /// Path to 4GL, DAL2, UEDLL, or Extension Modeler script or directory
    pub path: String,
    /// Audit mode: auto, general, dal2, or uedll (default auto)
    pub mode: Option<String>,
    /// Enforce Infor Cloud Multi-Tenant governance rules
    #[serde(default)]
    pub cloud: bool,
    /// Optional single rule code filter (e.g. HDR001, DAL006)
    pub rule: Option<String>,
    /// Treat warnings as blocking violations
    #[serde(default)]
    pub strict: bool,
    /// Optional path to .ln_dd_cache.json
    pub dd_cache: Option<String>,
    /// Optional path to Table Definitions directory
    pub dd_dir: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VscAction {
    Check,
    List,
    Help,
    Accept,
    Decline,
}

impl VscAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Check => "check",
            Self::List => "list",
            Self::Help => "help",
            Self::Accept => "accept",
            Self::Decline => "decline",
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct VscArgs {
    /// VSC lifecycle action: check (isVSCEnabled), list (VSC.List), help (getVSCMessageHelp), accept (AcceptWarning, Tier 3), decline (DeclineWarning, Tier 3)
    pub action: VscAction,
    /// Component name filter for list (VSC.componentName)
    pub name: Option<String>,
    /// Component type filter for list (VSC.componentType)
    #[serde(rename = "type")]
    pub comp_type: Option<String>,
    /// VSC message ID for help (e.g. VSC0001)
    pub message_id: Option<String>,
    /// VSC warning ID for accept/decline
    pub warning_id: Option<String>,
    /// Acceptance/decline reason (emitted as <acceptionReason> for AcceptWarning)
    pub reason: Option<String>,
    /// Explicit Tier 3 confirmation required for accept and decline
    #[serde(default)]
    pub confirm: bool,
    /// Target activity directory or name
    pub activity: Option<String>,
    /// Software Project name
    pub project: Option<String>,
    /// Workspace name
    pub workspace: Option<String>,
    /// Use mock transport for testing
    #[serde(default)]
    pub mock: bool,
}
