use std::collections::HashMap;
use quick_xml::events::Event;
use quick_xml::Reader;

/// A lightweight in-memory XML node for parsing BDE and metadata payloads.
#[derive(Debug, Clone, Default)]
pub struct SimpleXmlNode {
    pub tag: String,
    pub attributes: HashMap<String, String>,
    pub text: String,
    pub children: Vec<SimpleXmlNode>,
}

impl SimpleXmlNode {
    /// Recursively finds the first node with the specified tag name (case-insensitive).
    pub fn find_first(&self, tag: &str) -> Option<&SimpleXmlNode> {
        if self.tag.eq_ignore_ascii_case(tag) {
            return Some(self);
        }
        for child in &self.children {
            if let Some(found) = child.find_first(tag) {
                return Some(found);
            }
        }
        None
    }

    /// Recursively finds all nodes with the specified tag name (case-insensitive).
    pub fn find_all(&self, tag: &str) -> Vec<&SimpleXmlNode> {
        let mut results = Vec::new();
        self.collect_all(tag, &mut results);
        results
    }

    fn collect_all<'a>(&'a self, tag: &str, results: &mut Vec<&'a SimpleXmlNode>) {
        if self.tag.eq_ignore_ascii_case(tag) {
            results.push(self);
        }
        for child in &self.children {
            child.collect_all(tag, results);
        }
    }

    /// Direct child node by tag name (case-insensitive).
    pub fn child(&self, tag: &str) -> Option<&SimpleXmlNode> {
        self.children.iter().find(|c| c.tag.eq_ignore_ascii_case(tag))
    }

    /// Direct child text by tag name (case-insensitive).
    pub fn child_text(&self, tag: &str) -> Option<&str> {
        self.child(tag).map(|c| c.text.trim())
    }

    /// Recursively finds the first occurrence of a tag and returns its text.
    pub fn find_text(&self, tag: &str) -> Option<&str> {
        self.find_first(tag).map(|c| c.text.trim())
    }

    /// Looks up an attribute value by name (case-insensitive).
    pub fn attr(&self, key: &str) -> Option<&str> {
        for (k, v) in &self.attributes {
            if k.eq_ignore_ascii_case(key) {
                return Some(v.as_str());
            }
        }
        None
    }
}

/// Parses raw XML text into a `SimpleXmlNode` tree.
/// Automatically handles both single-root documents and multi-element fragments.
pub fn parse_xml_to_tree(xml: &str) -> Result<SimpleXmlNode, String> {
    let trimmed = xml.trim();
    if trimmed.is_empty() {
        return Ok(SimpleXmlNode::default());
    }

    let xml_body = if trimmed.starts_with("<?xml") {
        if let Some(idx) = trimmed.find("?>") {
            trimmed[idx + 2..].trim()
        } else {
            trimmed
        }
    } else {
        trimmed
    };

    let wrapped = format!("<synthetic_root>{xml_body}</synthetic_root>");
    let mut reader = Reader::from_str(&wrapped);
    reader.config_mut().trim_text(true);
    let mut stack: Vec<SimpleXmlNode> = Vec::new();
    let mut root = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                let mut attrs = HashMap::new();
                for a in e.attributes().flatten() {
                    let key = String::from_utf8_lossy(a.key.local_name().as_ref()).to_string();
                    let val = String::from_utf8_lossy(&a.value).to_string();
                    attrs.insert(key, val);
                }
                stack.push(SimpleXmlNode {
                    tag,
                    attributes: attrs,
                    text: String::new(),
                    children: Vec::new(),
                });
            }
            Ok(Event::End(_)) => {
                if let Some(node) = stack.pop() {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(node);
                    } else {
                        root = Some(node);
                    }
                }
            }
            Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                let mut attrs = HashMap::new();
                for a in e.attributes().flatten() {
                    let key = String::from_utf8_lossy(a.key.local_name().as_ref()).to_string();
                    let val = String::from_utf8_lossy(&a.value).to_string();
                    attrs.insert(key, val);
                }
                let node = SimpleXmlNode {
                    tag,
                    attributes: attrs,
                    text: String::new(),
                    children: Vec::new(),
                };
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    root = Some(node);
                }
            }
            Ok(Event::Text(t)) => {
                if let Some(current) = stack.last_mut() {
                    let text = t.unescape().unwrap_or_default().to_string();
                    current.text.push_str(&text);
                }
            }
            Ok(Event::CData(c)) => {
                if let Some(current) = stack.last_mut() {
                    let text = String::from_utf8_lossy(&c).to_string();
                    current.text.push_str(&text);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML parse error: {e}")),
            _ => {}
        }
    }

    if let Some(mut synthetic) = root {
        if synthetic.children.len() == 1 {
            return Ok(synthetic.children.remove(0));
        }
        return Ok(synthetic);
    }

    Err("Empty XML document".to_string())
}

