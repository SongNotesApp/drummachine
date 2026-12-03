//! Saves the starter project to a folder, for scripts that open a project in two instances.
//! `cargo run -p drummachine-live --example starter -- DIR`
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).ok_or("usage: starter DIR")?;
    let mut store = drummachine_core::MemoryStore::new();
    let project = drummachine_core::starter::starter_project(&mut store)?;
    drummachine_core::file::save(std::path::Path::new(&dir), &project, &store)?;
    println!("saved the starter project to {dir}");
    Ok(())
}
