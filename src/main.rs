mod backend;
mod disk;

use backend::{InstallConfig, install_system};
use cursive::Cursive;
use cursive::traits::*;
use cursive::views::{Dialog, EditView, LinearLayout, SelectView, TextView};
use std::sync::{Arc, Mutex};

fn main() {
    let config = Arc::new(Mutex::new(InstallConfig {
        hostname: "altusos".into(),
        keymap: "es".into(),
        timezone: "Europe/Madrid".into(),
        ..Default::default()
    }));
    let mut open_parts_after_cfdisk = false;

    loop {
        let mut siv = cursive::crossterm();
        show_main_menu(&mut siv, Arc::clone(&config));

        if open_parts_after_cfdisk {
            open_parts_after_cfdisk = false;
            let disk_path = config.lock().unwrap().disk.clone();
            select_efi_partition(&mut siv, Arc::clone(&config), disk_path);
        }

        siv.run();

        let action = config.lock().unwrap().pending_action.take();
        match action.as_deref() {
            Some("cfdisk") => {
                let disk_path = config.lock().unwrap().disk.clone();
                if disk::launch_cfdisk(&disk_path).is_ok() {
                    open_parts_after_cfdisk = true;
                }
            }
            Some("install") => {
                println!("=== Initiating AltusOS install ===\n");
                let cfg = config.lock().unwrap().clone();
                let _ = install_system(&cfg);
                break;
            }
            _ => break,
        }
    }
}

fn show_main_menu(siv: &mut Cursive, config: Arc<Mutex<InstallConfig>>) {
    siv.pop_layer();
    let cfg = config.lock().unwrap().clone();

    let mut menu = SelectView::new();
    menu.add_item(format!("1. Keymap          [{}]", cfg.keymap), "keymap");
    menu.add_item(format!("2. Timezone     [{}]", cfg.timezone), "timezone");
    menu.add_item(
        format!(
            "3. Disk and cfdisk   [{}]",
            if cfg.disk.is_empty() {
                "Not configured"
            } else {
                &cfg.disk
            }
        ),
        "disk",
    );
    menu.add_item(
        format!(
            "   ├─ EFI (/boot)   [{}]",
            if cfg.efi_part.is_empty() {
                "-"
            } else {
                &cfg.efi_part
            }
        ),
        "disk",
    );
    menu.add_item(
        format!(
            "   └─ Root (/)      [{}]",
            if cfg.root_part.is_empty() {
                "-"
            } else {
                &cfg.root_part
            }
        ),
        "disk",
    );
    menu.add_item(
        format!("4. Hostname         [{}]", cfg.hostname),
        "hostname",
    );
    menu.add_item(
        format!(
            "5. User settings  [{}]",
            if cfg.username.is_empty() {
                "Not defined"
            } else {
                &cfg.username
            }
        ),
        "user",
    );
    menu.add_item("", "sep");
    menu.add_item("Begin installation", "install");

    let cfg_clone = Arc::clone(&config);
    menu.set_on_submit(move |s, item: &&str| match *item {
        "keymap" => prompt_text(
            s,
            Arc::clone(&cfg_clone),
            "Keymap (ex. es, us, latam):",
            "keymap",
            false,
        ),
        "timezone" => prompt_text(
            s,
            Arc::clone(&cfg_clone),
            "Timezone (ex. Europe/Madrid, Asia/Jakarta):",
            "timezone",
            false,
        ),
        "disk" => select_disk_step(s, Arc::clone(&cfg_clone)),
        "hostname" => prompt_text(s, Arc::clone(&cfg_clone), "Hostname:", "hostname", false),
        "user" => prompt_user_and_pass(s, Arc::clone(&cfg_clone)),
        "install" => confirm_and_run(s, Arc::clone(&cfg_clone)),
        _ => {}
    });

    siv.add_layer(
        Dialog::around(menu)
            .title(" AltusOS Installer ")
            .button("Quit", |s| s.quit()),
    );
}

