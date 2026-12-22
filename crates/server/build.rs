fn main() {
    // A release build carries the web UI, so it has to notice a new one.
    println!("cargo::rerun-if-changed=../../apps/web/dist");
}
