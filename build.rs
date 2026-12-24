// Embute o ícone (arco crescente banana) no .exe do Windows.
// Sem isso o Explorer mostra o ícone genérico/letra. No Linux, nada a fazer.
fn main() {
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "BananaOptimizer");
        res.set("FileDescription", "BananaOptimizer — otimizador leve e reversível");
        if let Err(e) = res.compile() {
            println!("cargo:warning=ícone do Windows não embutido: {e}");
        }
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
