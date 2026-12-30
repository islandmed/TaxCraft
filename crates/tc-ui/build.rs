//! Gives the Windows program its icon and details.
fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icon.ico");
        res.set("ProductName", "TaxCraft");
        res.set("FileDescription", "TaxCraft");
        res.compile().expect("could not add the Windows icon");
    }
}
