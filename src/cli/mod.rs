use crate::{config::Config, config::Environment, db::Database, vault::Vault, scanner::{Scanner, DetectionSource, Classifier}, Result};
use clap::{Parser, Subcommand};
use std::collections::{HashMap, HashSet};
use std::env;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "envman")]
#[command(about = "Secure environment variable manager", long_about = None)]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Initialize envman for the current project
    Init {
        /// Project name (defaults to directory name)
        #[arg(short, long)]
        name: Option<String>,
    },

    /// Add a new environment variable
    Add {
        /// Variable name
        key: String,

        /// Variable value
        value: String,

        /// Environment (dev, staging, prod)
        #[arg(short, long, default_value = "dev")]
        env: String,
    },

    /// Get an environment variable value
    Get {
        /// Variable name
        key: String,

        /// Environment (dev, staging, prod)
        #[arg(short, long, default_value = "dev")]
        env: String,
    },

    /// Export variables to .env file
    Export {
        /// Environment to export (dev, staging, prod)
        #[arg(short, long, default_value = "dev")]
        env: String,

        /// Output file path (defaults to stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Path to project (defaults to current directory)
        #[arg(long)]
        path: Option<PathBuf>,
    },

    /// List all environment variables
    List {
        /// Filter by environment
        #[arg(short, long)]
        env: Option<String>,
    },

    /// Remove an environment variable
    Remove {
        /// Variable name
        key: String,

        /// Environment (dev, staging, prod)
        #[arg(short, long, default_value = "dev")]
        env: String,
    },

    /// Scan directory for environment variable usage
    Scan {
        /// Directory to scan (defaults to current directory)
        #[arg(short, long)]
        path: Option<PathBuf>,
    },

    /// Compare detected variables against vault
    Check {
        /// Environment to check against (dev, staging, prod)
        #[arg(short, long, default_value = "dev")]
        env: String,

        /// Path to project (defaults to current directory)
        #[arg(short, long)]
        path: Option<PathBuf>,
    },

        /// List all initialized projects
    Projects,

        /// Suggest variables based on other projects
    Suggest,

        /// Import variables from a .env file
    Import {
        /// Path to .env file
        file: PathBuf,

        /// Environment to import into (dev, staging, prod)
        #[arg(short, long, default_value = "dev")]
        env: String,
    },

}

pub struct App {
    _config: Config,
    db: Database,
    vault: Vault,
}

impl App {
    pub fn new() -> Result<Self> {
        let config = Config::load()?;
        config.ensure_dirs()?;
        let db = Database::open(&config.db_path)?;
        let vault = Vault::new();

        Ok(Self {
            _config: config,
            db,
            vault,
        })
    }

    fn current_dir_string() -> Result<String> {
        env::current_dir()?
            .to_str()
            .map(|s| s.to_string())
            .ok_or_else(|| crate::EnvmanError::Config("Invalid path encoding".into()))
    }

    fn get_current_project(&self) -> Result<crate::db::Project> {
        let path = Self::current_dir_string()?;
        self.db
            .get_project_by_path(&path)?
            .ok_or(crate::EnvmanError::NotInitialized)
    }

    pub fn run(&self, cmd: Commands) -> Result<()> {
        match cmd {
            Commands::Init { name } => self.init(name),
            Commands::Add { key, value, env } => self.add(&key, &value, &env),
            Commands::Get { key, env } => self.get(&key, &env),
            Commands::List { env } => self.list(env.as_deref()),
            Commands::Remove { key, env } => self.remove(&key, &env),
            Commands::Scan { path } => self.scan(path),
            Commands::Check { env, path } => self.check(&env, path),
            Commands::Export { env, output, path } => self.export(&env, output, path),
            Commands::Projects => self.projects(),
            Commands::Suggest => self.suggest(),
            Commands::Import { file, env } => self.import(&file, &env),
        }
    }

