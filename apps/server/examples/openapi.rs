fn main() -> serde_json::Result<()> {
    println!(
        "{}",
        serde_json::to_string_pretty(&muninn_server::contract())?
    );
    Ok(())
}
