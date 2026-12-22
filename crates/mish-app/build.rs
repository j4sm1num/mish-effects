// SPDX-License-Identifier: GPL-3.0-only
//! Gives the Windows program its icon and the details Explorer shows about it.

fn main() {
    println!("cargo::rerun-if-changed=../../assets/brand/icon.ico");
    #[cfg(windows)]
    {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../../assets/brand/icon.ico")
            .set("ProductName", "MISH Effects")
            .set("FileDescription", "MISH Effects")
            .set("LegalCopyright", "GPL-3.0-only");
        if let Err(e) = r.compile() {
            // Without the Windows SDK the program works, only without its icon.
            println!("cargo::warning=no icon in the program: {e}");
        }
    }
}
