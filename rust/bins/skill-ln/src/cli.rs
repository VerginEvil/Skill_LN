use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "skill-ln",
    author = "Skill_LN Team",
    version = env!("CARGO_PKG_VERSION"),
    about = "Unified 100% Native Infor LN Studio & Baan 4GL CLI / MCP Server"
)]
pub struct Cli {
    /// Global fallback mode: strict | off (can also be set via LN_FALLBACK_MODE)
    #[arg(long, global = true)]
    pub fallback_mode: Option<String>,

    /// Global target Eclipse workspace name or directory path (applies to any subcommand)
    #[arg(long, global = true)]
    pub workspace: Option<String>,

    /// Optional Knowledge Base path (ln-kb.db SQLite file or ./knowledge directory)
    #[arg(long = "kb-path", global = true)]
    pub kb_path: Option<String>,

    /// Disable auto-managed ln-daemon routing and use Direct HTTP (or set LN_NO_DAEMON=1)
    #[arg(long = "no-daemon", global = true)]
    pub no_daemon: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    // === 1.1 Environment & Auth ===
    #[command(flatten)]
    Auth(AuthCommands),

    // === 1.2 Project & Activity ===
    #[command(flatten)]
    Proj(ProjectCommands),

    // === 1.3 Explorer, Remote Fetch & SCM ===
    #[command(about = "Browse components across all 12 types with wildcard filters")]
    Explorer {
        #[arg(long = "type")]
        comp_type: String,
        #[arg(long)]
        filter: Option<String>,
        #[arg(long)]
        project: Option<String>,
    },

    #[command(name = "get-component", about = "Fetch component from server (inspect, read-only download, or script export)")]
    GetComponent {
        #[arg(long = "type")]
        comp_type: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        inspect: bool,
        #[arg(long = "with-cdf")]
        with_cdf: bool,
        #[arg(long = "with-ext")]
        with_ext: bool,
        #[arg(long)]
        export_script: Option<String>,
        #[arg(long)]
        activity: Option<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "sync-reference", about = "Sync read-only reference components into .reference/ and update DD cache")]
    SyncReference {
        #[arg(long = "type")]
        comp_type: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        workspace_dir: Option<String>,
        #[arg(long)]
        dd_cache: Option<String>,
        #[arg(long = "with-domains")]
        with_domains: bool,
    },

    #[command(name = "clone-component", about = "Clone standard or custom component into renamed custom activity component")]
    CloneComponent {
        #[arg(long)]
        source_type: String,
        #[arg(long)]
        source_name: String,
        #[arg(long)]
        target_name: String,
        #[arg(long)]
        activity: String,
        #[arg(long)]
        target_desc: Option<String>,
    },

    #[command(name = "checkout-component", about = "Check out component on server and download editable Single-XML")]
    CheckoutComponent {
        #[arg(long = "type")]
        comp_type: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        activity: String,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        comment: Option<String>,
    },

    #[command(name = "uncheckout-component", about = "Revert component check-out on server and restore read-only copy")]
    UncheckoutComponent {
        #[arg(long = "type")]
        comp_type: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        activity: String,
        #[arg(long)]
        project: Option<String>,
    },

    #[command(name = "put-component", visible_alias = "put", about = "Put modified component to server Activity workarea preserving CheckedOut state")]
    PutComponent {
        #[arg(long = "type")]
        comp_type: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        activity: Option<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        comment: Option<String>,
        #[arg(long)]
        all_created: bool,
        #[arg(long)]
        all_dirty: bool,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "compile-component", visible_alias = "compile", about = "Compile component on server without checking in")]
    CompileComponent {
        #[arg(long = "type")]
        comp_type: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        activity: Option<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        is_checked_out: Option<bool>,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "save-component", visible_alias = "save", about = "Eclipse Ctrl+S save-build loop (Inject -> Pre-Validate -> Put -> Compile -> Sync metadata/markers -> Optional VSC)")]
    SaveComponent {
        #[arg(long = "type")]
        comp_type: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        activity: Option<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        source_file: Option<String>,
        #[arg(long)]
        auto_checkout: bool,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        vsc: bool,
        #[arg(long)]
        audit: bool,
        #[arg(long)]
        online_precheck: bool,
        #[arg(long = "no-cache")]
        no_cache: bool,
        #[arg(long = "check-tiv")]
        check_tiv: bool,
        #[arg(long = "check-permissions")]
        check_permissions: bool,
        #[arg(long)]
        no_dependents: bool,
        #[arg(long)]
        force: bool,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "checkin-component", about = "Put component to server and check in for LN UI Cloud testing")]
    CheckinComponent {
        #[arg(long = "type")]
        comp_type: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        activity: String,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        comment: Option<String>,
        #[arg(long, help = "Run VSC verification before check-in and abort on failures or unaccepted warnings")]
        check_vsc: bool,
    },

    #[command(name = "checkout-activity", about = "Batch check-out all components in an activity ordered by architectural dependency")]
    CheckoutActivity {
        #[arg(long)]
        activity: String,
        #[arg(long)]
        project: Option<String>,
    },

    #[command(name = "checkin-activity", about = "Batch check-in all modified components in an activity with a single comment")]
    CheckinActivity {
        #[arg(long)]
        activity: String,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        comment: Option<String>,
        #[arg(long, help = "Run VSC verification before checking in each component and abort on failures or unaccepted warnings")]
        check_vsc: bool,
    },

    #[command(name = "end-activity", about = "Hard-blocked pre-commit delivery gate (raises PreCommitBoundaryError)")]
    EndActivity {
        #[arg(long)]
        task: String,
        #[arg(long)]
        project: String,
    },

    #[command(name = "prepare-end-activity", about = "Pre-commit verification gate before human handoff")]
    PrepareEndActivity {
        #[arg(long)]
        activity: String,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        skip_vsc: bool,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "sync-activity", about = "Post-End-Activity VRC sync preserving locally CheckedOut/Dirty components")]
    SyncActivity {
        #[arg(long)]
        activity: Option<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        json: bool,
    },

    // === 1.4 Code Intelligence, Revision History & Diff ===
    #[command(flatten)]
    CodeIntel(CodeIntelCommands),

    // === 1.5 Component Generation & Pipeline ===
    #[command(flatten)]
    Gen(GenCommands),

    // === 1.6 Extension & Build Helpers ===
    #[command(flatten)]
    BuildTools(BuildCommands),

    #[command(name = "deploy-test", about = "Push local component changes to server Activity VRC for testing")]
    DeployTest {
        #[arg(long = "type")]
        comp_type: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        activity: String,
        #[arg(long, default_value = "compile-only")]
        mode: String,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        no_checkin: bool,
    },

    #[command(flatten)]
    Tools(ToolsCommands),
}

