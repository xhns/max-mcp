mod auth;
mod server;
use std::os::unix::process::CommandExt;
fn adapter_path() -> std::io::Result<std::path::PathBuf> {
    let exe = std::env::current_exe()?;
    let root = exe
        .ancestors()
        .nth(3)
        .ok_or_else(|| std::io::Error::other("expected target/release/max-mcp"))?;
    if !(exe.ends_with("target/release/max-mcp") || exe.ends_with("target/debug/max-mcp"))
        || !root.join("adapter/pyproject.toml").is_file()
        || !root.join("Cargo.toml").is_file()
    {
        return Err(std::io::Error::other(
            "keep the binary in the max-mcp checkout",
        ));
    }
    let script = root.join("scripts/adapter");
    if script.canonicalize()? != script {
        return Err(std::io::Error::other("unexpected adapter symlink"));
    }
    Ok(script)
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        libc::umask(0o077);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("serve") => server::serve().await,
        Some("token") => auth::token_cli(&args[1..]),
        Some("login") => Err(std::process::Command::new(adapter_path()?)
            .args(["login", "qr"])
            .args(&args[1..])
            .exec()
            .into()),
        _ => Err("usage: max-mcp serve | token ... | login".into()),
    }
}
