fn main() {
    // Nomor build & branch diisi CI, dipakai untuk cek pembaruan.
    println!("cargo:rerun-if-env-changed=SIPINDEL_BUILD");
    println!("cargo:rerun-if-env-changed=SIPINDEL_CHANNEL");
    tauri_build::build()
}
