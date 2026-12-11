use std::collections::HashMap;
use std::fs;
use ln_linter::{Auditor4GL, DataDictionaryCache, FieldMeta, Severity};

#[test]
fn test_valid_dal2_script() {
    let script = r#"
#include <bic_dal>

function extern long before.save.object(long mode)
{
    if mode == DAL_NEW then
        dal.set.error.message("tcgen0001")
        return(DALHOOKERROR)
    endif
    return(0)
}

function extern void item.update(long i.mode)
{
}

function extern long item.check(long has_changed)
{
    return(0)
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "tccom001.dal", Some("dal2"), None);
    let errors: Vec<_> = diags.iter().filter(|d| d.severity == Severity::Error).collect();
    let warnings: Vec<_> = diags.iter().filter(|d| d.severity == Severity::Warning).collect();
    assert_eq!(errors.len(), 0, "Expected 0 errors, got: {:?}", errors);
    assert_eq!(warnings.len(), 0, "Expected 0 warnings, got: {:?}", warnings);
}

#[test]
fn test_dal001_interactive_dialog_rejection() {
    let script = r#"
function extern long before.save.object(long mode)
{
    message("Validation failed")
    ask.enum("Do you want to proceed?", 1)
    return(0)
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "tccom001.dal", Some("dal2"), None);
    let dal001: Vec<_> = diags.iter().filter(|d| d.code == "DAL001").collect();
    assert_eq!(dal001.len(), 2);
    assert!(dal001.iter().all(|d| d.severity == Severity::Error));
}

#[test]
fn test_dal002_hook_signature_validation() {
    let script = r#"
function extern void item.update()
{
}

function extern long item.check()
{
    return(0)
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "tccom001.dal", Some("dal2"), None);
    let dal002: Vec<_> = diags.iter().filter(|d| d.code == "DAL002").collect();
    assert_eq!(dal002.len(), 2);
    assert!(dal002.iter().any(|d| d.message.contains("long i.mode")));
    assert!(dal002.iter().any(|d| d.message.contains("long has_changed")));
}

#[test]
fn test_dal002_command_hook_return_types() {
    let script = r#"
function extern boolean function.approve.before.command()
{
    return(true)
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "whinh4131m000.cln", Some("general"), None);
    let dal002: Vec<_> = diags.iter().filter(|d| d.code == "DAL002").collect();
    assert_eq!(dal002.len(), 1);
    assert!(dal002[0].message.contains("must return 'void' or 'long'"));
}

#[test]
fn test_dal003_void_function_return_expression_rejected() {
    let script = r#"
function extern void function.approve.before.command()
{
    return(true)
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "whinh4131m000.cln", Some("general"), None);
    let dal003: Vec<_> = diags.iter().filter(|d| d.code == "DAL003").collect();
    assert_eq!(dal003.len(), 1);
    assert!(dal003[0].message.contains("Return value for void function not allowed"));
}

#[test]
fn test_dal004_raw_db_mutation_in_ui_script() {
    let script = r#"
table ttccom001

function void update_customer()
{
    db.update(ttccom001, db.retry)
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "tccom001m000.cln", Some("general"), None);
    let dal004: Vec<_> = diags.iter().filter(|d| d.code == "DAL004").collect();
    assert_eq!(dal004.len(), 1);
    assert_eq!(dal004[0].severity, Severity::Error);
    assert!(dal004[0].message.contains("Direct database mutation 'db.update()' on table 'tccom001'"));
}

#[test]
fn test_dal005_transaction_controls_in_dal_rejected() {
    let script = r#"
function extern long before.save.object(long mode)
{
    commit.transaction()
    return(0)
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "tccom001.dal", Some("dal2"), None);
    let dal005: Vec<_> = diags.iter().filter(|d| d.code == "DAL005").collect();
    assert_eq!(dal005.len(), 1);
    assert_eq!(dal005[0].severity, Severity::Error);
    assert!(dal005[0].message.contains("Transaction control 'commit.transaction()' is prohibited"));
}

#[test]
fn test_cld001_cloud_untrusted_function() {
    let script = r#"
#include <bic_cmf>

function void send_legacy_mail()
{
    cmf.create()
}
"#;
    let regular = Auditor4GL::new();
    let diags_reg = regular.audit_content(script, "myscript.cln", Some("general"), None);
    assert!(!diags_reg.iter().any(|d| d.code == "CLD001"));

    let cloud = Auditor4GL::new().with_cloud_mode(true);
    let diags_cloud = cloud.audit_content(script, "myscript.cln", Some("general"), None);
    let cld001: Vec<_> = diags_cloud.iter().filter(|d| d.code == "CLD001").collect();
    assert!(!cld001.is_empty());
    assert_eq!(cld001[0].severity, Severity::Error);
    assert!(cld001[0].message.contains("untrusted"));
}

#[test]
fn test_cld002_deprecated_function() {
    let script = r#"
function void do_field()
{
    add.view.field(1, "x")
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "myscript.cln", Some("general"), None);
    let cld002: Vec<_> = diags.iter().filter(|d| d.code == "CLD002").collect();
    assert!(!cld002.is_empty());
    assert_eq!(cld002[0].severity, Severity::Warning);
    assert!(cld002[0].message.contains("deprecated"));
}

#[test]
fn test_inc001_missing_include_header() {
    let script = r#"
function void process_json()
{
    Json.getString(0, "status")
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "myscript.cln", Some("general"), None);
    let inc001: Vec<_> = diags.iter().filter(|d| d.code == "INC001").collect();
    assert!(!inc001.is_empty());
    assert_eq!(inc001[0].severity, Severity::Warning);
    assert!(inc001.iter().any(|d| d.message.contains("bic_json")));
}

#[test]
fn test_cav001_anti_pattern_double_equality() {
    let script = r#"
function void calculate(double amount)
{
    if amount == 100.0 then
    endif
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "myscript.cln", Some("general"), None);
    let cav001: Vec<_> = diags.iter().filter(|d| d.code == "CAV001").collect();
    assert!(!cav001.is_empty());
    assert_eq!(cav001[0].severity, Severity::Warning);
    assert!(cav001[0].message.contains("floating-point"));
}

#[test]
fn test_syn001_unbalanced_block_detection() {
    let script = r#"
declaration:
    table ttcibd001

function void query_data()
{
    select tcibd001.*
    from tcibd001
    selectdo
        | missing endselect
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "myscript.cln", Some("general"), None);
    let syn001: Vec<_> = diags.iter().filter(|d| d.code == "SYN001").collect();
    assert!(!syn001.is_empty());
    assert_eq!(syn001[0].severity, Severity::Error);
    assert!(syn001[0].message.contains("Unclosed 'select' statement"));
}

#[test]
fn test_syn002_misspelled_section_header() {
    let script = r#"
declarashun:
    table ttcibd001
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "myscript.cln", Some("general"), None);
    let syn002: Vec<_> = diags.iter().filter(|d| d.code == "SYN002").collect();
    assert_eq!(syn002.len(), 1);
    assert_eq!(syn002[0].severity, Severity::Error);
    assert!(syn002[0].message.contains("Unrecognized or misspelled section header"));
    assert!(syn002[0].message.contains("declaration:"));
}

