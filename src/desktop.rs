use anyhow::{Context, Result};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

use crate::container::Container;

pub struct DesktopMetadata {
    name: String,
    slug: String,
    version: Option<String>,
}

impl DesktopMetadata {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn slug(&self) -> &str {
        &self.slug
    }
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }
}

pub fn updated_desktop(contents: &str, container: &Container) -> Result<String> {
    // What we're looking for is to update exec and icon
    let mut output = String::with_capacity(contents.len());
    for line in contents.lines() {
        if line.strip_prefix("Icon=").is_some() {
            if let Some(ip) = container.icon_path() {
                writeln!(output, "Icon={}", ip.display())?;
            }
        } else if let Some(v) = line.strip_prefix("Exec=") {
            writeln!(
                output,
                "Exec={}",
                rewrite_bin(v, &container.appimage_path())
            )?;
        } else if line.starts_with("TryExec=") {
            writeln!(output, "TryExec={}", container.appimage_path().display())?;
        } else {
            writeln!(output, "{}", line)?;
        }
    }
    Ok(output)
}

pub fn rewrite_bin(value: &str, container_appimage: &Path) -> String {
    let bin = container_appimage.display().to_string();
    let mut replaced = false;

    split_args(value)
        .into_iter()
        // Checks for env args then writes bin path once done
        .map(|tok| {
            if !replaced && tok != "env" && !tok.contains('=') {
                replaced = true;
                bin.clone()
            } else {
                tok
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn split_args(s: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;

    for c in s.chars() {
        if c == '"' {
            in_quote = !in_quote;
            cur.push(c);
            continue;
        }
        if c.is_whitespace() && !in_quote {
            if !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
            }
            continue;
        }

        cur.push(c);
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

pub fn desktop_metadata(contents: &str) -> Result<DesktopMetadata> {
    let mut name = None;
    let mut version = None;

    for line in contents.lines() {
        if name.is_some() && version.is_some() {
            break;
        }
        if name.is_none()
            && let Some(v) = line.strip_prefix("Name=")
        {
            name = Some(v.trim().to_string());
        } else if version.is_none()
            && let Some(v) = line.strip_prefix("X-AppImage-Version=")
        {
            version = Some(v.trim().to_string());
        }
    }

    let name = name.context("No Name= field in .desktop")?;
    let slug = slug(&name);
    Ok(DesktopMetadata {
        name,
        slug,
        version,
    })
}

pub fn desktop_from(path: &Path) -> Result<PathBuf> {
    fs::read_dir(path)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|ext| ext == "desktop"))
        .context("Could not find .desktop from path")
}

pub fn slug(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
