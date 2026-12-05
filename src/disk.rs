use serde::Deserialize;
use std::process::Command;

#[derive(Debug, Deserialize, Clone)]
pub struct BlockDevice {
    pub name: String,
    pub size: String,
    #[serde(rename = "type")]
    pub dev_type: String,
    pub model: Option<String>,
    pub children: Option<Vec<BlockDevice>>,
}

#[derive(Debug, Deserialize)]
struct LsblkOutput {
    blockdevices: Vec<BlockDevice>,
}

pub fn get_disks() -> Result<Vec<BlockDevice>, String> {
    let output = Command::new("lsblk")
        .args(["-J", "-p", "-o", "NAME,SIZE,TYPE,MODEL"])
        .output()
        .map_err(|e| format!("Error executing lsblk: {}", e))?;

    if !output.status.success() {
        return Err("lsblk found an error and didnt open".into());
    }

    let parsed: LsblkOutput = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Error parsing lsblk JSON: {}", e))?;

    let disks = parsed
        .blockdevices
        .into_iter()
        .filter(|d| d.dev_type == "disk" && !d.name.contains("zram"))
        .collect();

    Ok(disks)
}

pub fn get_partitions(disk_path: &str) -> Result<Vec<BlockDevice>, String> {
    let output = Command::new("lsblk")
        .args(["-J", "-p", "-o", "NAME,SIZE,TYPE,MODEL", disk_path])
        .output()
        .map_err(|e| format!("Error reading partitions: {}", e))?;

    let parsed: LsblkOutput = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Error parsing partitions: {}", e))?;

    let mut parts = Vec::new();
    if let Some(disk) = parsed.blockdevices.first() {
        if let Some(children) = &disk.children {
            for child in children {
                if child.dev_type == "part" {
                    parts.push(child.clone());
                }
            }
        }
    }
    Ok(parts)
}

pub fn launch_cfdisk(disk_path: &str) -> Result<(), String> {
    let status = Command::new("cfdisk")
        .arg(disk_path)
        .status()
        .map_err(|e| format!("cfdisk found an error and didnt open: {}", e))?;

    if !status.success() {
        return Err("cfdisk closed with error.".into());
    }
    Ok(())
}