#[test]
fn test_str001_unsliced_logname() {
    let script = r#"
table ttxcmg010

function void set_user()
{
    txcmg010.user = logname$
}
"#;
    let regular = Auditor4GL::new();
    let diags_reg = regular.audit_content(script, "txcmg0110m100.cln", None, None);
    let str001_reg: Vec<_> = diags_reg.iter().filter(|d| d.code == "STR001").collect();
    assert_eq!(str001_reg.len(), 1);
    assert_eq!(str001_reg[0].severity, Severity::Warning);

    let cloud = Auditor4GL::new().with_cloud_mode(true);
    let diags_cloud = cloud.audit_content(script, "txcmg0110m100.cln", None, None);
    let str001_cloud: Vec<_> = diags_cloud.iter().filter(|d| d.code == "STR001").collect();
    assert_eq!(str001_cloud.len(), 1);
    assert_eq!(str001_cloud[0].severity, Severity::Error);
}

#[test]
fn test_str001_properly_sliced_logname() {
    let script = r#"
table ttxcmg010

function void set_user()
{
    txcmg010.user = strip$(shiftl$(logname$))(1; 16)
}
"#;
    let cloud = Auditor4GL::new().with_cloud_mode(true);
    let diags = cloud.audit_content(script, "txcmg0110m100.cln", None, None);
    assert!(!diags.iter().any(|d| d.code == "STR001"));
}

#[test]
fn test_dbg001_raw_message_in_ui_session() {
    let script = r#"
table ttxcmg010

function void do_something()
{
    message("befre insert %1s - ...", txcmg010.user)
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "txcmg0110m100.cln", Some("ui"), None);
    let dbg001: Vec<_> = diags.iter().filter(|d| d.code == "DBG001").collect();
    assert_eq!(dbg001.len(), 1);
    assert_eq!(dbg001[0].severity, Severity::Warning);
}

#[test]
fn test_sql008_array_subscript_in_host_variable() {
    let script = r#"
table ttfacr500

function void query_invoices(long i)
{
    select tfacr500.*
    from   tfacr500 for update
    where  tfacr500.ttyp = :mark_ttyp(1, i)
    and    tfacr500.ninv = :mark_ninv(i)
    selectdo
        commit.transaction()
    endselect
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "ttfacr500.cln", Some("general"), None);
    let sql008: Vec<_> = diags.iter().filter(|d| d.code == "SQL008").collect();
    assert_eq!(sql008.len(), 2);
    assert!(sql008.iter().all(|d| d.severity == Severity::Error));
}

#[test]
fn test_sql008_scalar_host_variables_pass() {
    let script = r#"
table ttfacr500

function void query_invoices()
{
    domain tfgld.ttyp l_ttyp
    domain tfgld.docn l_ninv

    select tfacr500.*
    from   tfacr500 for update
    where  tfacr500.fcom = :comp.num
    and    tfacr500.ttyp = :l_ttyp
    and    tfacr500.ninv = :l_ninv
    selectdo
        commit.transaction()
    endselect
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "ttfacr500.cln", Some("general"), None);
    assert!(!diags.iter().any(|d| d.code == "SQL008"));
}

#[test]
fn test_arr002_1d_domain_string_array_warning() {
    let script = r#"
domain tccom.bpid mark_itbp(500)
domain tcorno orders(10)
domain tfgld.ttyp mark_ttyp(MAX_MARKED_LINES)
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "txcmg0510m000.cln", None, None);
    let arr002: Vec<_> = diags.iter().filter(|d| d.code == "ARR002").collect();
    assert_eq!(arr002.len(), 3);
    assert!(arr002.iter().all(|d| d.severity == Severity::Warning));
}

#[test]
fn test_arr002_numeric_and_2d_string_arrays_pass() {
    let script = r#"
domain tcamnt period_totals(50)
domain tfgld.docn mark_ninv(500)
domain tfacr.trec mark_trec(500)
domain tcdate batch_dates(20)
string mark_itbp(9, 500)
domain tccom.bpid single_bp
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "txcmg0510m000.cln", None, None);
    assert!(!diags.iter().any(|d| d.code == "ARR002"));
}

#[test]
fn test_ast_parser_handles_define_macros_and_sql_subqueries() {
    let script = r#"
declaration:
    table ttdsls400
    table ttdsls401

#define OPEN_IF_VALID(x) \
    if (x) > 0 then \
        x = x + 1 \
    endif

function void complex_query()
{
    long cnt
    cnt = 1
    OPEN_IF_VALID(cnt)

    select tdsls400.*
    from tdsls400 for update
    where tdsls400._index1 = {"SO0001"}
    and exists (
        select tdsls401.*
        from tdsls401
        where tdsls401.orno = tdsls400.orno
        and tdsls401.pono = 10
    )
    selectdo
        cnt = cnt + 1
    endselect
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "tdsls400.cln", Some("general"), None);
    let syn001_errors: Vec<_> = diags.iter().filter(|d| d.code == "SYN001").collect();
    assert_eq!(syn001_errors.len(), 0, "Expected 0 SYN001 errors, got: {:?}", syn001_errors);
}

#[test]
fn test_tbl001_undeclared_table_and_main_table_exemption() {
    let script = r#"
declaration:
    table ttcibd001

function extern long before.save.object(long mode)
{
    if isspace(tdsls400.orno) then
        return(DALHOOKERROR)
    endif

    select tcibd001.item
    from tcibd001
    where tcibd001._index1 = {:tdsls401.item}
    selectdo
    endselect

    return(0)
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "tdsls400.dal", Some("dal2"), None);
    let tbl001: Vec<_> = diags.iter().filter(|d| d.code == "TBL001").collect();
    assert_eq!(tbl001.len(), 1);
    assert!(tbl001[0].message.contains("tdsls401"));

    let auditor_explicit = Auditor4GL::new().with_main_table("tdsls400");
    let diags_explicit = auditor_explicit.audit_content(script, "custom.cln", Some("general"), None);
    let tbl001_exp: Vec<_> = diags_explicit.iter().filter(|d| d.code == "TBL001").collect();
    assert_eq!(tbl001_exp.len(), 1);
    assert!(tbl001_exp[0].message.contains("tdsls401"));
}

#[test]
fn test_tbl002_and_dmn001_dd_cache_validation() {
    let mut cache = DataDictionaryCache::new();
    let mut fields = HashMap::new();
    fields.insert(
        "orno".to_string(),
        FieldMeta {
            name: "orno".to_string(),
            domain: Some("tcorno".to_string()),
            datatype: Some(serde_json::Value::String("string".to_string())),
            ..Default::default()
        },
    );
    fields.insert(
        "ofbp".to_string(),
        FieldMeta {
            name: "ofbp".to_string(),
            domain: Some("tccom.bpid".to_string()),
            datatype: Some(serde_json::Value::String("string".to_string())),
            ..Default::default()
        },
    );
    cache.update_table("tdsls400", fields, None, None);
    cache.update_domain("tcorno", Some("string"), Some(9), None);

    let script = r#"
declaration:
    table ttdsls400
    domain tcorno valid.orno
    domain tcfake.dmn bad.var

function void check_order()
{
    valid.orno = tdsls400.orno
    if isspace(tdsls400.hallucinated_field) then
    endif
}
"#;
    let auditor = Auditor4GL::new().with_dd_cache(cache);
    let diags = auditor.audit_content(script, "test.cln", Some("general"), None);

    let tbl002: Vec<_> = diags.iter().filter(|d| d.code == "TBL002").collect();
    let dmn001: Vec<_> = diags.iter().filter(|d| d.code == "DMN001").collect();

    assert_eq!(tbl002.len(), 1);
    assert!(tbl002[0].message.contains("tdsls400.hallucinated_field"));

    assert_eq!(dmn001.len(), 1);
    assert!(dmn001[0].message.contains("tcfake.dmn"));
}