fn select_disk_step(siv: &mut Cursive, config: Arc<Mutex<InstallConfig>>) {
    let disks = match disk::get_disks() {
        Ok(d) if !d.is_empty() => d,
        Ok(_) => {
            siv.add_layer(Dialog::info("No disk detected."));
            return;
        }
        Err(e) => {
            siv.add_layer(Dialog::info(e));
            return;
        }
    };

    let mut select = SelectView::new();
    for d in disks {
        let label = format!("{}  ({})  {}", d.name, d.size, d.model.unwrap_or_default());
        select.add_item(label, d.name);
    }

    let cfg_ok = Arc::clone(&config);
    select.set_on_submit(move |s, disk_path: &String| {
        let selected = disk_path.clone();
        cfg_ok.lock().unwrap().disk = selected.clone();

        let cfg_next = Arc::clone(&cfg_ok);
        s.add_layer(
            Dialog::text(format!(
                "cfdisk will be run on {}.\n\nIMPORTANT:\n1. Use GPT table \n2. Create EFI part (min. 512M, type EFI System)\n3. Create rootfs partition (type Linux filesystem)\n4. Select 'Write' (yes) before 'Quit'",
                selected
            ))
            .title(" cfdisk instructions ")
            .button("Open cfdisk", move |s| {
                s.pop_layer();
                s.pop_layer();
                cfg_next.lock().unwrap().pending_action = Some("cfdisk".into());
                s.quit();
            }),
        );
    });

    siv.add_layer(
        Dialog::around(select)
            .title(" Step 1: Select disc drive to install ")
            .button("Cancel", |s| {
                s.pop_layer();
            }),
    );
}

fn select_efi_partition(siv: &mut Cursive, config: Arc<Mutex<InstallConfig>>, disk_path: String) {
    let parts = match disk::get_partitions(&disk_path) {
        Ok(p) if p.len() >= 2 => p,
        _ => {
            siv.add_layer(Dialog::info("You must create at least 2 partitions (EFI and rootfs) in cfdisk and save with Write."));
            return;
        }
    };

    let mut select = SelectView::new();
    for p in &parts {
        select.add_item(format!("{}  ({})", p.name, p.size), p.name.clone());
    }

    let cfg_ok = Arc::clone(&config);
    select.set_on_submit(move |s, efi: &String| {
        cfg_ok.lock().unwrap().efi_part = efi.clone();
        s.pop_layer();
        select_root_partition(s, Arc::clone(&cfg_ok), parts.clone());
    });

    siv.add_layer(
        Dialog::around(select)
            .title(" Step 2: Select EFI partition (/boot) ")
            .button("Cancel", |s| {
                s.pop_layer();
            }),
    );
}

fn select_root_partition(
    siv: &mut Cursive,
    config: Arc<Mutex<InstallConfig>>,
    parts: Vec<disk::BlockDevice>,
) {
    let efi_chosen = config.lock().unwrap().efi_part.clone();
    let mut select = SelectView::new();

    for p in parts {
        if p.name != efi_chosen {
            select.add_item(format!("{}  ({})", p.name, p.size), p.name);
        }
    }

    let cfg_ok = Arc::clone(&config);
    select.set_on_submit(move |s, root: &String| {
        cfg_ok.lock().unwrap().root_part = root.clone();
        s.pop_layer();
        show_main_menu(s, Arc::clone(&cfg_ok));
    });

    siv.add_layer(
        Dialog::around(select)
            .title(" Step 3: Select rootfs partition (/) ")
            .button("Cancel", |s| {
                s.pop_layer();
            }),
    );
}

