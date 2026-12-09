use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::ArgMatches;
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Standard,
    OpenCode,
}

struct AgentSpec {
    id: &'static str,
    config_path: PathBuf,
    detect_dir: PathBuf,
    format: Format,
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn config_home(home: &Path) -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"))
}

fn claude_desktop_dir(home: &Path) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Roaming"))
            .join("Claude")
    }
    #[cfg(target_os = "macos")]
    {
        home.join("Library")
            .join("Application Support")
            .join("Claude")
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        config_home(home).join("Claude")
    }
}

fn agents() -> Vec<AgentSpec> {
    let Some(home) = home_dir() else {
        return Vec::new();
    };
    let xdg = config_home(&home);
    let claude_dir = claude_desktop_dir(&home);
    vec![
        AgentSpec {
            id: "claude-code",
            config_path: home.join(".claude.json"),
            detect_dir: home.join(".claude"),
            format: Format::Standard,
        },
        AgentSpec {
            id: "claude-desktop",
            config_path: claude_dir.join("claude_desktop_config.json"),
            detect_dir: claude_dir,
            format: Format::Standard,
        },
        AgentSpec {
            id: "cursor",
            config_path: home.join(".cursor").join("mcp.json"),
            detect_dir: home.join(".cursor"),
            format: Format::Standard,
        },
        AgentSpec {
            id: "windsurf",
            config_path: home
                .join(".codeium")
                .join("windsurf")
                .join("mcp_config.json"),
            detect_dir: home.join(".codeium").join("windsurf"),
            format: Format::Standard,
        },
        AgentSpec {
            id: "gemini",
            config_path: home.join(".gemini").join("settings.json"),
            detect_dir: home.join(".gemini"),
            format: Format::Standard,
        },
        AgentSpec {
            id: "opencode",
            config_path: xdg.join("opencode").join("opencode.json"),
            detect_dir: xdg.join("opencode"),
            format: Format::OpenCode,
        },
    ]
}

fn merge_entry(raw: &str, bin_path: &str, format: Format) -> Result<String, String> {
    let mut root: Value = if raw.trim().is_empty() {
        Value::Object(Map::new())
    } else {
        serde_json::from_str(raw).map_err(|e| format!("invalid JSON: {e}"))?
    };
    let obj = root
        .as_object_mut()
        .ok_or_else(|| "top-level JSON value must be an object".to_owned())?;

    let (section_key, entry) = match format {
        Format::Standard => (
            "mcpServers",
            json!({
                "command": bin_path,
                "args": ["mcp"]
            }),
        ),
        Format::OpenCode => (
            "mcp",
            json!({
                "type": "local",
                "command": [bin_path, "mcp"],
                "enabled": true
            }),
        ),
    };

    let section = obj
        .entry(section_key)
        .or_insert_with(|| Value::Object(Map::new()));
    let section_obj = section
        .as_object_mut()
        .ok_or_else(|| format!("`{section_key}` must be a JSON object"))?;
    section_obj.insert("freya".to_owned(), entry);

    serde_json::to_string_pretty(&root)
        .map(|s| format!("{s}\n"))
        .map_err(|e| e.to_string())
}

fn remove_entry(raw: &str, format: Format) -> Result<Option<String>, String> {
    if raw.trim().is_empty() {
        return Ok(None);
    }
    let mut root: Value = serde_json::from_str(raw).map_err(|e| format!("invalid JSON: {e}"))?;
    let Some(obj) = root.as_object_mut() else {
        return Ok(None);
    };
    let section_key = match format {
        Format::Standard => "mcpServers",
        Format::OpenCode => "mcp",
    };
    let Some(section) = obj.get_mut(section_key).and_then(Value::as_object_mut) else {
        return Ok(None);
    };
    if section.remove("freya").is_none() {
        return Ok(None);
    }
    serde_json::to_string_pretty(&root)
        .map(|s| Some(format!("{s}\n")))
        .map_err(|e| e.to_string())
}

