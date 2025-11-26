use crate::config::Environment;

/// Classifies environment variables into environments based on patterns
pub struct Classifier;

#[derive(Debug, Clone)]
pub struct Classification {
    pub suggested_env: Environment,
    pub confidence: f32,
    pub reason: String,
}

impl Classifier {
    pub fn new() -> Self {
        Self
    }

    /// Classify a variable based on its name and optionally its value
    pub fn classify(&self, key: &str, value: Option<&str>) -> Classification {
        // Check name patterns first (highest confidence)
        if let Some(c) = self.classify_by_name(key) {
            return c;
        }

        // Check value patterns if available
        if let Some(val) = value {
            if let Some(c) = self.classify_by_value(val) {
                return c;
            }
        }

        // Default to dev with low confidence
        Classification {
            suggested_env: Environment::Dev,
            confidence: 0.3,
            reason: "default (no pattern matched)".to_string(),
        }
    }

    fn classify_by_name(&self, key: &str) -> Option<Classification> {
        let key_upper = key.to_uppercase();

        // Production patterns
        let prod_patterns = ["_PROD", "_PRODUCTION", "PROD_", "PRODUCTION_"];
        for pattern in prod_patterns {
            if key_upper.contains(pattern) {
                return Some(Classification {
                    suggested_env: Environment::Prod,
                    confidence: 0.95,
                    reason: format!("name contains '{}'", pattern),
                });
            }
        }

        // Staging patterns
        let staging_patterns = ["_STAGING", "_STAGE", "STAGING_", "STAGE_"];
        for pattern in staging_patterns {
            if key_upper.contains(pattern) {
                return Some(Classification {
                    suggested_env: Environment::Staging,
                    confidence: 0.95,
                    reason: format!("name contains '{}'", pattern),
                });
            }
        }

        // Dev patterns
        let dev_patterns = ["_DEV", "_DEVELOPMENT", "_LOCAL", "DEV_", "DEVELOPMENT_", "LOCAL_"];
        for pattern in dev_patterns {
            if key_upper.contains(pattern) {
                return Some(Classification {
                    suggested_env: Environment::Dev,
                    confidence: 0.95,
                    reason: format!("name contains '{}'", pattern),
                });
            }
        }

        None
    }

    fn classify_by_value(&self, value: &str) -> Option<Classification> {
        let value_lower = value.to_lowercase();

        // Dev indicators
        let dev_indicators = [
            "localhost",
            "127.0.0.1",
            "0.0.0.0",
            ":3000",
            ":5432",
            ":5000",
            ":8000",
            ":8080",
            "/dev/",
            "development",
            "test-",
            "fake-",
            "dummy",
        ];

        for indicator in dev_indicators {
            if value_lower.contains(indicator) {
                return Some(Classification {
                    suggested_env: Environment::Dev,
                    confidence: 0.8,
                    reason: format!("value contains '{}'", indicator),
                });
            }
        }

        // Production indicators
        let prod_indicators = [
            ".com",
            ".io",
            ".net",
            ".org",
            "https://",
            "production",
            ":443",
            ":80",
        ];

        // Only flag as prod if no dev indicators present
        for indicator in prod_indicators {
            if value_lower.contains(indicator) {
                // Additional check: skip if it looks like a local dev URL
                if !value_lower.contains("localhost") && !value_lower.contains("127.0.0.1") {
                    return Some(Classification {
                        suggested_env: Environment::Prod,
                        confidence: 0.6,
                        reason: format!("value contains '{}'", indicator),
                    });
                }
            }
        }

        None
    }

    /// Classify based on source file name
    pub fn classify_by_file(&self, filename: &str) -> Option<Classification> {
        let name_lower = filename.to_lowercase();

        if name_lower.contains(".production") || name_lower.contains(".prod") {
            return Some(Classification {
                suggested_env: Environment::Prod,
                confidence: 0.9,
                reason: "from production env file".to_string(),
            });
        }

        if name_lower.contains(".staging") || name_lower.contains(".stage") {
            return Some(Classification {
                suggested_env: Environment::Staging,
                confidence: 0.9,
                reason: "from staging env file".to_string(),
            });
        }

        if name_lower.contains(".development")
            || name_lower.contains(".dev")
            || name_lower.contains(".local")
        {
            return Some(Classification {
                suggested_env: Environment::Dev,
                confidence: 0.9,
                reason: "from development env file".to_string(),
            });
        }

        None
    }
}