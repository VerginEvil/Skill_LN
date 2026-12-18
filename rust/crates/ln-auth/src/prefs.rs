use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use ln_eclipse_compat::{is_workspace_locked, try_acquire_workspace_lock, LockError};
use crate::ionapi::IonapiConfig;

fn split_unescaped_equals(line: &str) -> Option<(&str, &str)> {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut backslashes = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            backslashes += 1;
        } else if bytes[i] == b'=' && backslashes.is_multiple_of(2) {
            return Some((&line[..i], &line[i + 1..]));
        } else {
            backslashes = 0;
        }
        i += 1;
    }
    None
}

fn unescape_prefs_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some(':') => out.push(':'),
                Some('=') => out.push('='),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn escape_prefs_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str(r"\\"),
            ':' => out.push_str(r"\:"),
            '=' => out.push_str(r"\="),
            '\n' => out.push_str(r"\n"),
            '\r' => out.push_str(r"\r"),
            '\t' => out.push_str(r"\t"),
            other => out.push(other),
        }
    }
    out
}

/// Reads an Eclipse .prefs file into a key-value map, unescaping `\\`, `\:`, and `\=`.
pub fn read_prefs_file(path: &Path) -> io::Result<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    if !path.exists() {
        return Ok(map);
    }

    let mut file = File::open(path)?;
    let mut content = String::new();
    file.read_to_string(&mut content)?;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((raw_k, raw_v)) = split_unescaped_equals(trimmed) {
            let k = unescape_prefs_str(raw_k.trim());
            let v = unescape_prefs_str(raw_v.trim());
            map.insert(k, v);
        }
    }

    Ok(map)
}

/// Writes a key-value map to an Eclipse .prefs file with proper `\\`, `\:`, and `\=` escaping.
pub fn write_prefs_file(path: &Path, props: &BTreeMap<String, String>) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut lines = Vec::new();
    for (k, v) in props {
        let escaped_k = escape_prefs_str(k);
        let escaped_v = escape_prefs_str(v);
        lines.push(format!("{escaped_k}={escaped_v}\n"));
    }

    let mut file = File::create(path)?;
    for line in lines {
        file.write_all(line.as_bytes())?;
    }
    file.flush()?;

    Ok(())
}

/// Synchronizes an environment entry into global `com.infor.erpln.jca.connectivity.cloudenv.prefs`.
pub fn sync_cloudenv_prefs(prefs_path: &Path, env_name: &str, config: &IonapiConfig) -> io::Result<()> {
    let mut props = read_prefs_file(prefs_path)?;
    let count: usize = props.get("EnvironmentsCount").and_then(|s| s.parse().ok()).unwrap_or(0);

    let mut target_idx = None;
    for i in 0..count {
        if props
            .get(&format!("EnvironmentName{i}"))
            .is_some_and(|s| s.eq_ignore_ascii_case(env_name))
        {
            target_idx = Some(i);
            break;
        }
    }

    let idx = match target_idx {
        Some(i) => i,
        None => {
            props.insert("EnvironmentsCount".into(), (count + 1).to_string());
            count
        }
    };

    props.insert(format!("EnvironmentName{idx}"), env_name.to_string());
    props.insert(format!("TenantID{idx}"), config.tenant_id.clone());
    props.insert(format!("GatewayURL{idx}"), config.gateway_url.clone());
    props.insert(format!("AuthorizationCodeURL{idx}"), config.auth_url.clone());
    props.insert(format!("RequestTokenURL{idx}"), config.token_url.clone());
    props.insert(format!("RevokeTokenURL{idx}"), config.revoke_url.clone());
    props.insert(format!("ClientID{idx}"), config.client_id.clone());
    props.insert(format!("ClientSecret{idx}"), config.client_secret.clone());
    props.insert(format!("AppScope{idx}"), config.scope.clone());
    props.insert("eclipse.preferences.version".into(), "1".into());

    write_prefs_file(prefs_path, &props)
}

fn extract_attr_for_index<'a>(key: &'a str, suffix: &str) -> Option<&'a str> {
    if let Some(rest) = key.strip_prefix("http_oauth2") {
        return if rest == suffix { Some("http_oauth2") } else { None };
    }
    let prefix = key.strip_suffix(suffix)?;
    if prefix.is_empty() || prefix.ends_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    Some(prefix)
}

fn find_workspace_root_for_prefs(prefs_path: &Path) -> Option<PathBuf> {
    for anc in prefs_path.ancestors() {
        if anc.file_name().and_then(|s| s.to_str()) == Some(".metadata") {
            return anc.parent().map(Path::to_path_buf);
        }
    }
    None
}