#[derive(Subcommand, Debug)]
pub enum AuthCommands {
    #[command(about = "List customer workspaces and activity folders")]
    Workspace {
        #[arg(long)]
        list: bool,
        #[arg(long)]
        activities: bool,
    },

    #[command(about = "List configured cloud environments and connection endpoints")]
    Environments {
        #[arg(long)]
        workspace_root: Option<String>,
    },

    #[command(about = "Multi-channel OAuth2 SSO login and status check")]
    Login {
        #[arg(long)]
        ionapi: Option<String>,
        #[arg(long = "env-name", visible_alias = "env")]
        env_name: Option<String>,
        #[arg(long)]
        status: bool,
        #[arg(long)]
        check_only: bool,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        register_protocol: bool,
        #[arg(long, value_name = "SECS", num_args = 0..=1, default_missing_value = "180")]
        wait: Option<f64>,
        #[arg(long)]
        exchange_pending: bool,
        #[arg(long)]
        code: Option<String>,
        #[arg(long)]
        redirect_url: Option<String>,
        #[arg(long)]
        no_browser: bool,
        /// Direct OAuth2 access token (JWT or Bearer) handoff from user
        #[arg(long)]
        access_token: Option<String>,
        /// Optional OAuth2 refresh token to store alongside --access-token
        #[arg(long)]
        refresh_token: Option<String>,
        /// Optional token lifetime in seconds (decoded from JWT exp claim when omitted)
        #[arg(long)]
        expires_in: Option<f64>,
        /// Read direct access token from stdin
        #[arg(long)]
        token_stdin: bool,
        #[arg(long, hide = true)]
        capture_oob: Option<String>,
    },

    #[command(about = "Import .ionapi credentials and synchronize Eclipse preferences")]
    Connect {
        #[arg(long)]
        ionapi: String,
        #[arg(long)]
        manual_auth: bool,
    },