fn prompt_text(
    siv: &mut Cursive,
    config: Arc<Mutex<InstallConfig>>,
    label: &str,
    field: &'static str,
    secret: bool,
) {
    let mut edit = EditView::new();
    if secret {
        edit = edit.secret();
    }
    let edit = edit.with_name("input").fixed_width(30);

    let cfg_ok = Arc::clone(&config);
    siv.add_layer(
        Dialog::new()
            .title(" Configuration ")
            .content(
                LinearLayout::vertical()
                    .child(TextView::new(label))
                    .child(edit),
            )
            .button("Accept", move |s| {
                let val = s
                    .call_on_name("input", |v: &mut EditView| v.get_content())
                    .unwrap();
                if !val.trim().is_empty() {
                    let mut c = cfg_ok.lock().unwrap();
                    match field {
                        "keymap" => c.keymap = val.trim().to_string(),
                        "timezone" => c.timezone = val.trim().to_string(),
                        "hostname" => c.hostname = val.trim().to_string(),
                        _ => {}
                    }
                }
                s.pop_layer();
                show_main_menu(s, Arc::clone(&cfg_ok));
            })
            .button("Cancel", |s| {
                s.pop_layer();
            }),
    );
}

fn prompt_user_and_pass(siv: &mut Cursive, config: Arc<Mutex<InstallConfig>>) {
    let user_edit = EditView::new().with_name("user_in").fixed_width(25);
    let pass_edit = EditView::new()
        .secret()
        .with_name("pass_in")
        .fixed_width(25);

    let cfg_ok = Arc::clone(&config);
    siv.add_layer(
        Dialog::new()
            .title(" User Account ")
            .content(
                LinearLayout::vertical()
                    .child(TextView::new("Username:"))
                    .child(user_edit)
                    .child(TextView::new("\nPassword (root will have the same pass):"))
                    .child(pass_edit),
            )
            .button("Save", move |s| {
                let u = s
                    .call_on_name("user_in", |v: &mut EditView| v.get_content())
                    .unwrap();
                let p = s
                    .call_on_name("pass_in", |v: &mut EditView| v.get_content())
                    .unwrap();

                if !u.trim().is_empty() && !p.is_empty() {
                    let mut c = cfg_ok.lock().unwrap();
                    c.username = u.trim().to_string();
                    c.password = p.to_string();
                }
                s.pop_layer();
                show_main_menu(s, Arc::clone(&cfg_ok));
            })
            .button("Cancel", |s| {
                s.pop_layer();
            }),
    );
}

fn confirm_and_run(siv: &mut Cursive, config: Arc<Mutex<InstallConfig>>) {
    let cfg = config.lock().unwrap().clone();

    if cfg.efi_part.is_empty()
        || cfg.root_part.is_empty()
        || cfg.username.is_empty()
        || cfg.password.is_empty()
    {
        siv.add_layer(Dialog::info("Some data is missing (partitions or user)."));
        return;
    }

    let summary = format!(
        "Your AltusOS settings for install:\n\n\
         • EFI partition (/boot): {} (formatted in FAT32)\n\
         • rootfs partition (/):    {} (formatted in ext4)\n\
         • Hostname:              {}\n\
         • User:               {}\n\
         • Keyboard / Timezone:        {} / {}\n\n\
         Start install now?",
        cfg.efi_part, cfg.root_part, cfg.hostname, cfg.username, cfg.keymap, cfg.timezone
    );

    siv.add_layer(
        Dialog::text(summary)
            .title(" You sure? ")
            .button("Yes!", move |s| {
                s.pop_layer();
                s.clear();
                println!("=== Initiating AltusOS install ===\n");

                match install_system(&cfg) {
                    Ok(_) => {
                        s.clear();
                        s.add_layer(
                            Dialog::text("¡AltusOS has been installed!\nYou can now reboot system or login as root and check.")
                                .title(" Instalación Completada ")
                                .button("Salir", |s| s.quit()),
                        );
                    }
                    Err(err) => {
                        s.clear();
                        s.add_layer(
                            Dialog::text(format!("The installation has failed:\n\n{}", err))
                                .title(" Error ")
                                .button("Go back to menu", |s| {
                                    s.pop_layer();
                                }),
                        );
                    }
                }
            })
            .button("Cancel", |s| {
                s.pop_layer();
            }),
    );
}