#[test]
fn test_cav003_call_graph_direct_and_transitive_nested_tx() {
    let script = r#"
declaration:
    table ttdsls400

function void deep_helper_commit()
{
    commit.transaction()
}

function void middle_helper()
{
    deep_helper_commit()
}

function void outer_batch_process()
{
    db.retry.point()
    select tdsls400.*
    from tdsls400 for update
    selectdo
        db.update(ttdsls400, db.retry)
        middle_helper()
    selectempty
    endselect
    commit.transaction()
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "batch.cln", Some("general"), None);
    let cav003: Vec<_> = diags.iter().filter(|d| d.code == "CAV003").collect();
    assert!(!cav003.is_empty());
    assert!(cav003.iter().any(|d| d.message.contains("middle_helper")));
}

#[test]
fn test_ext001_include_boundary_and_missing_dam() {
    let script_outside = r#"
#include <bic_dam>
#context_on "declarations"
#include <bic_sessionext>
#context_off
"#;
    let auditor = Auditor4GL::new();
    let diags_outside = auditor.audit_content(script_outside, "whinh4131m000.cln", None, None);
    let ext001_outside: Vec<_> = diags_outside.iter().filter(|d| d.code == "EXT001" && d.message.contains("outside")).collect();
    assert!(!ext001_outside.is_empty());

    let script_missing_dal = r#"
#context_on "declarations"
#include <bic_sessionext>
#context_off
#context_on "function.run.before.command"
function extern void function.run.before.command()
{
    dal.change.object("whinh435")
}
#context_off
"#;
    let diags_missing = auditor.audit_content(script_missing_dal, "whinh4131m000.cln", None, None);
    let ext001_missing: Vec<_> = diags_missing.iter().filter(|d| d.code == "EXT001" && d.message.contains("Missing '#include <bic_dam>'")).collect();
    assert!(!ext001_missing.is_empty());

    let script_ok = r#"
#context_on "declarations"
#include <bic_sessionext>
#include <bic_dam>
#context_off
#context_on "function.run.before.command"
function extern void function.run.before.command()
{
    dal.change.object("whinh435")
}
#context_off
"#;
    let diags_ok = auditor.audit_content(script_ok, "whinh4131m000.cln", None, None);
    assert!(!diags_ok.iter().any(|d| d.code == "EXT001"));
}

#[test]
fn test_ext002_hook_scope_mismatch() {
    let script_tbl_with_cmd = r#"
#context_on "declarations"
table twhinh431
#include <bic_dal2>
#include <bic_tableext>
#context_off
#context_on "function.approve.before.command"
function extern void function.approve.before.command()
{
}
#context_off
"#;
    let auditor = Auditor4GL::new();
    let diags_tbl = auditor.audit_content(script_tbl_with_cmd, "whinh431.cln", None, None);
    let ext002_tbl: Vec<_> = diags_tbl.iter().filter(|d| d.code == "EXT002").collect();
    assert!(!ext002_tbl.is_empty());
    assert!(ext002_tbl.iter().any(|d| d.message.contains("Form Command hook")));

    let script_ses_with_dal = r#"
#context_on "declarations"
#include <bic_sessionext>
#context_off
#context_on "before.save.object"
function extern long before.save.object(long mode)
{
    return(0)
}
#context_off
"#;
    let diags_ses = auditor.audit_content(script_ses_with_dal, "whinh4131m000.cln", None, None);
    let ext002_ses: Vec<_> = diags_ses.iter().filter(|d| d.code == "EXT002").collect();
    assert!(!ext002_ses.is_empty());
    assert!(ext002_ses.iter().any(|d| d.message.contains("Table DAL hook")));
}

#[test]
fn test_ext003_standard_framework_function_protection_and_balance() {
    let script_custom_fn = r#"
#context_on "declarations"
#include <bic_sessionext>
#context_off

function extern void my_unwrapped_helper()
{
}
"#;
    let auditor = Auditor4GL::new();
    let diags_custom = auditor.audit_content(script_custom_fn, "whinh4131m000.cln", None, None);
    let ext003_custom: Vec<_> = diags_custom.iter().filter(|d| d.code == "EXT003" && d.message.contains("my_unwrapped_helper")).collect();
    assert!(!ext003_custom.is_empty());

    let script_unclosed = r#"
#context_on "declarations"
table ttdsls400
"#;
    let diags_unclosed = auditor.audit_content(script_unclosed, "txesttdsls400_ext.4gl", None, None);
    let ext003_unclosed: Vec<_> = diags_unclosed.iter().filter(|d| d.code == "EXT003" && d.message.contains("Unclosed")).collect();
    assert!(!ext003_unclosed.is_empty());

    let script_unmatched = r#"
#context_off
"#;
    let diags_unmatched = auditor.audit_content(script_unmatched, "txesttdsls400_ext.4gl", None, None);
    let ext003_unmatched: Vec<_> = diags_unmatched.iter().filter(|d| d.code == "EXT003" && d.message.contains("Unmatched")).collect();
    assert!(!ext003_unmatched.is_empty());
}

#[test]
fn test_dmn002_utc_assigned_to_date_field() {
    let script = r#"
table ttxcmg010

function void set_dates()
{
    txcmg010.docd = date.to.utc(2026, 11, 6, 0, 0, 0)
    txcmg010.dued = utc.num()
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "txcmg0110m100.cln", None, None);
    let dmn002: Vec<_> = diags.iter().filter(|d| d.code == "DMN002").collect();
    assert_eq!(dmn002.len(), 2);
    assert!(dmn002.iter().all(|d| d.severity == Severity::Error));
}

#[test]
fn test_tbl003_mandatory_numeric_assigned_zero() {
    let mut cache = DataDictionaryCache::new();
    let mut fields = HashMap::new();
    fields.insert(
        "line".to_string(),
        FieldMeta {
            name: "line".to_string(),
            datatype: Some(serde_json::Value::String("long".to_string())),
            is_mandatory: Some(true),
            ..Default::default()
        },
    );
    cache.update_table("txcmg010", fields, None, None);

    let script = r#"
table ttxcmg010
table ttfacr500

function void process_records()
{
    txcmg010.line = 0
    db.insert(ttxcmg010, db.retry)
}
"#;
    let auditor = Auditor4GL::new().with_dd_cache(cache);
    let diags = auditor.audit_content(script, "txcmg0110m100.cln", None, None);
    let tbl003: Vec<_> = diags.iter().filter(|d| d.code == "TBL003").collect();
    assert_eq!(tbl003.len(), 1);
    assert_eq!(tbl003[0].severity, Severity::Error);
    assert!(tbl003[0].message.contains("Error 205"));
}

