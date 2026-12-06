# altusinstall

A fast, reliable TUI installer written in Rust for **AltusOS** and vanilla **Arch Linux**.

Designed as a predictable alternative to `archinstall`, `altusinstall` automates the base system installation and setup of a lightweight **LXQt + Ly** environment while leaving disk partitioning strictly in your hands.

## Why altusinstall?

* **No fragile auto-partitioning:** Disk partitioning is handled via `cfdisk`, avoiding the common bugs and crashes associated with automated partitioning logic.
* **Built in Rust:** Compiles to a fast, native binary with zero Python runtime overhead.
* **Opinionated & Lightweight:** Installs a clean, ready-to-use **LXQt** desktop with the **Ly** display manager on UEFI systems.

## Requirements

* **System:** x86_64 with **UEFI** firmware (BIOS/Legacy is not supported).
* **Environment:** Must be run as `root` from an Arch-based live ISO (AltusOS or official Arch Linux).
* **Required host tools:** The live environment must include:
  * `cfdisk` (`util-linux`)
  * `pacstrap`, `genfstab`, and `arch-chroot` (`arch-install-scripts`)

*(Note: All required tools are pre-installed on both the AltusOS ISO and the official Arch Linux ISO.)*

## Usage on Official Arch Linux ISO

You can use `altusinstall` as a drop-in replacement for `archinstall` directly from the official Arch live environment:

1. Connect to the internet (e.g., via `iwctl` or Ethernet).
2. Install `git` and `rustup`, and set up the stable toolchain:
   ```bash
   pacman -Sy --noconfirm git rustup
   rustup default stable
   ```
3. Clone the repository and build the release binary:
   ```bash
   git clone https://github.com/Altus-Project-Community/altusinstall
   cd altusinstall
   cargo build --release
   ```
4. Run the installer as root:
   ```bash
   ./target/release/altusinstall
   ```

## License

This project is licensed under the GPL-2.0 License - see the [LICENSE](LICENSE) file for details.
