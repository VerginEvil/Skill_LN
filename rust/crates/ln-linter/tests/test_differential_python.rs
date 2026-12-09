use std::io::Write;

use ln_linter::{Auditor4GL, DataDictionaryCache, Severity};

#[test]
fn test_golden_all_25_rules() {
    let mut dd_temp = tempfile::Builder::new()
        .prefix("dd_cache_")
        .suffix(".json")
        .tempfile()
        .unwrap();

    let dd_json = r#"{
  "version": "1.0",
  "tables": {
    "tdsls400": {
      "name": "tdsls400",
      "fields": {
        "orno": {"name": "orno", "domain": "tcorno", "datatype": "string"}
      }
    },
    "txcmg010": {
      "name": "txcmg010",
      "fields": {
        "line": {"name": "line", "datatype": "long", "isMandatory": true}
      }
    },
    "tfacr500": {
      "name": "tfacr500",
      "fields": {
        "cdf_stdd": {"name": "cdf_stdd", "domain": "txbsta", "datatype": "enum"}
      }
    }
  },
  "domains": {
    "tcorno": {
      "name": "tcorno",
      "datatype": "string"
    }
  }
}"#;
    dd_temp.write_all(dd_json.as_bytes()).unwrap();
    let dd_cache = DataDictionaryCache::from_path(dd_temp.path());

    type GoldenRuleCase<'a> = (&'a str, &'a str, Option<&'a str>, bool, bool, Option<&'a str>, &'a str, Severity, usize);
    // (script, file_ext, mode, cloud, use_dd, main_table, expected_code, expected_severity, expected_line)
    let test_cases: Vec<GoldenRuleCase<'_>> = vec![
        // 1. SYN001
        (
            r#"
declaration:
    table ttcibd001
function void q() {
    select tcibd001.*
    from tcibd001
    selectdo
}
"#,
            ".cln",
            Some("general"),
            false,
            false,
            None,
            "SYN001",
            Severity::Error,
            5,
        ),
        // 2. SYN002
        (
            r#"
declarashun:
    table ttcibd001
"#,
            ".cln",
            Some("general"),
            false,
            false,
            None,
            "SYN002",
            Severity::Error,
            2,
        ),
        // 3. INC001
        (
            r#"
function void process_json() {
    Json.getString(0, "status")
}
"#,
            ".cln",
            Some("general"),
            false,
            false,
            None,
            "INC001",
            Severity::Warning,
            3,
        ),
        // 4. ARR002
        (
            r#"
domain tccom.bpid mark_itbp(500)
"#,
            ".cln",
            Some("general"),
            false,
            false,
            None,
            "ARR002",
            Severity::Warning,
            2,
        ),
        // 5. SQL008
        (
            r#"
table ttfacr500
function void q() {
    select tfacr500.*
    from tfacr500
    where tfacr500.ttyp = :mark_ttyp(1)
    selectdo
    endselect
}
"#,
            ".cln",
            Some("general"),
            false,
            false,
            None,
            "SQL008",
            Severity::Error,
            6,
        ),
        // 6. STR001
        (
            r#"
table ttxcmg010
function void set_user() {
    txcmg010.user = logname$
}
"#,
            ".cln",
            Some("general"),
            true,
            false,
            None,
            "STR001",
            Severity::Error,
            4,
        ),
        // 7. CAV001
        (
            r#"
function void calc(double x) {
    if x == 100.0 then
    endif
}
"#,
            ".cln",
            Some("general"),
            false,
            false,
            None,
            "CAV001",
            Severity::Warning,
            3,
        ),
        // 8. DBG001
        (
            r#"
function void do_msg() {
    message("hello")
}
"#,
            ".cln",
            Some("general"),
            false,
            false,
            None,
            "DBG001",
            Severity::Warning,
            3,
        ),
        // 9. CLD001
        (
            r#"
#include <bic_cmf>
function void send_legacy_mail() {
    cmf.create()
}
"#,
            ".cln",
            Some("general"),
            true,
            false,
            None,
            "CLD001",
            Severity::Error,
            4,
        ),
        // 10. CLD002
        (
            r#"
function void do_field() {
    add.view.field(1, "x")
}
"#,
            ".cln",
            Some("general"),
            false,
            false,
            None,
            "CLD002",
            Severity::Warning,
            3,
        ),
        // 11. DAL001
        (
            r#"
function extern long before.save.object(long mode) {
    message("popup")
    return(0)
}
"#,
            ".dal",
            Some("dal2"),
            false,
            false,
            None,
            "DAL001",
            Severity::Error,
            3,
        ),
        // 12. DAL002
        (
            r#"
function extern void item.update() {
}
"#,
            ".dal",
            Some("dal2"),
            false,
            false,
            None,
            "DAL002",
            Severity::Error,
            2,
        ),
        // 13. DAL003
        (
            r#"
function extern void function.approve.before.command() {
    return(true)
}
"#,
            ".cln",
            Some("general"),
            false,
            false,
            None,
            "DAL003",
            Severity::Error,
            3,
        ),
        // 14. DAL004
        (
            r#"
table ttccom001
function void do_mut() {
    db.update(ttccom001, db.retry)
}
"#,
            ".cln",
            Some("general"),
            false,
            false,
            None,
            "DAL004",
            Severity::Error,
            4,
        ),
        // 15. DAL005
        (
            r#"
function extern long before.save.object(long mode) {
    commit.transaction()
    return(0)
}
"#,
            ".dal",
            Some("dal2"),
            false,
            false,
            None,
            "DAL005",
            Severity::Error,
            3,
        ),
        // 16. CAV003
        (
            r#"
declaration:
    table ttdsls400
function void deep_commit() {
    commit.transaction()
}
function void middle() {
    deep_commit()
}
function void outer() {
    db.retry.point()
    middle()
    commit.transaction()
}
"#,
            ".cln",
            Some("general"),
            false,
            false,
            None,
            "CAV003",
            Severity::Error,
            12,
        ),
        // 17. TBL001
        (
            r#"
declaration:
    table ttcibd001
function void do_query() {
    select tcibd001.item
    from tcibd001
    where tcibd001.item = :tdsls401.item
    selectdo
    endselect
}
"#,
            ".cln",
            Some("general"),
            false,
            false,
            None,
            "TBL001",
            Severity::Error,
            7,
        ),
        // 18. TBL002
        (
            r#"
declaration:
    table ttdsls400
function void check_order() {
    if isspace(tdsls400.hallucinated_field) then
    endif
}
"#,
            ".cln",
            Some("general"),
            false,
            true,
            None,
            "TBL002",
            Severity::Error,
            5,
        ),
        // 19. TBL003
        (
            r#"
table ttxcmg010
function void process_records() {
    txcmg010.line = 0
    db.insert(ttxcmg010, db.retry)
}
"#,
            ".cln",
            Some("general"),
            false,
            true,
            None,
            "TBL003",
            Severity::Error,
            4,
        ),
        // 20. DMN001
        (
            r#"
declaration:
    domain tcfake.dmn bad.var
"#,
            ".cln",
            Some("general"),
            false,
            true,
            None,
            "DMN001",
            Severity::Error,
            3,
        ),
        // 21. DMN002
        (
            r#"
table ttxcmg010
function void set_dates() {
    txcmg010.docd = date.to.utc(2026, 11, 6, 0, 0, 0)
}
"#,
            ".cln",
            Some("general"),
            false,
            false,
            None,
            "DMN002",
            Severity::Error,
            4,
        ),
        // 22. DMN003
        (
            r#"
table ttfacr500
function void check_status() {
    if tfacr500.cdf_stdd <> tfcmg.stdd.selected then
    endif
}
"#,
            ".cln",
            Some("general"),
            false,
            true,
            None,
            "DMN003",
            Severity::Error,
            4,
        ),
        // 23. EXT001
        (
            r#"
#include <bic_dam>
#context_on "declarations"
#include <bic_sessionext>
#context_off
"#,
            "whinh4131m000.cln",
            None,
            false,
            false,
            None,
            "EXT001",
            Severity::Error,
            2,
        ),
        // 24. EXT002
        (
            r#"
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
"#,
            "whinh431.cln",
            None,
            false,
            false,
            None,
            "EXT002",
            Severity::Error,
            7,
        ),
        // 25. EXT003
        (
            r#"
#context_on "declarations"
#include <bic_sessionext>
#context_off
function extern void my_unwrapped_helper()
{
}
"#,
            "whinh4131m000.cln",
            None,
            false,
            false,
            None,
            "EXT003",
            Severity::Error,
            5,
        ),
        // 26. DAL006
        (
            r#"
#context_on "declarations"
#include <bic_dal2>
#include <bic_tableext>
#context_off
#context_on "functions"
function void get.old() {
}
#context_off
#context_on "after.save"
function extern long after.save.object(...) {
    with.old.object.values.do(get.old)
    return(0)
}
#context_off
"#,
            "whinh200.cln",
            None,
            false,
            false,
            None,
            "DAL006",
            Severity::Error,
            12,
        ),
        // 27. EXT004 (table.super before get.long.arg)
        (
            r#"
#context_on "declarations"
#include <bic_dal2>
#include <bic_tableext>
#context_off
#context_on "after.save"
function extern long after.save.object(...) {
    static long mode
    table.super()
    mode = get.long.arg(1)
    return(0)
}
#context_off
"#,
            "whinh200.cln",
            None,
            false,
            false,
            None,
            "EXT004",
            Severity::Error,
            9,
        ),
        // 28. EXT004 (missing -DAL_UPDATE in Table Extension save hook)
        (
            r#"
#context_on "declarations"
#include <bic_dal2>
#include <bic_tableext>
#context_off
#context_on "after.save"
function extern long after.save.object(long mode) {
    if mode = DAL_UPDATE then
    endif
    return(0)
}
#context_off
"#,
            "whinh431.cln",
            None,
            false,
            false,
            None,
            "EXT004",
            Severity::Error,
            8,
        ),
        // 29. CAV005 (extern variable passed by reference)
        (
            r#"
declaration:
    extern domain tctran dlg.ttyp
functions:
function void helper(ref domain tctran o.val) {
}
function extern void run.me() {
    helper(dlg.ttyp)
}
"#,
            ".cln",
            Some("general"),
            false,
            false,
            None,
            "CAV005",
            Severity::Warning,
            8,
        ),
        // 30. HDR001 (custom tx* script missing revision history / Skill_LN credit)
        (
            r#"|* txslidll0001
|* Custom library
declaration:
"#,
            "txslidll0001.cln",
            Some("general"),
            false,
            false,
            None,
            "HDR001",
            Severity::Warning,
            1,
        ),
    ];

    for (script, file_ext, mode, cloud, use_dd, main_table, expected_code, expected_sev, expected_line) in test_cases {
        let mut auditor = Auditor4GL::new().with_cloud_mode(cloud);
        if use_dd {
            auditor = auditor.with_dd_cache(dd_cache.clone());
        }
        if let Some(mt) = main_table {
            auditor = auditor.with_main_table(mt);
        }
        let dummy_path = if file_ext.starts_with('.') {
            format!("test_file{file_ext}")
        } else {
            file_ext.to_string()
        };
        let rust_diags = auditor.audit_content(script, &dummy_path, mode, None);
        let rust_matches: Vec<_> = rust_diags.iter().filter(|d| d.code == expected_code).collect();
        assert!(
            !rust_matches.is_empty(),
            "Rust failed to detect rule {expected_code} on script:\n{script}\nGot diags: {:?}",
            rust_diags
        );
        let rust_rule = &rust_matches[0];
        assert_eq!(
            rust_rule.severity,
            expected_sev,
            "Rust severity mismatch for {expected_code}"
        );
        assert_eq!(
            rust_rule.line, expected_line,
            "Golden line mismatch for rule {expected_code}: expected {}, got {}",
            expected_line, rust_rule.line
        );
    }
}
