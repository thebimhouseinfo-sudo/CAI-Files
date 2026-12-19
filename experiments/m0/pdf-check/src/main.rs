#[path = "../../mixed/src/pdf_worker.rs"]
mod pdf_worker;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let exe = std::env::current_exe()?;
    let root = exe.parent().ok_or("missing executable parent")?;
    pdf_worker::render(root, &root.join("fixtures/sample.pdf"), 0, pdf_worker::INITIAL_RENDER_WIDTH)
}