fn find_or_allocate_slot(
    props: &BTreeMap<String, String>,
    count: &mut usize,
    conn_name: &str,
) -> usize {
    for i in 0..*count {
        if props.get(&format!("Name{i}")).is_some_and(|n| n == conn_name) {
            return i;
        }
    }
    let idx = *count;
    *count += 1;
    idx
}

/// Reads workspace `com.infor.erpln.jca.connectivity.prefs` and groups properties by connection name.
pub fn read_connectivity_prefs(prefs_path: &Path) -> io::Result<HashMap<String, HashMap<String, String>>> {
    let props = read_prefs_file(prefs_path)?;
    let count: usize = props.get("ConfigurationCount").and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut configs_by_name = HashMap::new();

    for i in 0..count {
        let name = match props.get(&format!("Name{i}")) {
            Some(n) if !n.is_empty() => n.clone(),
            _ => continue,
        };

        let mut cfg = HashMap::new();
        cfg.insert("_index".into(), i.to_string());

        let suffix = i.to_string();
        for (k, v) in &props {
            if let Some(attr_name) = extract_attr_for_index(k, &suffix) {
                cfg.insert(attr_name.to_string(), v.clone());
            }
        }

        configs_by_name.insert(name, cfg);
    }

    Ok(configs_by_name)
}

