mod patterns;
mod classifier;

use std::path::{Path, PathBuf};
use crate::error::Result;
use std::fs;

pub use patterns::LanguagePatterns;
pub use classifier::{Classifier, Classification};

/// Represents a detected environment variable in source code
#[derive(Debug, Clone)]
pub struct Detection {
    /// The variable name (e.g., "API_KEY")
    pub key: String,
    /// File where it was found
    pub file_path: PathBuf,
    /// Line number (1-indexed)
    pub line_number: usize,
    /// The source of detection
    pub source: DetectionSource,
    /// Confidence score (0.0 to 1.0)
    pub confidence: f32,
}

/// How the variable was detected
#[derive(Debug, Clone, PartialEq)]
pub enum DetectionSource {
    /// Found in source code (language-specific pattern)
    SourceCode { language: String },
    /// Found in .env file
    EnvFile,
    /// Found in docker-compose.yml
    DockerCompose,
    /// Found in CI config
    CiConfig,
}

/// Scanner configuration
#[derive(Debug, Clone)]
pub struct ScanConfig {
    /// File extensions to scan
    pub extensions: Vec<String>,
    /// Directories to skip
    pub ignore_dirs: Vec<String>,
    /// Maximum file size to scan (bytes)
    pub max_file_size: u64,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            extensions: vec![
                "js", "ts", "jsx", "tsx",
                "py",
                "rs",
                "go",
                "rb",
                "env", "yaml", "yml",
            ].into_iter().map(String::from).collect(),
            ignore_dirs: vec![
                // JavaScript/Node
                "node_modules",
                // Rust
                "target",
                // Python virtual environments
                "venv", ".venv", "env", ".env",
                "__pycache__", ".pytest_cache",
                "site-packages", ".tox", ".nox",
                // General
                ".git", "dist", "build", "vendor",
                // IDE
                ".idea", ".vscode",
            ].into_iter().map(String::from).collect(),
            max_file_size: 1024 * 1024,
        }
    }
}

/// Main scanner that orchestrates detection
pub struct Scanner {
    config: ScanConfig,
    patterns: LanguagePatterns,
}

impl Scanner {
    pub fn new() -> Self {
        Self {
            config: ScanConfig::default(),
            patterns: LanguagePatterns::new(),
        }
    }

    pub fn with_config(config: ScanConfig) -> Self {
        Self {
            config,
            patterns: LanguagePatterns::new(),
        }
    }

    /// Scan a single file for environment variables
    pub fn scan_file(&self, path: &Path) -> Result<Vec<Detection>> {
        let content = std::fs::read_to_string(path)?;
        let extension = path.extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");

        let detections = self.patterns.detect(&content, extension, path);
        Ok(detections)
    }
    /// Scan a directory recursively for environment variables
    pub fn scan_directory(&self, dir: &Path) -> Result<Vec<Detection>> {
        let mut all_detections = Vec::new();
        self.walk_directory(dir, &mut all_detections)?;
        Ok(all_detections)
    }

fn walk_directory(&self, dir: &Path, detections: &mut Vec<Detection>) -> Result<()> {
        let entries = fs::read_dir(dir)?;

        for entry in entries.flatten() {
            let path = entry.path();
            let file_name = path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");

            // Skip hidden files/dirs (except .env files)
            if file_name.starts_with('.') && !file_name.starts_with(".env") {
                continue;
            }

            if path.is_dir() {
                // Skip ignored directories
                if self.config.ignore_dirs.contains(&file_name.to_string()) {
                    continue;
                }
                
                // Skip any path containing site-packages (catches venvs)
                if path.to_string_lossy().contains("site-packages") {
                    continue;
                }

                // Skip directories that look like Python venvs
                if self.looks_like_venv(&path) {
                    continue;
                }

                self.walk_directory(&path, detections)?;
            } else if path.is_file() {
                if let Ok(metadata) = path.metadata() {
                    if metadata.len() > self.config.max_file_size {
                        continue;
                    }
                }

                let extension = path.extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("");

                let should_scan = if file_name.starts_with(".env") {
                    true
                } else {
                    self.config.extensions.contains(&extension.to_string())
                };

                if should_scan {
                    if let Ok(file_detections) = self.scan_file(&path) {
                        detections.extend(file_detections);
                    }
                }
            }
        }

        Ok(())
    }

    /// Check if a directory looks like a Python virtual environment
    fn looks_like_venv(&self, path: &Path) -> bool {
        // Virtual envs typically have bin/activate or Scripts/activate.bat
        let has_bin_activate = path.join("bin").join("activate").exists();
        let has_scripts_activate = path.join("Scripts").join("activate.bat").exists();
        let has_pyvenv_cfg = path.join("pyvenv.cfg").exists();
        
        has_bin_activate || has_scripts_activate || has_pyvenv_cfg
    }
}