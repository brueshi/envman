use regex::Regex;
use std::path::Path;
use super::{Detection, DetectionSource};

/// Holds compiled regex patterns for each language
pub struct LanguagePatterns {
    javascript: Vec<Regex>,
    python: Vec<Regex>,
    rust: Vec<Regex>,
    go: Vec<Regex>,
    ruby: Vec<Regex>,
    env_file: Regex,
}

impl LanguagePatterns {
    pub fn new() -> Self {
        Self {
            javascript: vec![
                Regex::new(r#"process\.env\.([A-Z][A-Z0-9_]{3,})"#).unwrap(),
                Regex::new(r#"process\.env\[['"]([A-Z][A-Z0-9_]{3,})['"]\]"#).unwrap(),
                Regex::new(r#"import\.meta\.env\.([A-Z][A-Z0-9_]{3,})"#).unwrap(),
            ],
            python: vec![
                Regex::new(r#"os\.environ\.get\(['"]([A-Z][A-Z0-9_]{3,})['"]\)"#).unwrap(),
                Regex::new(r#"os\.environ\[['"]([A-Z][A-Z0-9_]{3,})['"]\]"#).unwrap(),
                Regex::new(r#"os\.getenv\(['"]([A-Z][A-Z0-9_]{3,})['"]\)"#).unwrap(),
            ],
            rust: vec![
                Regex::new(r#"(?:std::)?env::var\("([A-Z][A-Z0-9_]{3,})"\)"#).unwrap(),
                Regex::new(r#"(?:std::)?env::var_os\("([A-Z][A-Z0-9_]{3,})"\)"#).unwrap(),
            ],
            go: vec![
                Regex::new(r#"os\.Getenv\("([A-Z][A-Z0-9_]{3,})"\)"#).unwrap(),
                Regex::new(r#"os\.LookupEnv\("([A-Z][A-Z0-9_]{3,})"\)"#).unwrap(),
            ],
            ruby: vec![
                Regex::new(r#"ENV\[['"]([A-Z][A-Z0-9_]{3,})['"]\]"#).unwrap(),
                Regex::new(r#"ENV\.fetch\(['"]([A-Z][A-Z0-9_]{3,})['"]\)"#).unwrap(),
            ],
            env_file: Regex::new(r#"^([A-Z][A-Z0-9_]{3,})="#).unwrap(),
        }
    }

    /// Detect environment variables in content based on file extension
    pub fn detect(&self, content: &str, extension: &str, file_path: &Path) -> Vec<Detection> {
        match extension {
            "js" | "ts" | "jsx" | "tsx" | "mjs" | "cjs" => {
                self.detect_with_patterns(content, &self.javascript, "javascript", file_path)
            }
            "py" => {
                self.detect_with_patterns(content, &self.python, "python", file_path)
            }
            "rs" => {
                self.detect_with_patterns(content, &self.rust, "rust", file_path)
            }
            "go" => {
                self.detect_with_patterns(content, &self.go, "go", file_path)
            }
            "rb" => {
                self.detect_with_patterns(content, &self.ruby, "ruby", file_path)
            }
            "env" => {
                self.detect_env_file(content, file_path)
            }
            _ => Vec::new(),
        }
    }

    fn detect_with_patterns(
        &self,
        content: &str,
        patterns: &[Regex],
        language: &str,
        file_path: &Path,
    ) -> Vec<Detection> {
        let mut detections = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for (line_num, line) in content.lines().enumerate() {
            for pattern in patterns {
                for cap in pattern.captures_iter(line) {
                    if let Some(key) = cap.get(1) {
                        let key_str = key.as_str().to_string();
                        let unique_key = format!("{}:{}:{}", file_path.display(), line_num, key_str);
                        
                        if seen.insert(unique_key) {
                            detections.push(Detection {
                                key: key_str,
                                file_path: file_path.to_path_buf(),
                                line_number: line_num + 1,
                                source: DetectionSource::SourceCode {
                                    language: language.to_string(),
                                },
                                confidence: 1.0,
                            });
                        }
                    }
                }
            }
        }

        detections
    }

    fn detect_env_file(&self, content: &str, file_path: &Path) -> Vec<Detection> {
        let mut detections = Vec::new();

        for (line_num, line) in content.lines().enumerate() {
            let trimmed = line.trim();
            
            // Skip comments and empty lines
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }

            if let Some(cap) = self.env_file.captures(trimmed) {
                if let Some(key) = cap.get(1) {
                    detections.push(Detection {
                        key: key.as_str().to_string(),
                        file_path: file_path.to_path_buf(),
                        line_number: line_num + 1,
                        source: DetectionSource::EnvFile,
                        confidence: 1.0,
                    });
                }
            }
        }

        detections
    }
}