    #[command(about = "Manage persistent background Single-Leader daemon")]
    Daemon {
        #[arg(long)]
        start: bool,
        #[arg(long)]
        foreground: bool,
        #[arg(long)]
        status: bool,
        #[arg(long)]
        stop: bool,
        #[arg(long)]
        restart: bool,
        #[arg(long)]
        token: Option<String>,
        #[arg(long = "idle-timeout")]
        idle_timeout: Option<u64>,
    },
}

#[derive(Subcommand, Debug)]
pub enum ProjectCommands {
    #[command(about = "Browse remote applications and software projects")]
    Project {
        #[arg(long)]
        app: Option<String>,
        #[arg(long)]
        project: Option<String>,
    },

    #[command(name = "project-info", about = "Inspect software project metadata and VRC configuration")]
    ProjectInfo {
        #[arg(long)]
        project: String,
    },

    #[command(about = "Browse activities under a software project")]
    Activity {
        #[arg(long)]
        project: String,
        #[arg(long)]
        activity: Option<String>,
    },

    #[command(name = "new-activity", about = "Create new activity on LN server and bootstrap local workspace")]
    NewActivity {
        #[arg(long)]
        project: String,
        #[arg(long)]
        task: String,
        #[arg(long)]
        desc: Option<String>,
        #[arg(long)]
        user: Option<String>,
    },

    #[command(name = "open-activity", about = "Open and bootstrap an existing activity locally")]
    OpenActivity {
        #[arg(long)]
        project: String,
        #[arg(long)]
        task: String,
        #[arg(long)]
        no_sync_modified: bool,
    },

    #[command(name = "clean-activity", about = "Clean stuck workarea lock on LN server")]
    CleanActivity {
        #[arg(long)]
        project: String,
        #[arg(long)]
        task: String,
    },

    #[command(name = "move-components", about = "Move components between development activities")]
    MoveComponents {
        #[arg(long)]
        source_activity: String,
        #[arg(long)]
        target_task: String,
        #[arg(long)]
        components: String,
    },