/// Inspects a BDE response payload via structured XML parsing and returns `Some(fault_message)`
/// when a server fault, error, exception, or rejection status is detected.
pub fn extract_xml_fault(resp_xml: &str) -> Option<String> {
    let trimmed = resp_xml.trim();
    if trimmed.is_empty() {
        return Some("Empty XML response from server".to_string());
    }
    if !trimmed.starts_with('<') {
        if trimmed.eq_ignore_ascii_case("ok") || trimmed.eq_ignore_ascii_case("success") {
            return None;
        }
        return Some(trimmed.to_string());
    }

    let tree = match parse_xml_to_tree(trimmed) {
        Ok(t) => t,
        Err(e) => return Some(format!("Invalid XML response from server: {e}")),
    };

    find_node_fault(&tree)
}

fn find_node_fault(node: &SimpleXmlNode) -> Option<String> {
    let tag_lower = node.tag.to_ascii_lowercase();
    let count_zero = node
        .attr("count")
        .is_some_and(|v| v.trim() == "0");

    if !count_zero
        && matches!(
            tag_lower.as_str(),
            "error"
                | "fault"
                | "exception"
                | "bdeexecutionerror"
                | "jcabderesultexception"
                | "faultstring"
                | "faultcode"
        )
    {
        return Some(extract_fault_text(node));
    }

    if tag_lower == "message" {
        let is_err_attr = ["type", "severity", "level"].iter().any(|k| {
            node.attr(k).is_some_and(|v| {
                matches!(
                    v.trim().to_ascii_lowercase().as_str(),
                    "error" | "fatal" | "fail" | "exception"
                )
            })
        });
        let is_err_child = node.children.iter().any(|c| {
            matches!(
                c.tag.to_ascii_lowercase().as_str(),
                "messagetype" | "type" | "severity" | "level"
            ) && matches!(
                c.text.trim().to_ascii_lowercase().as_str(),
                "error" | "fatal" | "fail" | "exception"
            )
        });
        if is_err_attr || is_err_child {
            return Some(extract_fault_text(node));
        }
    }

    if matches!(tag_lower.as_str(), "result" | "status") {
        let val = node.text.trim().to_ascii_lowercase();
        if matches!(
            val.as_str(),
            "error" | "failed" | "fail" | "fault" | "false" | "nok" | "rejected" | "0"
        ) || val.starts_with("error:")
            || val.starts_with("fail:")
        {
            return Some(extract_fault_text(node));
        }
    }

    if tag_lower == "success" {
        let val = node.text.trim().to_ascii_lowercase();
        if matches!(val.as_str(), "false" | "no" | "0" | "error" | "failed") {
            return Some(extract_fault_text(node));
        }
    }

    if node
        .attr("isError")
        .or_else(|| node.attr("error"))
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("true") || v.trim() == "1")
    {
        return Some(extract_fault_text(node));
    }

    for child in &node.children {
        if let Some(msg) = find_node_fault(child) {
            return Some(msg);
        }
    }

    None
}

fn find_non_empty_text<'a>(node: &'a SimpleXmlNode, tag: &str) -> Option<&'a str> {
    node.find_all(tag)
        .into_iter()
        .map(|n| n.text.trim())
        .find(|t| !t.is_empty())
}

fn extract_fault_text(node: &SimpleXmlNode) -> String {
    find_non_empty_text(node, "messageText")
        .or_else(|| find_non_empty_text(node, "message"))
        .or_else(|| find_non_empty_text(node, "description"))
        .or_else(|| find_non_empty_text(node, "faultstring"))
        .or_else(|| {
            let t = node.text.trim();
            (!t.is_empty()).then_some(t)
        })
        .unwrap_or(node.tag.as_str())
        .to_string()
}
