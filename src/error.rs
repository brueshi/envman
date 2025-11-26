use thiserror::Error;

#[derive(Error, Debug)]
pub enum EnvmanError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Keychain error: {0}")]
    Keychain(#[from] keyring::Error),

    #[error("Project not initialized. Run 'envman init' first.")]
    NotInitialized,

    #[error("Project already initialized at this location.")]
    AlreadyInitialized,

    #[error("Variable '{key}' not found in environment '{env}'.")]
    VariableNotFound { key: String, env: String },

    #[error("Variable '{key}' already exists in environment '{env}'.")]
    VariableExists { key: String, env: String },

    #[error("Invalid environment: {0}. Use: dev, staging, or prod.")]
    InvalidEnvironment(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, EnvmanError>;