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
    run_cmd("mkfs.fat", &["-F32", &cfg.efi_part])?;
    run_cmd("mkfs.ext4", &["-F", &cfg.root_part])?;

    run_cmd("mount", &[&cfg.root_part, "/mnt"])?;
    fs::create_dir_all("/mnt/boot").map_err(|e| e.to_string())?;
    run_cmd("mount", &[&cfg.efi_part, "/mnt/boot"])?;

    let _ = fs::remove_dir_all("/etc/pacman.d/gnupg");
    let _ = std::process::Command::new("pacman-key").arg("--init").status();
    let _ = std::process::Command::new("pacman-key").args(["--populate", "archlinux"]).status();


    let mut packages = vec![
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
        "kitty",
        "picom",
        "git",
        "rustup",
    ];

    if cfg!(feature = "a11y") {
        packages.extend([
            "orca",
            "speech-dispatcher",
            "espeak-ng",
            "pipewire",
            "pipewire-pulse",
            "pipewire-alsa",
            "wireplumber",
            "brltty",
        ]);
    }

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

        fs::create_dir_all("/mnt/usr/share/fastfetch").map_err(|e| e.to_string())?;
    fs::create_dir_all("/mnt/etc/fastfetch").map_err(|e| e.to_string())?;

    let altus_logo = r##"
     ___    __ __              ____  _____
    /   |  / // /___  _______ / __ \/ ___/
   / /| | / // __/ / / / ___// / / /\__ \ 
  / ___ |/ // /_/ /_/ (__  )/ /_/ /___/ / 
 /_/  |_/_/ \__/\__,_/____/ \____//____/  
"##;
    fs::write("/mnt/usr/share/fastfetch/altus.txt", altus_logo).map_err(|e| e.to_string())?;

    let global_ff_config = r##"{
  "$schema": "https://github.com/fastfetch-cli/fastfetch",
  "logo": {
    "type": "file",
    "source": "/usr/share/fastfetch/altus.txt",
    "color": { "1": "blue", "2": "cyan" }
  },
  "modules": [
    "title",
    "separator",
    "os",
    "host",
    "kernel",
    "initsystem",
    "uptime",
    "packages",
    "de",
    "wm",
    "shell",
    "terminal",
    "cpu",
    "gpu",
    "memory",
    "break",
    "colors"
  ]
}"##;
    fs::write("/mnt/etc/fastfetch/config.jsonc", global_ff_config).map_err(|e| e.to_string())?;


    fs::create_dir_all("/mnt/etc/skel").map_err(|e| e.to_string())?;
    run_cmd("cp", &["-a", "/etc/skel/.", "/mnt/etc/skel/"])
        .map_err(|e| format!("Error copying configs: {}", e))?;

    let _ = Command::new("cp")
        .args([
            "-a",
            "/usr/share/lxqt/themes/AltusOS",
            "/mnt/usr/share/lxqt/themes/",
        ])
        .status();
    let _ = Command::new("cp")
        .args([
            "-a",
            "/usr/share/lxqt/palettes/AltusOS.conf",
            "/mnt/usr/share/lxqt/palettes/",
        ])
        .status();
    let _ = Command::new("cp")
        .args(["-a", "/usr/share/themes/AltusOS", "/mnt/usr/share/themes/"])
        .status();

    let (beep_cfg, a11y_chroot) = if cfg!(feature = "a11y") {
        (
            "beep on",
            r#"
echo "FONT=ter-v24n" >> /etc/vconsole.conf
cat << 'EOF' >> /etc/environment
QT_ACCESSIBILITY=1
GTK_MODULES=gail:atk-bridge
EOF
mkdir -p /etc/xdg/autostart
cat << 'EOF' > /etc/xdg/autostart/orca.desktop
[Desktop Entry]
Type=Application
Name=Orca Screen Reader
Exec=orca
EOF
"#,
        )
    } else {
        ("beep off", "")
    };

    let (locale_str, x11_layout) = match cfg.keymap.trim() {
        "es" => ("es_ES.UTF-8", "es"),
        "la-latin1" | "latam" => ("es_MX.UTF-8", "latam"),
        "us" => ("en_US.UTF-8", "us"),
        "uk" => ("en_GB.UTF-8", "gb"),
        "fr" => ("fr_FR.UTF-8", "fr"),
        "de" | "de-latin1" => ("de_DE.UTF-8", "de"),
        "it" => ("it_IT.UTF-8", "it"),
        "pt-latin1" | "pt" => ("pt_PT.UTF-8", "pt"),
        "br-abnt2" => ("pt_BR.UTF-8", "br"),
        _ => ("en_US.UTF-8", "us"), // Fallback seguro si el usuario pone otro keymap
    };

    let chroot_script = format!(
        r#"
set -e
ln -sf /usr/share/zoneinfo/{timezone} /etc/localtime
hwclock --systohc

echo "{locale_str} UTF-8" >> /etc/locale.gen
locale-gen
echo "LANG={locale_str}" > /etc/locale.conf
echo "KEYMAP={keymap}" > /etc/vconsole.conf
echo "KEYMAP={keymap}" > /etc/vconsole.conf
echo "{hostname}" > /etc/hostname


mkdir -p /etc/X11/xorg.conf.d
cat << 'EOF' > /etc/X11/xorg.conf.d/00-keyboard.conf
Section "InputClass"
    Identifier "system-keyboard"
    MatchIsKeyboard "on"
    Option "XkbLayout" "{x11_layout}"
EndSection
EOF

useradd -m -G wheel -s /bin/bash {username}
echo "{username}:{password}" | chpasswd
echo "root:{password}" | chpasswd
sed -i 's/^# %wheel ALL=(ALL:ALL) ALL/%wheel ALL=(ALL:ALL) ALL/' /etc/sudoers

systemctl enable NetworkManager
altus-branding

bootctl install
mkdir -p /boot/EFI/BOOT
cp /boot/EFI/systemd/systemd-bootx64.efi /boot/EFI/BOOT/BOOTX64.EFI
cat << 'EOF' > /boot/loader/loader.conf
default altus.conf
timeout 3
{beep_cfg}
EOF
{a11y_chroot}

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