/// Synchronizes workspace `com.infor.erpln.jca.connectivity.prefs`, respecting `.metadata/.lock`
/// and dynamically allocating/updating connection slots without overwriting existing entries.
pub fn sync_connectivity_prefs(
    prefs_path: &Path,
    env_name: &str,
    config: &IonapiConfig,
    project_name: Option<&str>,
) -> io::Result<()> {
    let _ws_lock = if let Some(ws_dir) = find_workspace_root_for_prefs(prefs_path) {
        if is_workspace_locked(&ws_dir) {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                format!(
                    "Workspace '{}' is locked (.metadata/.lock held); refusing to write connectivity.prefs",
                    ws_dir.display()
                ),
            ));
        }
        match try_acquire_workspace_lock(&ws_dir) {
            Ok(guard) => Some(guard),
            Err(LockError::Locked) => {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    format!(
                        "Workspace '{}' is locked (.metadata/.lock held); refusing to write connectivity.prefs",
                        ws_dir.display()
                    ),
                ));
            }
            Err(LockError::Io(e)) => return Err(e),
        }
    } else {
        None
    };

    let mut props = read_prefs_file(prefs_path)?;
    let mut count: usize = props.get("ConfigurationCount").and_then(|s| s.parse().ok()).unwrap_or(0);
    for k in props.keys() {
        if let Some(num_str) = k.strip_prefix("Name") {
            if let Ok(idx) = num_str.parse::<usize>() {
                if idx + 1 > count {
                    count = idx + 1;
                }
            }
        }
    }
    props.insert("eclipse.preferences.version".into(), "1".into());

    let debug_idx = find_or_allocate_slot(&props, &mut count, "Debug");
    if !props.contains_key(&format!("Name{debug_idx}")) {
        props.insert(format!("Name{debug_idx}"), "Debug".into());
        props.insert(format!("Description{debug_idx}"), "Debug Server".into());
        props.insert(format!("State{debug_idx}"), "initial".into());
        props.insert(format!("Company{debug_idx}"), "0".into());
        props.insert(format!("Port{debug_idx}"), "0".into());
        props.insert(format!("MaxConnections{debug_idx}"), "1".into());
        props.insert(format!("MaxReferences{debug_idx}"), "-1".into());
        props.insert(format!("IsStatic{debug_idx}"), "true".into());
    }

    // ProjectServer
    let ps_idx = find_or_allocate_slot(&props, &mut count, "ProjectServer");
    props.insert(format!("Name{ps_idx}"), "ProjectServer".into());
    props.insert(format!("Description{ps_idx}"), "Project Server".into());
    props.insert(format!("ActivationType{ps_idx}"), "http_oauth2".into());
    props.insert(format!("CloudEnvironment{ps_idx}"), env_name.to_string());
    props.insert(format!("HostName{ps_idx}"), config.backend_webservice_url.clone());
    props.entry(format!("Company{ps_idx}")).or_insert_with(|| "0".into());
    props.entry(format!("Port{ps_idx}")).or_insert_with(|| "0".into());
    props.entry(format!("MaxConnections{ps_idx}")).or_insert_with(|| "1".into());
    props.entry(format!("MaxReferences{ps_idx}")).or_insert_with(|| "-1".into());
    props.insert(format!("IsStatic{ps_idx}"), "true".into());
    props.insert(format!("IsFixedCompany{ps_idx}"), "true".into());
    props.insert(format!("State{ps_idx}"), "valid".into());
    props.insert(format!("http_oauth2{ps_idx}"), "true".into());
    props.insert(format!("http_basic{ps_idx}"), "true".into());
    props.insert(format!("bw{ps_idx}"), "true".into());
    props.insert(format!("baanlogin{ps_idx}"), "true".into());

    let standard_conns = [
        ("RuntimeRepositoryConnection", "Runtime Repository"),
        ("TestServerConnection", "Test Server Connection"),
        ("TestBdeEventConnection", "Test BDE Event Connection"),
    ];

    for (name, desc) in standard_conns {
        let idx = find_or_allocate_slot(&props, &mut count, name);
        props.insert(format!("Name{idx}"), name.to_string());
        props.insert(format!("Description{idx}"), desc.to_string());
        props.entry(format!("Company{idx}")).or_insert_with(|| "0".into());
        props.entry(format!("Port{idx}")).or_insert_with(|| "0".into());
        props.entry(format!("MaxConnections{idx}")).or_insert_with(|| "1".into());
        props.entry(format!("MaxReferences{idx}")).or_insert_with(|| "-1".into());
        props.insert(format!("IsStatic{idx}"), "true".into());
        props.insert(format!("SharedWith{idx}"), "ProjectServer".into());
        props.insert(format!("State{idx}"), "valid".into());
        props.insert(format!("ActivationType{idx}"), "bw".into());
        props.insert(format!("http_oauth2{idx}"), "true".into());
        props.insert(format!("http_basic{idx}"), "true".into());
        props.insert(format!("bw{idx}"), "true".into());
        props.insert(format!("baanlogin{idx}"), "true".into());
    }

    if let Some(proj) = project_name {
        let dev_name = format!("{proj}_dev");
        let rt_name = format!("{proj}_rt");

        let dev_idx = find_or_allocate_slot(&props, &mut count, &dev_name);
        props.insert(format!("Name{dev_idx}"), dev_name.clone());
        props.insert(format!("Description{dev_idx}"), format!("Development Address {dev_name}"));
        props.insert(format!("ActivationType{dev_idx}"), "bw".into());
        props.insert(format!("SharedWith{dev_idx}"), "ProjectServer".into());
        props.entry(format!("Company{dev_idx}")).or_insert_with(|| "0".into());
        props.entry(format!("Port{dev_idx}")).or_insert_with(|| "0".into());
        props.entry(format!("MaxConnections{dev_idx}")).or_insert_with(|| "1".into());
        props.entry(format!("MaxReferences{dev_idx}")).or_insert_with(|| "-1".into());
        props.insert(format!("IsFixedCompany{dev_idx}"), "true".into());
        props.insert(format!("State{dev_idx}"), "valid".into());
        props.insert(format!("http_oauth2{dev_idx}"), "true".into());
        props.insert(format!("http_basic{dev_idx}"), "true".into());
        props.insert(format!("bw{dev_idx}"), "true".into());

        let rt_idx = find_or_allocate_slot(&props, &mut count, &rt_name);
        props.insert(format!("Name{rt_idx}"), rt_name.clone());
        props.insert(format!("Description{rt_idx}"), format!("Runtime Address {rt_name}"));
        props.insert(format!("ActivationType{rt_idx}"), "bw".into());
        props.insert(format!("SharedWith{rt_idx}"), "ProjectServer".into());
        props.entry(format!("Company{rt_idx}")).or_insert_with(|| "0".into());
        props.entry(format!("Port{rt_idx}")).or_insert_with(|| "0".into());
        props.entry(format!("MaxConnections{rt_idx}")).or_insert_with(|| "1".into());
        props.entry(format!("MaxReferences{rt_idx}")).or_insert_with(|| "-1".into());
        props.insert(format!("State{rt_idx}"), "valid".into());
        props.insert(format!("http_oauth2{rt_idx}"), "true".into());
        props.insert(format!("http_basic{rt_idx}"), "true".into());
        props.insert(format!("bw{rt_idx}"), "true".into());
    }

    props.insert("ConfigurationCount".into(), count.to_string());
    write_prefs_file(prefs_path, &props)
}
