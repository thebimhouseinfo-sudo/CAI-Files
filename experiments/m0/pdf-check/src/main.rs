#[path = "../../mixed/src/pdf_worker.rs"]
mod pdf_worker;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let exe = std::env::current_exe()?;
    pdf_worker::render(exe.parent().ok_or("missing executable parent")?)
}