#[test]
fn test_dmn003_cross_domain_and_literal_enum_comparisons() {
    let mut cache = DataDictionaryCache::new();
    let mut fields = HashMap::new();
    fields.insert(
        "cdf_stdd".to_string(),
        FieldMeta {
            name: "cdf_stdd".to_string(),
            domain: Some("txbsta".to_string()),
            datatype: Some(serde_json::Value::String("enum".to_string())),
            ..Default::default()
        },
    );
    cache.update_table("tfacr500", fields, None, None);

    let script_cross = r#"
table ttfacr500

function void check_status()
{
    if tfacr500.cdf_stdd <> tfcmg.stdd.selected then
        return
    endif
}
"#;
    let auditor = Auditor4GL::new().with_dd_cache(cache.clone());
    let diags_cross = auditor.audit_content(script_cross, "txcmg0110m100.cln", None, None);
    let dmn003_cross: Vec<_> = diags_cross.iter().filter(|d| d.code == "DMN003").collect();
    assert_eq!(dmn003_cross.len(), 1);
    assert_eq!(dmn003_cross[0].severity, Severity::Error);
    assert!(dmn003_cross[0].message.contains("Cross-domain"));

    let script_lit = r#"
table ttfacr500

function void check_status()
{
    if tfacr500.cdf_stdd == 1 then
        return
    endif
}
"#;
    let diags_lit = auditor.audit_content(script_lit, "txcmg0110m100.cln", None, None);
    let dmn003_lit: Vec<_> = diags_lit.iter().filter(|d| d.code == "DMN003").collect();
    assert_eq!(dmn003_lit.len(), 1);
    assert_eq!(dmn003_lit[0].severity, Severity::Error);
    assert!(dmn003_lit[0].message.contains("Integer literal"));

    let script_zero = r#"
table ttfacr500

function void check_status()
{
    if tfacr500.cdf_stdd == 0 then
        return
    endif
}
"#;
    let diags_zero = auditor.audit_content(script_zero, "txcmg0110m100.cln", None, None);
    let dmn003_zero: Vec<_> = diags_zero.iter().filter(|d| d.code == "DMN003").collect();
    assert_eq!(dmn003_zero.len(), 1);
    assert_eq!(dmn003_zero[0].severity, Severity::Warning);
}

#[test]
fn test_rayon_parallel_directory_audit() {
    let temp_dir = tempfile::tempdir().unwrap();
    let file1 = temp_dir.path().join("file1.cln");
    let file2 = temp_dir.path().join("file2.cln");

    let script1 = "declaration:\n    table ttcibd001\n";
    let script2 = "declarashun:\n    table ttcibd001\n";

    fs::write(&file1, script1).unwrap();
    fs::write(&file2, script2).unwrap();

    let auditor = Auditor4GL::new();
    let diags = auditor.audit_path(temp_dir.path(), Some("general")).unwrap();

    let syn002: Vec<_> = diags.iter().filter(|d| d.code == "SYN002").collect();
    assert_eq!(syn002.len(), 1);
}

