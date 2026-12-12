//! Edits `key = value` files in place. Comments, order, line endings and the byte-order mark all survive.

#[derive(Debug, Clone)]
pub struct SectionedIni {
    lines: Vec<String>,
    newline: &'static str,
    bom: bool,
    ends_with_newline: bool,
    spaced: bool,
}

fn header(line: &str) -> Option<&str> {
    line.trim().strip_prefix('[')?.strip_suffix(']').map(str::trim)
}

fn key_value(line: &str) -> Option<(&str, &str)> {
    let t = line.trim();
    if t.is_empty() || t.starts_with([';', '#', '[']) {
        return None;
    }
    let (key, value) = t.split_once('=')?;
    Some((key.trim(), value.split([';', '#']).next().unwrap_or_default().trim()))
}

impl SectionedIni {
    pub fn parse(raw: &str) -> Self {
        let bom = raw.starts_with('\u{feff}');
        let raw = raw.trim_start_matches('\u{feff}');
        let lines: Vec<String> = raw.lines().map(str::to_string).collect();
        // Follow whichever style the file already uses for `key = value`.
        let sample = lines.iter().find(|l| key_value(l).is_some());
        Self {
            newline: if raw.contains("\r\n") { "\r\n" } else { "\n" },
            bom,
            ends_with_newline: raw.is_empty() || raw.ends_with('\n'),
            spaced: sample.is_none_or(|l| l.contains(" =")),
            lines,
        }
    }

    pub fn to_text(&self) -> String {
        let mut out = String::new();
        if self.bom {
            out.push('\u{feff}');
        }
        out.push_str(&self.lines.join(self.newline));
        if self.ends_with_newline && !self.lines.is_empty() {
            out.push_str(self.newline);
        }
        out
    }

    /// Every entry as (section, key, value).
    pub fn entries(&self) -> Vec<(Option<String>, String, String)> {
        let mut section = None;
        let mut out = Vec::new();
        for line in &self.lines {
            if let Some(h) = header(line) {
                section = Some(h.to_string());
            } else if let Some((k, v)) = key_value(line) {
                out.push((section.clone(), k.to_string(), v.to_string()));
            }
        }
        out
    }

    /// `section: None` means the part before any header.
    fn find(&self, section: Option<&str>, key: &str) -> Option<usize> {
        let mut current: Option<&str> = None;
        for (i, line) in self.lines.iter().enumerate() {
            if let Some(h) = header(line) {
                current = Some(h);
                continue;
            }
            let here = match (section, current) {
                (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
                (None, None) => true,
                _ => false,
            };
            if here && key_value(line).is_some_and(|(k, _)| k.eq_ignore_ascii_case(key)) {
                return Some(i);
            }
        }
        None
    }

    pub fn get(&self, section: Option<&str>, key: &str) -> Option<String> {
        self.find(section, key).and_then(|i| key_value(&self.lines[i])).map(|(_, v)| v.to_string())
    }

    pub fn set(&mut self, section: Option<&str>, key: &str, value: &str) {
        let line = if self.spaced { format!("{key} = {value}") } else { format!("{key}={value}") };
        if let Some(i) = self.find(section, key) {
            self.lines[i] = line;
            return;
        }
        let end_of = |from: usize, lines: &[String]| {
            let stop = lines[from..].iter().position(|l| header(l).is_some()).map_or(lines.len(), |p| from + p);
            // Stay above the blank lines that separate sections.
            (from..stop).rev().find(|&i| !lines[i].trim().is_empty()).map_or(from, |i| i + 1)
        };
        match section {
            None => {
                let at = end_of(0, &self.lines);
                self.lines.insert(at, line);
            }
            Some(s) => {
                if let Some(h) = self.lines.iter().position(|l| header(l).is_some_and(|x| x.eq_ignore_ascii_case(s))) {
                    let at = end_of(h + 1, &self.lines);
                    self.lines.insert(at, line);
                } else {
                    if self.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                        self.lines.push(String::new());
                    }
                    self.lines.push(format!("[{s}]"));
                    self.lines.push(line);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_one_value_leaves_every_other_byte_alone() {
        let raw = "\u{feff}; head\r\n[picture]\r\n; fps\r\nframe_rate = 30\r\nupscaler = off\r\n\r\n[layer]\r\nkeep = default\r\n";
        let mut ini = SectionedIni::parse(raw);
        assert_eq!(ini.to_text(), raw);
        ini.set(Some("picture"), "frame_rate", "60");
        assert_eq!(ini.to_text(), raw.replace("frame_rate = 30", "frame_rate = 60"));
        ini.set(Some("picture"), "hdr", "on");
        assert!(ini.to_text().contains("upscaler = off\r\nhdr = on\r\n\r\n[layer]"));
        ini.set(Some("new"), "a", "b");
        assert!(ini.to_text().ends_with("keep = default\r\n\r\n[new]\r\na = b\r\n"));
    }

    #[test]
    fn plain_files_keep_their_style() {
        let mut ini = SectionedIni::parse("# Darner F1\nDARNER_MENU_FPS=60\n");
        ini.set(None, "DARNER_MENU_FPS", "120");
        ini.set(None, "DARNER_HDR", "1");
        assert_eq!(ini.to_text(), "# Darner F1\nDARNER_MENU_FPS=120\nDARNER_HDR=1\n");
        assert_eq!(SectionedIni::parse("").to_text(), "");
    }

    #[test]
    fn same_key_in_two_sections_stays_apart() {
        let ini = SectionedIni::parse("[a]\nx = 1\n[b]\nx = 2\n");
        assert_eq!(ini.get(Some("b"), "x").as_deref(), Some("2"));
        assert_eq!(ini.get(None, "x"), None);
    }
}