    fn init(&self, name: Option<String>) -> Result<()> {
        let path = Self::current_dir_string()?;
        let project_name = name.unwrap_or_else(|| {
            std::path::Path::new(&path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unnamed")
                .to_string()
        });

        let project = self.db.create_project(&path, &project_name)?;
        println!("Initialized envman for project: {}", project.name);
        println!("Project ID: {}", project.id);
        Ok(())
    }

    fn add(&self, key: &str, value: &str, env_str: &str) -> Result<()> {
        let project = self.get_current_project()?;
        let env: Environment = env_str.parse()?;

        self.db.add_variable(&project.id, key, &env)?;
        self.vault.store(&project.id, key, value, &env)?;

        println!("Added {} to {} environment", key, env);
        Ok(())
    }

    fn get(&self, key: &str, env_str: &str) -> Result<()> {
        let project = self.get_current_project()?;
        let env: Environment = env_str.parse()?;

        let value = self.vault.retrieve(&project.id, key, &env)?;
        println!("{}", value);
        Ok(())
    }

    fn list(&self, env_str: Option<&str>) -> Result<()> {
        let project = self.get_current_project()?;
        let env = env_str.map(|s| s.parse()).transpose()?;

        let variables = self.db.list_variables(&project.id, env.as_ref())?;

        if variables.is_empty() {
            println!("No variables found.");
            return Ok(());
        }

        let mut current_env = String::new();
        for var in variables {
            if var.environment != current_env {
                if !current_env.is_empty() {
                    println!();
                }
                println!("[{}]", var.environment);
                current_env = var.environment.clone();
            }
            println!("  {}", var.key);
        }

        Ok(())
    }

    fn remove(&self, key: &str, env_str: &str) -> Result<()> {
        let project = self.get_current_project()?;
        let env: Environment = env_str.parse()?;

        self.vault.delete(&project.id, key, &env)?;
        self.db.remove_variable(&project.id, key, &env)?;

        println!("Removed {} from {} environment", key, env);
        Ok(())
    }

    fn scan(&self, path: Option<PathBuf>) -> Result<()> {
        let scan_path = path.unwrap_or_else(|| env::current_dir().unwrap());

        if !scan_path.exists() {
            return Err(crate::EnvmanError::Config(
                format!("Path does not exist: {}", scan_path.display())
            ));
        }

        println!("Scanning {}...\n", scan_path.display());

        let scanner = Scanner::new();
        let classifier = Classifier::new();
        let detections = scanner.scan_directory(&scan_path)?;

        if detections.is_empty() {
            println!("No environment variables detected.");
            return Ok(());
        }

        let mut by_key: HashMap<String, Vec<_>> = HashMap::new();
        for detection in &detections {
            by_key.entry(detection.key.clone())
                .or_default()
                .push(detection);
        }

        println!("Found {} unique variables ({} total references)\n",
            by_key.len(),
            detections.len()
        );

        let mut keys: Vec<_> = by_key.keys().collect();
        keys.sort();

        for key in keys {
            let refs = &by_key[key];

            let classification = classifier.classify(key, None);
            let env_hint = if classification.confidence >= 0.8 {
                format!(" -> {} ({})", classification.suggested_env, classification.reason)
            } else {
                String::new()
            };

            println!("  {}{}", key, env_hint);

            for r in refs {
                let source = match &r.source {
                    DetectionSource::SourceCode { language } => language.clone(),
                    DetectionSource::EnvFile => "env file".to_string(),
                    DetectionSource::DockerCompose => "docker-compose".to_string(),
                    DetectionSource::CiConfig => "ci config".to_string(),
                };
                println!("    {}:{} ({})",
                    r.file_path.display(),
                    r.line_number,
                    source
                );
            }
            println!();
        }

        Ok(())
    }

    fn check(&self, env_str: &str, path: Option<PathBuf>) -> Result<()> {
        let env: Environment = env_str.parse()?;

        let (project, project_path) = match path {
            Some(p) => {
                let path_str = p.to_string_lossy().to_string();
                let project = self.db.get_project_by_path(&path_str)?
                    .ok_or(crate::EnvmanError::Config(
                        format!("No project initialized at: {}", path_str)
                    ))?;
                (project, p)
            }
            None => {
                let project = self.get_current_project()?;
                let p = PathBuf::from(&project.path);
                (project, p)
            }
        };

        println!("Scanning {}...\n", project_path.display());

        let scanner = Scanner::new();
        let detections = scanner.scan_directory(&project_path)?;

        let detected_keys: HashSet<String> = detections
            .iter()
            .map(|d| d.key.clone())
            .collect();

        let stored_vars = self.db.list_variables(&project.id, Some(&env))?;
        let stored_keys: HashSet<String> = stored_vars
            .iter()
            .map(|v| v.key.clone())
            .collect();

        let missing: Vec<_> = detected_keys.difference(&stored_keys).collect();
        let unused: Vec<_> = stored_keys.difference(&detected_keys).collect();
        let synced: Vec<_> = detected_keys.intersection(&stored_keys).collect();

        if !missing.is_empty() {
            println!("Missing from vault [{}] (used in code but not stored):", env);
            let mut sorted: Vec<_> = missing.into_iter().collect();
            sorted.sort();
            for key in &sorted {
                println!("  {}", key);
            }
            println!();
        }

        if !unused.is_empty() {
            println!("Unused in code (stored in [{}] but not detected):", env);
            let mut sorted: Vec<_> = unused.into_iter().collect();
            sorted.sort();
            for key in &sorted {
                println!("  {}", key);
            }
            println!();
        }

        if !synced.is_empty() {
            println!("Synced ({} variables in both code and vault)", synced.len());
        }

        let missing_count = detected_keys.len() - synced.len();
        let unused_count = stored_keys.len() - synced.len();

        println!("\nSummary: {} missing, {} unused, {} synced",
            missing_count,
            unused_count,
            synced.len()
        );

        Ok(())
    }

    fn export(&self, env_str: &str, output: Option<PathBuf>, path: Option<PathBuf>) -> Result<()> {
        let env: Environment = env_str.parse()?;

        let project = match path {
            Some(p) => {
                let path_str = p.to_string_lossy().to_string();
                self.db.get_project_by_path(&path_str)?
                    .ok_or(crate::EnvmanError::Config(
                        format!("No project initialized at: {}", path_str)
                    ))?
            }
            None => self.get_current_project()?,
        };

        let variables = self.db.list_variables(&project.id, Some(&env))?;

        if variables.is_empty() {
            println!("No variables found for {} environment.", env);
            return Ok(());
        }

        let mut lines = Vec::new();
        lines.push(format!("# Generated by envman for {} environment", env));
        lines.push(format!("# Project: {}", project.name));
        lines.push(String::new());

        for var in &variables {
            match self.vault.retrieve(&project.id, &var.key, &env) {
                Ok(value) => {
                    let needs_quotes = value.contains(' ')
                        || value.contains('#')
                        || value.contains('\'')
                        || value.contains('"')
                        || value.is_empty();

                    if needs_quotes {
                        lines.push(format!("{}=\"{}\"", var.key, value.replace('"', "\\\"")));
                    } else {
                        lines.push(format!("{}={}", var.key, value));
                    }
                }
                Err(_) => {
                    lines.push(format!("# {} (value not found in vault)", var.key));
                }
            }
        }

        let content = lines.join("\n") + "\n";

        match output {
            Some(path) => {
                std::fs::write(&path, &content)?;
                println!("Exported {} variables to {}", variables.len(), path.display());
            }
            None => {
                print!("{}", content);
            }
        }

        Ok(())
    }
        fn projects(&self) -> Result<()> {
        let projects = self.db.list_all_projects()?;

        if projects.is_empty() {
            println!("No projects initialized yet.");
            println!("Run 'envman init' in a project directory to get started.");
            return Ok(());
        }

        println!("Projects:\n");
        for (project, var_count) in &projects {
            let var_text = match var_count {
                0 => "no variables".to_string(),
                1 => "1 variable".to_string(),
                n => format!("{} variables", n),
            };
            println!("  {}", project.name);
            println!("    Path: {}", project.path);
            println!("    {}", var_text);
            println!();
        }

        println!("Total: {} project(s)", projects.len());
        Ok(())
    }
        fn suggest(&self) -> Result<()> {
        let project = self.get_current_project()?;
        
        // Get variables in current project
        let current_vars = self.db.list_variables(&project.id, None)?;
        let current_keys: HashSet<String> = current_vars.iter().map(|v| v.key.clone()).collect();

        // Get all variables across projects
        let all_vars = self.db.get_all_variables_across_projects()?;

        // Group by variable name, excluding current project's variables
        let mut other_vars: HashMap<String, HashSet<String>> = HashMap::new();
        for (key, _env, proj_name) in &all_vars {
            if proj_name != &project.name && !current_keys.contains(key) {
                other_vars.entry(key.clone())
                    .or_default()
                    .insert(proj_name.clone());
            }
        }

        if other_vars.is_empty() {
            println!("No suggestions available.");
            println!("Add variables to other projects to see suggestions here.");
            return Ok(());
        }

        // Sort by number of projects using the variable (most common first)
        let mut suggestions: Vec<_> = other_vars.into_iter().collect();
        suggestions.sort_by(|a, b| b.1.len().cmp(&a.1.len()));

        println!("Suggested variables for {} (used in other projects):\n", project.name);

              for (key, projects) in &suggestions {
            let mut proj_list: Vec<&str> = projects.iter().map(|s| s.as_str()).collect();
            proj_list.sort();
            println!("  {}", key);
            println!("    Used in: {}", proj_list.join(", "));
            println!();
        }


        println!("Run 'envman add <KEY> <value> --env <env>' to add any of these.");
        Ok(())
    }
        fn import(&self, file: &PathBuf, env_str: &str) -> Result<()> {
        let project = self.get_current_project()?;
        let env: Environment = env_str.parse()?;

        if !file.exists() {
            return Err(crate::EnvmanError::Config(
                format!("File not found: {}", file.display())
            ));
        }

        let content = std::fs::read_to_string(file)?;
        let mut imported = 0;
        let mut skipped = 0;

        for line in content.lines() {
            let trimmed = line.trim();

            // Skip comments and empty lines
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }

            // Parse KEY=value
            if let Some(pos) = trimmed.find('=') {
                let key = trimmed[..pos].trim();
                let mut value = trimmed[pos + 1..].trim();

                // Skip if key doesn't look valid
                if key.is_empty() || !key.chars().next().unwrap().is_ascii_uppercase() {
                    skipped += 1;
                    continue;
                }

                // Remove surrounding quotes if present
                if (value.starts_with('"') && value.ends_with('"'))
                    || (value.starts_with('\'') && value.ends_with('\''))
                {
                    value = &value[1..value.len() - 1];
                }

                // Store in vault and database
                match self.db.add_variable(&project.id, key, &env) {
                    Ok(_) => {}
                    Err(_) => {
                        // Variable might already exist, continue anyway
                    }
                }

                match self.vault.store(&project.id, key, value, &env) {
                    Ok(_) => {
                        imported += 1;
                        println!("  Imported: {}", key);
                    }
                    Err(e) => {
                        println!("  Failed: {} ({})", key, e);
                        skipped += 1;
                    }
                }
            }
        }

        println!("\nImported {} variables into {} environment.", imported, env);
        if skipped > 0 {
            println!("Skipped {} entries.", skipped);
        }

        Ok(())
    }
}