pub fn run(matches: &ArgMatches) -> Option<ExitCode> {
    let args: Vec<&OsString> = matches
        .get_many::<OsString>("args")
        .into_iter()
        .flatten()
        .collect();

    let mut dry_run = false;
    let mut uninstall = false;
    let mut filter_agents: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let s = args[i].to_string_lossy();
        match s.as_ref() {
            "--dry-run" => dry_run = true,
            "--uninstall" => uninstall = true,
            "--agent" => {
                i += 1;
                filter_agents.push(args.get(i)?.to_string_lossy().into_owned());
            }
            _ if s.starts_with("--agent=") => {
                filter_agents.push(s["--agent=".len()..].to_owned());
            }
            _ => return None,
        }
        i += 1;
    }

    let bin_path = match std::env::current_exe() {
        Ok(p) => p.to_string_lossy().into_owned(),
        Err(e) => {
            eprintln!("freya setup: cannot locate current executable: {e}");
            return Some(ExitCode::from(1));
        }
    };

    let all_agents = agents();
    if !filter_agents.is_empty() {
        for wanted in &filter_agents {
            if !all_agents.iter().any(|a| a.id == wanted) {
                let valid: Vec<&str> = all_agents.iter().map(|a| a.id).collect();
                eprintln!(
                    "freya setup: unknown agent `{wanted}` (supported: {})",
                    valid.join(", ")
                );
                return Some(ExitCode::from(2));
            }
        }
    }

    let targets: Vec<&AgentSpec> = all_agents
        .iter()
        .filter(|a| {
            if !filter_agents.is_empty() {
                filter_agents.iter().any(|w| w == a.id)
            } else {
                a.config_path.exists() || a.detect_dir.is_dir()
            }
        })
        .collect();

    if targets.is_empty() {
        println!(
            "No supported agent config directories found. Add manually:\n  command: {bin_path} mcp"
        );
        return Some(ExitCode::SUCCESS);
    }

    for agent in targets {
        let existing = match fs::read_to_string(&agent.config_path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => {
                eprintln!("freya setup: {}: {e}", agent.config_path.display());
                return Some(ExitCode::from(1));
            }
        };

        if uninstall {
            match remove_entry(&existing, agent.format) {
                Ok(Some(updated)) => {
                    if dry_run {
                        println!(
                            "[dry-run] would remove `freya` from {} ({})",
                            agent.id,
                            agent.config_path.display()
                        );
                    } else if let Err(e) = fs::write(&agent.config_path, updated) {
                        eprintln!("freya setup: {}: {e}", agent.config_path.display());
                        return Some(ExitCode::from(1));
                    } else {
                        println!(
                            "removed `freya` from {} ({})",
                            agent.id,
                            agent.config_path.display()
                        );
                    }
                }
                Ok(None) => {
                    println!(
                        "{} ({}): not configured",
                        agent.id,
                        agent.config_path.display()
                    );
                }
                Err(e) => {
                    eprintln!("freya setup: {}: {e}", agent.config_path.display());
                    return Some(ExitCode::from(1));
                }
            }
            continue;
        }

        let updated = match merge_entry(&existing, &bin_path, agent.format) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("freya setup: {}: {e}", agent.config_path.display());
                return Some(ExitCode::from(1));
            }
        };

        if dry_run {
            println!(
                "[dry-run] would configure {} at {} -> `{bin_path} mcp`",
                agent.id,
                agent.config_path.display()
            );
        } else {
            if let Some(parent) = agent.config_path.parent()
                && let Err(e) = fs::create_dir_all(parent)
            {
                eprintln!("freya setup: {}: {e}", parent.display());
                return Some(ExitCode::from(1));
            }
            if let Err(e) = fs::write(&agent.config_path, updated) {
                eprintln!("freya setup: {}: {e}", agent.config_path.display());
                return Some(ExitCode::from(1));
            }
            println!("configured {} ({})", agent.id, agent.config_path.display());
        }
    }

    Some(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_and_remove_preserves_existing_servers() {
        let initial = r#"{"theme": "dark", "mcpServers": {"other": {"command": "foo"}}}"#;
        let merged = merge_entry(initial, "/usr/local/bin/freya", Format::Standard).unwrap();
        let v: Value = serde_json::from_str(&merged).unwrap();
        assert_eq!(v["theme"], "dark");
        assert_eq!(v["mcpServers"]["other"]["command"], "foo");
        assert_eq!(v["mcpServers"]["freya"]["command"], "/usr/local/bin/freya");
        assert_eq!(v["mcpServers"]["freya"]["args"], json!(["mcp"]));

        let removed = remove_entry(&merged, Format::Standard).unwrap().unwrap();
        let v2: Value = serde_json::from_str(&removed).unwrap();
        assert_eq!(v2["mcpServers"]["other"]["command"], "foo");
        assert!(v2["mcpServers"].get("freya").is_none());
    }

    #[test]
    fn merge_opencode_format() {
        let merged = merge_entry("", "/bin/freya", Format::OpenCode).unwrap();
        let v: Value = serde_json::from_str(&merged).unwrap();
        assert_eq!(v["mcp"]["freya"]["type"], "local");
        assert_eq!(v["mcp"]["freya"]["command"], json!(["/bin/freya", "mcp"]));
        assert_eq!(v["mcp"]["freya"]["enabled"], true);
    }
}
