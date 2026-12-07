// Embute o ícone no executável do Windows (aparece no Explorer, atalhos e taskbar).
fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Falha ao embutir o ícone no .exe: {e}");
        }
    }
}
