# EnvMan

A secure, intelligent CLI tool for managing environment variables across projects. Built in Rust, using macOS Keychain for secure storage and SQLite for metadata.

## Features

- **Secure Storage**: Secrets stored in macOS Keychain, never in plaintext
- **Multi-Environment**: Manage dev, staging, and prod environments separately
- **Code Scanner**: Detect environment variable usage across JavaScript, TypeScript, Python, Rust, Go, and Ruby
- **Cross-Project Intelligence**: See which variables are used across all your projects
- **Import/Export**: Bulk import from `.env` files and export to generate new ones

## Installation
```bash
git clone https://github.com/brueshi/envman.git
cd envman
cargo build --release
```

Add to your PATH:
```bash
# Add to ~/.zshrc or ~/.bashrc
export PATH="$PATH:/path/to/envman/target/release"
```

## Quick Start
```bash
# Initialize envman in your project
cd /path/to/your/project
envman init --name "my-project"

# Import existing .env file
envman import .env.local --env dev

# Check what's missing or unused
envman check --env dev

# Export to generate .env file
envman export --env dev --output .env
```

## Commands

### Project Management
```bash
# Initialize a new project
envman init --name "project-name"

# List all projects
envman projects
```

### Variable Management
```bash
# Add a variable
envman add API_KEY "secret-value" --env dev

# Get a variable
envman get API_KEY --env dev

# List all variables
envman list
envman list --env prod

# Remove a variable
envman remove API_KEY --env dev
```

### Scanning and Analysis
```bash
# Scan for environment variable usage
envman scan --path /path/to/project

# Compare vault against code usage
envman check --env dev
envman check --env dev --path /path/to/project

# Get suggestions from other projects
envman suggest
```

### Import/Export
```bash
# Import from .env file
envman import .env.local --env dev

# Export to .env file
envman export --env dev --output .env.local

# Export to stdout
envman export --env dev
```

## Environments

EnvMan supports three environments:

- `dev` (default)
- `staging`
- `prod`
```bash
envman add DATABASE_URL "postgres://localhost/dev" --env dev
envman add DATABASE_URL "postgres://staging.example.com/db" --env staging
envman add DATABASE_URL "postgres://prod.example.com/db" --env prod
```

## Supported Languages

The scanner detects environment variable patterns in:

| Language | Patterns |
|----------|----------|
| JavaScript/TypeScript | `process.env.VAR`, `process.env['VAR']`, `import.meta.env.VAR` |
| Python | `os.environ.get('VAR')`, `os.environ['VAR']`, `os.getenv('VAR')` |
| Rust | `env::var("VAR")`, `std::env::var("VAR")` |
| Go | `os.Getenv("VAR")`, `os.LookupEnv("VAR")` |
| Ruby | `ENV['VAR']`, `ENV.fetch('VAR')` |

Also parses `.env` files directly.

## Storage

- **Secrets**: macOS Keychain (service: "envman")
- **Metadata**: `~/Library/Application Support/envman/envman.db`

## Security

- Secrets are never stored in plaintext on disk
- Uses native macOS Keychain for secure storage
- Secret values are never logged or displayed in error messages
- Each project has isolated variable namespaces

## Development
```bash
# Build
cargo build

# Run tests
cargo test

# Build release
cargo build --release
```

## Project Structure
```
envman/
├── Cargo.toml
└── src/
    ├── main.rs           # Entry point
    ├── lib.rs            # Module exports
    ├── error.rs          # Custom error types
    ├── config.rs         # Paths and Environment enum
    ├── cli/mod.rs        # Commands and App logic
    ├── db/mod.rs         # SQLite operations
    ├── vault/mod.rs      # Keychain integration
    └── scanner/
        ├── mod.rs        # Scanner orchestration
        ├── patterns.rs   # Language regex patterns
        └── classifier.rs # Environment classification
```

## License

MIT