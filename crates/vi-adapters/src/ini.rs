use anyhow::{Context, Result};
use std::path::Path;

/// Comment-preserving INI & key-value editor supporting `;` and `#` comments,
/// optional `[section]` headers, and `key = value` or `KEY=VALUE` formatting.
#[derive(Debug, Clone)]
pub struct SectionedIni {
    lines: Vec<String>,
    equals_spaced: bool,
}

impl SectionedIni {
    pub fn parse(raw: &str, equals_spaced: bool) -> Self {
        let lines = raw.lines().map(|l| l.to_string()).collect();
        Self {
            lines,
            equals_spaced,
        }
    }

    pub fn load(path: &Path, equals_spaced: bool) -> Result<Self> {
        if !path.exists() {
            return Ok(Self {
                lines: Vec::new(),
                equals_spaced,
            });
        }
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("failed reading INI {}", path.display()))?;
        Ok(Self::parse(&raw, equals_spaced))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = self.lines.join("\r\n");
        if !out.is_empty() {
            out.push_str("\r\n");
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, out)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    fn parse_section_header(trimmed: &str) -> Option<&str> {
        if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 2 {
            Some(trimmed[1..trimmed.len() - 1].trim())
        } else {
            None
        }
    }

    fn split_kv(line: &str) -> Option<(&str, &str)> {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with(';')
            || trimmed.starts_with('#')
            || trimmed.starts_with('[')
        {
            return None;
        }
        let eq = line.find('=')?;
        let key = line[..eq].trim();
        let val_part = &line[eq + 1..];
        let val = val_part
            .split([';', '#'])
            .next()
            .unwrap_or("")
            .trim();
        Some((key, val))
    }

    pub fn get(&self, section: Option<&str>, key: &str) -> Option<String> {
        let mut current_sec: Option<String> = None;
        for line in &self.lines {
            let trimmed = line.trim();
            if let Some(sec) = Self::parse_section_header(trimmed) {
                current_sec = Some(sec.to_ascii_lowercase());
                continue;
            }
            if let Some(target_sec) = section {
                if current_sec.as_deref() != Some(&target_sec.to_ascii_lowercase()) {
                    continue;
                }
            }
            if let Some((k, v)) = Self::split_kv(line) {
                if k.eq_ignore_ascii_case(key) {
                    return Some(v.to_string());
                }
            }
        }
        None
    }

    pub fn set(&mut self, section: Option<&str>, key: &str, value: &str) {
        let formatted = if self.equals_spaced {
            format!("{key} = {value}")
        } else {
            format!("{key}={value}")
        };

        let mut current_sec: Option<String> = None;
        let mut section_end_idx: Option<usize> = None;
        let mut found_section = section.is_none();

        for (idx, line) in self.lines.iter_mut().enumerate() {
            let trimmed = line.trim();
            if let Some(sec) = Self::parse_section_header(trimmed) {
                if let Some(target) = section {
                    if current_sec.as_deref() == Some(&target.to_ascii_lowercase()) {
                        section_end_idx = Some(idx);
                    }
                    if sec.eq_ignore_ascii_case(target) {
                        found_section = true;
                    }
                }
                current_sec = Some(sec.to_ascii_lowercase());
                continue;
            }

            let in_target = match section {
                Some(target) => current_sec.as_deref() == Some(&target.to_ascii_lowercase()),
                None => true,
            };
            if in_target {
                if let Some((k, _)) = Self::split_kv(line) {
                    if k.eq_ignore_ascii_case(key) {
                        *line = formatted;
                        return;
                    }
                }
            }
        }

        if let Some(insert_at) = section_end_idx {
            self.lines.insert(insert_at, formatted);
        } else if found_section {
            self.lines.push(formatted);
        } else if let Some(sec) = section {
            if !self.lines.is_empty() && !self.lines.last().unwrap().is_empty() {
                self.lines.push(String::new());
            }
            self.lines.push(format!("[{sec}]"));
            self.lines.push(formatted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_comments_and_updates_keys() {
        let sample = "; header comment\n[picture]\n; fps comment\nframe_rate = 30\nupscaler = off\n\n[layer]\nkeep_graphics_pipelines = default\n";
        let mut ini = SectionedIni::parse(sample, true);
        ini.set(Some("picture"), "frame_rate", "60");
        ini.set(Some("picture"), "hdr", "1");
        ini.set(Some("layer"), "keep_graphics_pipelines", "off");

        assert_eq!(ini.get(Some("picture"), "frame_rate").as_deref(), Some("60"));
        assert_eq!(ini.get(Some("picture"), "hdr").as_deref(), Some("1"));
        assert_eq!(ini.get(Some("layer"), "keep_graphics_pipelines").as_deref(), Some("off"));
        assert!(ini.lines.iter().any(|l| l == "; header comment"));
        assert!(ini.lines.iter().any(|l| l == "; fps comment"));
    }

    #[test]
    fn handles_darner_unsectioned_settings() {
        let sample = "# Darner F1\nDARNER_MENU_CONSOLE=series-s\nDARNER_MENU_FPS=60\n";
        let mut ini = SectionedIni::parse(sample, false);
        ini.set(None, "DARNER_MENU_FPS", "120");
        ini.set(None, "DARNER_HDR", "1");
        assert_eq!(ini.get(None, "DARNER_MENU_FPS").as_deref(), Some("120"));
        assert_eq!(ini.get(None, "DARNER_HDR").as_deref(), Some("1"));
        assert!(ini.lines[0].starts_with("# Darner"));
    }
}