    #[command(name = "clean-components", about = "Release locks and remove components from activity")]
    CleanComponents {
        #[arg(long)]
        activity: String,
        #[arg(long)]
        components: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum CodeIntelCommands {
    #[command(name = "compile-source", about = "Ad-hoc server compilation via FglStudio without committing")]
    CompileSource {
        #[arg(long)]
        package: String,
        #[arg(long)]
        source_file: Option<String>,
        #[arg(long)]
        code: Option<String>,
        #[arg(long, allow_hyphen_values = true)]
        flags: Option<String>,
        #[arg(long)]
        activity: Option<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "search-server", about = "Global server regex search across packages via FglStudio")]
    SearchServer {
        #[arg(long)]
        pattern: String,
        #[arg(long)]
        package: Option<String>,
    },

    #[command(name = "call-hierarchy", about = "Call hierarchy and where-used analysis")]
    CallHierarchy {
        #[arg(long)]
        source_file: String,
        #[arg(long)]
        function: String,
        #[arg(long, default_value = "callers")]
        mode: String,
    },

    #[command(name = "open-declaration", about = "Jump to symbol declaration on server")]
    OpenDeclaration {
        #[arg(long)]
        comp: String,
        #[arg(long = "type")]
        comp_type: String,
        #[arg(long)]
        function: String,
    },

    #[command(name = "related-components", about = "Discover script-referenced components")]
    RelatedComponents {
        #[arg(long)]
        package: String,
        #[arg(long)]
        source_file: Option<String>,
        #[arg(long)]
        code: Option<String>,
    },

    #[command(about = "Query server revision history and commit logs")]
    Revisions {
        #[arg(long = "type")]
        comp_type: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        version: Option<String>,
    },

    #[command(name = "diff-component", about = "Script and structural XML diff against server revisions")]
    DiffComponent {
        #[arg(long = "type")]
        comp_type: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        activity: String,
        #[arg(long)]
        revision: Option<i32>,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "generate-report-server", about = "Generate report structure on server via DR_Report wizard")]
    GenerateReportServer {
        #[arg(long)]
        code: String,
        #[arg(long)]
        table: String,
        #[arg(long, default_value = "132")]
        paper_width: String,
        #[arg(long, default_value = "1")]
        report_type: String,
        #[arg(long)]
        activity: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum GenCommands {
    #[command(about = "Generate Table, Label & Domain XML from schema")]
    Table {
        #[arg(long)]
        spec: String,
        #[arg(long)]
        output_dir: Option<String>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        push: bool,
    },

    #[command(about = "Generate Domain XML independently")]
    Domain {
        #[arg(long)]
        spec: String,
        #[arg(long)]
        output_dir: Option<String>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        push: bool,
    },

    #[command(about = "Generate Session XML")]
    Session {
        #[arg(long)]
        spec: String,
        #[arg(long)]
        output_dir: Option<String>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        push: bool,
    },

    #[command(about = "Generate Library XML (Standard DLL)")]
    Library {
        #[arg(long)]
        spec: String,
        #[arg(long)]
        output_dir: Option<String>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        push: bool,
    },

    #[command(about = "Generate Menu XML and Labels")]
    Menu {
        #[arg(long)]
        spec: String,
        #[arg(long)]
        output_dir: Option<String>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        push: bool,
    },

    #[command(about = "Generate Label (.lbl) XML")]
    Label {
        #[arg(long)]
        code: String,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        context: Option<u8>,
        #[arg(long)]
        language: Option<usize>,
        #[arg(long)]
        height: Option<usize>,
        #[arg(long)]
        length: Option<usize>,
        #[arg(long)]
        keyword: Option<String>,
        #[arg(long)]
        activity: String,
        #[arg(long)]
        push: bool,
    },

    #[command(about = "Generate Message (.msg) XML")]
    Message {
        #[arg(long)]
        code: String,
        #[arg(long, default_value = "1")]
        severity: String,
        #[arg(long, default_value = "2")]
        language: usize,
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        activity: String,
        #[arg(long)]
        push: bool,
    },

    #[command(about = "Generate Question (.qst) XML")]
    Question {
        #[arg(long)]
        code: String,
        #[arg(long)]
        domain: Option<String>,
        #[arg(long, default_value = "2")]
        severity: String,
        #[arg(long, default_value = "yes")]
        default_answer: String,
        #[arg(long, default_value = "2")]
        language: usize,
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        activity: String,
        #[arg(long)]
        push: bool,
    },

    #[command(about = "Generate Include Function (.fnc) XML")]
    Function {
        #[arg(long)]
        code: String,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        script_file: Option<String>,
        #[arg(long)]
        activity: String,
        #[arg(long)]
        push: bool,
    },

    #[command(about = "Generate Additional File (.add) XML")]
    Additional {
        #[arg(long)]
        code: String,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        keyword1: Option<String>,
        #[arg(long)]
        keyword2: Option<String>,
        #[arg(long)]
        keyword3: Option<String>,
        #[arg(long)]
        content_file: Option<String>,
        #[arg(long)]
        activity: String,
        #[arg(long)]
        push: bool,
    },

    #[command(about = "Generate Report (.rpt) XML or invoke server DR_Report.Generate")]
    Report {
        #[arg(long)]
        code: String,
        #[arg(long, default_value = "132")]
        paper_width: String,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        script_file: Option<String>,
        #[arg(long)]
        activity: String,
        #[arg(long)]
        from_server: bool,
        #[arg(long)]
        table: Option<String>,
        #[arg(long, default_value = "1")]
        report_type: String,
        #[arg(long, default_value = "1")]
        used_index: String,
        #[arg(long = "input-fields", value_delimiter = ',')]
        input_fields: Vec<String>,
        #[arg(long)]
        push: bool,
    },

    #[command(about = "Generate all components declared in schema in one pass")]
    Component {
        #[arg(long)]
        spec: String,
        #[arg(long)]
        output_dir: Option<String>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        push: bool,
    },

    #[command(about = "Full autonomous pipeline (Gen -> Sync -> Validate -> Build)")]
    Pipeline {
        #[arg(long)]
        spec: String,
        #[arg(long)]
        output_dir: Option<String>,
        #[arg(long)]
        auto_fix: bool,
        #[arg(long)]
        skip_build: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum BuildCommands {
    // === 1.6 Extension Modeler Helpers ===
    #[command(name = "new-extension", about = "Scaffold local extension .4gl script with #context_on blocks")]
    NewExtension {
        #[arg(long = "type")]
        comp_type: String,
        #[arg(long)]
        target: String,
        #[arg(long)]
        output: Option<String>,
    },

    #[command(name = "import-extension", about = "Import extension script from Studio Get cache into local file")]
    ImportExtension {
        #[arg(long)]
        source: String,
        #[arg(long)]
        output: Option<String>,
    },

    #[command(name = "extension-hooks", about = "Inspect and extract clean hook blocks for pasting into LN UI")]
    ExtensionHooks {
        script_path: String,
        #[arg(long)]
        list: bool,
        #[arg(long)]
        hook: Option<String>,
        #[arg(long)]
        copy: bool,
    },

    // === 1.7 Validation, Diagnostics, Build & SCM ===
    #[command(name = "check-script", about = "Offline static 4GL syntax, block balance, and hook check")]
    CheckScript {
        file_path: String,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        json: bool,
    },

    #[command(about = "4-layer activity validation (.admin, XML, cross-ref, 4GL)")]
    Validate {
        activity_path: Option<String>,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        fix: bool,
        #[arg(long)]
        online: bool,
        #[arg(long = "no-cache")]
        no_cache: bool,
        #[arg(long = "check-tiv")]
        check_tiv: bool,
        #[arg(long = "check-permissions")]
        check_permissions: bool,
        #[arg(long = "filter", value_delimiter = ',')]
        filter: Vec<String>,
        #[arg(long = "files", value_delimiter = ',')]
        files: Vec<String>,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "sync-admin", about = "Synchronize 12-extension SCM .admin registration cache")]
    SyncAdmin {
        #[arg(long)]
        activity: String,
        #[arg(long)]
        prune: bool,
    },

    #[command(about = "Decode Eclipse binary problem markers (.markers)")]
    Diagnose {
        #[arg(long)]
        activity: String,
        #[arg(long)]
        errors_only: bool,
    },

    #[command(about = "Trigger JCA remote compile or workbench UI build")]
    Build {
        #[arg(long)]
        activity: String,
        #[arg(long)]
        ui_bridge: bool,
    },

    #[command(about = "Inject 4GL script into Single-XML <expression>")]
    Inject {
        #[arg(long)]
        source: String,
        #[arg(long)]
        target: String,
        #[arg(long)]
        force: bool,
    },

    #[command(about = "Extract 4GL script from Single-XML <expression>")]
    Extract {
        #[arg(long)]
        source: String,
        #[arg(long)]
        output: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum ToolsCommands {
    #[command(name = "mcp-setup", about = "Register Stdio MCP Server in client configuration (Safe JSON merge)")]
    McpSetup {
        #[arg(long, default_value = "generic")]
        client: String,
        #[arg(long)]
        global: bool,
        #[arg(long)]
        config_path: Option<String>,
        #[arg(long)]
        apply: bool,
    },

    #[command(name = "mcp-stdio", about = "Start native JSON-RPC 2.0 MCP server over stdio")]
    McpStdio,

    #[command(name = "export-mcp-schema", about = "Export authoritative JSON Schema manifest for all 34 Stdio MCP tools")]
    ExportMcpSchema,

    #[command(
        disable_help_subcommand = true,
        about = "Verification of Source Code (VSC) lifecycle (check, list, help, accept, decline)"
    )]
    Vsc {
        #[command(subcommand)]
        action: VscAction,
    },

    // === Unified Native Rust Commands ===
    #[command(name = "audit-4gl", about = "Audit 4GL file or directory with static rules")]
    Audit4gl {
        path: String,
        #[arg(long)]
        mode: Option<String>,
        #[arg(long)]
        cloud: bool,
        #[arg(long)]
        rule: Option<String>,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        dd_cache: Option<String>,
        #[arg(long)]
        dd_dir: Option<String>,
    },

    #[command(name = "import-dd-txt", about = "Import Infor LN Table Definition (*.txt / *-cdf.txt) dumps into .ln_dd_cache.json")]
    ImportDdTxt {
        dir: String,
        #[arg(long)]
        out: Option<String>,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "fn-search", about = "Instant zero-copy search across 2,266 bshell functions")]
    FnSearch {
        query: String,
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        cloud_only: bool,
        #[arg(long, default_value = "20")]
        limit: usize,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "doc-search", about = "Search Infor LN Studio programmer guides and studio guide references")]
    DocSearch {
        query: String,
        #[arg(long, value_parser = ["progguide", "studio", "all"])]
        skill: Option<String>,
        #[arg(long)]
        dir: Option<String>,
        #[arg(long)]
        group: Option<String>,
        #[arg(long, default_value = "10")]
        limit: usize,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "doc-read", about = "Read a full documentation page or line range from ./knowledge or ln-kb.db")]
    DocRead {
        path: String,
        #[arg(long)]
        start_line: Option<usize>,
        #[arg(long)]
        end_line: Option<usize>,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "kb-build", about = "Compile ./knowledge Markdown corpus into a single SQLite FTS5 ln-kb.db bundle")]
    KbBuild {
        #[arg(long, default_value = "knowledge")]
        source: String,
        #[arg(long, default_value = "dist/ln-kb.db")]
        out: String,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "kb-sync", about = "Install or update ln-kb.db into ~/.ln_studio/kb/ with SHA256 verification")]
    KbSync {
        #[arg(long)]
        from_file: Option<String>,
        #[arg(long)]
        url: Option<String>,
        #[arg(long)]
        sha256: Option<String>,
        #[arg(long)]
        version: Option<String>,
        #[arg(long)]
        out: Option<String>,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "skill-install", about = "Install embedded lightweight skills offline and migrate legacy ln_studio_skill")]
    SkillInstall {
        #[arg(long, value_parser = ["antigravity", "claude", "cursor", "gemini", "standard"])]
        agent: String,
        #[arg(long)]
        global: bool,
        #[arg(long)]
        target_dir: Option<String>,
        #[arg(long)]
        keep_legacy: bool,
        #[arg(long)]
        json: bool,
    },

    #[command(about = "Check skill-ln PATH, binary/KB version sync, MCP configs, and agent skill status")]
    Doctor {
        #[arg(long)]
        json: bool,
    },

    #[command(name = "verify-studio-build", about = "Zero-dependency JVM .class and owtemplates build differ")]
    VerifyStudioBuild {
        #[arg(long)]
        studio_home: String,
        #[arg(long)]
        json: bool,
    },

    #[command(name = "report-pers", about = "Inspect, validate, pack, and unpack LNUI Report Designer (.zip/XML) personalizations")]
    ReportPers {
        #[command(subcommand)]
        action: ReportPersAction,
    },
}

