use crate::{config::Environment, EnvmanError, Result};
use rusqlite::{params, Connection};
use std::path::Path;

pub struct Database {
    conn: Connection,
}

#[derive(Debug, Clone)]
pub struct Project {
    pub id: String,
    pub path: String,
    pub name: String,
    pub created_at: i64,
}

#[derive(Debug, Clone)]
pub struct Variable {
    pub id: String,
    pub key: String,
    pub environment: String,
    pub project_id: String,
    pub created_at: i64,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY,
                path TEXT NOT NULL UNIQUE,
                name TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS variables (
                id TEXT PRIMARY KEY,
                key TEXT NOT NULL,
                environment TEXT NOT NULL,
                project_id TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
                UNIQUE(key, environment, project_id)
            );

            CREATE INDEX IF NOT EXISTS idx_variables_project 
            ON variables(project_id);
            
            CREATE INDEX IF NOT EXISTS idx_variables_key 
            ON variables(key, environment);",
        )?;
        Ok(())
    }

    pub fn create_project(&self, path: &str, name: &str) -> Result<Project> {
        let existing = self.get_project_by_path(path)?;
        if existing.is_some() {
            return Err(EnvmanError::AlreadyInitialized);
        }

        let project = Project {
            id: uuid::Uuid::new_v4().to_string(),
            path: path.to_string(),
            name: name.to_string(),
            created_at: chrono::Utc::now().timestamp(),
        };

        self.conn.execute(
            "INSERT INTO projects (id, path, name, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![project.id, project.path, project.name, project.created_at],
        )?;

        Ok(project)
    }

    pub fn get_project_by_path(&self, path: &str) -> Result<Option<Project>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, path, name, created_at FROM projects WHERE path = ?1")?;

        let project = stmt.query_row(params![path], |row| {
            Ok(Project {
                id: row.get(0)?,
                path: row.get(1)?,
                name: row.get(2)?,
                created_at: row.get(3)?,
            })
        });

        match project {
            Ok(p) => Ok(Some(p)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn add_variable(&self, project_id: &str, key: &str, env: &Environment) -> Result<Variable> {
        let env_str = env.as_str();

        let exists = self.get_variable(project_id, key, env)?;
        if exists.is_some() {
            return Err(EnvmanError::VariableExists {
                key: key.to_string(),
                env: env_str.to_string(),
            });
        }

        let variable = Variable {
            id: uuid::Uuid::new_v4().to_string(),
            key: key.to_string(),
            environment: env_str.to_string(),
            project_id: project_id.to_string(),
            created_at: chrono::Utc::now().timestamp(),
        };

        self.conn.execute(
            "INSERT INTO variables (id, key, environment, project_id, created_at) 
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                variable.id,
                variable.key,
                variable.environment,
                variable.project_id,
                variable.created_at
            ],
        )?;

        Ok(variable)
    }

    pub fn get_variable(
        &self,
        project_id: &str,
        key: &str,
        env: &Environment,
    ) -> Result<Option<Variable>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, key, environment, project_id, created_at 
             FROM variables 
             WHERE project_id = ?1 AND key = ?2 AND environment = ?3",
        )?;

        let variable = stmt.query_row(params![project_id, key, env.as_str()], |row| {
            Ok(Variable {
                id: row.get(0)?,
                key: row.get(1)?,
                environment: row.get(2)?,
                project_id: row.get(3)?,
                created_at: row.get(4)?,
            })
        });

        match variable {
            Ok(v) => Ok(Some(v)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn list_variables(
        &self,
        project_id: &str,
        env: Option<&Environment>,
    ) -> Result<Vec<Variable>> {
        let mut variables = Vec::new();

        match env {
            Some(e) => {
                let env_str = e.as_str();
                let mut stmt = self.conn.prepare(
                    "SELECT id, key, environment, project_id, created_at 
                     FROM variables 
                     WHERE project_id = ?1 AND environment = ?2 
                     ORDER BY key",
                )?;
                let rows = stmt.query_map(params![project_id, env_str], |row| {
                    Ok(Variable {
                        id: row.get(0)?,
                        key: row.get(1)?,
                        environment: row.get(2)?,
                        project_id: row.get(3)?,
                        created_at: row.get(4)?,
                    })
                })?;
                for row in rows {
                    variables.push(row?);
                }
            }
            None => {
                let mut stmt = self.conn.prepare(
                    "SELECT id, key, environment, project_id, created_at 
                     FROM variables 
                     WHERE project_id = ?1 
                     ORDER BY environment, key",
                )?;
                let rows = stmt.query_map(params![project_id], |row| {
                    Ok(Variable {
                        id: row.get(0)?,
                        key: row.get(1)?,
                        environment: row.get(2)?,
                        project_id: row.get(3)?,
                        created_at: row.get(4)?,
                    })
                })?;
                for row in rows {
                    variables.push(row?);
                }
            }
        }

        Ok(variables)
    }

    pub fn remove_variable(&self, project_id: &str, key: &str, env: &Environment) -> Result<()> {
        let exists = self.get_variable(project_id, key, env)?;
        if exists.is_none() {
            return Err(EnvmanError::VariableNotFound {
                key: key.to_string(),
                env: env.as_str().to_string(),
            });
        }

        self.conn.execute(
            "DELETE FROM variables WHERE project_id = ?1 AND key = ?2 AND environment = ?3",
            params![project_id, key, env.as_str()],
        )?;

        Ok(())
    }
        pub fn list_all_projects(&self) -> Result<Vec<(Project, usize)>> {
        let mut stmt = self.conn.prepare(
            "SELECT p.id, p.path, p.name, p.created_at, COUNT(v.id) as var_count
             FROM projects p
             LEFT JOIN variables v ON p.id = v.project_id
             GROUP BY p.id
             ORDER BY p.name"
        )?;

        let rows = stmt.query_map([], |row| {
            Ok((
                Project {
                    id: row.get(0)?,
                    path: row.get(1)?,
                    name: row.get(2)?,
                    created_at: row.get(3)?,
                },
                row.get::<_, usize>(4)?,
            ))
        })?;

        let mut projects = Vec::new();
        for row in rows {
            projects.push(row?);
        }

        Ok(projects)
    }
        pub fn get_all_variables_across_projects(&self) -> Result<Vec<(String, String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT v.key, v.environment, p.name
             FROM variables v
             JOIN projects p ON v.project_id = p.id
             ORDER BY v.key, p.name"
        )?;

        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;

        let mut vars = Vec::new();
        for row in rows {
            vars.push(row?);
        }

        Ok(vars)
    }
}