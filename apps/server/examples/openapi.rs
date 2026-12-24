// The only response shape in M0 is an empty success. Move to schema
// derivation before adding structured transport DTOs.
#[path = "../src/health.rs"]
mod health;

fn main() {
    println!("openapi: 3.1.0\ninfo:\n  title: Muninn\n  version: 1.0.0\npaths:");
    for (path, operation) in health::PROBES {
        println!("  {path}:\n    get:\n      operationId: {operation}\n      responses:");
        println!(
            "        '{}':\n          description: No content",
            health::NO_CONTENT
        );
    }
}