#[derive(Subcommand, Debug)]
pub enum ReportPersAction {
    #[command(about = "Inspect layout layers, columns, images, and inputfield sorts")]
    Inspect {
        target: String,
        #[arg(long)]
        layout: Option<String>,
        #[arg(long)]
        active_only: bool,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Validate LNUI Report Designer bundle (RPD001-RPD011)")]
    Validate {
        target: String,
        #[arg(long)]
        rpt: Option<String>,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Validate and package directory into root-level .zip")]
    Pack {
        dir: String,
        #[arg(long)]
        out: Option<String>,
        #[arg(long)]
        skip_validate: bool,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Safely unpack root-level .zip export")]
    Unpack {
        zip_path: String,
        #[arg(long)]
        out: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum VscAction {
    #[command(about = "Check whether VSC is enabled on the server (Tier 1)")]
    Check {
        #[arg(long)]
        activity: Option<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "List VSC warnings on the server (Tier 1)")]
    List {
        #[arg(long = "type")]
        comp_type: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        activity: Option<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Get detailed help for a VSC message ID (Tier 1)")]
    Help {
        #[arg(long = "message-id")]
        message_id: String,
        #[arg(long)]
        activity: Option<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Accept a VSC warning with reason (Tier 3: requires --confirm)")]
    Accept {
        #[arg(long = "warning-id")]
        warning_id: String,
        #[arg(long)]
        reason: String,
        #[arg(long)]
        confirm: bool,
        #[arg(long)]
        activity: Option<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Decline a VSC warning (Tier 3: requires --confirm)")]
    Decline {
        #[arg(long = "warning-id")]
        warning_id: String,
        #[arg(long)]
        reason: Option<String>,
        #[arg(long)]
        confirm: bool,
        #[arg(long)]
        activity: Option<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        json: bool,
    },
}
