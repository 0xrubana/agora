fn main() {
    // sqlx::migrate! reads this folder at compile time.
    println!("cargo:rerun-if-changed=../../migrations");
}
