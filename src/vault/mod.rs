use crate::{config::Environment, EnvmanError, Result};
use keyring::Entry;

const SERVICE_NAME: &str = "envman";

pub struct Vault;

impl Vault {
    pub fn new() -> Self {
        Self
    }

    fn build_key(project_id: &str, key: &str, env: &Environment) -> String {
        format!("{}:{}:{}", project_id, env.as_str(), key)
    }

    pub fn store(
        &self,
        project_id: &str,
        key: &str,
        value: &str,
        env: &Environment,
    ) -> Result<()> {
        let entry_key = Self::build_key(project_id, key, env);
        let entry = Entry::new(SERVICE_NAME, &entry_key)?;
        entry.set_password(value)?;
        Ok(())
    }

    pub fn retrieve(
        &self,
        project_id: &str,
        key: &str,
        env: &Environment,
    ) -> Result<String> {
        let entry_key = Self::build_key(project_id, key, env);
        let entry = Entry::new(SERVICE_NAME, &entry_key)?;

        entry.get_password().map_err(|e| match e {
            keyring::Error::NoEntry => EnvmanError::VariableNotFound {
                key: key.to_string(),
                env: env.as_str().to_string(),
            },
            other => EnvmanError::Keychain(other),
        })
    }

    pub fn delete(
        &self,
        project_id: &str,
        key: &str,
        env: &Environment,
    ) -> Result<()> {
        let entry_key = Self::build_key(project_id, key, env);
        let entry = Entry::new(SERVICE_NAME, &entry_key)?;

        entry.delete_credential().map_err(|e| match e {
            keyring::Error::NoEntry => EnvmanError::VariableNotFound {
                key: key.to_string(),
                env: env.as_str().to_string(),
            },
            other => EnvmanError::Keychain(other),
        })
    }

    pub fn exists(
        &self,
        project_id: &str,
        key: &str,
        env: &Environment,
    ) -> Result<bool> {
        let entry_key = Self::build_key(project_id, key, env);
        let entry = Entry::new(SERVICE_NAME, &entry_key)?;

        match entry.get_password() {
            Ok(_) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(e) => Err(EnvmanError::Keychain(e)),
        }
    }
}

impl Default for Vault {
    fn default() -> Self {
        Self::new()
    }
}