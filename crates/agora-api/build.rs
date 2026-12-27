fn main() {
    // sqlx::migrate! membaca folder ini saat kompilasi.
    println!("cargo:rerun-if-changed=../../migrations");
}