#[test]
fn test_audit_single_xml_extension_lib_zero_false_positives() {
    let tmp = tempfile::tempdir().unwrap();
    let lib_path = tmp.path().join("txesssli2620m0.lib");
    let lib_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<Library>
  <name>txesssli2620m0</name>
  <script>
    <Script>
      <expression>#context_on "declarations"
|*------------------------------------------------------------------------------
|* Revision History:
|* 2026-12-09 | DV2600001 | Extension Return Sales Validation | Developer
|*   - Added return sales command validation hook
|* Coding Std: Skill_LN (erp-ln-progguide)
|*------------------------------------------------------------------------------
#include &lt;bic_dam&gt;
#context_off

function extern long get.extension.point.version()
{
    return(3)
}

function extern long ext.get.form.fields()
{
    long node
    node = 0
    return(node)
}

function extern long ext.get.session.indices()
{
    return(0)
}

function extern long ext.get.command.extensions()
{
    return(0)
}

function extern long ext.get.report.extensions()
{
    return(0)
}

#context_on "function.ext.gen.return.man.sales.before.command"
function extern void function.ext.gen.return.man.sales.before.command()
{
    dam.set.error.message("txgen0001")
}
#context_off
</expression>
    </Script>
  </script>
</Library>"#;
    fs::write(&lib_path, lib_xml).unwrap();

    // Also include a pure metadata .tbl file with no <expression>
    let tbl_path = tmp.path().join("txcmg011.tbl");
    fs::write(&tbl_path, r#"<?xml version="1.0" encoding="UTF-8"?><DR_Table><name>txcmg011</name></DR_Table>"#).unwrap();

    let auditor = Auditor4GL::new();
    let diags = auditor.audit_path(tmp.path(), None).unwrap();
    assert!(
        diags.is_empty(),
        "Expected 0 diagnostics on Single-XML extension library and metadata table, got: {:?}",
        diags
    );
}

#[test]
fn test_audit_real_workspace_dev_natt_v01108_zero_false_positives() {
    let real_act = std::path::Path::new(
        r"C:\Users\nutdo\OneDrive\Documents\workspace_lnstudio\SCS_TST\dev_natt_v01108-1 [EXTce01108]",
    );
    if !real_act.exists() {
        eprintln!("[SKIP] Real activity not found at {:?}", real_act);
        return;
    }

    let auditor = Auditor4GL::new();
    let diags = auditor.audit_path(real_act, None).unwrap();
    let false_positive_rules = ["EXT001", "EXT003", "INC001", "DAL003"];
    let false_positives: Vec<_> = diags
        .iter()
        .filter(|d| false_positive_rules.contains(&d.code.as_str()))
        .collect();
    assert!(
        false_positives.is_empty(),
        "Expected 0 EXT001/EXT003/INC001/DAL003 false positives on dev_natt_v01108-1, got: {:?}",
        false_positives
    );

    let clean_files = ["txcmg011.tbl", "txcmg012.tbl", "txcmg0512m000.ses"];
    let clean_file_diags: Vec<_> = diags
        .iter()
        .filter(|d| {
            clean_files.iter().any(|name| d.file.ends_with(name))
                && (d.severity == Severity::Error
                    || (d.severity == Severity::Warning
                        && !matches!(d.code.as_str(), "SQL009" | "SQL010" | "HDR001")))
        })
        .collect();
    assert!(
        clean_file_diags.is_empty(),
        "Expected 0 errors (and no unexpected warnings) on clean files {:?}, got: {:?}",
        clean_files,
        clean_file_diags
    );
}

#[test]
fn test_dal006_and_ext004_catch_and_pass() {
    let bad_script = r#"
#context_on "declarations"
#include <bic_dam>
#context_off
| Additional generated declarations
table twhinh200
#include <bic_dal2>
#include <bic_tableext>
#context_on "functions"
function void get.old.vals() {}
function boolean should.sync(long i.mode) {
    if i.mode = DAL_UPDATE then
        with.old.object.values.do(get.old.vals)
        return(true)
    endif
    return(false)
}
#context_off
#context_on "after.save"
function extern long after.save.object(...) {
    static long mode
    table.super()
    if get.argc() >= 1 then
        mode = get.long.arg(1)
    endif
    if should.sync(mode) then
    endif
    return(0)
}
#context_off
function extern long get.extension.point.version() {
    return(3)
}
"#;
    let auditor = Auditor4GL::new();
    let bad_diags = auditor.audit_content(bad_script, "whinh200.cln", None, None);
    assert!(bad_diags.iter().any(|d| d.code == "DAL006" && d.severity == Severity::Error));
    assert!(bad_diags.iter().filter(|d| d.code == "EXT004" && d.severity == Severity::Error).count() >= 2);

    let good_script = r#"
#context_on "declarations"
#include <bic_dam>
domain whinh.hsta g.old.hsta
boolean g.old.captured
#context_off
| Additional generated declarations
table twhinh200
#include <bic_dal2>
#include <bic_tableext>
#context_on "functions"
function capture.old.vals() {
    g.old.captured = false
}
function boolean should.sync(long i.mode) {
    if i.mode = DAL_NEW or i.mode = -DAL_NEW then
        return(true)
    endif
    if i.mode = DAL_UPDATE or i.mode = -DAL_UPDATE then
        return(not g.old.captured or g.old.hsta <> whinh200.hsta)
    endif
    return(false)
}
#context_off
#context_on "method.is.allowed"
function extern boolean method.is.allowed(long method) {
    on case method
    case DAL_NEW:
        break
    case DAL_UPDATE:
        break
    endcase
    return(true)
}
#context_off
#context_on "before.save"
function extern long before.save.object(long mode) {
    if mode = DAL_UPDATE or mode = -DAL_UPDATE then
        capture.old.vals()
    else
        g.old.captured = false
    endif
    return(0)
}
#context_off
#context_on "after.save"
function extern long after.save.object(...) {
    static long mode
    mode = 0
    if get.argc() >= 1 then
        mode = get.long.arg(1)
    endif
    table.super()
    if should.sync(mode) then
    endif
    g.old.captured = false
    return(0)
}
#context_off
function extern long get.extension.point.version() {
    return(3)
}
"#;
    let good_diags = auditor.audit_content(good_script, "whinh200.cln", None, None);
    let issues: Vec<_> = good_diags
        .iter()
        .filter(|d| d.severity == Severity::Error || d.severity == Severity::Warning)
        .collect();
    assert!(issues.is_empty(), "Expected 0 issues, got: {:?}", issues);
}

#[test]
fn test_cln_ui_session_not_misclassified_as_extension() {
    let ui_script = r#"
declaration:
    table ttxinr110
#include <bic_dam>

before.program:
    clean.mess()

functions:
function extern void exec.process()
{
    message("Ready")
}
"#;
    let auditor = Auditor4GL::new();
    for mode in [None, Some("general")] {
        let diags = auditor.audit_content(ui_script, "Sessions/txinr1110m000.cln", mode, None);
        let ext_diags: Vec<_> = diags.iter().filter(|d| d.code.starts_with("EXT")).collect();
        assert!(
            ext_diags.is_empty(),
            "Standard UI .cln should not emit EXT* under mode={:?}: {:?}",
            mode,
            ext_diags
        );
    }

    let diags_tbl_general = auditor.audit_content(ui_script, "whinh431.cln", Some("general"), None);
    assert!(!diags_tbl_general.iter().any(|d| d.code.starts_with("EXT")));

    let ext_script = r#"
#context_on "declarations"
#include <bic_tableext>
#context_off
function extern void unwrapped_helper()
{
}
"#;
    let diags_ext = auditor.audit_content(ext_script, "Extension/whinh431.cln", Some("general"), None);
    assert!(diags_ext.iter().any(|d| d.code == "EXT003"));
}

#[test]
fn test_dd_txt_importer_and_auto_dd_cache_loading() {
    let tbl_txt = r#"----- หน้า 1 -----
Date : 26-10-27 [ 16:48, Asi ] Table Definitions by Package / Table / VRC Page : 1
Table : ci sli 220 Manual Sales Invoice Headers Update Reference Message:
Field Name Description Domain Datatype Physic. Mand. Acti Refer. Reference
1 sfcp Financial Company ( cisli.sfcp ) tcncmp Integer 2 Yes Yes tc emm 170 Mandatory
2 msid Manual Sales ID ( cisli.msid ) tcorno String 9 Yes Yes Not applicab
3 rate Rate ( cisli.rate ) tcratc Double 3 8 No Yes Not applicab
4 srtp Source Type ( cisli.srtp ) tcsli.srtp Enumerate 1 Yes Yes Not applicab
5 cmba Not applicab
   sfcp Child Field
   msid Child Field
Index Description Index Parts Dupl Acti
1 2 3 4 5 6 7 8 9 10
1 Financial Company, Manual Sales ID cmba No Yes
"#;
    let cdf_txt = r#"----- หน้า 1 -----
Table : cisli220 Manual Sales Invoice Headers
Field Multi I.Hidden I.Hidden I.Hidden Data Type Domain List Initial value (name) Calc Acti Avai Origin
bank [ 1 ] Bank Code No No No Yes String tc mcs.str20m No Yes Yes Manual
"#;

    let tmp = tempfile::tempdir().unwrap();
    let dd_dir = tmp.path().join("Table Definitions");
    std::fs::create_dir_all(&dd_dir).unwrap();
    std::fs::write(dd_dir.join("cisli220.txt"), tbl_txt).unwrap();
    std::fs::write(dd_dir.join("cisli220-cdf.txt"), cdf_txt).unwrap();

    let cache_path = tmp.path().join(".ln_dd_cache.json");
    std::fs::write(
        &cache_path,
        r#"{"version":"1.0","tables":{},"domains":{"tcsli.srtp":{"name":"tcsli.srtp","datatype":"7","constants":{"sales.order":"1"}}}}"#,
    )
    .unwrap();

    let mut cache = DataDictionaryCache::from_path(&cache_path);
    cache.ingest_dd_txt_dir(&dd_dir).unwrap();
    cache.save_to_path(&cache_path).unwrap();

    assert!(cache.has_table("cisli220"));
    assert!(cache.has_field("cisli220", "rate"));
    assert!(cache.has_field("cisli220", "cdf_bank"));
    assert_eq!(
        cache.get_field("cisli220", "rate").and_then(|f| f.datatype.as_ref()).and_then(|v| v.as_str()),
        Some("2")
    );
    assert_eq!(cache.get_index_columns("cisli220", "1"), Some(vec!["sfcp".to_string(), "msid".to_string()]));
    assert!(cache.get_domain("tcsli.srtp").and_then(|d| d.constants.as_ref()).is_some_and(|c| c.contains_key("sales.order")));
    assert_eq!(cache.get_domain("tcorno").and_then(|d| d.length), Some(9));
    assert_eq!(
        cache.get_field("cisli220", "rate").and_then(|f| f.max_length.as_ref()).and_then(|v| v.as_str()),
        Some("8")
    );

    let auditor = Auditor4GL::new();
    assert!(auditor.is_string_domain("tcorno", Some(&cache)));
    assert!(!auditor.is_string_domain("tcratc", Some(&cache)));

    // Also verify Auditor4GL::audit_path auto-discovers .ln_dd_cache.json from parent directory without explicit dd_cache
    let script_path = tmp.path().join("check_sli.cln");
    std::fs::write(
        &script_path,
        "declaration:\n    table tcisli220\nfunction void run_it() {\n    cisli220.bad_col = 1\n    cisli220.cdf_bank = \"OK\"\n    if cisli220.srtp <> 1 then\n    endif\n}\n",
    )
    .unwrap();
    let diags = Auditor4GL::new().audit_path(&script_path, Some("general")).unwrap();
    assert!(diags.iter().any(|d| d.code == "TBL002" && d.message.contains("bad_col")));
    assert!(!diags.iter().any(|d| d.code == "TBL002" && d.message.contains("cdf_bank")));
    assert!(diags.iter().any(|d| d.code == "DMN003" && d.severity == Severity::Error));
}

#[test]
fn test_new_runtime_trap_and_sql_hygiene_rules() {
    let dd_json = serde_json::json!({
        "tables": {
            "whinr110": {
                "name": "whinr110",
                "fields": {
                    "item": {"name": "item", "domain": "tcitem", "datatype": "6"},
                    "qstk": {"name": "qstk", "domain": "tcqiv1", "datatype": "2"},
                    "trdt": {"name": "trdt", "domain": "tcdate", "datatype": "14"}
                },
                "indices": {"1": ["item", "trdt"]}
            },
            "cisli310": {
                "name": "cisli310",
                "fields": {
                    "sfcp": {"name": "sfcp", "domain": "tcncmp", "datatype": "3"},
                    "srcp": {"name": "srcp", "domain": "tcncmp", "datatype": "3"},
                    "srtp": {"name": "srtp", "domain": "tcsli.srtp", "datatype": "7"},
                    "orno": {"name": "orno", "domain": "tcorno", "datatype": "6"}
                },
                "indices": {
                    "1": ["sfcp", "orno"],
                    "2": ["srcp", "srtp", "orno"]
                }
            }
        },
        "domains": {
            "tcitem": {"name": "tcitem", "datatype": "6"},
            "tcqiv1": {"name": "tcqiv1", "datatype": "2"},
            "tcdate": {"name": "tcdate", "datatype": "14"},
            "tcncmp": {"name": "tcncmp", "datatype": "3"},
            "tcsli.srtp": {"name": "tcsli.srtp", "datatype": "7"},
            "tcorno": {"name": "tcorno", "datatype": "6"}
        }
    });
    let dd = DataDictionaryCache::from_json_value(&dd_json);

    let bad_script = r#"
declaration:
    table twhinr110
    table tcisli310

function extern long before.save.object(long mode)
{
    dal.set.error.message("@txinr0001")
    return(DALHOOKERROR)
}

function void export_csv()
{
    long fp, y, m, d, hh, mm, ss
    double l_tol
    string line_buf(256)

    fp = seq.open("out.csv", "wt")
    seq.puts(chr$(239) & chr$(187) & chr$(191), fp)
    utc.to.date(whinr110.trdt, y, m, d, hh, mm, ss)
    line_buf = sprintf$("%04d-%02d-%02d", y, m, d)
    seq.puts(line_buf, fp)

    if whinr110.qstk <> 0 then
    endif
    if l_tol = 0 then
    endif

    select cisli310.orno
    from cisli310
    where cisli310.orno = "SO001"
    selectdo
    endselect

    select whinr110.item
    from whinr110
    where whinr110._index1 = {"ITEM1"}
    selectdo
    endselect
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(bad_script, "txinr1110m000.cln", Some("general"), Some(&dd));
    for (code, sev) in [
        ("DAL007", Severity::Error),
        ("STR002", Severity::Error),
        ("CAV004", Severity::Error),
        ("DMN004", Severity::Warning),
        ("SQL009", Severity::Warning),
        ("SQL010", Severity::Warning),
        ("SQL011", Severity::Warning),
    ] {
        assert!(
            diags.iter().any(|d| d.code == code && d.severity == sev),
            "Expected {code} ({sev:?}), got: {diags:?}"
        );
    }
    assert!(diags.iter().filter(|d| d.code == "CAV004").count() >= 2);

    let good_script = r#"
declaration:
    table twhinr110
    table tcisli310

function extern long before.save.object(long mode)
{
    dal.set.error.message("txinr0001")
    dal.set.error.message("@Literal validation error")
    return(DALHOOKERROR)
}

function void export_csv()
{
    long fp, local_utc, y, m, d, hh, mm, ss
    double l_tol
    domain tcorno l.orno
    string line_buf(256)

    fp = seq.open("out.csv", "wb")
    seq.puts(chr$(239) & chr$(187) & chr$(191), fp)
    local_utc = utc.to.local(whinr110.trdt)
    utc.to.date(local_utc, y, m, d, hh, mm, ss)
    line_buf = sprintf$("%04d-%02d-%02d", y, m, d)
    seq.puts(line_buf, fp)

    if double.cmp(whinr110.qstk, 0.0, 0.0001) <> 0 then
    endif
    if double.cmp(l_tol, 0.0, 0.0001) = 0 then
    endif

    select cisli310.orno:l.orno
    from cisli310
    where cisli310.srcp = 100
    and cisli310.srtp = tcsli.srtp.sales
    and cisli310.orno = "SO001"
    selectdo
    endselect
}
"#;
    let clean_diags = auditor.audit_content(good_script, "txinr1110m000.cln", Some("general"), Some(&dd));
    for code in ["DAL007", "STR002", "CAV004", "DMN004", "SQL009", "SQL010", "SQL011"] {
        assert!(
            !clean_diags.iter().any(|d| d.code == code),
            "Unexpected {code} false positive: {:?}",
            clean_diags.iter().filter(|d| d.code == code).collect::<Vec<_>>()
        );
    }
}

#[test]
fn test_dmn002_tcdate_utc_allowed_vs_tfgld_date_error() {
    let mut dd = DataDictionaryCache::new();
    dd.ingest_json(&serde_json::json!({
        "tables": {
            "cisli305": {
                "name": "cisli305",
                "fields": {
                    "idat": {"name": "idat", "domain": "tcdate", "datatype": "14"}
                }
            },
            "txcmg010": {
                "name": "txcmg010",
                "fields": {
                    "docd": {"name": "docd", "domain": "tfgld.date", "datatype": "9"}
                }
            }
        }
    }));

    let script = r#"
declaration:
    table tcisli305
    table ttxcmg010
    domain tcdate l.idat
    domain tfgld.date l.docd

function void test_dates()
{
    l.idat = utc.num()
    cisli305.idat = utc.num()
    l.docd = utc.num()
    txcmg010.docd = date.to.utc(2026, 11, 27, 0, 0, 0)
}
"#;
    let auditor = Auditor4GL::new();
    let diags = auditor.audit_content(script, "txsli3240m000.cln", Some("general"), Some(&dd));
    let dmn002: Vec<_> = diags.iter().filter(|d| d.code == "DMN002").collect();
    assert_eq!(dmn002.len(), 2, "Expected 2 DMN002 errors only on tfgld.date targets: {dmn002:?}");
    assert!(dmn002.iter().any(|d| d.message.contains("l.docd")));
    assert!(dmn002.iter().any(|d| d.message.contains("txcmg010.docd")));
    assert!(!dmn002.iter().any(|d| d.message.contains("idat")));
}

#[test]
fn test_cav005_extern_passed_as_ref_and_dmn001_uncached_info() {
    let tmp = tempfile::tempdir().unwrap();
    let lib_dir = tmp.path().join("tx").join("library").join("sli");
    let ses_dir = tmp.path().join("tx").join("session").join("sli");
    std::fs::create_dir_all(&lib_dir).unwrap();
    std::fs::create_dir_all(&ses_dir).unwrap();
    std::fs::write(
        lib_dir.join("txslidll0001.lib"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Library><name>txslidll0001</name><Source><expression>function extern void txslidll0001.unpack(string i.buf, ref domain tctran o.ttyp)
{
}
</expression></Source></DR_Library>"#,
    )
    .unwrap();

    let ses_script = r#"
declaration:
    #pragma used dll otxslidll0001
    extern domain tctran dlg.ttyp
    domain tctran l.ttyp

functions:
function void local.helper(ref domain tctran o.val)
{
}

function extern void run.me()
{
    txslidll0001.unpack("A", dlg.ttyp)
    local.helper(dlg.ttyp)
    txslidll0001.unpack("A", l.ttyp)
    local.helper(l.ttyp)
}
"#;
    let ses_file = ses_dir.join("txsli3240m000.cln");
    std::fs::write(&ses_file, ses_script).unwrap();

    let auditor = Auditor4GL::new();
    let diags = auditor.audit_path(&ses_file, Some("general")).unwrap();
    let cav005: Vec<_> = diags.iter().filter(|d| d.code == "CAV005").collect();
    assert_eq!(cav005.len(), 2, "Expected 2 CAV005 warnings, got: {cav005:?}");
    assert!(cav005.iter().all(|d| d.severity == Severity::Warning && d.message.contains("dlg.ttyp")));

    let dmn001_info: Vec<_> = diags.iter().filter(|d| d.code == "DMN001").collect();
    assert_eq!(dmn001_info.len(), 1, "Expected 1 uncached DMN001 INFO notice: {dmn001_info:?}");
    assert_eq!(dmn001_info[0].severity, Severity::Info);
}

#[test]
fn test_hdr001_custom_tx_and_extension_headers() {
    let auditor = Auditor4GL::new();

    // 1. Custom tx* script missing header -> HDR001 warning mentioning both missing items
    let missing_both = r#"|*******************************************************************************
|* txsfc0464m000  B61O_a_ext
|* Print Production Plan
|* nsrikase
|* 2026-01-10 [06:06]
|*******************************************************************************
|* Script Type: 123
|*******************************************************************************
declaration:
"#;
    let diags1 = auditor.audit_content(missing_both, "txsfc0464m000.cln", Some("general"), None);
    let hdr1: Vec<_> = diags1.iter().filter(|d| d.code == "HDR001").collect();
    assert_eq!(hdr1.len(), 1, "Expected 1 HDR001 warning: {diags1:?}");
    assert_eq!(hdr1[0].severity, Severity::Warning);
    assert_eq!(hdr1[0].line, 1);
    assert!(hdr1[0].message.contains("Revision History"));
    assert!(hdr1[0].message.contains("Coding Std: Skill_LN"));

    // 2. Custom tx* script with Revision History but missing Coding Std: Skill_LN
    let missing_credit = r#"|*******************************************************************************
|* txslidll0001  B61O_a_ext
|* Data Access Engine
|*------------------------------------------------------------------------------
|* Revision History:
|* 2026-12-09 | DV2600296 | Invoice Validation | Developer
|*   - Added status check
|*******************************************************************************
|* Script Type: Library
|*******************************************************************************
declaration:
"#;
    let diags2 = auditor.audit_content(missing_credit, "txslidll0001.cln", Some("general"), None);
    let hdr2: Vec<_> = diags2.iter().filter(|d| d.code == "HDR001").collect();
    assert_eq!(hdr2.len(), 1, "Expected 1 HDR001 warning: {diags2:?}");
    assert!(!hdr2[0].message.contains("Revision History entry"));
    assert!(hdr2[0].message.contains("Coding Std: Skill_LN"));

    // 3. Compliant custom tx* script -> 0 HDR001 diagnostics
    let compliant_tx = r#"|*******************************************************************************
|* txslidll0001  B61O_a_ext
|* Data Access Engine
|*------------------------------------------------------------------------------
|* Revision History:
|* 2026-12-09 | DV2600296 | Invoice Validation | Developer
|*   - Added status check
|*******************************************************************************
|* Script Type: Library
|* Coding Std: Skill_LN (erp-ln-progguide)
|*******************************************************************************
declaration:
"#;
    let diags3 = auditor.audit_content(compliant_tx, "txslidll0001.cln", Some("general"), None);
    assert!(
        !diags3.iter().any(|d| d.code == "HDR001"),
        "Unexpected HDR001 on compliant tx* script: {diags3:?}"
    );

    // 4. Compliant Extension Modeler txes* with block inside #context_on "declarations" -> 0 HDR001 & 0 EXT003
    let compliant_ext = r#"|*******************************************************************************
|* txesssli8110m0  0  VRC B61O a  ext
|*******************************************************************************
#include <bic_interface>
#context_on "declarations"
|*------------------------------------------------------------------------------
|* Revision History:
|* 2026-12-09 | DV2600296 | Extension Hook Validation | Developer
|*   - Added selection check
|* Coding Std: Skill_LN (erp-ln-progguide)
|*------------------------------------------------------------------------------
#include <bic_sessionext>
#context_off

function extern long get.extension.point.version()
{
    return(3)
}
"#;
    let diags4 = auditor.audit_content(compliant_ext, "txesssli8110m0.cln", None, None);
    assert!(
        !diags4.iter().any(|d| d.code == "HDR001" || d.code == "EXT003"),
        "Unexpected HDR001/EXT003 on compliant extension: {diags4:?}"
    );

    // 5. Extension Modeler txes* placing revision/credit outside #context_on -> emits HDR001
    let outside_ext = r#"|*******************************************************************************
|* txesssli8110m0  0  VRC B61O a  ext
|* 2026-12-09 | DV2600296 | Extension Hook Validation | Developer
|* Coding Std: Skill_LN (erp-ln-progguide)
|*******************************************************************************
#include <bic_interface>
#context_on "declarations"
#include <bic_sessionext>
#context_off

function extern long get.extension.point.version()
{
    return(3)
}
"#;
    let diags5 = auditor.audit_content(outside_ext, "txesssli8110m0.cln", None, None);
    let hdr5: Vec<_> = diags5.iter().filter(|d| d.code == "HDR001").collect();
    assert_eq!(hdr5.len(), 1, "Expected 1 HDR001 warning on outside extension header: {diags5:?}");
    assert!(hdr5[0].message.contains("#context_on \"declarations\""));

    // 6. Standard non-tx* script -> 0 HDR001 diagnostics
    let std_script = r#"|*******************************************************************************
|* tdsls4100m000
|*******************************************************************************
declaration:
"#;
    let diags6 = auditor.audit_content(std_script, "tdsls4100m000.cln", Some("general"), None);
    assert!(
        !diags6.iter().any(|d| d.code == "HDR001"),
        "HDR001 must not trigger on standard non-tx* script: {diags6:?}"
    );
}

#[test]
fn test_dal008_bic_dal2_poisoned_ui_globals() {
    let auditor = Auditor4GL::new();

    let bad_ext = r#"
#include <bic_dal2>
#include <bic_tableext>
#context_on "declarations"
#context_off
#context_on "functions"
function void log_caller()
{
    string caller(32)
    caller = strip$(prog.name$)
    if marked then
        attr.color = 1
    endif
    fattr.total = form.curr
    if actual.occ > filled.occ or curr.key = 1 then
    endif
}
#context_off
"#;
    let diags = auditor.audit_content(bad_ext, "whwmd530.cln", Some("dal2"), None);
    let dal008: Vec<_> = diags.iter().filter(|d| d.code == "DAL008").collect();
    assert!(
        dal008.len() >= 8,
        "Expected >= 8 DAL008 errors for UI globals in DAL2, got: {dal008:?}"
    );
    assert!(dal008.iter().all(|d| d.severity == Severity::Error));
    assert!(dal008.iter().any(|d| d.message.contains("prog.name$")));
    assert!(dal008.iter().any(|d| d.message.contains("attr.color")));

    // Also triggered via #include <bic_dal2> even in auto mode
    let diags_auto = auditor.audit_content(bad_ext, "custom_dal.cln", None, None);
    assert!(diags_auto.iter().any(|d| d.code == "DAL008"));

    // Normal UI session script AND table field whwmd530.marked must NOT trigger DAL008
    let ok_ui = r#"
declaration:
    table twhwmd530
functions:
function void ui_ok()
{
    string s(32)
    s = strip$(prog.name$)
    if whwmd530.marked = tcyesno.yes then
    endif
}
"#;
    let ok_diags = auditor.audit_content(ok_ui, "txwmd5430m000.cln", Some("general"), None);
    assert!(
        !ok_diags.iter().any(|d| d.code == "DAL008"),
        "UI script should not trigger DAL008: {ok_diags:?}"
    );

    let ok_dal_col = r#"
#include <bic_dal2>
#include <bic_tableext>
#context_on "functions"
function void check_tbl_col()
{
    if whwmd530.marked = tcyesno.yes then
    endif
}
#context_off
"#;
    let ok_col_diags = auditor.audit_content(ok_dal_col, "whwmd530.cln", Some("dal2"), None);
    assert!(
        !ok_col_diags.iter().any(|d| d.code == "DAL008"),
        "Table column whwmd530.marked should not trigger DAL008: {ok_col_diags:?}"
    );
}

#[test]
fn test_ext004_table_super_expression_context_forbidden() {
    let auditor = Auditor4GL::new();

    let bad_super = r#"
| Additional generated declarations
table ttdsls401
#include <bic_dal2>
#include <bic_tableext>
#context_on "after.save"
function extern long after.save.object(...)
{
    static long mode
    static long ret
    if get.argc() >= 1 then
        mode = get.long.arg(1)
    endif
    ret = table.super()
    if table.super() then
    endif
    if mode = DAL_NEW or mode = -DAL_NEW then
    endif
    return(table.super())
}
#context_off
function extern long get.extension.point.version()
{
    return(3)
}
"#;
    let diags = auditor.audit_content(bad_super, "tdsls401.cln", Some("dal2"), None);
    let ext004: Vec<_> = diags
        .iter()
        .filter(|d| d.code == "EXT004" && d.severity == Severity::Error && d.message.contains("statement macro"))
        .collect();
    assert_eq!(
        ext004.len(),
        3,
        "Expected 3 EXT004 statement-macro errors for assign/if/return table.super(), got: {diags:?}"
    );

    let good_super = r#"
| Additional generated declarations
table ttdsls401
#include <bic_dal2>
#include <bic_tableext>
#context_on "after.save"
function extern long after.save.object(...)
{
    static long mode
    if get.argc() >= 1 then
        mode = get.long.arg(1)
    endif
    table.super()
    if mode = DAL_NEW or mode = -DAL_NEW then
    endif
    return(0)
}
#context_off
function extern long get.extension.point.version()
{
    return(3)
}
"#;
    let good_diags = auditor.audit_content(good_super, "tdsls401.cln", Some("dal2"), None);
    assert!(
        !good_diags.iter().any(|d| d.code == "EXT004"),
        "Standalone table.super() must not trigger EXT004: {good_diags:?}"
    );
}

#[test]
fn test_api001_reserved_namespace_unknown_functions() {
    let auditor = Auditor4GL::new().with_cloud_mode(true);

    let script = r#"
declaration:
    #include <bic_dam>
    #define db.macro.helper(x) x

function long db.local.helper()
{
    return(0)
}

function void test_calls()
{
    long fp
    string buf(32)
    dal.reset.object("tdsls400")
    db.nonexistent.op()
    seq.fake.read(fp)
    utc.nonexistent.fn()
    stpapi.nonexistent.cmd("tdsls4100m000")

    |* Valid calls in KB, AFS allowlist, local fn, and #define macro
    dal.clear.error.messages()
    buf = utc.to.inputstr$(utc.num(), "%D002", "%u001", "UTC")
    stpapi.put.field("tdsls4100m000", "tdsls400.orno", "SO1")
    stpapi.end.session("tdsls4100m000")
    db.local.helper()
    fp = db.macro.helper(1)
}
"#;
    let diags = auditor.audit_content(script, "txwmd5430m000.cln", Some("general"), None);
    let api001: Vec<_> = diags.iter().filter(|d| d.code == "API001").collect();
    assert_eq!(
        api001.len(),
        5,
        "Expected 5 API001 errors (1 per reserved namespace), got: {api001:?}"
    );
    assert!(api001.iter().all(|d| d.severity == Severity::Error));
    for bad in [
        "dal.reset.object",
        "db.nonexistent.op",
        "seq.fake.read",
        "utc.nonexistent.fn",
        "stpapi.nonexistent.cmd",
    ] {
        assert!(
            api001.iter().any(|d| d.message.contains(bad)),
            "Missing API001 for {bad}: {api001:?}"
        );
    }
    for ok in [
        "dal.clear.error.messages",
        "utc.to.inputstr$",
        "stpapi.put.field",
        "stpapi.end.session",
        "db.local.helper",
        "db.macro.helper",
    ] {
        assert!(
            !api001.iter().any(|d| d.message.contains(ok)),
            "Unexpected API001 false positive for {ok}: {api001:?}"
        );
    }
}

#[test]
fn test_dmn003_etol_numeric_and_macro_comparison() {
    let auditor = Auditor4GL::new();
    let script = r#"
declaration:
    #define PRBT.HANDLING.UNIT 80
    domain tcprbt l.prbt

functions:
function void check_prbt()
{
    if etol(l.prbt) = 80 then
    endif
    if etol(l.prbt) = PRBT.HANDLING.UNIT then
    endif
    if 80 <> etol(l.prbt) then
    endif
    if etol(l.prbt) = etol(tcprbt.handling.units) then
    endif
}
"#;
    let diags = auditor.audit_content(script, "tdsls401.cln", Some("general"), None);
    let dmn003: Vec<_> = diags.iter().filter(|d| d.code == "DMN003").collect();
    assert_eq!(
        dmn003.len(),
        3,
        "Expected 3 DMN003 warnings for etol() literal/macro comparisons, got: {dmn003:?}"
    );
    assert!(dmn003.iter().all(|d| d.severity == Severity::Warning));
}

#[test]
fn test_audit_ignore_inline_suppression_allowlist() {
    let auditor = Auditor4GL::new().with_cloud_mode(true);
    let script = r#"
declaration:
    table twhwmd530

functions:
function void test_suppressions()
{
    |#audit-ignore DAL004: ADR-0006 server stamp on read-only CDF
    db.update(twhwmd530, db.retry)

    db.update(twhwmd530, db.retry)  |#audit-ignore DAL004: ADR-0006 same-line stamp

    |#audit-ignore DAL004:
    db.update(twhwmd530, db.retry)

    dal.reset.object("whwmd530")    |#audit-ignore API001: cannot suppress hard rule
    message("debug")                |#audit-ignore DBG001: approved interactive prompt
}
"#;
    let diags = auditor.audit_content(script, "txwmd5430m000.cln", Some("general"), None);
    let dal004: Vec<_> = diags.iter().filter(|d| d.code == "DAL004").collect();
    assert_eq!(
        dal004.len(),
        1,
        "Only the DAL004 missing a reason should remain; got: {dal004:?}"
    );
    assert!(
        diags.iter().any(|d| d.code == "API001"),
        "API001 must NOT be suppressible via #audit-ignore: {diags:?}"
    );
    assert!(
        !diags.iter().any(|d| d.code == "DBG001"),
        "Allowlisted DBG001 with reason should be suppressed: {diags:?}"
    );
}

