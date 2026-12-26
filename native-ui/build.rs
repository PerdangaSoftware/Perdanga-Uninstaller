fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=icon.ico");
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        embed_resource::compile("app.rc", embed_resource::NONE)
            .manifest_required()
            .expect("Failed to compile Windows resource manifest");
    }
}
