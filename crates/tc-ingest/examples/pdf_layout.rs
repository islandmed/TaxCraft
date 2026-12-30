//! Prints what TaxCraft's in-browser PDF reader sees: `cargo run -p tc-ingest --example pdf_layout -- slip.pdf`
use tc_core::{Currency, FxRate};

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: pdf_layout <file.pdf>");
    let bytes = std::fs::read(&path).expect("cannot read file");
    match tc_ingest::pdf_text::extract_pdf_layout_text(&bytes) {
        Ok(t) => println!("{t}"),
        Err(e) => println!("ERROR: {e}"),
    }
    let doc = tc_ingest::ocr::ingest_bytes(&path, &bytes, Currency::CAD, FxRate::default());
    println!("{:#?}", doc.map(|d| (d.kind, d.method, d.fields)));
}
