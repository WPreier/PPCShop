// Co-author: OpenAI Codex
//! Small XML writer for the e-invoices: indented, UTF-8, securely masked. Conscious of the library:
//! the three formats only need elements, attributes and text.

/// Mask text and attribute values. Control characters except tab, LF and CR are forbidden in XML
/// 1.0 and are removed.
pub fn maskieren(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            '\t' | '\n' | '\r' => o.push(c),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => o.push(c),
        }
    }
    o
}

#[derive(Debug, Default)]
pub struct Xml {
    s: String,
    offen: Vec<String>,
}

impl Xml {
    pub fn neu() -> Self {
        Xml {
            s: "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n".into(),
            offen: Vec::new(),
        }
    }

    fn einruecken(&mut self) {
        for _ in 0..self.offen.len() {
            self.s.push_str("  ");
        }
    }

    fn kopf(&mut self, tag: &str, attr: &[(&str, &str)]) {
        self.einruecken();
        self.s.push('<');
        self.s.push_str(tag);
        for (k, v) in attr {
            self.s.push(' ');
            self.s.push_str(k);
            self.s.push_str("=\"");
            self.s.push_str(&maskieren(v));
            self.s.push('"');
        }
    }

    /// Opens an element with children.
    pub fn auf(&mut self, tag: &str, attr: &[(&str, &str)]) -> &mut Self {
        self.kopf(tag, attr);
        self.s.push_str(">\n");
        self.offen.push(tag.to_string());
        self
    }

    /// Closes the last element opened.
    pub fn zu(&mut self) -> &mut Self {
        if let Some(tag) = self.offen.pop() {
            self.einruecken();
            self.s.push_str("</");
            self.s.push_str(&tag);
            self.s.push_str(">\n");
        }
        self
    }

    /// Element with text.
    pub fn text(&mut self, tag: &str, attr: &[(&str, &str)], text: &str) -> &mut Self {
        self.kopf(tag, attr);
        self.s.push('>');
        self.s.push_str(&maskieren(text));
        self.s.push_str("</");
        self.s.push_str(tag);
        self.s.push_str(">\n");
        self
    }

    /// Element with text, only if the text is not empty.
    pub fn text_wenn(&mut self, tag: &str, text: Option<&str>) -> &mut Self {
        if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
            self.text(tag, &[], t);
        }
        self
    }

    /// Empty element.
    pub fn leer(&mut self, tag: &str) -> &mut Self {
        self.kopf(tag, &[]);
        self.s.push_str("/>\n");
        self
    }

    pub fn fertig(mut self) -> String {
        while !self.offen.is_empty() {
            self.zu();
        }
        self.s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maskiert_und_schachtelt() {
        let mut x = Xml::neu();
        x.auf("a", &[("b", "1 < 2 & \"3\"")]);
        x.text("c", &[], "Müller & Söhne <GmbH>\u{1}");
        x.leer("d");
        let s = x.fertig();
        assert!(s.contains("<a b=\"1 &lt; 2 &amp; &quot;3&quot;\">"));
        assert!(s.contains("<c>Müller &amp; Söhne &lt;GmbH&gt;</c>"));
        assert!(s.contains("  <d/>"));
        assert!(s.ends_with("</a>\n"));
    }
}
