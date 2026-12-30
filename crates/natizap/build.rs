//! Puts natizap's icon in the Windows executable, where the taskbar and
//! Explorer look for it. Other systems get theirs from their packages.

fn main() -> Result<(), embed_resource::CompilationResult> {
    let windows = "../../packaging/windows";
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={windows}/natizap.rc");
    println!("cargo::rerun-if-changed={windows}/natizap.ico");
    embed_resource::compile(
        format!("{windows}/natizap.rc"),
        embed_resource::ParamsIncludeDirs([windows]),
    )
    .manifest_required()
}
