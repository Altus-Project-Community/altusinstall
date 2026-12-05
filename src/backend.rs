use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

#[derive(Clone, Default)]
pub struct InstallConfig {
    pub disk: String,
    pub efi_part: String,
    pub root_part: String,
    pub hostname: String,
    pub username: String,
    pub password: String,
    pub keymap: String,
    pub timezone: String,
    pub pending_action: Option<String>,
}

fn run_cmd(cmd: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(cmd)
        .args(args)
        .status()
        .map_err(|e| format!("Could not execute '{}': {}", cmd, e))?;

    if !status.success() {
        return Err(format!(
            "The process '{} {:?}' failed with code {:?}",
            cmd,
            args,
            status.code()
        ));
    }
    Ok(())
}

pub fn install_system(cfg: &InstallConfig) -> Result<(), String> {
    // 1. Formatear particiones elegidas tras cfdisk
    run_cmd("mkfs.fat", &["-F32", &cfg.efi_part])?;
    run_cmd("mkfs.ext4", &["-F", &cfg.root_part])?;

    // 2. Montar particiones en /mnt
    run_cmd("mount", &[&cfg.root_part, "/mnt"])?;
    fs::create_dir_all("/mnt/boot").map_err(|e| e.to_string())?;
    run_cmd("mount", &[&cfg.efi_part, "/mnt/boot"])?;

    // 3. Instalar paquetes base y entorno de AltusOS con pacstrap
    let packages = [
        "-K",
        "/mnt",
        "base",
        "base-devel",
        "linux",
        "linux-firmware",
        "networkmanager",
        "sudo",
        "vim",
        "nano",
        "xorg-server",
        "xorg-xinit",
        "lxqt",
        "ly",
        "kitty",
        "picom",
        "git",
        "rustup",
    ];
    run_cmd("pacstrap", &packages)?;

    let fstab_out = Command::new("genfstab")
        .args(["-U", "/mnt"])
        .output()
        .map_err(|e| format!("Error executing genfstab: {}", e))?;

    if !fstab_out.status.success() {
        return Err("genfstab failed generating fstab".into());
    }

    fs::create_dir_all("/mnt/etc/pacman.d/hooks").map_err(|e| e.to_string())?;
    fs::copy(
        "/etc/pacman.d/hooks/altus-release.hook",
        "/mnt/etc/pacman.d/hooks/altus-release.hook",
    )
    .map_err(|e| format!("Error copying hook: {}", e))?;

    fs::copy("/usr/bin/altus-branding", "/mnt/usr/bin/altus-branding")
        .map_err(|e| format!("Error copying altus-branding: {}", e))?;

    fs::create_dir_all("/mnt/etc/skel").map_err(|e| e.to_string())?;
    run_cmd("cp", &["-a", "/etc/skel/.", "/mnt/etc/skel/"])
        .map_err(|e| format!("Error copying configs: {}", e))?;

    let chroot_script = format!(
        r#"
set -e
ln -sf /usr/share/zoneinfo/{timezone} /etc/localtime
hwclock --systohc

echo "es_ES.UTF-8 UTF-8" >> /etc/locale.gen
locale-gen
echo "LANG=es_ES.UTF-8" > /etc/locale.conf
echo "KEYMAP={keymap}" > /etc/vconsole.conf
echo "{hostname}" > /etc/hostname

useradd -m -G wheel -s /bin/bash {username}
echo "{username}:{password}" | chpasswd
echo "root:{password}" | chpasswd
sed -i 's/^# %wheel ALL=(ALL:ALL) ALL/%wheel ALL=(ALL:ALL) ALL/' /etc/sudoers

systemctl enable NetworkManager
systemctl enable ly@tty2.service
systemctl disable getty@tty2.service
altus-branding

bootctl install
cat << 'EOF' > /boot/loader/loader.conf
default altus.conf
timeout 3
EOF

ROOT_UUID=$(blkid -s UUID -o value {root_part})
cat << EOF > /boot/loader/entries/altus.conf
title   AltusOS
linux   /vmlinuz-linux
initrd  /initramfs-linux.img
options root=UUID=$ROOT_UUID rw quiet
EOF
"#,
        timezone = cfg.timezone,
        keymap = cfg.keymap,
        hostname = cfg.hostname,
        username = cfg.username,
        password = cfg.password,
        root_part = cfg.root_part
    );

    let mut child = Command::new("arch-chroot")
        .arg("/mnt")
        .arg("/bin/bash")
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Error running arch-chroot: {}", e))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(chroot_script.as_bytes())
            .map_err(|e| format!("Error sending script to arch-chroot: {}", e))?;
    }

    let chroot_status = child.wait().map_err(|e| e.to_string())?;
    if !chroot_status.success() {
        return Err("The internal config (arch-chroot) failed".into());
    }

    run_cmd("umount", &["-R", "/mnt"])?;

    Ok(())
}
